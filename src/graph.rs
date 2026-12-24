use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{Interface, Ports, Shape, Values};

mod globals;
mod groups;
mod moves;

pub use groups::{NodeGroup, Place, Routes};
pub(crate) use moves::current_kind;

pub const DEFAULT_SIMULATION_HZ: u32 = 120;
pub const MAX_SIMULATION_HZ: u32 = 1_000_000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "SavedGraph")]
pub struct Graph {
    #[serde(skip_serializing_if = "uses_default_rate")]
    pub simulation_hz: u32,
    pub nodes: Vec<Node>,
    #[serde(default)]
    pub connections: Vec<Connection>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<NodeGroup>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub retained_types: BTreeMap<String, Shape>,
    #[serde(skip)]
    pub notes: Vec<String>,
}

impl Default for Graph {
    fn default() -> Self {
        Self {
            simulation_hz: DEFAULT_SIMULATION_HZ,
            nodes: Vec::new(),
            connections: Vec::new(),
            groups: Vec::new(),
            retained_types: BTreeMap::new(),
            notes: Vec::new(),
        }
    }
}

fn default_simulation_hz() -> u32 {
    DEFAULT_SIMULATION_HZ
}

fn uses_default_rate(hz: &u32) -> bool {
    *hz == DEFAULT_SIMULATION_HZ
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedGraph {
    #[serde(default = "default_simulation_hz")]
    simulation_hz: u32,
    nodes: Vec<Node>,
    #[serde(default)]
    connections: Vec<Connection>,
    #[serde(default)]
    groups: Vec<NodeGroup>,
    #[serde(default)]
    globals: BTreeMap<String, Endpoint>,
    #[serde(default)]
    bindings: BTreeMap<String, BTreeMap<String, Option<String>>>,
    #[serde(default)]
    retained_types: BTreeMap<String, Shape>,
}

impl SavedGraph {
    fn migrate_alarms(&mut self) {
        let mut alarms = BTreeSet::new();
        for node in &mut self.nodes {
            if node.kind == "@gemma/motion#pulse-window" {
                node.kind = "@gemma/motion#alarm".into();
                alarms.insert(&node.id);
                if let Some(seconds) = node.config.shift_remove("start") {
                    node.config.insert("time".into(), seconds);
                }
            }
        }
        for wire in &mut self.connections {
            if wire.to.port == "start" && alarms.contains(&wire.to.node) {
                wire.to.port = "time".into();
            }
        }
    }

    fn migrate_colors(&mut self) {
        let mut colors = BTreeSet::new();
        for node in &mut self.nodes {
            if node.kind != "@gemma/graphics#color" {
                continue;
            }
            colors.insert(node.id.clone());
            if let Some(bindings) = self.bindings.get_mut(&node.id) {
                bindings.remove("model");
            }
            let Some(model) = node.config.shift_remove("model") else {
                continue;
            };
            if !matches!(model.as_str(), Some("HSV" | "HSL")) {
                continue;
            }
            let Some(color) = node.config.get_mut("color") else {
                continue;
            };
            let Ok([h, s, l]) = serde_json::from_value::<[f64; 3]>(color.clone()) else {
                continue;
            };
            let (s, l) = (s / 100., l / 100.);
            let (value, chroma) = if model == "HSL" {
                let delta = s * l.min(1. - l);
                (l + delta, 2. * delta)
            } else {
                (l, s * l)
            };
            *color = serde_json::json!([5., 3., 1.].map(|offset| {
                let k = (h / 60. + offset).rem_euclid(6.);
                value - chroma * k.min(4. - k).clamp(0., 1.)
            }));
        }
        self.connections
            .retain(|c| c.to.port != "model" || !colors.contains(&c.to.node));
    }

    fn migrate_pulses(&mut self) {
        let pulses: BTreeSet<_> = self
            .nodes
            .iter()
            .filter(|n| n.kind == "@gemma/motion#pulse")
            .map(|n| n.id.clone())
            .collect();
        if pulses.is_empty() {
            return;
        }
        let mut lists = BTreeMap::new();
        let mut ids: BTreeSet<_> = self.nodes.iter().map(|n| n.id.clone()).collect();
        for from in self
            .connections
            .iter_mut()
            .map(|c| &mut c.from)
            .chain(self.globals.values_mut())
        {
            if !pulses.contains(&from.node) {
                continue;
            }
            match from.port.as_str() {
                "color.r" | "color.g" | "color.b" => {}
                "color" => {
                    let list = lists.entry(from.node.clone()).or_insert_with(|| {
                        let mut id = format!("{}-rgb", from.node);
                        while !ids.insert(id.clone()) {
                            id.push('_');
                        }
                        id
                    });
                    from.node.clone_from(list);
                }
                _ => continue,
            }
            from.port = "value".into();
        }
        for (pulse, id) in lists {
            self.nodes.push(Node {
                id: id.clone(),
                kind: "@gemma/basics#vector".into(),
                config: Values::new(),
                pinned_inputs: BTreeSet::new(),
                input_groups: BTreeMap::new(),
            });
            for i in 0..3 {
                self.connections.push(Connection {
                    from: Endpoint {
                        node: pulse.clone(),
                        port: "value".into(),
                    },
                    to: Endpoint {
                        node: id.clone(),
                        port: format!("in{i}"),
                    },
                });
            }
        }
    }

    fn migrate_clocks(&mut self) {
        const TIME: &str = "@gemma/signals#time";
        const CAPTURE: &str = "@gemma/signals#capture-time";
        if !self
            .nodes
            .iter()
            .any(|n| matches!(n.kind.as_str(), TIME | CAPTURE))
        {
            return;
        }
        let mut ids: BTreeSet<_> = self.nodes.iter().map(|n| n.id.clone()).collect();
        let mut live = BTreeSet::new();
        let mut held = BTreeSet::new();
        for output in self
            .connections
            .iter()
            .map(|c| &c.from)
            .chain(self.globals.values())
        {
            match output.port.as_str() {
                "time" => {
                    live.insert(output.node.clone());
                }
                "captured" => {
                    held.insert(output.node.clone());
                }
                _ => {}
            }
        }
        for wire in &self.connections {
            if wire.to.port == "enabled" {
                held.insert(wire.to.node.clone());
            }
        }
        let mut routes = BTreeMap::new();
        let mut sources = Vec::new();
        let mut links = Vec::new();
        for node in &mut self.nodes {
            let legacy = node.kind == CAPTURE;
            if !legacy && node.kind != TIME {
                continue;
            }
            let id = &node.id;
            let mut bindings = self.bindings.remove(id).unwrap_or_default();
            let input = if legacy { "clock" } else { "time" };
            let clock = bindings
                .remove(input)
                .unwrap_or_else(|| Some(globals::TIME.into()));
            let local = node.config.shift_remove(input);
            let sample = legacy
                || held.contains(id)
                || bindings.contains_key("enabled")
                || node.config.get("enabled").and_then(|v| v.as_bool()) == Some(true);
            let split = sample
                && ((!legacy && live.contains(id))
                    || clock.is_none()
                    || local.as_ref().is_some_and(|v| v.as_f64() != Some(0.)));
            let cabled = self
                .connections
                .iter()
                .any(|c| c.to.node == *id && matches!(c.to.port.as_str(), "clock" | "time"));
            let free = !cabled && clock.as_deref() == Some(globals::TIME);
            let driven = !free && (cabled || clock.is_some());
            let relay = |config: &mut Values, local: Option<serde_json::Value>| {
                if free {
                    globals::CLOCK.to_owned()
                } else if driven {
                    config.insert("ms".into(), 0.into());
                    "@gemma/signals#delay".to_owned()
                } else {
                    if let Some(v) = local {
                        config.insert("value".into(), v);
                    }
                    "@gemma/basics#number".to_owned()
                }
            };
            let mut source = id.clone();
            let mut kind = None;
            if split {
                source = format!("{id}-clock");
                while !ids.insert(source.clone()) {
                    source.push('_');
                }
                let mut config = Values::new();
                sources.push(Node {
                    id: source.clone(),
                    kind: relay(&mut config, local),
                    config,
                    pinned_inputs: BTreeSet::new(),
                    input_groups: BTreeMap::new(),
                });
                links.push(Connection {
                    from: Endpoint {
                        node: source.clone(),
                        port: "value".into(),
                    },
                    to: Endpoint {
                        node: id.clone(),
                        port: "value".into(),
                    },
                });
            } else if !sample {
                kind = Some(relay(&mut node.config, local));
            }
            node.kind = kind.unwrap_or_else(|| "@gemma/signals#sample".into());
            if let Some(enabled) = node.config.shift_remove("enabled").filter(|_| sample) {
                node.config.insert("trigger".into(), enabled);
            }
            if let Some(trigger) = bindings.remove("enabled") {
                bindings.insert("trigger".into(), trigger);
            }
            if !bindings.is_empty() {
                self.bindings.insert(id.clone(), bindings);
            }
            if driven || source == *id && sample {
                self.bindings
                    .entry(source.clone())
                    .or_default()
                    .insert("value".into(), clock);
            }
            routes.insert(id.clone(), (source, legacy));
        }
        for wire in &mut self.connections {
            if let Some((source, _)) = routes.get(&wire.to.node) {
                match wire.to.port.as_str() {
                    "enabled" => wire.to.port = "trigger".into(),
                    "clock" | "time" => {
                        wire.to.node.clone_from(source);
                        wire.to.port = "value".into();
                    }
                    _ => {}
                }
            }
        }
        for output in self
            .connections
            .iter_mut()
            .map(|c| &mut c.from)
            .chain(self.globals.values_mut())
        {
            if let Some((source, legacy)) = routes.get(&output.node) {
                if output.port == "time" && !legacy {
                    output.node.clone_from(source);
                }
                if matches!(output.port.as_str(), "time" | "captured") {
                    output.port = "value".into();
                }
            }
        }
        self.nodes.extend(sources);
        self.connections.extend(links);
    }

    fn migrate_ranges(&mut self) {
        let old = |port: &str| matches!(port, "fromLow" | "fromHigh" | "clamp");
        let wired: BTreeSet<_> = self
            .connections
            .iter()
            .filter(|wire| old(&wire.to.port))
            .map(|wire| wire.to.node.as_str())
            .collect();
        for node in &mut self.nodes {
            if node.kind != "@gemma/math#remap" {
                continue;
            }
            let set = node.config.iter().any(|(key, value)| match key.as_str() {
                "fromLow" => value.as_f64() != Some(0.),
                "fromHigh" => value.as_f64() != Some(1.),
                "clamp" => value.as_bool() != Some(false),
                _ => false,
            });
            if set || wired.contains(node.id.as_str()) {
                node.config.insert("legacy".into(), true.into());
            }
        }
    }

    fn migrate_modulo(&mut self) -> Values {
        const MODULO: &str = "@gemma/signals#beat-monitor";
        let mut moduli = Values::new();
        for node in self.nodes.iter_mut().filter(|n| n.kind == MODULO) {
            node.kind = "@gemma/math#math".into();
            let modulus = node.config.shift_remove("modulus");
            node.config.insert("op".into(), "mod".into());
            if let Some(bindings) = self.bindings.get_mut(&node.id) {
                for (old, new) in [("count", "a"), ("modulus", "b")] {
                    if let Some(global) = bindings.remove(old) {
                        bindings.insert(new.into(), global);
                    }
                }
            }
            moduli.insert(node.id.clone(), modulus.unwrap_or(8.into()));
        }
        for wire in &mut self.connections {
            if moduli.contains_key(&wire.to.node) {
                match wire.to.port.as_str() {
                    "count" => wire.to.port = "a".into(),
                    "modulus" => wire.to.port = "b".into(),
                    _ => {}
                }
            }
        }
        for output in self
            .connections
            .iter_mut()
            .map(|c| &mut c.from)
            .chain(self.globals.values_mut())
        {
            if moduli.contains_key(&output.node) && output.port == "step" {
                output.port = "value".into();
            }
        }
        moduli
    }

    fn wire_moduli(&mut self, moduli: Values) {
        let mut ids: BTreeSet<_> = self.nodes.iter().map(|n| n.id.clone()).collect();
        for (id, modulus) in moduli {
            let mut source = format!("{id}-modulus");
            let to = Endpoint {
                node: id,
                port: "b".into(),
            };
            if self.connections.iter().any(|wire| wire.to == to) {
                continue;
            }
            while !ids.insert(source.clone()) {
                source.push('_');
            }
            self.nodes.push(Node {
                id: source.clone(),
                kind: "@gemma/basics#number".into(),
                config: Values::from([("value".into(), modulus)]),
                pinned_inputs: BTreeSet::new(),
                input_groups: BTreeMap::new(),
            });
            self.connections.push(Connection {
                from: Endpoint {
                    node: source,
                    port: "value".into(),
                },
                to,
            });
        }
    }
}

impl From<SavedGraph> for Graph {
    fn from(mut saved: SavedGraph) -> Self {
        for node in &mut saved.nodes {
            node.kind = current_kind(&node.kind).into_owned();
        }
        let mut switches = BTreeSet::new();
        for node in &mut saved.nodes {
            if node.kind == "@gemma/signals#switch" {
                match node.config.get("mode").and_then(|v| v.as_str()) {
                    Some("First available") => {
                        node.config.shift_remove("mode");
                        node.config.insert("index".into(), serde_json::Value::Null);
                    }
                    Some("Index") => {
                        node.config.shift_remove("mode");
                        node.config.entry("index".into()).or_insert(0.into());
                    }
                    _ => {}
                }
                continue;
            }
            if node.kind != "@gemma/signals#coalesce" {
                continue;
            }
            switches.insert(&node.id);
            node.kind = "@gemma/signals#switch".into();
            node.config
                .insert("choices".into(), serde_json::json!([null, null]));
            if let Some(bindings) = saved.bindings.get_mut(&node.id) {
                for (old, new) in [("value", "case0"), ("fallback", "case1")] {
                    if let Some(global) = bindings.remove(old) {
                        bindings.insert(new.into(), global);
                    }
                }
            }
        }
        for wire in &mut saved.connections {
            if switches.contains(&wire.to.node) {
                match wire.to.port.as_str() {
                    "value" => wire.to.port = "case0".into(),
                    "fallback" => wire.to.port = "case1".into(),
                    _ => {}
                }
            }
        }
        saved.migrate_clocks();
        saved.migrate_pulses();
        let moduli = saved.migrate_modulo();
        saved.migrate_colors();
        let notes = saved.migrate_globals();
        saved.migrate_alarms();
        saved.migrate_ranges();
        saved.wire_moduli(moduli);
        Self {
            simulation_hz: saved.simulation_hz,
            nodes: saved.nodes,
            connections: saved.connections,
            groups: saved.groups,
            retained_types: saved.retained_types,
            notes,
        }
    }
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
            if !untyped && (!inferring || expected.accepts(actual)) {
                shapes[port] = actual.clone();
            }
        }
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
                        actual: Box::new(shapes[port].clone()),
                        expected: Box::new(declared[port].clone()),
                    });
                }
            }
            if previous == dimensions.len() {
                break;
            }
        }
        Ok(InputShapes {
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
                    .or_else(|| previous?.get(&node.id)?.outputs.get(port))
                && !shape.is_open()
            {
                step.retained = Some((port.clone(), shape.clone()));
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
            Shape::Record { fields } | Shape::Mesh { mesh: fields } => fields.values().all(visit),
            Shape::Tuple { tuple } | Shape::Union { union: tuple } => tuple.iter().all(visit),
            _ => true,
        }
    }
    let mut budget = 4096;
    outputs.values().all(|shape| fits(shape, 32, &mut budget))
}
