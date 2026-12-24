use std::collections::{BTreeMap, BTreeSet, HashSet};

use super::{Connection, Endpoint, Node, SavedGraph};
use crate::Values;

pub(super) const TIME: &str = "Time";
pub(super) const CLOCK: &str = "@gemma/motion#clock";

const CLOCKED: [&str; 2] = ["@gemma/motion#pulse", "@gemma/motion#pulse-window"];

impl SavedGraph {
    pub(super) fn migrate_globals(&mut self) -> Vec<String> {
        let globals = std::mem::take(&mut self.globals);
        let mut bindings = std::mem::take(&mut self.bindings);
        let mut notes = self.remove_time_inputs(&globals, &mut bindings);

        let wired: HashSet<_> = self.connections.iter().map(|c| c.to.clone()).collect();
        let mut names: BTreeMap<_, _> = globals.into_iter().map(|(k, v)| (k, (v, 0))).collect();
        for (node, ports) in bindings {
            for (port, name) in ports {
                let Some(name) = name else { continue };
                let node = node.clone();
                let to = Endpoint { node, port };
                if wired.contains(&to) {
                    continue;
                }
                if name == TIME && !names.contains_key(TIME) {
                    names.insert(name.clone(), (self.clock(), 0));
                }
                let Some((from, cables)) = names.get_mut(&name) else {
                    notes.push(format!("{to} used the name {name}, but no output had it."));
                    continue;
                };
                *cables += 1;
                let from = from.clone();
                self.connections.push(Connection { from, to });
            }
        }
        for (name, (from, cables)) in names {
            let rest = match cables {
                0 => format!("It stood for {from}."),
                1 => format!("A cable from {from} takes its place."),
                n => format!("{n} cables from {from} take its place."),
            };
            notes.push(format!("The name {name} is gone. {rest}"));
        }
        notes
    }

    fn clock(&mut self) -> Endpoint {
        let node = match self.nodes.iter().find(|n| n.kind == CLOCK) {
            Some(node) => node.id.clone(),
            None => {
                let mut id = "clock".to_owned();
                while self.nodes.iter().any(|n| n.id == id) {
                    id.push('_');
                }
                self.nodes.push(Node {
                    id: id.clone(),
                    kind: CLOCK.into(),
                    config: Values::new(),
                    pinned_inputs: BTreeSet::new(),
                    input_groups: BTreeMap::new(),
                });
                id
            }
        };
        let port = "value".into();
        Endpoint { node, port }
    }

    fn remove_time_inputs(
        &mut self,
        globals: &BTreeMap<String, Endpoint>,
        bindings: &mut BTreeMap<String, BTreeMap<String, Option<String>>>,
    ) -> Vec<String> {
        let of = |nodes: &[Node], kinds: &[&str]| -> BTreeSet<String> {
            let nodes = nodes.iter().filter(|n| kinds.contains(&n.kind.as_str()));
            nodes.map(|n| n.id.clone()).collect()
        };
        let (clocks, clocked) = (of(&self.nodes, &[CLOCK]), of(&self.nodes, &CLOCKED));
        let mut cables = BTreeMap::new();
        self.connections.retain(|wire| {
            let removed = wire.to.port == "time" && clocked.contains(&wire.to.node);
            if removed {
                cables.insert(wire.to.node.clone(), wire.from.clone());
            }
            !removed
        });
        let mut notes = Vec::new();
        for node in self.nodes.iter_mut().filter(|n| clocked.contains(&n.id)) {
            let held = node.config.shift_remove("time");
            let name = bindings.get_mut(&node.id).and_then(|b| b.remove("time"));
            let before = match (cables.get(&node.id), name) {
                (Some(from), _) if clocks.contains(&from.node) => continue,
                (None, None) => continue,
                (None, Some(Some(name))) if name == TIME => continue,
                (Some(from), _) => format!("The cable came from {from}."),
                (None, Some(Some(name))) if globals.contains_key(&name) => {
                    format!("It used the name {name}.")
                }
                (None, Some(Some(name))) => {
                    format!("It used the name {name}, but no output had it.")
                }
                (None, Some(None)) => {
                    let held = held.unwrap_or_else(|| 0.into());
                    format!("It was held at {held} s.")
                }
            };
            let change = if node.kind == "@gemma/motion#pulse-window" {
                "now uses Time for the alarm preset. Its old clock override was removed."
            } else {
                "has no time input anymore. It follows the simulation."
            };
            notes.push(format!("{} {change} {before}", node.id));
        }
        notes
    }
}
