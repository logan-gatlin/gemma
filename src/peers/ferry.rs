use super::{
    book::Claim,
    clock::Offset,
    pump::Port,
    wire::{Beat, COUNT, HEARD, Item, LARGEST, instant, stamp},
};
use gemma::{Error, Graph, LiveGraph, Share};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::{Instant, SystemTime, UNIX_EPOCH},
};

#[derive(Default)]
struct Inputs {
    latest: BTreeMap<String, (u64, Item)>,
    dirty: BTreeSet<String>,
    sounds: Vec<(u64, Item)>,
    bytes: usize,
    audio: usize,
}

impl Inputs {
    fn accept(&mut self, from: u64, items: Vec<Item>) -> bool {
        let (mut bytes, mut audio, mut count, mut blocks) =
            (self.bytes, self.audio, self.latest.len(), self.sounds.len());
        for item in &items {
            if item.heard {
                audio += item.size();
                blocks += 1;
            } else {
                if let Some((_, last)) = self.latest.get(&item.id) {
                    bytes = bytes.saturating_sub(last.size());
                } else {
                    count += 1;
                }
                bytes += item.size();
            }
        }
        if bytes > LARGEST || audio > HEARD || count > COUNT || blocks > COUNT {
            return false;
        }
        (self.bytes, self.audio) = (bytes, audio);
        for item in items {
            if item.heard {
                self.sounds.push((from, item));
            } else {
                self.dirty.insert(item.id.clone());
                self.latest.insert(item.id.clone(), (from, item));
            }
        }
        true
    }

    fn drain(&mut self) -> Vec<(u64, Item)> {
        self.audio = 0;
        let changed = std::mem::take(&mut self.dirty);
        changed
            .into_iter()
            .filter_map(|id| self.latest.get(&id).cloned())
            .chain(std::mem::take(&mut self.sounds))
            .collect()
    }

    fn retain(&mut self, graph: &Graph, homes: &BTreeMap<String, Arc<Port>>, follows: bool) {
        let sources: BTreeSet<_> = graph
            .connections
            .iter()
            .map(|wire| (wire.from.node.as_str(), wire.from.port.as_str()))
            .collect();
        let sinks: BTreeSet<_> = graph
            .connections
            .iter()
            .map(|wire| (wire.to.node.as_str(), wire.to.port.as_str()))
            .collect();
        let keep = |from: u64, item: &Item| {
            if !follows && !homes.values().any(|port| port.id == from) {
                return false;
            }
            let Ok(key) = serde_json::from_str::<Vec<serde_json::Value>>(&item.id) else {
                return false;
            };
            let place = |i: usize| Some((key.get(i)?.as_str()?, key.get(i + 1)?.as_str()?));
            match key.len() {
                2 => place(0).is_some_and(|pair| sources.contains(&pair)),
                3 => {
                    follows
                        || key[1]
                            .as_str()
                            .is_some_and(|id| homes.get(id).is_some_and(|home| home.id == from))
                }
                6 => {
                    place(0).is_some_and(|pair| sinks.contains(&pair))
                        && place(2).is_some_and(|pair| sources.contains(&pair))
                }
                _ => false,
            }
        };
        self.latest.retain(|_, (from, item)| keep(*from, item));
        self.dirty.retain(|id| self.latest.contains_key(id));
        self.sounds.retain(|(from, item)| keep(*from, item));
        self.bytes = self.latest.values().map(|(_, item)| item.size()).sum();
        self.audio = self.sounds.iter().map(|(_, item)| item.size()).sum();
    }
}

type Wake = Box<dyn Fn() + Send>;

#[derive(Default)]
pub struct State {
    pub follows: bool,
    pub run: u64,
    pub beat: Option<Beat>,
    pub offset: Offset,
    pub homes: BTreeMap<String, Arc<Port>>,
    pub own: BTreeSet<String>,
    regrouped: bool,
    ports: Vec<Arc<Port>>,
    routes: HashMap<String, Arc<Port>>,
    inputs: Inputs,
    early: Inputs,
    ahead: u64,
    renews: bool,
    woken: bool,
    wake: Option<Wake>,
}

#[derive(Default)]
struct Shared {
    busy: AtomicBool,
    state: Mutex<State>,
}

#[derive(Clone, Default)]
pub struct Ferry(Arc<Shared>);

#[derive(Clone, Copy, Debug)]
pub struct Lead {
    pub run: u64,
    pub running: bool,
    pub rate: f64,
    pub origin: f64,
    pub anchor: Instant,
}

impl Lead {
    pub fn time(&self, now: Instant) -> f64 {
        let since = now.saturating_duration_since(self.anchor).as_secs_f64();
        self.origin + if self.running { since * self.rate } else { 0. }
    }
}

impl State {
    pub fn nudge(&mut self) {
        if let Some(wake) = self.wake.as_ref().filter(|_| !self.woken) {
            self.woken = true;
            wake();
        }
    }

    fn known(&self, from: u64) -> bool {
        self.homes.values().any(|port| port.id == from)
    }
}

impl Ferry {
    pub fn state(&self) -> MutexGuard<'_, State> {
        self.0.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn on_news(&self, wake: impl Fn() + Send + 'static) {
        self.state().wake = Some(Box::new(wake));
    }

    pub fn busy(&self) -> bool {
        self.0.busy.load(Ordering::Relaxed)
    }

    pub fn follows(&self) -> bool {
        self.busy() && self.state().follows
    }

    pub fn renews(&self) -> bool {
        self.busy() && self.state().renews
    }

    pub fn regrouped(&self) -> bool {
        self.busy() && self.state().regrouped
    }

    pub fn replan(&self) {
        self.regroup(&mut self.state());
    }

    pub fn assign(&self, homes: BTreeMap<String, Arc<Port>>, ports: Vec<Arc<Port>>) {
        let mut state = self.state();
        state.homes = homes;
        state.ports = ports;
        self.regroup(&mut state);
    }

    pub fn hold(&self, port: Arc<Port>) {
        let mut state = self.state();
        state.follows = true;
        state.homes = BTreeMap::from([(String::new(), port)]);
        self.0.busy.store(true, Ordering::Relaxed);
    }

    pub fn follow(&self, own: BTreeSet<String>) {
        let mut state = self.state();
        if state.own != own {
            state.own = own;
            self.regroup(&mut state);
        }
    }

    fn regroup(&self, state: &mut State) {
        state.regrouped = true;
        self.0.busy.store(true, Ordering::Relaxed);
        state.woken = false;
        state.nudge();
    }

    pub fn divide(&self, graph: &Graph, live: &LiveGraph) -> Share {
        let routes = live.routes();
        let mut state = self.state();
        state.regrouped = false;
        let State {
            inputs,
            homes,
            follows,
            ..
        } = &mut *state;
        inputs.retain(graph, homes, *follows);
        if state.follows {
            return Share::Only(state.own.clone());
        }
        let independent: BTreeSet<_> = graph
            .groups
            .iter()
            .filter(|g| g.independent)
            .map(|g| g.id.as_str())
            .collect();
        let mut all = BTreeSet::new();
        let mut held = BTreeSet::new();
        let mut next = Vec::new();
        for port in &state.ports {
            let groups: BTreeSet<_> = state
                .homes
                .iter()
                .filter(|(group, home)| port.id == home.id && independent.contains(group.as_str()))
                .map(|(id, _)| id.clone())
                .collect();
            all.extend(groups.iter().cloned());
            let nodes = graph
                .nodes
                .iter()
                .filter(|node| groups.contains(routes.owner(&node.id)))
                .map(|node| node.id.clone())
                .collect();
            let work = Claim { groups, nodes };
            if !work.covers(&port.wants()) {
                port.run(Claim::default());
            }
            let previous = port.claim();
            if !work.covers(&previous) {
                held.extend(previous.groups.difference(&work.groups).cloned());
                for node in previous.nodes.difference(&work.nodes) {
                    if live.interfaces().contains_key(node) {
                        held.insert(routes.owner(node).to_owned());
                    }
                }
            }
            next.push((port.clone(), work));
        }
        all.extend(held.iter().cloned());
        state.routes.clear();
        for (port, mut work) in next {
            work.groups.retain(|id| !held.contains(id));
            work.nodes
                .retain(|id| work.groups.contains(routes.owner(id)));
            state.routes.extend(
                work.groups
                    .iter()
                    .map(|group| (group.clone(), port.clone())),
            );
            port.run(work);
        }
        if state.homes.is_empty() && held.is_empty() {
            self.0.busy.store(false, Ordering::Relaxed);
            (state.run, state.beat) = (0, None);
        }
        match all.is_empty() {
            true => Share::Whole,
            false => Share::Without(all),
        }
    }

    pub fn pass(&self, live: &mut LiveGraph) -> Result<(), Error> {
        if !self.busy() {
            return Ok(());
        }
        let (renews, came) = {
            let mut state = self.state();
            state.woken = false;
            let came = state.inputs.drain();
            (std::mem::take(&mut state.renews), came)
        };
        if renews {
            live.renew()?;
        }
        if came.is_empty() {
            return Ok(());
        }
        let items = came.iter().map(|(_, item)| (&*item.id, item.heard));
        let data = came.iter().map(|(_, item)| &**item.data);
        live.arrive(&items.collect::<Vec<_>>(), &data.collect::<Vec<_>>())
    }

    pub fn collect(&self, live: &mut LiveGraph) {
        if !self.busy() {
            return;
        }
        let gifts = live.gifts();
        if gifts.is_empty() {
            return;
        }
        let mut state = self.state();
        if !state.follows && state.run == 0 {
            state.run = fresh(0);
        }
        let gifts = gifts
            .into_iter()
            .map(|gift| Item {
                id: gift.id,
                to: gift.to,
                heard: gift.heard,
                data: Arc::new(gift.data),
            })
            .collect::<Vec<_>>();
        Self::route(&state, None, &gifts);
    }

    fn route(state: &State, from: Option<u64>, items: &[Item]) {
        let mut batches = BTreeMap::new();
        for item in items {
            let ports: BTreeMap<_, _> = if state.follows {
                state.homes.values().map(|port| (port.id, port)).collect()
            } else {
                let to = item.to.iter().filter_map(|to| state.routes.get(to));
                to.map(|port| (port.id, port)).collect()
            };
            for (id, port) in ports {
                if Some(id) != from {
                    batches
                        .entry(id)
                        .or_insert_with(|| (port, vec![]))
                        .1
                        .push(item.clone());
                }
            }
        }
        for (port, items) in batches.into_values() {
            port.put(state.run, items);
        }
    }

    pub fn renew(&self, port: &Port) {
        let mut state = self.state();
        state.renews = true;
        let latest = state.inputs.latest.values();
        let values = latest.filter(|(from, item)| {
            *from != port.id
                && item
                    .to
                    .iter()
                    .any(|to| state.routes.get(to).is_some_and(|home| home.id == port.id))
        });
        port.put(state.run, values.map(|(_, item)| item.clone()).collect());
        state.nudge();
    }

    pub fn arrive(&self, port: u64, run: u64, items: Vec<Item>) {
        let mut state = self.state();
        if !state.known(port) || run < state.run || (!state.follows && run != state.run) {
            return;
        }
        let fits = if run > state.run {
            if run < state.ahead {
                return;
            }
            if run > state.ahead {
                state.ahead = run;
                state.early = Inputs::default();
            }
            state.early.accept(port, items)
        } else {
            if !state.follows {
                Self::route(&state, Some(port), &items);
            }
            state.inputs.accept(port, items)
        };
        if !fits && let Some(port) = state.homes.values().find(|p| p.id == port) {
            port.choke();
        }
        state.nudge();
    }

    pub fn stamp(&self) -> Option<i64> {
        let state = self.state();
        let now = stamp(Instant::now());
        if state.follows {
            now.checked_add(state.offset.get()?)
        } else {
            Some(now)
        }
    }

    pub fn tell(&self, running: bool, rate: f64, at: f64, when: Instant) {
        if !self.busy() {
            return;
        }
        let mut state = self.state();
        if state.follows {
            return;
        }
        if state.run == 0 {
            state.run = fresh(0);
        }
        let beat = Beat {
            run: state.run,
            running,
            rate,
            at,
            when: stamp(when),
        };
        if state.beat.replace(beat) != Some(beat) {
            state.homes.values().for_each(|port| port.told.ring());
        }
    }

    pub fn rerun(&self) {
        if !self.busy() {
            return;
        }
        let mut state = self.state();
        if state.follows {
            return;
        }
        state.run = fresh(state.run);
        state.beat = None;
        state.inputs = Inputs::default();
    }

    pub fn forgot(&self) {
        if !self.busy() {
            return;
        }
        let mut state = self.state();
        state.inputs.dirty = state.inputs.latest.keys().cloned().collect();
    }

    pub fn joined(&self, run: u64) {
        let mut state = self.state();
        if state.run != run {
            state.run = run;
            state.inputs = if state.ahead == run {
                std::mem::take(&mut state.early)
            } else {
                Inputs::default()
            };
            if state.ahead <= run {
                state.ahead = 0;
                state.early = Inputs::default();
            }
        }
    }

    pub fn leave(&self) {
        let mut state = self.state();
        *state = State {
            follows: true,
            wake: state.wake.take(),
            ..State::default()
        };
        self.0.busy.store(false, Ordering::Relaxed);
    }

    pub fn lead(&self) -> Option<Lead> {
        let state = self.state();
        let (beat, offset) = (state.beat?, state.offset.get()?);
        Some(Lead {
            run: beat.run,
            running: beat.running,
            rate: beat.rate,
            origin: beat.at,
            anchor: instant(beat.when.saturating_sub(offset)),
        })
    }

    pub fn beat(&self, beat: Beat) {
        let mut state = self.state();
        state.beat = Some(beat);
        state.woken = false;
        state.nudge();
    }
}

fn fresh(last: u64) -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let now = now.map_or(0, |now| now.as_micros() as u64);
    now.max(last + 1)
}
