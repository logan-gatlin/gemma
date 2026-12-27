use super::{
    Editor,
    disk::apart,
    document::{Refusal, fresh_id},
    files::{Failure, Put},
    helper, trace,
    worker::Snapshot,
};
use crate::{
    export::{Export, News, Pictures, Trouble, WAITS, name, saved},
    keeping::{self, Taken},
    saver::FPS,
    saving::draft,
};
use futures::{StreamExt as _, channel::mpsc};
use gemma::{CompiledGraph, Connection, Endpoint, Graph, Interfaces, Node, NodeGroup, Picture};
use gpui::{Context, Task, Window};
use std::{
    io::{self, PipeWriter},
    path::{Path, PathBuf},
    sync::{Arc, LazyLock},
    thread,
    time::Duration,
};

const LATE: &str = "A node was still at work, so it shows the last picture before.";

pub(super) const SOUND: &str = "Save sound";
const PRESS: f64 = 1.;
const CLOCK: &str = "@gemma/motion#clock";
const COMPARE: &str = "@gemma/math#compare";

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

fn press_start(
    graph: &mut Graph,
    specs: &Interfaces,
    starts: impl Fn(&Node) -> Option<String>,
    save: &str,
    seconds: f64,
) {
    let Ok(routes) = graph.routes() else {
        return;
    };
    let heard = graph.connections.iter();
    let heard = heard.filter(|wire| wire.to.node == save && wire.to.port == "sound");
    let heard = heard.filter_map(|wire| Some(routes.source(&wire.from)?.node.as_str()));
    let Ok(feeding) = graph.feeding(specs, heard) else {
        return;
    };
    let fed = graph.nodes.iter().filter(|node| feeding.contains(&node.id));
    let ports = fed.filter_map(|node| {
        Some(Endpoint {
            node: node.id.clone(),
            port: starts(node)?,
        })
    });
    let ports: Vec<_> = ports.collect();
    let mut wires = graph.connections.iter();
    if wires.any(|wire| ports.contains(&wire.to) && routes.source(&wire.from).is_some()) {
        return;
    }
    let port = |node: &str, port: &str| Endpoint {
        node: node.to_owned(),
        port: port.to_owned(),
    };
    let mut next = 1;
    for start in ports {
        let [clock, press] = [CLOCK, COMPARE].map(|kind| fresh_id(graph, kind, &mut next));
        let node = start.node.clone();
        graph.connections.retain(|wire| wire.to != start);
        graph.connections.extend([
            Connection::new(port(&clock, "elapsed"), port(&press, "a")),
            Connection::new(port(&press, "result"), start),
        ]);
        let mut held = Node::new(&press, COMPARE);
        held.config.insert("op".into(), "<".into());
        held.config
            .insert("b".into(), PRESS.min(0.5 * seconds).into());
        let home = |group: &&mut NodeGroup| group.members.contains(&node);
        if let Some(group) = graph.groups.iter_mut().find(home) {
            group.members.extend([clock.clone(), press]);
        }
        let clock = Node::new(&clock, CLOCK);
        graph.nodes.extend([clock, held]);
    }
}

fn failed(error: impl std::fmt::Display) -> Failure {
    Failure::Other(error.to_string())
}

fn cards<'a>(
    now: &'a Snapshot,
    root: &Path,
    node: &'a str,
) -> impl Iterator<Item = &'a str> + use<'a> {
    let here = *root == *now.project.root && now.interfaces.contains_key(node);
    let node = here.then_some(node);
    std::iter::successors(node, |id| now.routes.home(id))
}

fn stops(now: &Snapshot, (root, node): (&Path, &str), card: &str, offers: bool) -> bool {
    let mut cards = cards(now, root, node).peekable();
    match cards.peek() {
        Some(_) => cards.any(|at| at == card),
        None => offers,
    }
}

impl Job {
    fn start(export: Export, file: PathBuf, cx: &mut Context<Editor>) -> io::Result<Self> {
        let pipe = io::pipe()?;
        let (tell, mut news) = mpsc::unbounded();
        let held = pipe.1.try_clone()?;
        let (root, _, node) = export.source();
        let (root, node) = (root.to_owned(), node.to_owned());
        thread::Builder::new()
            .name("gemma-film".into())
            .spawn(move || {
                let hear = |news| _ = tell.unbounded_send(news);
                let end = match helper::ask("export", &export, pipe, hear) {
                    Ok(()) => "Saving ended too early.".to_owned(),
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
            let (graph, _) = shot.work.as_ref().as_ref().map_err(failed)?;
            let end = Duration::from_secs_f64(seconds);
            Ok(Pictures {
                root: shot.root.clone(),
                graph: graph.clone(),
                from: shot.from.clone(),
                frames: 0..CompiledGraph::frames_before(end, FPS) as u32,
                end: Some(end),
                fps: FPS,
                size: None,
                taken: put.stamp(&put.path).map_or(Taken::Next, Taken::Swap),
                file: put.path,
            })
        });
        self.follow_put(leash, ready, window, cx, move |this, export, window, cx| {
            let file = export.file.clone();
            if let Err(error) = this.start_film(Export::Picture(export), seconds, file, cx) {
                return this.answer_put(Err(error.into()), window, cx);
            }
            this.answer_put(Ok(()), window, cx);
        });
    }

    pub(super) fn take_for(&self, id: &str) -> Option<(&'static str, PathBuf)> {
        let snapshot = &self.worker.snapshot;
        let save = snapshot.node(id)?;
        let has = |port: &str| {
            snapshot.graph.connections.iter().any(|wire| {
                wire.to.node == id
                    && wire.to.port == port
                    && snapshot.routes.source(&wire.from).is_some()
            })
        };
        let image = has("image");
        let sound = has("sound");
        if has("file") {
            return (image || sound)
                .then(|| ("Save file", self.worker.title(snapshot, save).into()));
        }
        let file = save
            .config
            .get("file")
            .and_then(|value| value.as_str())
            .unwrap_or("")
            .trim();
        let file = if file.is_empty() {
            if image { "take.mp4" } else { "take.wav" }
        } else {
            file
        };
        let file = super::workspace::local(file)?;
        let ending = file.extension()?;
        let title = if image && ending.eq_ignore_ascii_case("mp4") {
            "Save film"
        } else if sound && ending.eq_ignore_ascii_case("wav") {
            SOUND
        } else {
            return None;
        };
        Some((title, snapshot.project.root.join(file)))
    }

    pub(super) fn save_take(&mut self, id: String, seconds: f64, cx: &mut Context<Self>) {
        let Some((_, file)) = self.take_for(&id) else {
            return;
        };
        if self.saving_film().is_some() {
            return;
        }
        self.wanted = None;
        let snapshot = &self.worker.snapshot;
        let mut graph = self.capture(&snapshot.graph).graph;
        let starts = |node: &Node| {
            let kind = self.worker.library.get(&node.kind)?;
            kind.metadata.starts.clone()
        };
        press_start(&mut graph, &snapshot.interfaces, starts, &id, seconds);
        let export = Export::Save {
            root: snapshot.project.root.clone(),
            graph,
            id,
            end: Duration::from_secs_f64(seconds),
        };
        if let Err(error) = self.start_film(export, seconds, file, cx) {
            self.warn(error.to_string().into());
        }
    }

    fn start_film(
        &mut self,
        export: Export,
        seconds: f64,
        file: PathBuf,
        cx: &mut Context<Self>,
    ) -> io::Result<()> {
        let job = Job::start(export, file, cx)?;
        self.exports.push(job);
        self.show_film(cx);
        if self.film_length() != seconds {
            self.record_step("film length");
            self.lasting = Some(seconds);
            self.save_workspace(cx);
        }
        Ok(())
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
        cards(&self.worker.snapshot, root, node)
    }

    pub(super) fn stops_film(&self, card: &str, offers: bool) -> bool {
        let mut films = self.exports.iter().filter_map(|job| job.film.as_ref());
        let now = &self.worker.snapshot;
        films.any(|(root, node, _)| stops(now, (root, node), card, offers))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_filmed_node_stops_its_film_until_it_is_gone() {
        let mut now = Snapshot::default();
        let root = now.project.root.clone();
        let stops = |now: &Snapshot, card| stops(now, (&root, "a"), card, true);
        assert!(stops(&now, "b"));
        now.interfaces = ["a", "b"].map(|id| (id.into(), Default::default())).into();
        assert!(stops(&now, "a") && !stops(&now, "b"));
    }

    #[test]
    fn a_take_starts_only_what_feeds_its_sound() {
        let port = |node: &str, port: &str| Endpoint {
            node: node.into(),
            port: port.into(),
        };
        let mut graph = Graph {
            nodes: ["heard", "seen", "save"].map(|id| Node::new(id, id)).into(),
            connections: vec![
                Connection::new(port("heard", "value"), port("save", "sound")),
                Connection::new(port("seen", "value"), port("save", "image")),
            ],
            ..Graph::default()
        };
        let starts = |node: &Node| (node.id != "save").then(|| "start".to_owned());
        press_start(&mut graph, &Interfaces::default(), starts, "save", 4.);
        let started = |id: &str| {
            let start = port(id, "start");
            graph.connections.iter().any(|wire| wire.to == start)
        };
        assert!(started("heard") && !started("seen"));
    }
}
