mod inputs;

use super::{
    book::Claim,
    clock::Offset,
    direct::{Company, Mesh},
    pump::Port,
    wire::{Beat, Item, Origin, Owners, instant, stamp},
};
use gemma::{Error, Graph, LiveGraph, Share};
use inputs::Inputs;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::{Instant, SystemTime, UNIX_EPOCH},
};

type Wake = Box<dyn Fn() + Send>;

#[derive(Default)]
pub struct State {
    pub follows: bool,
    pub run: u64,
    pub beat: Option<Beat>,
    pub offset: Offset,
    pub homes: BTreeMap<String, Arc<Port>>,
    pub own: BTreeSet<String>,
    pub owners: Owners,
    pub traffic: BTreeMap<u64, BTreeSet<(String, String)>>,
    pub sending: BTreeMap<String, (String, Vec<String>)>,
    pub revision: u64,
    pub downstream: BTreeMap<String, BTreeMap<String, u8>>,
    serial: u64,
    withdrawn: BTreeSet<String>,
    regrouped: bool,
    ports: Vec<Arc<Port>>,
    pub routes: HashMap<String, Arc<Port>>,
    pub company: Company,
    pub mesh: Mesh,
    inputs: Inputs,
    early: Inputs,
    ahead: u64,
    pub renews: bool,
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
    pub fn install(&mut self, owners: Owners) {
        if self.owners == owners {
            return;
        }
        for owner in self.owners.keys() {
            if !owners.contains_key(owner) {
                self.withdrawn.insert(owner.clone());
            }
        }
        self.sending.retain(|_, (from, targets)| {
            targets.retain(|to| owners.contains_key(to));
            self.owners.get(from) == owners.get(from) && !targets.is_empty()
        });
        self.owners = owners;
        self.prune();
        self.refresh();
    }

    pub fn refresh(&mut self) {
        self.revision += 1;
        self.renews = true;
        self.nudge();
        self.notify();
    }

    pub fn origin(&mut self, owner: String, clear: bool) -> Option<Origin> {
        if !self.own.contains(&owner) {
            return None;
        }
        let generation = *self.owners.get(&owner)?;
        self.serial += 1;
        Some(Origin {
            owner,
            generation,
            order: self.serial,
            waited: 0,
            clear,
        })
    }

    fn prune(&mut self) {
        let keep = |item: &Item| {
            self.owners.get(&item.origin.owner) == Some(&item.origin.generation)
                && !self.own.contains(&item.origin.owner)
        };
        self.inputs.retain(keep);
        self.early.retain(keep);
    }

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

    pub fn follow(&self, own: BTreeSet<String>, owners: Owners) {
        let mut state = self.state();
        if state.own != own {
            state.own = own;
            self.regroup(&mut state);
        }
        state.install(owners);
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
        let previous = std::mem::take(&mut state.routes);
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
        let mut owners = Owners::new();
        let mut local = BTreeSet::new();
        for group in independent.into_iter().chain([""]) {
            if held.contains(group) {
                continue;
            }
            let port = state.routes.get(group).map(|p| p.id);
            if port.is_none() {
                local.insert(group.to_owned());
            }
            let same = previous.get(group).map(|p| p.id) == port;
            let generation = state
                .owners
                .get(group)
                .copied()
                .filter(|_| same)
                .unwrap_or_else(generation);
            owners.insert(group.to_owned(), generation);
        }
        state.own = local;
        state.install(owners);
        if state.homes.is_empty() && held.is_empty() {
            self.0.busy.store(false, Ordering::Relaxed);
            (state.run, state.beat) = (0, None);
        }
        match all.is_empty() {
            true => Share::Whole,
            false => Share::Without(all),
        }
    }

    pub fn downstream(&self, groups: &BTreeSet<String>) -> BTreeMap<String, BTreeMap<String, u8>> {
        let mut thin = BTreeMap::new();
        for port in &self.state().ports {
            port.downstream(&mut thin, groups);
        }
        thin
    }

    pub fn pass(&self, live: &mut LiveGraph) -> Result<(), Error> {
        if !self.busy() {
            return Ok(());
        }
        let (renews, came, removed, thin) = {
            let mut state = self.state();
            state.woken = false;
            let came = state.inputs.drain();
            let mut thin = state.downstream.clone();
            for port in state
                .ports
                .iter()
                .chain(state.homes.get(""))
                .chain(state.mesh.ports())
            {
                port.thin(&mut thin);
            }
            (
                std::mem::take(&mut state.renews),
                came,
                std::mem::take(&mut state.withdrawn),
                thin,
            )
        };
        live.thin(thin)?;
        if !removed.is_empty() {
            live.withdraw(&removed)?;
        }
        if renews {
            live.renew()?;
        }
        if came.is_empty() {
            return Ok(());
        }
        let items = came.iter().map(|item| {
            (
                &*item.id,
                item.heard,
                item.origin.generation,
                item.origin.order,
            )
        });
        let data = came.iter().map(|item| &**item.data);
        live.arrive(&items.collect::<Vec<_>>(), &data.collect::<Vec<_>>())
    }

    pub fn borders(&self, live: &mut LiveGraph) {
        let borders = live.borders().unwrap_or_default();
        let mut state = self.state();
        state.mesh.cables.clear();
        for (id, from, to) in borders.cables {
            state.mesh.cables.entry(id).or_default().insert(to, from);
        }
        state.mesh.listens = borders.listens;
        let State {
            mesh,
            own,
            inputs,
            early,
            ..
        } = &mut *state;
        let wanted = |item: &Item| mesh.wanted(own, item);
        inputs.retain(wanted);
        early.retain(wanted);
        state.notify();
    }

    pub fn collect(&self, live: &mut LiveGraph) {
        if !self.busy() {
            return;
        }
        let gifts = live.gifts();
        if gifts.is_empty() {
            return;
        }
        if gifts.iter().any(|gift| gift.id.starts_with("[\"listen\",")) {
            self.borders(live);
        }
        let mut state = self.state();
        if !state.follows && state.run == 0 {
            state.run = fresh(0);
        }
        let gifts = gifts
            .into_iter()
            .filter_map(|gift| {
                Some(Item {
                    origin: Origin {
                        waited: gift.waited,
                        ..state.origin(gift.owner, gift.clear)?
                    },
                    id: gift.id,
                    to: gift.to,
                    heard: gift.heard,
                    picture: gift.picture,
                    data: Arc::new(gift.data),
                })
            })
            .collect::<Vec<_>>();
        if state.follows {
            state.send(gifts);
        } else {
            for (port, batch) in Self::batches(&state, None, &gifts) {
                port.put(state.run, batch);
            }
        }
    }

    fn batches(state: &State, from: Option<u64>, items: &[Item]) -> Vec<(Arc<Port>, Vec<Item>)> {
        let mut batches = BTreeMap::new();
        for item in items {
            let ports: BTreeMap<_, _> = if item.listens() {
                state.homes.values().map(|port| (port.id, port)).collect()
            } else {
                let to = item.to.iter().filter_map(|to| state.routes.get(to));
                to.map(|port| (port.id, port)).collect()
            };
            for (id, port) in ports {
                if Some(id) != from {
                    let mut item = item.clone();
                    if item.picture {
                        item.to
                            .retain(|to| state.routes.get(to).is_some_and(|p| p.id == id));
                    }
                    batches
                        .entry(id)
                        .or_insert_with(|| (port.clone(), vec![]))
                        .1
                        .push(item);
                }
            }
        }
        batches.into_values().collect()
    }

    pub fn renew(&self) {
        let mut state = self.state();
        state.renews = true;
        state.nudge();
    }

    pub fn arrive(&self, port: u64, run: u64, items: &[Item]) -> bool {
        let mut state = self.state();
        let direct = !state.known(port);
        if run < state.run || (run != state.run && (direct || !state.follows)) {
            return true;
        }
        let Some(source) = (!direct)
            .then_some(None)
            .or_else(|| state.mesh.sender(port, run).map(Some))
        else {
            return true;
        };
        let mut accepted = Vec::new();
        let mut forward = Vec::new();
        for item in items {
            let owner = &item.origin.owner;
            if state.owners.get(owner) != Some(&item.origin.generation) || state.own.contains(owner)
            {
                continue;
            }
            if let Some(groups) = source {
                if !groups.contains(owner) || item.listens() {
                    continue;
                }
            } else if !state.follows {
                if state.routes.get(owner).is_none_or(|home| home.id != port) {
                    continue;
                }
                forward.push(item.clone());
            }
            if !matches!(item.signal(), Some(("handoff", ..)))
                && state.mesh.wanted(&state.own, item)
            {
                accepted.push(item.clone());
            }
        }
        let ahead = run > state.run;
        if ahead && run < state.ahead {
            return true;
        }
        if ahead && run > state.ahead {
            state.ahead = run;
            state.early = Inputs::default();
        }
        let sounds = items.first().is_some_and(|item| item.heard);
        let batches = Self::batches(&state, Some(port), &forward);
        if sounds && batches.iter().any(|(port, batch)| !port.room(run, batch)) {
            return false;
        }
        let wake = !accepted.is_empty();
        let queue = if ahead {
            &mut state.early
        } else {
            &mut state.inputs
        };
        if !queue.accept(accepted) {
            if sounds {
                return false;
            }
            if let Some(port) = state.homes.values().find(|p| p.id == port) {
                port.choke();
            }
        }
        if direct && sounds {
            state.mesh.received(port, items.len());
        } else if !state.follows {
            for (port, batch) in batches {
                port.put(run, batch);
            }
        } else if !direct {
            for item in items {
                if state.owners.get(&item.origin.owner) == Some(&item.origin.generation) {
                    state.mesh.mark(item);
                }
            }
        }
        if wake {
            state.nudge();
        }
        true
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
        state.inputs.refresh();
    }

    pub fn joined(&self, run: u64) {
        let mut state = self.state();
        if state.run != run {
            state.run = run;
            state.mesh.restart();
            state.sending.clear();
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

pub fn generation() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}
