use super::{
    Editor,
    disk::{apart, blank},
    document::Refusal,
    files::Failure,
    trace,
};
use crate::export::{Export, News, name, saved};
use futures::{StreamExt as _, channel::mpsc};
use gemma::{Endpoint, Picture};
use gpui::{Context, Task, Window};
use image::{ExtendedColorType, ImageFormat};
use std::{
    io::{self, BufRead, BufReader, BufWriter, PipeReader, PipeWriter, Write as _},
    path::{Path, PathBuf},
    process::{Command, Stdio},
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

fn develop(picture: &Picture, path: &Path, replace: bool) -> Result<(), Failure> {
    let mut file = blank(folder(path)).map_err(failed)?;
    let mut paper = BufWriter::new(&mut file);
    let Picture {
        width,
        height,
        pixels,
    } = picture;
    let (kind, format) = (ExtendedColorType::Rgba8, ImageFormat::Png);
    image::write_buffer_with_format(&mut paper, pixels, *width, *height, kind, format)
        .map_err(failed)?;
    paper.flush().map_err(failed)?;
    drop(paper);
    let kept = if replace {
        file.persist(path)
    } else {
        file.persist_noclobber(path)
    };
    kept.map(drop).map_err(|failure| match failure.error {
        error if error.kind() == io::ErrorKind::AlreadyExists => Failure::Exists(path.into()),
        error => failed(error),
    })
}

fn make(
    export: &Export,
    orders: PipeReader,
    going: PipeWriter,
    tell: &mpsc::UnboundedSender<News>,
) -> io::Result<()> {
    let mut command = Command::new(if cfg!(target_os = "linux") {
        "/proc/self/exe".into()
    } else {
        std::env::current_exe()?
    });
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let command = command.args(["export", "-"]).stdin(orders);
    let mut maker = command.stdout(Stdio::piped()).spawn()?;
    let mut order = BufWriter::new(going);
    serde_json::to_writer(&mut order, export)?;
    order.write_all(b"\n")?;
    order.flush()?;
    drop(order);
    let news = maker.stdout.take().map(BufReader::new);
    for line in news.into_iter().flat_map(BufRead::lines) {
        let _ = tell.unbounded_send(serde_json::from_str(&line?)?);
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
                    Ok(()) => "The film ended too early.".into(),
                    Err(error) => error.to_string(),
                };
                let _ = tell.unbounded_send(News::Failed(end));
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
                return develop(photo, &path, replace).map(|()| None);
            };
            blank(folder(&path)).map_err(failed)?;
            let feeds = feeds.recv().map_err(failed)?.map_err(failed)?;
            Ok(Some(Export {
                root,
                graph: graph.only(&feeds.nodes),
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
                        this.lasting = Some(seconds);
                        this.save_workspace();
                        Ok(())
                    }
                    None => {
                        this.say(None, saved(&file, false), cx);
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
            News::Done { sound } => {
                let text = saved(&reel.file, sound);
                self.stop_film(cx);
                self.say(None, text, cx);
            }
            News::Failed(reason) => {
                let mut refusal = self.blame(&reason);
                refusal.text = format!("Could not save {name}. {}", refusal.text);
                self.stop_film(cx);
                self.refuse_at(None, refusal);
            }
        }
        cx.notify();
    }

    fn blame(&self, reason: &str) -> Refusal {
        let now = &self.worker.snapshot;
        let reason = trace::message(reason);
        let here = self.reel.as_ref();
        let here = here.is_some_and(|reel| reel.root == now.project.root);
        let known = reason.split_once(": ").filter(|_| here);
        let known = known.and_then(|(id, said)| {
            let node = now.graph.nodes.iter().find(|node| node.id == id)?;
            let name = &self.worker.library.get(&node.kind)?.metadata.name;
            Some((format!("{name}: {said}"), vec![id.to_owned()]))
        });
        let (text, cards) = known.unwrap_or_else(|| (reason.to_owned(), vec![]));
        Refusal { text, cards }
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
