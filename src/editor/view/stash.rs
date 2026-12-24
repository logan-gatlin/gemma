mod choices;
mod naming;
mod photos;

use super::{
    files::{AMBER, LIT, RED},
    library::one_line,
    menu::{DIM, WIDTH},
    *,
};
use crate::editor::{
    catalog::NodeKind,
    clipboard::Transfer,
    projects::{self, home},
    sources::{editable, split},
    stash::{Kinds, Note, Refusal, Saved, Trashed, folder, list, remove},
};
use gpui::{ScrollHandle, Task};
pub(super) use naming::Naming;
use photos::Photos;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

#[derive(Default)]
pub(in crate::editor) struct Stash {
    list: Vec<Arc<Saved>>,
    scan: Option<Task<()>>,
    due: bool,
    worn: HashMap<String, String>,
    photos: Photos,
}

#[derive(Clone)]
pub(super) enum Thing {
    Node(String),
    Saved(Arc<Saved>),
    Project(PathBuf),
}

fn taken(name: &str) -> String {
    format!("There is already one with the name {name}.")
}

impl Stash {
    pub(in crate::editor) fn wear(&mut self, node: &str, name: String) {
        self.worn.insert(node.to_owned(), name);
    }

    pub(super) fn unwear(&mut self, node: &str) {
        self.worn.remove(node);
    }

    pub(in crate::editor) fn leave(&mut self) {
        self.worn.clear();
    }
}

impl Editor {
    pub(in crate::editor) fn rescan_stash(&mut self, cx: &mut Context<Self>) {
        if self.film.is_some() {
            return;
        }
        if self.stash.scan.is_some() {
            self.stash.due = true;
            return;
        }
        let Some(folder) = folder(&self.worker.snapshot.project.root) else {
            return;
        };
        let known = self.stash.list.clone();
        let found = cx.background_spawn(async move { list(&folder, &known) });
        self.stash.scan = Some(cx.spawn(async move |this, cx| {
            let found = found.await;
            let _ = this.update(cx, |this, cx| {
                let stash = &mut this.stash;
                stash.scan = None;
                let mut pairs = found.iter().zip(&stash.list);
                let same = found.len() == stash.list.len() && pairs.all(|(a, b)| Arc::ptr_eq(a, b));
                if !same {
                    stash.list = found;
                    this.tray.outdate();
                    cx.notify();
                }
                if std::mem::take(&mut this.stash.due) {
                    this.rescan_stash(cx);
                }
            });
        }));
    }

    pub(super) fn kinds(&self) -> Kinds<'_> {
        Kinds::of(&self.worker.library)
    }

    pub(super) fn all_saved(&self) -> &[Arc<Saved>] {
        &self.stash.list
    }

    fn definition(&self, id: &str) -> Option<&Arc<NodeKind>> {
        self.worker.library.get(self.node_kind(id)?)
    }

    pub(super) fn named_thing(&self, thing: &Thing) -> Option<(String, PathBuf)> {
        match thing {
            Thing::Node(kind) => {
                let kind = self.worker.library.get(kind)?;
                let path = self.worker.snapshot.project.nodes.get(&kind.stem)?;
                Some((kind.metadata.name.clone(), path.clone()))
            }
            Thing::Saved(saved) => Some((saved.name.clone(), saved.path.clone())),
            Thing::Project(path) => Some((projects::title(path), path.clone())),
        }
    }

    pub(super) fn owns(&self, kind: &str) -> bool {
        let project = &self.worker.snapshot.project;
        let kind = self.worker.library.get(kind);
        kind.is_some_and(|kind| editable(project, split(&kind.stem).0))
    }

    fn used_here(&self, kind: &str) -> bool {
        let mut nodes = self.worker.snapshot.graph.nodes.iter();
        nodes.any(|node| node.kind == kind)
    }

    pub(super) fn throw_away(&mut self, thing: Thing, at: Pos, cx: &mut Context<Self>) {
        match thing {
            Thing::Node(kind) => {
                self.act_at(at);
                self.worker.queue(Edit::Trash(kind));
            }
            Thing::Saved(saved) => self.work(at, cx, move || {
                Ok(Some(Note::in_trash(&saved.name, remove(&saved.path)?)))
            }),
            Thing::Project(path) => self.work(at, cx, move || {
                let name = projects::title(&path);
                Ok(Some(Note::in_trash(&name, home::remove(&path)?)))
            }),
        }
    }

    pub(super) fn bring_back(&mut self, trashed: Trashed, cx: &mut Context<Self>) {
        self.work(self.pointer, cx, move || {
            trashed.restore()?;
            Ok(None)
        });
    }

    pub(super) fn copy_project(&mut self, project: PathBuf, at: Pos, cx: &mut Context<Self>) {
        self.work(at, cx, move || {
            home::duplicate(&project)?;
            Ok(None)
        });
    }

    fn work(
        &mut self,
        at: Pos,
        cx: &mut Context<Self>,
        work: impl FnOnce() -> Result<Option<Note>, Refusal> + Send + 'static,
    ) {
        let work = cx.background_spawn(async move { work() });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(Some(note)) => this.say(at, note, cx),
                    Ok(None) => {}
                    Err(Refusal::Taken(name)) => this.refuse_at(at, taken(&name)),
                    Err(Refusal::Other(reason)) => this.refuse_at(at, reason),
                }
                this.look_again(cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn project_lock(
        &self,
        project: &Path,
        whole: bool,
        cx: &gpui::App,
    ) -> Option<&'static str> {
        let Some(own) = home::own(project) else {
            return Some("It is not in your projects folder.");
        };
        if self.file().is_some_and(|file| file.starts_with(&own)) {
            return Some("It is open.");
        }
        let shared = whole && self.gallery.read(cx).shares(&own, project);
        shared.then_some("Its folder has other projects in it.")
    }

    fn look_again(&mut self, cx: &mut Context<Self>) {
        self.rescan_stash(cx);
        if self.file_bar.read(cx).gallery() {
            let current = self.file().map(Path::to_owned);
            self.gallery
                .update(cx, |gallery, cx| gallery.look(current, cx));
        }
    }

    pub(super) fn insides(&self, saved: &Saved) -> Option<String> {
        let kinds = self.kinds();
        let names = saved.stems().map(|stem| {
            let kind = kinds.key(stem).and_then(|key| self.worker.library.get(key));
            kind.map_or_else(|| stem.to_owned(), |kind| kind.metadata.name.clone())
        });
        words::all(names, 5)
    }

    pub(super) fn company(&self, saved: &Saved) -> Option<String> {
        let kinds = self.kinds();
        let names = saved.cards.iter().filter(|card| !card.main).map(|card| {
            let Some(stem) = &card.kind else {
                return "a group".to_owned();
            };
            let key = kinds.key(stem);
            let kind = key.and_then(|key| self.worker.library.get(key));
            kind.map_or_else(|| stem.clone(), |kind| kind.metadata.name.clone())
        });
        words::all(names, 4)
    }
}
