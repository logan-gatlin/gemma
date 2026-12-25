use super::{
    Editor,
    disk::{apart, blank},
    document::Refusal,
    files::Failure,
    parcel::{Parcel, amount},
    sources::Paths,
    workspace::Workspace,
};
use crate::export::name;
use futures::{StreamExt as _, channel::mpsc};
use gpui::{Context, Task, Window};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

pub(super) struct Ship {
    file: PathBuf,
    share: f32,
    _task: Task<()>,
}

impl Ship {
    fn start(parcel: Arc<Parcel>, file: PathBuf, cx: &mut Context<Editor>) -> Self {
        let (tell, mut news) = mpsc::unbounded();
        let to = file.clone();
        let made = apart(move || parcel.write(&to, |share| tell.unbounded_send(share).is_ok()));
        let task = cx.spawn(async move |this, cx| {
            while let Some(share) = news.next().await {
                let _ = this.update(cx, |this, cx| {
                    if let Some(ship) = &mut this.ship {
                        ship.share = share;
                    }
                    cx.notify();
                });
            }
            let made = made.await;
            let _ = this.update(cx, |this, cx| {
                let made = made.map(|made| made.map_err(|error| error.to_string()));
                let made = made.unwrap_or_else(|| Err("Gemma could not write the file.".into()));
                this.shipped(made, cx);
            });
        });
        Self {
            file,
            share: 0.,
            _task: task,
        }
    }

    pub fn name(&self) -> String {
        name(&self.file)
    }

    pub fn word(&self) -> String {
        format!("Exporting {:.0} %", self.share * 100.)
    }
}

impl Editor {
    pub(super) fn is_a_show(&self) -> bool {
        let kinds = &self.worker.library;
        let mut nodes = self.worker.snapshot.graph.nodes.iter();
        let screen = |kind: &str| {
            kinds
                .get(kind)
                .is_some_and(|kind| kind.metadata.window.is_some())
        };
        self.plate.controls().next().is_some() || nodes.any(|node| screen(&node.kind))
    }

    pub(super) fn plan_parcel(
        &self,
    ) -> Option<impl FnOnce() -> Result<Parcel, String> + Send + use<>> {
        let file = self.file()?.to_owned();
        let worker = &self.worker;
        let graph = &worker.snapshot.graph;
        let title = |node: &_| worker.title(&worker.snapshot, node).to_owned();
        let displays = &worker.previews.displays;
        let picks = Workspace::picks(graph, &worker.library, displays, title);
        let (workspace, library) = (self.capture(graph), worker.library.clone());
        let root = worker.snapshot.project.root.clone();
        Some(move || {
            let sources = Paths { root }.read()?;
            Parcel::plan(&file, &sources, &library, workspace, &picks)
        })
    }

    pub(super) fn send_parcel(
        &mut self,
        parcel: Arc<Parcel>,
        path: PathBuf,
        replace: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let to = path.clone();
        let clear = apart(move || {
            if path.is_dir() {
                let reason = "There is a folder with this name.";
                return Err(Failure::Other(reason.into()));
            }
            if !replace && path.exists() {
                return Err(Failure::Exists(path));
            }
            let folder = path.parent().unwrap_or(Path::new("/"));
            let writable = blank(folder).map(drop);
            writable.map_err(|error| Failure::Other(error.to_string()))
        });
        cx.spawn_in(window, async move |this, cx| {
            let clear = clear.await;
            let clear = clear.unwrap_or_else(|| {
                let reason = "Gemma could not write the file.";
                Err(Failure::Other(reason.into()))
            });
            let _ = this.update_in(cx, |this, window, cx| {
                if clear.is_ok() {
                    this.ship = Some(Ship::start(parcel, to, cx));
                }
                this.file_bar
                    .update(cx, |bar, cx| bar.answer(clear, window, cx));
            });
        })
        .detach();
    }

    fn shipped(&mut self, made: Result<u64, String>, cx: &mut Context<Self>) {
        let Some(ship) = &self.ship else { return };
        let name = ship.name();
        self.stop_ship(cx);
        match made {
            Ok(size) => self.say(None, format!("Exported {name}. {}", amount(size)), cx),
            Err(error) => self.warn(Refusal {
                text: format!("Could not export {name}. {error}"),
                cards: vec![],
            }),
        }
        cx.notify();
    }

    pub(super) fn stop_ship(&mut self, cx: &mut Context<Self>) {
        self.ship = None;
        self.file_bar.update(cx, |bar, cx| bar.film_over(cx));
    }
}
