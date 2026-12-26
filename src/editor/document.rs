#[cfg(test)]
use gemma::words;
use gemma::{
    Connection, Endpoint, Error, Graph, GraphError, Interface, Interfaces, LiveGraph, Lost, Node,
    Ports, Prepared, Shape, Values,
};
use serde_json::Value;
#[cfg(test)]
use serde_json::json;
use std::{
    cell::LazyCell,
    collections::{BTreeMap, HashMap, HashSet},
    sync::Arc,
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
pub use fit::Loose;
pub use groups::{LONGEST_NAME, NEW_PORT, TOO_FEW, dissolve};
pub use refusal::{Misplaced, Refusal};
pub use variants::{Batch, Brought};

pub const NODE_GONE: &str = "That node is gone.";
const GROUP_GONE: &str = "That group is gone.";

pub struct Document {
    pub live: LiveGraph,
    pub graph: Graph,
    pub(super) next_id: usize,
    pub(super) brought: Vec<Brought>,
    pub(super) loose: Loose,
    pub(super) note: Option<Note>,
    pub(super) looked: bool,
    pub(super) levelled: Vec<Endpoint>,
    pub(super) windows: Windows,
    pub(super) held: Vec<String>,
    pub(super) popup: Option<Target>,
    pub(super) faces: Arc<Value>,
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
    let given = source.meant(output, source.outputs.get(output)?, wanted);
    wanted.takes(&given).then(|| wanted.rewrites(&given))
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

fn heir<'a>(old: &'a Interface, new: &'a Interface, port: &str) -> Option<&'a String> {
    let own = |spec: &'a Interface| spec.inputs.keys().filter(|port| !spec.lacks(port));
    let (old, new): (Vec<_>, Vec<_>) = (own(old).collect(), own(new).collect());
    let place = old.iter().position(|name| *name == port)?;
    let stays = |name: &&String| new.contains(name);
    let before = old[..place].iter().rposition(stays);
    let start = before.map_or(0, |at| at + 1);
    let gone = old[start..].iter().take_while(|name| !stays(name)).count();
    let from = before.and_then(|at| new.iter().position(|name| *name == old[at]));
    let come = new[from.map_or(0, |at| at + 1)..].iter();
    let come: Vec<_> = come.take_while(|name| !old.contains(name)).collect();
    (gone == come.len()).then(|| *come[place - start])
}

fn remember(graph: &mut Graph, specs: &Interfaces) {
    let late = graph.late();
    for wire in &mut graph.connections {
        wire.late = late.contains(&wire.to);
        let name = |input, end: &Endpoint| {
            let spec = specs.get(&end.node);
            let spec = spec.filter(|spec| spec.lost(input, &end.port))?;
            spec.told(input, &end.port).map(str::to_owned)
        };
        wire.lost = Lost {
            from: name(false, &wire.from),
            to: name(true, &wire.to),
        };
    }
}

fn carry(wires: &mut Vec<Connection>, index: usize, to: &Endpoint) -> bool {
    let moved = wires.remove(index);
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
            next_id: 1,
            brought: vec![],
            loose: Loose::default(),
            note: None,
            looked: false,
            levelled: vec![],
            windows: Windows::default(),
            held: vec![],
            popup: None,
            faces: Arc::default(),
        }
    }

    pub fn tend_windows(&self) {
        self.windows.tend(&self.monitors());
    }

    pub fn monitors(&self) -> BTreeMap<&str, &str> {
        let nodes = self.graph.nodes.iter().filter_map(|node| {
            let kind = self.live.metadata(&node.kind)?;
            let monitor = node.config.get(kind.window.as_ref()?);
            let monitor = monitor.and_then(|monitor| monitor.as_str());
            Some((&*node.id, monitor.unwrap_or_default()))
        });
        nodes.collect()
    }

    #[cfg(test)]
    pub async fn demo() -> Result<Self, Box<dyn std::error::Error>> {
        let mut engine =
            gemma::Engine::for_editor(include_str!("../prelude.ts"), super::catalog::BUDGET)?;
        for (kind, source) in super::samples::NODES {
            engine.register_at(kind, source, None)?;
        }
        let graph = super::workspace::Workspace::bare().graph;
        let mut doc = Self::new(engine.live(&graph)?);
        doc.next_id = graph.nodes.len() + 1;
        doc.graph = graph;
        Ok(doc)
    }

    pub(super) fn commit(&mut self, candidate: Graph) -> Result<(), Refusal> {
        self.commit_with(candidate, &[], &[])
    }

    fn commit_wires(&mut self, candidate: Graph, ends: &[Endpoint]) -> Result<(), Refusal> {
        let reached = ends.iter().flat_map(|to| candidate.reached(to));
        let reached: Vec<_> = reached.map(str::to_owned).collect();
        self.commit_with(candidate, &reached, ends)
    }

    fn commit_with(
        &mut self,
        mut candidate: Graph,
        changed: &[String],
        ends: &[Endpoint],
    ) -> Result<(), Refusal> {
        let result = self.apply_graph(&mut candidate, changed, ends);
        result.map_err(|error| self.refuse(error, &candidate))
    }

    fn apply_graph(
        &mut self,
        candidate: &mut Graph,
        changed: &[String],
        ends: &[Endpoint],
    ) -> Result<(), Error> {
        let mut next = self.live.prepare(candidate)?;
        if self.follow_names(candidate, changed, next.interfaces()) {
            next = self.live.prepare(candidate)?;
        }
        let mut levelled = vec![];
        if let Some((graph, prepared, ends)) = self.level(candidate, next.interfaces()) {
            (*candidate, next, levelled) = (graph, prepared, ends);
            let ids: Vec<_> = levelled.iter().map(|end| end.node.clone()).collect();
            if self.follow_names(candidate, &ids, next.interfaces()) {
                next = self.live.prepare(candidate)?;
            }
        }
        if let Some(error) = self.unfit(candidate, ends, next.interfaces()) {
            return Err(error.into());
        }
        remember(candidate, next.interfaces());
        for node in &mut candidate.nodes {
            let kind = self.live.name(&node.kind).unwrap_or(&node.kind);
            let spec = next.interfaces().get(&node.id);
            let given = spec.map_or(kind, |spec| spec.title(kind));
            node.name.take_if(|name| name.is_empty() || name == given);
        }
        self.live.install(next)?;
        self.loose.keep(candidate);
        self.graph = std::mem::take(candidate);
        self.levelled = levelled;
        Ok(())
    }

    fn level(
        &mut self,
        candidate: &Graph,
        next: &Interfaces,
    ) -> Option<(Graph, Prepared, Vec<Endpoint>)> {
        fn value<'a>(specs: &'a Interfaces, end: &Endpoint) -> Option<&'a Value> {
            specs.get(&end.node)?.config.get(&end.port)
        }
        let old = self.live.interfaces();
        let before = LazyCell::new(|| self.graph.open_inputs());
        let mut behind = vec![];
        for ends in candidate.open_inputs() {
            let ends = ends.into_iter();
            let ends: Vec<_> = ends
                .filter_map(|end| Some((end, value(next, end)?)))
                .collect();
            if ends.windows(2).all(|pair| pair[0].1 == pair[1].1) {
                continue;
            }
            let turned = |end, new| value(old, end).is_some_and(|old| old != new);
            let together = |old: &Vec<_>| ends.iter().all(|(end, _)| old.contains(end));
            let giver = ends.iter().find(|(end, new)| turned(end, *new));
            let giver = giver.or_else(|| ends.first().filter(|_| !before.iter().any(together)));
            let Some((_, given)) = giver else { continue };
            let others = ends.iter().filter(|(_, value)| value != given);
            behind.extend(others.map(|(end, _)| ((*end).clone(), (*given).clone())));
        }
        if behind.is_empty() {
            return None;
        }
        let mut graph = candidate.clone();
        let mut levelled = vec![];
        for (end, value) in behind {
            let mut nodes = graph.nodes.iter_mut();
            let node = nodes.find(|node| node.id == end.node)?;
            let mut config = node.config.clone();
            config.insert(end.port.clone(), value);
            let misfits = self.live.misfits(&node.kind, &config).ok()?;
            if !misfits.contains(&end.port) {
                node.config = config;
                levelled.push(end);
            }
        }
        let next = self.live.prepare(&graph).ok()?;
        Some((graph, next, levelled))
    }

    fn follow_names(&self, candidate: &mut Graph, changed: &[String], next: &Interfaces) -> bool {
        let mut moves = HashMap::new();
        for id in changed {
            let old = self.live.interfaces().get(id);
            let Some((old, new)) = old.zip(next.get(id)) else {
                continue;
            };
            for port in new.lacking().filter(|port| !old.lacks(port)) {
                if let Some(heir) = heir(old, new, port) {
                    moves.insert((&**id, &**port), heir);
                }
            }
        }
        for wire in &mut candidate.connections {
            if let Some(heir) = moves.get(&(&*wire.to.node, &*wire.to.port)) {
                wire.to.port.clone_from(heir);
            }
        }
        !moves.is_empty()
    }

    fn unfit(&self, candidate: &Graph, ends: &[Endpoint], next: &Interfaces) -> Option<GraphError> {
        let wires = candidate.connections.iter();
        let wires: Vec<_> = wires.filter(|wire| ends.contains(&wire.to)).collect();
        let gone = wires.iter().find(|wire| {
            let spec = next.get(&wire.from.node);
            spec.is_some_and(|spec| spec.gone.contains(&wire.from.port))
        });
        if let Some(wire) = gone {
            return Some(GraphError::UnknownOutput(wire.from.clone()));
        }
        let reached: HashSet<_> = wires
            .iter()
            .flat_map(|wire| candidate.reached(&wire.to))
            .collect();
        let mut found = None;
        for (id, spec) in next.iter().filter(|_| !wires.is_empty()) {
            let old = self.live.interfaces().get(id);
            for (port, error) in &spec.misfits {
                let own = ends.iter().any(|end| end.node == *id && end.port == *port);
                let old = old.and_then(|old| old.misfits.get(port));
                let fresh = old.is_none_or(|old| old.giver() != error.giver());
                if own {
                    return Some(error.clone());
                }
                if fresh && (error.is_loop() || reached.contains(&**id)) {
                    found.get_or_insert(error);
                }
            }
        }
        found.cloned()
    }

    pub fn add(&mut self, kind: &str) -> Result<String, Refusal> {
        self.add_to(None, kind)
    }

    pub fn add_to(&mut self, group: Option<&str>, kind: &str) -> Result<String, Refusal> {
        let id = format!("{kind}-{}", self.next_id);
        let mut graph = self.graph.clone();
        graph.nodes.push(Node {
            id: id.clone(),
            kind: kind.into(),
            name: None,
            config: Default::default(),
            pinned_inputs: Default::default(),
            input_groups: Default::default(),
        });
        if let Some(home) = group {
            let home = graph.groups.iter_mut().find(|group| group.id == home);
            home.ok_or(GROUP_GONE)?.members.push(id.clone());
        }
        self.commit(graph)?;
        self.next_id += 1;
        Ok(id)
    }

    pub fn swap(&mut self, id: &str, kind: &str) -> Result<String, Refusal> {
        let mut candidate = self.graph.clone();
        let node = candidate
            .nodes
            .iter_mut()
            .find(|node| node.id == id)
            .ok_or(NODE_GONE)?;
        let new_id = format!("{kind}-{}", self.next_id);
        *node = Node {
            id: new_id.clone(),
            kind: kind.into(),
            name: None,
            config: Default::default(),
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
        let defaults = self.live.preview_node(node, Default::default());
        let mut defaults = defaults.map_err(|error| self.failure(error))?;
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
            let first = if group.stays { group.members.len() } else { 0 };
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
                    *name == c.to.port || !defaults.unused.contains(name)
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
            if group.stays
                && let Some(last) = taken.filter_map(row).max()
                && last >= first as u32
            {
                let rows = node.input_group(prefix, &group.members);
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
        let replacement = self.live.preview_node(node, sources);
        let replacement = replacement.map_err(|error| self.failure(error))?;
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
        self.note = fit::left_out(0, cables - self.graph.connections.len()).map(Note::from);
        self.next_id += 1;
        Ok(new_id)
    }

    pub fn wear(&mut self, id: &str, kind: &str) -> Result<(), Refusal> {
        let mut graph = self.graph.clone();
        let mut nodes = graph.nodes.iter_mut();
        nodes.find(|node| node.id == id).ok_or(NODE_GONE)?.kind = kind.into();
        self.recode(&graph)
            .map_err(|error| self.refuse(error, &graph))
    }

    pub fn delete(&mut self, ids: &HashSet<String>) -> Result<(), Refusal> {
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
        for channel in &mut graph.channels {
            channel.sender.take_if(|sender| ends.contains(sender));
        }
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
            .and_then(|spec| spec.variadic.get(&to.port))
        {
            if group.stays {
                let node = graph
                    .nodes
                    .iter_mut()
                    .find(|n| n.id == to.node)
                    .ok_or("Unknown node")?;
                let sockets = node.input_group(&to.port, &group.members);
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

    pub fn open_input(&mut self, group: Endpoint) -> Result<(), Refusal> {
        let mut graph = self.graph.clone();
        let input = self.resolve_input(&mut graph, group.clone())?;
        if input == group {
            return Err("That input group is no longer available.".into());
        }
        if self.live.interfaces()[&group.node].variadic[&group.port].stays {
            return self.commit(graph);
        }
        let node = graph
            .nodes
            .iter_mut()
            .find(|n| n.id == input.node)
            .ok_or(NODE_GONE)?;
        node.pinned_inputs.insert(input.port);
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
        if let Some((prefix, group, index)) = spec.variadic.iter().find_map(|(prefix, group)| {
            group.stays.then_some(())?;
            let index = group.members.iter().position(|p| p == &input.port)?;
            Some((prefix, group, index))
        }) {
            if group.members.len() <= group.min {
                return Err(format!("Keep at least {} inputs.", group.min).into());
            }
            let rows = node.input_group(prefix, &group.members);
            rows.members.remove(index);
            node.config.shift_remove(&input.port);
        } else if !node.pinned_inputs.remove(&input.port) {
            return Err("That pinned input is no longer available.".into());
        }
        graph.connections.retain(|c| &c.to != input);
        self.commit(graph)
    }

    pub fn connect(&mut self, mut from: Endpoint, mut to: Endpoint) -> Result<(), Refusal> {
        let mut graph = self.graph.clone();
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
        let mut to = self.resolve_input(&mut graph, to)?;
        self.make_ports(&mut graph, &mut original.from.clone(), &mut to)?;
        if original.to == to {
            return Ok(());
        }
        if !carry(&mut graph.connections, index, &to) {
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

    pub fn set(&mut self, id: &str, values: Values) -> Result<(), Refusal> {
        let nodes = self.graph.nodes.iter();
        let at = nodes.clone().position(|n| n.id == id).ok_or(NODE_GONE)?;
        let looked = self.live.look(&self.graph.nodes[at], &values);
        if looked.map_err(|error| self.failure(error))? {
            self.graph.nodes[at].config.extend(values);
            self.looked = true;
            return Ok(());
        }
        let mut graph = self.graph.clone();
        graph.nodes[at].config.extend(values);
        self.commit_with(graph, &[id.to_owned()], &[])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::WireSource;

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
                "{ inputs: { width: input(number(), 100), place: input(vector(2), [3, 4]) }, execute: () => ({}) }",
            ),
            (
                "knob",
                "{ config: { value: 0 }, outputs: { value: number() }, execute: ({ config }) => config }",
            ),
            (
                "pair",
                "{ inputs: { in: variadic(number(), 0, '', { min: 2 }) }, outputs: { out: vector(2) }, execute: ({ inputs }) => ({ out: inputs.in }) }",
            ),
            (
                "half",
                "{ config: { width: 0 }, outputs: { out: number() }, execute: ({ config }) => ({ out: config.width / 2 }), settingsFor: ({ value }) => ({ width: 2 * value }) }",
            ),
            (
                "times",
                "{ inputs: { width: input(number(), 1) }, outputs: { out: number() }, execute: ({ inputs }) => ({ out: 2 * inputs.width }) }",
            ),
            (
                "small",
                "{ outputs: { out: number() }, execute: () => ({ out: 1 }), settingsFor() { throw 'Too large'; } }",
            ),
        ] {
            engine
                .register(kind, format!("export default {source}"))
                .await
                .unwrap();
        }
        let nodes = ["box", "knob", "pair", "half", "times", "small"]
            .map(|kind| json!({"id": kind, "kind": kind}));
        let graph: Graph = serde_json::from_value(json!({"nodes": nodes})).unwrap();
        let mut doc = Document::new(engine.live(&graph).unwrap());
        doc.graph = graph;
        for (card, input, config) in [
            ("knob", "width", json!({"value": 100})),
            ("half", "width", json!({"width": 200})),
            ("times", "width", json!({})),
            ("pair", "place", json!({"in0": 3, "in1": 4})),
        ] {
            let wire = WireSource::EmptyInput(port("box", input));
            let wire = doc.plug(&wire, card, &[]).unwrap();
            doc.keep_value(&wire).unwrap();
            let node = doc.graph.nodes.iter().find(|node| node.id == card);
            assert_eq!(json!(node.unwrap().config), config);
        }
        let wire = WireSource::Output(port("knob", "value"));
        assert_eq!(doc.plug(&wire, "pair", &[]).unwrap().to.port, "in0");
        let wire = WireSource::EmptyInput(port("box", "width"));
        let wire = doc.plug(&wire, "small", &[]).unwrap();
        let fault = doc.keep_value(&wire).unwrap_err();
        assert_eq!(
            (&*fault.text, &*fault.cards),
            ("Too large", &["small".to_string()][..])
        );
    }

    #[tokio::test]
    async fn a_cable_that_no_longer_fits_stays_and_says_why() {
        let mut engine = gemma::Engine::new().unwrap();
        engine
            .register(
                "pair",
                r#"export default {
                    config: { extra: true, words: false },
                    outputs: ({ config: { extra, words } }) =>
                        ({ a: words ? string() : number(), ...(extra && { b: number() }) }),
                    execute: ({ config: { extra, words } }) =>
                        ({ a: words ? "one" : 1, ...(extra && { b: 2 }) })
                }"#,
            )
            .await
            .unwrap();
        for (kind, source) in [
            (
                "sum",
                "{ inputs: { a: input(number(), 5), b: input(number(), 7) }, outputs: { sum: number() },
                execute: ({ inputs }) => ({ sum: inputs.a + inputs.b }) }",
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
                {"id":"pair","kind":"pair","config":{"extra":true,"words":false}},
                {"id":"sum","kind":"sum"},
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
        let sum = |doc: &mut Document| {
            doc.live.refresh(&["sum".into()]).unwrap();
            doc.live.results()["sum"]["sum"].clone()
        };
        let whys = |doc: &Document| -> Vec<String> {
            let all = doc.misfits(&doc.routes()).into_values();
            all.flat_map(|ports| ports.into_values()).collect()
        };
        let set = |doc: &mut Document, key: &str, value: bool| {
            doc.set("pair", Values::from([(key.into(), json!(value))]))
                .unwrap();
        };
        let picture = |doc: &Document| (doc.graph.clone(), doc.live.interfaces().clone());
        let before = picture(&doc);
        assert_eq!(sum(&mut doc), 3);
        for (key, value, left, why) in [
            ("extra", false, 8, "pair has no output “B” any more."),
            ("words", true, 7, "A takes a number, not text."),
        ] {
            set(&mut doc, key, value);
            assert_eq!(wired(&doc, "sum"), ["a>a", "b>b"]);
            assert_eq!(whys(&doc), [why]);
            assert_eq!(sum(&mut doc), left);
            set(&mut doc, key, !value);
            assert_eq!(whys(&doc), [""; 0]);
            assert_eq!(picture(&doc), before);
            assert_eq!(sum(&mut doc), 3);
        }

        doc.connect(port("either", "more"), port("sum", "b"))
            .unwrap();
        doc.connect(port("pair", "a"), port("either", "in"))
            .unwrap();
        assert_eq!(wired(&doc, "sum"), ["a>a", "more>b"]);
        assert_eq!(whys(&doc), ["either has no output “More” any more."]);
        for (from, to, why) in [
            (
                ["either", "more"],
                "a",
                "either has no output “More” any more.",
            ),
            (["pair", "a"], "c", "sum has no input “c”."),
        ] {
            let from = port(from[0], from[1]);
            let known = picture(&doc);
            let error = doc.connect(from, port("sum", to)).unwrap_err();
            assert_eq!(error.text, why);
            assert_eq!(picture(&doc), known);
        }

        let saved = serde_json::to_value(&doc.graph).unwrap().to_string();
        let mut graph: Graph = serde_json::from_str(&saved).unwrap();
        let mut reopen = |graph: &Graph| {
            doc.live.update(&Graph::default()).unwrap();
            doc.live.update(graph).unwrap();
            let name = doc.live.interfaces()["either"].name(false, "more");
            (name, whys(&doc))
        };
        let why = "either has no output “More” any more.";
        assert_eq!(reopen(&graph), ("More".into(), vec![why.into()]));
        for wire in &mut graph.connections {
            wire.lost = Lost::default();
        }
        let why = "either has no output “more”.";
        assert_eq!(reopen(&graph), ("more".into(), vec![why.into()]));
    }

    #[tokio::test]
    async fn a_cable_follows_an_input_that_a_setting_renames() {
        let mut doc = Document::demo().await.unwrap();
        let (text, number) = (doc.add("text").unwrap(), doc.add("number").unwrap());
        let write = |doc: &mut Document, words: &str| {
            doc.set(&text, Values::from([("text".into(), json!(words))]))
        };
        let wired = |doc: &Document| {
            let mut wires = doc.graph.connections.iter();
            wires
                .find(|wire| wire.to.node == text)
                .unwrap()
                .to
                .port
                .clone()
        };
        write(&mut doc, "{name} and {other}").unwrap();
        doc.connect(port(&number, "value"), port(&text, "other"))
            .unwrap();
        write(&mut doc, "{first name} or {last name}").unwrap();
        assert_eq!(wired(&doc), "last name");
        write(&mut doc, "{title} {first} {last name}").unwrap();
        write(&mut doc, "{title} {first} {name}").unwrap();
        assert_eq!(wired(&doc), "name");
        let before = doc.live.interfaces().clone();
        write(&mut doc, "{title} {given name}").unwrap();
        assert_eq!(wired(&doc), "name");
        let why = &doc.misfits(&doc.routes())[&text]["name"];
        assert_eq!(why, "Text has no input “name” any more.");
        write(&mut doc, "{title} {first} {name}").unwrap();
        assert_eq!(*doc.live.interfaces(), before);
    }

    #[tokio::test]
    async fn a_pinned_row_outlives_its_cable() {
        let mut engine = gemma::Engine::new().unwrap();
        engine
            .register(
                "rows",
                r#"export default {
                    inputs: { in: variadic(number()) },
                    outputs: { count: number() },
                    execute: () => ({ count: 1 }),
                }"#,
            )
            .await
            .unwrap();
        let graph: Graph = serde_json::from_value(json!({
            "nodes": [{"id":"a","kind":"rows"}, {"id":"b","kind":"rows"}],
        }))
        .unwrap();
        let mut doc = Document::new(engine.live(&graph).unwrap());
        doc.graph = graph;
        let row = port("b", "in0");
        doc.open_input(port("b", "in")).unwrap();
        doc.connect(port("a", "count"), row.clone()).unwrap();
        doc.disconnect(&row, true).unwrap();
        assert!(doc.live.interfaces()["b"].removable("in0"));
        assert!(doc.graph.connections.is_empty());
        doc.remove_input(&row).unwrap();
        assert!(doc.live.interfaces()["b"].variadic["in"].members.is_empty());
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
        doc.set(&id, Values::from([("index".into(), json!("case2"))]))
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
        assert!(!doc.live.refresh(std::slice::from_ref(&id)).unwrap());
        assert_eq!(doc.live.results()[&id]["selected"], 1);
    }

    #[tokio::test]
    async fn deleting_a_latched_socket_survives_reload_and_a_new_last_row() {
        let mut doc = Document::demo().await.unwrap();
        let id = doc.add("switch").unwrap();
        for _ in 0..2 {
            doc.open_input(port(&id, "case")).unwrap();
        }
        doc.set(&id, Values::from([("index".into(), json!("case3"))]))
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
        assert_eq!(doc.live.results()[&id]["selected"], 40);
        doc.remove_input(&port(&id, "case3")).unwrap();
        let saved = serde_json::to_string(&doc.graph).unwrap();
        let mut reopened = Document::demo().await.unwrap();
        reopened
            .commit(serde_json::from_str(&saved).unwrap())
            .unwrap();
        reopened.open_input(add).unwrap();
        let spec = &reopened.live.interfaces()[&id];
        assert_eq!(spec.variadic["case"].members, ["case1", "case2", "case4"]);
        assert_eq!(spec.config["index"], "case3");
        refresh(&mut reopened);
        assert_eq!(reopened.live.results()[&id]["selected"], 20);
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
        assert_eq!(doc.live.results()[&window]["ringing"], false);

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
        assert_eq!(spec.variadic["color"].members, ["color0", "color2"]);
        refresh(&mut doc);
        assert_eq!(
            doc.live.results()["mix-3"]["mixed"],
            json!([0.25, 0.0875, 0.0625])
        );

        doc.connect(port("color-2", "color"), port("mix-3", "color"))
            .unwrap();
        assert_eq!(
            doc.live.interfaces()["mix-3"].variadic["color"].members,
            ["color0", "color2", "color3"]
        );
        doc.delete(&HashSet::from([black])).unwrap();
    }

    #[tokio::test]
    async fn rejected_drops_leave_no_slots_and_wired_nulls_keep_their_slot() {
        let mut doc = Document::demo().await.unwrap();
        let vector = doc.add("list").unwrap();
        let empty_mix = doc.add("mix").unwrap();
        let ghost = port("mix-3", "color");
        let before = doc.graph.connections.clone();
        for output in [port(&vector, "value"), port("mix-3", "missing")] {
            assert!(doc.connect(output, ghost.clone()).is_err());
            assert_eq!(doc.graph.connections, before);
            assert_eq!(
                doc.live.interfaces()["mix-3"].variadic["color"]
                    .members
                    .len(),
                2
            );
        }
        doc.open_input(port(&empty_mix, "color")).unwrap();
        doc.connect(port(&empty_mix, "mixed"), ghost).unwrap();
        let ids = ["mix-3".into()];
        doc.live.refresh(&ids).unwrap();
        assert_eq!(
            doc.live.interfaces()["mix-3"].variadic["color"].members,
            ["color0", "color1", "color2"]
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
            export default {
                inputs: () => ({
                    image: texture({width:2}),
                    depth: texture({width:2}),
                    points: mesh({position:vector(3)}),
                    samples: vector(2)
                }),
                outputs: () => ({out:vector(2)}),
                execute: ({ inputs: {image} }) => ({out:image ? Array(image.texture.width).fill(1) : null})
            }
        "#,
            )
            .await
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
    async fn a_card_has_a_name_of_its_own_until_it_is_the_given_one() {
        let mut doc = Document::demo().await.unwrap();
        let id = doc.add("mix").unwrap();
        let given = doc.title(&doc.graph, &id);
        doc.rename(&id, " Warm  mix ").unwrap();
        assert_eq!(doc.title(&doc.graph, &id), "Warm mix");
        assert_eq!(doc.interfaces(&doc.routes())[&id].title(""), "Warm mix");
        doc.rename(&id, &given).unwrap();
        assert!(doc.graph.nodes.iter().all(|node| node.name.is_none()));
    }

    #[tokio::test]
    async fn swapping_a_source_resets_settings_and_keeps_only_compatible_branches() {
        let mut doc = Document::demo().await.unwrap();
        let repeat = doc.add("repeat").unwrap();
        doc.connect(port("color-1", "color"), port(&repeat, "list"))
            .unwrap();
        let vector = doc.swap("color-1", "list").unwrap();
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
        assert_eq!(doc.live.interfaces()[&vector].config["kind"], "List");
        let color = doc.swap(&vector, "color").unwrap();
        assert_eq!(doc.graph.connections.len(), 2);
        assert!(
            doc.graph
                .connections
                .iter()
                .any(|wire| wire.from == port(&color, "color") && wire.to == port(&repeat, "list"))
        );
        refresh(&mut doc);
        assert_eq!(
            doc.live.results()[&repeat]["repeated"],
            json!([[1, 0.5, 0], [1, 0.5, 0]])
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
        let first = doc.add("repeat").unwrap();
        doc.set(&first, Values::from([("count".into(), json!(1))]))
            .unwrap();
        doc.connect(port("mix-3", "mixed"), port(&first, "list"))
            .unwrap();
        doc.connect(port(&first, "repeated"), port(&downstream, "color0"))
            .unwrap();
        doc.graph
            .connections
            .retain(|wire| wire.from != port("color-2", "color"));
        let new = doc.swap("mix-3", "repeat").unwrap();
        assert_eq!(doc.graph.connections.len(), 3);
        assert!(
            doc.graph
                .connections
                .iter()
                .any(|wire| wire.from == port("color-1", "color") && wire.to == port(&new, "list"))
        );
        assert!(
            doc.graph
                .connections
                .iter()
                .any(|wire| wire.from == port(&new, "repeated") && wire.to == port(&first, "list"))
        );
        assert_eq!(
            words::kind(&doc.live.interfaces()[&new].outputs["repeated"]),
            "list of 2 colors"
        );
        assert_eq!(
            words::kind(&doc.live.interfaces()[&first].outputs["repeated"]),
            "list of 2 colors"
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
        let empty = port(&repeat, "list");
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
            doc.live.interfaces()["mix-3"].variadic["color"].members,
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
        let vector = doc.add("list").unwrap();
        let target = port(&repeat, "list");
        let original = doc.graph.connections[0].clone();
        doc.connect(port(&vector, "value"), target.clone()).unwrap();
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
            connections: vec![wire("c", "d"), wire("a", "b"), wire("d", "a")],
            ..Graph::default()
        };
        assert!(carry(&mut graph.connections, 1, &port("d", "x")));
        let expected = [wire("d", "a"), wire("c", "b"), wire("a", "d")];
        assert_eq!(graph.connections, expected);
        assert_eq!(graph.late(), [port("d", "x")].into());
    }

    #[tokio::test]
    async fn failed_rewire_preserves_existing_links_and_previews() {
        let mut doc = Document::demo().await.unwrap();
        let repeat = doc.add("repeat").unwrap();
        let number = doc.add("number").unwrap();
        doc.connect(port(&number, "value"), port(&repeat, "list"))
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
        assert_eq!(bad.text, "Color 2 takes a color, not a list of 2 numbers.");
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
        let rows = &doc.live.interfaces()[&mix].variadic["color"];
        assert!(rows.members.is_empty());
        refresh(&mut doc);
        assert!(doc.live.results().contains_key(&color));
        assert!(doc.live.results()[&mix].is_empty());
        doc.connect(port(&color, "color"), port(&mix, "color"))
            .unwrap();
        refresh(&mut doc);
        assert_eq!(doc.live.results()[&mix]["mixed"], json!([1, 0.5, 0]));
        doc.disconnect(&port(&mix, "color0"), true).unwrap();
        refresh(&mut doc);
        assert!(doc.live.results()[&mix].is_empty());
        assert!(doc.live.results().contains_key(&color));
        assert!(doc.graph.connections.is_empty());
        assert_eq!(doc.graph.nodes.len(), 2);
    }

    #[tokio::test]
    async fn removing_a_source_rechecks_downstream_shapes() {
        let mut doc = Document::demo().await.unwrap();
        let repeat = doc.add("repeat").unwrap();
        doc.set(&repeat, Values::from([("count".into(), json!(1))]))
            .unwrap();
        doc.connect(port("color-1", "color"), port(&repeat, "list"))
            .unwrap();
        doc.connect(port(&repeat, "repeated"), port("mix-3", "color0"))
            .unwrap();
        doc.delete(&HashSet::from(["color-1".into()])).unwrap();
        assert_eq!(
            doc.misfits(&doc.routes())["mix-3"]["color0"],
            "Color 1 takes a color, not a list of numbers."
        );
        let output = &doc.live.interfaces()[&repeat].outputs["repeated"];
        assert_eq!(json!(output), json!({"length":"*", "items":"number"}));
    }
}
