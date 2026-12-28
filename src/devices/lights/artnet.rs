use super::udp;
use mio::net::UdpSocket;
use std::{
    collections::{BTreeMap, BTreeSet},
    hash::{BuildHasher, RandomState},
    net::{IpAddr, Ipv4Addr, SocketAddr},
    ops::RangeInclusive,
    time::{Duration, Instant},
};

const POLL: &[u8; 10] = b"Art-Net\0\0\x20";
const REPLY: &[u8; 10] = b"Art-Net\0\0\x21";
const PERIOD: Duration = Duration::from_millis(2700);
const WAIT: Duration = Duration::from_secs(3);
const OEM_UNKNOWN: u16 = 0x00ff;
type Ports = RangeInclusive<u16>;
type Subscription = (u16, bool, bool);

struct Target {
    ports: Ports,
    check: Instant,
    replies: BTreeMap<u8, (Instant, Vec<u16>)>,
}

struct Controller {
    ports: Option<Ports>,
    due: Option<Instant>,
    changes: Option<Instant>,
}

#[derive(Default)]
pub(super) struct Network {
    local: Vec<Ipv4Addr>,
    targets: BTreeMap<SocketAddr, Target>,
    next: Option<Instant>,
    polls: BTreeMap<SocketAddr, Controller>,
    announced: Vec<Subscription>,
    count: u16,
}

impl Network {
    pub(super) fn follow(&mut self, targets: BTreeMap<SocketAddr, Ports>) {
        let now = Instant::now();
        self.targets.retain(|peer, _| targets.contains_key(peer));
        for (peer, ports) in targets {
            let target = self.targets.entry(peer).or_insert_with(|| {
                self.next = Some(now);
                Target {
                    ports: ports.clone(),
                    check: now + WAIT,
                    replies: BTreeMap::new(),
                }
            });
            target.ports = ports;
        }
        if self.targets.is_empty() {
            self.next = None;
        }
    }

    pub(super) fn networks(&mut self, listening: bool) {
        self.local.clear();
        if listening {
            self.local = udp::ways();
        } else {
            self.polls.clear();
            self.announced.clear();
        }
    }

    pub(super) fn receive(&mut self, from: SocketAddr, bytes: &[u8]) -> bool {
        let IpAddr::V4(ip) = from.ip() else {
            return false;
        };
        let own = from.port() == 6454 && (ip.is_loopback() || self.local.contains(&ip));
        let now = Instant::now();
        if bytes.starts_with(POLL)
            && bytes.len() >= 14
            && u16::from_be_bytes([bytes[10], bytes[11]]) >= 14
        {
            let word = |at| {
                u16::from_be_bytes([
                    bytes.get(at).copied().unwrap_or(0),
                    bytes.get(at + 1).copied().unwrap_or(0),
                ])
            };
            let ports = (bytes[12] & 32 != 0).then(|| word(16)..=word(14));
            let delay = RandomState::new().hash_one(from) % 1000;
            let mut poll = Controller {
                ports,
                due: Some(now + Duration::from_millis(delay)),
                changes: (bytes[12] & 2 != 0).then_some(now + PERIOD + WAIT),
            };
            if let Some(previous) = self.polls.get(&from)
                && previous.due.is_some()
            {
                poll.due = previous.due;
                poll.ports = match (poll.ports, &previous.ports) {
                    (Some(a), Some(b)) => {
                        Some((*a.start()).min(*b.start())..=(*a.end()).max(*b.end()))
                    }
                    _ => None,
                };
            }
            self.polls.insert(from, poll);
            return false;
        }
        if own {
            return false;
        }
        if !bytes.starts_with(REPLY) {
            return true;
        }
        if let Some(target) = self.targets.get_mut(&from)
            && bytes.len() >= 207
        {
            let bind = bytes.get(211).copied().unwrap_or(0);
            let base = u16::from(bytes[18] & 127) << 8 | u16::from(bytes[19] & 15) << 4;
            let mut numbers = vec![];
            for i in 0..usize::from(bytes[173].min(4)) {
                for (bit, offset) in [(0x80, 190), (0x40, 186)] {
                    if bytes[174 + i] & bit != 0 {
                        numbers.push(base | u16::from(bytes[offset + i] & 15));
                    }
                }
            }
            target.replies.insert(bind, (now + PERIOD + WAIT, numbers));
        }
        false
    }

    pub(super) fn next(&self) -> Option<Instant> {
        self.next
            .into_iter()
            .chain(self.polls.values().filter_map(|poll| poll.due))
            .chain(
                self.targets
                    .values()
                    .flat_map(|target| target.replies.values().map(|(until, _)| *until)),
            )
            .min()
    }

    pub(super) fn subscribed(&self, peer: &SocketAddr, universe: u16) -> bool {
        self.targets.get(peer).is_some_and(|target| {
            target
                .replies
                .values()
                .any(|(_, ports)| ports.contains(&universe))
        })
    }

    pub(super) fn missing(&self, peer: &SocketAddr, universe: u16) -> bool {
        self.targets
            .get(peer)
            .is_some_and(|target| target.check <= Instant::now())
            && !self.subscribed(peer, universe)
    }

    pub(super) fn run(
        &mut self,
        socket: &UdpSocket,
        now: Instant,
        subscriptions: impl Iterator<Item = Subscription>,
    ) {
        for target in self.targets.values_mut() {
            target.replies.retain(|_, (until, _)| *until > now);
        }
        if self.next.is_some_and(|at| at <= now) {
            if self.targets.keys().any(|peer| !peer.ip().is_loopback()) {
                for ip in udp::broadcasts().into_iter().collect::<BTreeSet<_>>() {
                    let _ = socket.send_to(&poll(None), SocketAddr::from((ip, 6454)));
                }
            }
            for (&peer, target) in &self.targets {
                let _ = socket.send_to(&poll(Some(&target.ports)), peer);
            }
            self.next = Some(now + PERIOD);
        }
        self.polls
            .retain(|_, poll| poll.due.is_some() || poll.changes.is_some_and(|until| until > now));
        if self.polls.is_empty() {
            return;
        }
        let current: Vec<_> = subscriptions.collect();
        let changed = current != self.announced;
        self.announced = current;
        if !changed
            && self
                .polls
                .values()
                .all(|poll| poll.due.is_none_or(|due| due > now))
        {
            return;
        }
        let mut groups: Vec<Vec<Subscription>> = vec![];
        for &sub in &self.announced {
            if let Some(group) = groups.last_mut()
                && group.len() < 4
                && group[0].0 >> 4 == sub.0 >> 4
            {
                group.push(sub);
            } else {
                groups.push(vec![sub]);
            }
        }
        if groups.is_empty() {
            groups.push(vec![]);
        }
        for (&peer, poll) in &mut self.polls {
            if poll.due.map_or(!changed, |due| due > now) {
                continue;
            }
            poll.due = None;
            if let Some(ip) = local_ip(peer) {
                for (bind, group) in (1..=u8::MAX).zip(&groups) {
                    if poll
                        .ports
                        .as_ref()
                        .is_some_and(|r| !group.iter().any(|(n, ..)| r.contains(n)))
                    {
                        continue;
                    }
                    self.count = (self.count + 1) % 10000;
                    let packet = reply(ip, bind, self.count, group);
                    let _ = socket.send_to(&packet, peer);
                }
            }
        }
    }
}

fn local_ip(peer: SocketAddr) -> Option<Ipv4Addr> {
    let route = std::net::UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    route.connect(peer).ok()?;
    match route.local_addr().ok()?.ip() {
        IpAddr::V4(address) => Some(address),
        _ => None,
    }
}

fn poll(ports: Option<&Ports>) -> [u8; 18] {
    let mut bytes = [0; 18];
    bytes[..10].copy_from_slice(POLL);
    bytes[11] = 14;
    if let Some(range) = ports {
        bytes[12] = 32;
        bytes[14..16].copy_from_slice(&range.end().to_be_bytes());
        bytes[16..18].copy_from_slice(&range.start().to_be_bytes());
    }
    bytes
}

fn reply(ip: Ipv4Addr, bind: u8, count: u16, ports: &[Subscription]) -> [u8; 239] {
    let mut bytes = [0; 239];
    bytes[..10].copy_from_slice(REPLY);
    bytes[10..14].copy_from_slice(&ip.octets());
    bytes[14..16].copy_from_slice(&6454u16.to_le_bytes());
    bytes[20..22].copy_from_slice(&OEM_UNKNOWN.to_be_bytes());
    bytes[23] = 0x10;
    bytes[26..31].copy_from_slice(b"Gemma");
    bytes[44..49].copy_from_slice(b"Gemma");
    let report = format!("#0001 [{count:04}] Gemma");
    bytes[108..108 + report.len()].copy_from_slice(report.as_bytes());
    bytes[173] = ports.len() as u8;
    for (i, &(universe, live, merging)) in ports.iter().enumerate() {
        bytes[18] = (universe >> 8) as u8;
        bytes[19] = (universe >> 4) as u8 & 15;
        bytes[174 + i] = 0x80;
        bytes[182 + i] = u8::from(live) << 7 | u8::from(merging) << 3;
        bytes[190 + i] = universe as u8 & 15;
        bytes[213 + i] = 0x80;
    }
    bytes[200] = if ports.is_empty() { 1 } else { 2 };
    bytes[207..211].copy_from_slice(&ip.octets());
    bytes[211] = bind;
    bytes[212] = 8;
    bytes[227] = 44;
    bytes
}
