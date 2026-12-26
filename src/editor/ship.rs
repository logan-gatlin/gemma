use super::{
    Editor,
    disk::apart,
    files::Put,
    parcel::{Parcel, amount, shows, stored},
    sources::Paths,
    workspace::Workspace,
};
use crate::{export::name, keeping::Taken};
use futures::{StreamExt as _, channel::mpsc};
use gpui::{Context, Task, Window};
use std::{collections::BTreeSet, io, path::PathBuf, sync::Arc};

fn said(error: io::Error) -> String {
    match error.kind() {
        io::ErrorKind::AlreadyExists => "Another file has this name now.".into(),
        _ => error.to_string(),
    }
}

pub(super) struct Ship {
    file: PathBuf,
    share: f32,
    _task: Task<()>,
}

impl Ship {
    fn start(
        parcel: Arc<Parcel>,
        left: BTreeSet<String>,
        put: Put,
        cx: &mut Context<Editor>,
    ) -> Self {
        let (tell, mut news) = mpsc::unbounded();
        let file = put.path.clone();
        let made = apart(move || {
            let tell = |share| tell.unbounded_send(share).is_ok();
            let taken = Taken::agreed(put.stamp(&put.path));
            parcel.write(&put.path, &taken, &left, tell)
        });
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
                let made = made.map(|made| made.map_err(said));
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
        let worker = &self.worker;
        shows(&self.panel, &worker.snapshot.graph, &worker.library)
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
        let kept = worker.ask(stored);
        Some(move || {
            let sources = Paths { root }.read()?;
            let kept = kept.recv().map_err(|_| "Gemma’s engine has stopped.")??;
            Parcel::plan(&file, &sources, &library, workspace, &picks, kept)
        })
    }

    pub(super) fn send_parcel(
        &mut self,
        parcel: Arc<Parcel>,
        left: BTreeSet<String>,
        put: Put,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.ship = Some(Ship::start(parcel, left, put, cx));
        self.answer_put(Ok(()), window, cx);
    }

    fn shipped(&mut self, made: Result<(u64, Option<String>), String>, cx: &mut Context<Self>) {
        let Some(ship) = &self.ship else { return };
        let name = ship.name();
        self.stop_ship(cx);
        match made {
            Ok((_, Some(said))) => self.warn(said.into()),
            Ok((size, None)) => self.say(None, format!("Exported {name}. {}", amount(size)), cx),
            Err(error) => self.warn(format!("Could not export {name}. {error}").into()),
        }
        cx.notify();
    }

    pub(super) fn stop_ship(&mut self, cx: &mut Context<Self>) {
        self.ship = None;
        self.file_bar.update(cx, |bar, cx| bar.film_over(cx));
    }
}
