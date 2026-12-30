use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

use crate::{Interface, Interfaces, Ports, Shape, Values, words};

pub mod address;
mod channels;
mod groups;
mod inference;
mod loops;
mod misfits;
mod sheet;
mod spread;

pub use channels::{Air, Channel, Freight, RECEIVER, TRANSMITTER, on_air};
pub use groups::{GroupOrigin, NodeGroup, Place, Routes, Share};
pub use misfits::Misfits;
pub use sheet::{
    Change, Entry, Film, Flaw, Form, Item, Items, LEAVING, ProjectNode, Resources, Setup, Sheet,
    Spot, States, Variants, View, node_id,
};
pub(crate) use spread::{Level, Turn};

pub const DEFAULT_TICKS: u32 = 120;
pub const MOST_TICKS: u32 = 1_000_000;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SharedList<T>(Arc<Vec<T>>);

impl<T> SharedList<T> {
    pub fn shares_storage(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl<T: PartialEq> PartialEq for SharedList<T> {
    fn eq(&self, other: &Self) -> bool {
        self.shares_storage(other) || self.0 == other.0
    }
}

impl<T> Default for SharedList<T> {
    fn default() -> Self {
        Self(Arc::default())
    }
}

impl<T> From<Vec<T>> for SharedList<T> {
    fn from(items: Vec<T>) -> Self {
        Self(Arc::new(items))
    }
}

impl<T> FromIterator<T> for SharedList<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        Vec::from_iter(iter).into()
    }
}

impl<T> std::ops::Deref for SharedList<T> {
    type Target = Vec<T>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<T: Clone> std::ops::DerefMut for SharedList<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        Arc::make_mut(&mut self.0)
    }
}

impl<T: Clone> IntoIterator for SharedList<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        Arc::unwrap_or_clone(self.0).into_iter()
    }
}

impl<'a, T> IntoIterator for &'a SharedList<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a, T: Clone> IntoIterator for &'a mut SharedList<T> {
    type Item = &'a mut T;
    type IntoIter = std::slice::IterMut<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Graph {
    pub ticks: u32,
    pub nodes: Vec<Node>,
    pub connections: SharedList<Connection>,
    pub groups: SharedList<NodeGroup>,
    pub channels: SharedList<Channel>,
    pub setups: SharedList<Setup>,
}

impl Graph {
    pub fn setup_id(&self) -> &str {
        self.setups.first().map_or("", |s| &s.id)
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

impl Default for Graph {
    fn default() -> Self {
        Self {
            ticks: DEFAULT_TICKS,
            nodes: Vec::new(),
            connections: SharedList::default(),
            groups: SharedList::default(),
            channels: SharedList::default(),
            setups: SharedList::default(),
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(from = "Values")]
pub struct Settings(Arc<Values>);

impl Settings {
    pub fn normalize(values: &mut Values) {
        fn visit(value: &mut Value) {
            match value {
                Value::Number(n) if n.is_f64() && n.as_f64() == Some(0.) => *n = 0.into(),
                Value::Array(items) => items.iter_mut().for_each(visit),
                Value::Object(fields) => fields.values_mut().for_each(visit),
                _ => {}
            }
        }
        values.values_mut().for_each(visit);
    }
}

impl From<Values> for Settings {
    fn from(mut values: Values) -> Self {
        Self::normalize(&mut values);
        Self(values.into())
    }
}

impl std::ops::Deref for Settings {
    type Target = Values;

    fn deref(&self) -> &Values {
        &self.0
    }
}

impl std::ops::DerefMut for Settings {
    fn deref_mut(&mut self) -> &mut Values {
        Arc::make_mut(&mut self.0)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub args: Settings,
    pub config: Settings,
    pub member: Arc<Member>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    pub id: String,
    pub kind: String,
    pub name: Option<String>,
    pub open: BTreeSet<String>,
}

impl std::ops::Deref for Node {
    type Target = Member;
    fn deref(&self) -> &Member {
        &self.member
    }
}

impl std::ops::DerefMut for Node {
    fn deref_mut(&mut self) -> &mut Member {
        Arc::make_mut(&mut self.member)
    }
}

impl Node {
    pub fn saved(&self, key: &str) -> Option<&Value> {
        self.args.get(key).or_else(|| self.config.get(key))
    }

    pub fn set_kind(&mut self, kind: &str) {
        if self.kind != kind {
            kind.clone_into(&mut self.kind);
        }
    }

    pub fn new(id: &str, kind: &str) -> Self {
        Self {
            args: Settings::default(),
            config: Settings::default(),
            member: Arc::new(Member {
                id: id.to_owned(),
                kind: kind.to_owned(),
                name: None,
                open: BTreeSet::new(),
            }),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Connection {
    pub from: Endpoint,
    pub to: Endpoint,
    pub late: bool,
}

impl Connection {
    pub fn new(from: Endpoint, to: Endpoint) -> Self {
        Self {
            from,
            to,
            late: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Endpoint {
    pub node: String,
    pub port: String,
}

impl std::fmt::Display for Endpoint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}", self.node, self.port)
    }
}

fn some(cards: &[String]) -> String {
    words::list(cards.iter().cloned(), 3).unwrap_or_default()
}

#[derive(Clone, Debug, PartialEq, Error)]
pub enum GraphError {
    #[error("Simulation rate must be between 1 and {MOST_TICKS} Hz, got {0}.")]
    SimulationRate(u32),
    #[error("node ID cannot be empty")]
    EmptyId,
    #[error("duplicate node ID {0:?}")]
    DuplicateId(String),
    #[error("unknown node {0:?}")]
    UnknownNode(String),
    #[error("unknown output {0}")]
    UnknownOutput(Endpoint),
    #[error("unknown input {0}")]
    UnknownInput(Endpoint),
    #[error("input {0} already has a connection")]
    DuplicateInput(Endpoint),
    #[error("cannot connect {from} to {to}, which is not on the same canvas")]
    Crossing { from: Endpoint, to: Endpoint },
    #[error("group {0:?} {1}")]
    Group(String, String),
    #[error("{}: {}", .to.node, words::refusal(&.to.node, &.to.port, .expected, .actual))]
    Mismatch {
        from: Endpoint,
        to: Endpoint,
        actual: Box<Shape>,
        expected: Box<Shape>,
    },
    #[error("Circular port dependency in {}. Each trip around this loop adds another level of nesting.", some(.0))]
    FeedbackType(Vec<String>),
}

#[derive(Clone, PartialEq)]
pub(crate) struct Step {
    pub node: Node,
    pub owner: String,
    pub via: BTreeMap<String, Vec<(String, bool)>>,
    pub sources: BTreeMap<String, Endpoint>,
    pub source_groups: BTreeMap<String, String>,
    pub broadcast: Option<Endpoint>,
    pub air: Option<Air>,
    pub late: BTreeSet<String>,
    pub held: BTreeSet<String>,
    pub outlets: BTreeSet<String>,
    pub open: BTreeSet<String>,
    pub doors: BTreeSet<String>,
    pub misfits: Misfits,
}

#[derive(Clone, PartialEq)]
pub(crate) struct Group {
    pub steps: Vec<Step>,
    pub feedback: bool,
}

#[derive(Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub(crate) enum Descriptor {
    Shape(Shape),
    Written(Value),
}

pub(crate) type Descriptors = indexmap::IndexMap<String, Descriptor>;

pub(crate) struct InputShapes {
    pub levels: Vec<Level>,
    pub actual: Ports,
    pub typed: Descriptors,
    pub unsure: Vec<String>,
    pub single: Vec<String>,
    pub mixed: Vec<String>,
    pub varying: Ports,
    pub turns: BTreeMap<String, Turn>,
}

impl Step {
    pub fn new(node: &Node) -> Self {
        Self {
            node: node.clone(),
            owner: String::new(),
            via: BTreeMap::new(),
            sources: BTreeMap::new(),
            source_groups: BTreeMap::new(),
            broadcast: None,
            air: None,
            late: BTreeSet::new(),
            held: BTreeSet::new(),
            outlets: BTreeSet::new(),
            open: BTreeSet::new(),
            doors: BTreeSet::new(),
            misfits: Misfits::new(),
        }
    }

    pub(crate) fn describe(&self, types: Ports, upstream: &Interfaces) -> Descriptors {
        let written = |port: &str, shape: &Shape| {
            let from = self.sources.get(port).or_else(|| {
                self.air.as_ref().filter(|air| air.address() == port)?;
                self.broadcast.as_ref()
            })?;
            let source = upstream.get(&from.node)?;
            let mut value = source.written.get(&from.port)?;
            let mut given = source.outputs.get(&from.port)?;
            let mut spread;
            let mut depth = 0;
            while given != shape && !(shape.item() == Some(given) && shape.count() == Some(1)) {
                if depth == 0
                    && let Some(items) = value.get("items")
                {
                    given = given.list()?.1;
                    value = items;
                } else {
                    spread = given.items()?.1;
                    given = &spread;
                    depth += 1;
                }
            }
            let mut result = value.clone();
            if depth > 0 {
                let mut item = serde_json::json!(given);
                item["spread"] = serde_json::json!([result, depth]);
                result = item;
            }
            if given != shape {
                result = serde_json::json!({"type": "array", "items": result, "length": 1});
            }
            Some(result)
        };
        types
            .into_iter()
            .map(|(key, shape)| {
                let kind = written(&key, &shape)
                    .map(Descriptor::Written)
                    .unwrap_or(Descriptor::Shape(shape));
                (key, kind)
            })
            .collect()
    }

    pub fn names(&self) -> impl Iterator<Item = &String> {
        self.sources
            .keys()
            .chain(&self.open)
            .chain(self.misfits.keys())
    }

    fn untyped(&self) -> impl Iterator<Item = (String, Shape)> {
        self.open.iter().map(|port| (port.clone(), Shape::Any))
    }

    pub fn input_shapes(
        &self,
        interface: &Interface,
        upstream: &Interfaces,
    ) -> Result<InputShapes, GraphError> {
        let mut declared = Cow::Borrowed(&interface.inputs);
        for (key, hint) in &interface.parameters {
            if let Some(from) = self.sources.get(key)
                && let Some(source) = upstream.get(&from.node)
                && let Some(given) = source.outputs.get(&from.port)
                && (hint.connects(given) || given.item().is_some_and(|row| hint.connects(row)))
            {
                declared.to_mut().insert(key.clone(), hint.clone());
            }
        }
        let declared = declared.as_ref();
        let (mut shapes, mut turns) = (declared.clone(), BTreeMap::new());
        let mut guessed = BTreeSet::new();
        let mut columns = Vec::new();
        let mut mixed = Vec::new();
        let mut varying = Ports::new();
        for (port, shape) in &mut shapes {
            let empty = !self.sources.contains_key(port) && !interface.holds(port);
            if empty && shape.is_open() {
                *shape = Shape::NULL;
            }
        }
        for (port, from) in &self.sources {
            let expected = &declared[port];
            let Some(spec) = upstream.get(&from.node) else {
                return Err(GraphError::UnknownNode(from.node.clone()));
            };
            let given = spec.outputs.get(&from.port).unwrap_or(&Shape::NULL);
            let batch;
            let given = {
                let row = given.item().unwrap_or(given);
                if row.variable_rows() && (*expected == Shape::One || !expected.sure_of(row)) {
                    varying.insert(port.clone(), expected.clone());
                    guessed.insert(port);
                    columns.push(port.clone());
                    row
                } else if *row == Shape::Number
                    && let Some(vector) = &spec.components
                    && !expected.is_list()
                    && !expected.is_open()
                    && !(interface.deciding.contains(port)
                        && expected.accepts(row)
                        && expected.accepts(vector))
                {
                    if let Shape::Vector {
                        length: Some(n), ..
                    } = vector
                        && *n > 0
                        && expected.accepts(vector)
                    {
                        turns.insert(port.clone(), Turn::Vector(*n));
                        columns.push(port.clone());
                    }
                    vector
                } else if *row == Shape::Number
                    && !expected.accepts(row)
                    && expected
                        .members()
                        .iter()
                        .any(|kind| matches!(kind, Shape::Vector { .. }))
                {
                    guessed.insert(port);
                    expected
                } else if expected.wraps(row) || !expected.accepts(row) && expected.accepts(given) {
                    given
                } else if let Some(whole) = expected.mixed_batch(given) {
                    if matches!(whole, Cow::Owned(_)) {
                        guessed.insert(port);
                    }
                    mixed.push(port.clone());
                    batch = whole;
                    batch.as_ref()
                } else {
                    columns.push(port.clone());
                    row
                }
            };
            let actual = &given.among(expected);
            if actual != given {
                guessed.insert(port);
            }
            let untyped = *actual == Shape::NULL && !expected.is_open();
            if let Some((turn, made)) = expected.turned(actual) {
                turns.insert(port.clone(), turn);
                shapes[port] = made;
            } else if !untyped {
                shapes[port] = actual.clone();
            }
        }
        let given = shapes.clone();
        let mut levels = spread::spread(self.sources.keys(), declared, &mut shapes);
        if !columns.is_empty() {
            levels.insert(
                0,
                Level {
                    ports: columns,
                    lengths: Vec::new(),
                    vector: false,
                },
            );
        }
        let (mut unsure, mut single) = (Vec::new(), Vec::new());
        for (port, from) in &self.sources {
            if declared[port].wraps(&shapes[port]) {
                single.push(port.clone());
                shapes[port] = shapes[port].clone().wrapped();
            }
            if interface.parameters.contains_key(port) {
                continue;
            }
            if declared[port].sure_of(&shapes[port]) {
                if guessed.contains(port) {
                    unsure.push(port.clone());
                }
                continue;
            }
            if declared[port].wired(&shapes[port]) || declared[port].fits(&shapes[port]) {
                unsure.push(port.clone());
                declared[port].fill_colors(&mut shapes[port]);
                if declared[port].sure_of(&shapes[port]) {
                    continue;
                }
            } else {
                return Err(GraphError::Mismatch {
                    from: from.clone(),
                    to: Endpoint {
                        node: self.node.id.clone(),
                        port: port.clone(),
                    },
                    actual: Box::new(given[port].clone()),
                    expected: Box::new(declared[port].clone()),
                });
            }
        }
        let typed = self
            .sources
            .keys()
            .map(|port| (port.clone(), shapes[port].clone()));
        let mut typed: Ports = typed.chain(self.untyped()).collect();
        for port in &mixed {
            if let Some(item) = typed[port].item() {
                typed[port] = item.clone();
            }
        }
        if let Some(air) = &self.air {
            let fed = self.broadcast.as_ref();
            let fed = fed.and_then(|from| upstream.get(&from.node)?.outputs.get(&from.port));
            air.fill(&mut typed, fed);
        }
        Ok(InputShapes {
            levels,
            typed: self.describe(typed, upstream),
            actual: shapes,
            unsure,
            single,
            mixed,
            varying,
            turns,
        })
    }
}

impl Graph {
    pub(crate) fn schedule(&self, routes: &Routes) -> Result<Vec<Group>, GraphError> {
        if !(1..=MOST_TICKS).contains(&self.ticks) {
            return Err(GraphError::SimulationRate(self.ticks));
        }
        let marked = self.groups.iter().any(|group| group.independent);
        let mut index = BTreeMap::new();
        let mut steps = Vec::with_capacity(self.nodes.len());
        for (i, node) in self.nodes.iter().enumerate() {
            index.insert(node.id.as_str(), i);
            let mut step = Step::new(node);
            if let Some(name) = node.receives()
                && let Some(wire) = self
                    .transmitter(&name)
                    .and_then(|sender| self.feed_wire(sender))
            {
                step.broadcast = routes.source(&wire.from).cloned();
            }
            step.air = self.air(node);
            step.owner = routes.owner(&node.id).to_owned();
            steps.push(step);
        }
        let inlets: BTreeSet<_> = self.groups.iter().map(NodeGroup::inlet).collect();
        let titles: BTreeMap<_, _> = self.groups.iter().map(|g| (&g.id, &g.name)).collect();
        let mut held = Vec::new();
        for Connection { from, to, .. } in &self.connections {
            let late = routes.late(from, to);
            if late {
                held.extend(routes.source(from));
            }
            let Some(&target) = index.get(to.node.as_str()) else {
                continue;
            };
            let target = &mut steps[target];
            if inlets.contains(&from.node) {
                target.doors.insert(to.port.clone());
            } else if let Some(&name) = titles.get(&from.node) {
                target.source_groups.insert(to.port.clone(), name.clone());
            }
            match routes.source(from) {
                Some(source) => {
                    target.sources.insert(to.port.clone(), source.clone());
                    if marked {
                        let via = routes.way(from, to);
                        if !via.is_empty() {
                            target.via.insert(to.port.clone(), via);
                        }
                    }
                    if late {
                        target.late.insert(to.port.clone());
                    }
                }
                None => {
                    target.open.insert(to.port.clone());
                }
            }
        }

        for made in self.groups.iter().flat_map(|group| routes.made(group)) {
            if let Some(&maker) = index.get(made.node.as_str()) {
                steps[maker].doors.insert(format!(">{}", made.port));
            }
        }
        for slip in self.groups.iter().flat_map(|group| routes.slips(&group.id)) {
            if let Some(&maker) = index.get(slip.node.as_str()) {
                let doors = &mut steps[maker].doors;
                if !slip.port.is_empty() || !doors.iter().any(|port| port.starts_with('>')) {
                    doors.insert(format!(">{}", slip.port));
                }
            }
        }
        for source in held {
            let step = &mut steps[index[source.node.as_str()]];
            step.held.insert(source.port.clone());
        }

        let mut incoming = vec![vec![]; steps.len()];
        let mut outgoing = vec![vec![]; steps.len()];
        for (dest, step) in steps.iter().enumerate() {
            for from in step.sources.values().chain(&step.broadcast) {
                let src = index[from.node.as_str()];
                incoming[dest].push(src);
                outgoing[src].push(dest);
            }
        }

        let order = depth_first(&outgoing, (0..steps.len()).rev());
        let mut steps: Vec<_> = steps.into_iter().map(Some).collect();
        let mut groups = Vec::new();
        let mut stack = Vec::new();
        for start in order.into_iter().rev() {
            if steps[start].is_none() {
                continue;
            }
            let mut members = Vec::new();
            stack.push(start);
            while let Some(i) = stack.pop() {
                if let Some(step) = steps[i].take() {
                    members.push(step);
                    stack.extend(incoming[i].iter().copied());
                }
            }
            let feedback = members.len() > 1 || incoming[start].contains(&start);
            groups.push(Group {
                steps: members,
                feedback,
            });
        }
        Ok(groups)
    }
}

fn depth_first(ways: &[Vec<usize>], starts: impl Iterator<Item = usize>) -> Vec<usize> {
    let mut seen = vec![false; ways.len()];
    let mut order = Vec::with_capacity(ways.len());
    let mut stack = Vec::new();
    for start in starts {
        stack.push((start, false));
        while let Some((i, finished)) = stack.pop() {
            if finished {
                order.push(i);
            } else if !std::mem::replace(&mut seen[i], true) {
                stack.push((i, true));
                stack.extend(ways[i].iter().map(|&j| (j, false)));
            }
        }
    }
    order
}
