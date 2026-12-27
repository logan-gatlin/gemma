use std::collections::HashMap;

use super::{
    controls::Target,
    worker::{Snapshot, Worker},
};
use gemma::{Connection, Endpoint, Place, Role, Shape, TRANSMITTER};

pub(super) struct Name {
    pub text: String,
    pub thing: Option<String>,
}

struct End<'a> {
    word: String,
    node: &'a str,
}

fn alike(one: &Shape, other: &Shape) -> bool {
    let plain = |shape| matches!(shape, &Shape::Number | &Shape::Boolean);
    plain(one) && plain(other) || one.accepts(other) && other.accepts(one)
}

fn letter(name: &str) -> bool {
    let mut letters = name.chars();
    letters.next().is_some() && letters.next().is_none()
}

fn shared<'a>(mut ends: Vec<End<'a>>, word: &str, node: &'a str) -> End<'a> {
    let differ = ends.iter().any(|end| end.word != ends[0].word);
    if ends.is_empty() || differ {
        let word = word.to_owned();
        return End { word, node };
    }
    ends.swap_remove(0)
}

impl Snapshot {
    fn output(&self, from: &Endpoint) -> Option<&Shape> {
        self.interfaces.get(&from.node)?.outputs.get(&from.port)
    }

    fn wires(&self, leaves: impl Fn(&Endpoint) -> bool) -> impl Iterator<Item = &Connection> {
        let wires = self.graph.connections.iter();
        wires.filter(move |wire| leaves(&wire.from))
    }

    fn end<'a>(&'a self, wire: &'a Connection, passed: &mut Vec<&'a str>) -> Option<End<'a>> {
        let Connection { from, to, .. } = wire;
        let edge =
            |group: String| move |from: &Endpoint| from.node == group && from.port == to.port;
        let node = match self.graph.place(&to.node)? {
            Place::Inlet(_) => return None,
            Place::Group(group) => {
                let wires = self.wires(edge(group.inlet()));
                let ends = wires.filter_map(|wire| self.end(wire, passed)).collect();
                return Some(shared(ends, &to.port, &group.id));
            }
            Place::Outlet(group) => {
                let wires = self.wires(edge(group.id.clone()));
                let ends = wires.filter_map(|wire| self.end(wire, passed)).collect();
                return Some(shared(ends, &to.port, &group.id));
            }
            Place::Node(node) => node,
        };
        if passed.contains(&&*node.id) {
            return None;
        }
        passed.push(&node.id);
        let spec = self.interfaces.get(&node.id);
        let sent = spec.filter(|_| node.kind == TRANSMITTER);
        let sent = sent.and_then(|spec| spec.tuned().next());
        let end = if let Some((_, _, name)) = sent {
            let heard: Vec<_> = self
                .graph
                .receivers(&self.interfaces, &name)
                .map(|node| &node.id)
                .collect();
            let wires = self.wires(|from| heard.contains(&&from.node));
            let ends = wires.filter_map(|wire| self.end(wire, passed)).collect();
            shared(ends, &name, &node.id)
        } else {
            let beyond = self.passes(from, to).then(|| {
                let mut wires = self.wires(|from| from.node == node.id);
                wires.find_map(|wire| self.end(wire, passed))
            });
            beyond.flatten().unwrap_or_else(|| End {
                word: spec.map_or_else(|| to.port.clone(), |spec| spec.name(true, &to.port)),
                node: &node.id,
            })
        };
        passed.pop();
        Some(end)
    }

    fn passes(&self, from: &Endpoint, to: &Endpoint) -> bool {
        let Some(spec) = self.interfaces.get(&to.node) else {
            return false;
        };
        let mut outputs = spec.outputs.values();
        let (Some(output), None) = (outputs.next(), outputs.next()) else {
            return false;
        };
        let mut needed = spec.inputs.keys();
        let alone = needed.all(|port| (spec.role(port) == Role::Required) == (*port == to.port));
        let sign = letter(spec.label(true, &to.port));
        (alone || sign) && (self.output(from)).is_some_and(|given| alike(given, output))
    }
}

impl Worker {
    pub fn thing(&self, id: &str) -> Option<String> {
        let snapshot = &self.snapshot;
        let node = snapshot.node(id).map(|node| self.title(snapshot, node));
        let group = || snapshot.graph.group(id).map(|group| &*group.name);
        node.or_else(group).map(str::to_owned)
    }

    pub fn control_name(&self, Target { node, key }: &Target) -> Name {
        let title = self.thing(node);
        let display = self.previews.displays.get(node);
        let part = display.and_then(|display| display.control(key));
        let own = part.and_then(|part| part.name.clone());
        let names = display.iter().flat_map(|display| &display.parts);
        let names = names.filter_map(|part| part.name.as_deref());
        let sign =
            own.as_deref().is_some_and(letter) && names.filter(|name| letter(name)).count() == 1;
        let own = own.filter(|_| !sign);
        let spec = self.snapshot.interfaces.get(node);
        let source = || {
            let mut inputs = spec?.inputs.keys();
            let needs =
                inputs.any(|port| spec.is_some_and(|spec| spec.role(port) == Role::Required));
            let gives =
                own.is_none() && (sign || !needs) && part.is_some_and(|part| !part.sets.is_empty());
            let end = gives.then(|| {
                let mut wires = self.snapshot.wires(|from| from.node == *node);
                wires.find_map(|wire| self.snapshot.end(wire, &mut vec![node]))
            });
            end?
        };
        let source = source();
        match (own.filter(|name| !name.is_empty()), source) {
            (Some(text), _) => Name { text, thing: title },
            (_, Some(End { word: text, node })) => Name {
                text,
                thing: self.thing(node),
            },
            _ => Name {
                text: title.unwrap_or_default(),
                thing: None,
            },
        }
    }
}

pub(super) fn told_apart(names: Vec<Name>) -> Vec<String> {
    let mut things = HashMap::<&str, Vec<&Option<String>>>::new();
    for Name { text, thing } in &names {
        things.entry(text).or_default().push(thing);
    }
    let apart = names.iter().map(|Name { text, thing }| {
        let differ = things[&**text].iter().any(|other| *other != thing);
        match thing {
            Some(thing) if differ && thing != text => format!("{thing} {text}"),
            _ => text.clone(),
        }
    });
    apart.collect()
}
