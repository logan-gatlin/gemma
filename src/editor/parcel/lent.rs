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

#[derive(Default)]
struct Aliases {
    types: Vec<String>,
    visiting: Vec<(usize, usize)>,
}

fn columns<'a>(
    aliases: &mut Aliases,
    fields: impl Iterator<Item = (&'a String, &'a Shape)>,
) -> String {
    let fields = fields.map(|(name, kind)| format!("{}: {}", json!(name), describe(aliases, kind)));
    format!("{{ {} }}", fields.collect::<Vec<_>>().join(", "))
}

fn describe(aliases: &mut Aliases, port: &Shape) -> String {
    let mut shape = |part: &Shape| describe(aliases, part);
    match port {
        Shape::Any => "unknown".into(),
        Shape::Undefined => "undefined".into(),
        Shape::Number => "number".into(),
        Shape::Boolean => "boolean".into(),
        Shape::String | Shape::Address => "string".into(),
        Shape::Date => "Date".into(),
        Shape::Bigint => "bigint".into(),
        Shape::Buffer { shared } => if *shared {
            "SharedArrayBuffer"
        } else {
            "ArrayBuffer"
        }
        .into(),
        Shape::Typed { array, parts } => format!("{array}<{}>", shape(&parts[0])),
        Shape::Set { parts, readonly } | Shape::Map { parts, readonly } => {
            let prefix = if *readonly { "Readonly" } else { "" };
            let collection = if parts.len() == 2 { "Map" } else { "Set" };
            format!(
                "{prefix}{collection}<{}>",
                parts.iter().map(&mut shape).collect::<Vec<_>>().join(", ")
            )
        }
        Shape::Tuple {
            parts,
            rest,
            readonly,
        } => {
            let prefix = if *readonly { "readonly " } else { "" };
            let items = parts.iter().enumerate().map(|(i, part)| {
                let item = shape(part);
                if *rest == Some(i) {
                    format!("...({item})[]")
                } else if matches!(part, Shape::Optional { .. }) {
                    format!("({item})?")
                } else {
                    item
                }
            });
            format!("{prefix}[{}]", items.collect::<Vec<_>>().join(", "))
        }
        Shape::Template { texts, parts } => {
            let mut result = String::from("`");
            for (i, text) in texts.iter().enumerate() {
                result.push_str(
                    &text
                        .replace('\\', "\\\\")
                        .replace('`', "\\`")
                        .replace("${", "\\${"),
                );
                if let Some(part) = parts.get(i) {
                    result.push_str(&format!("${{{}}}", shape(part)));
                }
            }
            result + "`"
        }
        Shape::Recursive { id, body } => {
            let n = aliases.types.len();
            aliases.types.push(String::new());
            aliases.visiting.push((*id, n));
            let text = describe(aliases, body);
            aliases.visiting.pop();
            aliases.types[n] = format!("type Part{n} = {text};\n");
            format!("Part{n}")
        }
        Shape::Reference { id } => aliases
            .visiting
            .iter()
            .rev()
            .find(|(key, _)| key == id)
            .map_or_else(|| "unknown".into(), |(_, n)| format!("Part{n}")),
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
            let mut columns = fields.collect::<Vec<_>>();
            let keys = index
                .iter()
                .map(|kind| format!("[key: string]: {}", shape(kind)));
            columns.extend(keys);
            if columns.is_empty() {
                "unknown".into()
            } else {
                format!("{{ {} }}", columns.join(", "))
            }
        }
        Shape::Optional { optional } => shape(optional),
        Shape::Literal { literal } => json!(literal).to_string(),
        Shape::Union { union } => union.iter().map(&mut shape).collect::<Vec<_>>().join(" | "),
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
                let mut types = Aliases::default();
                let given = columns(&mut types, inputs.iter().map(|(key, kind)| (*key, kind)));
                let result = columns(&mut types, outputs.iter().map(|(key, kind)| (*key, *kind)));
                let aliases = types.types.concat();
                let kind = (1..)
                    .map(|i| format!("border-{i}"))
                    .find(|kind| names.insert(kind.clone()))
                    .unwrap();
                hold.text(
                    hold.own(&format!("nodes/{kind}.ts")),
                    format!(
                        "import type * as Gemma from '@gemma/core';
{aliases}export default class {{
    execute(row: {given}): {result} | undefined {{
        return undefined;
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
