use super::{
    ferry::{Ferry, State, generation},
    key::{self, Key, Own},
    lead::within,
    pump::{Bell, Port},
    wire::{self, Beat, COUNT, HEARD, Item, Owners, Word},
};
use quinn::{Connection, Endpoint, RecvStream, SendStream};
use serde::{Deserialize, Serialize};
use smol::{Timer, future};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, VecDeque},
    net::SocketAddr,
    sync::Arc,
    time::{Duration, Instant},
};

pub(super) const LINKS: usize = 4;
const PATIENCE: Duration = Duration::from_millis(400);
const RETRY: Duration = Duration::from_secs(2);
const PULSE: Duration = Duration::from_millis(40);
const SYNC: Duration = Duration::from_millis(250);
const MISSED: Duration = Duration::from_millis(160);

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Peer {
    key: Key,
    place: SocketAddr,
    session: [u8; 32],
    groups: BTreeSet<String>,
}

pub type Company = BTreeMap<u64, Peer>;

pub struct Joined<'a> {
    ferry: &'a Ferry,
    id: u64,
    key: Key,
    place: SocketAddr,
    session: [u8; 32],
    last: Vec<Peer>,
    revision: u64,
    resuming: bool,
}

impl<'a> Joined<'a> {
    pub fn new(ferry: &'a Ferry, port: &Port, key: Key, line: &Connection) -> Self {
        Self {
            ferry,
            id: port.id,
            key,
            place: line.remote_address(),
            session: key::random(),
            last: vec![],
            revision: 0,
            resuming: false,
        }
    }

    pub fn resume(&mut self, session: [u8; 32]) {
        self.session = session;
        self.resuming = true;
    }

    pub fn session(&self) -> [u8; 32] {
        self.session
    }

    pub fn prepare(&self, groups: &BTreeSet<String>, replace: bool) -> Owners {
        let mut state = self.ferry.state();
        if replace {
            let mut owners = state.owners.clone();
            for group in groups {
                if state
                    .routes
                    .get(group)
                    .is_some_and(|port| port.id == self.id)
                {
                    owners.insert(group.clone(), generation());
                }
            }
            state.install(owners);
        }
        state.owners.clone()
    }

    pub fn applied(&self, groups: &BTreeSet<String>, replace: bool) {
        let mut state = self.ferry.state();
        let peer = Peer {
            key: self.key,
            place: self.place,
            session: self.session,
            groups: groups.clone(),
        };
        if replace || state.company.get(&self.id) != Some(&peer) {
            state.company.insert(self.id, peer);
            state.refresh();
        }
    }

    pub fn introduce(&mut self) -> Option<Word> {
        let state = self.ferry.state();
        if !state.company.contains_key(&self.id)
            || self.resuming
                && state.routes.contains_key("")
                && state
                    .routes
                    .values()
                    .any(|port| !state.company.contains_key(&port.id))
        {
            return None;
        }
        self.resuming = false;
        let peers = state.neighbours(self.id);
        if self.last == peers && self.revision == state.revision {
            return None;
        }
        self.revision = state.revision;
        self.last.clone_from(&peers);
        Some(Word::Peers {
            keep: state.routes.contains_key(""),
            owners: state.owners.clone(),
            session: self.session,
            peers,
        })
    }
}

impl Drop for Joined<'_> {
    fn drop(&mut self) {
        let mut state = self.ferry.state();
        if state.homes.contains_key("") && state.routes.values().any(|port| port.id == self.id) {
            return;
        }
        state.traffic.remove(&self.id);
        if state.company.remove(&self.id).is_some() {
            state.notify();
        }
    }
}

struct Permit {
    peer: Peer,
    local: [u8; 32],
    stop: Bell,
    marked: Bell,
}

struct Route {
    permit: Arc<Permit>,
    ready: bool,
    line: Connection,
    port: Arc<Port>,
    pending: VecDeque<(Instant, Item)>,
    bytes: usize,
    sent: u64,
    arrived: u64,
    run: u64,
}

impl Drop for Route {
    fn drop(&mut self) {
        self.line.close(0u32.into(), b"");
    }
}

#[derive(Default)]
pub struct Mesh {
    permits: BTreeMap<Key, Arc<Permit>>,
    links: BTreeMap<u64, Route>,
    markers: BTreeMap<Key, [u64; 2]>,
    pub cables: HashMap<String, BTreeMap<String, String>>,
    pub listens: BTreeMap<String, BTreeSet<String>>,
}

impl Drop for Mesh {
    fn drop(&mut self) {
        for permit in self.permits.values() {
            permit.stop.ring();
        }
    }
}

impl Ferry {
    pub(super) fn parts(&self) -> BTreeMap<String, super::watch::Target> {
        let state = self.state();
        state
            .company
            .values()
            .chain(state.mesh.permits.values().map(|permit| &permit.peer))
            .flat_map(|peer| {
                peer.groups
                    .iter()
                    .map(|id| (id.clone(), (peer.key, peer.place)))
            })
            .collect()
    }
}

impl Mesh {
    pub fn ready(&self) -> Option<BTreeSet<Key>> {
        let connected = self
            .links
            .values()
            .filter(|link| link.ready)
            .map(|link| link.permit.peer.key)
            .collect::<BTreeSet<_>>();
        self.permits
            .keys()
            .all(|key| connected.contains(key))
            .then_some(connected)
    }

    pub fn peers(&self) -> Vec<Peer> {
        self.permits
            .values()
            .map(|permit| permit.peer.clone())
            .collect()
    }

    pub fn ports(&self) -> impl Iterator<Item = &Arc<Port>> {
        self.links.values().map(|route| &route.port)
    }

    pub fn restart(&mut self) {
        self.links.clear();
        self.markers.clear();
    }

    pub fn mark(&mut self, item: &Item) -> bool {
        let Some(("handoff", group, marker)) = item.signal() else {
            return false;
        };
        if let Some(marker) = marker.as_u64()
            && let Some(permit) = self
                .permits
                .values()
                .find(|permit| permit.peer.groups.contains(&group))
        {
            self.markers.entry(permit.peer.key).or_default()[item.heard as usize] = marker;
            permit.marked.ring();
        }
        true
    }

    pub fn wanted(&self, own: &BTreeSet<String>, item: &Item) -> bool {
        if let Some(targets) = self.cables.get(&item.id) {
            return !item.origin.clear
                && item
                    .to
                    .iter()
                    .any(|to| own.contains(to) && targets.get(to) == Some(&item.origin.owner));
        }
        match item.signal() {
            Some(("listen", ..)) => !item.heard,
            Some(("channel", _, name)) => name.as_str().is_some_and(|name| {
                item.to.iter().any(|to| {
                    own.contains(to)
                        && self
                            .listens
                            .get(to)
                            .is_some_and(|names| names.contains(name) || names.contains("channel:"))
                })
            }),
            _ => false,
        }
    }

    pub fn sender(&self, port: u64, run: u64) -> Option<&BTreeSet<String>> {
        let route = self.links.get(&port)?;
        (route.run == run).then_some(&route.permit.peer.groups)
    }

    pub fn received(&mut self, port: u64, sounds: usize) {
        if sounds > 0
            && let Some(route) = self.links.get_mut(&port)
        {
            route.arrived += sounds as u64;
            route.port.told.ring();
        }
    }
}

impl State {
    fn detached(&self) -> bool {
        self.keep && self.beat.is_none() && self.solo.is_some()
    }

    fn neighbours(&self, id: u64) -> Vec<Peer> {
        let mut pairs = BTreeSet::new();
        let mut connect = |from: &String, to: &String| {
            let port = |group: &String| {
                let id = self.routes.get(group)?.id;
                self.company.get(&id)?.groups.contains(group).then_some(id)
            };
            if let (Some(a), Some(b)) = (port(from), port(to))
                && a != b
            {
                pairs.insert((a.min(b), a.max(b)));
            }
        };
        for targets in self.mesh.cables.values() {
            for (to, from) in targets {
                connect(from, to);
            }
        }
        for (via, paths) in &self.traffic {
            for (from, to) in paths {
                if self.routes.get(from).is_some_and(|p| p.id == *via) {
                    connect(from, to);
                }
            }
        }
        let mut spare = BTreeSet::new();
        if let Some(root) = self.routes.get("")
            && self.company.contains_key(&root.id)
        {
            for other in self.company.keys().copied().filter(|&peer| peer != root.id) {
                spare.insert((root.id.min(other), root.id.max(other)));
            }
        }
        spare.retain(|pair| !pairs.contains(pair));
        let mut degrees = BTreeMap::<u64, usize>::new();
        let mut peers = vec![];
        for (a, b) in pairs.into_iter().chain(spare) {
            if degrees.get(&a).copied().unwrap_or(0) >= LINKS
                || degrees.get(&b).copied().unwrap_or(0) >= LINKS
            {
                continue;
            }
            *degrees.entry(a).or_default() += 1;
            *degrees.entry(b).or_default() += 1;
            if a != id && b != id {
                continue;
            }
            let other = if a == id { b } else { a };
            let mut peer = self.company[&other].clone();
            peer.groups
                .retain(|g| self.routes.get(g).is_some_and(|p| p.id == other));
            peers.push(peer);
        }
        peers
    }

    pub fn send(&mut self, items: Vec<Item>) {
        let Some(relay) = self.homes.get("").cloned() else {
            return;
        };
        let run = self.run;
        for item in &items {
            if !matches!(item.signal(), Some(("channel", ..))) {
                continue;
            }
            if item.origin.clear {
                if self.sending.remove(&item.id).is_some() {
                    relay.told.ring();
                }
            } else if self
                .sending
                .get(&item.id)
                .is_none_or(|(_, to)| *to != item.to)
            {
                self.sending.insert(
                    item.id.clone(),
                    (item.origin.owner.clone(), item.to.clone()),
                );
                relay.told.ring();
            }
        }
        if self.mesh.links.is_empty() {
            relay.put(run, items);
            return;
        }
        let mut rest = Vec::new();
        let mut batches: BTreeMap<u64, Vec<Item>> = BTreeMap::new();
        for item in &items {
            if item.listens() {
                if self.detached() {
                    for (&id, route) in &self.mesh.links {
                        if route.run == run {
                            batches.entry(id).or_default().push(item.clone());
                        }
                    }
                } else {
                    rest.push(item.clone());
                }
                continue;
            }
            let mut left = item.clone();
            left.to.retain(|to| {
                let Some((&id, _)) = self
                    .mesh
                    .links
                    .iter()
                    .find(|(_, r)| r.run == run && r.permit.peer.groups.contains(to))
                else {
                    return true;
                };
                let batch = batches.entry(id).or_default();
                if batch
                    .last()
                    .is_some_and(|prior| Arc::ptr_eq(&prior.data, &item.data))
                {
                    batch.last_mut().unwrap().to.push(to.clone());
                } else {
                    batch.push(Item {
                        to: vec![to.clone()],
                        ..item.clone()
                    });
                }
                false
            });
            if !left.to.is_empty() {
                rest.push(left);
            }
        }
        for (id, batch) in batches {
            let route = self.mesh.links.get_mut(&id).unwrap();
            let sounds = batch.iter().filter(|item| item.heard);
            let bytes: usize = sounds.clone().map(Item::size).sum();
            if route.bytes + bytes > HEARD
                || route.pending.len() + sounds.clone().count() > COUNT
                || !route.port.put(run, batch.clone())
            {
                self.disconnect(id);
                relay.replay(run, batch.into_iter().filter(|item| item.heard));
                continue;
            }
            route.bytes += bytes;
            for item in sounds {
                route.sent += 1;
                route.pending.push_back((Instant::now(), item.clone()));
            }
        }
        if !rest.is_empty() {
            relay.put(run, rest);
        }
    }

    pub fn notify(&self) {
        for port in self.homes.values() {
            port.told.ring();
        }
    }

    pub fn disconnect(&mut self, id: u64) {
        if let Some(mut route) = self.mesh.links.remove(&id) {
            if self.run == route.run
                && let Some(relay) = self.homes.get("")
            {
                relay.replay(
                    self.run,
                    route
                        .pending
                        .drain(..)
                        .filter(|(at, _)| at.elapsed() <= super::pump::LIVE)
                        .map(|(_, item)| item),
                );
            }
            self.renews = true;
            self.nudge();
        }
    }

    fn permits(&self, permit: &Arc<Permit>) -> bool {
        self.mesh
            .permits
            .get(&permit.peer.key)
            .is_some_and(|now| Arc::ptr_eq(now, permit))
    }
}

impl Ferry {
    pub fn introduce(
        &self,
        endpoint: &Endpoint,
        own: &'static Own,
        local: [u8; 32],
        peers: Vec<Peer>,
    ) {
        let mut state = self.state();
        let mut old = std::mem::take(&mut state.mesh.permits);
        for peer in peers.into_iter().take(LINKS) {
            let key = peer.key;
            if key == own.key
                || state.mesh.permits.contains_key(&key)
                || peer.groups.is_empty()
                || !peer.groups.is_disjoint(&state.own)
            {
                continue;
            }
            if let Some(permit) = old.remove(&key) {
                if permit.peer == peer && permit.local == local {
                    state.mesh.permits.insert(key, permit);
                    continue;
                }
                permit.stop.ring();
                state.mesh.markers.remove(&key);
            }
            let permit = Arc::new(Permit {
                peer,
                local,
                stop: Bell::default(),
                marked: Bell::default(),
            });
            state.mesh.permits.insert(key, permit.clone());
            if own.key < key {
                let (ferry, endpoint) = (self.clone(), endpoint.clone());
                smol::spawn(async move {
                    let calls = async {
                        loop {
                            ferry.call(&endpoint, own, &permit).await;
                            Timer::after(RETRY).await;
                        }
                    };
                    future::or(permit.stop.wait(), calls).await;
                })
                .detach();
            }
        }
        let mesh = &mut state.mesh;
        mesh.markers.retain(|key, _| mesh.permits.contains_key(key));
        for permit in old.values() {
            permit.stop.ring();
        }
        let removed: Vec<_> = state
            .mesh
            .links
            .iter()
            .filter(|(_, r)| !state.permits(&r.permit))
            .map(|(&id, _)| id)
            .collect();
        for id in removed {
            state.disconnect(id);
        }
    }

    async fn call(&self, endpoint: &Endpoint, own: &Own, permit: &Arc<Permit>) -> Option<()> {
        let marker = u64::from_le_bytes(key::random()[..8].try_into().ok()?);
        let connect = async {
            let config = own.calls(Some(permit.peer.key)).ok()?;
            let line = endpoint
                .connect_with(config, permit.peer.place, "gemma")
                .ok()?
                .await
                .ok()?;
            let (mut send, mut read) = line.open_bi().await.ok()?;
            let hello = Word::Across {
                from: permit.local,
                to: permit.peer.session,
                marker,
            };
            wire::say(&mut send, &hello).await?;
            let Word::Ready = wire::greeting(&mut read).await? else {
                return None;
            };
            Some((line, send, read))
        };
        let (line, send, read) = within(PATIENCE, connect).await??;
        self.link(permit, marker, line, send, read).await
    }

    pub async fn answer(
        &self,
        own: Key,
        hello: Word,
        line: Connection,
        mut send: SendStream,
        read: RecvStream,
    ) -> Option<()> {
        let Word::Across { from, to, marker } = hello else {
            return None;
        };
        let key = Key::of(&line)?;
        let permit = self.state().mesh.permits.get(&key)?.clone();
        if key >= own || permit.local != to || permit.peer.session != from {
            return None;
        }
        key::confirmed(&line);
        wire::say(&mut send, &Word::Ready).await?;
        self.link(&permit, marker, line, send, read).await
    }

    async fn link(
        &self,
        permit: &Arc<Permit>,
        marker: u64,
        line: Connection,
        mut send: SendStream,
        mut read: RecvStream,
    ) -> Option<()> {
        let port = Arc::new(Port::default());
        let id = port.id;
        {
            let mut state = self.state();
            if !state.permits(permit)
                || state
                    .mesh
                    .links
                    .values()
                    .any(|r| r.permit.peer.key == permit.peer.key)
            {
                return None;
            }
            let run = state.run;
            let owner = state.own.first()?.clone();
            let item = Item {
                id: serde_json::to_string(&("handoff", &owner, marker)).ok()?,
                origin: state.origin(owner, false)?,
                to: vec![permit.peer.groups.first()?.clone()],
                heard: true,
                picture: false,
                data: Arc::new(vec![1]),
            };
            let value = Item {
                heard: false,
                ..item.clone()
            };
            let relay = state.homes.get("")?;
            if !state.detached() && (relay.catching_up() || !relay.put(run, vec![value, item])) {
                return None;
            }
            port.open();
            state.mesh.links.insert(
                id,
                Route {
                    permit: permit.clone(),
                    ready: false,
                    line: line.clone(),
                    port: port.clone(),
                    pending: VecDeque::new(),
                    bytes: 0,
                    sent: 0,
                    arrived: 0,
                    run,
                },
            );
        }
        let marked = async {
            loop {
                if self.state().detached()
                    || self.state().mesh.markers.get(&permit.peer.key) == Some(&[marker; 2])
                {
                    return;
                }
                permit.marked.wait().await;
            }
        };
        let reads = async {
            loop {
                let (n, beat) =
                    within(MISSED, wire::read::<(u64, Option<Beat>)>(&mut read, 256)).await??;
                let mut state = self.state();
                let route = state.mesh.links.get_mut(&id)?;
                let held = usize::try_from(route.sent.checked_sub(n)?).ok()?;
                while route.pending.len() > held {
                    let (_, item) = route.pending.pop_front()?;
                    route.bytes -= item.size();
                }
                if route
                    .pending
                    .front()
                    .is_some_and(|(at, _)| at.elapsed() > MISSED)
                {
                    return None;
                }
                if let Some(beat) = beat
                    && permit.peer.groups.contains("")
                    && state.detached()
                    && let Some(lead) = &mut state.solo
                {
                    if beat.run == 0
                        || !(1e-6..=1e6).contains(&beat.rate)
                        || !(0.0..=1e12).contains(&beat.at)
                    {
                        return None;
                    }
                    lead.align(beat, Instant::now(), line.rtt() / 2);
                    state.nudge();
                }
            }
        };
        let writes = async {
            let mut next = Instant::now();
            loop {
                let message = {
                    let state = self.state();
                    let now = Instant::now();
                    let beat = if now >= next && state.detached() && state.own.contains("") {
                        next = now + SYNC;
                        state.solo.map(|lead| lead.beat(now))
                    } else {
                        None
                    };
                    (state.mesh.links.get(&id)?.arrived, beat)
                };
                wire::say(&mut send, &message).await?;
                future::or(port.told.wait(), async {
                    Timer::after(PULSE).await;
                })
                .await;
            }
        };
        let pumps = async {
            within(PATIENCE, marked).await?;
            self.state().mesh.links.get_mut(&id)?.ready = true;
            port.pump(self, &line, |_| async { None }).await;
            None::<()>
        };
        future::or(pumps, future::or(reads, writes)).await;
        self.state().disconnect(id);
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_communicating_peers_share_the_link_budget() {
        let mut state = State::default();
        for i in 0..LINKS + 3 {
            let group = i.to_string();
            let port = Arc::new(Port::default());
            state.company.insert(
                port.id,
                Peer {
                    key: Key([i as u8; 32]),
                    place: "127.0.0.1:1".parse().unwrap(),
                    session: [0; 32],
                    groups: BTreeSet::from([group.clone()]),
                },
            );
            state.routes.insert(group, port);
        }
        let hub = state.routes["0"].id;
        assert!(state.neighbours(hub).is_empty());
        state
            .traffic
            .insert(hub, BTreeSet::from([("0".into(), "1".into())]));
        assert_eq!(state.neighbours(hub).len(), 1);
        state.mesh.cables.insert(
            "wire".into(),
            (2..LINKS + 2)
                .map(|i| (i.to_string(), "0".into()))
                .collect(),
        );
        assert_eq!(state.neighbours(hub).len(), LINKS);
        assert_eq!(
            state
                .company
                .keys()
                .filter(|&&id| id != hub && !state.neighbours(id).is_empty())
                .count(),
            LINKS
        );
    }

    #[test]
    fn introduced_peers_can_only_feed_their_own_wires_and_wanted_channels() {
        let mut mesh = Mesh::default();
        let own = BTreeSet::from(["sink".to_owned()]);
        let mut item = Item {
            origin: wire::Origin {
                owner: "source".into(),
                ..Default::default()
            },
            id: r#"["node","out"]"#.to_owned(),
            to: vec!["sink".to_owned()],
            picture: false,
            data: Arc::new(vec![1]),
            heard: false,
        };
        mesh.cables.insert(
            item.id.clone(),
            BTreeMap::from([("sink".to_owned(), "source".to_owned())]),
        );
        assert!(mesh.wanted(&own, &item));
        item.origin.owner = "other".into();
        assert!(!mesh.wanted(&own, &item));
        item.origin.owner = "source".into();
        assert!(!mesh.wanted(&BTreeSet::new(), &item));
        item.id = r#"["channel","source","channel:air"]"#.to_owned();
        assert!(!mesh.wanted(&own, &item));
        mesh.listens.insert(
            "sink".to_owned(),
            BTreeSet::from(["channel:air".to_owned()]),
        );
        assert!(mesh.wanted(&own, &item));
        item.id = r#"["channel","source","channel:else"]"#.to_owned();
        assert!(!mesh.wanted(&own, &item));
    }
}
