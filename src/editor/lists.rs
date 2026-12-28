use std::collections::HashMap;

use gemma::{Endpoint, Graph, Interfaces, Routes, Shape};

use super::display::Display;

#[derive(Clone, Copy, PartialEq)]
struct List {
    level: Option<usize>,
    count: Option<usize>,
}

#[derive(Clone, Default, PartialEq)]
pub struct Lists(HashMap<String, [HashMap<String, List>; 2]>);

impl Lists {
    pub fn new(graph: &Graph, interfaces: &Interfaces, routes: &Routes) -> Self {
        let mut all = Self::default();
        let sole = interfaces.iter().filter(|(_, spec)| spec.spread.is_empty());
        for (id, spec) in sole {
            for (port, shape) in spec.outputs.iter().filter(|(_, shape)| shape.is_list()) {
                let count = shape.count();
                all.add(id, false, port, List { level: None, count });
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
                all.add(&to.node, true, &to.port, List { level, count });
            }
        }
        all
    }

    fn add(&mut self, node: &str, input: bool, port: &str, list: List) {
        let sides = self.0.entry(node.to_owned()).or_default();
        sides[usize::from(!input)].insert(port.to_owned(), list);
    }

    pub fn carried(&self, to: &Endpoint) -> bool {
        let sides = self.0.get(&to.node);
        sides.is_some_and(|[inputs, _]| inputs.contains_key(&to.port))
    }

    pub fn length(
        &self,
        node: &str,
        input: bool,
        port: &str,
        display: Option<&Display>,
    ) -> Option<Option<usize>> {
        let side = usize::from(!input);
        let list = self.0.get(node)?[side].get(port)?;
        let read = display.and_then(|display| match list.level {
            Some(level) => display.item.get(level).map(|(_, count)| *count),
            None => display.counts[side].get(port).copied(),
        });
        Some(read.or(list.count))
    }
}
