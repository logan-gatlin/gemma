use super::{
    catalog::{Catalog, Library},
    controls::Target,
    display::Display,
    document::Document,
    worker::Worker,
    workspace, *,
};
use gemma::{Graph, Interface, Node, NodeGroup, Shape, Values};
use gpui::Keystroke;
use serde_json::Value;
use std::{collections::BTreeMap, sync::Arc};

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
        match (self, cfg!(target_os = "macos")) {
            (Self::Undo, false) => "Ctrl+Z",
            (Self::Redo, false) => "Ctrl+Shift+Z",
            (Self::Undo, true) => "⌘Z",
            (Self::Redo, true) => "⇧⌘Z",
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
    connections: Arc<Vec<Connection>>,
    groups: Arc<Vec<NodeGroup>>,
    retained_types: Arc<BTreeMap<String, Shape>>,
}

impl PartialEq for Parts {
    fn eq(&self, other: &Self) -> bool {
        let nodes = || self.nodes.iter().zip(&other.nodes);
        self.simulation_hz == other.simulation_hz
            && self.nodes.len() == other.nodes.len()
            && nodes().all(|(a, b)| same(a, b))
            && same(&self.connections, &other.connections)
            && same(&self.groups, &other.groups)
    }
}

impl Parts {
    fn of(
        graph: &Graph,
        library: &Library,
        displays: &BTreeMap<String, Arc<Display>>,
        like: Option<&Self>,
    ) -> Self {
        let known = like.into_iter().flat_map(|like| &like.nodes);
        let known: HashMap<_, _> = known.map(|node| (node.id.as_str(), node)).collect();
        let nodes = graph.nodes.iter().map(|node| {
            let definition = library.get(&node.kind);
            let kind = definition.map_or(&node.kind, |definition| &definition.stem);
            let old = known.get(node.id.as_str()).copied();
            if let Some(old) = old
                && old.kind == *kind
                && old.config == node.config
                && old.pinned_inputs == node.pinned_inputs
                && old.input_groups == node.input_groups
            {
                return old.clone();
            }
            let mut node = node.clone();
            if let Some(definition) = definition {
                let display = displays.get(&node.id).map(|display| &**display);
                workspace::make_portable(&mut node, definition, display);
            }
            share(old, &node)
        });
        Self {
            simulation_hz: graph.simulation_hz,
            nodes: nodes.collect(),
            connections: share(like.map(|like| &like.connections), &graph.connections),
            groups: share(like.map(|like| &like.groups), &graph.groups),
            retained_types: share(like.map(|like| &like.retained_types), &graph.retained_types),
        }
    }

    fn graph(&self) -> Graph {
        Graph {
            simulation_hz: self.simulation_hz,
            nodes: self.nodes.iter().map(|node| (**node).clone()).collect(),
            connections: (*self.connections).clone(),
            groups: (*self.groups).clone(),
            retained_types: (*self.retained_types).clone(),
            notes: vec![],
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
        workspace::apply_names(&mut graph, catalog)?;
        graph.notes.clear();
        let next_id = workspace::find_kinds(&mut graph, doc, catalog)?;
        for node in &mut graph.nodes {
            catalog.ensure(doc, &node.kind)?;
            let known = &catalog.entries[&node.kind].interface.config;
            node.config.retain(|key, _| known.contains_key(key));
        }
        let old = &doc.graph;
        let settings = old.connections == graph.connections
            && old.groups == graph.groups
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
        if doc.commit(graph.clone(), false).is_err() {
            doc.commit(graph, true)?;
        }
        doc.next_id = doc.next_id.max(next_id);
        Ok(changed)
    }
}

#[derive(Clone)]
struct State {
    parts: Parts,
    origin: Pos,
    positions: Arc<HashMap<String, Pos>>,
    placed: Arc<HashMap<String, Pos>>,
    order: Arc<Vec<String>>,
    expanded: Arc<HashSet<Target>>,
    closed: Arc<Vec<Socket>>,
}

impl State {
    fn same(&self, other: &Self) -> bool {
        let shift = other.origin - self.origin;
        self.parts == other.parts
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
            + part(&self.positions, &next.positions, 80 * ids)
            + part(&self.placed, &next.placed, 80 * self.placed.len())
            + part(&self.order, &next.order, 48 * ids)
            + part(&self.expanded, &next.expanded, 96 * self.expanded.len())
            + part(&self.closed, &next.closed, 96 * self.closed.len())
    }
}

struct View<'a> {
    worker: &'a Worker,
    positions: &'a HashMap<String, Pos>,
    placed: &'a HashMap<String, Pos>,
    order: &'a [String],
    expanded: &'a HashSet<Target>,
    closed: &'a Vec<Socket>,
    moving: Option<&'a GroupMove>,
}

struct Cards<'a> {
    positions: &'a mut HashMap<String, Pos>,
    placed: &'a mut HashMap<String, Pos>,
    order: &'a mut Vec<String>,
    expanded: &'a mut HashSet<Target>,
    closed: &'a mut Vec<Socket>,
}

struct Step {
    name: &'static str,
    state: State,
    bytes: usize,
}

struct Trip {
    way: Way,
    name: &'static str,
    from: State,
    to: State,
}

#[derive(Debug, Default, PartialEq)]
struct Changes {
    cards: HashSet<String>,
    renamed: HashSet<String>,
    ends: HashSet<String>,
    gone: HashSet<String>,
}

impl Trip {
    fn place(&self, known: &BTreeMap<String, Interface>, origin: Pos, cards: Cards) {
        let missing = |id: &&String| !cards.positions.contains_key(*id);
        let back: HashSet<_> = known.keys().filter(missing).cloned().collect();
        let (from, to) = (&self.from, &self.to);
        let shift = to.origin - from.origin;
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
        let sections = to.expanded.iter();
        let sections = sections.filter(|section| back.contains(&section.node));
        cards.expanded.extend(sections.cloned());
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
    open: Option<u64>,
    origin: Pos,
    trip: Option<Trip>,
}

impl History {
    fn state(&self, view: &View) -> State {
        let trip = self.trip.as_ref().map(|trip| &trip.to);
        let steps = self.past.last().or(self.future.last());
        let like = trip.or(steps.map(|step| &step.state));
        let graph = &view.worker.snapshot.graph;
        let parts = match trip {
            Some(goal) => goal.parts.clone(),
            None => Parts::of(
                graph,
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
            expanded: share(like.map(|like| &like.expanded), view.expanded),
            closed: share(like.map(|like| &like.closed), view.closed),
        }
    }

    fn record_edit(&mut self, next: &Graph, view: &View) {
        let Some((step, name)) = view.worker.step_made() else {
            return;
        };
        if self.open == Some(step) || view.worker.snapshot.graph == *next {
            return;
        }
        let before = self.state(view);
        if before.leads_to(next, view.worker) {
            self.record(step, name, before);
        }
    }

    fn record(&mut self, step: u64, name: &'static str, before: State) {
        self.open = Some(step);
        self.future.clear();
        self.past.pop_if(|last| last.state.same(&before));
        self.push(name, before);
    }

    fn push(&mut self, name: &'static str, state: State) {
        if let Some(last) = self.past.last_mut() {
            last.bytes = last.state.weight(&state);
        }
        self.past.push(Step {
            name,
            state,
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

    fn depart(&mut self, way: Way, now: State) -> Option<Parts> {
        self.open = None;
        let steps = match way {
            Way::Undo => &mut self.past,
            Way::Redo => &mut self.future,
        };
        let step = loop {
            let step = steps.pop()?;
            if !step.state.same(&now) {
                break step;
            }
        };
        let parts = step.state.parts.clone();
        let trip = Trip {
            way,
            name: step.name,
            from: now,
            to: step.state,
        };
        self.follow(way, trip.name, trip.from.clone());
        self.trip = Some(trip);
        Some(parts)
    }

    fn follow(&mut self, way: Way, name: &'static str, state: State) {
        match way {
            Way::Undo => self.future.push(Step {
                name,
                state,
                bytes: 0,
            }),
            Way::Redo => self.push(name, state),
        }
    }

    fn clear(&mut self) {
        *self = Self::default();
    }

    fn arrive(&mut self, there: bool) -> Option<Trip> {
        let trip = self.trip.take()?;
        if there {
            return Some(trip);
        }
        if self.open.is_none() {
            let (way, steps) = match trip.way {
                Way::Undo => (Way::Redo, &mut self.future),
                Way::Redo => (Way::Undo, &mut self.past),
            };
            steps.pop();
            self.follow(way, trip.name, trip.to);
        }
        None
    }

    pub fn shift(&mut self, by: Pos) {
        self.origin += by;
    }

    pub fn rename(&mut self, old: &str, new: &str) {
        let mut renamed = HashMap::new();
        for step in self.past.iter_mut().chain(&mut self.future) {
            let nodes = step.state.parts.nodes.iter_mut();
            for node in nodes.filter(|node| node.kind == old) {
                let next = renamed.entry(Arc::as_ptr(node)).or_insert_with(|| {
                    let mut next = (**node).clone();
                    new.clone_into(&mut next.kind);
                    (node.clone(), Arc::new(next))
                });
                *node = next.1.clone();
            }
        }
    }
}

#[cfg(test)]
mod tests;
