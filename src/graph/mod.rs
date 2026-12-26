use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{Interface, Interfaces, Ports, Shape, Values, words};

mod channels;
mod groups;
mod loops;
mod misfits;
mod spread;

pub use channels::{Channel, RECEIVES, TRANSMITS, on_air};
pub use groups::{NodeGroup, Place, Routes};
pub use misfits::Misfits;
pub(crate) use spread::{Level, Turn};

pub const DEFAULT_SIMULATION_HZ: u32 = 120;
pub const MAX_SIMULATION_HZ: u32 = 1_000_000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Graph {
    #[serde(
        default = "default_simulation_hz",
        skip_serializing_if = "uses_default_rate"
    )]
    pub simulation_hz: u32,
    pub nodes: Vec<Node>,
    #[serde(default)]
    pub connections: Vec<Connection>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<NodeGroup>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub channels: Vec<Channel>,
}

impl Default for Graph {
    fn default() -> Self {
        Self {
            simulation_hz: DEFAULT_SIMULATION_HZ,
            nodes: Vec::new(),
            connections: Vec::new(),
            groups: Vec::new(),
            channels: Vec::new(),
        }
    }
}

fn default_simulation_hz() -> u32 {
    DEFAULT_SIMULATION_HZ
}

fn uses_default_rate(hz: &u32) -> bool {
    *hz == DEFAULT_SIMULATION_HZ
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Settings(Arc<Values>);

impl From<Values> for Settings {
    fn from(values: Values) -> Self {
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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    pub id: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default)]
    pub config: Settings,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub pinned_inputs: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub input_groups: BTreeMap<String, InputGroup>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputGroup {
    pub members: Vec<u32>,
    pub next: u64,
}

impl Node {
    pub fn input_group(&mut self, prefix: &str, ports: &[String]) -> &mut InputGroup {
        let numbers = || {
            ports
                .iter()
                .filter_map(|port| port[prefix.len()..].parse().ok())
        };
        self.input_groups
            .entry(prefix.to_owned())
            .or_insert_with(|| InputGroup {
                members: numbers().collect(),
                next: numbers().max().map_or(0, |last: u32| u64::from(last) + 1),
            })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Connection {
    pub from: Endpoint,
    pub to: Endpoint,
    #[serde(default, skip_serializing_if = "Lost::is_empty")]
    pub lost: Lost,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub late: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lost {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
}

impl Lost {
    fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

impl Connection {
    pub fn new(from: Endpoint, to: Endpoint) -> Self {
        Self {
            from,
            to,
            lost: Lost::default(),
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
    #[error("Simulation rate must be between 1 and {MAX_SIMULATION_HZ} Hz, got {0}.")]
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
    #[error("{message}")]
    Complaint {
        from: Endpoint,
        to: Endpoint,
        message: String,
    },
    #[error("Feedback needs a finite, stable type. Check for recursive shapes in {}.", some(.0))]
    FeedbackType(Vec<String>),
}

#[derive(Clone)]
pub(crate) struct Step<'a> {
    pub node: &'a Node,
    pub sources: BTreeMap<String, Endpoint>,
    pub late: BTreeSet<String>,
    pub held: BTreeSet<String>,
    pub open: BTreeSet<String>,
    pub doors: BTreeSet<String>,
    pub misfits: Misfits,
}

pub(crate) struct Group<'a> {
    pub steps: Vec<Step<'a>>,
    pub feedback: bool,
}

pub(crate) struct InputShapes {
    pub levels: Vec<Level>,
    pub actual: Ports,
    pub unsure: Vec<String>,
    pub single: Vec<String>,
    pub turns: BTreeMap<String, Turn>,
}

impl<'a> Step<'a> {
    pub fn new(node: &'a Node) -> Self {
        Self {
            node,
            sources: BTreeMap::new(),
            late: BTreeSet::new(),
            held: BTreeSet::new(),
            open: BTreeSet::new(),
            doors: BTreeSet::new(),
            misfits: Misfits::new(),
        }
    }

    pub fn input_shapes(
        &self,
        interface: &Interface,
        upstream: &Interfaces,
        inferring: bool,
    ) -> Result<InputShapes, GraphError> {
        let declared = &interface.inputs;
        let (mut shapes, mut turns) = (declared.clone(), BTreeMap::new());
        for (port, shape) in &mut shapes {
            let empty = !self.sources.contains_key(port) && !interface.locals.contains_key(port);
            if empty && shape.is_open() {
                *shape = Shape::NULL;
            }
        }
        for (port, from) in &self.sources {
            let Some(expected) = declared.get(port) else {
                return Err(GraphError::UnknownInput(Endpoint {
                    node: self.node.id.clone(),
                    port: port.clone(),
                }));
            };
            let Some(spec) = upstream.get(&from.node) else {
                if !inferring {
                    return Err(GraphError::UnknownNode(from.node.clone()));
                }
                if expected.is_open() {
                    shapes[port] = Shape::NULL;
                }
                continue;
            };
            let Some(actual) = spec.outputs.get(&from.port) else {
                if inferring {
                    continue;
                }
                return Err(GraphError::UnknownOutput(from.clone()));
            };
            let actual = &spec.meant(&from.port, actual, expected);
            let untyped = *actual == Shape::NULL && !expected.is_open();
            if let Some((turn, made)) = expected.turned(actual) {
                turns.insert(port.clone(), turn);
                shapes[port] = made;
            } else if !untyped && (!inferring || expected.takes(actual)) {
                shapes[port] = actual.clone();
            }
        }
        let given = shapes.clone();
        let levels = spread::spread(self.sources.keys(), declared, &mut shapes);
        let (mut unsure, mut single) = (Vec::new(), Vec::new());
        for (port, from) in &self.sources {
            if declared[port].wraps(&shapes[port]) {
                single.push(port.clone());
                shapes[port] = shapes[port].clone().wrapped();
            }
            if declared[port].sure_of(&shapes[port]) {
                continue;
            }
            if declared[port].fits(&shapes[port]) {
                unsure.push(port.clone());
            } else if !inferring {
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
            shapes[port] = declared[port].unknown();
        }
        Ok(InputShapes {
            levels,
            actual: shapes,
            unsure,
            single,
            turns,
        })
    }
}

impl Graph {
    pub(crate) fn schedule(&self) -> Result<Vec<Group<'_>>, GraphError> {
        if !(1..=MAX_SIMULATION_HZ).contains(&self.simulation_hz) {
            return Err(GraphError::SimulationRate(self.simulation_hz));
        }
        let routes = self.routes()?;
        let mut index = BTreeMap::new();
        let mut steps = Vec::with_capacity(self.nodes.len());
        for (i, node) in self.nodes.iter().enumerate() {
            index.insert(node.id.as_str(), i);
            steps.push(Step::new(node));
        }
        let cables = self.connections.iter().map(|wire| (&wire.from, &wire.to));
        let inlets: BTreeSet<_> = self.groups.iter().map(NodeGroup::inlet).collect();
        let mut held = Vec::new();
        for (from, to) in cables.chain(routes.heard().map(|end| (end, end))) {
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
            }
            match routes.source(from) {
                Some(source) => {
                    target.sources.insert(to.port.clone(), source.clone());
                    if late {
                        target.late.insert(to.port.clone());
                    }
                }
                None => {
                    target.open.insert(to.port.clone());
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
            for from in step.sources.values() {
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

pub(crate) fn extent(outputs: &Ports) -> (usize, usize) {
    fn within<'a>(parts: impl Iterator<Item = &'a Shape>) -> (usize, usize) {
        parts.map(size).fold((0, 0), |(count, depth), part| {
            (count + part.0, depth.max(part.1))
        })
    }
    fn size(shape: &Shape) -> (usize, usize) {
        let (count, depth) = match shape {
            Shape::Array { items, .. } | Shape::Optional { optional: items } => size(items),
            Shape::Record { fields, .. } | Shape::Mesh { mesh: fields } => within(fields.values()),
            Shape::Tuple { tuple } | Shape::Union { union: tuple } => within(tuple.iter()),
            _ => (0, 0),
        };
        (count + 1, depth + 1)
    }
    within(outputs.values())
}
