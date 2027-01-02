use super::{Sight, end, file, unknown};
use crate::editor::{
    clipboard::Clip,
    hand::{
        Of,
        step::{Menu, file_path},
    },
    view::{Asks, Effect, Petal, files::Errand},
};
use gemma::Endpoint;
use serde_json::Value;

impl Sight<'_> {
    fn paste(&self) -> Option<String> {
        let Some(clip) = self.editor.clipped(self.cx) else {
            return unknown();
        };
        match clip {
            Clip::Cards(clip) => {
                if clip
                    .project
                    .as_deref()
                    .is_some_and(|from| from != self.root())
                    && clip
                        .graph
                        .project()
                        .any(|entry| entry.kind.is_some_and(|kind| !kind.contains('#')))
                {
                    return Some("bring code from another project".into());
                }
                self.brought(&clip)
                    .or_else(|| self.browser(self.editor.open_group()?))
            }
            Clip::Files(paths) => paths.iter().find_map(|path| file(self.root(), path, false)),
            Clip::Broken(_) => None,
        }
    }

    fn defaults(&self, inputs: Vec<Endpoint>) -> Option<String> {
        let worker = &self.editor.worker;
        let mut starts = Vec::new();
        for at in inputs {
            let Some(node) = worker.snapshot.node(&at.node) else {
                return unknown();
            };
            let Some(kind) = worker.library.get(&node.kind) else {
                return unknown();
            };
            let value = kind
                .metadata
                .config
                .get(&at.port)
                .or_else(|| kind.interface.written(&at.port));
            if node.saved(&at.port) != value {
                starts.push((at, value));
            }
        }
        self.inputs(starts)
    }

    fn choose_node(&self, of: &Of, name: &str) -> Option<String> {
        let Ok((kind, _)) = self.editor.kind_called(name) else {
            return unknown();
        };
        if let Some(why) = self.kind_permission(&kind) {
            return Some(why);
        }
        match of {
            Of::Paper => self.browser(self.editor.open_group()?),
            Of::Cards(cards) => {
                let ids: Option<std::collections::HashSet<_>> =
                    cards.iter().map(|card| card.id.as_ref()).collect();
                let Some(ids) = ids else { return unknown() };
                let graph = &self.editor.worker.snapshot.graph;
                let changed = graph
                    .connections
                    .iter()
                    .filter(|wire| ids.contains(&wire.from.node));
                self.inputs(changed.map(|wire| (wire.to.clone(), None)).collect())
                    .or_else(|| self.browser(self.editor.open_group()?))
            }
            Of::Cable(_, to) | Of::Socket(to) => match to.end() {
                Some(to) => self.inputs(vec![(to, None)]),
                None => unknown(),
            },
            Of::Gemma | Of::Project | Of::Library => unknown(),
        }
    }

    pub(super) fn menu_permission(&self, menu: &Menu) -> Option<String> {
        if menu.say.is_some() {
            return None;
        }
        let Some(petals) = self.petals(&menu.of) else {
            return unknown();
        };
        let Some(petal) = Petal::find(&petals, &menu.choose) else {
            return unknown();
        };
        let snapshot = &self.editor.worker.snapshot;
        match &petal.effect {
            Some(Effect::Ask(what)) => return Some((*what).into()),
            Some(Effect::Device(target, address)) => {
                return self.input(
                    &target.node,
                    &target.key,
                    Some(&Value::String(address.clone())),
                );
            }
            Some(Effect::Paste) => return self.paste(),
            Some(Effect::Travel(way)) => return self.history_permission(*way, 1),
            Some(Effect::Again) => {
                return match self.editor.file() {
                    Some(path) => self.project_path(self.root(), path, false),
                    None => unknown(),
                };
            }
            Some(Effect::Save) => {
                return self
                    .editor
                    .file()
                    .and_then(|path| file(self.root(), path, true));
            }
            Some(Effect::Folder(path)) => return file(self.root(), path, false),
            Some(Effect::Place(key)) => return self.kind_permission(key),
            Some(Effect::Between(key, saved, to)) => {
                let added = match saved {
                    Some(saved) => self.saved(saved),
                    None => self.kind_permission(key),
                };
                return added.or_else(|| self.inputs(vec![(to.clone(), None)]));
            }
            Some(Effect::Wear(id, saved)) => {
                return self.saved(saved).or_else(|| self.input(id, "", None));
            }
            Some(Effect::Duplicate) => {
                let Of::Cards(cards) = &menu.of else {
                    return unknown();
                };
                let Some(ids) = cards
                    .iter()
                    .map(|c| c.id.clone())
                    .collect::<Option<Vec<_>>>()
                else {
                    return unknown();
                };
                return self
                    .duplicate(ids)
                    .or_else(|| self.browser(self.editor.open_group()?));
            }
            Some(Effect::Input(at)) => return self.inputs(vec![(at.clone(), None)]),
            Some(Effect::Unplug(socket)) => {
                let mut starts = vec![];
                for wire in &snapshot.graph.connections {
                    let end = if socket.input { &wire.to } else { &wire.from };
                    if end == &socket.endpoint {
                        let fallback = snapshot
                            .node(&wire.to.node)
                            .and_then(|n| n.saved(&wire.to.port));
                        starts.push((wire.to.clone(), fallback));
                    }
                }
                return self.inputs(starts);
            }
            Some(Effect::Reset(ids)) => {
                let mut starts = vec![];
                for id in ids {
                    let Some(node) = snapshot.node(id) else {
                        return unknown();
                    };
                    let keys = node.args.keys().chain(node.config.keys());
                    starts.extend(keys.map(|key| end(id, key)));
                }
                return self.defaults(starts);
            }
            Some(Effect::Argument(target)) => {
                return self.defaults(vec![end(&target.node, &target.key)]);
            }
            Some(Effect::Variant(id, change)) => return self.variant(id.as_deref(), change),
            None => {}
        }
        match (petal.asks, menu.with.as_deref()) {
            (Asks::Node, Some(name)) => self.choose_node(&menu.of, name),
            (Asks::Code | Asks::Copy, _) | (Asks::Node, None) => unknown(),
            (Asks::File(errand), Some(with)) => {
                let Ok(path) = file_path(with) else {
                    return unknown();
                };
                if matches!(errand, Errand::Open | Errand::Save) {
                    return self.project_path(self.root(), &path, errand.saves());
                }
                let path = if errand.saves() {
                    errand.finish(path)
                } else {
                    path
                };
                file(self.root(), &path, errand.saves())
            }
            (Asks::File(_), None) | (Asks::Words | Asks::Line(_) | Asks::Nothing, _) => None,
        }
    }
}
