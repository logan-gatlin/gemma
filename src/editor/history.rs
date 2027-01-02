use super::{
    catalog::{Catalog, Library, Rewrite},
    document::Document,
    worker::{Edited, Snapshot, Worker},
    workspace, *,
};
use gemma::{Channel, Graph, Interfaces, Node, NodeGroup, SharedList, Values};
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
        match keys::edit(stroke)? {
            keys::Edit::Undo => Some(Self::Undo),
            keys::Edit::Redo => Some(Self::Redo),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Undo => "Undo",
            Self::Redo => "Redo",
        }
    }

    pub fn command(self) -> keys::Edit {
        match self {
            Self::Undo => keys::Edit::Undo,
            Self::Redo => keys::Edit::Redo,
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
    ticks: u32,
    nodes: Vec<Arc<Node>>,
    connections: SharedList<Connection>,
    groups: SharedList<NodeGroup>,
    channels: SharedList<Channel>,
    setups: SharedList<gemma::Setup>,
    brought: Arc<BTreeMap<String, String>>,
}

fn shaped(old: &Node, new: &Node) -> bool {
    old.name == new.name && old.open == new.open && old.slots == new.slots && old.racks == new.racks
}

impl PartialEq for Parts {
    fn eq(&self, other: &Self) -> bool {
        let nodes = || self.nodes.iter().zip(&other.nodes);
        self.ticks == other.ticks
            && self.nodes.len() == other.nodes.len()
            && nodes().all(|(a, b)| same(a, b))
            && self.connections == other.connections
            && self.groups == other.groups
            && self.channels == other.channels
            && self.setups == other.setups
            && same(&self.brought, &other.brought)
    }
}

impl Parts {
    pub fn of(
        graph: &Graph,
        brought: &BTreeMap<String, String>,
        library: &Library,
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
                && old.args == node.args
                && old.config == node.config
                && shaped(old, node)
            {
                return old.clone();
            }
            let mut node = node.clone();
            node.set_kind(kind);
            share(old, &node)
        });
        Self {
            ticks: graph.ticks,
            nodes: nodes.collect(),
            connections: graph.connections.clone(),
            groups: graph.groups.clone(),
            channels: graph.channels.clone(),
            setups: graph.setups.clone(),
            brought: share(like.map(|like| &like.brought), brought),
        }
    }

    fn graph(&self) -> Graph {
        let nodes = self.nodes.iter().map(|node| (**node).clone());
        Graph {
            ticks: self.ticks,
            nodes: nodes.collect(),
            connections: self.connections.clone(),
            groups: self.groups.clone(),
            channels: self.channels.clone(),
            setups: self.setups.clone(),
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
        let old = &doc.graph;
        let settings = old.connections == graph.connections
            && old.groups == graph.groups
            && old.channels == graph.channels
            && old.setups == graph.setups
            && old.ticks == graph.ticks
            && old.nodes.len() == graph.nodes.len()
            && old
                .nodes
                .iter()
                .zip(&graph.nodes)
                .all(|(old, new)| old.id == new.id && old.kind == new.kind && shaped(old, new));
        let changed = old.nodes.iter().zip(&graph.nodes);
        let changed = changed
            .filter(|(old, new)| settings && (old.args != new.args || old.config != new.config));
        let changed: Vec<_> = changed.map(|(_, new)| new.id.clone()).collect();
        if !settings || !changed.is_empty() {
            doc.fit(&graph)?;
            doc.next_id = doc.next_id.max(next_id);
        }
        doc.recall((*self.brought).clone());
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
        if code.removes_file() {
            self.parts.restore(doc, catalog)?;
            match catalog.rewrite(doc, code) {
                Ok(done) => edited.rewrite = Some(Box::new(done)),
                Err(said) => doc.note = Some(said.into()),
            }
            return Ok(vec![]);
        }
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
    positions: Arc<HashMap<String, Pos>>,
    order: Arc<Vec<String>>,
    plugs: Arc<Vec<Socket>>,
    film: Option<(f64, gemma::Exposure)>,
}

impl State {
    fn same(&self, other: &Self) -> bool {
        self.parts == other.parts
            && self.film == other.film
            && same(&self.positions, &other.positions)
            && same(&self.order, &other.order)
            && self.plugs.len() == other.plugs.len()
            && self.plugs.iter().all(|port| other.plugs.contains(port))
    }

    fn leads_to(&self, next: &Snapshot, worker: &Worker) -> bool {
        let next = Parts::of(
            &next.graph,
            &next.brought,
            &worker.library,
            Some(&self.parts),
        );
        self.parts != next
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
        fn part(shared: bool, size: usize) -> usize {
            if shared { 0 } else { size }
        }
        let config = |config: &Values| -> usize { config.iter().map(field).sum() };
        let (old, new) = (&self.parts, &next.parts);
        let kept: HashSet<_> = new.nodes.iter().map(Arc::as_ptr).collect();
        let nodes = old.nodes.iter();
        let nodes = nodes.filter(|node| !kept.contains(&Arc::as_ptr(node)));
        let nodes =
            nodes.map(|node| size_of::<Node>() + 64 + config(&node.args) + config(&node.config));
        let ids = self.order.len();
        nodes.sum::<usize>()
            + old.nodes.len() * size_of::<Arc<Node>>()
            + part(
                old.connections.shares_storage(&new.connections),
                192 * old.connections.len(),
            )
            + part(
                old.groups.shares_storage(&new.groups),
                128 * old.groups.len() + 48 * ids,
            )
            + part(Arc::ptr_eq(&self.positions, &next.positions), 80 * ids)
            + part(Arc::ptr_eq(&self.order, &next.order), 48 * ids)
            + part(Arc::ptr_eq(&self.plugs, &next.plugs), 96 * self.plugs.len())
    }
}

struct View<'a> {
    worker: &'a Worker,
    positions: &'a HashMap<String, Pos>,
    order: &'a [String],
    plugs: &'a Vec<Socket>,
    film: Option<(f64, gemma::Exposure)>,
}

struct Cards<'a> {
    positions: &'a mut HashMap<String, Pos>,
    order: &'a mut Vec<String>,
    plugs: &'a mut Vec<Socket>,
    film: &'a mut Option<(f64, gemma::Exposure)>,
}

struct Step {
    id: u64,
    name: &'static str,
    state: State,
    aside: Aside,
    bytes: usize,
}

struct Trip {
    way: Way,
    id: u64,
    name: &'static str,
    from: State,
    to: State,
    aside: Aside,
    earlier: Option<Box<Trip>>,
}

#[derive(Debug, Default, PartialEq)]
struct Changes {
    cards: HashSet<String>,
    renamed: HashSet<String>,
    ends: HashSet<String>,
    gone: HashSet<String>,
}

impl Trip {
    fn hops(&self) -> impl Iterator<Item = &Self> {
        std::iter::successors(Some(self), |trip| trip.earlier.as_deref())
    }

    fn start(&self) -> &Self {
        self.hops().last().unwrap_or(self)
    }

    fn camera(&self) -> Option<[Camera; 2]> {
        let [from, _] = self.start().aside.camera?;
        let [_, to] = self.aside.camera?;
        Some([from, to])
    }

    fn goes_on_to(&self, step: &Step) -> bool {
        let joins = match (&self.aside.camera, &step.aside.camera) {
            (None, None) => true,
            (Some([_, here]), Some([next, _])) => here == next,
            _ => false,
        };
        joins && !self.aside.acts() && !step.aside.acts()
    }

    fn place(&self, known: &Interfaces, cards: Cards) {
        let missing = |id: &&String| !cards.positions.contains_key(*id);
        let back: HashSet<_> = known.keys().filter(missing).cloned().collect();
        let (from, to) = (&self.start().from, &self.to);
        if from.film != to.film {
            *cards.film = to.film;
        }
        for (id, at) in &*to.positions {
            let stays = from.positions.get(id) == Some(at);
            if known.contains_key(id) && (back.contains(id) || !stays) {
                cards.positions.insert(id.clone(), *at);
            }
        }
        cards
            .plugs
            .retain(|port| to.plugs.contains(port) || !from.plugs.contains(port));
        for port in &*to.plugs {
            let node = &port.endpoint.node;
            if known.contains_key(node)
                && (back.contains(node) || !from.plugs.contains(port))
                && !cards.plugs.contains(port)
            {
                cards.plugs.push(port.clone());
            }
        }
        if back.is_empty() && same(&from.order, &to.order) {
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

    fn turns(&self, shows: impl Fn(&str, &str) -> bool) -> bool {
        let (from, to) = (&self.from, &self.to);
        let nodes = from.parts.nodes.iter();
        let nodes: HashMap<_, _> = nodes.map(|node| (&node.id, node)).collect();
        let mut kept = (to.parts.nodes.iter())
            .filter_map(|node| Some((node, nodes.get(&node.id).filter(|old| !same(old, node))?)));
        kept.any(|(new, old)| {
            [(&new.args, &old.args), (&new.config, &old.config)]
                .into_iter()
                .any(|(newer, older)| {
                    let mut keys = newer.keys().chain(older.keys());
                    keys.any(|key| newer.get(key) != older.get(key) && shows(&new.id, key))
                })
        })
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
                (
                    old.name != group.name || old.variants != group.variants,
                    group.id.clone(),
                ),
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
            let ports = one.plugs.iter().filter(|port| !other.plugs.contains(port));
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
            let places = self.to.positions.iter();
            let moved = places.filter(|(id, at)| {
                let from = self.from.positions.get(*id);
                from.is_some_and(|from| from != *at)
            });
            changes.cards.extend(moved.map(|(id, _)| id.clone()));
        }
        if old.connections != new.connections {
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
    count: u64,
    open: Option<u64>,
    drag: Option<(u64, State)>,
    trip: Option<Trip>,
}

impl History {
    pub fn untouched(&self) -> bool {
        self.past.is_empty() && self.future.is_empty() && self.open.is_none()
    }

    fn state(&self, view: &View) -> State {
        let trip = self.trip.as_ref().map(|trip| &trip.to);
        let steps = self.past.last().or(self.future.last());
        let like = trip.or(steps.map(|step| &step.state));
        let snapshot = &view.worker.snapshot;
        let parts = match trip {
            Some(goal) => goal.parts.clone(),
            None => Parts::of(
                &snapshot.graph,
                &snapshot.brought,
                &view.worker.library,
                like.map(|like| &like.parts),
            ),
        };
        State {
            parts,
            positions: share(like.map(|like| &like.positions), view.positions),
            order: share(like.map(|like| &like.order), &view.order.to_vec()),
            plugs: share(like.map(|like| &like.plugs), view.plugs),
            film: view.film,
        }
    }

    fn record_edit(&mut self, edit: &Edited, view: &View) {
        let Some((step, name)) = view.worker.step_made() else {
            return;
        };
        if let Some((started, _)) = &self.drag {
            if *started == step {
                return;
            }
            self.finish_drag(view.worker);
        }
        if let Some(code) = edit.rewrite.as_deref() {
            let aside = Aside {
                code: Some(code.clone()),
                ..Aside::default()
            };
            return self.record_with(step, name, self.state(view), aside.reversed());
        }
        if self.open == Some(step) {
            return;
        }
        let before = self.state(view);
        if view.worker.dragged_edit() {
            self.drag = Some((step, before));
        } else if before.leads_to(&edit.snapshot, view.worker) {
            let name = if edit.shut.is_some() {
                DISCONNECT_AND_CLOSE
            } else {
                name
            };
            self.record(step, name, before);
        }
    }

    pub(super) fn finish_drag(&mut self, worker: &Worker) -> bool {
        if let Some((step, before)) = self.drag.take()
            && before.leads_to(&worker.snapshot, worker)
        {
            self.record(step, "setting", before);
            return true;
        }
        false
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
        self.count += 1;
        self.push(self.count, name, before, aside);
    }

    fn push(&mut self, id: u64, name: &'static str, state: State, aside: Aside) {
        if let Some(last) = self.past.last_mut() {
            last.bytes = last.state.weight(&state) + last.aside.weight();
        }
        self.past.push(Step {
            id,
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

    pub(super) fn position(&self) -> [Option<u64>; 2] {
        [&self.past, &self.future].map(|steps| steps.last().map(|step| step.id))
    }

    pub(super) fn before(&self, id: u64, project: &gemma::Project) -> Option<compare::Before> {
        let steps = self.past.iter().rev();
        let (at, step) = steps.clone().enumerate().find(|(_, step)| step.id == id)?;
        let state = &step.state;
        let mut workspace = workspace::Workspace::from(gemma::Sheet::default());
        workspace.graph = state.parts.graph();
        workspace.brought = (*state.parts.brought).clone();
        workspace.layout =
            workspace::Layout::new(&state.positions, &state.order, &state.plugs, None);
        workspace.layout.exposure = state.film.map(|(_, exposure)| exposure).unwrap_or_default();
        let mut extras = compare::Extras::default();
        let mut titles = steps
            .clone()
            .take(at + 1)
            .filter_map(|s| s.aside.title.as_ref());
        if let Some(first) = titles.next() {
            let old = &titles.next_back().unwrap_or(first)[1];
            if old != &first[0] {
                extras
                    .notices
                    .push(format!("Project name   {old} → {}", first[0]));
            }
        }
        let mut edits = BTreeMap::new();
        for code in steps
            .take(at + 1)
            .filter_map(|step| step.aside.code.as_ref())
        {
            edits.entry(&code.path).or_insert((code, code)).1 = code;
        }
        for (first, code) in edits.into_values() {
            if code.reaches_start_of(first) {
                continue;
            }
            extras.edited.insert(code.path.clone());
            if let Some((kind, _)) = project.nodes.iter().find(|(_, path)| **path == code.path) {
                extras.code.insert(kind.clone());
            } else {
                let file = code.path.file_name().unwrap_or_default().to_string_lossy();
                extras.notices.push(format!("Code changed · {file}"));
            }
        }
        let title = if at == 0 {
            "1 edit ago".into()
        } else {
            format!("{} edits ago", at + 1)
        };
        Some(compare::Before {
            group: None,
            title,
            workspace,
            extras,
            cards: None,
        })
    }

    pub(super) fn group_request(
        &mut self,
        before: Option<u64>,
        last: Option<u64>,
    ) -> Result<(), &'static str> {
        if self.position()[0] != last {
            return Err("The project has changed since this request.");
        }
        let start = match before {
            Some(id) => {
                self.past
                    .iter()
                    .position(|s| s.id == id)
                    .ok_or("The beginning of this request has left the undo history.")?
                    + 1
            }
            None => 0,
        };
        let steps = &self.past[start..];
        let first = steps
            .first()
            .ok_or("This request made no changes to undo.")?;
        if steps
            .iter()
            .any(|step| step.name == "file change" || step.aside.title.is_some())
            || steps
                .iter()
                .filter(|step| step.aside.code.is_some())
                .count()
                > 1
        {
            return Err("This request includes file changes that need separate undo steps.");
        }
        let mut aside = first.aside.clone();
        aside.code = steps.iter().find_map(|s| s.aside.code.clone());
        let id = steps.last().unwrap().id;
        let state = first.state.clone();
        self.past.truncate(start);
        self.push(id, "chat request", state, aside);
        Ok(())
    }

    pub(super) fn changes(&self, way: Way, most: usize) -> impl Iterator<Item = (bool, Graph)> {
        let steps = match way {
            Way::Undo => &self.past,
            Way::Redo => &self.future,
        };
        steps
            .iter()
            .rev()
            .take(most)
            .map(|step| (step.aside.code.is_some(), step.state.parts.graph()))
    }

    pub fn entries(&self, way: Way, most: usize) -> Vec<(u64, &'static str)> {
        let steps = match way {
            Way::Undo => &self.past,
            Way::Redo => &self.future,
        };
        let newest = steps.iter().rev().take(most);
        newest.map(|step| (step.id, step.name)).collect()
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
        self.set_out(way, now, step, None);
        Some(goal)
    }

    fn goes_on(&mut self, way: Way) -> Option<Goal> {
        let trip = self.trip.as_ref()?;
        let steps = match way {
            Way::Undo => &mut self.past,
            Way::Redo => &mut self.future,
        };
        let next = |step: &Step| step.aside.acts() || !step.state.same(&trip.to);
        let at = steps.iter().rposition(next)?;
        if !trip.goes_on_to(&steps[at]) {
            return None;
        }
        steps.truncate(at + 1);
        let step = steps.pop()?;
        let trip = self.trip.take()?;
        let goal = Goal {
            parts: step.state.parts.clone(),
            code: None,
        };
        self.set_out(way, trip.to.clone(), step, Some(Box::new(trip)));
        Some(goal)
    }

    fn set_out(&mut self, way: Way, from: State, step: Step, earlier: Option<Box<Trip>>) {
        let back = step.aside.clone().reversed();
        self.follow(way, step.id, step.name, from.clone(), back);
        self.trip = Some(Trip {
            way,
            id: step.id,
            name: step.name,
            from,
            to: step.state,
            aside: step.aside,
            earlier,
        });
    }

    pub fn last(&self) -> Option<u64> {
        self.open
    }

    fn renames(&self) -> Option<[String; 2]> {
        self.trip.as_ref()?.aside.title.clone()
    }

    fn follow(&mut self, way: Way, id: u64, name: &'static str, state: State, aside: Aside) {
        match way {
            Way::Undo => self.future.push(Step {
                id,
                name,
                state,
                aside,
                bytes: 0,
            }),
            Way::Redo => self.push(id, name, state, aside),
        }
    }

    fn clear(&mut self) {
        *self = Self {
            count: self.count,
            ..Self::default()
        };
    }

    fn arrive(&mut self, there: bool, code: Option<&Rewrite>) -> Option<Trip> {
        let mut trip = self.trip.take()?;
        loop {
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
                self.follow(way, trip.id, trip.name, trip.to, trip.aside);
            }
            trip = *trip.earlier?;
        }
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
                for (key, value) in left {
                    let map = if next.args.contains_key(&key) {
                        &mut next.args
                    } else {
                        &mut next.config
                    };
                    map.insert(key, value);
                }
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

    pub fn rename(&mut self, old: &str, new: &str) {
        self.change_nodes(|node| {
            (node.kind == old).then(|| {
                let mut node = node.clone();
                node.kind = new.into();
                node
            })
        });
    }

    pub fn part(&mut self, ways: impl Fn(&HashMap<String, Pos>) -> Vec<(String, Pos)>) {
        let steps = [&mut self.past, &mut self.future, &mut self.kept];
        let states = steps.into_iter().flatten().map(|step| &mut step.state);
        let held = self.drag.iter_mut().map(|(_, state)| state);
        let trips = self.trip.iter_mut();
        let trips = trips.flat_map(|trip| [&mut trip.from, &mut trip.to]);
        let mut parted = HashMap::new();
        for state in states.chain(held).chain(trips) {
            let places = &state.positions;
            let next = parted.entry(Arc::as_ptr(places)).or_insert_with(|| {
                let mut next = places.clone();
                for (id, way) in ways(places) {
                    let at = Arc::make_mut(&mut next).get_mut(&id);
                    at.into_iter().for_each(|at| *at += way);
                }
                (places.clone(), next)
            });
            state.positions = next.1.clone();
        }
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
