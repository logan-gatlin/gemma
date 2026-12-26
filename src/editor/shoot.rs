use super::{
    Editor,
    disk::{apart, blank},
    document::Refusal,
    files::{Failure, replaces},
    helper, trace,
};
use crate::{
    export::{Export, News, Trouble, WAITS, name, saved},
    keeping::Taken,
    saving::develop,
};
use futures::{StreamExt as _, channel::mpsc};
use gemma::{Endpoint, Picture};
use gemma_shared::Stamp;
use gpui::{Context, Task, Window};
use std::{
    io::{self, PipeWriter},
    path::{Path, PathBuf},
    sync::{Arc, LazyLock},
    thread,
};

const FPS: u32 = 60;
const LATE: &str = "A node was still at work, so it shows the last picture before.";

type Develop = Box<dyn FnOnce() -> Still + Send>;
pub(super) type Photo = Arc<LazyLock<Still, Develop>>;

#[derive(Default)]
pub(super) struct Still {
    pub picture: Option<Picture>,
    pub late: bool,
}

pub(super) struct Order {
    pub from: Endpoint,
    pub photo: Option<Photo>,
    pub laid: Option<u64>,
}

pub(super) struct Shoot {
    root: PathBuf,
    node: String,
    file: PathBuf,
    share: f32,
    pub waits: bool,
    _going: PipeWriter,
    _task: Task<()>,
}

pub(super) struct Made {
    root: PathBuf,
    node: String,
    file: PathBuf,
}

fn failed(error: impl std::fmt::Display) -> Failure {
    Failure::Other(error.to_string())
}

fn folder(path: &Path) -> &Path {
    path.parent().unwrap_or(path)
}

impl Shoot {
    fn start(export: Export, cx: &mut Context<Editor>) -> io::Result<Self> {
        let pipe = io::pipe()?;
        let (tell, mut news) = mpsc::unbounded();
        let (held, file) = (pipe.1.try_clone()?, export.file.clone());
        let (root, node) = (export.root.clone(), export.from.node.clone());
        thread::Builder::new()
            .name("gemma-film".into())
            .spawn(move || {
                let hear = |news| _ = tell.unbounded_send(news);
                let end = match helper::ask("export", &export, pipe, hear) {
                    Ok(()) => "The film ended too early.".to_owned(),
                    Err(error) => error.to_string(),
                };
                let _ = tell.unbounded_send(News::Failed(Trouble {
                    card: None,
                    text: end,
                }));
            })?;
        let task = cx.spawn(async move |this, cx| {
            while let Some(news) = news.next().await {
                let _ = this.update(cx, |this, cx| this.hear_of_film(news, cx));
            }
        });
        Ok(Self {
            root,
            node,
            file,
            share: 0.,
            waits: false,
            _going: held,
            _task: task,
        })
    }

    pub fn name(&self) -> String {
        name(&self.file)
    }
}

impl Editor {
    pub(super) fn save_order(
        &mut self,
        path: PathBuf,
        agreed: Option<Stamp>,
        seconds: f64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(order) = &self.wanted else { return };
        let (from, photo) = (order.from.clone(), order.photo.clone());
        let taken = photo.clone();
        let feeds = photo.is_none().then(|| {
            let from = from.clone();
            let feeds = self.worker.ask(move |live| live.feeds(&from));
            (feeds, self.capture(&self.worker.snapshot.graph).graph)
        });
        let root = self.worker.snapshot.project.root.clone();
        let picture = Made {
            root: root.clone(),
            node: from.node.clone(),
            file: path.clone(),
        };
        let made = apart(move || {
            let replaces = replaces(&path, agreed.as_ref())?;
            let agreed = agreed.filter(|_| replaces);
            let Some((feeds, graph)) = feeds else {
                let photo = photo.as_ref().and_then(|photo| photo.picture.as_ref());
                let photo = photo.ok_or_else(|| failed("The node shows no picture now."))?;
                let made = develop(photo, &path, &Taken::agreed(agreed));
                return made
                    .map(|(_, said)| (None, said))
                    .map_err(|error| match error.kind() {
                        io::ErrorKind::AlreadyExists => Failure::exists(path),
                        _ => failed(error),
                    });
            };
            blank(folder(&path)).map_err(failed)?;
            let feeds = feeds.recv().map_err(failed)?.map_err(failed)?;
            let export = Export {
                root,
                graph: graph.only(&feeds.nodes),
                shown: feeds.shown,
                from,
                file: path,
                frames: 0..(seconds * f64::from(FPS)).ceil().max(1.) as u32,
                fps: FPS,
                size: None,
                taken: agreed.map_or(Taken::Next, Taken::Swap),
            };
            Ok((Some(export), None))
        });
        cx.spawn_in(window, async move |this, cx| {
            let made = made.await;
            let made = made.unwrap_or_else(|| Err(failed("Gemma could not write the file.")));
            let _ = this.update_in(cx, |this, window, cx| {
                let made = made.and_then(|export| match export {
                    (Some(export), _) => {
                        this.start_film(export, cx).map_err(failed)?;
                        if this.film_length() != seconds {
                            this.record_step("film length");
                            this.lasting = Some(seconds);
                            this.save_workspace(cx);
                        }
                        Ok(())
                    }
                    (None, said) => {
                        let late = taken.is_some_and(|photo| photo.late);
                        let note = late.then(|| format!("{} {LATE}", saved(&picture.file)));
                        this.made(picture, false, cx);
                        if let Some(note) = note {
                            this.say(None, note, cx);
                        }
                        if let Some(said) = said {
                            this.warn(said.into());
                        }
                        Ok(())
                    }
                });
                if let Some(order) = this.wanted.as_mut().filter(|_| made.is_ok()) {
                    order.laid = None;
                }
                this.file_bar
                    .update(cx, |bar, cx| bar.answer(made, window, cx));
            });
        })
        .detach();
    }

    fn start_film(&mut self, export: Export, cx: &mut Context<Self>) -> io::Result<()> {
        self.shoot = Some(Shoot::start(export, cx)?);
        self.show_film(cx);
        Ok(())
    }

    fn hear_of_film(&mut self, news: News, cx: &mut Context<Self>) {
        let Some(shoot) = &mut self.shoot else { return };
        let name = shoot.name();
        match news {
            News::Share(share) => {
                shoot.share = share;
                self.show_film(cx);
            }
            News::Waits(waits) => {
                shoot.waits = waits;
                self.show_film(cx);
                if waits {
                    self.say(None, WAITS.to_owned(), cx);
                }
            }
            News::Done(done) => {
                let here = shoot.root == self.worker.snapshot.project.root;
                let text = done.said();
                let moved = done.file != shoot.file;
                let film = Made {
                    root: shoot.root.clone(),
                    node: shoot.node.clone(),
                    file: done.file,
                };
                self.stop_film(cx);
                self.made(film, moved, cx);
                if !done.warnings.is_empty() {
                    let cards = done.warnings.into_iter().filter_map(|told| told.card);
                    let cards = cards.filter(|_| here).collect();
                    self.warn(Refusal { text, cards });
                }
            }
            News::Failed(Trouble { card, text }) => {
                let here = shoot.root == self.worker.snapshot.project.root;
                let refusal = Refusal {
                    text: format!("Could not save {name}. {}", trace::message(&text)),
                    cards: card.filter(|_| here).into_iter().collect(),
                };
                self.stop_film(cx);
                self.warn(refusal);
            }
        }
        cx.notify();
    }

    pub(super) fn stop_film(&mut self, cx: &mut Context<Self>) {
        self.show_film(cx);
        self.shoot = None;
        self.file_bar.update(cx, |bar, cx| bar.film_over(cx));
    }

    pub(super) fn films_afar(&self) -> bool {
        self.shoot.is_some() && self.filmed().next().is_none()
    }

    fn made(&mut self, made: Made, moved: bool, cx: &mut Context<Self>) {
        if moved || self.cards_of(&made.root, &made.node).next().is_none() {
            self.say(None, saved(&made.file), cx);
        }
        let same = |old: &Made| old.root == made.root && old.node == made.node;
        self.made.retain(|old| !same(old));
        self.made.push(made);
        cx.notify();
    }

    pub(super) fn made_by(&self, id: &str) -> Option<&Path> {
        let mut made = self.made.iter().rev();
        let made = made.find(|made| self.cards_of(&made.root, &made.node).any(|at| at == id))?;
        Some(&made.file)
    }

    fn cards_of<'a>(
        &'a self,
        root: &Path,
        node: &'a str,
    ) -> impl Iterator<Item = &'a str> + use<'a> {
        let now = &self.worker.snapshot;
        let here = *root == *now.project.root && now.interfaces.contains_key(node);
        let node = here.then_some(node);
        std::iter::successors(node, |id| now.routes.home(id))
    }

    fn filmed(&self) -> impl Iterator<Item = &str> {
        let shoot = self.shoot.iter();
        shoot.flat_map(|shoot| self.cards_of(&shoot.root, &shoot.node))
    }

    pub(super) fn film_share(&self, id: &str) -> Option<(f32, bool)> {
        let mut filmed = self.filmed();
        filmed.find(|at| *at == id)?;
        self.shoot.as_ref().map(|shoot| (shoot.share, shoot.waits))
    }

    pub(super) fn film_waits(&self, id: &str) -> Option<&'static str> {
        let (_, waits) = self.film_share(id)?;
        waits.then_some("Waits for memory")
    }

    fn show_film(&mut self, cx: &mut Context<Self>) {
        let cards: Vec<_> = self.filmed().map(str::to_owned).collect();
        self.canvas.owe(cards);
        self.redraw(cx);
    }
}
