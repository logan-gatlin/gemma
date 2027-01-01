#[cfg(test)]
use gemma::words;
use gemma::{
    Connection, Endpoint, Error, Graph, GraphError, Interface, Interfaces, LiveGraph, Node, Ports,
    Shape, Values, node_id,
};
use serde::Deserialize as _;
use serde_json::Value;
#[cfg(test)]
use serde_json::json;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    sync::{Arc, OnceLock},
};

use super::{controls::Target, stash::Note, windows::Windows};

mod channels;
mod clipboard;
mod fit;
mod groups;
mod refusal;
mod variants;

pub use channels::{Air, Radio, channel_name};
pub use clipboard::excerpt;
pub(super) use groups::free_name;
pub use groups::{LONGEST_NAME, SHARED, TOO_FEW, dissolve, tidy};
pub use refusal::{Misplaced, Refusal};

pub const NODE_GONE: &str = "That node is gone.";
const GROUP_GONE: &str = "That group is gone.";

#[derive(Clone)]
struct Original {
    argument: bool,
    stored: Option<Value>,
    default: Option<Value>,
}

#[derive(Clone, Default)]
pub(super) struct Starting(Arc<BTreeMap<String, BTreeMap<String, Original>>>);

fn overrides(node: &mut Node, argument: bool) -> &mut gemma::Settings {
    if argument {
        &mut node.args
    } else {
        &mut node.config
    }
}

impl Starting {
    fn remember(&mut self, node: &Node, key: &str, argument: bool, specs: &Interfaces) {
        if self
            .0
            .get(&node.id)
            .is_some_and(|keys| keys.contains_key(key))
        {
            return;
        }
        let map = if argument { &node.args } else { &node.config };
        let stored = map.get(key).cloned();
        let default = if stored.is_none() {
            specs
                .get(&node.id)
                .and_then(|spec| spec.written(key))
                .cloned()
        } else {
            None
        };
        let entries = Arc::make_mut(&mut self.0)
            .entry(node.id.clone())
            .or_default();
        entries.insert(
            key.to_owned(),
            Original {
                argument,
                stored,
                default,
            },
        );
    }

    fn write(
        &mut self,
        node: &mut Node,
        key: String,
        value: Value,
        argument: bool,
        specs: &Interfaces,
    ) {
        self.remember(node, &key, argument, specs);
        if self.0[&node.id][&key].default.as_ref() == Some(&value) {
            overrides(node, argument).shift_remove(&key);
        } else {
            overrides(node, argument).insert(key, value);
        }
    }

    pub fn restore(&self, node: &mut Node) {
        if let Some(keys) = self.0.get(&node.id) {
            for (key, first) in keys {
                let map = overrides(node, first.argument);
                if let Some(value) = &first.stored {
                    map.insert(key.clone(), value.clone());
                } else {
                    map.shift_remove(key);
                }
            }
        }
    }

    pub fn changed(&self, snapshot: &super::worker::Snapshot) -> bool {
        self.0.iter().any(|(id, keys)| {
            snapshot.node(id).is_some_and(|node| {
                keys.iter().any(|(key, first)| {
                    let map = if first.argument {
                        &node.args
                    } else {
                        &node.config
                    };
                    map.get(key) != first.stored.as_ref()
                })
            })
        })
    }
}

#[derive(Default)]
struct OpenInputs {
    ports: HashMap<String, HashMap<String, usize>>,
    ends: Vec<Vec<Endpoint>>,
}

impl OpenInputs {
    fn new(graph: &Graph) -> Self {
        let mut open = Self::default();
        for ends in graph.open_inputs() {
            for end in &ends {
                open.ports
                    .entry(end.node.clone())
                    .or_default()
                    .insert(end.port.clone(), open.ends.len());
            }
            open.ends.push(ends.into_iter().cloned().collect());
        }
        open
    }

    fn touched(&self, id: &str, values: &Values) -> impl Iterator<Item = &[Endpoint]> {
        let ports = self.ports.get(id);
        let inputs: BTreeSet<_> = values.keys().filter_map(|key| ports?.get(key)).collect();
        inputs.into_iter().map(move |&i| self.ends[i].as_slice())
    }
}

#[derive(Clone)]
pub struct Insertion {
    pub host: String,
    pub field: String,
    pub index: usize,
    pub bindings: Vec<gemma::Binding>,
}

impl Insertion {
    pub fn apply(&self, graph: &Graph, specs: &Interfaces) -> Result<Graph, String> {
        let mut graph = graph.clone();
        for (i, binding) in self.bindings.iter().enumerate() {
            graph.mount(
                specs,
                &self.host,
                &self.field,
                self.index + i,
                binding.clone(),
            )?;
        }
        Ok(graph)
    }
}

pub struct Document {
    pub live: LiveGraph,
    pub graph: Graph,
    open: OnceLock<OpenInputs>,
    pub(super) wiring: OnceLock<super::worker::Wiring>,
    pub(super) next_id: usize,
    brought: BTreeMap<String, variants::Brought>,
    pub(super) note: Option<Note>,
    pub(super) windows: Windows,
    pub(super) held: Option<String>,
    pub(super) popup: Option<Target>,
    pub(super) faces: Arc<Value>,
    pub(super) density: f32,
    pub(super) touch: u64,
    pub(super) trying: bool,
    pub(super) checking: Option<Box<super::compare::Check>>,
}

fn compatible_ports(
    old: &Ports,
    name: &str,
    new: &Ports,
    rewrites: impl Fn(&str, &Shape) -> Option<bool>,
) -> Vec<usize> {
    let position = old.get_index_of(name);
    let ports = new.iter().enumerate();
    let mut options: Vec<_> = ports
        .filter_map(|(i, (key, shape))| {
            let place = (Some(i) != position, shape != &old[name]);
            Some(((key != name, rewrites(key, shape)?, place), i))
        })
        .collect();
    options.sort();
    options.into_iter().map(|(_, i)| i).collect()
}

fn rewrites(source: &Interface, output: &str, wanted: &Shape) -> Option<bool> {
    let given = source.outputs.get(output)?;
    wanted.takes(given).then(|| wanted.rewrites(given))
}

pub(super) use gemma::match_inputs;

fn row_moves(
    before: &[Option<String>],
    after: &[Option<String>],
    cabled: BTreeSet<usize>,
) -> BTreeMap<usize, usize> {
    let mut used = BTreeSet::new();
    let mut moves = BTreeMap::new();
    for (i, old) in before.iter().enumerate() {
        if let Some(label) = old.as_deref().filter(|s| !s.is_empty())
            && let Some(j) = after
                .iter()
                .enumerate()
                .position(|(j, name)| !used.contains(&j) && name.as_deref() == Some(label))
        {
            used.insert(j);
            moves.insert(i, j);
        }
    }
    let mut displaced = vec![];
    for &i in &cabled {
        if moves.contains_key(&i) {
            continue;
        }
        if (i >= before.len() && i < after.len()) || !used.insert(i) {
            displaced.push(i);
        }
    }
    let mut empty = (after.len()..).filter(|i| !used.contains(i));
    for i in displaced {
        moves.insert(i, empty.next().unwrap());
    }
    moves.retain(|a, b| a != b && cabled.contains(a));
    moves
}

pub(super) fn changed_texts<'a>(
    old: &'a Interface,
    new: &'a Interface,
    kind: Option<&gemma::Metadata>,
) -> Vec<(&'a str, &'a str)> {
    let choices = kind.map(|kind| &kind.choices);
    let mut texts = vec![];
    for (key, now) in &new.config {
        let was = old.config.get(key).and_then(Value::as_str);
        let chosen = |text: &str| {
            choices.is_some_and(|all| all.get(text).is_some_and(|own| own.contains_key(key)))
        };
        if let Some(pair) = was.zip(now.as_str())
            && pair.0 != pair.1
            && !chosen(pair.0)
        {
            texts.push(pair);
        }
    }
    texts
}

pub(super) fn renamed<'a>(
    old: &'a Interface,
    new: &'a Interface,
    input: bool,
    texts: &[(&str, &str)],
) -> Option<[&'a String; 2]> {
    let ports = |spec: &'a Interface| -> Vec<_> {
        let ports = if input { &spec.inputs } else { &spec.outputs };
        let ports = ports.keys().filter(|port| !spec.covers(input, port));
        ports.collect()
    };
    let (old, new) = (ports(old), ports(new));
    let only = |ports: &[&'a String], others: &[&String]| {
        let mut left = (0..ports.len()).filter(|&at| !others.contains(&ports[at]));
        left.next().filter(|_| left.next().is_none())
    };
    let place = only(&old, &new).filter(|place| only(&new, &old) == Some(*place))?;
    let [gone, come] = [old[place], new[place]];
    let places = |text: &str, name: &str| -> Vec<[usize; 2]> {
        let part = |c: char| c.is_alphanumeric() || c == '_';
        let whole = |&(at, _): &(usize, &str)| {
            !text[..at].ends_with(part) && !text[at + name.len()..].starts_with(part)
        };
        let found = text.match_indices(name).filter(whole);
        found.map(|(at, _)| [at, at + name.len()]).collect()
    };
    let written = |(was, now): &(&str, &str)| {
        let now_at = places(now, come);
        places(was, gone).iter().any(|[from, to]| {
            let same = |[start, end]: &[usize; 2]| {
                was[..*from] == now[..*start] || was[*to..] == now[*end..]
            };
            now_at.iter().any(same)
        })
    };
    texts.iter().any(written).then_some([gone, come])
}

pub fn fresh_id(graph: &Graph, kind: &str, next: &mut usize) -> String {
    let stem = node_id(kind);
    loop {
        let id = format!("{stem}-{next}");
        *next += 1;
        if !graph.project().any(|entry| entry.id == id) {
            return id;
        }
    }
}

fn keep_rows(node: &mut Node, id: &str, rows: impl Iterator<Item = String>, wires: &[Connection]) {
    let wired: HashSet<_> = wires
        .iter()
        .filter(|c| c.to.node == id)
        .map(|c| &c.to.port)
        .collect();
    node.open.extend(rows.filter(|port| !wired.contains(port)));
}

fn hold_rows(graph: &mut Graph, specs: &Interfaces, id: &str, name: &str) {
    let Some(spec) = specs.get(id) else {
        return;
    };
    let Some(group) = spec
        .groups
        .values()
        .find(|group| group.members.iter().any(|member| member == name))
    else {
        return;
    };
    if let Some(node) = graph.nodes.iter_mut().find(|node| node.id == id) {
        keep_rows(node, id, group.members.iter().cloned(), &graph.connections);
    }
}

fn close_row(node: &mut Node, name: &str, spec: &Interface, wires: &mut Vec<Connection>) {
    let Some(key) = spec.owner(true, name) else {
        return;
    };
    let Some(group) = spec.groups.get(key) else {
        return;
    };
    if group.min == 0
        && group.members.len() == 1
        && spec.config.get(key).is_some_and(Value::is_array)
    {
        node.config.insert(key.to_owned(), Value::Array(Vec::new()));
    }
    for peer in &group.beside {
        let port = format!("{peer}{}", &name[key.len()..]);
        node.config.shift_remove(&port);
        node.open.remove(&port);
        wires.retain(|wire| wire.to.node != node.id || wire.to.port != port);
    }
}

fn trim_mixers(graph: &mut Graph) {
    let mut mixers = graph.nodes.iter_mut().filter(|node| {
        node.kind == "@gemma/sound#sound-mix"
            && (node.config.contains_key("solo") || node.config.contains_key("faders"))
    });
    let Some(first) = mixers.next() else {
        return;
    };
    let wired: HashSet<_> = graph
        .connections
        .iter()
        .map(|c| (&c.to.node, &*c.to.port))
        .collect();
    for node in std::iter::once(first).chain(mixers) {
        let connected = |port: &str| wired.contains(&(&node.member.id, port));
        if let Some(Value::String(solo)) = node.config.get("solo")
            && !connected(solo)
        {
            node.config.shift_remove("solo");
        }
        if let Some(Value::Object(faders)) = node.config.get_mut("faders") {
            faders.retain(|port, _| connected(port));
        }
    }
}

fn carry(wires: &mut Vec<Connection>, moved: Connection, to: &Endpoint) -> bool {
    if let Some(other) = wires.iter().position(|wire| wire.to == *to) {
        let other = wires.remove(other);
        if other.from == moved.from {
            return false;
        }
        wires.push(Connection::new(other.from, moved.to));
    }
    wires.push(Connection::new(moved.from, to.clone()));
    true
}

impl Document {
    pub fn new(live: LiveGraph) -> Self {
        Self {
            live,
            graph: Graph::default(),
            open: OnceLock::new(),
            wiring: OnceLock::new(),
            next_id: 1,
            brought: BTreeMap::new(),
            note: None,
            windows: Windows::default(),
            held: None,
            popup: None,
            faces: Arc::default(),
            density: 1.,
            touch: 0,
            trying: false,
            checking: None,
        }
    }

    pub fn tend_windows(&self) {
        self.windows.tend(&self.monitors());
    }

    pub fn monitors(&self) -> BTreeMap<&str, &str> {
        let nodes = self.graph.nodes.iter().filter_map(|node| {
            if node.kind != crate::page::SCREEN || !self.live.runs(&node.id) {
                return None;
            }
            let monitor = node.saved("monitor");
            let monitor = monitor.and_then(|monitor| monitor.as_str());
            Some((&*node.id, monitor.unwrap_or_default()))
        });
        nodes.collect()
    }

    #[cfg(test)]
    pub async fn demo() -> Result<Self, Box<dyn std::error::Error>> {
        use crate::fixture::Fixture;
        let mut engine =
            gemma::Engine::for_editor(include_str!("../prelude.ts"), super::catalog::BUDGET)?;
        for (kind, source) in super::samples::NODES {
            engine.fixture(kind, source)?;
        }
        let graph = super::workspace::Workspace::bare().graph;
        let mut doc = Self::new(engine.live(&graph)?);
        doc.next_id = graph.nodes.len() + 1;
        doc.graph = graph;
        Ok(doc)
    }

    pub(super) fn commit(&mut self, candidate: Graph) -> Result<(), Refusal> {
        self.commit_with(candidate, &[], None)
    }

    fn commit_wires(&mut self, candidate: Graph, ends: &[Endpoint]) -> Result<(), Refusal> {
        self.commit_with(candidate, &[], Some(ends))
    }

    fn commit_with(
        &mut self,
        mut candidate: Graph,
        changed: &[String],
        ends: Option<&[Endpoint]>,
    ) -> Result<(), Refusal> {
        let result = self.apply_graph(&mut candidate, changed, ends);
        result.map_err(|error| self.refuse(error, &candidate))
    }

    fn apply_graph(
        &mut self,
        candidate: &mut Graph,
        changed: &[String],
        ends: Option<&[Endpoint]>,
    ) -> Result<(), Error> {
        if candidate.connections != self.graph.connections {
            trim_mixers(candidate);
        }
        let mut next = self.live.prepare(candidate)?;
        let mut renamed = false;
        for id in changed {
            self.typed(candidate, id, next.interfaces())?;
            renamed |= self.follow_name(candidate, id, next.interfaces());
            renamed |= self.follow_rows(candidate, id, &next);
        }
        if renamed {
            next = self.live.prepare(candidate)?;
        }
        if let Some(error) = ends.and_then(|ends| self.unfit(candidate, ends, next.interfaces())) {
            return Err(error.into());
        }
        candidate.check_variants(next.routes(), next.interfaces())?;
        if self.trying {
            return Ok(());
        }
        candidate.enroll(next.interfaces());
        let rewired = !next.same_wiring(&self.graph);
        if rewired {
            next.mark_late(candidate);
        }
        if let Some(check) = &self.checking {
            check.validate(candidate, next.interfaces())?;
        }
        self.live.install(next)?;
        if rewired {
            self.open.take();
            self.wiring.take();
        }
        self.graph = std::mem::take(candidate);
        Ok(())
    }

    fn typed(&self, candidate: &Graph, id: &str, next: &Interfaces) -> Result<(), Error> {
        let old = self.graph.nodes.iter().find(|node| node.id == id);
        let new = candidate.nodes.iter().find(|node| node.id == id);
        let Some((old, new)) = old.zip(new) else {
            return Ok(());
        };
        let refused = next.get(id).into_iter().flat_map(|spec| &spec.refused);
        for (key, fault) in refused {
            if old.config.get(key) != new.config.get(key) || old.args.get(key) != new.args.get(key)
            {
                return Err(Error::Resolve {
                    id: new.id.clone(),
                    kind: new.kind.clone(),
                    message: fault.message.clone(),
                });
            }
        }
        Ok(())
    }

    fn follow_rows(&mut self, graph: &mut Graph, id: &str, next: &gemma::Prepared) -> bool {
        let Some(spec) = next
            .interfaces()
            .get(id)
            .filter(|spec| !spec.output_groups.is_empty())
        else {
            return false;
        };
        let mut wired: BTreeMap<&str, BTreeSet<usize>> = BTreeMap::new();
        for end in graph
            .connections
            .iter()
            .map(|wire| &wire.from)
            .filter(|end| end.node == id)
        {
            if let Some(key) = spec.owner(false, &end.port)
                && let Ok(index) = end.port[key.len()..].parse()
            {
                wired.entry(key).or_default().insert(index);
            }
        }
        if wired.is_empty() {
            return false;
        }
        let Some(pair) = self.live.preview_change(id, next) else {
            return false;
        };
        let [Some(before), Some(after)] = pair.map(|mut value| {
            serde_json::from_value::<super::widget::Card>(value["card"].take()).ok()
        }) else {
            return false;
        };
        let mut moves = HashMap::new();
        for (key, cabled) in wired {
            let rows = [&before, &after].map(|card| {
                let mut names =
                    vec![None; card.ports.outlets.get(key).copied().unwrap_or_default()];
                card.visit(&mut |part| {
                    for anchor in &part.anchors {
                        if let Some(name) =
                            anchor.output.as_deref().and_then(|s| s.strip_prefix(key))
                            && let Ok(index) = name.parse::<usize>()
                            && let Some(row) = names.get_mut(index)
                        {
                            row.clone_from(&anchor.label);
                        }
                    }
                });
                names
            });
            if rows.iter().flatten().all(Option::is_none) {
                continue;
            }
            for (i, j) in row_moves(&rows[0], &rows[1], cabled) {
                moves.insert(format!("{key}{i}"), format!("{key}{j}"));
            }
        }
        if moves.is_empty() {
            return false;
        }
        for wire in &mut graph.connections {
            if wire.from.node == id
                && let Some(port) = moves.get(&wire.from.port)
            {
                wire.from.port.clone_from(port);
            }
        }
        true
    }

    fn follow_name(&self, candidate: &mut Graph, id: &str, next: &Interfaces) -> bool {
        let old = self.live.interfaces().get(id);
        let nodes = candidate.nodes.iter_mut();
        let (Some((old, new)), Some(node)) = (
            old.zip(next.get(id)),
            nodes.into_iter().find(|node| node.id == id),
        ) else {
            return false;
        };
        let texts = changed_texts(old, new, self.live.metadata(&node.kind));
        let mut moved = false;
        for input in [true, false] {
            let Some([gone, come]) = renamed(old, new, input, &texts) else {
                continue;
            };
            if input && (node.config.contains_key(come) || node.open.contains(come))
                || candidate.connections.iter().any(|wire| {
                    let end = if input { &wire.to } else { &wire.from };
                    end.node == id && end.port == *come
                })
            {
                continue;
            }
            for wire in &mut candidate.connections {
                let end = if input { &mut wire.to } else { &mut wire.from };
                if end.node == id && end.port == *gone {
                    end.port.clone_from(come);
                    moved = true;
                }
            }
            if input && node.open.remove(gone) {
                node.open.insert(come.clone());
                moved = true;
            }
            if input && let Some(value) = node.config.shift_remove(gone) {
                node.config.insert(come.clone(), value);
                moved = true;
            }
        }
        moved
    }

    fn unfit(&self, candidate: &Graph, ends: &[Endpoint], next: &Interfaces) -> Option<GraphError> {
        let wires = candidate.connections.iter();
        let wires: Vec<_> = wires.filter(|wire| ends.contains(&wire.to)).collect();
        let covers = |input: bool, end: &Endpoint| {
            let spec = next.get(&end.node);
            spec.is_some_and(|spec| spec.covers(input, &end.port))
        };
        for Connection { from, to, .. } in &wires {
            if covers(false, from) {
                return Some(GraphError::UnknownOutput(from.clone()));
            }
            if covers(true, to) || candidate.clipped(next, &to.node, &to.port, true) {
                return Some(GraphError::UnknownInput(to.clone()));
            }
        }
        let known = |id: &str, port: &str| self.live.interfaces().get(id)?.misfits.get(port);
        let mut reached = ends.iter().flat_map(|end| candidate.reached(end));
        let misfit = reached.find_map(|end| next.get(&end.node)?.misfits.get(&end.port));
        let looped = || {
            next.iter().find_map(|(id, spec)| {
                spec.misfits.iter().find_map(|(port, error)| {
                    let fresh = !known(id, port).is_some_and(GraphError::is_loop);
                    (fresh && error.is_loop()).then_some(error)
                })
            })
        };
        misfit.or_else(looped).cloned()
    }

    pub fn add(&mut self, kind: &str) -> Result<String, Refusal> {
        self.add_to(None, kind)
    }

    pub fn add_to(&mut self, group: Option<&str>, kind: &str) -> Result<String, Refusal> {
        let mut next = self.next_id;
        let id = fresh_id(&self.graph, kind, &mut next);
        let mut graph = self.graph.clone();
        graph.nodes.push(Node::new(&id, kind));
        if let Some(home) = group {
            let home = graph.groups.iter_mut().find(|group| group.id == home);
            home.ok_or(GROUP_GONE)?.members.push(id.clone());
        }
        self.commit(graph)?;
        self.next_id = next;
        Ok(id)
    }

    pub fn swap(&mut self, id: &str, kind: &str) -> Result<String, Refusal> {
        let clip = Graph {
            nodes: vec![Node::new("main", kind)],
            ..Graph::default()
        };
        self.swap_from(id, &clip, "main")
    }

    pub fn swap_from(&mut self, id: &str, clip: &Graph, main: &str) -> Result<String, Refusal> {
        let fresh = clip.nodes.iter().find(|n| n.id == main).ok_or(NODE_GONE)?;
        let mut candidate = self.graph.clone();
        let node = candidate
            .nodes
            .iter_mut()
            .find(|node| node.id == id)
            .ok_or(NODE_GONE)?;
        let mut next = self.next_id;
        let new_id = fresh_id(&self.graph, &fresh.kind, &mut next);
        *node = fresh.clone();
        node.id.clone_from(&new_id);
        for group in &mut candidate.groups {
            for member in &mut group.members {
                if member == id {
                    member.clone_from(&new_id);
                }
            }
        }
        let (mut shown, faces) = self
            .live
            .rehearse(clip, true)
            .map_err(|error| self.failure(error))?;
        let mut defaults = Arc::unwrap_or_clone(shown.remove(main).ok_or(NODE_GONE)?);
        let ports = faces
            .get(main)
            .and_then(|face| super::widget::FacePorts::deserialize(&face["card"]["ports"]).ok())
            .unwrap_or_default();
        ports.offer(&mut defaults);
        defaults
            .inputs
            .retain(|name, _| !defaults.unused.contains(name));
        defaults
            .groups
            .retain(|name, _| !defaults.unused.contains(name));
        let routes = self.routes();
        let specs = self.interfaces(&routes);
        let old = &specs[id];
        let mut incoming: Vec<_> = self
            .graph
            .connections
            .iter()
            .filter(|c| c.to.node == id)
            .collect();
        for (prefix, group) in &defaults.groups {
            let first = group.members.len();
            for index in first..first + incoming.len() {
                defaults
                    .inputs
                    .insert(format!("{prefix}{index}"), group.shape.clone());
            }
        }
        incoming.sort_by_key(|c| {
            let named = defaults
                .inputs
                .get(&c.to.port)
                .is_some_and(|shape| specs[&c.from.node].gives(&c.from.port, shape));
            (!named, old.inputs.get_index_of(&c.to.port))
        });
        let options: Vec<_> = incoming
            .iter()
            .map(|c| {
                let source = &specs[&c.from.node];
                let mut ports =
                    compatible_ports(&old.inputs, &c.to.port, &defaults.inputs, |_, input| {
                        rewrites(source, &c.from.port, input)
                    });
                ports.retain(|&port| {
                    let (name, _) = defaults.inputs.get_index(port).unwrap();
                    *name == c.to.port || !defaults.covers(true, name)
                });
                let role = old.role(&c.to.port);
                ports.sort_by_key(|&port| {
                    let (name, input) = defaults.inputs.get_index(port).unwrap();
                    let other = *name != c.to.port;
                    let given = &source.outputs[&c.from.port];
                    let fits = input.accepts(given);
                    (other && !fits, other && defaults.role(name) != role)
                });
                ports
            })
            .collect();
        candidate
            .connections
            .retain(|c| c.from.node != id && c.to.node != id);
        for (port, source) in match_inputs(&options, defaults.inputs.len())
            .into_iter()
            .enumerate()
        {
            if let Some(source) = source {
                let mut wire = incoming[source].clone();
                wire.to.node = new_id.clone();
                wire.to.port = defaults.inputs.get_index(port).unwrap().0.clone();
                candidate.connections.push(wire);
            }
        }
        for (prefix, group) in &defaults.groups {
            let row = |c: &Connection| c.to.port.strip_prefix(prefix)?.parse::<u32>().ok();
            let taken = candidate.connections.iter().filter(|c| c.to.node == new_id);
            let first = group.members.len();
            if let Some(last) = taken.filter_map(row).max()
                && last >= first as u32
            {
                keep_rows(
                    node,
                    &new_id,
                    (0..=last).map(|row| format!("{prefix}{row}")),
                    &candidate.connections,
                );
            }
        }

        let sources = candidate
            .connections
            .iter()
            .filter(|c| c.to.node == new_id)
            .map(|c| (c.to.port.as_str(), routes.source(&c.from)))
            .collect();
        let replacement = self.live.preview_node(node, sources);
        for host in &mut candidate.nodes {
            for binding in host.slots.values_mut().flat_map(gemma::Slot::items_mut) {
                if binding.node == id {
                    binding.node.clone_from(&new_id);
                }
            }
        }
        let mut replacement = replacement.map_err(|error| self.failure(error))?;
        ports.offer(&mut replacement);
        replacement
            .outputs
            .retain(|name, _| !replacement.gone.contains(name));
        candidate.connections.retain_mut(|wire| {
            if wire.from.node != id {
                return true;
            }
            let expected = &replacement.inputs[&wire.to.port];
            let choices = compatible_ports(
                &specs[id].outputs,
                &wire.from.port,
                &replacement.outputs,
                |output, _| rewrites(&replacement, output, expected),
            );
            let Some(&index) = choices.first() else {
                return false;
            };
            wire.from = Endpoint {
                node: new_id.clone(),
                port: replacement.outputs.get_index(index).unwrap().0.clone(),
            };
            true
        });
        for wire in self
            .graph
            .connections
            .iter()
            .filter(|c| c.from.node == id && c.to.node != id)
        {
            let expected = &specs[&wire.to.node].inputs[&wire.to.port];
            let choices = compatible_ports(
                &specs[id].outputs,
                &wire.from.port,
                &replacement.outputs,
                |output, _| rewrites(&replacement, output, expected),
            );
            if let Some(&index) = choices.first() {
                let mut wire = wire.clone();
                wire.from.node = new_id.clone();
                wire.from.port = replacement.outputs.get_index(index).unwrap().0.clone();
                candidate.connections.push(wire);
            }
        }
        let cables = self.graph.connections.len();
        self.commit(candidate)?;
        self.note = fit::misfits(cables - self.graph.connections.len(), "cable");
        self.next_id = next;
        Ok(new_id)
    }

    pub fn wear(&mut self, id: &str, kind: &str) -> Result<(), Refusal> {
        let mut graph = self.graph.clone();
        let mut nodes = graph.nodes.iter_mut();
        nodes.find(|node| node.id == id).ok_or(NODE_GONE)?.kind = kind.into();
        self.recode(&graph)
            .map_err(|error| self.refuse(error, &graph))?;
        self.brought.retain(|_, own| !own.holds(id));
        Ok(())
    }

    pub fn mount(&mut self, place: Insertion) -> Result<(), Refusal> {
        let mut specs = self.interfaces(&self.routes());
        for binding in &place.bindings {
            self.offer_ports(&mut specs, &binding.node);
        }
        self.commit(place.apply(&self.graph, &specs)?)
    }

    pub fn reclip(
        &mut self,
        child: String,
        inputs: gemma::Clips,
        outputs: gemma::Clips,
    ) -> Result<(), Refusal> {
        let (host, field, _) = self.graph.mounted(&child).ok_or(NODE_GONE)?;
        let (host, field) = (host.to_owned(), field.to_owned());
        let items = &self.live.interfaces()[&host].slots[&field].items;
        let index = items
            .iter()
            .position(|item| item.node == child)
            .ok_or(NODE_GONE)?;
        self.mount(Insertion {
            host,
            field,
            index,
            bindings: vec![gemma::Binding {
                node: child,
                inputs,
                outputs,
            }],
        })
    }

    pub fn unmount(&mut self, child: &str) -> Result<(), Refusal> {
        let mut graph = self.graph.clone();
        graph.unmount(child).ok_or(NODE_GONE)?;
        self.commit(graph)
    }

    pub fn delete(&mut self, ids: &HashSet<String>) -> Result<(), Refusal> {
        let mut graph = self.graph.clone();
        for id in ids {
            graph.unmount(id);
        }
        let inside = ids.iter().flat_map(|id| self.graph.contents(id));
        let ids: HashSet<_> = ids.iter().map(String::as_str).chain(inside).collect();
        let mut ends = HashSet::new();
        graph.nodes.retain(|node| {
            let gone = ids.contains(node.id.as_str());
            if gone {
                ends.insert(node.id.clone());
            }
            !gone
        });
        graph.groups.retain_mut(|group| {
            group.members.retain(|id| !ids.contains(id.as_str()));
            let gone = ids.contains(group.id.as_str());
            if gone {
                ends.extend([group.id.clone(), group.inlet(), group.outlet()]);
            }
            !gone
        });
        graph
            .connections
            .retain(|c| !ends.contains(&c.from.node) && !ends.contains(&c.to.node));
        self.commit(graph)
    }

    fn resolve_input(&self, graph: &mut Graph, mut to: Endpoint) -> Result<Endpoint, String> {
        if let Some(group) = self
            .live
            .interfaces()
            .get(&to.node)
            .and_then(|spec| spec.groups.get(&to.port))
        {
            let next = match group.members.last() {
                None => 0,
                Some(last) => last[to.port.len()..]
                    .parse::<u32>()
                    .ok()
                    .and_then(|n| n.checked_add(1))
                    .ok_or("Input ID limit reached")?,
            };
            let port = format!("{}{next}", to.port);
            let mut nodes = graph.nodes.iter_mut();
            let node = nodes.find(|n| n.id == to.node).ok_or("Unknown node")?;
            if group.members.is_empty()
                && node
                    .config
                    .get(&to.port)
                    .and_then(Value::as_array)
                    .is_some_and(Vec::is_empty)
            {
                node.config.shift_remove(&to.port);
            }
            keep_rows(
                node,
                &to.node,
                group.members.iter().cloned(),
                &graph.connections,
            );
            to.port = port;
        } else {
            hold_rows(graph, self.live.interfaces(), &to.node, &to.port);
        }
        Ok(to)
    }

    pub fn open_input(&mut self, group: Endpoint) -> Result<(), Refusal> {
        let mut graph = self.graph.clone();
        let input = self.resolve_input(&mut graph, group.clone())?;
        if input == group {
            return Err("That input group is no longer available.".into());
        }
        let node = graph
            .nodes
            .iter_mut()
            .find(|n| n.id == input.node)
            .ok_or(NODE_GONE)?;
        node.open.insert(input.port);
        self.commit(graph)
    }

    pub fn remove_input(&mut self, input: &Endpoint) -> Result<(), Refusal> {
        let mut graph = self.graph.clone();
        let node = graph
            .nodes
            .iter_mut()
            .find(|n| n.id == input.node)
            .ok_or(NODE_GONE)?;
        let spec = &self.live.interfaces()[&input.node];
        let mut groups = spec.groups.values();
        let rows = groups.find(|group| group.members.contains(&input.port));
        if let Some(group) = rows {
            if group.members.len() <= group.min {
                return Err(format!("Keep at least {} inputs.", group.min).into());
            }
            keep_rows(
                node,
                &input.node,
                group.members.iter().cloned(),
                &graph.connections,
            );
            node.config.shift_remove(&input.port);
            close_row(node, &input.port, spec, &mut graph.connections);
        }
        let left = spec.stray.contains(&input.port);
        if left {
            node.config.shift_remove(&input.port);
        }
        if !node.open.remove(&input.port) && rows.is_none() && !left {
            return Err("That pinned input is no longer available.".into());
        }
        graph.connections.retain(|c| &c.to != input);
        self.commit(graph)
    }

    pub fn connect(&mut self, mut from: Endpoint, mut to: Endpoint) -> Result<(), Refusal> {
        let mut graph = self.graph.clone();
        if let Some(group) = self
            .live
            .interfaces()
            .get(&from.node)
            .and_then(|spec| spec.output_groups.get(&from.port))
        {
            from.port.push_str(&group.members.len().to_string());
        }
        to = self.resolve_input(&mut graph, to)?;
        self.make_ports(&mut graph, &mut from, &mut to)?;
        graph.connections.retain(|c| c.to != to);
        let ends = [to.clone()];
        graph.connections.push(Connection::new(from, to));
        self.commit_wires(graph, &ends)
    }

    pub fn rewire(&mut self, original: Connection, to: Endpoint) -> Result<(), Refusal> {
        let mut graph = self.graph.clone();
        let Some(index) = graph.connections.iter().position(|c| *c == original) else {
            return Err("That connection changed while you were moving it.".into());
        };
        graph.connections.remove(index);
        let mut to = self.resolve_input(&mut graph, to)?;
        self.make_ports(&mut graph, &mut original.from.clone(), &mut to)?;
        if original.to == to {
            return Ok(());
        }
        if !carry(&mut graph.connections, original.clone(), &to) {
            return Ok(());
        }
        self.commit_wires(graph, &[original.to, to])
    }

    pub fn disconnect(&mut self, endpoint: &Endpoint, input: bool) -> Result<(), Refusal> {
        let mut graph = self.graph.clone();
        graph.connections.retain(|c| {
            if input {
                &c.to != endpoint
            } else {
                &c.from != endpoint
            }
        });
        self.commit(graph)
    }

    pub fn set(&mut self, id: &str, values: Values) -> Result<Vec<String>, Refusal> {
        let free = vec![];
        self.change(
            id,
            gemma::Deed {
                values,
                free,
                play: None,
            },
            None,
        )
    }

    pub(super) fn revert(&mut self, start: &Starting) -> Result<Vec<String>, Refusal> {
        let mut graph = self.graph.clone();
        let mut changed = vec![];
        for node in &mut graph.nodes {
            if start.0.contains_key(&node.id) {
                start.restore(node);
                changed.push(node.id.clone());
            }
        }
        if !changed.is_empty() {
            self.commit_with(graph, &changed, None)?;
        }
        Ok(changed)
    }

    pub(super) fn change(
        &mut self,
        id: &str,
        deed: gemma::Deed,
        mut start: Option<&mut Starting>,
    ) -> Result<Vec<String>, Refusal> {
        let gemma::Deed { values, free, .. } = deed;
        if values.is_empty() && free.is_empty() {
            return Ok(vec![]);
        }
        let mut graph = self.graph.clone();
        let mut changed = vec![];
        if self
            .live
            .interfaces()
            .get(id)
            .is_some_and(|s| s.signature.input_row.is_some())
        {
            let mut updates = BTreeMap::<String, (Values, Vec<String>)>::new();
            for (name, value) in values {
                let target = self.setting_target(id, &name);
                updates
                    .entry(target.node)
                    .or_default()
                    .0
                    .insert(target.port, value);
            }
            for name in free {
                let target = self.setting_target(id, &name);
                updates.entry(target.node).or_default().1.push(target.port);
            }
            for (id, (values, free)) in updates {
                self.write_settings(
                    &mut graph,
                    &id,
                    values,
                    free,
                    start.as_deref_mut(),
                    &mut changed,
                )?;
            }
        } else {
            self.write_settings(&mut graph, id, values, free, start, &mut changed)?;
        }
        self.commit_with(graph, &changed, None)?;
        Ok(changed)
    }

    fn setting_target(&self, id: &str, key: &str) -> Endpoint {
        let mut target = Endpoint {
            node: id.to_owned(),
            port: key.to_owned(),
        };
        while let Some(spec) = self.live.interfaces().get(&target.node)
            && let Some(row) = spec.signature.input_row
        {
            let field = spec.signature.slots.iter().find_map(|(field, decl)| {
                if decl.rack || decl.inputs != (gemma::signatures::Side::Row { row }) {
                    return None;
                }
                let item = spec.slots.get(field)?.items.first()?;
                Some(Endpoint {
                    node: item.node.clone(),
                    port: item.inputs.get(&target.port)?.clone(),
                })
            });
            let Some(next) = field else { break };
            target = next;
        }
        target
    }

    fn write_settings(
        &mut self,
        graph: &mut Graph,
        id: &str,
        values: Values,
        free: Vec<String>,
        mut start: Option<&mut Starting>,
        changed: &mut Vec<String>,
    ) -> Result<(), Refusal> {
        let nodes = self.graph.nodes.iter();
        let at = nodes.clone().position(|n| n.id == id).ok_or(NODE_GONE)?;
        changed.push(id.to_owned());
        let open = self
            .live
            .routes()
            .home(id)
            .map(|_| self.open.get_or_init(|| OpenInputs::new(&self.graph)));
        for ends in open.into_iter().flat_map(|open| open.touched(id, &values)) {
            let mut own = ends.iter().filter(|end| end.node == id);
            let Some(value) = own.find_map(|end| values.get(&end.port)) else {
                continue;
            };
            for end in ends {
                let mut nodes = graph.nodes.iter_mut();
                let node = nodes.find(|node| node.id == end.node).ok_or(NODE_GONE)?;
                let mut saved = node.config.clone();
                saved.extend(node.args.iter().map(|(k, v)| (k.clone(), v.clone())));
                saved.insert(end.port.clone(), value.clone());
                let misfits = self.live.misfits(&node.kind, &saved);
                let misfits = misfits.map_err(|error| self.failure(error))?;
                if !misfits.contains(&end.port) {
                    if let Some(start) = start.as_deref_mut() {
                        start.write(
                            node,
                            end.port.clone(),
                            value.clone(),
                            false,
                            self.live.interfaces(),
                        );
                    } else {
                        node.config.insert(end.port.clone(), value.clone());
                    }
                    hold_rows(graph, self.live.interfaces(), &end.node, &end.port);
                    changed.push(end.node.clone());
                }
            }
        }
        for name in values.keys() {
            hold_rows(graph, self.live.interfaces(), id, name);
        }
        let node = &mut graph.nodes[at];
        let kind = self.live.metadata(&node.kind);
        let argument = |key: &str| kind.is_some_and(|kind| kind.args.contains_key(key));
        for name in free {
            let arg = argument(&name) || node.args.contains_key(&name);
            if let Some(start) = start.as_deref_mut() {
                start.remember(node, &name, arg, self.live.interfaces());
            }
            overrides(node, arg).shift_remove(&name);
            if arg {
                continue;
            }
            let mut groups = self.live.interfaces()[id].groups.values();
            let Some(group) = groups.find(|group| group.members.contains(&name)) else {
                continue;
            };
            if group.members.len() > group.min {
                keep_rows(node, id, group.members.iter().cloned(), &graph.connections);
                close_row(
                    node,
                    &name,
                    &self.live.interfaces()[id],
                    &mut graph.connections,
                );
            }
            node.open.remove(&name);
        }
        for (key, value) in values {
            let arg = argument(&key);
            if let Some(start) = start.as_deref_mut() {
                start.write(node, key, value, arg, self.live.interfaces());
            } else {
                overrides(node, arg).insert(key, value);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::WireSource;
    use crate::fixture::Fixture;

    #[test]
    fn a_rack_takes_the_whole_selection_in_order_or_none_of_it() {
        let mut graph = Graph::default();
        let mut specs = Interfaces::new();
        for id in ["rack", "left", "right"] {
            graph.nodes.push(Node::new(id, id));
            specs.insert(id.into(), Arc::default());
        }
        let field = "steps".to_owned();
        let view = gemma::SlotView {
            rack: true,
            ..Default::default()
        };
        Arc::make_mut(specs.get_mut("rack").unwrap())
            .slots
            .insert(field.clone(), view);
        let place = Insertion {
            host: "rack".into(),
            field,
            index: 0,
            bindings: ["left", "right"]
                .map(|id| gemma::Binding {
                    node: id.into(),
                    ..Default::default()
                })
                .into(),
        };
        let mounted = place.apply(&graph, &specs).unwrap();
        assert_eq!(mounted.nodes[0].slots["steps"].items(), place.bindings);
        specs.remove("right");
        assert!(place.apply(&graph, &specs).is_err());
        assert!(graph.mounted("left").is_none());
    }

    fn refresh(doc: &mut Document) {
        let ids = doc.live.interfaces().keys().cloned().collect::<Vec<_>>();
        assert!(!doc.live.refresh(&ids).unwrap());
    }

    fn port(node: &str, port: &str) -> Endpoint {
        Endpoint {
            node: node.into(),
            port: port.into(),
        }
    }

    #[tokio::test]
    async fn a_card_put_before_an_input_starts_with_its_value() {
        let mut engine = gemma::Engine::new().unwrap();
        for (kind, source) in [
            (
                "box",
                "{ width = 100; place = [3, 4]; tint = [1, 0, 1, 0.25]; static test = 'fields width:number place:vector2 tint:color; in width place tint'; }",
            ),
            (
                "knob",
                "{ value = 0; static test = 'fields value:number; in value; out value:number'; execute(row) { return row; } }",
            ),
            (
                "pair",
                "{ in = [0, 0]; static test = 'fields in:number[]; in in*2:number; out out:vector2';
                execute({ in: out }) { return { out }; } }",
            ),
            (
                "paint",
                "{ hue = 0; saturation = 0; brightness = 0; opacity = 1; alpha = false;
                static test = 'fields hue:number saturation:number brightness:number opacity:number alpha:boolean; out tint:color';
                execute() { return {tint: [0, 0, 0, 1]}; } }",
            ),
            (
                "times",
                "{ width = 1; static test = 'fields width:number; in width; out out:number';
                execute({ width }) { return { out: 2 * width }; } }",
            ),
            (
                "small",
                "{ out = 0; static test = 'fields out:{\"type\":\"choice\",\"union\":[{\"type\":\"literal\",\"literal\":0},{\"type\":\"literal\",\"literal\":1},{\"type\":\"literal\",\"literal\":2}]}; in out; out out:number'; execute(row) { return row; } }",
            ),
        ] {
            engine
                .fixture(kind, format!("export default class {source}"))
                .unwrap();
        }
        let graph = Graph {
            nodes: ["box", "knob", "pair", "paint", "times", "small"]
                .map(|kind| Node::new(kind, kind))
                .into(),
            ..Graph::default()
        };
        let mut doc = Document::new(engine.live(&graph).unwrap());
        doc.graph = graph;
        for (card, input, config) in [
            ("knob", "width", json!({"value": 100})),
            ("times", "width", json!({})),
            ("small", "width", json!({})),
            ("pair", "place", json!({"in0": 3, "in1": 4})),
            (
                "paint",
                "tint",
                json!({"hue":300.0,"saturation":1.0,"brightness":1.0,"opacity":0.25,"alpha":true}),
            ),
        ] {
            let wire = WireSource::EmptyInput(port("box", input));
            let wire = doc.plug(&wire, card, &[]).unwrap();
            doc.keep_value(&wire);
            let node = doc.graph.nodes.iter().find(|node| node.id == card);
            assert_eq!(json!(node.unwrap().config), config);
        }
        let wire = WireSource::Output(port("knob", "value"));
        assert_eq!(doc.plug(&wire, "pair", &[]).unwrap().to.port, "in0");
    }

    #[tokio::test]
    async fn a_cable_that_no_longer_fits_stays_and_says_why() {
        let mut engine = gemma::Engine::new().unwrap();
        for (kind, source) in [
            (
                "pair",
                "static test = 'out a:number b:number'; execute() { return {a: 1, b: 2}; }",
            ),
            (
                "one",
                "static test = 'out a:number'; execute() { return {a: 1}; }",
            ),
            (
                "words",
                "static test = 'out a:string b:number'; execute() { return {a: \"one\", b: 2}; }",
            ),
            (
                "sum",
                "static test = 'fields a:number b:number; in a b; out sum:number'; a = 5; b = 7;
                execute({ a, b }) { return { sum: a + b }; }",
            ),
        ] {
            engine
                .fixture(kind, format!("export default class {{ {source} }}"))
                .unwrap();
        }
        let graph: Graph = serde_json::from_value(json!({"nodes":{
            "pair":{"kind":"pair"},
            "sum":{"kind":"sum","inputs":{"a":"pair.a","b":"pair.b"}}
        }}))
        .unwrap();
        let mut doc = Document::new(engine.live(&graph).unwrap());
        doc.graph = graph;
        let wired = |doc: &Document, node: &str| {
            let wires = doc.graph.connections.iter();
            let wires = wires.filter(|wire| wire.to.node == node);
            wires
                .map(|wire| format!("{}>{}", wire.from.port, wire.to.port))
                .collect::<Vec<_>>()
        };
        let sum = |doc: &mut Document| {
            doc.live.refresh(&["sum".into()]).unwrap();
            doc.live.results()["sum"].get("sum").cloned()
        };
        let whys = |doc: &Document| -> Vec<String> {
            let all = doc.misfits(&doc.routes()).into_values();
            all.flat_map(|ports| ports.into_values()).collect()
        };
        let set = |doc: &mut Document, kind: &str| {
            let mut graph = doc.graph.clone();
            graph
                .nodes
                .iter_mut()
                .find(|node| node.id == "pair")
                .unwrap()
                .kind = kind.into();
            doc.recode(&graph).unwrap();
        };
        let picture = |doc: &Document| (doc.graph.clone(), doc.live.interfaces().clone());
        let before = picture(&doc);
        assert_eq!(sum(&mut doc), Some(json!(3)));
        for (kind, why) in [
            ("one", &[][..]),
            ("words", &["A takes a number, not text."]),
        ] {
            set(&mut doc, kind);
            assert_eq!(wired(&doc, "sum"), ["a>a", "b>b"]);
            assert_eq!(whys(&doc), why);
            assert_eq!(sum(&mut doc), (kind == "words").then(|| json!(7)));
            set(&mut doc, "pair");
            assert_eq!(whys(&doc), [""; 0]);
            assert_eq!(picture(&doc), before);
            assert_eq!(sum(&mut doc), Some(json!(3)));
        }

        set(&mut doc, "one");
        assert!(doc.live.interfaces()["pair"].covers(false, "b"));
        for (from, to, why) in [
            (["pair", "b"], "a", "one has no output “B”."),
            (["pair", "a"], "c", "sum has no input “c”."),
        ] {
            let from = port(from[0], from[1]);
            let known = picture(&doc);
            let error = doc.connect(from, port("sum", to)).unwrap_err();
            assert_eq!(error.text, why);
            assert_eq!(picture(&doc), known);
        }

        let saved = serde_json::to_value(&doc.graph).unwrap().to_string();
        let graph: Graph = serde_json::from_str(&saved).unwrap();
        doc.live.update(&Graph::default()).unwrap();
        doc.live.update(&graph).unwrap();
        assert_eq!(doc.live.interfaces()["pair"].name(false, "b"), "B");
        assert!(doc.live.interfaces()["pair"].covers(false, "b"));
    }

    #[tokio::test]
    async fn refusing_an_argument_keeps_the_last_saved_value() {
        let mut doc = Document::demo().await.unwrap();
        let code = "export default class { static test = 'args gain?:number'; }";
        doc.live.fixture("gain", code).unwrap();
        let id = doc.add("gain").unwrap();
        let gain = |value| Values::from([("gain".into(), value)]);
        doc.set(&id, gain(json!(8))).unwrap();
        assert!(doc.set(&id, gain(json!("xx"))).is_err());
        let node = doc.graph.nodes.iter().find(|node| node.id == id).unwrap();
        assert_eq!(node.args["gain"], 8);
        assert_eq!(doc.live.interfaces()[&id].config["gain"], 8);
    }

    #[tokio::test]
    async fn renaming_a_placeholder_moves_its_cable() {
        let mut doc = Document::demo().await.unwrap();
        let text = doc.add("text").unwrap();
        let number = doc.add("number").unwrap();
        let write = |doc: &mut Document, words: &str| {
            doc.set(&text, Values::from([("text".into(), json!(words))]))
                .unwrap();
        };
        write(&mut doc, "{name}");
        doc.connect(port(&number, "value"), port(&text, "name"))
            .unwrap();
        for name in ["last name", "name"] {
            write(&mut doc, &format!("{{{name}}}"));
            assert!(
                doc.graph
                    .connections
                    .iter()
                    .any(|wire| wire.to == port(&text, name))
            );
            assert!(!doc.live.interfaces()[&text].covers(true, name));
        }
    }

    #[test]
    fn a_displaced_cable_stays_beyond_the_named_outputs() {
        let mut engine = gemma::Engine::new().unwrap();
        let signature = serde_json::from_value(json!({
            "args": {}, "fields": {"names":{"kind":{"type":"array","items":{"type":"string"}},"initialized":true}}, "slots":{}, "variables": [], "execute":"sync",
            "inputs":{"feedback":{"kind":{"type":"number","nullable":true}}},
            "outputs":{"bar":{"kind":{"type":"number"},"several":{"min":0}}}
        })).unwrap();
        let source = r#"import {plate,readout} from "@gemma/ui";
            export default class {
                names = ["A","B","C"];
                execute() { return { bar: this.names.map((_,i)=>i) }; }
                display(){ return plate(...this.names.map((label,i)=>readout(label).ports({output:"bar"+i,label}))); }
            }"#;
        engine
            .register_signed_at("rack", source, None, Some(&signature))
            .unwrap();
        let graph: Graph = serde_json::from_value(json!({"nodes":{
            "x":{"kind":"rack","inputs":{"feedback":"x.bar1"}}
        }}))
        .unwrap();
        let mut doc = Document::new(engine.live(&graph).unwrap());
        doc.graph = graph;
        for (rows, expected) in [
            (json!(["A", "Renamed", "C"]), "bar1"),
            (json!(["Renamed", "A", "C"]), "bar0"),
            (json!(["A", "C"]), "bar2"),
            (json!(["A", "C", "D"]), "bar3"),
        ] {
            doc.set("x", Values::from([("names".into(), rows)]))
                .unwrap();
            assert_eq!(doc.graph.connections[0].from.port, expected);
        }
    }

    #[test]
    fn the_plus_button_uses_the_next_swatch_even_on_an_empty_palette() {
        let mut engine = gemma::Engine::new().unwrap();
        let color = json!({"type":"color","name":"color","length":4,"items":{"type":"number"},"min":0,"max":1});
        let signature = serde_json::from_value(json!({
            "args": {}, "fields": {"fill":{"kind":{"type":"array","items":color},"initialized":true}}, "slots":{}, "variables": [], "execute":"sync",
            "inputs":{"fill":{"kind":color,"field":"fill","several":{"min":0}}},
            "outputs":{}
        })).unwrap();
        let source = r#"import { internal } from "@gemma/core/internal.ts";
            export default class {
                static [internal] = { defaultValue(name) {
                    if (/^fill\d+$/.test(name)) return [0, Number(name.slice(4)), 0, 1];
                }};
                fill = [];
                execute() { return undefined; }
            }"#;
        engine
            .register_signed_at("inks", source, None, Some(&signature))
            .unwrap();
        let graph: Graph = serde_json::from_value(json!({"nodes":{"x":{"kind":"inks"}}})).unwrap();
        let mut doc = Document::new(engine.live(&graph).unwrap());
        doc.graph = graph;
        for i in 0..2 {
            doc.open_input(port("x", "fill")).unwrap();
            assert_eq!(
                doc.live.interfaces()["x"].locals[&format!("fill{i}")],
                json!([0, i, 0, 1])
            );
        }
    }

    #[test]
    fn closing_a_row_keeps_the_other_controls_with_their_sockets() {
        let mut engine = gemma::Engine::new().unwrap();
        let input = |key: &str| json!({"kind":{"type":"number","nullable":true},"field":key,"several":{"min":0}});
        let field = json!({"kind":{"type":"array","items":{"type":"number"}},"initialized":true});
        let signature = serde_json::from_value(json!({
            "args": {}, "fields": {"layer":field,"gain":field}, "slots":{}, "variables": [], "execute":"sync",
            "inputs":{"layer":input("layer"),"gain":input("gain")},
            "outputs":{"values":{"kind":{"type":"array","items":{"type":"number"}}}}
        }))
        .unwrap();
        let source = r#"import { internal } from "@gemma/core/internal.ts";
            export default class {
                static [internal] = { beside: { gain: "layer" } };
                layer = [1];
                gain = [1];
                execute({layer, gain}) {
                    return {values: [...layer, ...gain, ...this.layer, ...this.gain]};
                }
            }"#;
        engine
            .register_signed_at("stack", source, None, Some(&signature))
            .unwrap();
        let graph: Graph = serde_json::from_value(json!({"nodes":{
            "x":{"kind":"stack","inputs":{"layer0":null,"layer1":null,"layer2":null},"values":{"gain2":5,"layer2":7,"gain1":4}}
        }})).unwrap();
        let mut doc = Document::new(engine.live(&graph).unwrap());
        doc.graph = graph.clone();
        doc.remove_input(&port("x", "layer1")).unwrap();
        let spec = &doc.live.interfaces()["x"];
        assert!(!doc.graph.nodes[0].config.contains_key("gain1"));
        assert_eq!(spec.groups["layer"].members, ["layer0", "layer2"]);
        assert!(!spec.groups.contains_key("gain"));
        assert!(!spec.inputs.contains_key("gain1"));
        doc.live.step().unwrap();
        refresh(&mut doc);
        assert_eq!(
            doc.live.results()["x"]["values"],
            json!([1, 7, 1, 5, 1, 7, 1, 5])
        );
        doc.remove_input(&port("x", "layer2")).unwrap();
        doc.remove_input(&port("x", "layer0")).unwrap();
        doc.set("x", Values::from([("gain0".into(), json!(9))]))
            .unwrap();
        assert!(
            doc.live.interfaces()["x"].groups["layer"]
                .members
                .is_empty()
        );
        assert_eq!(doc.live.interfaces()["x"].locals["gain0"], 9);
        doc.open_input(port("x", "layer")).unwrap();
        assert_eq!(
            doc.live.interfaces()["x"].groups["layer"].members,
            ["layer0"]
        );
        assert_eq!(doc.live.interfaces()["x"].locals["gain0"], 9);
        doc.commit(graph).unwrap();
        assert_eq!(doc.live.interfaces()["x"].locals["gain1"], 4);
    }

    #[tokio::test]
    async fn a_pinned_row_outlives_its_cable() {
        let mut engine = gemma::Engine::new().unwrap();
        engine
            .fixture(
                "rows",
                r#"export default class {
                    static test = 'fields layer:number[]; in in*?:number layer*:number; out count:number';
                    layer = [1, 2, 3];
                    execute() { return { count: 1 }; }
                }"#,
            )
            .unwrap();
        let graph: Graph = serde_json::from_value(json!({"nodes":{
            "a":{"kind":"rows"},
            "b":{"kind":"rows"}
        }}))
        .unwrap();
        let mut doc = Document::new(engine.live(&graph).unwrap());
        doc.graph = graph;
        doc.set("a", Values::from([("layer1".into(), json!(5))]))
            .unwrap();
        doc.connect(port("a", "count"), port("b", "layer1"))
            .unwrap();
        for id in ["a", "b"] {
            assert_eq!(
                doc.live.interfaces()[id].groups["layer"].members,
                ["layer0", "layer1", "layer2"]
            );
        }
        doc.remove_input(&port("b", "layer0")).unwrap();
        let row = port("b", "in0");
        doc.open_input(port("b", "in")).unwrap();
        doc.connect(port("a", "count"), row.clone()).unwrap();
        let saved = serde_json::to_value(&doc.graph).unwrap();
        let pasted = doc.paste(doc.graph.clone(), None, vec![]).unwrap();
        doc.disconnect(&port(&pasted["b"], "in0"), true).unwrap();
        assert!(doc.live.interfaces()[&pasted["b"]].removable("in0"));
        doc.delete(&["b".into()].into()).unwrap();
        doc.commit(serde_json::from_value(saved).unwrap()).unwrap();
        doc.disconnect(&row, true).unwrap();
        doc.disconnect(&port("b", "layer1"), true).unwrap();
        assert_eq!(
            doc.live.interfaces()["b"].groups["layer"].members,
            ["layer1", "layer2"]
        );
        assert!(doc.live.interfaces()["b"].removable("in0"));
        assert!(doc.graph.connections.is_empty());
        doc.remove_input(&row).unwrap();
        assert!(doc.live.interfaces()["b"].groups["in"].members.is_empty());
    }

    #[tokio::test]
    async fn switch_add_and_remove_keep_cables_with_their_values() {
        let mut doc = Document::demo().await.unwrap();
        let id = doc.add("switch").unwrap();
        let add = port(&id, "case");
        let first = port(&id, "case0");
        assert!(doc.remove_input(&first).is_err());
        doc.open_input(add.clone()).unwrap();
        assert_eq!(
            doc.live.interfaces()[&id].groups["case"].members,
            ["case0", "case1", "case2"]
        );
        doc.set(&id, Values::from([("chosen".into(), json!("case2"))]))
            .unwrap();
        let kept = doc.add("number").unwrap();
        doc.set(&kept, Values::from([("value".into(), json!(1))]))
            .unwrap();
        doc.connect(port(&kept, "value"), port(&id, "case1"))
            .unwrap();
        let clock = doc.add("clock").unwrap();
        doc.connect(port(&clock, "elapsed"), port(&id, "case2"))
            .unwrap();
        let source = port("color-1", "color");
        doc.connect(source.clone(), add.clone()).unwrap();
        let settings = doc.live.interfaces()[&id].config.clone();
        doc.remove_input(&first).unwrap();
        assert_eq!(doc.live.interfaces()[&id].config, settings);
        let feed = |doc: &Document, case: &str| {
            let to = port(&id, case);
            doc.graph
                .connections
                .iter()
                .find(|c| c.to == to)
                .unwrap()
                .clone()
        };
        assert_eq!(feed(&doc, "case2").from.node, clock);
        let wire = feed(&doc, "case3");
        assert_eq!(wire.from, source);
        doc.rewire(wire, add).unwrap();
        assert!(
            doc.graph
                .connections
                .iter()
                .any(|c| c.to == port(&id, "case4"))
        );
        doc.remove_input(&port(&id, "case4")).unwrap();
        doc.remove_input(&port(&id, "case2")).unwrap();
        assert_eq!(doc.live.interfaces()[&id].config, settings);
        assert_eq!(
            doc.graph
                .connections
                .iter()
                .filter(|c| c.to.node == id)
                .count(),
            1
        );
        assert!(doc.live.refresh(std::slice::from_ref(&id)).unwrap());
        assert_eq!(doc.live.results()[&id]["selected"], json!(1));
    }

    #[tokio::test]
    async fn deleting_a_latched_socket_survives_reload() {
        let mut doc = Document::demo().await.unwrap();
        let id = doc.add("switch").unwrap();
        for _ in 0..2 {
            doc.open_input(port(&id, "case")).unwrap();
        }
        doc.set(&id, Values::from([("chosen".into(), json!("case3"))]))
            .unwrap();
        for (i, value) in [10, 20, 30, 40].into_iter().enumerate() {
            let number = doc.add("number").unwrap();
            doc.set(&number, Values::from([("value".into(), json!(value))]))
                .unwrap();
            doc.connect(port(&number, "value"), port(&id, &format!("case{i}")))
                .unwrap();
        }
        doc.remove_input(&port(&id, "case0")).unwrap();
        refresh(&mut doc);
        assert_eq!(doc.live.results()[&id]["selected"], json!(40));
        doc.remove_input(&port(&id, "case3")).unwrap();
        let saved = serde_json::to_string(&doc.graph).unwrap();
        let mut reopened = Document::demo().await.unwrap();
        reopened
            .commit(serde_json::from_str(&saved).unwrap())
            .unwrap();
        let spec = &reopened.live.interfaces()[&id];
        assert_eq!(spec.groups["case"].members, ["case1", "case2"]);
        assert_eq!(spec.config["chosen"], "case3");
        refresh(&mut reopened);
        assert_eq!(reopened.live.results()[&id]["selected"], json!(20));
    }

    #[tokio::test]
    async fn cables_follow_a_swap_and_release_their_consumer_on_delete() {
        let mut doc = Document::demo().await.unwrap();
        let window = doc.add("alarm").unwrap();
        let to = port(&window, "duration");
        let source = doc.add("clock").unwrap();
        doc.connect(port(&source, "elapsed"), to.clone()).unwrap();
        let replacement = doc.swap(&source, "number").unwrap();
        let wire = doc.graph.connections.iter().find(|c| c.to == to).unwrap();
        assert_eq!(wire.from, port(&replacement, "value"));
        doc.delete(&HashSet::from([replacement])).unwrap();
        assert!(!doc.graph.connections.iter().any(|c| c.to == to));
        doc.live.refresh(std::slice::from_ref(&window)).unwrap();
        assert_eq!(doc.live.results()[&window]["ringing"], json!(false));

        let open = doc.add("math").unwrap();
        doc.connect(port(&open, "result"), to).unwrap();
        let open = doc.swap(&open, "math").unwrap();
        let window = doc.swap(&window, "alarm").unwrap();
        let wire = doc.graph.connections.last().unwrap();
        assert_eq!(wire.from, port(&open, "result"));
        assert_eq!(wire.to, port(&window, "duration"));
    }

    #[tokio::test]
    async fn removing_a_middle_wire_keeps_the_other_weights_with_their_sources() {
        let mut doc = Document::demo().await.unwrap();
        let black = doc.add("color").unwrap();
        doc.set(&black, Values::from([("brightness".into(), json!(0))]))
            .unwrap();
        doc.connect(port(&black, "color"), port("mix-3", "color"))
            .unwrap();
        doc.set(
            "mix-3",
            Values::from([("weights".into(), json!({"color0":1,"color1":99,"color2":3}))]),
        )
        .unwrap();
        doc.disconnect(&port("mix-3", "color1"), true).unwrap();
        let spec = &doc.live.interfaces()["mix-3"];
        assert_eq!(spec.groups["color"].members, ["color0", "color2"]);
        refresh(&mut doc);
        assert_eq!(
            doc.live.results()["mix-3"]["mixed"],
            json!([0.25, 0.0875, 0.0625, 1])
        );

        doc.connect(port("color-2", "color"), port("mix-3", "color"))
            .unwrap();
        assert_eq!(
            doc.live.interfaces()["mix-3"].groups["color"].members,
            ["color0", "color2", "color3"]
        );
        doc.delete(&HashSet::from([black])).unwrap();
    }

    #[tokio::test]
    async fn rejected_drops_leave_no_slots_and_wired_nulls_keep_their_slot() {
        let mut doc = Document::demo().await.unwrap();
        let text = doc.add("text").unwrap();
        let empty_mix = doc.add("mix").unwrap();
        let ghost = port("mix-3", "color");
        let before = doc.graph.connections.clone();
        for output in [port(&text, "text"), port("mix-3", "missing")] {
            assert!(doc.connect(output, ghost.clone()).is_err());
            assert_eq!(doc.graph.connections, before);
            assert_eq!(
                doc.live.interfaces()["mix-3"].groups["color"].members.len(),
                2
            );
        }
        doc.open_input(port(&empty_mix, "color")).unwrap();
        doc.connect(port(&empty_mix, "mixed"), ghost).unwrap();
        let ids = ["mix-3".into()];
        doc.live.refresh(&ids).unwrap();
        assert_eq!(
            doc.live.interfaces()["mix-3"].groups["color"].members,
            ["color0", "color1", "color2"]
        );
    }

    #[tokio::test]
    async fn typed_ports_survive_rejected_rewiring_in_the_editor() {
        let mut doc = Document::demo().await.unwrap();
        doc.live
            .fixture("media", include_str!("../../tests/fixtures/media.js"))
            .unwrap();
        doc.live
            .fixture(
                "inspect",
                r#"
            export default class {
                static test = 'in image:texture depth:texture points:mesh(position:vector3) samples?:vector2; out out:vector2';
                execute({ image }) {
                    return { out: Array(image.width).fill(1) };
                }
            }
        "#,
            )
            .unwrap();
        let source = doc.add("media").unwrap();
        let target = doc.add("inspect").unwrap();
        for name in ["image", "depth", "points"] {
            doc.connect(port(&source, name), port(&target, name))
                .unwrap();
        }
        let wires = doc.graph.connections.clone();
        assert!(
            doc.connect(port("color-1", "color"), port(&target, "list"))
                .is_err()
        );
        assert!(
            doc.connect(port(&source, "sound"), port(&target, "image"))
                .is_err()
        );
        assert_eq!(doc.graph.connections, wires);
        assert_eq!(
            words::kind(&doc.live.interfaces()[&target].outputs["out"]),
            "2 numbers"
        );
        refresh(&mut doc);
        assert_eq!(doc.live.results()[&target]["out"], json!([1, 1]));
    }

    #[test]
    fn matching_can_move_an_earlier_wire_to_save_a_more_constrained_one() {
        assert_eq!(
            match_inputs(&[vec![0, 1], vec![0], vec![]], 2),
            [Some(1), Some(0)]
        );
        assert_eq!(match_inputs(&[vec![0], vec![0]], 1), [Some(0)]);
        assert_eq!(match_inputs(&[vec![]], 0), []);
    }

    #[tokio::test]
    async fn a_card_keeps_the_name_that_someone_typed_until_it_is_empty() {
        let mut doc = Document::demo().await.unwrap();
        let id = doc.add("mix").unwrap();
        let given = doc.title(&doc.graph, &id);
        doc.rename(&id, " Warm  mix ").unwrap();
        assert_eq!(doc.title(&doc.graph, &id), "Warm mix");
        assert_eq!(doc.interfaces(&doc.routes())[&id].title(""), "Warm mix");
        for (typed, kept) in [(&*given, Some(&given)), (" ", None)] {
            doc.rename(&id, typed).unwrap();
            doc.add("number").unwrap();
            assert_eq!(doc.graph.nodes[3].name.as_ref(), kept);
        }
    }

    #[tokio::test]
    async fn swapping_a_source_resets_values_and_keeps_only_compatible_branches() {
        let mut doc = Document::demo().await.unwrap();
        let repeat = doc.add("repeat").unwrap();
        doc.connect(port("color-1", "color"), port(&repeat, "item"))
            .unwrap();
        let number = doc.swap("color-1", "number").unwrap();
        assert_eq!(doc.graph.connections.len(), 2);
        assert_eq!(
            doc.graph
                .connections
                .iter()
                .filter(|wire| wire.from == port(&number, "value"))
                .count(),
            1
        );
        assert!(!doc.live.interfaces().contains_key("color-1"));
        assert!(!doc.live.interfaces()[&number].config.contains_key("hue"));
        let color = doc.swap(&number, "color").unwrap();
        assert_eq!(doc.graph.connections.len(), 2);
        assert!(
            doc.graph
                .connections
                .iter()
                .any(|wire| wire.from == port(&color, "color") && wire.to == port(&repeat, "item"))
        );
        refresh(&mut doc);
        assert_eq!(
            doc.live.results()[&repeat]["repeated"],
            json!([[1, 0.5, 0, 1], [1, 0.5, 0, 1]])
        );
        assert_eq!(
            doc.live.results()["mix-3"]["mixed"],
            doc.live.results()["color-2"]["color"]
        );
    }

    #[tokio::test]
    async fn swapping_a_transform_resolves_the_new_output_using_matched_inputs() {
        let mut doc = Document::demo().await.unwrap();
        let downstream = doc.add("mix").unwrap();
        let first = doc.add("hold").unwrap();
        doc.connect(port("mix-3", "mixed"), port(&first, "value"))
            .unwrap();
        doc.connect(port(&first, "value"), port(&downstream, "color0"))
            .unwrap();
        doc.graph
            .connections
            .retain(|wire| wire.from != port("color-2", "color"));
        let new = doc.swap("mix-3", "hold").unwrap();
        assert_eq!(doc.graph.connections.len(), 3);
        assert!(
            doc.graph
                .connections
                .iter()
                .any(|wire| wire.from == port("color-1", "color") && wire.to == port(&new, "value"))
        );
        assert!(
            doc.graph
                .connections
                .iter()
                .any(|wire| wire.from == port(&new, "value") && wire.to == port(&first, "value"))
        );
        assert_eq!(
            words::kind(&doc.live.interfaces()[&new].outputs["value"]),
            "color"
        );
        assert_eq!(
            words::kind(&doc.live.interfaces()[&first].outputs["value"]),
            "color"
        );
    }

    #[tokio::test]
    async fn a_swap_gives_a_node_that_lists_its_inputs_a_row_for_each_cable() {
        let mut doc = Document::demo().await.unwrap();
        for id in ["color-1", "color-2"] {
            let to = port("mix-3", "color");
            doc.connect(port(id, "color"), to).unwrap();
        }
        let new = doc.swap("mix-3", "switch").unwrap();
        let cables = doc.graph.connections.iter();
        let rows: Vec<_> = cables.map(|c| c.to.port.as_str()).collect();
        assert_eq!(rows, ["case0", "case1", "case2", "case3"]);
        assert_eq!(doc.live.interfaces()[&new].groups["case"].members, rows);
        assert_eq!(doc.note, None);
    }

    #[tokio::test]
    async fn failed_swap_does_not_change_the_graph_or_consume_an_id() {
        let mut doc = Document::demo().await.unwrap();
        let before = serde_json::to_value(&doc.graph).unwrap();
        assert!(doc.swap("mix-3", "missing").is_err());
        assert_eq!(serde_json::to_value(&doc.graph).unwrap(), before);
        refresh(&mut doc);
        assert!(doc.live.results()["mix-3"]["mixed"].is_array());
        assert_eq!(doc.add("color").unwrap(), "color-4");
    }

    #[tokio::test]
    async fn an_input_disconnects_one_branch_and_an_output_disconnects_all_its_branches() {
        let mut doc = Document::demo().await.unwrap();
        let output = port("color-1", "color");
        let input = port("mix-3", "color1");
        doc.connect(output.clone(), input.clone()).unwrap();
        assert_eq!(doc.graph.connections.len(), 2);
        assert!(doc.graph.connections.iter().all(|c| c.from == output));

        doc.disconnect(&input, true).unwrap();
        assert_eq!(doc.graph.connections.len(), 1);
        assert_eq!(doc.graph.connections[0].to, port("mix-3", "color0"));

        doc.connect(output.clone(), input).unwrap();
        doc.disconnect(&output, false).unwrap();
        assert!(doc.graph.connections.is_empty());
    }

    #[tokio::test]
    async fn moving_a_branch_keeps_its_siblings() {
        let mut doc = Document::demo().await.unwrap();
        let repeat = doc.add("repeat").unwrap();
        let original = doc.graph.connections[0].clone();
        doc.connect(original.from.clone(), port("mix-3", "color"))
            .unwrap();
        let empty = port(&repeat, "item");
        doc.rewire(original.clone(), empty.clone()).unwrap();
        assert_eq!(doc.graph.connections.len(), 3);
        assert!(
            doc.graph
                .connections
                .iter()
                .any(|w| w.from == original.from && w.to == port("mix-3", "color2"))
        );
        let moved = doc
            .graph
            .connections
            .iter()
            .find(|w| w.to == empty)
            .unwrap()
            .clone();
        assert_eq!(moved.from, original.from);
        assert!(doc.rewire(original, port("mix-3", "color1")).is_err());
        doc.rewire(moved, port("mix-3", "color")).unwrap();
        assert_eq!(
            doc.live.interfaces()["mix-3"].groups["color"].members,
            ["color1", "color2", "color3"]
        );
        assert!(!doc.graph.connections.iter().any(|w| w.to == empty));
    }

    #[tokio::test]
    async fn swapping_inputs_exchanges_sources_and_keeps_row_weights() {
        let mut doc = Document::demo().await.unwrap();
        doc.set(
            "mix-3",
            Values::from([("weights".into(), json!({"color0":3,"color1":1}))]),
        )
        .unwrap();
        let a = doc.graph.connections[0].clone();
        let b = doc.graph.connections[1].clone();
        doc.rewire(a.clone(), b.to.clone()).unwrap();
        assert_eq!(doc.graph.connections.len(), 2);
        assert!(
            doc.graph
                .connections
                .contains(&Connection::new(b.from, a.to))
        );
        assert!(
            doc.graph
                .connections
                .contains(&Connection::new(a.from, b.to))
        );
        assert_eq!(
            doc.live.interfaces()["mix-3"].config["weights"],
            json!({"color0":3,"color1":1})
        );
        refresh(&mut doc);
        let result = &doc.live.results()["mix-3"]["mixed"];
        assert!((result[0].as_f64().unwrap() - 0.4).abs() < 1e-6);
    }

    #[tokio::test]
    async fn a_swap_checks_the_type_of_the_return_leg() {
        let mut doc = Document::demo().await.unwrap();
        let repeat = doc.add("repeat").unwrap();
        let text = doc.add("text").unwrap();
        let target = port(&repeat, "item");
        let original = doc.graph.connections[0].clone();
        doc.connect(port(&text, "text"), target.clone()).unwrap();
        refresh(&mut doc);
        let before = serde_json::to_value(&doc.graph).unwrap();
        let color = doc.live.results()["mix-3"]["mixed"].clone();
        assert!(doc.rewire(original.clone(), target.clone()).is_err());
        assert_eq!(serde_json::to_value(&doc.graph).unwrap(), before);
        assert_eq!(doc.live.results()["mix-3"]["mixed"], color);
    }

    #[test]
    fn the_dragged_cable_of_a_swap_is_the_newest_and_closes_the_loop() {
        let wire = |from, to| Connection::new(port(from, "y"), port(to, "x"));
        let mut graph = Graph {
            connections: vec![wire("c", "d"), wire("a", "b"), wire("d", "a")].into(),
            ..Graph::default()
        };
        let moved = graph.connections.remove(1);
        assert!(carry(&mut graph.connections, moved, &port("d", "x")));
        let expected = [wire("d", "a"), wire("c", "b"), wire("a", "d")];
        assert_eq!(graph.connections[..], expected);
        assert_eq!(graph.late(), [port("d", "x")].into());
    }

    #[tokio::test]
    async fn failed_rewire_preserves_existing_links_and_previews() {
        let mut doc = Document::demo().await.unwrap();
        let repeat = doc.add("repeat").unwrap();
        let number = doc.add("number").unwrap();
        doc.connect(port(&number, "value"), port(&repeat, "item"))
            .unwrap();
        refresh(&mut doc);
        assert_eq!(
            doc.live.results()[&repeat]["repeated"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        let before = serde_json::to_value(&doc.graph).unwrap();
        let input = port("mix-3", "color1");
        let bad = doc
            .connect(port(&repeat, "repeated"), input.clone())
            .unwrap_err();
        assert_eq!(bad.text, "Color 2 takes a color, not a list of numbers.");
        assert_eq!(bad.cards, ["mix-3".to_owned(), repeat.clone()]);
        assert!(
            doc.connect(port("mix-3", "missing"), input.clone())
                .is_err()
        );
        assert_eq!(serde_json::to_value(&doc.graph).unwrap(), before);
        assert!(doc.live.results().contains_key("mix-3"));
        doc.connect(port("color-1", "color"), input).unwrap();
        assert_eq!(doc.graph.connections.len(), 3);
        refresh(&mut doc);
        assert_eq!(
            doc.live.results()["mix-3"]["mixed"],
            doc.live.results()["color-1"]["color"]
        );
    }

    #[tokio::test]
    async fn can_rebuild_from_an_empty_canvas() {
        let mut doc = Document::demo().await.unwrap();
        doc.delete(&HashSet::from(["color-1".into()])).unwrap();
        assert_eq!(doc.graph.connections.len(), 1);
        doc.delete(&HashSet::from(["mix-3".into(), "color-2".into()]))
            .unwrap();
        assert!(doc.live.interfaces().is_empty() && doc.graph.connections.is_empty());
        let color = doc.add("color").unwrap();
        let mix = doc.add("mix").unwrap();
        let rows = &doc.live.interfaces()[&mix].groups["color"];
        assert!(rows.members.is_empty());
        refresh(&mut doc);
        assert!(doc.live.results().contains_key(&color));
        assert!(!doc.live.results()[&mix].contains_key("mixed"));
        doc.connect(port(&color, "color"), port(&mix, "color"))
            .unwrap();
        refresh(&mut doc);
        assert_eq!(doc.live.results()[&mix]["mixed"], json!([1, 0.5, 0, 1]));
        doc.disconnect(&port(&mix, "color0"), true).unwrap();
        refresh(&mut doc);
        assert!(!doc.live.results()[&mix].contains_key("mixed"));
        assert!(doc.live.results().contains_key(&color));
        assert!(doc.graph.connections.is_empty());
        assert_eq!(doc.graph.nodes.len(), 2);
    }

    #[tokio::test]
    async fn removing_a_source_opens_what_it_decided() {
        let mut doc = Document::demo().await.unwrap();
        let hold = doc.add("hold").unwrap();
        doc.connect(port("color-1", "color"), port(&hold, "value"))
            .unwrap();
        doc.connect(port(&hold, "value"), port("mix-3", "color0"))
            .unwrap();
        doc.delete(&HashSet::from(["color-1".into()])).unwrap();
        assert!(doc.misfits(&doc.routes()).is_empty());
        let number = doc.add("number").unwrap();
        doc.connect(port(&number, "value"), port(&hold, "value"))
            .unwrap();
        assert_eq!(
            doc.misfits(&doc.routes())["mix-3"]["color0"],
            "Color 1 takes a color, not a number."
        );
        doc.disconnect(&port(&hold, "value"), true).unwrap();
        assert!(doc.misfits(&doc.routes()).is_empty());
        let output = &doc.live.interfaces()[&hold].outputs["value"];
        assert_eq!(output, &gemma::Shape::Any);
    }
}
