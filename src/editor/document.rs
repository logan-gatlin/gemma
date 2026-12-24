use gemma::{
    Connection, Endpoint, Error, Graph, GraphError, Interface, LiveGraph, Node, Ports, Shape,
    Values,
};
#[cfg(test)]
use serde_json::json;
use std::collections::{BTreeMap, HashSet};

mod clipboard;
mod fit;
mod groups;
mod variants;

pub use clipboard::excerpt;
pub use fit::Loose;
pub use groups::{LONGEST_NAME, NEW_PORT, TOO_FEW, dissolve};
pub use variants::{Batch, Brought};

pub struct Document {
    pub live: LiveGraph,
    pub graph: Graph,
    pub(super) next_id: usize,
    pub(super) brought: Vec<Brought>,
    pub(super) loose: Loose,
    pub(super) note: Option<String>,
}

pub fn shape_label(shape: &Shape) -> String {
    match shape {
        Shape::Texture { texture } => {
            format!("{}[{}×{}]", texture.format, texture.width, texture.height)
        }
        Shape::Audio { audio } => format!(
            "audio {}ch {}Hz [{}]",
            audio.channels, audio.sample_rate, audio.frames
        ),
        Shape::Mesh { mesh } => format!(
            "mesh({})",
            mesh.iter()
                .map(|(k, v)| format!("{k}: {}", shape_label(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Shape::Any => "any".into(),
        Shape::Number => "num".into(),
        Shape::String => "str".into(),
        Shape::Boolean => "bool".into(),
        Shape::Record { fields } => {
            let entries = fields
                .iter()
                .map(|(key, field)| {
                    if let Shape::Optional { optional } = field {
                        format!("{key}?: {}", shape_label(optional))
                    } else {
                        format!("{key}: {}", shape_label(field))
                    }
                })
                .collect::<Vec<_>>();
            format!("{{{}}}", entries.join(", "))
        }
        Shape::Tuple { tuple } => format!(
            "[{}]",
            tuple.iter().map(shape_label).collect::<Vec<_>>().join(", ")
        ),
        Shape::Optional { optional } => format!("{}?", shape_label(optional)),
        Shape::Literal { literal } => serde_json::to_string(literal).expect("scalar literal"),
        Shape::Union { union } => format!(
            "({})",
            union
                .iter()
                .map(shape_label)
                .collect::<Vec<_>>()
                .join(" | ")
        ),
        Shape::Array { length, items } => {
            if **items == Shape::Number {
                format!("vec{length}")
            } else {
                format!("{}[{length}]", shape_label(items))
            }
        }
    }
}

pub fn socket_label(shape: &Shape, wiring: bool) -> String {
    let label = shape_label(shape);
    if label.chars().count() <= if wiring { 9 } else { 24 } {
        return label;
    }
    match shape {
        Shape::Array { length, items } => {
            format!("{}[{length}]", socket_label(items, wiring))
        }
        Shape::Record { fields } => {
            if !wiring && let Some((name, field)) = fields.first() {
                let first = format!("{name}: {}", shape_label(field));
                if first.chars().count() <= 16 {
                    return format!("{{{first}, …}}");
                }
            }
            "{…}".into()
        }
        Shape::Tuple { tuple } => format!("tuple[{}]", tuple.len()),
        Shape::Union { union } => format!("union({})", union.len()),
        Shape::Mesh { .. } => "mesh".into(),
        Shape::Texture { texture } => texture.format.clone(),
        Shape::Audio { audio } => format!("{}ch", audio.channels),
        _ => label,
    }
}

pub(super) fn describe(error: Error) -> String {
    match error {
        Error::Graph(GraphError::Mismatch {
            from,
            to,
            actual,
            expected,
        }) => format!(
            "{from} sends {}. {to} requires {}.",
            shape_label(&actual),
            shape_label(&expected)
        ),
        Error::Graph(GraphError::UnknownInput(port)) => {
            format!("Disconnect {port} before removing it.")
        }
        other => other.to_string(),
    }
}

fn compatible_ports(
    old: &Ports,
    name: &str,
    new: &Ports,
    accepts: impl Fn(&Shape) -> bool,
) -> Vec<usize> {
    let position = old.get_index_of(name);
    let mut options: Vec<_> = new
        .values()
        .enumerate()
        .filter_map(|(i, shape)| accepts(shape).then_some(i))
        .collect();
    options.sort_by_key(|&i| {
        let (key, shape) = new.get_index(i).unwrap();
        (key != name, Some(i) != position, shape != &old[name])
    });
    options
}

fn match_inputs(options: &[Vec<usize>], count: usize) -> Vec<Option<usize>> {
    fn place(
        source: usize,
        options: &[Vec<usize>],
        slots: &mut [Option<usize>],
        seen: &mut [bool],
    ) -> bool {
        for &port in &options[source] {
            if slots[port].is_none() {
                slots[port] = Some(source);
                return true;
            }
        }
        for &port in &options[source] {
            if !seen[port] {
                seen[port] = true;
                if place(slots[port].unwrap(), options, slots, seen) {
                    slots[port] = Some(source);
                    return true;
                }
            }
        }
        false
    }
    let mut slots = vec![None; count];
    for source in 0..options.len() {
        place(source, options, &mut slots, &mut vec![false; count]);
    }
    slots
}

fn prune_weights(candidate: &mut Graph, specs: &BTreeMap<String, Interface>) {
    let connected: HashSet<_> = candidate
        .connections
        .iter()
        .map(|c| (c.to.node.as_str(), c.to.port.as_str()))
        .collect();
    let mut retired = HashSet::new();
    for node in &mut candidate.nodes {
        let Some(spec) = specs.get(&node.id) else {
            continue;
        };
        for group in spec.variadic.values() {
            let Some(binding) = &group.weights else {
                continue;
            };
            for name in &group.members {
                if node.pinned_inputs.contains(name)
                    || connected.contains(&(node.id.as_str(), name.as_str()))
                {
                    continue;
                }
                retired.insert(Endpoint {
                    node: node.id.clone(),
                    port: format!("{binding}.{name}"),
                });
                let Some(weights) = node.config.get_mut(binding) else {
                    continue;
                };
                if let Some(map) = weights.as_object_mut() {
                    map.remove(name);
                }
            }
        }
    }
    candidate
        .connections
        .retain(|wire| !retired.contains(&wire.to));
}

impl Document {
    pub fn new(live: LiveGraph) -> Self {
        Self {
            live,
            graph: Graph::default(),
            next_id: 1,
            brought: vec![],
            loose: Loose::default(),
            note: None,
        }
    }

    #[cfg(test)]
    pub async fn demo() -> Result<Self, Box<dyn std::error::Error>> {
        let mut engine =
            gemma::Engine::for_editor(include_str!("../prelude.js"), super::catalog::BUDGET)?;
        let project = gemma::Project::open(env!("CARGO_MANIFEST_DIR"))?;
        for (kind, path) in &project.nodes {
            let name = kind.split_once('#').map_or(kind.as_str(), |(_, name)| name);
            engine.register_at(name, &std::fs::read_to_string(path)?, Some(path))?;
        }
        let graph = super::workspace::Workspace::bare().graph;
        let mut doc = Self::new(engine.live(&graph)?);
        doc.next_id = graph.nodes.len() + 1;
        doc.graph = graph;
        Ok(doc)
    }

    pub(super) fn commit(&mut self, candidate: Graph, removing: bool) -> Result<(), String> {
        self.try_commit(candidate, removing).map_err(describe)
    }

    pub(super) fn try_commit(&mut self, candidate: Graph, removing: bool) -> Result<(), Error> {
        self.apply_graph(candidate, removing, &[])
    }

    fn commit_change(&mut self, candidate: Graph, changed: &[Endpoint]) -> Result<(), String> {
        let nodes = changed.iter().flat_map(|to| self.graph.reached(to));
        let nodes: Vec<_> = nodes.map(str::to_owned).collect();
        self.apply_graph(candidate, false, &nodes).map_err(describe)
    }

    fn apply_graph(
        &mut self,
        mut candidate: Graph,
        removing: bool,
        changed: &[String],
    ) -> Result<(), Error> {
        if removing {
            prune_weights(&mut candidate, self.live.interfaces());
        }
        loop {
            match self.live.update(&candidate) {
                Ok(()) => {
                    candidate.retained_types = self
                        .live
                        .interfaces()
                        .iter()
                        .filter_map(|(id, spec)| {
                            let shape = spec.retained_type.as_ref()?;
                            Some((id.clone(), shape.clone()))
                        })
                        .collect();
                    self.loose.keep(&candidate);
                    self.graph = candidate;
                    return Ok(());
                }
                Err(Error::Graph(err))
                    if removing
                        && matches!(
                            err,
                            GraphError::Mismatch { .. } | GraphError::UnknownInput(_)
                        ) =>
                {
                    let (GraphError::Mismatch { to, .. } | GraphError::UnknownInput(to)) = &err
                    else {
                        unreachable!()
                    };
                    let count = candidate.connections.len();
                    candidate.connections.retain(|wire| &wire.to != to);
                    if count == candidate.connections.len() {
                        return Err(err.into());
                    }
                }
                Err(Error::Graph(GraphError::UnknownOutput(from)))
                    if removing || self.graph.behind(changed).contains(from.node.as_str()) =>
                {
                    let count = candidate.connections.len();
                    candidate.connections.retain(|wire| wire.from != from);
                    if count == candidate.connections.len() {
                        return Err(GraphError::UnknownOutput(from).into());
                    }
                }
                Err(Error::Graph(GraphError::InvalidPin(pin))) if removing => {
                    let removed = candidate
                        .nodes
                        .iter_mut()
                        .find(|n| n.id == pin.node)
                        .is_some_and(|node| node.pinned_inputs.remove(&pin.port));
                    if !removed {
                        return Err(GraphError::InvalidPin(pin).into());
                    }
                }
                Err(err) => return Err(err),
            }
            prune_weights(&mut candidate, self.live.interfaces());
        }
    }

    pub fn add(&mut self, kind: &str) -> Result<String, String> {
        self.add_to(None, kind)
    }

    pub fn add_to(&mut self, group: Option<&str>, kind: &str) -> Result<String, String> {
        let id = format!("{kind}-{}", self.next_id);
        let mut graph = self.graph.clone();
        graph.nodes.push(Node {
            id: id.clone(),
            kind: kind.into(),
            config: Values::new(),
            pinned_inputs: Default::default(),
            input_groups: Default::default(),
        });
        if let Some(home) = group {
            let home = graph.groups.iter_mut().find(|group| group.id == home);
            home.ok_or(groups::GONE)?.members.push(id.clone());
        }
        self.commit(graph, false)?;
        self.next_id += 1;
        Ok(id)
    }

    pub fn swap(&mut self, id: &str, kind: &str) -> Result<String, String> {
        let mut candidate = self.graph.clone();
        let node = candidate
            .nodes
            .iter_mut()
            .find(|node| node.id == id)
            .ok_or_else(|| format!("Unknown node {id}"))?;
        let new_id = format!("{kind}-{}", self.next_id);
        *node = Node {
            id: new_id.clone(),
            kind: kind.into(),
            config: Values::new(),
            pinned_inputs: Default::default(),
            input_groups: Default::default(),
        };
        for group in &mut candidate.groups {
            for member in &mut group.members {
                if member == id {
                    member.clone_from(&new_id);
                }
            }
        }
        let mut defaults = self
            .live
            .preview_node(node, Default::default())
            .map_err(describe)?;
        let routes = self.routes();
        let specs = self.interfaces(&routes);
        let old = &specs[id];
        let mut incoming: Vec<_> = self
            .graph
            .connections
            .iter()
            .filter(|c| c.to.node == id)
            .collect();
        for (prefix, group) in &defaults.variadic {
            let first = group.items.as_ref().map_or(0, |_| group.members.len());
            for index in first..first + incoming.len() {
                defaults
                    .inputs
                    .insert(format!("{prefix}{index}"), group.shape.clone());
            }
        }
        incoming.sort_by_key(|c| {
            let actual = &specs[&c.from.node].outputs[&c.from.port];
            let named = defaults
                .inputs
                .get(&c.to.port)
                .is_some_and(|shape| shape.takes(actual));
            (!named, old.inputs.get_index_of(&c.to.port))
        });
        let options: Vec<_> = incoming
            .iter()
            .map(|c| {
                let actual = &specs[&c.from.node].outputs[&c.from.port];
                let mut ports =
                    compatible_ports(&old.inputs, &c.to.port, &defaults.inputs, |input| {
                        input.takes(actual)
                    });
                let role = old.role(&c.to.port);
                ports.sort_by_key(|&port| {
                    let (name, _) = defaults.inputs.get_index(port).unwrap();
                    *name != c.to.port && defaults.role(name) != role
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
        for (prefix, group) in &defaults.variadic {
            let row = |c: &Connection| c.to.port.strip_prefix(prefix)?.parse::<u32>().ok();
            let taken = candidate.connections.iter().filter(|c| c.to.node == new_id);
            let first = group.members.len();
            if group.items.is_some()
                && let Some(last) = taken.filter_map(row).max()
                && last >= first as u32
            {
                let rows = node.input_group(prefix, first);
                rows.members.extend(first as u32..=last);
                rows.next = u64::from(last) + 1;
            }
        }

        let sources = candidate
            .connections
            .iter()
            .filter(|c| c.to.node == new_id)
            .map(|c| (c.to.port.as_str(), routes.source(&c.from)))
            .collect();
        let replacement = self.live.preview_node(node, sources).map_err(describe)?;
        candidate.connections.retain_mut(|wire| {
            if wire.from.node != id {
                return true;
            }
            let expected = &replacement.inputs[&wire.to.port];
            let choices = compatible_ports(
                &specs[id].outputs,
                &wire.from.port,
                &replacement.outputs,
                |output| expected.takes(output),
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
                |output| expected.takes(output),
            );
            if let Some(&index) = choices.first() {
                let mut wire = wire.clone();
                wire.from.node = new_id.clone();
                wire.from.port = replacement.outputs.get_index(index).unwrap().0.clone();
                candidate.connections.push(wire);
            }
        }
        let cables = self.graph.connections.len();
        self.commit(candidate, true)?;
        self.note = fit::left_out(0, cables - self.graph.connections.len());
        self.next_id += 1;
        Ok(new_id)
    }

    pub fn delete(&mut self, ids: &HashSet<String>) -> Result<(), String> {
        let mut graph = self.graph.clone();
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
        self.commit(graph, true)
    }

    fn resolve_input(&self, graph: &mut Graph, mut to: Endpoint) -> Result<Endpoint, String> {
        if let Some(group) = self
            .live
            .interfaces()
            .get(&to.node)
            .and_then(|spec| spec.variadic.get(&to.port))
        {
            if group.items.is_some() {
                let node = graph
                    .nodes
                    .iter_mut()
                    .find(|n| n.id == to.node)
                    .ok_or("Unknown node")?;
                let sockets = node.input_group(&to.port, group.members.len());
                let id = u32::try_from(sockets.next).map_err(|_| "Input ID limit reached")?;
                sockets.members.push(id);
                sockets.next += 1;
                to.port.push_str(&id.to_string());
                return Ok(to);
            }
            let next = match group.members.last() {
                None => 0,
                Some(last) => last[to.port.len()..]
                    .parse::<u32>()
                    .ok()
                    .and_then(|n| n.checked_add(1))
                    .ok_or("Input ID limit reached")?,
            };
            to.port.push_str(&next.to_string());
        }
        Ok(to)
    }

    pub fn open_input(&mut self, group: Endpoint) -> Result<(), String> {
        let mut graph = self.graph.clone();
        let input = self.resolve_input(&mut graph, group.clone())?;
        if input == group {
            return Err("That input group is no longer available.".into());
        }
        if self.live.interfaces()[&group.node].variadic[&group.port]
            .items
            .is_some()
        {
            return self.commit(graph, false);
        }
        let node = graph
            .nodes
            .iter_mut()
            .find(|n| n.id == input.node)
            .ok_or_else(|| format!("Unknown node {}", input.node))?;
        node.pinned_inputs.insert(input.port);
        self.commit(graph, false)
    }

    pub fn remove_input(&mut self, input: &Endpoint) -> Result<(), String> {
        let mut graph = self.graph.clone();
        let node = graph
            .nodes
            .iter_mut()
            .find(|n| n.id == input.node)
            .ok_or_else(|| format!("Unknown node {}", input.node))?;
        let spec = &self.live.interfaces()[&input.node];
        if let Some((prefix, group, index)) = spec.variadic.iter().find_map(|(prefix, group)| {
            group.items.as_ref()?;
            let index = group.members.iter().position(|p| p == &input.port)?;
            Some((prefix, group, index))
        }) {
            if group.members.len() <= group.min {
                return Err(format!("Keep at least {} inputs", group.min));
            }
            node.input_group(prefix, group.members.len())
                .members
                .remove(index);
        } else if !node.pinned_inputs.remove(&input.port) {
            return Err("That pinned input is no longer available.".into());
        }
        graph.connections.retain(|c| &c.to != input);
        self.commit(graph, true)
    }

    pub fn connect(&mut self, mut from: Endpoint, mut to: Endpoint) -> Result<(), String> {
        let mut graph = self.graph.clone();
        to = self.resolve_input(&mut graph, to)?;
        self.make_ports(&mut graph, &mut from, &mut to)?;
        graph.connections.retain(|c| c.to != to);
        let changed = [to.clone()];
        graph.connections.push(Connection { from, to });
        self.commit_change(graph, &changed)
    }

    pub fn rewire(&mut self, original: Connection, to: Endpoint) -> Result<(), String> {
        let mut graph = self.graph.clone();
        let Some(index) = graph.connections.iter().position(|c| *c == original) else {
            return Err("That connection changed while you were moving it.".into());
        };
        let mut to = self.resolve_input(&mut graph, to)?;
        self.make_ports(&mut graph, &mut original.from.clone(), &mut to)?;
        if original.to == to {
            return Ok(());
        }
        if let Some(other) = graph.connections.iter_mut().find(|c| c.to == to) {
            if other.from == original.from {
                return Ok(());
            }
            graph.connections[index].from = std::mem::replace(&mut other.from, original.from);
        } else {
            graph.connections[index].to = to.clone();
            prune_weights(&mut graph, self.live.interfaces());
        }
        self.commit_change(graph, &[original.to, to])
    }

    pub fn disconnect(&mut self, endpoint: &Endpoint, input: bool) -> Result<(), String> {
        let mut graph = self.graph.clone();
        graph.connections.retain(|c| {
            if input {
                &c.to != endpoint
            } else {
                &c.from != endpoint
            }
        });
        self.commit(graph, true)
    }

    pub fn set(&mut self, id: &str, values: Values) -> Result<(), String> {
        let mut graph = self.graph.clone();
        let node = graph
            .nodes
            .iter_mut()
            .find(|n| n.id == id)
            .ok_or_else(|| format!("Unknown node {id}"))?;
        node.config.extend(values);
        self.apply_graph(graph, false, &[id.to_owned()])
            .map_err(describe)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    async fn mix_tracks_alpha_across_connected_color_edits() {
        let mut doc = Document::demo().await.unwrap();
        let next = doc.add("mix").unwrap();
        doc.connect(port("mix-3", "mean"), port(&next, "in"))
            .unwrap();
        let wires = doc.graph.connections.clone();
        for id in ["color-1", "color-2"] {
            doc.set(
                id,
                Values::from([
                    ("alpha".into(), json!(true)),
                    ("opacity".into(), json!(0.5)),
                ]),
            )
            .unwrap();
        }
        let sink = doc.add("compare").unwrap();
        doc.connect(port(&next, "mean.a"), port(&sink, "a"))
            .unwrap();
        doc.set("color-1", Values::from([("alpha".into(), json!(false))]))
            .unwrap();
        refresh(&mut doc);
        assert_eq!(doc.live.results()[&next]["mean.a"], 0.75);
        doc.set("color-2", Values::from([("alpha".into(), json!(false))]))
            .unwrap();
        refresh(&mut doc);
        assert_eq!(doc.graph.connections, wires);
        assert!(!doc.live.interfaces()[&next].outputs.contains_key("mean.a"));
        assert_eq!(
            doc.live.results()[&next]["mean"].as_array().unwrap().len(),
            3
        );
    }

    #[tokio::test]
    async fn an_output_that_goes_away_takes_its_cables_whatever_edit_does_it() {
        let mut engine = gemma::Engine::new().unwrap();
        engine
            .register(
                "pair",
                r#"export default {
                    config: { extra: true },
                    outputs: ({ config }) => ({ a: number(), ...(config.extra && { b: number() }) }),
                    execute: () => ({ a: 1, b: 2 })
                }"#,
            )
            .await
            .unwrap();
        for (kind, source) in [
            (
                "sum",
                "{ inputs: { a: number(), b: number() }, outputs: { sum: number() }, execute: () => ({ sum: 0 }) }",
            ),
            (
                "either",
                "{ inputs: { in: any() },
                outputs: ({ shapes, connected }) => ({ out: number(),
                    ...(connected.includes('in') && shapes.in.fields && { more: number() }) }),
                execute: () => ({ out: 0 }) }",
            ),
            (
                "record",
                "{ outputs: { v: struct({ x: number() }) }, execute: () => ({ v: { x: 1 } }) }",
            ),
        ] {
            engine
                .register(kind, format!("export default {source}"))
                .await
                .unwrap();
        }
        let graph: Graph = serde_json::from_value(json!({
            "nodes": [
                {"id":"pair","kind":"pair"}, {"id":"sum","kind":"sum"},
                {"id":"record","kind":"record"}, {"id":"either","kind":"either"},
            ],
            "connections": [
                {"from":{"node":"pair","port":"a"},"to":{"node":"sum","port":"a"}},
                {"from":{"node":"pair","port":"b"},"to":{"node":"sum","port":"b"}},
                {"from":{"node":"record","port":"v"},"to":{"node":"either","port":"in"}},
            ],
        }))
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
        assert_eq!(wired(&doc, "sum"), ["a>a", "b>b"]);
        doc.set("pair", Values::from([("extra".into(), json!(false))]))
            .unwrap();
        assert_eq!(wired(&doc, "sum"), ["a>a"]);

        doc.connect(port("either", "more"), port("sum", "b"))
            .unwrap();
        assert_eq!(wired(&doc, "sum"), ["a>a", "more>b"]);
        doc.connect(port("pair", "a"), port("either", "in"))
            .unwrap();
        assert_eq!(wired(&doc, "sum"), ["a>a"]);
        let error = doc
            .connect(port("either", "more"), port("sum", "b"))
            .unwrap_err();
        assert!(error.contains("more"), "{error}");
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
            doc.live.interfaces()[&id].variadic["case"].members,
            ["case0", "case1", "case2"]
        );
        doc.set(
            &id,
            Values::from([
                ("choices".into(), json!([null, null, null])),
                ("index".into(), json!("case2")),
            ]),
        )
        .unwrap();
        let kept = doc.add("number").unwrap();
        doc.set(&kept, Values::from([("value".into(), json!(1))]))
            .unwrap();
        doc.connect(port(&kept, "value"), port(&id, "case1"))
            .unwrap();
        let clock = doc.add("clock").unwrap();
        doc.connect(port(&clock, "value"), port(&id, "case2"))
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
        assert!(!doc.live.refresh(std::slice::from_ref(&id)).unwrap());
        assert_eq!(doc.live.results()[&id]["value"], 1);
    }

    #[tokio::test]
    async fn deleting_a_latched_socket_survives_reload_and_a_new_last_row() {
        let mut doc = Document::demo().await.unwrap();
        let id = doc.add("switch").unwrap();
        doc.set(
            &id,
            Values::from([
                ("choices".into(), json!([null, null, null, null])),
                ("index".into(), json!("case3")),
            ]),
        )
        .unwrap();
        for (i, value) in [10, 20, 30, 40].into_iter().enumerate() {
            let number = doc.add("number").unwrap();
            doc.set(&number, Values::from([("value".into(), json!(value))]))
                .unwrap();
            doc.connect(port(&number, "value"), port(&id, &format!("case{i}")))
                .unwrap();
        }
        let add = port(&id, "case");
        doc.remove_input(&port(&id, "case0")).unwrap();
        refresh(&mut doc);
        assert_eq!(doc.live.results()[&id]["value"], 40);
        doc.remove_input(&port(&id, "case3")).unwrap();
        let saved = serde_json::to_string(&doc.graph).unwrap();
        let mut reopened = Document::demo().await.unwrap();
        reopened
            .commit(serde_json::from_str(&saved).unwrap(), false)
            .unwrap();
        reopened.open_input(add).unwrap();
        let spec = &reopened.live.interfaces()[&id];
        assert_eq!(spec.variadic["case"].members, ["case1", "case2", "case4"]);
        assert_eq!(spec.config["index"], "case3");
        refresh(&mut reopened);
        assert_eq!(reopened.live.results()[&id]["value"], 20);
    }

    #[tokio::test]
    async fn cables_follow_a_swap_and_release_their_consumer_on_delete() {
        let mut doc = Document::demo().await.unwrap();
        let window = doc.add("alarm").unwrap();
        let to = port(&window, "time");
        let source = doc.add("clock").unwrap();
        doc.connect(port(&source, "value"), to.clone()).unwrap();
        let replacement = doc.swap(&source, "number").unwrap();
        let wire = doc.graph.connections.iter().find(|c| c.to == to).unwrap();
        assert_eq!(wire.from, port(&replacement, "value"));
        doc.delete(&HashSet::from([replacement])).unwrap();
        assert!(!doc.graph.connections.iter().any(|c| c.to == to));
        assert!(doc.live.refresh(std::slice::from_ref(&window)).unwrap());
        assert_eq!(doc.live.results()[&window]["value"], false);
    }

    #[tokio::test]
    async fn delayed_feedback_survives_compatible_swaps_and_can_be_removed() {
        let mut doc = Document::demo().await.unwrap();
        assert!(
            doc.connect(port("mix-3", "mean"), port("mix-3", "in"))
                .is_err()
        );
        let delay = doc.add("delay").unwrap();
        doc.connect(port("mix-3", "mean"), port(&delay, "value"))
            .unwrap();
        doc.connect(port(&delay, "value"), port("mix-3", "in"))
            .unwrap();
        assert_eq!(
            doc.live.interfaces()["mix-3"].variadic["in"].members.len(),
            3
        );
        let replacement = doc.swap("mix-3", "mix").unwrap();
        let own = doc
            .graph
            .connections
            .iter()
            .find(|c| c.from.node == replacement)
            .unwrap();
        assert_eq!(own.to.node, delay);
        let input = doc
            .graph
            .connections
            .iter()
            .find(|c| c.from.node == delay)
            .unwrap()
            .to
            .clone();
        assert_eq!(input.node, replacement);
        doc.disconnect(&input, true).unwrap();
        assert_eq!(doc.graph.connections.len(), 3);
    }

    #[tokio::test]
    async fn removing_the_last_mix_row_retires_its_weight_and_the_cable_from_its_output() {
        let mut doc = Document::demo().await.unwrap();
        let mix = doc.add("mix").unwrap();
        let consumer = doc.add("hold").unwrap();
        let clock = doc.add("clock").unwrap();
        doc.open_input(port(&mix, "in")).unwrap();
        doc.connect(port(&mix, "mean"), port(&consumer, "value"))
            .unwrap();
        doc.connect(port(&clock, "value"), port(&mix, "weights.in0"))
            .unwrap();
        doc.remove_input(&port(&mix, "in0")).unwrap();
        let involved = |c: &Connection| [&mix, &consumer, &clock].contains(&&c.to.node);
        assert!(!doc.graph.connections.iter().any(involved));
    }

    #[tokio::test]
    async fn removing_a_mix_row_retires_just_its_weight_wire() {
        let mut doc = Document::demo().await.unwrap();
        let number = doc.add("number").unwrap();
        let output = port(&number, "value");
        for name in ["weights.in0", "weights.in1"] {
            doc.connect(output.clone(), port("mix-3", name)).unwrap();
        }
        doc.disconnect(&port("mix-3", "in0"), true).unwrap();
        let spec = &doc.live.interfaces()["mix-3"];
        assert!(!spec.inputs.contains_key("weights.in0"));
        assert!(spec.inputs.contains_key("weights.in1"));
        assert_eq!(doc.graph.connections.len(), 2);
        assert!(
            doc.graph
                .connections
                .iter()
                .any(|wire| wire.to == port("mix-3", "weights.in1"))
        );
    }

    #[tokio::test]
    async fn pinned_rows_outlive_cables_and_keep_their_own_weights() {
        use gemma::PinnedInput::{Connected, Open};
        let mut doc = Document::demo().await.unwrap();
        let add = port("mix-3", "in");
        let pin = port("mix-3", "in2");
        let source = port("color-1", "color");
        doc.open_input(add.clone()).unwrap();
        doc.open_input(add.clone()).unwrap();
        assert_eq!(
            doc.live.interfaces()["mix-3"].variadic["in"].pinned.len(),
            2
        );
        assert_eq!(doc.graph.connections.len(), 2);
        doc.connect(source.clone(), pin.clone()).unwrap();
        doc.set(
            "mix-3",
            Values::from([("weights".into(), json!({"in2": 3}))]),
        )
        .unwrap();
        assert_eq!(
            doc.live.interfaces()["mix-3"].pinned_input("in2"),
            Some(Connected)
        );
        doc.disconnect(&pin, true).unwrap();
        let spec = &doc.live.interfaces()["mix-3"];
        assert_eq!(spec.pinned_input("in2"), Some(Open));
        assert_eq!(spec.config["weights"]["in2"], 3);

        doc.connect(source.clone(), pin.clone()).unwrap();
        let branch = doc.graph.connections.last().unwrap().clone();
        doc.rewire(branch, add).unwrap();
        assert_eq!(
            doc.live.interfaces()["mix-3"].variadic["in"].members,
            ["in0", "in1", "in2", "in3", "in4"]
        );
        doc.disconnect(&source, false).unwrap();
        let group = &doc.live.interfaces()["mix-3"].variadic["in"];
        assert_eq!(group.members, ["in1", "in2", "in3"]);
        assert_eq!(group.pinned.len(), 2);

        doc.connect(source, pin.clone()).unwrap();
        doc.remove_input(&pin).unwrap();
        assert!(doc.graph.connections.iter().all(|wire| wire.to != pin));
        let spec = &doc.live.interfaces()["mix-3"];
        assert_eq!(spec.variadic["in"].members, ["in1", "in3"]);
        assert_eq!(spec.variadic["in"].pinned.len(), 1);
        assert_eq!(spec.config["weights"], json!({}));
        doc.remove_input(&port("mix-3", "in3")).unwrap();
        assert!(
            doc.live.interfaces()["mix-3"].variadic["in"]
                .pinned
                .is_empty()
        );
    }

    #[tokio::test]
    async fn removing_a_middle_wire_keeps_the_other_weights_with_their_sources() {
        let mut doc = Document::demo().await.unwrap();
        let black = doc.add("color").unwrap();
        doc.connect(port(&black, "color"), port("mix-3", "in"))
            .unwrap();
        doc.set(
            "mix-3",
            Values::from([("weights".into(), json!({"in0":1,"in1":99,"in2":3}))]),
        )
        .unwrap();
        doc.disconnect(&port("mix-3", "in1"), true).unwrap();
        let spec = &doc.live.interfaces()["mix-3"];
        assert_eq!(spec.variadic["in"].members, ["in0", "in2"]);
        assert_eq!(spec.config["weights"], json!({"in0":1, "in2":3}));
        refresh(&mut doc);
        assert_eq!(
            doc.live.results()["mix-3"]["mean"],
            json!([0.25, 0.0875, 0.0625])
        );

        doc.connect(port("color-2", "color"), port("mix-3", "in"))
            .unwrap();
        assert_eq!(
            doc.live.interfaces()["mix-3"].variadic["in"].members,
            ["in0", "in2", "in3"]
        );
        doc.delete(&HashSet::from([black])).unwrap();
        assert_eq!(
            doc.live.interfaces()["mix-3"].config["weights"],
            json!({"in0":1})
        );
    }

    #[tokio::test]
    async fn rejected_drops_leave_no_slots_and_wired_nulls_keep_their_slot() {
        let mut doc = Document::demo().await.unwrap();
        let vector = doc.add("vector").unwrap();
        let empty_mix = doc.add("mix").unwrap();
        let ghost = port("mix-3", "in");
        let before = doc.graph.connections.clone();
        for output in [port(&vector, "value"), port("mix-3", "missing")] {
            assert!(doc.connect(output, ghost.clone()).is_err());
            assert_eq!(doc.graph.connections, before);
            assert_eq!(
                doc.live.interfaces()["mix-3"].variadic["in"].members.len(),
                2
            );
        }
        doc.open_input(port(&empty_mix, "in")).unwrap();
        doc.connect(port(&empty_mix, "mean"), ghost).unwrap();
        let frame = doc.live.render(&["mix-3".into()]).unwrap();
        assert_eq!(frame.displays["mix-3"]["active"], json!(["in0", "in1"]));
        assert_eq!(
            doc.live.interfaces()["mix-3"].variadic["in"].members,
            ["in0", "in1", "in2"]
        );
        doc.connect(port("color-1", "color"), port(&empty_mix, "in"))
            .unwrap();
        let frame = doc.live.render(&["mix-3".into()]).unwrap();
        assert_eq!(
            frame.displays["mix-3"]["active"],
            json!(["in0", "in1", "in2"])
        );
    }

    #[tokio::test]
    async fn typed_ports_survive_rejected_rewiring_in_the_editor() {
        let mut doc = Document::demo().await.unwrap();
        doc.live
            .register("media", include_str!("../../tests/fixtures/media.js"))
            .await
            .unwrap();
        doc.live
            .register(
                "inspect",
                r#"
            const N = dimension();
            export default {
                inputs: () => ({
                    image: texture({width:N}),
                    sound: audio({channels:N}),
                    points: mesh({position:vector(3)}),
                    samples: vector(N)
                }),
                outputs: () => ({out:vector(N)}),
                execute: ({ inputs: {image} }) => ({out:image ? Array(image.texture.width).fill(1) : null})
            }
        "#,
            )
            .await
            .unwrap();
        let source = doc.add("media").unwrap();
        let target = doc.add("inspect").unwrap();
        assert!(shape_label(&doc.live.interfaces()[&target].inputs["samples"]).starts_with("vecN"));
        for name in ["image", "sound", "points"] {
            doc.connect(port(&source, name), port(&target, name))
                .unwrap();
        }
        let wires = doc.graph.connections.clone();
        assert!(
            doc.connect(port("color-1", "color"), port(&target, "samples"))
                .is_err()
        );
        assert!(
            doc.connect(port(&source, "sound"), port(&target, "image"))
                .is_err()
        );
        assert_eq!(doc.graph.connections, wires);
        assert_eq!(
            shape_label(&doc.live.interfaces()[&target].outputs["out"]),
            "vec2"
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
    async fn swapping_a_source_resets_settings_and_keeps_only_compatible_branches() {
        let mut doc = Document::demo().await.unwrap();
        let repeat = doc.add("repeat").unwrap();
        doc.connect(port("color-1", "color"), port(&repeat, "samples"))
            .unwrap();
        let vector = doc.swap("color-1", "vector").unwrap();
        assert_eq!(doc.graph.connections.len(), 2);
        assert_eq!(
            doc.graph
                .connections
                .iter()
                .filter(|wire| wire.from == port(&vector, "value"))
                .count(),
            1
        );
        assert!(!doc.live.interfaces().contains_key("color-1"));
        assert!(doc.live.interfaces()[&vector].config.is_empty());
        let color = doc.swap(&vector, "color").unwrap();
        assert_eq!(doc.graph.connections.len(), 2);
        assert!(
            doc.graph
                .connections
                .iter()
                .any(|wire| wire.from == port(&color, "color")
                    && wire.to == port(&repeat, "samples"))
        );
        refresh(&mut doc);
        assert_eq!(
            doc.live.results()[&repeat]["repeated"],
            json!([0, 0, 0, 0, 0, 0])
        );
        assert_eq!(
            doc.live.results()["mix-3"]["mean"],
            doc.live.results()["color-2"]["color"]
        );
    }

    #[tokio::test]
    async fn swapping_a_transform_resolves_the_new_output_using_matched_inputs() {
        let mut doc = Document::demo().await.unwrap();
        let downstream = doc.add("mix").unwrap();
        let first = doc.add("repeat").unwrap();
        doc.set(&first, Values::from([("copies".into(), json!(1))]))
            .unwrap();
        doc.connect(port("mix-3", "mean"), port(&first, "samples"))
            .unwrap();
        doc.connect(port(&first, "repeated"), port(&downstream, "in0"))
            .unwrap();
        let new = doc.swap("mix-3", "repeat").unwrap();
        assert_eq!(doc.graph.connections.len(), 2);
        assert!(
            doc.graph
                .connections
                .iter()
                .any(|wire| wire.from == port("color-1", "color")
                    && wire.to == port(&new, "samples"))
        );
        assert!(
            doc.graph
                .connections
                .iter()
                .any(|wire| wire.from == port(&new, "repeated")
                    && wire.to == port(&first, "samples"))
        );
        assert_eq!(
            shape_label(&doc.live.interfaces()[&new].outputs["repeated"]),
            "vec6"
        );
        assert_eq!(
            shape_label(&doc.live.interfaces()[&first].outputs["repeated"]),
            "vec6"
        );
    }

    #[tokio::test]
    async fn a_swap_gives_a_node_that_lists_its_inputs_a_row_for_each_cable() {
        let mut doc = Document::demo().await.unwrap();
        for id in ["color-1", "color-2"] {
            let to = port("mix-3", "in");
            doc.connect(port(id, "color"), to).unwrap();
        }
        let new = doc.swap("mix-3", "switch").unwrap();
        let cables = doc.graph.connections.iter();
        let rows: Vec<_> = cables.map(|c| c.to.port.as_str()).collect();
        assert_eq!(rows, ["case0", "case1", "case2", "case3"]);
        assert_eq!(doc.live.interfaces()[&new].variadic["case"].members, rows);
        assert_eq!(doc.note, None);
    }

    #[tokio::test]
    async fn failed_swap_does_not_change_the_graph_or_consume_an_id() {
        let mut doc = Document::demo().await.unwrap();
        let before = serde_json::to_value(&doc.graph).unwrap();
        assert!(doc.swap("mix-3", "missing").is_err());
        assert_eq!(serde_json::to_value(&doc.graph).unwrap(), before);
        refresh(&mut doc);
        assert!(doc.live.results()["mix-3"]["mean"].is_array());
        assert_eq!(doc.add("color").unwrap(), "color-4");
    }

    #[tokio::test]
    async fn an_input_disconnects_one_branch_and_an_output_disconnects_all_its_branches() {
        let mut doc = Document::demo().await.unwrap();
        let output = port("color-1", "color");
        let input = port("mix-3", "in1");
        doc.connect(output.clone(), input.clone()).unwrap();
        assert_eq!(doc.graph.connections.len(), 2);
        assert!(doc.graph.connections.iter().all(|c| c.from == output));

        doc.disconnect(&input, true).unwrap();
        assert_eq!(doc.graph.connections.len(), 1);
        assert_eq!(doc.graph.connections[0].to, port("mix-3", "in0"));

        doc.connect(output.clone(), input).unwrap();
        doc.disconnect(&output, false).unwrap();
        assert!(doc.graph.connections.is_empty());
    }

    #[tokio::test]
    async fn moving_a_branch_keeps_its_siblings_and_prunes_only_the_vacated_weight() {
        let mut doc = Document::demo().await.unwrap();
        let repeat = doc.add("repeat").unwrap();
        let original = doc.graph.connections[0].clone();
        doc.connect(original.from.clone(), port("mix-3", "in"))
            .unwrap();
        doc.set(
            "mix-3",
            Values::from([("weights".into(), json!({"in0":2,"in1":3,"in2":4}))]),
        )
        .unwrap();

        let empty = port(&repeat, "samples");
        doc.rewire(original.clone(), empty.clone()).unwrap();
        assert_eq!(doc.graph.connections.len(), 3);
        assert_eq!(
            doc.live.interfaces()["mix-3"].config["weights"],
            json!({"in1":3,"in2":4})
        );
        assert!(
            doc.graph
                .connections
                .iter()
                .any(|w| w.from == original.from && w.to == port("mix-3", "in2"))
        );
        let moved = doc
            .graph
            .connections
            .iter()
            .find(|w| w.to == empty)
            .unwrap()
            .clone();
        assert_eq!(moved.from, original.from);
        assert!(doc.rewire(original, port("mix-3", "in1")).is_err());
        doc.rewire(moved, port("mix-3", "in")).unwrap();
        assert_eq!(
            doc.live.interfaces()["mix-3"].variadic["in"].members,
            ["in1", "in2", "in3"]
        );
        assert!(!doc.graph.connections.iter().any(|w| w.to == empty));
    }

    #[tokio::test]
    async fn swapping_inputs_exchanges_sources_and_keeps_row_weights() {
        let mut doc = Document::demo().await.unwrap();
        doc.set(
            "mix-3",
            Values::from([("weights".into(), json!({"in0":3,"in1":1}))]),
        )
        .unwrap();
        let a = doc.graph.connections[0].clone();
        let b = doc.graph.connections[1].clone();
        doc.rewire(a.clone(), b.to.clone()).unwrap();
        assert_eq!(doc.graph.connections.len(), 2);
        assert!(doc.graph.connections.contains(&Connection {
            from: b.from,
            to: a.to
        }));
        assert!(doc.graph.connections.contains(&Connection {
            from: a.from,
            to: b.to
        }));
        assert_eq!(
            doc.live.interfaces()["mix-3"].config["weights"],
            json!({"in0":3,"in1":1})
        );
        refresh(&mut doc);
        let result = &doc.live.results()["mix-3"]["mean"];
        assert!((result[0].as_f64().unwrap() - 0.4).abs() < 1e-6);
    }

    #[tokio::test]
    async fn a_swap_checks_the_type_and_delay_on_the_return_leg() {
        let mut doc = Document::demo().await.unwrap();
        let repeat = doc.add("repeat").unwrap();
        let vector = doc.add("vector").unwrap();
        let target = port(&repeat, "samples");
        let original = doc.graph.connections[0].clone();
        doc.connect(port(&vector, "value"), target.clone()).unwrap();
        refresh(&mut doc);
        let before = serde_json::to_value(&doc.graph).unwrap();
        let color = doc.live.results()["mix-3"]["mean"].clone();
        assert!(doc.rewire(original.clone(), target.clone()).is_err());
        assert_eq!(serde_json::to_value(&doc.graph).unwrap(), before);
        assert_eq!(doc.live.results()["mix-3"]["mean"], color);
        doc.connect(port("mix-3", "mean"), target.clone()).unwrap();
        let before = doc.graph.clone();
        assert!(
            doc.rewire(original.clone(), target.clone())
                .unwrap_err()
                .contains("positive Delay")
        );
        assert_eq!(doc.graph, before);
        let delay = doc.add("delay").unwrap();
        doc.connect(port("mix-3", "mean"), port(&delay, "value"))
            .unwrap();
        doc.connect(port(&delay, "value"), target.clone()).unwrap();
        doc.rewire(original, target).unwrap();
        assert!(
            doc.graph
                .connections
                .iter()
                .any(|c| c.from.node == delay && c.to.node == "mix-3")
        );
    }

    #[tokio::test]
    async fn failed_rewire_preserves_existing_links_and_previews() {
        let mut doc = Document::demo().await.unwrap();
        let repeat = doc.add("repeat").unwrap();
        doc.connect(port("color-1", "color"), port(&repeat, "samples"))
            .unwrap();
        refresh(&mut doc);
        assert_eq!(
            doc.live.results()[&repeat]["repeated"]
                .as_array()
                .unwrap()
                .len(),
            6
        );
        let before = serde_json::to_value(&doc.graph).unwrap();
        let input = port("mix-3", "in1");
        let bad = doc
            .connect(port(&repeat, "repeated"), input.clone())
            .unwrap_err();
        assert!(bad.contains("vec6") && bad.contains("vec3"), "{bad}");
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
            doc.live.results()["mix-3"]["mean"],
            doc.live.results()["color-1"]["color"]
        );
    }

    #[tokio::test]
    async fn losing_the_last_mix_input_removes_only_dependent_branches() {
        let mut doc = Document::demo().await.unwrap();
        let mid = doc.add("mix").unwrap();
        let end = doc.add("mix").unwrap();
        doc.open_input(port(&end, "in")).unwrap();
        doc.connect(port("mix-3", "mean"), port(&mid, "in"))
            .unwrap();
        doc.connect(port(&mid, "mean"), port(&end, "in0")).unwrap();
        doc.connect(port("mix-3", "mean"), port(&end, "in"))
            .unwrap();
        doc.disconnect(&port("mix-3", "in1"), true).unwrap();
        assert_eq!(doc.graph.connections.len(), 4);

        let last = doc.graph.connections[0].clone();
        doc.rewire(last, port(&end, "in")).unwrap();
        assert!(doc.live.interfaces()["mix-3"].outputs.is_empty());
        assert!(doc.live.interfaces()[&mid].outputs.is_empty());
        assert_eq!(
            doc.live.interfaces()[&end].variadic["in"].members,
            ["in0", "in2"]
        );
        assert_eq!(doc.graph.connections.len(), 1);
        assert_eq!(doc.graph.connections[0].to, port(&end, "in2"));

        doc.connect(port(&end, "mean"), port(&mid, "in")).unwrap();
        doc.disconnect(&port(&end, "in2"), true).unwrap();
        assert_eq!(doc.graph.connections.len(), 1);
        doc.remove_input(&port(&end, "in0")).unwrap();
        assert!(doc.graph.connections.is_empty());
        assert!(doc.live.interfaces()[&end].outputs.is_empty());
        assert!(doc.live.interfaces()[&mid].outputs.is_empty());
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
        assert!(doc.live.interfaces()[&mix].inputs.is_empty());
        refresh(&mut doc);
        assert!(doc.live.results().contains_key(&color));
        assert!(doc.live.results()[&mix].is_empty());
        doc.connect(port(&color, "color"), port(&mix, "in"))
            .unwrap();
        refresh(&mut doc);
        assert_eq!(doc.live.results()[&mix]["mean"], json!([0, 0, 0]));
        doc.disconnect(&port(&mix, "in0"), true).unwrap();
        refresh(&mut doc);
        assert!(doc.live.results()[&mix].is_empty());
        assert!(doc.live.results().contains_key(&color));
        assert!(doc.graph.connections.is_empty());
        assert_eq!(doc.graph.nodes.len(), 2);
    }

    #[tokio::test]
    async fn hold_keeps_a_typed_consumer_after_unplug_capture_and_reload() {
        let mut doc = Document::demo().await.unwrap();
        let source = doc.add("boolean").unwrap();
        let button = doc.add("button").unwrap();
        let hold = doc.add("hold").unwrap();
        let counter = doc.add("counter").unwrap();
        let input = port(&hold, "value");
        let count = port(&counter, "count");
        let ids = [hold.clone(), counter.clone()];
        doc.connect(port(&source, "value"), input.clone()).unwrap();
        doc.connect(port(&button, "value"), port(&hold, "enabled"))
            .unwrap();
        doc.connect(input.clone(), count.clone()).unwrap();
        doc.set(&button, Values::from([("pressed".into(), json!(true))]))
            .unwrap();
        doc.live.refresh(&ids).unwrap();
        assert_eq!(doc.live.results()[&hold]["value"], false);
        doc.disconnect(&input, true).unwrap();
        for pressed in [false, true, false] {
            doc.set(&button, Values::from([("pressed".into(), json!(pressed))]))
                .unwrap();
            doc.live.refresh(&ids).unwrap();
            assert_eq!(
                doc.live.interfaces()[&hold].outputs["value"],
                Shape::Boolean
            );
            assert!(doc.graph.connections.iter().any(|c| c.to == count));
        }
        assert!(doc.live.results()[&hold]["value"].is_null());
        let saved = serde_json::to_value(&doc.graph).unwrap();
        let mut reopened = Document::demo().await.unwrap();
        reopened
            .commit(serde_json::from_value(saved).unwrap(), false)
            .unwrap();
        assert_eq!(
            reopened.live.interfaces()[&hold].outputs["value"],
            Shape::Boolean
        );
        assert!(reopened.graph.connections.iter().any(|c| c.to == count));
        let number = reopened.add("number").unwrap();
        let before = reopened.graph.clone();
        let rejected = reopened.connect(port(&number, "value"), input.clone());
        assert!(rejected.is_err());
        assert_eq!(reopened.graph, before);
        reopened.disconnect(&count, true).unwrap();
        reopened.connect(port(&number, "value"), input).unwrap();
        assert_eq!(
            reopened.live.interfaces()[&hold].outputs["value"],
            Shape::Number
        );
        assert!(reopened.graph.retained_types.is_empty());
    }

    #[tokio::test]
    async fn removing_a_source_rechecks_downstream_shapes() {
        let mut doc = Document::demo().await.unwrap();
        let repeat = doc.add("repeat").unwrap();
        doc.set(&repeat, Values::from([("copies".into(), json!(1))]))
            .unwrap();
        doc.connect(port("color-1", "color"), port(&repeat, "samples"))
            .unwrap();
        doc.connect(port(&repeat, "repeated"), port("mix-3", "in0"))
            .unwrap();
        doc.delete(&HashSet::from(["color-1".into()])).unwrap();
        assert_eq!(doc.graph.connections.len(), 1);
        assert_eq!(doc.graph.connections[0].from, port("color-2", "color"));
        let output = &doc.live.interfaces()[&repeat].outputs["repeated"];
        assert_eq!(json!(output), json!({"length":"*", "items":"number"}));
    }
}
