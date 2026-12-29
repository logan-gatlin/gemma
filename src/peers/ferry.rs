mod inputs;

use super::{
    book::{Book, Claim, Handoff},
    clock::Offset,
    direct::{Company, Mesh},
    key::Key,
    pump::Port,
    wire::{Beat, Item, Memories, Origin, Owners, Playing, instant, stamp},
};
use gemma::{Error, Graph, LiveGraph, Share};
use inputs::Inputs;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

type Wake = Box<dyn Fn() + Send>;

#[derive(Default)]
pub struct State {
    pub follows: bool,
    pub run: u64,
    pub beat: Option<Beat>,
    pub offset: Offset,
    pub keep: bool,
    pub session: [u8; 32],
    pub screens: BTreeSet<String>,
    pub solo: Option<Lead>,
    waiting: Option<Key>,
    resume: Option<Lead>,
    pub homes: BTreeMap<String, Arc<Port>>,
    pub own: BTreeSet<String>,
    pub returned: Memories,
    pub receipt: Option<(String, u64)>,
    pub returning: Option<Return>,
    pub handoff: Handoff,
    pub keeper: Option<u64>,
    pub project: String,
    pub failed: Option<String>,
    pub sound_delays: BTreeMap<String, u32>,
    pub owners: Owners,
    pub traffic: BTreeMap<u64, BTreeSet<(String, String)>>,
    pub sending: BTreeMap<String, (String, Vec<String>)>,
    pub revision: u64,
    pub downstream: BTreeMap<String, BTreeMap<String, u8>>,
    withdrawn: BTreeSet<String>,
    regrouped: bool,
    ports: Vec<Arc<Port>>,
    pub routes: HashMap<String, Arc<Port>>,
    pub company: Company,
    pub mesh: Mesh,
    inputs: Inputs,
    early: Inputs,
    ahead: u64,
    pub retry: BTreeSet<String>,
    pub renews: bool,
    woken: bool,
    wake: Option<Wake>,
}

pub struct Return {
    pub port: Arc<Port>,
    pub number: u64,
    pub stepped: bool,
    pub since: Instant,
}

#[derive(Default)]
struct Shared {
    movies: super::video::Movies,
    busy: AtomicBool,
    moving: Mutex<()>,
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

    pub fn beat(&self, now: Instant) -> Beat {
        Beat {
            run: self.run,
            running: self.running,
            rate: self.rate,
            at: self.time(now),
            when: 0,
        }
    }

    pub fn align(&mut self, beat: Beat, now: Instant, travel: Duration) {
        let target = beat.at
            + if beat.running {
                travel.as_secs_f64() * beat.rate
            } else {
                0.
            };
        if self.run == beat.run && self.running && beat.running && self.rate == beat.rate {
            let error = (target - self.time(now)) * 1e9;
            self.origin += super::clock::correction(error) / 1e9;
        } else {
            *self = Self {
                run: beat.run,
                running: beat.running,
                rate: beat.rate,
                origin: target,
                anchor: now,
            };
        }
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
        if self.follows && self.own.contains("") && !self.owners.keys().eq(owners.keys()) {
            self.regrouped = true;
        }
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
        Some(Origin {
            owner,
            generation,
            order: number().ok()?,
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
    pub fn movies(&self) -> &super::video::Movies {
        &self.0.movies
    }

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

    pub fn select(&self, project: String, handoff: Handoff, keeper: Option<u64>) {
        let mut state = self.state();
        if let Some(prior) = state.returning.take() {
            prior.port.release.ring();
            state.returned.clear();
        }
        state.project = project;
        state.handoff = handoff;
        state.keeper = keeper;
        state.failed = None;
    }

    pub fn started(
        &self,
        port: Option<(&Port, u64)>,
        screens: BTreeSet<String>,
    ) -> Result<(), String> {
        let mut state = self.state();
        if !state.handoff.pending() {
            return Ok(());
        }
        let to = state.handoff.to;
        match port {
            Some((port, ticket))
                if to.is_some()
                    && state.homes.get("").is_some_and(|p| p.id == port.id)
                    && port.ticket() == ticket => {}
            None if to.is_none()
                && state.own.contains("")
                && state.returning.as_ref().is_some_and(|r| r.stepped)
                && state.handoff.screens.is_subset(&screens) => {}
            _ => return Ok(()),
        }
        let mut confirmed = None;
        Book::change(|book| {
            if let Some(next) = book.handoffs.get_mut(&state.project)
                && next.confirm(state.handoff.number, to)
            {
                next.screens = screens;
                confirmed = Some(next.clone());
            }
        })?;
        let Some(home) = confirmed else {
            return Err("The show has moved again.".into());
        };
        state.handoff = home;
        state.keeper = port.map(|(p, _)| p.id);
        for port in &state.ports {
            port.release.ring();
        }
        self.regroup(&mut state);
        Ok(())
    }

    pub fn returning(&self) -> Option<BTreeSet<String>> {
        if !self.busy() {
            return None;
        }
        let state = self.state();
        (state.handoff.to.is_none() && state.handoff.pending() && state.returning.is_some())
            .then(|| state.handoff.screens.clone())
    }

    pub fn stepped(&self) {
        if !self.busy() {
            return;
        }
        let mut state = self.state();
        if !state.regrouped
            && state.own.contains("")
            && let Some(back) = &mut state.returning
        {
            back.stepped = true;
        }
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

    fn plan(&self, graph: &Graph, live: &LiveGraph) -> Share {
        let routes = live.routes();
        let mut state = self.state();
        state.regrouped = false;
        if state.follows {
            if state.own.contains("") {
                let elsewhere = state.owners.keys().filter(|id| !state.own.contains(*id));
                return Share::Without(elsewhere.cloned().collect());
            }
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
                .filter(|(group, home)| {
                    port.id == home.id && (group.is_empty() || independent.contains(group.as_str()))
                })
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
            if previous.groups.contains("") && work.groups.contains("") {
                held.extend(previous.groups.difference(&work.groups).cloned());
            } else if !work.covers(&previous)
                && !state
                    .returning
                    .as_ref()
                    .is_some_and(|r| r.port.id == port.id)
                && (!previous.groups.contains("")
                    || state.keeper == Some(port.id) && !state.handoff.staging())
            {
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
            let prior = port.planned();
            let delay =
                state.handoff.staging() && work.groups.contains("") && !prior.groups.contains("");
            for group in &work.groups {
                if !delay || prior.groups.contains(group) {
                    state.routes.insert(group.clone(), port.clone());
                }
                if state.handoff.staging() && state.keeper.is_none() && work.groups.contains("") {
                    all.remove(group);
                }
            }
            port.run(work);
        }
        let mut owners = Owners::new();
        let mut local = BTreeSet::new();
        for group in independent.into_iter().chain([""]) {
            if held.contains(group) {
                continue;
            }
            let port = state.routes.get(group).map(|p| p.id);
            if !all.contains(group) {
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
        let active: BTreeSet<_> = state.routes.values().map(|port| port.id).collect();
        state.company.retain(|port, _| active.contains(port));
        state.traffic.retain(|port, _| active.contains(port));
        state.own = local;
        state.install(owners);
        if state.homes.is_empty() && held.is_empty() && state.returning.is_none() {
            self.0.movies.clear();
            self.0.busy.store(false, Ordering::Relaxed);
            (state.run, state.beat) = (0, None);
        }
        match all.is_empty() {
            true => Share::Whole,
            false => Share::Without(all),
        }
    }

    pub fn cancel(&self, port: &Port) {
        let _moving = self.0.moving.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(memories) = port.cancel() {
            let mut state = self.state();
            if !state.handoff.staging() {
                state.returned.extend(memories);
            }
            self.regroup(&mut state);
        }
    }

    pub fn divide(&self, graph: &Graph, live: &mut LiveGraph) -> Result<bool, Error> {
        let _moving = self.0.moving.lock().unwrap_or_else(PoisonError::into_inner);
        let share = self.plan(graph, live);
        let (root, staging, mut returned, receipt) = {
            let mut state = self.state();
            if state.follows {
                drop(state);
                return live.share(share, graph);
            }
            let mut root = state.routes.get("").cloned();
            if state.handoff.staging()
                && let Some(keeper) = state.keeper
                && state.returning.is_none()
                && let Some(old) = state.ports.iter().find(|port| port.id == keeper)
            {
                old.release.ring();
                root = None;
            }
            (
                root,
                state.handoff.staging(),
                std::mem::take(&mut state.returned),
                state.receipt.take(),
            )
        };
        returned.retain(|node, _| live.interfaces().contains_key(node));
        let mut memories = Memories::default();
        if let Some(port) = &root {
            let claim = port.wants();
            let moved = claim
                .nodes
                .iter()
                .filter(|id| live.runs(id))
                .cloned()
                .collect::<BTreeSet<_>>();
            if !moved.is_empty() && (!staging || port.waiting()) {
                memories = live.memories(&moved)?;
                if !staging {
                    live.pass_notes(&memories)?;
                }
            }
            for id in claim.nodes {
                if let Some(memory) = returned.remove(&id) {
                    memories.insert(id, memory);
                }
            }
        }
        let moved = live.share(share, graph)?;
        if let Some(port) = root
            && (port.waiting() || !moved)
        {
            port.save(memories);
        }
        returned.retain(|node, _| live.runs(node));
        live.recall(&returned)?;
        if let Some((project, number)) = receipt {
            let _ = super::book::Book::change(|book| {
                if book
                    .returned
                    .get(&project)
                    .is_some_and(|v| v.version.number == number)
                {
                    book.returned.remove(&project);
                }
            });
        }
        Ok(moved)
    }

    pub fn downstream(&self, groups: &BTreeSet<String>) -> BTreeMap<String, BTreeMap<String, u8>> {
        let mut thin = BTreeMap::new();
        for port in &self.state().ports {
            port.downstream(&mut thin, groups);
        }
        thin
    }

    pub fn retry(&self, deferred: impl Iterator<Item = (String, String)>) {
        let mut state = self.state();
        for (owner, id) in deferred {
            if state.own.contains(&owner) {
                state.retry.insert(id);
                state.nudge();
            } else if let Some(port) = state.routes.get(&owner) {
                port.retry(id);
            }
        }
    }

    pub fn pass(&self, live: &mut LiveGraph) -> Result<(), Error> {
        if !self.busy() {
            return Ok(());
        }
        let (renews, came, removed, thin, retry) = {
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
                std::mem::take(&mut state.retry),
            )
        };
        live.thin(thin)?;
        if !retry.is_empty() {
            live.retry(&retry)?;
        }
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
        if let Some(delays) = live.sound_delays.take() {
            self.state().sound_delays = delays;
        }
        if gifts.is_empty() {
            return;
        }
        if gifts.iter().any(|gift| gift.id.starts_with("[\"listen\",")) {
            self.borders(live);
        }
        let mut state = self.state();
        if !state.follows && state.run == 0 {
            state.run = generation();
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

    pub fn arrive(&self, port: u64, run: u64, items: &[Item]) {
        let mut state = self.state();
        let direct = !state.known(port);
        if run < state.run || (run != state.run && (direct || !state.follows)) {
            return;
        }
        let Some(source) = (!direct)
            .then_some(None)
            .or_else(|| state.mesh.sender(port, run).map(Some))
        else {
            return;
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
                if !groups.contains(owner) || item.listens() && !state.keep {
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
            return;
        }
        if ahead && run > state.ahead {
            state.ahead = run;
            state.early = Inputs::default();
        }
        let sounds = items.first().is_some_and(|item| item.heard);
        let batches = Self::batches(&state, Some(port), &forward);
        let wake = !accepted.is_empty();
        let queue = if ahead {
            &mut state.early
        } else {
            &mut state.inputs
        };
        if !queue.accept(accepted)
            && let Some(port) = state.homes.values().find(|p| p.id == port)
        {
            port.choke();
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
        if state.follows || state.waiting.is_some() || state.resume.is_some() {
            return;
        }
        if state.run == 0 {
            state.run = generation();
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
        state.run = generation().max(state.run + 1);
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
        self.0.movies.clear();
        self.0.busy.store(false, Ordering::Relaxed);
    }

    pub fn reconnect(&self, key: Option<Key>) {
        let mut state = self.state();
        state.waiting = key;
        if key.is_some() {
            state.beat = None;
        }
        state.resume = None;
    }

    pub fn welcome(&self, key: Key, playing: Option<&Playing>, travel: Duration) {
        let mut state = self.state();
        if state.waiting != Some(key) {
            return;
        }
        state.waiting = None;
        if let Some(playing) = playing {
            for (group, serial) in &mut state.owners {
                if let Some(prior) = playing.owners.get(group) {
                    *serial = *prior;
                }
            }
            let beat = playing.beat;
            state.run = beat.run;
            state.resume = Some(Lead {
                run: beat.run,
                running: beat.running,
                rate: beat.rate,
                origin: beat.at,
                anchor: Instant::now() - travel,
            });
        }
        state.refresh();
    }

    pub fn resume(&self) -> Option<Lead> {
        self.state().resume.take()
    }

    pub fn detach(&self) {
        let mut state = self.state();
        if let Some(lead) = Self::clock(&state) {
            state.solo = Some(lead);
            state.beat = None;
        }
        state.offset.anew();
    }

    pub fn playing(&self) -> Option<Box<Playing>> {
        let state = self.state();
        if !state.keep {
            return None;
        }
        let lead = Self::clock(&state)?;
        Some(Box::new(Playing {
            beat: lead.beat(Instant::now()),
            owners: state.owners.clone(),
            session: state.session,
            screens: state.screens.clone(),
        }))
    }

    pub fn lead(&self) -> Option<Lead> {
        Self::clock(&self.state())
    }

    fn clock(state: &State) -> Option<Lead> {
        let (Some(beat), Some(offset)) = (state.beat, state.offset.get()) else {
            return state.solo;
        };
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

pub fn number() -> Result<u64, String> {
    static NUMBERS: Mutex<std::ops::Range<u64>> = Mutex::new(0..0);
    let mut numbers = NUMBERS.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(next) = numbers.next() {
        return Ok(next);
    }
    let mut start = 0;
    Book::change(|book| {
        start = book.high + 1;
        book.high += 1 << 30;
    })?;
    *numbers = start + 1..start + (1 << 30);
    Ok(start)
}

pub fn generation() -> u64 {
    number().unwrap_or_else(|error| {
        eprintln!("{error}");
        0
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_editor_clock_cannot_move_the_show_until_it_sends_its_beat() {
        let ferry = Ferry::default();
        ferry.hold(Arc::default());
        ferry.state().offset.hear(0, 250_000_000, 0);
        let beat = Beat {
            run: 81,
            running: true,
            rate: 2.,
            at: 8.,
            when: stamp(Instant::now()) + 250_000_000,
        };
        ferry.beat(beat);
        let first = ferry.lead().unwrap();
        ferry.detach();
        ferry.state().offset.hear(0, 1_000_000_000, 0);
        let at = first.anchor + Duration::from_secs(5);
        assert_eq!(ferry.lead().unwrap().time(at), 18.);
        ferry.beat(Beat {
            running: false,
            at: 22.,
            ..beat
        });
        assert_eq!(ferry.lead().unwrap().time(at), 22.);
    }

    #[test]
    fn only_the_keeper_can_set_the_clock_when_the_project_reopens() {
        let ferry = Ferry::default();
        ferry.reconnect(Some(Key([1; 32])));
        ferry.assign(BTreeMap::from([(String::new(), Arc::default())]), vec![]);
        let beat = Beat {
            run: 42,
            at: 19.,
            running: false,
            rate: 1.,
            when: 0,
        };
        let playing = Playing {
            beat,
            session: [3; 32],
            owners: Owners::new(),
            screens: Default::default(),
        };
        ferry.welcome(Key([2; 32]), Some(&playing), Duration::ZERO);
        ferry.tell(true, 1., 0., Instant::now());
        assert!(ferry.state().beat.is_none());
        assert!(ferry.resume().is_none());
        ferry.welcome(Key([1; 32]), Some(&playing), Duration::ZERO);
        let resume = ferry.resume().unwrap();
        assert_eq!(resume.time(Instant::now()), 19.);
        assert_eq!(resume.run, 42);
        assert!(ferry.resume().is_none());
    }
}
