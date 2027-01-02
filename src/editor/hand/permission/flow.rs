use gemma::{Endpoint, Graph, Interfaces, Node};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

pub(super) struct Flow<'a> {
    nodes: HashMap<&'a str, &'a Node>,
    wires: HashMap<&'a str, HashMap<&'a str, Vec<&'a Endpoint>>>,
    sides: HashMap<String, String>,
    links: HashMap<&'a str, Vec<Endpoint>>,
}

pub(super) fn end(node: &str, port: &str) -> Endpoint {
    Endpoint {
        node: node.into(),
        port: port.into(),
    }
}

impl<'a> Flow<'a> {
    pub fn new(graph: &'a Graph, specs: &'a Interfaces) -> Self {
        let mut flow = Self {
            nodes: HashMap::new(),
            wires: HashMap::new(),
            sides: HashMap::new(),
            links: HashMap::new(),
        };
        for wire in &graph.connections {
            flow.wires
                .entry(&wire.from.node)
                .or_default()
                .entry(&wire.from.port)
                .or_default()
                .push(&wire.to);
        }
        for node in &graph.nodes {
            flow.nodes.insert(&node.id, node);
            for (field, slot) in &node.slots {
                for binding in slot.items() {
                    flow.links
                        .entry(&binding.node)
                        .or_default()
                        .push(end(&node.id, field));
                }
            }
        }
        for group in &graph.groups {
            flow.sides.insert(group.id.clone(), group.inlet());
            flow.sides.insert(group.outlet(), group.id.clone());
        }
        for [send, hear] in graph.calls(specs) {
            flow.links.entry(send).or_default().push(end(hear, ""));
        }
        flow
    }

    pub fn follow<'v>(
        &self,
        starts: impl IntoIterator<Item = (Endpoint, Option<&'v Value>)>,
        mut visit: impl FnMut(&Endpoint, Option<&Node>, Option<&Value>) -> Option<String>,
    ) -> Option<String> {
        let mut next: Vec<_> = starts.into_iter().collect();
        let mut passed = HashSet::new();
        let mut sent = HashSet::new();
        while let Some((at, value)) = next.pop() {
            if !passed.insert((at.clone(), value.is_some())) {
                continue;
            }
            let id = at.node.as_str();
            let node = self.nodes.get(id).copied();
            if node.is_none() && !self.sides.contains_key(id) {
                return Some("send data to a card Gemma can’t identify".into());
            }
            if let Some(why) = visit(&at, node, value) {
                return Some(why);
            }
            let side = self.sides.get(id);
            let out = side.map_or(id, String::as_str);
            if side.is_some() {
                if let Some(ends) = self
                    .wires
                    .get(out)
                    .and_then(|ports| ports.get(at.port.as_str()))
                {
                    next.extend(ends.iter().map(|to| ((*to).clone(), value)));
                }
                if self.sides.contains_key(out)
                    && let Some(links) = self.links.get(out)
                {
                    next.extend(links.iter().map(|to| (to.clone(), None)));
                }
                continue;
            }
            let literal = node.is_some_and(|n| n.kind == "@gemma/basics#text" && at.port == "text")
                && value
                    .and_then(Value::as_str)
                    .is_some_and(|s| !s.contains('{'));
            let carried = value.filter(|_| literal);
            if !sent.insert((out.to_owned(), literal)) {
                continue;
            }
            if let Some(ports) = self.wires.get(out) {
                for ends in ports.values() {
                    next.extend(ends.iter().map(|to| ((*to).clone(), carried)));
                }
            }
            if let Some(links) = self.links.get(out) {
                next.extend(links.iter().map(|to| (to.clone(), None)));
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gemma::{Connection, NodeGroup};

    #[test]
    fn text_and_new_wires_reach_only_their_group_ports_and_stop_at_cycles() {
        let group = NodeGroup {
            id: "group".into(),
            name: "Group".into(),
            paper: 0,
            independent: false,
            identity: None,
            origin: None,
            variants: None,
            members: vec!["inside".into()],
            inputs: vec!["in".into(), "other".into()],
            outputs: vec!["out".into()],
        };
        let wire = |a, b, c, d| Connection::new(end(a, b), end(c, d));
        let graph = Graph {
            nodes: vec![
                Node::new("text", "@gemma/basics#text"),
                Node::new("inside", "middle"),
                Node::new("last", "sink"),
            ],
            connections: vec![
                wire("text", "text", "group", "in"),
                wire(&group.inlet(), "in", "inside", "in"),
                wire("inside", "out", &group.outlet(), "out"),
                wire("group", "out", "last", "file"),
                wire("last", "out", "text", "feedback"),
            ]
            .into(),
            groups: vec![group].into(),
            ..Graph::default()
        };
        let specs = Interfaces::default();
        let flow = Flow::new(&graph, &specs);
        let text = Value::from("../picture");
        for (start, data, reaches) in [
            (end("text", "text"), Some(&text), true),
            (end("group", "in"), None, true),
            (end("group", "other"), None, false),
        ] {
            let mut found = false;
            flow.follow([(start, data)], |at, _, _| {
                found |= *at == end("last", "file");
                None
            });
            assert_eq!(found, reaches);
        }
    }
}
