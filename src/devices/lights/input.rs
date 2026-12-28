use super::{ENDS, OUT, Protocol, Shared, artnet, sacn, udp};
use crate::devices::{State, taken};
use mio::{Interest, Poll, Token, net::UdpSocket};
use serde_json::json;
use socket2::{Domain, Socket, Type};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, ErrorKind},
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::{Arc, Weak},
    time::{Duration, Instant},
};

type Address = (Protocol, u16);
pub(super) type Project = (Weak<Shared>, BTreeSet<Address>);
type Membership = (Ipv4Addr, Ipv4Addr);
const ART_KEEPALIVE: Duration = Duration::from_secs(4);

impl Protocol {
    fn token(self) -> Token {
        match self {
            Self::ArtNet => Token(1),
            Self::Sacn => Token(2),
        }
    }

    pub(super) fn port(self) -> u16 {
        match self {
            Self::ArtNet => 6454,
            Self::Sacn => 5568,
        }
    }

    fn timeout(self) -> Duration {
        match self {
            Self::ArtNet => Duration::from_secs(10),
            Self::Sacn => Duration::from_millis(2500),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::ArtNet => "Art-Net",
            Self::Sacn => "sACN",
        }
    }
}

fn address(control: &str) -> Option<Address> {
    let (protocol, number) = control.strip_prefix(OUT)?.split_once(':')?;
    let number = number.parse().ok()?;
    match protocol {
        "Art-Net" if number <= 32767 => Some((Protocol::ArtNet, number)),
        "sACN" if (1..=63999).contains(&number) => Some((Protocol::Sacn, number)),
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Desk {
    ArtNet(IpAddr, u8),
    Sacn([u8; 16]),
}

struct Frame<'a> {
    universe: u16,
    desk: Desk,
    sequence: u8,
    priority: u8,
    ended: bool,
    levels: &'a [u8],
}

fn read(protocol: Protocol, from: IpAddr, bytes: &[u8]) -> Option<Frame<'_>> {
    let word = |at: usize| u16::from_be_bytes([bytes[at], bytes[at + 1]]);
    match protocol {
        Protocol::ArtNet => {
            let payload = bytes.get(18..)?;
            let size = usize::from(word(16));
            if &bytes[..10] != b"Art-Net\0\0\x50"
                || word(10) < 14
                || bytes[15] >= 128
                || !(2..=512).contains(&size)
                || !size.is_multiple_of(2)
                || payload.len() != size && bytes.len() != (18 + size).next_multiple_of(4)
            {
                return None;
            }
            Some(Frame {
                universe: word(14).swap_bytes(),
                desk: Desk::ArtNet(from, bytes[13]),
                sequence: bytes[12],
                priority: 100,
                ended: false,
                levels: payload.get(..size)?,
            })
        }
        Protocol::Sacn => {
            let levels = bytes.get(126..)?;
            let universe = word(113);
            if levels.len() > 512
                || &bytes[..16] != b"\0\x10\0\0ASC-E1.17\0\0\0"
                || [16, 38, 115]
                    .iter()
                    .any(|&at| usize::from(word(at)) != 0x7000 + bytes.len() - at)
                || bytes[18..22] != 4u32.to_be_bytes()
                || bytes[40..44] != 2u32.to_be_bytes()
                || bytes[108] > 200
                || bytes[112] & (0x80 | ENDS) == 0x80
                || !(1..=63999).contains(&universe)
                || bytes[117..123] != [2, 0xa1, 0, 0, 0, 1]
                || usize::from(word(123)) != levels.len() + 1
                || bytes[125] != 0 && bytes[112] & ENDS == 0
            {
                return None;
            }
            Some(Frame {
                universe,
                desk: Desk::Sacn(bytes[22..38].try_into().ok()?),
                priority: bytes[108],
                sequence: bytes[111],
                ended: bytes[112] & ENDS != 0,
                levels,
            })
        }
    }
}

struct Source {
    desk: Desk,
    sequence: u8,
    priority: u8,
    until: Instant,
    ended: bool,
    levels: Vec<u8>,
}

impl Source {
    fn accepts(&self, next: u8, until: Instant) -> bool {
        let difference = next.wrapping_sub(self.sequence) as i8;
        match self.desk {
            Desk::Sacn(_) => !(-19..=0).contains(&difference),
            Desk::ArtNet(..) => {
                next == 0
                    || self.sequence == 0
                    || difference > 0
                    || next == 1 && difference <= -20
                    || difference < 0 && until >= self.until + Duration::from_secs(1)
            }
        }
    }
}

struct Universe {
    control: String,
    projects: Vec<Weak<Shared>>,
    sources: Vec<Source>,
    levels: Vec<u8>,
    live: bool,
    error: Option<String>,
    full: Option<Instant>,
    holding: bool,
}

impl Universe {
    fn new((protocol, number): Address) -> Self {
        Self {
            control: format!("{OUT}{}:{number}", protocol.name()),
            projects: vec![],
            sources: vec![],
            levels: vec![],
            live: false,
            error: None,
            full: None,
            holding: false,
        }
    }

    fn value(&self) -> serde_json::Value {
        let error = self.error.as_deref().or_else(|| {
            self.full.map(
                |_| "Only 64 sACN desks fit. Higher priorities come first, then earlier arrivals.",
            )
        });
        json!({ "levels": self.levels, "live": self.live, "error": error })
    }

    fn publish(&self) {
        let value = self.value();
        for project in self.projects.iter().filter_map(Weak::upgrade) {
            let mut state = project.state();
            if state.playing && state.watched.contains(&self.control) {
                state.set(&self.control, Some(value.clone()));
            }
        }
    }

    fn accept(&mut self, frame: Frame<'_>, until: Instant) -> bool {
        if let Some(source) = self.sources.iter_mut().find(|s| s.desk == frame.desk) {
            if !source.accepts(frame.sequence, until) {
                return false;
            }
            source.until = until;
            source.sequence = frame.sequence;
            let ended = std::mem::replace(&mut source.ended, frame.ended);
            if frame.ended {
                source.levels.clear();
                return !ended;
            }
            if !ended
                && !self.holding
                && source.priority == frame.priority
                && source.levels == frame.levels
            {
                return false;
            }
            source.priority = frame.priority;
            frame.levels.clone_into(&mut source.levels);
            return true;
        }
        if self.sources.len() >= 2 && matches!(frame.desk, Desk::ArtNet(..)) {
            return false;
        }
        if self.sources.len() == 64 {
            if let Some(i) = self.sources.iter().position(|s| s.ended) {
                self.sources.remove(i);
            } else if frame.ended {
                return false;
            } else {
                let first = self.full.replace(until).is_none();
                let (i, weakest) = self
                    .sources
                    .iter()
                    .enumerate()
                    .rev()
                    .min_by_key(|(_, s)| s.priority)
                    .unwrap();
                if weakest.priority >= frame.priority {
                    return first;
                }
                self.sources.remove(i);
            }
        }
        self.sources.push(Source {
            desk: frame.desk,
            priority: frame.priority,
            sequence: frame.sequence,
            until,
            ended: frame.ended,
            levels: if frame.ended {
                vec![]
            } else {
                frame.levels.to_vec()
            },
        });
        !frame.ended
    }

    fn update(&mut self, protocol: Protocol, now: Instant, frame: Option<Frame<'_>>) {
        let before = self.sources.len();
        self.sources.retain(|source| source.until > now);
        let expired = before != self.sources.len();
        let cleared = self.full.take_if(|until| *until <= now).is_some();
        if expired && protocol == Protocol::ArtNet {
            self.holding = self
                .sources
                .first()
                .is_some_and(|s| s.until <= now + protocol.timeout() - ART_KEEPALIVE);
        }
        let changed = frame.is_some_and(|frame| self.accept(frame, now + protocol.timeout()));
        if !changed && (self.holding || !expired && !cleared) {
            return;
        }
        self.holding = false;
        let active = self.sources.iter().filter(|s| !s.ended);
        let priority = active.clone().map(|s| s.priority).max();
        self.live = priority.is_some();
        if self.live || protocol == Protocol::Sacn {
            self.levels.clear();
            for source in active.filter(|s| Some(s.priority) == priority) {
                self.levels
                    .resize(self.levels.len().max(source.levels.len()), 0);
                for (level, incoming) in self.levels.iter_mut().zip(&source.levels) {
                    *level = (*level).max(*incoming);
                }
            }
        }
        self.publish();
    }
}

struct Group {
    socket: Socket,
    joined: BTreeSet<Membership>,
}

impl Group {
    fn join(&mut self, (group, interface): Membership) -> bool {
        if self.socket.join_multicast_v4(&group, &interface).is_err() {
            return false;
        }
        self.joined.insert((group, interface));
        true
    }
}

struct Port {
    socket: UdpSocket,
    groups: Vec<Group>,
}

impl Port {
    fn open(protocol: Protocol, poll: &Poll) -> io::Result<Self> {
        let socket = Socket::new(Domain::IPV4, Type::DGRAM, None)?;
        let _ = socket.set_recv_buffer_size(1 << 20);
        socket.set_nonblocking(true)?;
        socket.set_broadcast(protocol == Protocol::ArtNet)?;
        socket.bind(&SocketAddr::from((Ipv4Addr::UNSPECIFIED, protocol.port())).into())?;
        let mut groups = vec![];
        if protocol == Protocol::Sacn {
            groups.push(Group {
                socket: socket.try_clone()?,
                joined: BTreeSet::new(),
            });
        }
        let mut socket = UdpSocket::from_std(socket.into());
        poll.registry()
            .register(&mut socket, protocol.token(), Interest::READABLE)?;
        Ok(Self { socket, groups })
    }

    fn subscribe(&mut self, numbers: impl Iterator<Item = u16>) -> BTreeSet<u16> {
        let mut ways = udp::ways();
        if !ways.contains(&Ipv4Addr::LOCALHOST) {
            ways.push(Ipv4Addr::LOCALHOST);
        }
        let mut missing = BTreeSet::new();
        for number in numbers {
            let [high, low] = number.to_be_bytes();
            let group = Ipv4Addr::new(239, 255, high, low);
            missing.extend(ways.iter().map(|&way| (group, way)));
        }
        let mut first = true;
        self.groups.retain_mut(|group| {
            group.joined.retain(|pair| {
                let keep = missing.remove(pair);
                if !keep {
                    let _ = group.socket.leave_multicast_v4(&pair.0, &pair.1);
                }
                keep
            });
            std::mem::take(&mut first) || !group.joined.is_empty()
        });
        let mut failed = BTreeSet::new();
        for pair in missing {
            if self.groups.iter_mut().any(|group| group.join(pair)) {
                continue;
            }
            #[cfg(target_os = "linux")]
            if let Ok(socket) = Socket::new(Domain::IPV4, Type::DGRAM, None) {
                let mut group = Group {
                    socket,
                    joined: BTreeSet::new(),
                };
                if group.join(pair) {
                    self.groups.push(group);
                    continue;
                }
            }
            failed.insert(u32::from(pair.0) as u16);
        }
        failed
    }
}

#[derive(Default)]
pub(super) struct Listener {
    ports: BTreeMap<Protocol, Port>,
    universes: BTreeMap<Address, Universe>,
}

impl Listener {
    pub(super) fn follow(&mut self, projects: &BTreeMap<u64, Project>) {
        for universe in self.universes.values_mut() {
            universe.projects.clear();
        }
        for (project, wanted) in projects.values() {
            for &address in wanted {
                let universe = self
                    .universes
                    .entry(address)
                    .or_insert_with(|| Universe::new(address));
                universe.projects.push(project.clone());
            }
        }
        self.universes
            .retain(|_, universe| !universe.projects.is_empty());
    }

    pub(super) fn networks(&mut self, poll: &Poll, changed: bool, sending_art: bool) {
        for protocol in [Protocol::ArtNet, Protocol::Sacn] {
            let numbers = self
                .universes
                .keys()
                .filter_map(|&(p, n)| (p == protocol).then_some(n));
            if numbers.clone().next().is_none() && !(protocol == Protocol::ArtNet && sending_art) {
                self.ports.remove(&protocol);
                continue;
            }
            if let std::collections::btree_map::Entry::Vacant(entry) = self.ports.entry(protocol)
                && let Ok(port) = Port::open(protocol, poll)
            {
                entry.insert(port);
            }
            let port = self.ports.get_mut(&protocol);
            let listening = port.is_some();
            let failed = port
                .filter(|_| protocol == Protocol::Sacn)
                .map(|port| port.subscribe(numbers))
                .unwrap_or_default();
            for (&(p, n), universe) in &mut self.universes {
                if p != protocol {
                    continue;
                }
                let error = if !listening {
                    Some(taken(&format!("Port {}", protocol.port())))
                } else if failed.contains(&n) {
                    Some(format!(
                        "Could not join sACN universe {n} on every network."
                    ))
                } else {
                    None
                };
                if changed || universe.error != error {
                    universe.error = error;
                    universe.publish();
                }
            }
        }
    }

    pub(super) fn art(&self) -> Option<&UdpSocket> {
        self.ports.get(&Protocol::ArtNet).map(|p| &p.socket)
    }

    pub(super) fn subscriptions(&self) -> impl Iterator<Item = (u16, bool, bool)> + '_ {
        self.universes.iter().filter_map(|(&(p, n), u)| {
            (p == Protocol::ArtNet).then_some((n, u.live, u.sources.len() == 2))
        })
    }

    pub(super) fn expire(&mut self, now: Instant, mut next: Instant) -> Instant {
        for (&(protocol, _), universe) in &mut self.universes {
            universe.update(protocol, now, None);
            for source in &universe.sources {
                next = next.min(source.until);
            }
            if let Some(until) = universe.full {
                next = next.min(until);
            }
        }
        next
    }

    pub(super) fn receive(
        &mut self,
        token: Token,
        art: &mut artnet::Network,
        discovery: &sacn::Discovery,
    ) {
        let Some(protocol) = [Protocol::ArtNet, Protocol::Sacn]
            .into_iter()
            .find(|p| p.token() == token)
        else {
            return;
        };
        let Some(port) = self.ports.get(&protocol) else {
            return;
        };
        let mut bytes = [0; 65536];
        loop {
            let (length, from) = match port.socket.recv_from(&mut bytes) {
                Ok(packet) => packet,
                Err(error) if error.kind() == ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == ErrorKind::Interrupted => continue,
                Err(_) => {
                    self.ports.remove(&protocol);
                    break;
                }
            };
            let packet = &bytes[..length];
            if protocol == Protocol::ArtNet && !art.receive(from, packet) {
                continue;
            }
            if let Some(frame) = read(protocol, from.ip(), packet)
                && let Some(universe) = self.universes.get_mut(&(protocol, frame.universe))
            {
                if let Desk::Sacn(id) = frame.desk
                    && discovery.own(&id)
                {
                    continue;
                }
                universe.update(protocol, Instant::now(), Some(frame));
            }
        }
    }
}

pub fn listen(id: u64, shared: &Arc<Shared>, state: &mut State) {
    let wanted: BTreeSet<_> = state
        .watched
        .iter()
        .filter(|_| state.playing && !state.closed)
        .filter_map(|name| address(name))
        .collect();
    let mut desk = super::desk();
    if wanted.is_empty() {
        if desk.inputs.remove(&id).is_none() {
            return;
        }
    } else {
        if !desk.start() {
            for (protocol, number) in wanted {
                let mut universe = Universe::new((protocol, number));
                universe.error = Some(taken("The lighting desk"));
                state.set(&universe.control, Some(universe.value()));
            }
            return;
        }
        if desk.inputs.get(&id).is_some_and(|(_, old)| *old == wanted) {
            return;
        }
        desk.inputs.insert(id, (Arc::downgrade(shared), wanted));
    }
    desk.retune = true;
    desk.wake();
    state
        .last
        .retain(|name, _| !name.starts_with(OUT) || state.playing && state.watched.contains(name));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quiet_desk_yields_to_the_one_still_sending() {
        let mut universe = Universe::new((Protocol::Sacn, 1));
        let mut now = Instant::now();
        let desk = |id, priority, sequence, levels| Frame {
            universe: 1,
            desk: Desk::Sacn([id; 16]),
            priority,
            sequence,
            levels,
            ended: false,
        };
        let high = |sequence, levels| desk(1, 150, sequence, levels);
        universe.update(Protocol::Sacn, now, Some(high(255, &[8, 0])));
        universe.update(Protocol::Sacn, now, Some(high(0, &[3, 4])));
        now += Duration::from_secs(2);
        universe.update(Protocol::Sacn, now, Some(high(255, &[8, 0])));
        universe.update(Protocol::Sacn, now, Some(high(0, &[9, 8])));
        universe.update(Protocol::Sacn, now, Some(desk(2, 100, 1, &[7])));
        assert_eq!(universe.levels, [3, 4]);
        now += Duration::from_millis(500);
        universe.update(Protocol::Sacn, now, None);
        assert_eq!(universe.levels, [7]);
        now += Duration::from_secs(2);
        universe.update(Protocol::Sacn, now, None);
        assert!(!universe.live && universe.levels.is_empty());
    }

    #[test]
    fn a_terminated_desk_cannot_return_on_a_late_packet() {
        let now = Instant::now();
        let mut universe = Universe::new((Protocol::Sacn, 1));
        for (sequence, options, live) in [
            (4, 0, true),
            (5, 0xc0, false),
            (6, 0xc0, false),
            (7, 0xc0, false),
            (4, 0, false),
            (8, 0, true),
        ] {
            let bytes = sacn::data([1; 16], &[210], 1, sequence, options);
            let frame = read(Protocol::Sacn, Ipv4Addr::LOCALHOST.into(), &bytes);
            universe.update(Protocol::Sacn, now, frame);
            assert_eq!(universe.live, live);
            assert_eq!(universe.levels.is_empty(), !live);
        }
    }

    #[test]
    fn losing_both_art_net_desks_holds_their_last_merge() {
        let now = Instant::now();
        let mut universe = Universe::new((Protocol::ArtNet, 33));
        for (port, sequence, levels) in [(0, 70, [140, 0]), (0, 1, [220, 0]), (1, 1, [0, 180])] {
            let mut bytes = super::super::art_net(&levels.repeat(2), 33, sequence);
            bytes[13] = port;
            bytes.extend([0, 0]);
            let frame = read(Protocol::ArtNet, Ipv4Addr::LOCALHOST.into(), &bytes);
            universe.update(
                Protocol::ArtNet,
                now + Duration::from_millis(u64::from(port) * 200),
                frame,
            );
        }
        for ms in [200, 10000, 10200] {
            universe.update(Protocol::ArtNet, now + Duration::from_millis(ms), None);
            assert_eq!(universe.levels, [220, 180, 220, 180]);
            assert_eq!(universe.live, ms < 10200);
        }
    }
}
