use std::collections::{BTreeMap, HashMap};

use gemma::{Endpoint, Graph, Interface, Routes, Shape};

#[derive(Clone, Copy)]
struct Taken {
    level: Option<usize>,
    count: Option<usize>,
}

#[derive(Default)]
struct Sides {
    inputs: HashMap<String, Taken>,
    outputs: HashMap<String, usize>,
}

#[derive(Default)]
pub struct Lists(HashMap<String, Sides>);

impl Lists {
    pub fn new(graph: &Graph, interfaces: &BTreeMap<String, Interface>, routes: &Routes) -> Self {
        let mut all: HashMap<String, Sides> = HashMap::new();
        for (id, spec) in interfaces {
            if !spec.spread.is_empty() {
                continue;
            }
            let outputs = spec.outputs.iter();
            let outputs = outputs.filter_map(|(port, shape)| Some((port.clone(), shape.count()?)));
            let outputs: HashMap<_, _> = outputs.collect();
            if !outputs.is_empty() {
                all.entry(id.clone()).or_default().outputs = outputs;
            }
        }
        for wire in &graph.connections {
            let to = &wire.to;
            let source = routes.source(&wire.from);
            let shape = source.and_then(|from| interfaces.get(&from.node)?.outputs.get(&from.port));
            let level = interfaces.get(&to.node).and_then(|spec| {
                let mut levels = spec.spread.iter();
                levels.position(|ports| ports.contains(&to.port))
            });
            if level.is_some() || shape.is_some_and(Shape::is_list) {
                let count = shape.and_then(Shape::count);
                let sides = all.entry(to.node.clone()).or_default();
                sides.inputs.insert(to.port.clone(), Taken { level, count });
            }
        }
        Self(all)
    }

    pub fn carried(&self, to: &Endpoint) -> bool {
        let sides = self.0.get(&to.node);
        sides.is_some_and(|sides| sides.inputs.contains_key(&to.port))
    }

    pub fn taken(&self, node: &str, port: &str, items: &[(usize, usize)]) -> Option<usize> {
        let taken = self.0.get(node)?.inputs.get(port)?;
        let shown = taken.level.and_then(|level| items.get(level));
        shown.map(|(_, count)| *count).or(taken.count)
    }

    pub fn given(&self, node: &str, port: &str) -> Option<usize> {
        self.0.get(node)?.outputs.get(port).copied()
    }
}
