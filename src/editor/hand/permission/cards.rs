use super::{
    Sight, address,
    flow::{Flow, end},
    label,
};
use crate::editor::{
    catalog::NodeKind,
    history::Way,
    stash::{Kinds, Saved},
    workspace::Workspace,
};
use gemma::{Access, Endpoint, FileRole, FileSlot, Graph, Interface, Node};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

pub(super) fn unknown() -> Option<String> {
    Some("make a change Gemma can’t verify".into())
}

fn access(kind: &NodeKind) -> Option<String> {
    let meta = &kind.metadata;
    let access = meta.access.or(meta.downloads.then_some(Access::Network))?;
    let name = label(&meta.name);
    Some(match access {
        Access::Network => format!("use {name}, which can access the network"),
        Access::Camera => format!("use {name}, which can capture your camera or screen"),
        Access::Microphone => format!("use {name}, which can turn on your microphone"),
    })
}

impl Sight<'_> {
    pub(super) fn browser(&self, id: &str) -> Option<String> {
        let worker = &self.editor.worker;
        let owner = worker.snapshot.routes.owner(id);
        let running = |group: &str| !group.is_empty() && worker.fleet.network(group).is_some();
        (running(owner) || worker.snapshot.node(id).is_none() && running(id))
            .then(|| "change a group running in a browser".into())
    }

    fn incoming(
        &self,
        at: &Endpoint,
        node: Option<&Node>,
        value: Option<&Value>,
    ) -> Option<String> {
        if let Some(why) = self.browser(&at.node) {
            return Some(why);
        }
        let node = node?;
        let worker = &self.editor.worker;
        let Some(kind) = worker.library.get(&node.kind) else {
            return unknown();
        };
        let capture = matches!(
            kind.metadata.access,
            Some(Access::Camera | Access::Microphone)
        );
        let key = at.port.as_str();
        if (!capture || key == "device" && value.is_none_or(|v| v.as_str() != Some("")))
            && let Some(why) = access(kind)
        {
            return Some(why);
        }
        let spec = worker
            .snapshot
            .interfaces
            .get(&node.id)
            .filter(|_| {
                worker
                    .snapshot
                    .node(&node.id)
                    .is_some_and(|old| old.kind == node.kind)
            })
            .map_or(&kind.interface, AsRef::as_ref);
        for slot in &spec.files {
            let writing = slot.role == FileRole::Target;
            if self.editor.fed_by(&node.id, &slot.key, key) {
                let Some(text) = value.and_then(|v| v.pointer(&slot.at)) else {
                    return Some(format!(
                        "send a file path to {}",
                        label(&kind.metadata.name)
                    ));
                };
                if let Some(why) = address(self.root(), text, writing) {
                    return Some(why);
                }
            } else if writing && (key == "save" || key.is_empty() || !kind.metadata.saves) {
                let target = self
                    .editor
                    .value_of(&node.id, &slot.key)
                    .or_else(|| node.saved(&slot.key));
                let Some(text) = target.and_then(|v| v.pointer(&slot.at)) else {
                    return unknown();
                };
                if let Some(why) = address(self.root(), text, true) {
                    return Some(why);
                }
            }
        }
        None
    }

    fn follow(&self, graph: &Graph, starts: Vec<(Endpoint, Option<&Value>)>) -> Option<String> {
        if starts.is_empty() {
            return None;
        }
        let flow = Flow::new(graph, &self.editor.worker.snapshot.interfaces);
        flow.follow(starts, |at, node, value| self.incoming(at, node, value))
    }

    pub(super) fn inputs(&self, starts: Vec<(Endpoint, Option<&Value>)>) -> Option<String> {
        self.follow(&self.editor.worker.snapshot.graph, starts)
    }

    pub(super) fn input(&self, id: &str, key: &str, value: Option<&Value>) -> Option<String> {
        self.inputs(vec![(end(id, key), value)])
    }

    fn fresh(&self, kind: &NodeKind, spec: &Interface, node: Option<&Node>) -> Option<String> {
        if let Some(why) = access(kind) {
            return Some(why);
        }
        spec.files.iter().find_map(|slot| {
            let value = node
                .and_then(|node| node.saved(&slot.key))
                .or_else(|| kind.metadata.config.get(&slot.key))
                .or_else(|| spec.written(&slot.key));
            self.new_file(slot, value?)
        })
    }

    fn new_file(&self, slot: &FileSlot, value: &Value) -> Option<String> {
        match value.pointer(&slot.at) {
            Some(text) => address(self.root(), text, slot.role == FileRole::Target),
            None => unknown(),
        }
    }

    pub(super) fn kind_permission(&self, key: &str) -> Option<String> {
        if let Some(saved) = self.editor.placed_state(key) {
            return self.saved(&saved);
        }
        let Some(kind) = self.editor.worker.library.get(key) else {
            return unknown();
        };
        self.fresh(kind, &kind.interface, None)
    }

    pub(super) fn saved(&self, saved: &Saved) -> Option<String> {
        match saved.open() {
            Ok((clip, _)) => self.brought(&clip),
            Err(_) => unknown(),
        }
    }

    pub(super) fn brought(&self, clip: &Workspace) -> Option<String> {
        let library = &self.editor.worker.library;
        let kinds = Kinds::of(library);
        let wired: HashSet<_> = clip
            .graph
            .connections
            .iter()
            .map(|wire| (&wire.to.node, &wire.to.port))
            .collect();
        for node in &clip.graph.nodes {
            let key = kinds.key(&node.kind).unwrap_or(&node.kind);
            let Some(kind) = library.get(key) else {
                return unknown();
            };
            if let Some(why) = access(kind) {
                return Some(why);
            }
            let fields = clip
                .resources
                .get(&node.id)
                .into_iter()
                .flat_map(|r| &r.files);
            for slot in fields.chain(&kind.interface.files) {
                if wired.contains(&(&node.id, &slot.key)) {
                    return Some(format!(
                        "connect a file path to {}",
                        label(&kind.metadata.name)
                    ));
                }
                let value = node
                    .saved(&slot.key)
                    .or_else(|| kind.metadata.config.get(&slot.key))
                    .or_else(|| kind.interface.written(&slot.key));
                if let Some(why) = value.and_then(|v| self.new_file(slot, v)) {
                    return Some(why);
                }
            }
        }
        for entry in clip.graph.project() {
            if let Some(item) = entry.parked
                && let Some(fields) = entry.resources
            {
                for slot in &fields.files {
                    let value = item
                        .args
                        .as_ref()
                        .and_then(|a| a.get(&slot.key))
                        .or_else(|| item.values.as_ref()?.get(&slot.key));
                    if let Some(why) = value.and_then(|v| self.new_file(slot, v)) {
                        return Some(why);
                    }
                }
            }
        }
        None
    }

    pub(super) fn duplicate(&self, mut next: Vec<String>) -> Option<String> {
        let worker = &self.editor.worker;
        let snapshot = &worker.snapshot;
        let groups: HashMap<_, _> = snapshot
            .graph
            .groups
            .iter()
            .map(|g| (&g.id, &g.members))
            .collect();
        let mut seen = HashSet::new();
        while let Some(id) = next.pop() {
            if !seen.insert(id.clone()) {
                continue;
            }
            if let Some(members) = groups.get(&id) {
                next.extend(members.iter().cloned());
                continue;
            }
            let Some(node) = snapshot.node(&id) else {
                return unknown();
            };
            let Some(kind) = worker.library.get(&node.kind) else {
                return unknown();
            };
            let spec = snapshot
                .interfaces
                .get(&id)
                .map_or(&kind.interface, AsRef::as_ref);
            if let Some(why) = self.fresh(kind, spec, Some(node)) {
                return Some(why);
            }
            next.extend(node.children().map(str::to_owned));
        }
        None
    }

    pub(super) fn history_permission(&self, way: Way, times: usize) -> Option<String> {
        self.graph_changes(self.editor.history.changes(way, times))
    }

    pub(super) fn variant(&self, id: Option<&str>, change: &gemma::Change) -> Option<String> {
        let snapshot = &self.editor.worker.snapshot;
        let sheet = gemma::Sheet::from(snapshot.graph.clone());
        let changed = match id {
            Some(id) => {
                let Some(spec) = snapshot.interfaces.get(id) else {
                    return unknown();
                };
                sheet.vary(
                    id,
                    change.clone(),
                    spec,
                    &mut |_| crate::peers::group_identity(),
                    crate::peers::group_identity,
                )
            }
            None => sheet.setup(change.clone(), crate::peers::group_identity),
        };
        match changed {
            Ok(sheet) => self.graph_changes([(false, sheet.graph)]),
            Err(_) => unknown(),
        }
    }

    fn graph_changes(&self, changes: impl IntoIterator<Item = (bool, Graph)>) -> Option<String> {
        let worker = &self.editor.worker;
        let kinds = Kinds::of(&worker.library);
        let mut previous = None;
        for (code, mut graph) in changes {
            if code {
                return Some("change code in this project".into());
            }
            let old: &Graph = previous.as_ref().unwrap_or(&worker.snapshot.graph);
            let nodes: HashMap<_, _> = old.nodes.iter().map(|n| (&n.id, n)).collect();
            let mut starts = vec![];
            for node in &mut graph.nodes {
                if let Some(key) = kinds.key(&node.kind) {
                    node.set_kind(key);
                }
            }
            for node in &graph.nodes {
                let Some(before) = nodes.get(&node.id).filter(|n| n.kind == node.kind) else {
                    let Some(kind) = worker.library.get(&node.kind) else {
                        return unknown();
                    };
                    if let Some(why) = self.fresh(kind, &kind.interface, Some(node)) {
                        return Some(why);
                    }
                    continue;
                };
                let keys = |n: &Node| {
                    n.args
                        .keys()
                        .chain(n.config.keys())
                        .cloned()
                        .collect::<HashSet<_>>()
                };
                for key in keys(before).union(&keys(node)) {
                    if before.saved(key) != node.saved(key) {
                        starts.push((end(&node.id, key), node.saved(key)));
                    }
                }
            }
            let wires: HashMap<_, _> = old
                .connections
                .iter()
                .map(|wire| (&wire.to, &wire.from))
                .collect();
            for wire in &graph.connections {
                if wires.get(&wire.to) != Some(&&wire.from) {
                    starts.push((wire.to.clone(), None));
                }
            }
            if let Some(why) = self.follow(&graph, starts) {
                return Some(why);
            }
            previous = Some(graph);
        }
        None
    }
}
