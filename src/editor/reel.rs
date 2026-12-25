use super::{
    Editor,
    disk::{apart, blank},
    document::Refusal,
    files::Failure,
    helper, trace,
};
use crate::{
    export::{Export, News, Trouble, name, saved},
    saving::{Taken, develop},
};
use futures::{StreamExt as _, channel::mpsc};
use gemma::{Endpoint, Picture};
use gpui::{Context, Task, Window};
use std::{
    io::{self, BufWriter, PipeReader, PipeWriter, Write as _},
    path::{Path, PathBuf},
    sync::{Arc, LazyLock},
    thread,
};

const FPS: u32 = 60;

type Develop = Box<dyn FnOnce() -> Option<Picture> + Send>;
pub(super) type Photo = Arc<LazyLock<Option<Picture>, Develop>>;

pub(super) struct Order {
    pub from: Endpoint,
    pub photo: Option<Photo>,
}

pub(super) struct Reel {
    root: PathBuf,
    node: String,
    file: PathBuf,
    share: f32,
    _going: PipeWriter,
    _task: Task<()>,
}

fn failed(error: impl std::fmt::Display) -> Failure {
    Failure::Other(error.to_string())
}

fn folder(path: &Path) -> &Path {
    path.parent().unwrap_or(path)
}

fn make(
    export: &Export,
    orders: PipeReader,
    going: PipeWriter,
    tell: &mpsc::UnboundedSender<News>,
) -> io::Result<()> {
    let (mut maker, news) = helper::start(&["export", "-"], orders.into())?;
    let mut order = BufWriter::new(going);
    serde_json::to_writer(&mut order, export)?;
    order.write_all(b"\n")?;
    order.flush()?;
    drop(order);
    for news in news {
        let _ = tell.unbounded_send(news?);
    }
    maker.wait().map(drop)
}

impl Reel {
    fn start(export: Export, cx: &mut Context<Editor>) -> io::Result<Self> {
        let (orders, going) = io::pipe()?;
        let (tell, mut news) = mpsc::unbounded();
        let (held, file) = (going.try_clone()?, export.file.clone());
        let (root, node) = (export.root.clone(), export.from.node.clone());
        thread::Builder::new()
            .name("gemma-film".into())
            .spawn(move || {
                let end = match make(&export, orders, going, &tell) {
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
        replace: bool,
        seconds: f64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(order) = &self.wanted else { return };
        let (from, photo) = (order.from.clone(), order.photo.clone());
        let feeds = photo.is_none().then(|| {
            let node = from.node.clone();
            let feeds = self.worker.ask(move |live| live.reel(&node));
            (feeds, self.capture(&self.worker.snapshot.graph).graph)
        });
        let root = self.worker.snapshot.project.root.clone();
        let file = path.clone();
        let made = apart(move || {
            if !replace && path.exists() {
                return Err(Failure::Exists(path));
            }
            let Some((feeds, graph)) = feeds else {
                let photo = photo.as_ref().and_then(|photo| photo.as_ref().as_ref());
                let photo = photo.ok_or_else(|| failed("The card shows no picture now."))?;
                let made = develop(photo, &path, Taken::replaced(replace));
                return made.map(|_| None).map_err(|error| match error.kind() {
                    io::ErrorKind::AlreadyExists => Failure::Exists(path),
                    _ => failed(error),
                });
            };
            blank(folder(&path)).map_err(failed)?;
            let feeds = feeds.recv().map_err(failed)?.map_err(failed)?;
            Ok(Some(Export {
                root,
                graph: graph.only(&feeds.nodes),
                shown: feeds.shown,
                from,
                file: path,
                frames: 0..(seconds * f64::from(FPS)).ceil().max(1.) as u32,
                fps: FPS,
                size: None,
                replace: true,
            }))
        });
        cx.spawn_in(window, async move |this, cx| {
            let made = made.await;
            let made = made.unwrap_or_else(|| Err(failed("Gemma could not write the file.")));
            let _ = this.update_in(cx, |this, window, cx| {
                let made = made.and_then(|export| match export {
                    Some(export) => {
                        this.start_film(export, cx).map_err(failed)?;
                        if this.film_length() != seconds {
                            this.record_step("change film length", None);
                            this.lasting = Some(seconds);
                            this.save_workspace(cx);
                        }
                        Ok(())
                    }
                    None => {
                        this.say(None, saved(&file), cx);
                        Ok(())
                    }
                });
                this.file_bar
                    .update(cx, |bar, cx| bar.answer(made, window, cx));
            });
        })
        .detach();
    }

    fn start_film(&mut self, export: Export, cx: &mut Context<Self>) -> io::Result<()> {
        self.reel = Some(Reel::start(export, cx)?);
        self.show_film(cx);
        Ok(())
    }

    fn hear_of_film(&mut self, news: News, cx: &mut Context<Self>) {
        let Some(reel) = &mut self.reel else { return };
        let name = reel.name();
        match news {
            News::Share(share) => {
                reel.share = share;
                self.show_film(cx);
            }
            News::Done(done) => {
                let here = reel.root == self.worker.snapshot.project.root;
                let text = done.said(&reel.file);
                self.stop_film(cx);
                if done.warnings.is_empty() {
                    self.say(None, text, cx);
                } else {
                    let cards = done.warnings.into_iter().filter_map(|told| told.card);
                    let cards = cards.filter(|_| here).collect();
                    self.warn(Refusal { text, cards });
                }
            }
            News::Failed(Trouble { card, text }) => {
                let here = reel.root == self.worker.snapshot.project.root;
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
        self.reel = None;
        self.file_bar.update(cx, |bar, cx| bar.film_over(cx));
    }

    pub(super) fn films_afar(&self) -> bool {
        self.reel.is_some() && self.filmed().next().is_none()
    }

    fn filmed(&self) -> impl Iterator<Item = &str> {
        let now = &self.worker.snapshot;
        let reel = self.reel.as_ref();
        let reel = reel.filter(|reel| reel.root == now.project.root);
        let node = reel.map(|reel| &*reel.node);
        let node = node.filter(|node| now.interfaces.contains_key(*node));
        std::iter::successors(node, |id| now.routes.home(id))
    }

    pub(super) fn film_share(&self, id: &str) -> Option<f32> {
        let mut filmed = self.filmed();
        filmed.find(|at| *at == id)?;
        self.reel.as_ref().map(|reel| reel.share)
    }

    fn show_film(&mut self, cx: &mut Context<Self>) {
        let cards: Vec<_> = self.filmed().map(str::to_owned).collect();
        self.canvas.owe(cards);
        self.redraw(cx);
    }
}
