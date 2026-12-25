use super::{
    catalog::{Catalog, Library, Rewrite},
    display::Display,
    document::Document,
    plate::Plate,
    worker::{Edited, Snapshot, Worker},
    workspace, *,
};
use gemma::{Channel, Graph, Interfaces, Node, NodeGroup, Values};
use gpui::Keystroke;
use serde_json::Value;
use std::{collections::BTreeMap, path::Path, sync::Arc};

mod travel;

const STEPS: usize = 200;
const BYTES: usize = 64 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Undo,
    Redo,
}

impl Way {
    pub fn of(stroke: &Keystroke) -> Option<Self> {
        let held = stroke.modifiers;
        if !(held.control || held.platform) || held.alt {
            return None;
        }
        match (stroke.key.as_str(), held.shift) {
            ("z", false) => Some(Self::Undo),
            ("z", true) => Some(Self::Redo),
            ("y", false) if !cfg!(target_os = "macos") => Some(Self::Redo),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Undo => "Undo",
            Self::Redo => "Redo",
        }
    }

    pub fn keys(self) -> &'static str {
        match self {
            Self::Undo => "Ctrl+Z",
            Self::Redo => "Ctrl+Shift+Z",
        }
    }
}

fn same<T: PartialEq>(a: &Arc<T>, b: &Arc<T>) -> bool {
    Arc::ptr_eq(a, b) || a == b
}

fn share<T: PartialEq + Clone>(old: Option<&Arc<T>>, new: &T) -> Arc<T> {
    match old {
        Some(old) if **old == *new => old.clone(),
        _ => Arc::new(new.clone()),
    }
}

#[derive(Clone)]
pub struct Parts {
    simulation_hz: u32,
    nodes: Vec<Arc<Node>>,
    looks: HashMap<String, Values>,
    connections: Arc<Vec<Connection>>,
    groups: Arc<Vec<NodeGroup>>,
    channels: Arc<Vec<Channel>>,
}

fn same_settings(old: &Values, new: &Values, view: &[String]) -> bool {
    let count = |all: &Values| all.keys().filter(|key| !view.contains(key)).count();
    let same = |(key, value)| view.contains(key) || old.get(key) == Some(value);
    std::ptr::eq(old, new) || count(old) == count(new) && new.iter().all(same)
}

fn only_looks(old: &Snapshot, new: &Snapshot, library: &Library) -> bool {
    let (was, is) = (&old.graph, &new.graph);
    let mut nodes = was.nodes.iter().zip(&is.nodes);
    old.loose == new.loose
        && was.simulation_hz == is.simulation_hz
        && was.connections == is.connections
        && was.groups == is.groups
        && was.channels == is.channels
        && was.nodes.len() == is.nodes.len()
        && nodes.all(|(old, new)| alike(old, new, looks(library, new)))
}

fn alike(old: &Node, new: &Node, view: &[String]) -> bool {
    old.id == new.id
        && old.kind == new.kind
        && old.pinned_inputs == new.pinned_inputs
        && old.input_groups == new.input_groups
        && same_settings(&old.config, &new.config, view)
}

fn looks<'a>(library: &'a Library, node: &Node) -> &'a [String] {
    let definition = library.get(&node.kind);
    definition.map_or(&[], |definition| &definition.metadata.view)
}

fn keep_look(node: &mut Node, from: &Node, view: &[String]) {
    if view.is_empty() {
        return;
    }
    for key in view {
        node.config.shift_remove(key);
    }
    let kept = from.config.iter().filter(|(key, _)| view.contains(key));
    let kept = kept.map(|(key, value)| (key.clone(), value.clone()));
    node.config.extend(kept);
}

impl PartialEq for Parts {
    fn eq(&self, other: &Self) -> bool {
        let nodes = || self.nodes.iter().zip(&other.nodes);
        self.simulation_hz == other.simulation_hz
            && self.nodes.len() == other.nodes.len()
            && nodes().all(|(a, b)| same(a, b))
            && same(&self.connections, &other.connections)
            && same(&self.groups, &other.groups)
            && same(&self.channels, &other.channels)
    }
}

impl Parts {
    pub fn of(
        graph: &Graph,
        library: &Library,
        displays: &BTreeMap<String, Arc<Display>>,
        like: Option<&Self>,
    ) -> Self {
        let known = like.into_iter().flat_map(|like| &like.nodes);
        let known: HashMap<_, _> = known.map(|node| (node.id.as_str(), node)).collect();
        let view = |node: &Node| looks(library, node);
        let looks = graph.nodes.iter().filter_map(|node| {
            let keys = view(node).iter();
            let look = keys.filter_map(|key| Some((key.clone(), node.config.get(key)?.clone())));
            let look: Values = look.collect();
            (!look.is_empty()).then(|| (node.id.clone(), look))
        });
        let nodes = graph.nodes.iter().map(|node| {
            let definition = library.get(&node.kind);
            let kind = definition.map_or(&node.kind, |definition| &definition.stem);
            let old = known.get(node.id.as_str()).copied();
            if let Some(old) = old
                && old.kind == *kind
                && same_settings(&old.config, &node.config, view(node))
                && old.pinned_inputs == node.pinned_inputs
                && old.input_groups == node.input_groups
            {
                return old.clone();
            }
            let view = view(node);
            let mut node = node.clone();
            if view.iter().any(|key| node.config.contains_key(key)) {
                node.config.retain(|key, _| !view.contains(key));
            }
            if let Some(definition) = definition {
                let display = displays.get(&node.id).map(|display| &**display);
                workspace::make_portable(&mut node, definition, display);
            }
            share(old, &node)
        });
        Self {
            simulation_hz: graph.simulation_hz,
            nodes: nodes.collect(),
            looks: looks.collect(),
            connections: share(like.map(|like| &like.connections), &graph.connections),
            groups: share(like.map(|like| &like.groups), &graph.groups),
            channels: share(like.map(|like| &like.channels), &graph.channels),
        }
    }

    fn graph(&self) -> Graph {
        let nodes = self.nodes.iter().map(|node| {
            let mut node = (**node).clone();
            if let Some(look) = self.looks.get(&node.id) {
                node.config.extend(look.clone());
            }
            node
        });
        Graph {
            simulation_hz: self.simulation_hz,
            nodes: nodes.collect(),
            connections: (*self.connections).clone(),
            groups: (*self.groups).clone(),
            channels: (*self.channels).clone(),
        }
    }

    fn group(&self, id: &str) -> Option<&NodeGroup> {
        self.groups.iter().find(|group| group.id == id)
    }

    fn ids(&self) -> impl Iterator<Item = &str> {
        let nodes = self.nodes.iter().map(|node| node.id.as_str());
        nodes.chain(self.groups.iter().map(|group| group.id.as_str()))
    }

    pub fn restore(
        &self,
        doc: &mut Document,
        catalog: &mut Catalog,
    ) -> Result<Vec<String>, String> {
        let mut graph = self.graph();
        let next_id = workspace::find_kinds(&mut graph, doc, catalog)?;
        for node in &graph.nodes {
            catalog.ensure(doc, &node.kind)?;
        }
        let old = doc.loose.whole(&doc.graph);
        let known: HashMap<_, _> = old.nodes.iter().map(|node| (&node.id, node)).collect();
        for node in &mut graph.nodes {
            if let Some(old) = known.get(&node.id).filter(|old| old.kind == node.kind) {
                keep_look(node, old, &catalog.entries[&node.kind].metadata.view);
            }
        }
        let settings = old.connections == graph.connections
            && old.groups == graph.groups
            && old.channels == graph.channels
            && old.simulation_hz == graph.simulation_hz
            && old.nodes.len() == graph.nodes.len()
            && old.nodes.iter().zip(&graph.nodes).all(|(old, new)| {
                old.id == new.id
                    && old.kind == new.kind
                    && old.pinned_inputs == new.pinned_inputs
                    && old.input_groups == new.input_groups
            });
        let changed = old.nodes.iter().zip(&graph.nodes);
        let changed = changed.filter(|(old, new)| settings && old.config != new.config);
        let changed: Vec<_> = changed.map(|(_, new)| new.id.clone()).collect();
        if settings && changed.is_empty() {
            return Ok(vec![]);
        }
        doc.loose = doc.fit(&graph)?;
        doc.next_id = doc.next_id.max(next_id);
        Ok(changed)
    }
}

pub struct Goal {
    parts: Parts,
    code: Option<Rewrite>,
}

impl Goal {
    pub fn reach(
        self,
        doc: &mut Document,
        catalog: &mut Catalog,
        edited: &mut Edited,
    ) -> Result<Vec<String>, String> {
        let Some(code) = self.code else {
            return self.parts.restore(doc, catalog);
        };
        let code = catalog.rewrite(doc, code);
        let settings = self.parts.restore(doc, catalog);
        match code {
            Ok(done) if settings.is_err() => _ = catalog.rewrite(doc, done.reversed()),
            Ok(done) => edited.rewrite = Some(Box::new(done)),
            Err(said) => doc.note = Some(said.into()),
        }
        settings.map(|_| vec![])
    }
}

#[derive(Clone, Default)]
struct Aside {
    code: Option<Rewrite>,
    title: Option<[String; 2]>,
    camera: Option<[Camera; 2]>,
}

impl Aside {
    fn reversed(self) -> Self {
        Self {
            code: self.code.map(Rewrite::reversed),
            title: self.title.map(|[from, to]| [to, from]),
            camera: self.camera.map(|[from, to]| [to, from]),
        }
    }

    fn acts(&self) -> bool {
        self.code.is_some() || self.title.is_some()
    }

    fn weight(&self) -> usize {
        self.code.as_ref().map_or(0, Rewrite::weight)
    }
}

#[derive(Clone)]
struct State {
    parts: Parts,
    origin: Pos,
    positions: Arc<HashMap<String, Pos>>,
    placed: Arc<HashMap<String, Pos>>,
    order: Arc<Vec<String>>,
    closed: Arc<Vec<Socket>>,
    worn: Arc<HashMap<String, String>>,
    film: Option<f64>,
    plate: Arc<Plate>,
}

impl State {
    fn same(&self, other: &Self) -> bool {
        let shift = other.origin - self.origin;
        self.parts == other.parts
            && self.film == other.film
            && same(&self.plate, &other.plate)
            && self.positions.len() == other.positions.len()
            && self
                .positions
                .iter()
                .all(|(id, at)| other.positions.get(id) == Some(&(*at + shift)))
            && self.closed.len() == other.closed.len()
            && self.closed.iter().all(|port| other.closed.contains(port))
    }

    fn leads_to(&self, next: &Graph, worker: &Worker) -> bool {
        let (library, displays) = (&worker.library, &worker.previews.displays);
        self.parts != Parts::of(next, library, displays, Some(&self.parts))
    }

    fn weight(&self, next: &Self) -> usize {
        fn item(value: &Value) -> usize {
            size_of::<Value>()
                + match value {
                    Value::String(text) => text.len(),
                    Value::Array(items) => items.iter().map(item).sum(),
                    Value::Object(fields) => fields.iter().map(field).sum(),
                    _ => 0,
                }
        }
        fn field((key, value): (&String, &Value)) -> usize {
            64 + key.len() + item(value)
        }
        fn part<T>(old: &Arc<T>, new: &Arc<T>, size: usize) -> usize {
            if Arc::ptr_eq(old, new) { 0 } else { size }
        }
        let config = |config: &Values| -> usize { config.iter().map(field).sum() };
        let (old, new) = (&self.parts, &next.parts);
        let kept: HashSet<_> = new.nodes.iter().map(Arc::as_ptr).collect();
        let nodes = old.nodes.iter();
        let nodes = nodes.filter(|node| !kept.contains(&Arc::as_ptr(node)));
        let nodes = nodes.map(|node| size_of::<Node>() + 64 + config(&node.config));
        let ids = self.order.len();
        nodes.sum::<usize>()
            + old.nodes.len() * size_of::<Arc<Node>>()
            + part(
                &old.connections,
                &new.connections,
                192 * old.connections.len(),
            )
            + part(&old.groups, &new.groups, 128 * old.groups.len() + 48 * ids)
            + part(&old.channels, &new.channels, 256 * old.channels.len())
            + part(&self.positions, &next.positions, 80 * ids)
            + part(&self.placed, &next.placed, 80 * self.placed.len())
            + part(&self.order, &next.order, 48 * ids)
            + part(&self.closed, &next.closed, 96 * self.closed.len())
            + part(&self.plate, &next.plate, self.plate.weight())
    }
}

struct View<'a> {
    worker: &'a Worker,
    positions: &'a HashMap<String, Pos>,
    placed: &'a HashMap<String, Pos>,
    order: &'a [String],
    closed: &'a Vec<Socket>,
    worn: &'a HashMap<String, String>,
    film: Option<f64>,
    plate: &'a Plate,
    moving: Option<&'a GroupMove>,
}

struct Cards<'a> {
    positions: &'a mut HashMap<String, Pos>,
    placed: &'a mut HashMap<String, Pos>,
    order: &'a mut Vec<String>,
    closed: &'a mut Vec<Socket>,
    worn: &'a mut HashMap<String, String>,
    film: &'a mut Option<f64>,
    plate: &'a mut Plate,
}

struct Step {
    name: &'static str,
    state: State,
    aside: Aside,
    bytes: usize,
}

struct Trip {
    way: Way,
    name: &'static str,
    from: State,
    to: State,
    aside: Aside,
}

#[derive(Debug, Default, PartialEq)]
struct Changes {
    cards: HashSet<String>,
    renamed: HashSet<String>,
    ends: HashSet<String>,
    gone: HashSet<String>,
}

impl Trip {
    fn place(&self, known: &Interfaces, origin: Pos, cards: Cards) {
        let missing = |id: &&String| !cards.positions.contains_key(*id);
        let back: HashSet<_> = known.keys().filter(missing).cloned().collect();
        let (from, to) = (&self.from, &self.to);
        let shift = to.origin - from.origin;
        if from.film != to.film {
            *cards.film = to.film;
        }
        if !same(&from.plate, &to.plate) {
            cards.plate.clone_from(&to.plate);
            cards.plate.keep(|id| known.contains_key(id));
        }
        for id in from.worn.keys().chain(to.worn.keys()) {
            let worn = to.worn.get(id);
            if from.worn.get(id) == worn {
                continue;
            }
            match worn {
                Some(name) => _ = cards.worn.insert(id.clone(), name.clone()),
                None => _ = cards.worn.remove(id),
            }
        }
        for (old, new, places) in [
            (&from.positions, &to.positions, &mut *cards.positions),
            (&from.placed, &to.placed, cards.placed),
        ] {
            for (id, at) in &**new {
                let stays = old.get(id).is_some_and(|old| *old + shift == *at);
                if known.contains_key(id) && (back.contains(id) || !stays) {
                    places.insert(id.clone(), *at + origin - to.origin);
                }
            }
        }
        cards
            .closed
            .retain(|port| to.closed.contains(port) || !from.closed.contains(port));
        for port in &*to.closed {
            let node = &port.endpoint.node;
            if known.contains_key(node)
                && (back.contains(node) || !from.closed.contains(port))
                && !cards.closed.contains(port)
            {
                cards.closed.push(port.clone());
            }
        }
        if back.is_empty() {
            return;
        }
        for id in &back {
            cards.positions.entry(id.clone()).or_default();
        }
        let order = to.order.iter().chain(&*cards.order).chain(&back);
        let mut seen = HashSet::new();
        let order = order.filter(|id| known.contains_key(*id) && seen.insert(*id));
        *cards.order = order.cloned().collect();
    }

    fn shown_on(&self, shows: impl Fn(&str, &str) -> bool) -> bool {
        let (from, to) = (&self.from, &self.to);
        let nodes = from.parts.nodes.iter();
        let nodes: HashMap<_, _> = nodes.map(|node| (&node.id, node)).collect();
        let mut kept = (to.parts.nodes.iter())
            .filter_map(|node| Some((node, nodes.get(&node.id).filter(|old| !same(old, node))?)));
        !same(&from.plate, &to.plate)
            || from.film != to.film
            || kept.any(|(new, old)| {
                let mut keys = new.config.keys().chain(old.config.keys());
                keys.any(|key| new.config.get(key) != old.config.get(key) && shows(&new.id, key))
            })
    }

    fn planted(&self) -> HashSet<String> {
        let [from, to] = [&self.from, &self.to].map(|state| -> HashSet<_> {
            let controls = state.plate.controls();
            controls
                .map(|control| (&control.node, &control.key))
                .collect()
        });
        let changed = from.symmetric_difference(&to);
        changed.map(|(node, _)| (*node).clone()).collect()
    }

    fn rearranged(&self) -> bool {
        let (from, to) = (&self.from, &self.to);
        !same(&from.plate, &to.plate) && from.parts == to.parts && self.planted().is_empty()
    }

    fn changes(&self) -> Changes {
        let (old, new) = (&self.from.parts, &self.to.parts);
        let before: HashSet<_> = old.ids().collect();
        let after: HashSet<_> = new.ids().collect();
        let mut changes = Changes {
            gone: before.difference(&after).map(|id| (*id).into()).collect(),
            ..Default::default()
        };
        let nodes: HashMap<_, _> = old.nodes.iter().map(|node| (&node.id, node)).collect();
        for node in &new.nodes {
            if nodes.get(&node.id).is_none_or(|old| !same(old, node)) {
                changes.cards.insert(node.id.clone());
            }
        }
        let told = |channel: &Channel| old.channels.contains(channel);
        let told: HashSet<_> = new
            .channels
            .iter()
            .filter(|c| !told(c))
            .map(|c| &*c.id)
            .collect();
        let tuned = new.nodes.iter();
        let tuned = tuned.filter(|node| node.channel().is_some_and(|id| told.contains(id)));
        changes.cards.extend(tuned.map(|node| node.id.clone()));
        for group in &*new.groups {
            let Some(old) = old.group(&group.id) else {
                changes.cards.insert(group.id.clone());
                continue;
            };
            let sides = [
                (old.name != group.name, group.id.clone()),
                (old.inputs != group.inputs, group.inlet()),
                (old.outputs != group.outputs, group.outlet()),
            ];
            if old.name != group.name {
                changes.renamed.insert(group.id.clone());
            }
            changes
                .cards
                .extend(sides.into_iter().filter(|(new, _)| *new).map(|(_, id)| id));
        }
        for (one, other) in [(&self.from, &self.to), (&self.to, &self.from)] {
            let ports = one
                .closed
                .iter()
                .filter(|port| !other.closed.contains(port));
            let ids = ports.map(|port| &port.endpoint.node);
            let ids = ids.filter(|id| before.contains(id.as_str()) && after.contains(id.as_str()));
            changes.cards.extend(ids.cloned());
        }
        for group in old.groups.iter().filter(|g| !after.contains(g.id.as_str())) {
            let left = group
                .members
                .iter()
                .filter(|id| after.contains(id.as_str()));
            changes.cards.extend(left.cloned());
        }
        if old == new {
            let shift = self.to.origin - self.from.origin;
            let places = self.to.positions.iter();
            let moved = places.filter(|(id, at)| {
                let from = self.from.positions.get(*id);
                from.is_some_and(|from| *from + shift != **at)
            });
            changes.cards.extend(moved.map(|(id, _)| id.clone()));
        }
        let planted = self.planted().into_iter();
        changes
            .ends
            .extend(planted.filter(|id| after.contains(id.as_str())));
        if !Arc::ptr_eq(&old.connections, &new.connections) {
            let sources = |parts: &Parts| -> HashMap<_, _> {
                let wires = parts.connections.iter();
                wires
                    .map(|wire| (wire.to.clone(), wire.from.clone()))
                    .collect()
            };
            let (old, new) = (sources(old), sources(new));
            let ends = old.keys().chain(new.keys());
            let ends = ends.filter(|to| old.get(to) != new.get(to));
            let ends = ends.map(|to| to.node.clone());
            changes
                .ends
                .extend(ends.filter(|id| !changes.gone.contains(id)));
        }
        changes
    }
}

#[derive(Default)]
pub struct History {
    past: Vec<Step>,
    future: Vec<Step>,
    kept: Vec<Step>,
    open: Option<u64>,
    origin: Pos,
    trip: Option<Trip>,
}

impl History {
    fn state(&self, view: &View) -> State {
        let trip = self.trip.as_ref().map(|trip| &trip.to);
        let steps = self.past.last().or(self.future.last());
        let like = trip.or(steps.map(|step| &step.state));
        let snapshot = &view.worker.snapshot;
        let parts = match trip {
            Some(goal) => goal.parts.clone(),
            None => Parts::of(
                &snapshot.loose.whole(&snapshot.graph),
                &view.worker.library,
                &view.worker.previews.displays,
                like.map(|like| &like.parts),
            ),
        };
        let mut positions = view.positions.clone();
        for (id, at) in view.moving.iter().flat_map(|group| &group.origins) {
            if let Some(place) = positions.get_mut(id) {
                *place = *at;
            }
        }
        let still = like.filter(|like| like.origin == self.origin);
        State {
            parts,
            origin: self.origin,
            positions: share(still.map(|like| &like.positions), &positions),
            placed: share(still.map(|like| &like.placed), view.placed),
            order: share(like.map(|like| &like.order), &view.order.to_vec()),
            closed: share(like.map(|like| &like.closed), view.closed),
            worn: share(like.map(|like| &like.worn), view.worn),
            film: view.film,
            plate: share(like.map(|like| &like.plate), view.plate),
        }
    }

    fn record_edit(&mut self, next: &Snapshot, code: Option<&Rewrite>, view: &View) {
        let Some((step, name)) = view.worker.step_made() else {
            return;
        };
        if let Some(code) = code {
            let aside = Aside {
                code: Some(code.clone()),
                ..Aside::default()
            };
            return self.record_with(step, name, self.state(view), aside.reversed());
        }
        if self.open == Some(step) || only_looks(&view.worker.snapshot, next, &view.worker.library)
        {
            return;
        }
        let before = self.state(view);
        if before.leads_to(&next.loose.whole(&next.graph), view.worker) {
            self.record(step, name, before);
        }
    }

    pub fn lay_aside(&mut self) {
        self.kept = std::mem::take(&mut self.future);
    }

    pub fn forget_undone(&mut self) {
        self.future = std::mem::take(&mut self.kept);
    }

    fn record(&mut self, step: u64, name: &'static str, before: State) {
        self.record_with(step, name, before, Aside::default());
    }

    fn record_with(&mut self, step: u64, name: &'static str, before: State, aside: Aside) {
        self.open = Some(step);
        self.future.clear();
        self.past
            .pop_if(|last| !last.aside.acts() && last.state.same(&before));
        self.push(name, before, aside);
    }

    fn push(&mut self, name: &'static str, state: State, aside: Aside) {
        if let Some(last) = self.past.last_mut() {
            last.bytes = last.state.weight(&state) + last.aside.weight();
        }
        self.past.push(Step {
            name,
            state,
            aside,
            bytes: 0,
        });
        let mut bytes: usize = self.past.iter().map(|step| step.bytes).sum();
        let mut steps = self.past.len();
        let old = self.past.iter().take_while(|step| {
            let old = steps > STEPS || bytes > BYTES;
            bytes -= step.bytes;
            steps -= 1;
            old
        });
        let old = old.count();
        self.past.drain(..old);
    }

    pub fn name(&self, way: Way) -> Option<&'static str> {
        let steps = match way {
            Way::Undo => &self.past,
            Way::Redo => &self.future,
        };
        steps.last().map(|step| step.name)
    }

    fn depart(&mut self, way: Way, now: State) -> Option<Goal> {
        self.open = None;
        let steps = match way {
            Way::Undo => &mut self.past,
            Way::Redo => &mut self.future,
        };
        let step = loop {
            let step = steps.pop()?;
            if step.aside.acts() || !step.state.same(&now) {
                break step;
            }
        };
        let goal = Goal {
            parts: step.state.parts.clone(),
            code: step.aside.code.clone(),
        };
        let trip = Trip {
            way,
            name: step.name,
            from: now,
            to: step.state,
            aside: step.aside,
        };
        let back = trip.aside.clone().reversed();
        self.follow(way, trip.name, trip.from.clone(), back);
        self.trip = Some(trip);
        Some(goal)
    }

    pub fn last(&self) -> Option<u64> {
        self.open
    }

    fn renames(&self) -> Option<[String; 2]> {
        self.trip.as_ref()?.aside.title.clone()
    }

    fn follow(&mut self, way: Way, name: &'static str, state: State, aside: Aside) {
        match way {
            Way::Undo => self.future.push(Step {
                name,
                state,
                aside,
                bytes: 0,
            }),
            Way::Redo => self.push(name, state, aside),
        }
    }

    fn clear(&mut self) {
        *self = Self::default();
    }

    fn arrive(&mut self, there: bool, code: Option<&Rewrite>) -> Option<Trip> {
        let trip = self.trip.take()?;
        let (way, steps) = match trip.way {
            Way::Undo => (Way::Redo, &mut self.future),
            Way::Redo => (Way::Undo, &mut self.past),
        };
        let left = steps.last_mut().filter(|_| self.open.is_none());
        if there {
            if let Some(left) = left {
                left.aside.code = code.cloned().map(Rewrite::reversed);
            }
            return Some(trip);
        }
        if left.is_some() {
            steps.pop();
            self.follow(way, trip.name, trip.to, trip.aside);
        }
        None
    }

    pub fn looked(&mut self, step: u64, from: Camera, to: Camera) {
        if from != to
            && self.open == Some(step)
            && let Some(last) = self.past.last_mut()
        {
            let first = last.aside.camera.map_or(from, |[_, first]| first);
            last.aside.camera = Some([to, first]);
        }
    }

    pub fn move_to(&mut self, from: &Path, to: &Path, worker: &Worker) {
        self.change_nodes(|node| {
            let left = worker.left_behind(node, from, to);
            (!left.is_empty()).then(|| {
                let mut next = node.clone();
                next.config.extend(left);
                next
            })
        });
        for step in self
            .past
            .iter_mut()
            .chain(&mut self.future)
            .chain(&mut self.kept)
        {
            if let Some(code) = &mut step.aside.code {
                code.move_to(from, to);
            }
        }
    }

    pub fn shift(&mut self, by: Pos) {
        self.origin += by;
    }

    pub fn rename(&mut self, old: &str, new: &str) {
        self.change_nodes(|node| {
            (node.kind == old).then(|| Node {
                kind: new.into(),
                ..node.clone()
            })
        });
    }

    fn change_nodes(&mut self, change: impl Fn(&Node) -> Option<Node>) {
        let mut changed = HashMap::new();
        for step in self
            .past
            .iter_mut()
            .chain(&mut self.future)
            .chain(&mut self.kept)
        {
            for node in &mut step.state.parts.nodes {
                let next = changed.entry(Arc::as_ptr(node)).or_insert_with(|| {
                    let next = change(node).map_or_else(|| node.clone(), Arc::new);
                    (node.clone(), next)
                });
                *node = next.1.clone();
            }
        }
    }
}

#[cfg(test)]
mod tests;
