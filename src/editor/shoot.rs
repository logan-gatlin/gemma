use super::{
    Editor,
    disk::apart,
    document::Refusal,
    files::{Failure, Put},
    helper, trace,
};
use crate::{
    export::{Export, News, Trouble, WAITS, name, saved},
    keeping::{self, Taken},
    saving::draft,
};
use futures::{StreamExt as _, channel::mpsc};
use gemma::{Endpoint, Picture};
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

type Reel = Result<(gemma::Graph, gemma::Feeds), String>;
type Prepare = Box<dyn FnOnce() -> Reel + Send>;
pub(super) type Film = Arc<LazyLock<Reel, Prepare>>;

pub(super) struct Shot<T> {
    pub root: PathBuf,
    pub from: Endpoint,
    pub work: T,
}

pub(super) struct Inserted {
    pub laid: Option<u64>,
}

pub(super) struct Job {
    pub file: Arc<PathBuf>,
    pub share: f32,
    pub waits: bool,
    pub film: Option<(PathBuf, String, PipeWriter)>,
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

impl Job {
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
        let mut job = Self::new(file, task);
        job.film = Some((root, node, held));
        Ok(job)
    }

    pub(super) fn new(file: PathBuf, task: Task<()>) -> Self {
        Self {
            file: Arc::new(file),
            share: 0.,
            waits: false,
            film: None,
            _task: task,
        }
    }
}

impl Editor {
    pub(super) fn saving_film(&self) -> Option<&Job> {
        self.exports.iter().find(|job| job.film.is_some())
    }
    pub(super) fn shipping(&self) -> Option<&Job> {
        self.exports.iter().find(|job| job.film.is_none())
    }

    pub(super) fn save_photo(
        &mut self,
        shot: Arc<Shot<Photo>>,
        put: Put,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let leash = put.leash.clone();
        let made = apart(move || {
            let photo = shot
                .work
                .picture
                .as_ref()
                .ok_or_else(|| failed("The node shows no picture now."))?;
            let draft = draft(photo, &put.path)?;
            put.leash.held()?;
            let (_, said) = keeping::put(draft, &put.path, &Taken::agreed(put.stamp(&put.path)))
                .map_err(|error| put.failed(error.error))?;
            let picture = Made {
                root: shot.root.clone(),
                node: shot.from.node.clone(),
                file: put.path,
            };
            Ok((picture, shot.work.late, said))
        });
        self.follow_put(
            leash,
            made,
            window,
            cx,
            |this, (picture, late, said), window, cx| {
                let note = late.then(|| format!("{} {LATE}", saved(&picture.file)));
                this.made(picture, false, cx);
                if let Some(note) = note {
                    this.say(None, note, cx);
                }
                if let Some(said) = said {
                    this.warn(said.into());
                }
                this.answer_put(Ok(()), window, cx);
            },
        );
    }

    pub(super) fn save_film(
        &mut self,
        shot: Arc<Shot<Film>>,
        seconds: f64,
        put: Put,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let leash = put.leash.clone();
        let ready = apart(move || {
            let (graph, feeds) = shot.work.as_ref().as_ref().map_err(failed)?;
            Ok(Export {
                root: shot.root.clone(),
                graph: graph.clone(),
                shown: feeds.shown.clone(),
                from: shot.from.clone(),
                frames: 0..(seconds * f64::from(FPS)).ceil().max(1.) as u32,
                fps: FPS,
                size: None,
                taken: put.stamp(&put.path).map_or(Taken::Next, Taken::Swap),
                file: put.path,
            })
        });
        self.follow_put(leash, ready, window, cx, move |this, export, window, cx| {
            match Job::start(export, cx) {
                Ok(job) => this.exports.push(job),
                Err(error) => return this.answer_put(Err(error.into()), window, cx),
            }
            this.show_film(cx);
            if this.film_length() != seconds {
                this.record_step("film length");
                this.lasting = Some(seconds);
                this.save_workspace(cx);
            }
            this.answer_put(Ok(()), window, cx);
        });
    }

    fn hear_of_film(&mut self, news: News, cx: &mut Context<Self>) {
        let Some(shoot) = self.exports.iter_mut().find(|job| job.film.is_some()) else {
            return;
        };
        let (root, node, _) = shoot.film.as_ref().unwrap();
        let name = name(&shoot.file);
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
                let here = *root == self.worker.snapshot.project.root;
                let text = done.said();
                let moved = done.file != *shoot.file;
                let film = Made {
                    root: root.clone(),
                    node: node.clone(),
                    file: done.file,
                };
                self.stop_export(true, cx);
                self.made(film, moved, cx);
                if !done.warnings.is_empty() {
                    let cards = done.warnings.into_iter().filter_map(|told| told.card);
                    let cards = cards.filter(|_| here).collect();
                    self.warn(Refusal { text, cards });
                }
            }
            News::Failed(Trouble { card, text }) => {
                let here = *root == self.worker.snapshot.project.root;
                let refusal = Refusal {
                    text: format!("Could not save {name}. {}", trace::message(&text)),
                    cards: card.filter(|_| here).into_iter().collect(),
                };
                self.stop_export(true, cx);
                self.warn(refusal);
            }
        }
        cx.notify();
    }

    pub(super) fn stop_export(&mut self, film: bool, cx: &mut Context<Self>) {
        let Some(at) = self
            .exports
            .iter()
            .position(|job| job.film.is_some() == film)
        else {
            return;
        };
        if film {
            self.show_film(cx);
        }
        let job = self.exports.swap_remove(at);
        self.file_bar.update(cx, |bar, cx| {
            bar.finished(&job.file, cx);
        });
        cx.notify();
    }

    pub(super) fn films_afar(&self) -> bool {
        self.saving_film().is_some() && self.filmed().next().is_none()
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
        self.exports
            .iter()
            .filter_map(|job| job.film.as_ref())
            .flat_map(|(root, node, _)| self.cards_of(root, node))
    }

    pub(super) fn film_share(&self, id: &str) -> Option<(f32, bool)> {
        let mut filmed = self.filmed();
        filmed.find(|at| *at == id)?;
        self.saving_film().map(|shoot| (shoot.share, shoot.waits))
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
