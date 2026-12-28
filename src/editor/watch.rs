use super::{
    Editor,
    catalog::NodeKind,
    parts::Displays,
    projects,
    worker::{Snapshot, Worker},
    workspace::Workspace,
};
use crate::peers::{
    Key,
    watch::{Holder, Invitation, Page, Watch},
};
use base64::{Engine as _, prelude::BASE64_STANDARD};
use gpui::{Context, Window};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    sync::Arc,
};

#[derive(Serialize, Deserialize)]
struct Drawing {
    text: String,
    kinds: BTreeMap<String, gemma::Metadata>,
    nodes: gemma::Interfaces,
}

pub(super) struct Visit {
    pub watch: Watch,
    pub title: String,
    pub message: Option<String>,
    pub holder: Holder,
    _folder: tempfile::TempDir,
    displays: Displays,
    first: bool,
    fit: bool,
}

impl Visit {
    pub fn folder() -> Result<tempfile::TempDir, String> {
        let cache = dirs::cache_dir()
            .ok_or("This computer has no cache folder.")?
            .join("gemma");
        std::fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
        tempfile::Builder::new()
            .prefix("watch-")
            .tempdir_in(cache)
            .map_err(|e| e.to_string())
    }
}

impl Editor {
    pub(super) fn watching(
        key: Key,
        folder: tempfile::TempDir,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut editor = Self::with_worker(Worker::rest(), window, cx);
        let (watch, rx) = Watch::start::<Drawing>(key);
        editor.visit = Some(Visit {
            watch,
            _folder: folder,
            displays: Default::default(),
            first: true,
            fit: true,
            title: "Watch show".into(),
            message: Some("Connecting…".into()),
            holder: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            while let Ok(result) = rx.recv().await {
                let received = this.update(cx, |editor, cx| {
                    let Some(visit) = editor.visit.as_mut() else {
                        return false;
                    };
                    let page = match result {
                        Ok(page) => page,
                        Err(message) => {
                            if visit.message.as_ref() != Some(&message) {
                                visit.message = Some(message);
                                cx.notify();
                            }
                            return true;
                        }
                    };
                    match editor.read_show(page) {
                        Ok(true) => cx.notify(),
                        Ok(false) => {}
                        Err(error) => {
                            editor.visit.as_mut().unwrap().message = Some(error);
                            cx.notify();
                            return false;
                        }
                    }
                    true
                });
                if !matches!(received, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
        editor
    }

    fn read_show(&mut self, page: Page<Drawing>) -> Result<bool, String> {
        let visit = self.visit.as_mut().unwrap();
        let mut repaint = page.graph.is_some()
            || visit.message != page.message
            || visit.holder != page.holder
            || visit.title != page.title;
        visit.title = page.title;
        visit.message = page.message;
        visit.holder = page.holder;
        if let Some(drawing) = page.graph {
            let mut workspace = Workspace::parse(drawing.text.as_bytes())?;
            if workspace.graph.nodes.iter().any(|node| {
                !drawing.nodes.contains_key(&node.id) || !drawing.kinds.contains_key(&node.kind)
            }) {
                return Err("The show is missing a node definition.".into());
            }
            let mut snapshot = Snapshot::of(
                workspace.graph,
                drawing.nodes,
                Default::default(),
                Default::default(),
            )
            .map_err(|e| e.to_string())?;
            snapshot.brought = workspace.brought;
            self.worker.library = drawing
                .kinds
                .into_iter()
                .map(|(name, meta)| {
                    let kind = NodeKind::unread(&name, Some(&meta));
                    (name, Arc::new(kind))
                })
                .collect();
            self.worker
                .previews
                .displays
                .retain(|id, _| snapshot.interfaces.contains_key(id));
            *self.worker.snapshot = snapshot;
            let first = std::mem::take(&mut visit.first);
            self.check_levels();
            if !first {
                workspace.layout.camera = self.workspace_view()
            }
            self.restore_layout(workspace.layout, !first);
            self.relayout();
            self.canvas.owe_all();
        }
        if !page.frames.is_empty() {
            let visit = self.visit.as_mut().unwrap();
            let fit = std::mem::take(&mut visit.fit);
            let mut changed = HashSet::new();
            let mut flowing = HashSet::new();
            let mut errors = BTreeMap::new();
            let mut channels = BTreeMap::new();
            let view = &mut self.worker.previews;
            for frame in page.frames {
                flowing.extend(frame.flowing.iter().cloned());
                errors.extend(frame.errors);
                channels.extend(frame.channels);
                let prints = frame
                    .prints
                    .into_iter()
                    .filter_map(|(i, print)| {
                        Some((i, Arc::new(BASE64_STANDARD.decode(print).ok()?)))
                    })
                    .collect::<std::collections::HashMap<_, _>>();
                let displays =
                    visit
                        .displays
                        .decode(frame.displays, frame.parts.into(), prints.into());
                for (id, display) in displays {
                    if self.worker.snapshot.node(&id).is_some() {
                        changed.insert(id.clone());
                        view.displays.insert(id, display);
                    }
                }
            }
            if errors != view.errors {
                changed.extend(errors.keys().chain(view.errors.keys()).cloned());
                view.errors = errors;
            }
            if channels != view.channels {
                view.channels = channels;
                repaint = true;
            }
            let wires = *view.flowing != flowing;
            if wires {
                view.flowing = Arc::new(flowing);
            }
            if !changed.is_empty() || wires {
                repaint = true;
                let groups = changed
                    .iter()
                    .filter(|id| !self.here(id))
                    .map(|id| self.holder(id).to_owned())
                    .collect::<Vec<_>>();
                changed.extend(groups);
                self.relayout_cards(Some(&changed));
                self.canvas.owe(changed);
                if fit {
                    self.viewport = Default::default()
                }
            }
        }
        Ok(repaint)
    }

    pub(super) fn share(&mut self, offer: Option<Invitation>) -> Result<(), String> {
        let path = self.file().ok_or("Open a project to share it.")?;
        let host = self.worker.fleet.share(projects::title(path), offer)?;
        self.worker.show_to_guests();
        self.host = Some(host);
        self.publish();
        Ok(())
    }

    pub(super) fn publish(&self) {
        let Some(host) = &self.host else { return };
        if self.worker.starting() || self.worker.reloading() {
            return;
        }
        let snapshot = &self.worker.snapshot;
        let workspace = self.worker.capture(self.layout_of(&snapshot.graph));
        let kinds = self.worker.named();
        let nodes = snapshot.interfaces.clone();
        host.publish(move || {
            let routes = workspace.graph.routes().unwrap_or_default();
            let owners = workspace
                .graph
                .nodes
                .iter()
                .map(|n| (n.id.clone(), routes.owner(&n.id).to_owned()))
                .collect();
            (
                Drawing {
                    text: workspace.text(),
                    kinds,
                    nodes,
                },
                owners,
            )
        })
    }
}
