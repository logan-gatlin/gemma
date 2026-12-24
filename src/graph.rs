use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{Interface, Ports, Shape, Values};

mod groups;
mod spread;

pub use groups::{NodeGroup, Place, Routes};
pub(crate) use spread::Level;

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
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub retained_types: BTreeMap<String, Shape>,
}

impl Default for Graph {
    fn default() -> Self {
        Self {
            simulation_hz: DEFAULT_SIMULATION_HZ,
            nodes: Vec::new(),
            connections: Vec::new(),
            groups: Vec::new(),
            retained_types: BTreeMap::new(),
        }
    }
}

fn default_simulation_hz() -> u32 {
    DEFAULT_SIMULATION_HZ
}

fn uses_default_rate(hz: &u32) -> bool {
    *hz == DEFAULT_SIMULATION_HZ
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    pub id: String,
    pub kind: String,
    #[serde(default)]
    pub config: Values,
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
    pub fn input_group(&mut self, prefix: &str, initial: usize) -> &mut InputGroup {
        self.input_groups
            .entry(prefix.to_owned())
            .or_insert_with(|| InputGroup {
                members: (0..initial as u32).collect(),
                next: initial as u64,
            })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Connection {
    pub from: Endpoint,
    pub to: Endpoint,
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

#[derive(Debug, Error)]
pub enum GraphError {
    #[error("Simulation rate must be between 1 and {MAX_SIMULATION_HZ} Hz, got {0}.")]
    SimulationRate(u32),
    #[error("Feedback needs a positive Delay with a fixed duration in every loop. Check {0:?}.")]
    InstantFeedback(Vec<String>),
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
    #[error("{0} is not a numbered variadic input")]
    InvalidPin(Endpoint),
    #[error("input {0} already has a connection")]
    DuplicateInput(Endpoint),
    #[error("cannot connect {from} to {to}, which is not on the same canvas")]
    Crossing { from: Endpoint, to: Endpoint },
    #[error("group {0:?} {1}")]
    Group(String, String),
    #[error("cannot connect {from} ({actual:?}) to {to} ({expected:?})")]
    Mismatch {
        from: Endpoint,
        to: Endpoint,
        actual: Box<Shape>,
        expected: Box<Shape>,
    },
    #[error("Feedback needs a finite, stable type. Check for recursive shapes in {0:?}.")]
    FeedbackType(Vec<String>),
}

pub(crate) struct Step<'a> {
    pub retained: Option<(String, Shape)>,
    pub node: &'a Node,
    pub sources: BTreeMap<String, Endpoint>,
    pub open: BTreeSet<String>,
}

pub(crate) struct Group<'a> {
    pub steps: Vec<Step<'a>>,
    pub feedback: bool,
}

pub(crate) struct InputShapes {
    pub levels: Vec<Level>,
    pub actual: Ports,
    pub patterns: Ports,
    pub dimensions: crate::Dimensions,
}

impl Step<'_> {
    pub fn input_shapes(
        &self,
        interface: &Interface,
        upstream: &BTreeMap<String, Interface>,
        inferring: bool,
    ) -> Result<InputShapes, GraphError> {
        let declared = &interface.inputs;
        let mut dimensions = crate::Dimensions::new();
        let mut shapes = declared.clone();
        for (port, shape) in &mut shapes {
            let empty = !self.sources.contains_key(port) && !interface.locals.contains_key(port);
            if empty && *shape == Shape::Any {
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
                if *expected == Shape::Any {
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
            let untyped = *actual == Shape::NULL && *expected != Shape::Any;
            if !untyped && (!inferring || expected.takes(actual)) {
                shapes[port] = actual.clone();
            }
        }
        let given = shapes.clone();
        let levels = spread::spread(self.sources.keys(), declared, &mut shapes);
        let mut patterns;
        loop {
            let previous = dimensions.len();
            patterns = declared.clone();
            for (port, from) in &self.sources {
                if !patterns[port].match_source(&shapes[port], true, &mut dimensions) {
                    if inferring {
                        patterns[port] = declared[port].clone();
                        shapes[port] = declared[port].clone();
                        continue;
                    }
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
            if previous == dimensions.len() {
                break;
            }
        }
        Ok(InputShapes {
            levels,
            actual: shapes,
            patterns,
            dimensions,
        })
    }
}

impl Graph {
    pub(crate) fn schedule(
        &self,
        kinds: &BTreeMap<String, crate::Metadata>,
        previous: Option<&BTreeMap<String, Interface>>,
    ) -> Result<Vec<Group<'_>>, GraphError> {
        if !(1..=MAX_SIMULATION_HZ).contains(&self.simulation_hz) {
            return Err(GraphError::SimulationRate(self.simulation_hz));
        }
        let routes = self.routes()?;
        let mut index = BTreeMap::new();
        let mut steps = Vec::with_capacity(self.nodes.len());
        for (i, node) in self.nodes.iter().enumerate() {
            index.insert(node.id.as_str(), i);
            steps.push(Step {
                retained: None,
                node,
                sources: BTreeMap::new(),
                open: BTreeSet::new(),
            });
        }
        for Connection { from, to } in &self.connections {
            let Some(&target) = index.get(to.node.as_str()) else {
                continue;
            };
            let target = &mut steps[target];
            match routes.source(from) {
                Some(source) => {
                    target.sources.insert(to.port.clone(), source.clone());
                }
                None => {
                    target.open.insert(to.port.clone());
                }
            }
        }

        let mut incoming = vec![vec![]; steps.len()];
        let mut outgoing = vec![vec![]; steps.len()];
        for (dest, step) in steps.iter_mut().enumerate() {
            let node = step.node;
            if let Some(port) = kinds
                .get(&node.kind)
                .and_then(|m| m.retain_on_disconnect.as_ref())
                && !step.sources.contains_key(port)
                && let Some(shape) = self
                    .retained_types
                    .get(&node.id)
                    .cloned()
                    .or_else(|| previous?.get(&node.id)?.output_of_one(port))
                && !shape.is_open()
            {
                step.retained = Some((port.clone(), shape));
            }
            for from in step.sources.values() {
                let src = index[from.node.as_str()];
                incoming[dest].push(src);
                outgoing[src].push(dest);
            }
        }

        let mut seen = vec![false; steps.len()];
        let mut order = Vec::with_capacity(steps.len());
        let mut stack = Vec::new();
        for start in (0..steps.len()).rev() {
            stack.push((start, false));
            while let Some((i, finished)) = stack.pop() {
                if finished {
                    order.push(i);
                } else if !std::mem::replace(&mut seen[i], true) {
                    stack.push((i, true));
                    stack.extend(outgoing[i].iter().map(|&j| (j, false)));
                }
            }
        }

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

pub(crate) fn finite_feedback(outputs: &Ports) -> bool {
    fn fits(shape: &Shape, depth: usize, left: &mut usize) -> bool {
        if depth == 0 || *left == 0 {
            return false;
        }
        *left -= 1;
        let visit = |item: &Shape| fits(item, depth - 1, left);
        match shape {
            Shape::Array { items, .. } | Shape::Optional { optional: items } => {
                fits(items, depth - 1, left)
            }
            Shape::Record { fields, .. } | Shape::Mesh { mesh: fields } => {
                fields.values().all(visit)
            }
            Shape::Tuple { tuple } | Shape::Union { union: tuple } => tuple.iter().all(visit),
            _ => true,
        }
    }
    let mut budget = 4096;
    outputs.values().all(|shape| fits(shape, 32, &mut budget))
}
