mod casts;
mod choices;
mod naming;
mod photos;

use super::{authoring::packages::Want, *};
use crate::editor::{
    catalog::NodeKind,
    clipboard::Transfer,
    projects::{self, home},
    sources::{editable, split},
    stash::{Kinds, Note, Refusal, Saved, Stamps, Trashed, folder, list, remove},
    tabs,
};
use casts::Known;
use gemma::Interface;
use gpui::{ScrollHandle, Task};
pub(super) use naming::Naming;
use photos::Photos;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

#[derive(Default)]
pub(in crate::editor) struct Stash {
    pub(in crate::editor) project: Option<super::files::Writing>,
    list: Vec<Arc<Saved>>,
    scan: Option<Task<()>>,
    due: bool,
    photos: Photos,
    casts: HashMap<PathBuf, Known>,
    ends: HashMap<PathBuf, (Stamps, Option<Arc<Interface>>)>,
    seeing: Option<Task<()>>,
    seen: bool,
}

#[derive(Clone)]
pub(super) enum Thing {
    Node(String),
    Saved(Arc<Saved>),
    Project(projects::Target),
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
        let packages = self.worker.snapshot.project.packages.values();
        let packages: Vec<_> = packages.map(|package| package.dir.clone()).collect();
        let known = self.stash.list.clone();
        let found = cx.background_spawn(async move { list(&folder, &packages, &known) });
        self.stash.scan = Some(cx.spawn(async move |this, cx| {
            let found = found.await;
            let _ = this.update(cx, |this, cx| {
                let stash = &mut this.stash;
                stash.scan = None;
                let mut pairs = found.iter().zip(&stash.list);
                let same = found.len() == stash.list.len() && pairs.all(|(a, b)| Arc::ptr_eq(a, b));
                if !same {
                    stash.stop_seeing();
                    stash.seen = false;
                    let paths: HashSet<_> =
                        found.iter().map(|saved| saved.path.as_path()).collect();
                    stash.photos.retain(|path| paths.contains(path));
                    stash.list = found;
                    this.showroom.outdate();
                    this.foresee(true, cx);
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
            Thing::Project(path) => Some((projects::title(path), path.path.clone())),
        }
    }

    pub(in crate::editor) fn owns(&self, kind: &str) -> bool {
        let project = &self.worker.snapshot.project;
        let kind = self.worker.library.get(kind);
        kind.is_some_and(|kind| editable(project, split(&kind.stem).0))
    }

    pub(super) fn owns_thing(&self, thing: &Thing) -> bool {
        match thing {
            Thing::Node(kind) => self.owns(kind),
            Thing::Saved(saved) => !saved.shipped,
            Thing::Project(path) => home::own(path).is_some(),
        }
    }

    fn used_here(&self, kind: &str) -> bool {
        self.worker
            .library
            .get(kind)
            .is_some_and(|entry| entry.used_by(&self.worker.snapshot.graph, kind))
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
            Thing::Project(path) if !self.may_remove(&path, cx) => {
                self.refuse_at(at, "This project is open.");
            }
            Thing::Project(path) => {
                let gallery = self.gallery.clone();
                if let Some(gallery) = &gallery {
                    gallery.update(cx, |gallery, cx| gallery.throw(path.path.clone(), cx));
                }
                let project = path.clone();
                let work = cx.background_spawn(async move {
                    path.check()?;
                    let name = projects::title(&path);
                    let note = Note::in_trash(&name, home::remove(&path)?);
                    Ok((path.path, Some(note)))
                });
                self.follow_project(at, work, cx, move |done, cx| {
                    if let Some(gallery) = gallery {
                        gallery.update(cx, |gallery, cx| gallery.thrown(&project, done, cx));
                    }
                });
            }
        }
    }

    pub(super) fn bring_back(&mut self, trashed: Trashed, cx: &mut Context<Self>) {
        self.work(self.pointer, cx, move || {
            Ok(trashed.restore()?.map(Note::from))
        });
    }

    pub(super) fn copy_project(
        &mut self,
        project: projects::Target,
        at: Pos,
        cx: &mut Context<Self>,
    ) {
        let work = cx.background_spawn(async move {
            project.check()?;
            Ok((home::duplicate(&project)?, None))
        });
        self.follow_project(at, work, cx, |_, _| {});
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
            let _ = this.update(cx, |this, cx| this.finish_work(at, result, cx));
        })
        .detach();
    }

    fn follow_project(
        &mut self,
        at: Pos,
        work: Task<Result<(PathBuf, Option<Note>), Refusal>>,
        cx: &mut Context<Self>,
        then: impl FnOnce(bool, &mut Context<Self>) + 'static,
    ) {
        let writing = self.stash.project.insert(Default::default()).clone();
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                then(result.is_ok(), cx);
                let outcome = result
                    .as_ref()
                    .map(|(path, _)| path.clone())
                    .map_err(|why| why.clone().text());
                let _ = writing.set(outcome);
                this.finish_work(at, result.map(|(_, note)| note), cx);
            });
        })
        .detach();
    }

    fn finish_work(
        &mut self,
        at: Pos,
        result: Result<Option<Note>, Refusal>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(Some(note)) => self.say(at, note, cx),
            Ok(None) => {}
            Err(refusal) => self.refuse_at(at, refusal.text()),
        }
        self.look_again(cx);
        cx.notify();
    }

    pub(super) fn may_remove(&self, project: &Path, cx: &gpui::App) -> bool {
        let shares = |own: PathBuf| {
            let gallery = self.gallery.as_ref();
            gallery.is_some_and(|gallery| gallery.read(cx).shares(&own, project))
        };
        tabs::may_rename(project, cx)
            && !tabs::is_open(project, cx)
            && !home::own(project).is_some_and(shares)
    }

    pub(super) fn look_again(&mut self, cx: &mut Context<Self>) {
        self.rescan_stash(cx);
        if let Some(gallery) = &self.gallery {
            gallery.update(cx, Gallery::look);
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
