use super::{Hold, Workspace};
use gemma::{Endpoint, Interfaces, Node, Place, Shape};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    io,
};

pub struct Portion {
    pub nodes: BTreeSet<String>,
    pub groups: BTreeSet<String>,
    pub specs: Interfaces,
}

fn shape(value: &mut Value) {
    match value {
        Value::Array(items) => items.iter_mut().for_each(shape),
        Value::Object(map) => {
            if map.get("word").is_some_and(Value::is_string)
                && let Some(word) = map.remove("word")
            {
                map.insert("type".into(), word);
            }
            if map.get("type").is_some_and(|kind| kind == "one") {
                map.insert("type".into(), "any".into());
            }
            map.values_mut().for_each(shape);
        }
        _ => {}
    }
}

impl Portion {
    pub(super) fn keep(&self, workspace: &mut Workspace, hold: &mut Hold) -> io::Result<()> {
        let graph = &mut workspace.graph;
        let routes = graph.routes().map_err(io::Error::other)?;
        let mut kept: HashSet<_> = self.nodes.iter().chain(&self.groups).cloned().collect();
        let mut wires = HashSet::new();
        let incoming: HashMap<_, _> = graph
            .connections
            .iter()
            .map(|wire| (&wire.to, wire))
            .collect();
        for end in &graph.connections {
            if !matches!(graph.place(&end.to.node), Some(Place::Node(_))) {
                continue;
            }
            let mut path = Vec::new();
            let mut wire = end;
            let mut own = self.nodes.contains(&end.to.node);
            loop {
                if path.len() > graph.connections.len() {
                    break;
                }
                path.push(wire);
                let from = &wire.from;
                own |= self.nodes.contains(&from.node)
                    || routes
                        .home(&from.node)
                        .is_some_and(|id| self.groups.contains(id));
                let node = match graph.place(&from.node) {
                    Some(Place::Inlet(group)) => group.id.clone(),
                    Some(Place::Group(group)) => group.outlet(),
                    _ => break,
                };
                let to = Endpoint {
                    node,
                    port: from.port.clone(),
                };
                let Some(next) = incoming.get(&to) else { break };
                wire = next;
            }
            if own {
                for wire in path {
                    kept.insert(wire.from.node.clone());
                    kept.insert(wire.to.node.clone());
                    wires.insert(wire.to.clone());
                }
            }
        }
        for id in kept.clone() {
            let mut parent = routes.home(&id);
            while let Some(group) = parent {
                kept.insert(group.to_owned());
                parent = routes.home(group);
            }
        }
        graph.connections.retain(|wire| wires.contains(&wire.to));
        graph.groups.retain(|group| kept.contains(&group.id));
        for group in &mut graph.groups {
            group.members.retain(|id| kept.contains(id));
            if !self.groups.contains(&group.id) {
                group.name.clone_from(&group.id);
                let (inlet, outlet) = (group.inlet(), group.outlet());
                group.inputs.retain(|name| {
                    graph
                        .connections
                        .iter()
                        .any(|wire| wire.from.node == inlet && wire.from.port == *name)
                });
                group.outputs.retain(|name| {
                    graph
                        .connections
                        .iter()
                        .any(|wire| wire.to.node == outlet && wire.to.port == *name)
                });
            }
        }
        let channels: BTreeSet<_> = self
            .nodes
            .iter()
            .filter_map(|id| self.specs.get(id))
            .flat_map(|spec| spec.tuned().map(|(_, _, name)| name))
            .collect();
        graph
            .channels
            .retain(|channel| channels.contains(&*channel.name));
        let mut next = vec![];
        let mut names: BTreeSet<_> = graph.nodes.iter().map(|node| node.kind.clone()).collect();
        let mut moved = BTreeMap::new();
        for (i, node) in graph.nodes.drain(..).enumerate() {
            if self.nodes.contains(&node.id) {
                moved.insert(i, next.len());
                next.push(node);
            } else if kept.contains(&node.id) {
                let mut inputs = BTreeMap::new();
                let mut outputs = BTreeMap::new();
                for wire in &graph.connections {
                    if wire.to.node == node.id {
                        inputs.insert(&wire.to.port, Shape::Any);
                    }
                    if wire.from.node == node.id {
                        let output = self
                            .specs
                            .get(&node.id)
                            .and_then(|spec| spec.outputs.get(&wire.from.port))
                            .unwrap_or(&Shape::Any);
                        outputs.insert(&wire.from.port, output);
                    }
                }
                let mut body = json!({"inputs":inputs,"outputs":outputs});
                shape(&mut body);
                let kind = (1..)
                    .map(|i| format!("border-{i}"))
                    .find(|kind| names.insert(kind.clone()))
                    .unwrap();
                hold.text(
                    hold.own(&format!("nodes/{kind}.js")),
                    format!("export default {body}"),
                )?;
                next.push(Node::new(&node.id, &kind));
            }
        }
        workspace.files.retain_mut(|pick| {
            let Some(index) = moved.get(&pick.node) else {
                return false;
            };
            pick.node = *index;
            true
        });
        graph.nodes = next;
        Ok(())
    }
}
