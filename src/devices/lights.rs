mod artnet;
mod input;
mod sacn;
pub use input::listen;

use super::{Kind, LOOK, PARTING, Shared, udp};
use mio::{Events, Poll, Token, Waker, net::UdpSocket};
use serde::Deserialize;
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
    net::{IpAddr, SocketAddr, ToSocketAddrs},
    sync::{Condvar, Mutex, MutexGuard, PoisonError, Weak, mpsc},
    thread::{Builder, spawn},
    time::{Duration, Instant},
};

pub const OUT: &str = "lights:";
const FRAME: Duration = Duration::from_nanos(1_000_000_000_u64.div_ceil(44));
const REPEAT: Duration = Duration::from_millis(25);
const AGAIN: Duration = Duration::from_millis(800);
const TIMES: u8 = 3;
const ENDS: u8 = 0x40;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd)]
enum Protocol {
    #[serde(rename = "Art-Net")]
    ArtNet,
    #[serde(rename = "sACN")]
    Sacn,
}

#[derive(Clone, Debug, Deserialize)]
struct Place {
    protocol: Protocol,
    host: String,
    port: u16,
    universe: u16,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct Seat {
    protocol: Protocol,
    goal: String,
    universe: u16,
}

#[derive(Clone)]
struct Look {
    place: Place,
    levels: Vec<Vec<u8>>,
}

impl Look {
    fn read(mut messages: Vec<Vec<u8>>) -> Option<Self> {
        let levels = messages.split_off(messages.len().min(1));
        let place = serde_json::from_slice(messages.first()?).ok()?;
        Some(Self { place, levels })
    }

    fn seats(&self) -> impl Iterator<Item = (Seat, &[u8])> {
        let Place {
            protocol,
            ref host,
            port,
            universe,
        } = self.place;
        let universes = universe..=u16::MAX;
        self.levels
            .iter()
            .zip(universes)
            .map(move |(levels, universe)| {
                let [high, low] = universe.to_be_bytes();
                let goal = match &**host {
                    "" => format!("239.255.{high}.{low}:{port}"),
                    host => format!("{host}:{port}"),
                };
                let seat = Seat {
                    protocol,
                    goal,
                    universe,
                };
                (seat, &**levels)
            })
    }
}

type Source = (u64, String);
type Key = (Option<Source>, Seat);

struct Desk {
    looks: BTreeMap<Source, Look>,
    projects: BTreeMap<u64, Weak<Shared>>,
    holders: BTreeMap<Seat, u64>,
    turns: usize,
    inputs: BTreeMap<u64, input::Project>,
    wake: Option<Waker>,
    retune: bool,
    closed: bool,
    ended: bool,
}

static DESK: Mutex<Desk> = Mutex::new(Desk {
    looks: BTreeMap::new(),
    projects: BTreeMap::new(),
    holders: BTreeMap::new(),
    turns: 0,
    inputs: BTreeMap::new(),
    wake: None,
    retune: false,
    closed: false,
    ended: false,
});
static TURNED: Condvar = Condvar::new();

fn desk() -> MutexGuard<'static, Desk> {
    DESK.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Desk {
    fn start(&mut self) -> bool {
        if self.wake.is_some() || self.closed {
            return !self.closed;
        }
        let Ok(poll) = Poll::new() else { return false };
        let Ok(wake) = Waker::new(poll.registry(), Token(0)) else {
            return false;
        };
        let thread = Builder::new().name("gemma-lights".into());
        if thread.spawn(move || serve(poll)).is_err() {
            return false;
        }
        self.wake = Some(wake);
        true
    }

    fn wake(&self) {
        if let Some(wake) = &self.wake {
            let _ = wake.wake();
        }
    }

    fn turn(&mut self) {
        let Self { looks, holders, .. } = self;
        let mut used = BTreeSet::new();
        for ((project, _), look) in looks {
            used.extend(look.seats().map(|(seat, _)| (seat, *project)));
        }
        holders.retain(|seat, project| used.contains(&(seat.clone(), *project)));
        self.turns += 1;
        self.wake();
    }
}

pub fn say(project: u64, shared: Weak<Shared>, name: &str, messages: Vec<Vec<u8>>, front: bool) {
    let Some(look) = Look::read(messages) else {
        return;
    };
    let mut desk = desk();
    for (seat, _) in look.seats() {
        let holder = desk.holders.entry(seat).or_insert(project);
        if front {
            *holder = project;
        }
    }
    desk.looks.insert((project, name.to_owned()), look);
    desk.projects.insert(project, shared);
    desk.start();
    desk.turn();
}

pub fn keep(project: u64, wanted: impl Fn(&str) -> bool) {
    let mut desk = desk();
    let before = desk.looks.len();
    desk.looks
        .retain(|(owner, name), _| *owner != project || wanted(name));
    if desk.looks.len() < before {
        desk.turn();
    }
}

pub fn front(project: u64) {
    let mut desk = desk();
    let Desk { looks, holders, .. } = &mut *desk;
    for ((owner, _), look) in looks {
        if *owner == project {
            holders.extend(look.seats().map(|(seat, _)| (seat, project)));
        }
    }
    desk.turn();
}

pub fn leave(project: u64) {
    keep(project, |_| false);
    desk().projects.remove(&project);
}

pub fn end() {
    let mut desk = desk();
    desk.closed = true;
    if desk.wake.is_some() && !desk.ended {
        desk.wake();
        let _ = TURNED.wait_timeout_while(desk, PARTING, |desk| !desk.ended);
    }
}

struct Stream {
    levels: Vec<u8>,
    sequence: u8,
    left: u8,
    last: Option<Instant>,
}

impl Stream {
    fn due(&self) -> Option<Instant> {
        let after = match self.left {
            TIMES => FRAME,
            0 => AGAIN,
            _ => REPEAT,
        };
        self.last.map(|last| last + after)
    }
}

fn art_net(levels: &[u8], universe: u16, sequence: u8) -> Vec<u8> {
    let size = levels.len().next_multiple_of(2);
    let mut packet = b"Art-Net\0\0\x50\0\x0e".to_vec();
    packet.extend([sequence, 0]);
    packet.extend(universe.to_le_bytes());
    packet.extend((size as u16).to_be_bytes());
    packet.extend(levels);
    packet.resize(18 + size, 0);
    packet
}

enum Route {
    ArtNet(SocketAddr),
    Sacn(udp::Line),
}

impl Route {
    fn open(protocol: Protocol, goal: &str) -> Option<Self> {
        match protocol {
            Protocol::ArtNet => {
                let peer = goal.to_socket_addrs().ok()?.find(SocketAddr::is_ipv4)?;
                let IpAddr::V4(ip) = peer.ip() else {
                    return None;
                };
                (!ip.is_broadcast() && !ip.is_multicast() && !ip.is_unspecified())
                    .then_some(Self::ArtNet(peer))
            }
            Protocol::Sacn => udp::connect(goal).ok().map(Self::Sacn),
        }
    }
}

type Opened = (String, Option<Route>);

struct Board {
    streams: BTreeMap<Key, Stream>,
    owners: BTreeMap<Seat, Vec<Source>>,
    goals: BTreeMap<String, Protocol>,
    lines: BTreeMap<String, (Option<Route>, Instant)>,
    opening: BTreeSet<String>,
    opens: mpsc::Sender<Opened>,
    opened: mpsc::Receiver<Opened>,
    art: artnet::Network,
    discovery: sacn::Discovery,
}

impl Board {
    fn new() -> Self {
        let (opens, opened) = mpsc::channel();
        Self {
            streams: BTreeMap::new(),
            owners: BTreeMap::new(),
            goals: BTreeMap::new(),
            lines: BTreeMap::new(),
            opening: BTreeSet::new(),
            opens,
            opened,
            art: artnet::Network::default(),
            discovery: sacn::Discovery::default(),
        }
    }

    fn follow(&mut self, desk: &Desk) -> Vec<(Key, Stream)> {
        for (goal, line) in self.opened.try_iter() {
            self.opening.remove(&goal);
            self.lines.insert(goal, (line, Instant::now()));
        }
        let mut wanted = BTreeMap::<Key, Cow<'_, [u8]>>::new();
        self.owners.clear();
        self.goals.clear();
        for (source, look) in &desk.looks {
            for (mut seat, levels) in look.seats() {
                if desk.holders.get(&seat) != Some(&source.0) {
                    continue;
                }
                self.goals.insert(seat.goal.clone(), seat.protocol);
                if seat.protocol == Protocol::Sacn {
                    wanted.insert((Some(source.clone()), seat), Cow::Borrowed(levels));
                    continue;
                }
                if let Some((Some(Route::ArtNet(peer)), _)) = self.lines.get(&seat.goal)
                    && seat.goal.parse::<SocketAddr>().is_err()
                {
                    seat.goal = peer.to_string();
                    self.goals.insert(seat.goal.clone(), seat.protocol);
                }
                self.owners
                    .entry(seat.clone())
                    .or_default()
                    .push(source.clone());
                wanted
                    .entry((None, seat))
                    .and_modify(|combined| {
                        let bytes = combined.to_mut();
                        bytes.resize(bytes.len().max(levels.len()), 0);
                        for (level, &other) in bytes.iter_mut().zip(levels) {
                            *level = (*level).max(other);
                        }
                    })
                    .or_insert(Cow::Borrowed(levels));
            }
        }
        let mut old = std::mem::take(&mut self.streams);
        for (key, levels) in wanted {
            let mut stream = old.remove(&key).unwrap_or(Stream {
                levels: vec![],
                sequence: 0,
                left: 0,
                last: None,
            });
            if stream.levels != *levels {
                match levels {
                    Cow::Borrowed(bytes) => bytes.clone_into(&mut stream.levels),
                    Cow::Owned(bytes) => stream.levels = bytes,
                }
                stream.left = TIMES;
            }
            self.streams.insert(key, stream);
        }
        old.into_iter().collect()
    }

    fn end(&mut self, streams: Vec<(Key, Stream)>) {
        for (key, mut stream) in streams {
            if key.1.protocol == Protocol::Sacn && stream.last.is_some() {
                for _ in 0..TIMES {
                    self.pass(&key, &mut stream, ENDS, None);
                }
            }
        }
    }

    fn pass(&mut self, key: &Key, stream: &mut Stream, options: u8, socket: Option<&UdpSocket>) {
        let (source, seat) = key;
        let Some((line, _)) = self.lines.get_mut(&seat.goal) else {
            return;
        };
        let number = stream.sequence;
        let ok = match line {
            Some(Route::ArtNet(peer)) => {
                let bytes = art_net(&stream.levels, seat.universe, number.max(1));
                stream.sequence = number.max(1) % 255 + 1;
                socket.is_some_and(|s| s.send_to(&bytes, *peer).is_ok())
            }
            Some(Route::Sacn(line)) => {
                let Some((_, name)) = source else { return };
                let id = sacn::cid(name);
                let bytes = sacn::data(id, &stream.levels, seat.universe, number, options);
                stream.sequence = number.wrapping_add(1);
                self.discovery.sent(id);
                udp::send(line, &[bytes])
            }
            None => return,
        };
        if !ok {
            *line = None;
        }
    }

    fn open(&mut self) {
        self.lines.retain(|goal, _| self.goals.contains_key(goal));
        let now = Instant::now();
        let mut ways = None;
        for (goal, &protocol) in &self.goals {
            match self.lines.get_mut(goal) {
                Some((_, seen)) if now.duration_since(*seen) < LOOK => {}
                Some((Some(Route::ArtNet(_)), seen)) => *seen = now,
                Some((Some(Route::Sacn(line)), seen))
                    if !line.wide() || line.fits(ways.get_or_insert_with(udp::ways)) =>
                {
                    *seen = now;
                }
                _ if goal.parse::<SocketAddr>().is_ok() => {
                    let line = Route::open(protocol, goal);
                    self.lines.insert(goal.clone(), (line, now));
                }
                _ if self.opening.insert(goal.clone()) => {
                    let (goal, opens) = (goal.clone(), self.opens.clone());
                    spawn(move || {
                        let line = Route::open(protocol, &goal);
                        let _ = opens.send((goal, line));
                        desk().turn();
                    });
                }
                _ => {}
            }
        }
        let mut targets = BTreeMap::<SocketAddr, std::ops::RangeInclusive<u16>>::new();
        for seat in self.owners.keys() {
            if let Some((Some(Route::ArtNet(peer)), _)) = self.lines.get(&seat.goal) {
                let n = seat.universe;
                let range = targets.entry(*peer).or_insert(n..=n);
                *range = n.min(*range.start())..=n.max(*range.end());
            }
        }
        self.art.follow(targets);
    }

    fn ready(&self, seat: &Seat, socket: Option<&UdpSocket>) -> bool {
        match self.lines.get(&seat.goal) {
            Some((Some(Route::Sacn(_)), _)) => true,
            Some((Some(Route::ArtNet(peer)), _)) => {
                socket.is_some() && self.art.subscribed(peer, seat.universe)
            }
            _ => false,
        }
    }

    fn send(&mut self, socket: Option<&UdpSocket>, now: Instant) {
        let mut streams = std::mem::take(&mut self.streams);
        for (key, stream) in &mut streams {
            if !self.ready(&key.1, socket) {
                stream.left = TIMES;
                stream.last = None;
                continue;
            }
            let due = stream.due().unwrap_or(now);
            if due > now {
                continue;
            }
            self.pass(key, stream, 0, socket);
            stream.last = Some(
                if stream.left == TIMES && now - due <= Duration::from_millis(2) {
                    due
                } else {
                    now
                },
            );
            stream.left = stream.left.saturating_sub(1);
        }
        self.streams = streams;
        self.discovery.announce(&self.streams, now);
    }

    fn troubles(&self, socket: Option<&UdpSocket>) -> BTreeMap<Source, String> {
        let mut troubles = BTreeMap::new();
        for (source, seat) in self.streams.keys().rev() {
            let host = seat
                .goal
                .rsplit_once(':')
                .map_or(&*seat.goal, |(host, _)| host);
            let reason = match self.lines.get(&seat.goal) {
                _ if seat.protocol == Protocol::ArtNet && socket.is_none() => {
                    super::taken("Port 6454")
                }
                Some((None, _)) => format!("{host} can't be reached."),
                Some((Some(Route::ArtNet(peer)), _)) if self.art.missing(peer, seat.universe) => {
                    format!(
                        "{host} has not subscribed to Art-Net universe {}.",
                        seat.universe
                    )
                }
                _ => continue,
            };
            if let Some(owners) = self.owners.get(seat) {
                for owner in owners {
                    troubles.insert(owner.clone(), reason.clone());
                }
            } else if let Some(source) = source {
                troubles.insert(source.clone(), reason);
            }
        }
        troubles
    }

    fn next(&self) -> Option<Instant> {
        self.streams
            .values()
            .filter_map(Stream::due)
            .chain(self.discovery.next())
            .min()
    }
}

fn serve(mut poll: Poll) {
    let mut board = Board::new();
    let mut inputs = input::Listener::default();
    let mut events = Events::with_capacity(8);
    let mut seen = None;
    let mut check = Instant::now();
    let mut told = Vec::new();
    loop {
        let mut desk = desk();
        if desk.closed {
            drop(desk);
            let streams = std::mem::take(&mut board.streams);
            board.end(streams.into_iter().collect());
            self::desk().ended = true;
            TURNED.notify_all();
            return;
        }
        let idle = desk.inputs.is_empty() && desk.looks.is_empty();
        let retune = std::mem::take(&mut desk.retune);
        if retune {
            inputs.follow(&desk.inputs);
        }
        let changed = seen.replace(desk.turns) != Some(desk.turns);
        let was_sending = !board.owners.is_empty();
        let gone = changed.then(|| {
            told.clear();
            told.extend(desk.looks.keys().filter_map(|source| {
                Some((source.clone(), desk.projects.get(&source.0)?.clone()))
            }));
            board.follow(&desk)
        });
        drop(desk);
        let now = Instant::now();
        if let Some(gone) = gone {
            board.end(gone);
        }
        if changed || now >= check {
            board.open();
        }
        let sending = !board.owners.is_empty();
        if retune || sending != was_sending || now >= check {
            inputs.networks(&poll, retune, sending);
            board.art.networks(inputs.art().is_some());
            check = now + LOOK;
        }
        let mut next = inputs.expire(now, check);
        let socket = inputs.art();
        if let Some(socket) = socket {
            board.art.run(socket, now, inputs.subscriptions());
            if let Some(at) = board.art.next() {
                next = next.min(at);
            }
        }
        board.send(socket, now);
        let mut troubles = board.troubles(socket);
        for (source, project) in &told {
            if let Some(shared) = project.upgrade() {
                shared.trouble(Kind::Lights, &source.1, troubles.remove(source));
            }
        }
        if let Some(at) = board.next() {
            next = next.min(at);
        }
        let wait = (!idle).then(|| next.saturating_duration_since(Instant::now()));
        if poll.poll(&mut events, wait).is_err() {
            continue;
        }
        for event in &events {
            inputs.receive(event.token(), &mut board.art, &board.discovery);
        }
    }
}
