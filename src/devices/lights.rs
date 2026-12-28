use super::{Kind, LOOK, PARTING, Shared, udp};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    net::SocketAddr,
    sync::{Condvar, Mutex, MutexGuard, PoisonError, Weak, mpsc},
    thread::{Builder, spawn},
    time::{Duration, Instant},
};

pub const OUT: &str = "lights:";
const PACE: Duration = Duration::from_millis(25);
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
type Key = (Source, Seat);

struct Desk {
    looks: BTreeMap<Source, Look>,
    projects: BTreeMap<u64, Weak<Shared>>,
    holders: BTreeMap<Seat, u64>,
    turns: usize,
    started: bool,
    closed: bool,
    ended: bool,
}

static DESK: Mutex<Desk> = Mutex::new(Desk {
    looks: BTreeMap::new(),
    projects: BTreeMap::new(),
    holders: BTreeMap::new(),
    turns: 0,
    started: false,
    closed: false,
    ended: false,
});
static TURNED: Condvar = Condvar::new();

fn desk() -> MutexGuard<'static, Desk> {
    DESK.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Desk {
    fn turn(&mut self) {
        let Self { looks, holders, .. } = self;
        let mut used = BTreeSet::new();
        for ((project, _), look) in looks {
            used.extend(look.seats().map(|(seat, _)| (seat, *project)));
        }
        holders.retain(|seat, project| used.contains(&(seat.clone(), *project)));
        self.turns += 1;
        TURNED.notify_all();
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
    if !desk.started && !desk.closed {
        let thread = Builder::new().name("gemma-lights".into());
        desk.started = thread.spawn(serve).is_ok();
    }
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
    if desk.started && !desk.ended {
        TURNED.notify_all();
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
        self.last
            .map(|last| last + if self.left > 0 { PACE } else { AGAIN })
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

fn sacn(source: &str, levels: &[u8], universe: u16, sequence: u8, options: u8) -> Vec<u8> {
    let size = 126 + levels.len();
    let digits = source.replace('-', "");
    let id = u128::from_str_radix(&digits, 16).unwrap_or_default();
    let mut packet = vec![0; size];
    let mut put = |at: usize, bytes: &[u8]| packet[at..at + bytes.len()].copy_from_slice(bytes);
    let length = |from: usize| (0x7000 + (size - from) as u16).to_be_bytes();
    put(0, b"\0\x10\0\0ASC-E1.17\0\0\0");
    put(16, &length(16));
    put(18, &4u32.to_be_bytes());
    put(22, &id.to_be_bytes());
    put(38, &length(38));
    put(40, &2u32.to_be_bytes());
    put(44, b"Gemma");
    put(108, &[100, 0, 0, sequence, options]);
    put(113, &universe.to_be_bytes());
    put(115, &length(115));
    put(117, &[2, 0xa1, 0, 0, 0, 1]);
    put(123, &(1 + levels.len() as u16).to_be_bytes());
    put(126, levels);
    packet
}

type Opened = (String, Option<udp::Line>);

struct Board {
    streams: BTreeMap<Key, Stream>,
    lines: BTreeMap<String, (Option<udp::Line>, Instant)>,
    opening: BTreeSet<String>,
    opens: mpsc::Sender<Opened>,
    opened: mpsc::Receiver<Opened>,
}

impl Board {
    fn new() -> Self {
        let (opens, opened) = mpsc::channel();
        Self {
            streams: BTreeMap::new(),
            lines: BTreeMap::new(),
            opening: BTreeSet::new(),
            opens,
            opened,
        }
    }

    fn follow(&mut self, desk: &Desk) -> Vec<(Key, Stream)> {
        let wanted = desk.looks.iter().flat_map(|(source, look)| {
            let seats = look.seats();
            let held = seats.filter(|(seat, _)| desk.holders.get(seat) == Some(&source.0));
            held.map(|(seat, levels)| ((source.clone(), seat), levels))
        });
        let mut old = std::mem::take(&mut self.streams);
        for (key, levels) in wanted {
            let mut stream = old.remove(&key).unwrap_or(Stream {
                levels: vec![],
                sequence: 0,
                left: 0,
                last: None,
            });
            if stream.levels != levels {
                levels.clone_into(&mut stream.levels);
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
                    self.pass(&key, &mut stream, ENDS);
                }
            }
        }
    }

    fn pass(&mut self, key: &Key, stream: &mut Stream, options: u8) {
        let ((_, source), seat) = key;
        let Seat {
            protocol,
            goal,
            universe,
        } = seat;
        let number = stream.sequence;
        let packet = match protocol {
            Protocol::ArtNet => art_net(&stream.levels, *universe, number.max(1)),
            Protocol::Sacn => sacn(source, &stream.levels, *universe, number, options),
        };
        if let Some((line, _)) = self.lines.get_mut(goal)
            && line
                .as_ref()
                .is_some_and(|line| !udp::send(line, &[packet]))
        {
            *line = None;
        }
        stream.sequence = match protocol {
            Protocol::ArtNet => number.max(1) % 255 + 1,
            Protocol::Sacn => number.wrapping_add(1),
        };
    }

    fn open(&mut self) {
        for (goal, line) in self.opened.try_iter() {
            self.opening.remove(&goal);
            self.lines.insert(goal, (line, Instant::now()));
        }
        let streams = &self.streams;
        let used = |goal: &String| streams.keys().any(|(_, seat)| seat.goal == *goal);
        self.lines.retain(|goal, _| used(goal));
        let ways = self.lines.values().flat_map(|(line, _)| line);
        let ways = ways.clone().any(udp::Line::wide).then(udp::ways);
        for goal in streams.keys().map(|(_, seat)| &seat.goal) {
            let now = Instant::now();
            match self.lines.get_mut(goal) {
                Some((_, seen)) if now.duration_since(*seen) < LOOK => {}
                Some((Some(line), seen)) if ways.as_ref().is_none_or(|ways| line.fits(ways)) => {
                    *seen = now;
                }
                _ if goal.parse::<SocketAddr>().is_ok() => {
                    let line = udp::connect(goal).ok();
                    self.lines.insert(goal.clone(), (line, Instant::now()));
                }
                _ if self.opening.insert(goal.clone()) => {
                    let (goal, opens) = (goal.clone(), self.opens.clone());
                    spawn(move || {
                        let line = udp::connect(&goal).ok();
                        let _ = opens.send((goal, line));
                        desk().turn();
                    });
                }
                _ => {}
            }
        }
    }

    fn send(&mut self) {
        let now = Instant::now();
        let mut streams = std::mem::take(&mut self.streams);
        for (key, stream) in &mut streams {
            if !matches!(self.lines.get(&key.1.goal), Some((Some(_), _))) {
                stream.left = TIMES;
                stream.last = None;
                continue;
            }
            if stream.due().is_some_and(|due| due > now) {
                continue;
            }
            self.pass(key, stream, 0);
            stream.left = stream.left.saturating_sub(1);
            stream.last = Some(now);
        }
        self.streams = streams;
    }

    fn troubles(&self) -> BTreeMap<Source, String> {
        let lost = |seat: &Seat| matches!(self.lines.get(&seat.goal), Some((None, _)));
        let troubles = self.streams.keys().rev().filter(|(_, seat)| lost(seat));
        troubles
            .map(|(source, Seat { goal, .. })| {
                let host = goal.rsplit_once(':').map_or(&**goal, |(host, _)| host);
                (source.clone(), format!("{host} can't be reached."))
            })
            .collect()
    }

    fn next(&self) -> Option<Instant> {
        let due = |((_, seat), stream): (&Key, &Stream)| match self.lines.get(&seat.goal)? {
            (Some(_), _) => stream.due(),
            (None, seen) => Some(*seen + LOOK),
        };
        self.streams.iter().filter_map(due).min()
    }
}

fn serve() {
    let mut board = Board::new();
    let mut seen = None;
    loop {
        let mut desk = desk();
        while !desk.closed && seen == Some(desk.turns) {
            let wait = board.next().map(|next| next.duration_since(Instant::now()));
            if wait.is_some_and(|wait| wait.is_zero()) {
                break;
            }
            desk = match wait {
                Some(wait) => {
                    let woken = TURNED.wait_timeout(desk, wait);
                    woken.unwrap_or_else(PoisonError::into_inner).0
                }
                None => TURNED.wait(desk).unwrap_or_else(PoisonError::into_inner),
            };
        }
        if desk.closed {
            drop(desk);
            let streams = std::mem::take(&mut board.streams);
            board.end(streams.into_iter().collect());
            self::desk().ended = true;
            TURNED.notify_all();
            return;
        }
        seen = Some(desk.turns);
        let gone = board.follow(&desk);
        let told: Vec<_> = desk
            .looks
            .keys()
            .filter_map(|source| Some((source.clone(), desk.projects.get(&source.0)?.clone())))
            .collect();
        drop(desk);
        board.end(gone);
        board.open();
        board.send();
        let mut troubles = board.troubles();
        for (source, project) in told {
            if let Some(shared) = project.upgrade() {
                shared.trouble(Kind::Lights, &source.1, troubles.remove(&source));
            }
        }
    }
}
