use super::{Hold, Workspace};
use gemma::{Endpoint, Interfaces, Node, Place, Shape};
use serde_json::json;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    io,
};

pub struct Portion {
    pub nodes: BTreeSet<String>,
    pub groups: BTreeSet<String>,
    pub specs: Interfaces,
}

fn columns<'a>(fields: impl Iterator<Item = (&'a String, &'a Shape)>) -> String {
    let fields = fields.map(|(name, kind)| format!("{}: {} | null", json!(name), shape(kind)));
    format!("{{ {} }}", fields.collect::<Vec<_>>().join(", "))
}

fn shape(port: &Shape) -> String {
    match port {
        Shape::Any | Shape::One => "unknown".into(),
        Shape::Number => "number".into(),
        Shape::Boolean => "boolean".into(),
        Shape::String | Shape::Address => "string".into(),
        Shape::Texture => "Gemma.Picture".into(),
        Shape::Sound => "Gemma.Sound".into(),
        Shape::Vector {
            name: Some(name), ..
        } if name == "color" => "Gemma.Color".into(),
        Shape::Vector {
            length: Some(n @ 1..=4),
            ..
        } => format!("Gemma.Vector<{n}>"),
        Shape::Vector { items, .. } | Shape::Array { items, .. } => format!("({})[]", shape(items)),
        Shape::Points { items, .. } => format!("Gemma.Points<{}>", shape(items)),
        Shape::Mesh { mesh } => {
            let fields = mesh
                .iter()
                .map(|(name, kind)| format!("{}: Gemma.Kind<{}>", json!(name), shape(kind)));
            format!(
                "Gemma.Mesh<{{ {} }}>",
                fields.collect::<Vec<_>>().join(", ")
            )
        }
        Shape::Record { fields, index, .. } => {
            let fields = fields.iter().map(|(name, kind)| {
                let mark = if matches!(kind, Shape::Optional { .. }) {
                    "?"
                } else {
                    ""
                };
                format!("{}{mark}: {}", json!(name), shape(kind))
            });
            let keys = index
                .iter()
                .map(|kind| format!("[key: string]: {}", shape(kind)));
            let columns = fields.chain(keys).collect::<Vec<_>>();
            if columns.is_empty() {
                "unknown".into()
            } else {
                format!("{{ {} }}", columns.join(", "))
            }
        }
        Shape::Optional { optional } => shape(optional),
        Shape::Literal { literal } => json!(literal).to_string(),
        Shape::Union { union } => union.iter().map(shape).collect::<Vec<_>>().join(" | "),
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
            group.variants = None;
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
        for node in graph.nodes.drain(..) {
            if self.nodes.contains(&node.id) {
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
                let given = columns(inputs.iter().map(|(key, kind)| (*key, kind)));
                let result = columns(outputs.iter().map(|(key, kind)| (*key, *kind)));
                let empty = outputs
                    .keys()
                    .map(|key| format!("{}: null", json!(key)))
                    .collect::<Vec<_>>()
                    .join(", ");
                let kind = (1..)
                    .map(|i| format!("border-{i}"))
                    .find(|kind| names.insert(kind.clone()))
                    .unwrap();
                hold.text(
                    hold.own(&format!("nodes/{kind}.ts")),
                    format!(
                        "import type * as Gemma from '@gemma/core';
export default class {{
    execute(rows: {given}[]): {result}[] {{
        return rows.map(() => ({{ {empty} }}));
    }}
}}"
                    ),
                )?;
                next.push(Node::new(&node.id, &kind));
            }
        }
        workspace.resources.retain(|id, _| self.nodes.contains(id));
        graph.nodes = next;
        Ok(())
    }
}
