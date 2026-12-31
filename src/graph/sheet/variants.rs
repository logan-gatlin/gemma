use super::{Form, Inputs, Item, Items, Sheet, Spot};
use crate::{Graph, GraphError, Interface, Interfaces, Ports, Role, Routes};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::Arc};

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Inside {
    pub(super) nodes: Items,
    #[serde(default, skip_serializing_if = "Inputs::is_empty")]
    outputs: Inputs,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ends: Option<[Spot; 2]>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Variants {
    pub active: String,
    pub(super) others: BTreeMap<String, Inside>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) choices: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Ports::is_empty")]
    inputs: Ports,
    #[serde(default, skip_serializing_if = "Ports::is_empty")]
    outputs: Ports,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    roles: BTreeMap<String, Role>,
}

#[derive(Clone)]
pub enum Change {
    New(String),
    Rename(String),
    Pick(String),
    Remove,
}

fn copy(
    nodes: &mut Items,
    outputs: &mut Inputs,
    fresh: &mut impl FnMut(&str) -> String,
    identity: fn() -> String,
) {
    let mut ids = BTreeMap::new();
    for (old, mut item) in std::mem::take(&mut nodes.0) {
        if let Some(inside) = &mut item.nodes {
            copy(
                inside,
                item.outputs.get_or_insert_default(),
                fresh,
                identity,
            );
            item.identity = item.independent.unwrap_or_default().then(identity);
        }
        if let Some(variants) = &mut item.variants {
            Arc::make_mut(variants).duplicate(fresh, identity);
        }
        let new = fresh(item.kind.as_deref().unwrap_or("group"));
        ids.insert(old, new.clone());
        nodes.0.insert(new, item);
    }
    for item in nodes.0.values_mut() {
        item.brought = item.brought.as_ref().and_then(|id| ids.get(id).cloned());
        for binding in item.slots.values_mut().flat_map(crate::Slot::items_mut) {
            if let Some(id) = ids.get(&binding.node) {
                binding.node.clone_from(id);
            }
        }
    }
    let inputs = nodes
        .0
        .values_mut()
        .flat_map(|node| node.inputs.values_mut());
    for wire in inputs.chain(outputs.values_mut()).flatten() {
        let late = if wire.starts_with('~') { "~" } else { "" };
        if let Some((node, port)) = wire[late.len()..].split_once('.')
            && let Some(id) = ids.get(node)
        {
            *wire = format!("{late}{id}.{port}");
        }
    }
}

impl Variants {
    fn first(spec: &Interface) -> Self {
        Self {
            active: "Original".into(),
            others: BTreeMap::new(),
            choices: BTreeMap::new(),
            inputs: spec.inputs.clone(),
            outputs: spec.outputs.clone(),
            roles: spec
                .inputs
                .keys()
                .map(|name| (name.clone(), spec.role(name)))
                .collect(),
        }
    }

    pub fn names(&self) -> impl Iterator<Item = &String> {
        std::iter::once(&self.active).chain(self.others.keys())
    }

    pub fn duplicate(&mut self, fresh: &mut impl FnMut(&str) -> String, identity: fn() -> String) {
        self.align(None, fresh, identity);
    }

    pub fn align(
        &mut self,
        current: Option<&Self>,
        fresh: &mut impl FnMut(&str) -> String,
        identity: fn() -> String,
    ) {
        fn normalized(body: &Inside) -> Inside {
            let mut body = body.clone();
            let mut next = 0;
            copy(
                &mut body.nodes,
                &mut body.outputs,
                &mut |_| {
                    next += 1;
                    next.to_string()
                },
                String::new,
            );
            body
        }
        for (name, body) in &mut self.others {
            if let Some(here) = current.and_then(|v| v.others.get(name))
                && normalized(here) == normalized(body)
            {
                body.clone_from(here);
                continue;
            }
            copy(&mut body.nodes, &mut body.outputs, fresh, identity);
        }
    }

    pub fn controls(&self) -> BTreeMap<String, Vec<String>> {
        fn collect(body: &Items, ports: &[String], controls: &mut Vec<String>) {
            for item in body.0.values() {
                for (key, wire) in &item.inputs {
                    if let Some(port) = wire
                        .as_deref()
                        .and_then(|s| s.trim_start_matches('~').strip_prefix("in."))
                        && (ports.is_empty() || ports.iter().any(|k| k == port))
                    {
                        if let Some(value) = item.values.as_ref().and_then(|s| s.get(key)) {
                            controls.push(format!("{port} › {key} = {value}"));
                        }
                        if let Some(nodes) = &item.nodes {
                            collect(nodes, std::slice::from_ref(key), controls);
                        }
                    }
                }
            }
        }
        self.others
            .iter()
            .filter_map(|(name, body)| {
                let mut found = vec![];
                collect(&body.nodes, &[], &mut found);
                (!found.is_empty()).then(|| (name.clone(), found))
            })
            .collect()
    }

    pub fn port(&mut self, input: bool, old: &str, new: Option<&str>) {
        fn rename<T>(ports: &mut indexmap::IndexMap<String, T>, old: &str, new: Option<&str>) {
            if let Some(value) = ports.shift_remove(old)
                && let Some(name) = new
            {
                ports.insert(name.into(), value);
            }
        }
        if input {
            rename(&mut self.inputs, old, new);
            if let Some(role) = self.roles.remove(old)
                && let Some(name) = new
            {
                self.roles.insert(name.into(), role);
            }
        } else {
            rename(&mut self.outputs, old, new);
        }
        for body in self.others.values_mut() {
            if input {
                let sockets = body
                    .nodes
                    .0
                    .values_mut()
                    .flat_map(|item| item.inputs.values_mut());
                for cable in sockets.chain(body.outputs.values_mut()) {
                    if let Some(link) = cable {
                        let late = if link.starts_with('~') { "~" } else { "" };
                        if *link == format!("{late}in.{old}") {
                            *cable = new.map(|name| format!("{late}in.{name}"));
                        }
                    }
                }
            } else {
                rename(&mut body.outputs, old, new);
            }
        }
    }

    pub(in crate::graph) fn apply(
        &self,
        outside: &mut Interface,
        inlet: &mut Interface,
        outlet: &mut Interface,
    ) {
        for (name, shape) in &mut outside.inputs {
            if let Some(locked) = self.inputs.get(name) {
                *shape = locked.clone();
                if !locked.is_open() {
                    inlet.outputs.insert(name.clone(), locked.clone());
                }
                if let Some(role) = self.roles.get(name) {
                    outside.roles.insert(name.clone(), *role);
                }
            }
        }
        for (name, shape) in &mut outside.outputs {
            if let Some(locked) = self.outputs.get(name).filter(|s| !s.is_open()) {
                *shape = locked.clone();
                outlet.inputs.insert(name.clone(), locked.clone());
            }
        }
    }
}

impl Graph {
    pub fn check_variants(
        &mut self,
        routes: &Routes,
        nodes: &Interfaces,
    ) -> Result<(), GraphError> {
        if self.groups.iter().all(|group| group.variants.is_none()) {
            return Ok(());
        }
        let specs = self.group_interfaces(routes, nodes, false);
        let mut locks = Vec::new();
        for (index, group) in self.groups.iter().enumerate() {
            let Some(variants) = &group.variants else {
                continue;
            };
            let outside = &specs[&group.id];
            for (input, ports) in [(true, &outside.inputs), (false, &outside.outputs)] {
                for (name, shape) in ports {
                    let locked = if input {
                        &variants.inputs
                    } else {
                        &variants.outputs
                    };
                    if let Some(known) = locked.get(name).filter(|s| !s.is_open()) {
                        if shape.is_open() {
                            continue;
                        }
                        let fits = if input {
                            shape.takes(known)
                        } else {
                            known.accepts(shape)
                        };
                        if !fits {
                            let why = format!("needs the same type for “{name}” in every variant.");
                            return Err(GraphError::Group(group.id.clone(), why));
                        }
                    } else if !shape.is_open() {
                        let role = input.then(|| outside.role(name));
                        locks.push((index, name, shape, role));
                    }
                }
            }
        }
        for (index, name, shape, role) in locks {
            let variants = Arc::make_mut(self.groups[index].variants.as_mut().unwrap());
            if let Some(role) = role {
                variants.inputs.insert(name.clone(), shape.clone());
                variants.roles.insert(name.clone(), role);
            } else {
                variants.outputs.insert(name.clone(), shape.clone());
            }
        }
        let exposed = self.interfaces(routes, nodes);
        for wire in &self.connections {
            let (from, to) = (&wire.from, &wire.to);
            let owner = [&from.node, &to.node]
                .into_iter()
                .filter_map(|id| self.group(id))
                .find(|group| group.variants.is_some());
            let Some(group) = owner else { continue };
            let output = exposed
                .get(&from.node)
                .and_then(|s| s.outputs.get(&from.port));
            let input = exposed.get(&to.node).and_then(|s| s.inputs.get(&to.port));
            if let (Some(output), Some(input)) = (output, input)
                && !input.is_open()
                && !output.is_open()
                && !input.takes(output)
            {
                return Err(GraphError::Group(
                    group.id.clone(),
                    format!("cannot connect {from} to {to} across its shared ports."),
                ));
            }
        }
        Ok(())
    }
}

impl Items {
    fn find_item(&mut self, id: &str) -> Option<&mut Item> {
        for (key, item) in &mut self.0 {
            if key == id {
                return Some(item);
            }
            if let Some(found) = item.nodes.as_mut().and_then(|nodes| nodes.find_item(id)) {
                return Some(found);
            }
        }
        None
    }
}

impl Item {
    fn switch(&mut self, name: String, next: Inside, keep: bool) {
        let variants = Arc::make_mut(self.variants.as_mut().unwrap());
        let active = std::mem::replace(&mut variants.active, name);
        let mut outputs = self.outputs.clone().unwrap_or_default();
        for (name, wire) in &mut outputs {
            *wire = next.outputs.get(name).cloned().flatten();
        }
        let previous = Inside {
            nodes: self.nodes.replace(next.nodes).unwrap(),
            outputs: self.outputs.replace(outputs).unwrap_or_default(),
            ends: std::mem::replace(&mut self.ends, next.ends),
        };
        if keep {
            variants.others.insert(active, previous);
        }
    }

    pub(super) fn pick(&mut self, name: String, keep: bool) -> Result<(), String> {
        if self.nodes.is_none() {
            return Err("Only a group can have variants.".into());
        }
        let variants = self.variants.as_mut().ok_or("That variant is gone.")?;
        if variants.active == name {
            return Ok(());
        }
        let next = Arc::make_mut(variants)
            .others
            .remove(&name)
            .ok_or("That variant is gone.")?;
        self.switch(name, next, keep);
        Ok(())
    }
}

impl Items {
    fn walk(&self, visit: &mut impl FnMut(&str, &Item)) {
        for (id, item) in &self.0 {
            if let Some(inside) = &item.nodes {
                visit(id, item);
                inside.walk(visit);
                if let Some(variants) = &item.variants {
                    for other in variants.others.values() {
                        other.nodes.walk(visit);
                    }
                }
            }
        }
    }

    fn normalize(&mut self, controls: &[String], visit: &mut impl FnMut(&str, &mut Item)) {
        for (id, item) in &mut self.0 {
            let exposed: Vec<_> = item
                .inputs
                .iter()
                .filter_map(|(port, wire)| {
                    let name = wire
                        .as_deref()?
                        .trim_start_matches('~')
                        .strip_prefix("in.")?;
                    controls.iter().any(|key| key == name).then(|| port.clone())
                })
                .collect();
            if item.nodes.is_some() {
                item.normalize(&exposed, visit, false);
            } else {
                visit(id, item);
                if let Some(values) = &mut item.values {
                    for key in exposed {
                        values.shift_remove(&key);
                    }
                    if values.is_empty() {
                        item.values = None;
                    }
                }
                item.resources = None;
            }
        }
    }

    fn reveal(&mut self, target: &str, steps: &mut Vec<(String, String)>) -> bool {
        if self.0.contains_key(target) {
            return true;
        }
        for (id, item) in &mut self.0 {
            if item
                .nodes
                .as_mut()
                .is_some_and(|nodes| nodes.reveal(target, steps))
            {
                return true;
            }
            if let Some(variants) = &mut item.variants {
                let active = variants.active.clone();
                let name = Arc::make_mut(variants)
                    .others
                    .iter_mut()
                    .find_map(|(name, body)| {
                        body.nodes.reveal(target, steps).then(|| name.clone())
                    });
                if let Some(name) = name {
                    item.pick(name, true).unwrap();
                    steps.push((id.clone(), active));
                    return true;
                }
            }
        }
        false
    }
}

impl Item {
    pub fn layout(&mut self, place: fn(&mut Items, &mut Option<[Spot; 2]>)) {
        if let Some(nodes) = &mut self.nodes {
            place(nodes, &mut self.ends);
            for member in nodes.0.values_mut() {
                member.layout(place);
            }
        }
        if let Some(v) = &mut self.variants {
            for other in Arc::make_mut(v).others.values_mut() {
                place(&mut other.nodes, &mut other.ends);
                for member in other.nodes.0.values_mut() {
                    member.layout(place);
                }
            }
        }
    }

    fn normalize(
        &mut self,
        controls: &[String],
        visit: &mut impl FnMut(&str, &mut Item),
        root: bool,
    ) {
        if root && let Some(variants) = &self.variants {
            self.pick(variants.names().min().unwrap().clone(), true)
                .unwrap();
        }
        if let Some(variants) = &mut self.variants {
            for body in Arc::make_mut(variants).others.values_mut() {
                body.nodes
                    .normalize(if root { controls } else { &[] }, visit);
                body.outputs.retain(|_, v| v.is_some());
            }
        }
        if let Some(nodes) = &mut self.nodes {
            nodes.normalize(controls, visit);
        }
    }
}

impl Sheet {
    pub fn group_bodies(
        &self,
        wanted: &std::collections::HashSet<&str>,
        mut visit: impl FnMut(&str, &mut Item),
    ) -> BTreeMap<String, Item> {
        let mut found = BTreeMap::new();
        self.nodes().walk(&mut |id, item| {
            if !wanted.contains(id) {
                return;
            }
            let mut item = item.clone();
            item.at = None;
            item.paper = None;
            item.name = None;
            item.independent = None;
            item.identity = None;
            item.origin = None;
            item.brought = None;
            item.closed.clear();
            item.inputs.values_mut().for_each(|wire| *wire = None);
            let inputs: Vec<_> = item.inputs.keys().cloned().collect();
            item.normalize(&inputs, &mut visit, true);
            let mut next = 0;
            let mut fresh = |_: &str| {
                next += 1;
                next.to_string()
            };
            copy(
                item.nodes.as_mut().unwrap(),
                item.outputs.get_or_insert_default(),
                &mut fresh,
                String::new,
            );
            if let Some(variants) = &mut item.variants {
                Arc::make_mut(variants).duplicate(&mut fresh, String::new);
            }
            found.insert(id.to_owned(), item);
        });
        found
    }

    pub fn reveal(&self, target: &str, steps: &mut Vec<(String, String)>) -> Result<Self, String> {
        let mut page = self.page();
        if !page.nodes.reveal(target, steps) {
            return Err("The group is gone.".into());
        }
        page.open(Form::Project).map_err(|e| e.why)
    }

    pub fn selections(&self, steps: Vec<(String, String)>) -> Result<Self, String> {
        let mut page = self.page();
        for (id, name) in steps {
            page.nodes
                .find_item(&id)
                .ok_or("The group is gone.")?
                .pick(name, true)?;
        }
        page.open(Form::Project).map_err(|e| e.why)
    }

    pub fn vary(
        &self,
        id: &str,
        change: Change,
        spec: &Interface,
        fresh: &mut impl FnMut(&str) -> String,
        identity: fn() -> String,
    ) -> Result<Self, String> {
        let mut page = self.page();
        let group = page
            .nodes
            .find_item(id)
            .filter(|item| item.nodes.is_some())
            .ok_or("That group is gone.")?;
        let variants = group.variants.get_or_insert_with(|| {
            let mut variants = Variants::first(spec);
            for setup in page.setups.iter().skip(1) {
                variants
                    .choices
                    .insert(setup.id.clone(), variants.active.clone());
            }
            Arc::new(variants)
        });
        if matches!(&change, Change::Rename(name) if *name == variants.active) {
            return Ok(self.clone());
        }
        if let Change::New(name) | Change::Rename(name) = &change
            && (name.trim().is_empty() || variants.names().any(|taken| name == taken))
        {
            return Err("Give each variant a different name.".into());
        }
        match change {
            Change::New(name) => {
                let mut body = Inside {
                    nodes: group.nodes.clone().unwrap(),
                    outputs: group.outputs.clone().unwrap_or_default(),
                    ends: group.ends,
                };
                copy(&mut body.nodes, &mut body.outputs, fresh, identity);
                group.switch(name, body, true);
            }
            Change::Rename(name) => {
                let variants = Arc::make_mut(variants);
                for chosen in variants.choices.values_mut() {
                    if *chosen == variants.active {
                        chosen.clone_from(&name);
                    }
                }
                variants.active = name;
            }
            Change::Pick(name) => group.pick(name, true)?,
            Change::Remove => {
                let next = variants
                    .others
                    .keys()
                    .next()
                    .cloned()
                    .ok_or("There is only one variant.")?;
                let variants = Arc::make_mut(variants);
                for chosen in variants.choices.values_mut() {
                    if *chosen == variants.active {
                        chosen.clone_from(&next);
                    }
                }
                let last = variants.others.len() == 1;
                group.pick(next, false)?;
                if last {
                    group.variants = None;
                }
            }
        }
        page.open(Form::Project).map_err(|error| error.why)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Shape;

    #[test]
    fn waiting_groups_cannot_share_a_computer_assignment() {
        let text = r#"{"nodes":{
            "stage":{"nodes":{},"independent":true,"identity":"same","variants":{
                "active":"Live","others":{"Film":{"nodes":{
                    "projector":{"nodes":{},"independent":true,"identity":"same"}
                }}}
            }}
        }}"#;
        assert!(Sheet::read(text, Form::Project).is_err());
        let unique = text.replacen("same", "stage", 1);
        let graph = Sheet::read(&unique, Form::Project).unwrap().graph;
        assert_eq!(graph.groups.len(), 1);
        assert_eq!(graph.project().filter_map(|n| n.identity).count(), 2);
    }

    #[test]
    fn switching_keeps_the_boundary_and_the_other_canvas() {
        let sheet = Sheet::read(
            r#"{"nodes":{
                "camera":{
                    "nodes":{"film":{"kind":"film","at":[33,17],"inputs":{"on":"in.Start"}}},
                    "inputs":{"Start":null},"outputs":{"Image":"film.photo"}
                },
                "preview":{"nodes":{},"inputs":{"Image":"camera.Image"}}
            }}"#,
            Form::Project,
        )
        .unwrap();
        let mut spec = Interface::default();
        spec.outputs.insert("Image".into(), Shape::Texture);
        let vary = |sheet: &Sheet, change| {
            let mut fresh = |_: &str| "copy".into();
            sheet
                .vary("camera", change, &spec, &mut fresh, || unreachable!())
                .unwrap()
        };
        let live = vary(&sheet, Change::New("Live".into()));
        let mut live = Sheet::read(&live.text(), Form::Project).unwrap();
        assert_eq!(live.places["copy"], [33., 17.]);
        let graph = &mut live.graph;
        assert_eq!(graph.nodes.len(), 1);
        assert_eq!(graph.nodes[0].id, "copy");
        assert!(graph.connections.iter().any(|c| c.to.node == "copy"));
        assert!(graph.wired("film", "on"));
        assert!(!graph.wired("film", "other"));
        assert_eq!(graph.connections.len(), 3);
        assert_eq!(
            graph.interfaces(&graph.routes().unwrap(), &Interfaces::default())["camera"].outputs,
            spec.outputs
        );
        let mut back = vary(&live, Change::Pick("Original".into()));
        let check = |graph: &mut Graph, shape| {
            let mut film = Interface::default();
            film.outputs.insert("photo".into(), shape);
            graph.check_variants(&graph.routes()?, &[("film".into(), film.into())].into())
        };
        assert!(check(&mut back.graph, Shape::Number).is_err());
        check(&mut back.graph, Shape::Texture).unwrap();
        let locked = back.graph.groups.clone();
        check(&mut back.graph, Shape::Texture).unwrap();
        assert!(locked.shares_storage(&back.graph.groups));
        let graph = &mut live.graph;
        for wire in &mut graph.connections {
            if wire.from.port == "Start" {
                wire.from.port = "Go".into();
            }
        }
        let camera = &mut graph.groups[0];
        camera.inputs[0] = "Go".into();
        Arc::make_mut(camera.variants.as_mut().unwrap()).port(true, "Start", Some("Go"));
        let restored = vary(&live, Change::Remove);
        assert_eq!(restored.places["film"], [33., 17.]);
        assert!(restored.graph.wired("film", "on"));
        assert_eq!(restored.graph.connections.len(), 3);
        assert_eq!(
            restored
                .graph
                .connections
                .iter()
                .find(|c| c.to.node == "film")
                .unwrap()
                .from
                .port,
            "Go"
        );
        assert!(restored.graph.groups[0].variants.is_none());
    }
}
