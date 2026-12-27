use super::{
    Editor,
    disk::apart,
    files::Put,
    parcel::{Parcel, Presentation, amount, presentation, stored},
    sources::Paths,
};
use crate::{export::name, keeping::Taken};
use futures::{StreamExt as _, channel::mpsc};
use gpui::{Context, Window};
use std::{collections::BTreeSet, io, sync::Arc};

fn said(error: io::Error) -> String {
    match error.kind() {
        io::ErrorKind::AlreadyExists => "Another file has this name now.".into(),
        _ => error.to_string(),
    }
}

impl Editor {
    pub(super) fn presentation(&self) -> Presentation {
        let worker = &self.worker;
        presentation(
            &worker.snapshot.project,
            &worker.snapshot.graph,
            self.panel.controls().next().is_some(),
            worker.status.presents,
        )
    }

    pub(super) fn plan_parcel(
        &self,
    ) -> Option<impl FnOnce() -> Result<Parcel, String> + Send + use<>> {
        let file = self.file()?.to_owned();
        let worker = &self.worker;
        let graph = &worker.snapshot.graph;
        let (workspace, library) = (self.capture(graph), worker.library.clone());
        let root = worker.snapshot.project.root.clone();
        let kept = worker.ask(stored);
        Some(move || {
            let sources = Paths { root }.read()?;
            let kept = kept.recv().map_err(|_| "Gemma’s engine has stopped.")??;
            Parcel::plan(&file, &sources, &library, workspace, kept)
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
                    if let Some(ship) = this.exports.iter_mut().find(|job| job.film.is_none()) {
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
        self.exports.push(super::shoot::Job::new(file, task));
        self.answer_put(Ok(()), window, cx);
    }

    fn shipped(&mut self, made: Result<(u64, Option<String>), String>, cx: &mut Context<Self>) {
        let Some(ship) = self.shipping() else { return };
        let name = name(&ship.file);
        self.stop_export(false, cx);
        match made {
            Ok((_, Some(said))) => self.warn(said.into()),
            Ok((size, None)) => self.say(None, format!("Exported {name}. {}", amount(size)), cx),
            Err(error) => self.warn(format!("Could not export {name}. {error}").into()),
        }
        cx.notify();
    }
}
