use std::collections::HashMap;

use gemma::{Endpoint, Graph, Interfaces, Routes, Shape};

use super::display::Display;

#[derive(Clone, Default, PartialEq)]
pub struct Lists(HashMap<String, [HashMap<String, Option<usize>>; 2]>);

fn always_list(shape: &Shape) -> bool {
    match shape {
        Shape::Union { union } => {
            union.iter().any(always_list)
                && union.iter().all(|part| part.nullish() || always_list(part))
        }
        _ => shape.is_list(),
    }
}

impl Lists {
    pub fn new(graph: &Graph, interfaces: &Interfaces, routes: &Routes) -> Self {
        let mut all = Self::default();
        for (id, spec) in interfaces {
            for (port, shape) in spec.outputs.iter().filter(|(_, shape)| always_list(shape)) {
                let count = shape.count();
                all.add(id, false, port, count);
            }
        }
        for wire in &graph.connections {
            let to = &wire.to;
            let source = routes.source(&wire.from);
            let shape = source.and_then(|from| interfaces.get(&from.node)?.outputs.get(&from.port));
            if shape.is_some_and(always_list) {
                let count = shape.and_then(Shape::count);
                all.add(&to.node, true, &to.port, count);
            }
        }
        all
    }

    fn add(&mut self, node: &str, input: bool, port: &str, count: Option<usize>) {
        let sides = self.0.entry(node.to_owned()).or_default();
        sides[usize::from(!input)].insert(port.to_owned(), count);
    }

    pub fn carried(&self, to: &Endpoint, display: Option<&Display>) -> bool {
        self.length(&to.node, true, &to.port, display).is_some()
    }

    pub fn length(
        &self,
        node: &str,
        input: bool,
        port: &str,
        display: Option<&Display>,
    ) -> Option<Option<usize>> {
        let side = usize::from(!input);
        if let Some(&count) = display.and_then(|d| d.counts[side].get(port)) {
            return Some(Some(count));
        }
        self.0.get(node)?[side].get(port).copied()
    }
}
