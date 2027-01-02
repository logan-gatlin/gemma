use super::{
    Editor,
    catalog::Library,
    disk::apart,
    document::{Refusal, fresh_id},
    files::{Failure, Put},
    helper, trace,
    worker::Snapshot,
};
use crate::{
    export::{Export, Format, News, Pictures, Trouble, WAITS, name, saved},
    file_kinds,
    keeping::{self, Taken},
    saving::{draft, lost_alpha},
};
use futures::{StreamExt as _, channel::mpsc};
use gemma::{Connection, Endpoint, Exposure, Feeds, Graph, Interfaces, Node, NodeGroup, Picture};
use gpui::{Context, Task, Window};
use std::{
    collections::{HashMap, HashSet},
    io::{self, PipeWriter},
    path::{Path, PathBuf},
    sync::{Arc, LazyLock, mpsc::Receiver},
    thread,
    time::Duration,
};

const LATE: &str = "A node was still at work, so it shows the last picture before.";

pub(super) const SOUND: &str = "Save sound";
pub(super) const USUAL: f64 = 10.;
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
    writing: Option<super::view::files::Writing>,
    _task: Task<()>,
}

pub(super) struct Made {
    loudness: Option<String>,
    root: PathBuf,
    node: String,
    file: PathBuf,
}

fn heard(graph: &Graph, save: &str) -> Option<Endpoint> {
    let mut wires = graph.connections.iter();
    let sound = wires.find(|wire| wire.to.node == save && wire.to.port == "sound")?;
    graph.routes().ok()?.source(&sound.from).cloned()
}

fn starting(graph: &Graph, library: &Library) -> HashMap<String, String> {
    let start = |node: &Node| {
        let start = library.get(&node.kind)?.metadata.starts.clone()?;
        Some((node.id.clone(), start))
    };
    graph.nodes.iter().filter_map(start).collect()
}

fn found<E: std::fmt::Display>(seen: &Receiver<Result<Feeds, E>>) -> Result<Feeds, String> {
    let why = match seen.recv() {
        Ok(Ok(feeds)) => return Ok(feeds),
        Ok(Err(error)) => error.to_string(),
        Err(_) => "The engine has stopped.".into(),
    };
    Err(format!(
        "Gemma could not find out what makes the sound. Try again. {why}"
    ))
}

fn started<E: std::fmt::Display>(
    mut graph: Graph,
    specs: &Interfaces,
    starts: &HashMap<String, String>,
    (node, seen): &(String, Receiver<Result<Feeds, E>>),
    seconds: f64,
) -> Result<Graph, String> {
    let mut feeding = graph.feeding(specs, [&**node]).unwrap_or_default();
    feeding.extend(found(seen)?.nodes);
    press_start(&mut graph, &feeding, starts, seconds);
    Ok(graph)
}

fn press_start(
    graph: &mut Graph,
    feeding: &HashSet<String>,
    starts: &HashMap<String, String>,
    seconds: f64,
) {
    let Ok(routes) = graph.routes() else {
        return;
    };
    let fed = graph.nodes.iter().filter(|node| feeding.contains(&node.id));
    let ports = fed.filter_map(|node| {
        Some(Endpoint {
            node: node.id.clone(),
            port: starts.get(&node.id)?.clone(),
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
    fn start(
        filmed: (PathBuf, String),
        export: impl FnOnce() -> Result<Export, String> + Send + 'static,
        file: PathBuf,
        cx: &mut Context<Editor>,
    ) -> io::Result<Self> {
        let pipe = io::pipe()?;
        let (tell, mut news) = mpsc::unbounded();
        let held = pipe.1.try_clone()?;
        thread::Builder::new()
            .name("gemma-film".into())
            .spawn(move || {
                let export = export();
                if tell.is_closed() {
                    return;
                }
                let hear = |news| _ = tell.unbounded_send(news);
                let done = export.and_then(|export| {
                    helper::ask("export", &export, pipe, hear).map_err(|error| error.to_string())
                });
                let end = done.err().unwrap_or("Saving ended too early.".into());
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
        job.film = Some((filmed.0, filmed.1, held));
        Ok(job)
    }

    pub(super) fn new(file: PathBuf, task: Task<()>) -> Self {
        Self {
            file: Arc::new(file),
            share: 0.,
            waits: false,
            film: None,
            writing: None,
            _task: task,
        }
    }
}

impl Editor {
    pub(super) fn begin_export(&mut self, mut job: Job, cx: &mut Context<Self>) {
        job.writing = self
            .file_bar
            .update(cx, |bar, _| bar.export_started(&job.file));
        crate::touch::forget(crate::touch::STEP);
        self.exports.push(job);
    }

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
            let ending = put
                .path
                .extension()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase();
            let said = said.or_else(|| lost_alpha(photo, &ending));
            let picture = Made {
                loudness: None,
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
        exposure: Exposure,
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
                frames: 0..exposure.fps.before(end) as u32,
                end: Some(end),
                fps: exposure.fps,
                shutter: exposure.shutter,
                looks: Exposure::LOOKS,
                size: None,
                taken: if Format::of(&put.path).is_some_and(Format::sequence) {
                    Taken::Refuse
                } else {
                    put.stamp(&put.path).map_or(Taken::Next, Taken::Swap)
                },
                file: put.path,
            })
        });
        self.follow_put(leash, ready, window, cx, move |this, export, window, cx| {
            let file = export.file.clone();
            let filmed = (export.root.clone(), export.from.node.clone());
            let export = || Ok(Export::Picture(export));
            if let Err(error) = this.start_film(filmed, export, seconds, exposure, file, cx) {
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
            return (image || sound).then(|| ("Save file", self.worker.title(save).into()));
        }
        let file = save
            .saved("file")
            .and_then(|value| value.as_str())
            .unwrap_or("")
            .trim();
        let file = if file.is_empty() {
            if image { "take.mp4" } else { "take.wav" }
        } else {
            file
        };
        let file = super::workspace::local(file)?;
        let ending = file.extension()?.to_str()?;
        let can = |group| file_kinds::kind(group, ending).is_some_and(|kind| kind.save.is_some());
        let frames = file_kinds::picture(&file).is_some_and(|kind| kind.sequence)
            && file.file_name()?.to_string_lossy().contains("%04d");
        let animated = save.saved("animation").and_then(|v| v.as_str()) == Some("Animation");
        let title = if image && (frames || can("Films") && (!can("Images") || animated)) {
            "Save film"
        } else if sound && can("Sounds") {
            SOUND
        } else {
            return None;
        };
        Some((title, snapshot.project.root.join(file)))
    }

    pub(super) fn save_take(
        &mut self,
        id: String,
        seconds: f64,
        exposure: Option<Exposure>,
        cx: &mut Context<Self>,
    ) {
        let Some((_, file)) = self.take_for(&id) else {
            return;
        };
        if self.saving_film().is_some() {
            return;
        }
        self.wanted = None;
        let snapshot = &self.worker.snapshot;
        let mut graph = self.capture(&snapshot.graph).graph;
        let root = snapshot.project.root.clone();
        let starts = starting(&snapshot.graph, &self.worker.library);
        let specs = snapshot.interfaces.clone();
        let sound = heard(&graph, &id).filter(|_| !starts.is_empty());
        let feeds = sound.map(|from| {
            let node = from.node.clone();
            (node, self.worker.ask(move |live| live.feeds(&from)))
        });
        let filmed = (root.clone(), id.clone());
        let export = move || {
            if let Some(feeds) = &feeds {
                graph = started(graph, &specs, &starts, feeds, seconds)?;
            }
            Ok(Export::Save {
                root,
                graph,
                id,
                end: Duration::from_secs_f64(seconds),
                exposure,
            })
        };
        if let Err(error) = self.start_film(
            filmed,
            export,
            seconds,
            exposure.unwrap_or_else(|| self.exposure()),
            file,
            cx,
        ) {
            self.warn(error.to_string().into());
        }
    }

    fn start_film(
        &mut self,
        filmed: (PathBuf, String),
        export: impl FnOnce() -> Result<Export, String> + Send + 'static,
        seconds: f64,
        exposure: Exposure,
        file: PathBuf,
        cx: &mut Context<Self>,
    ) -> io::Result<()> {
        let job = Job::start(filmed, export, file, cx)?;
        self.begin_export(job, cx);
        self.show_film(cx);
        if self.film_length() != seconds || self.exposure() != exposure {
            self.record_step("film settings");
            self.lasting = Some((seconds, exposure));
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
                    loudness: done.loudness,
                    root: root.clone(),
                    node: node.clone(),
                    file: done.file,
                };
                self.end_export(true, Ok(film.file.clone()), cx);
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
                self.end_export(true, Err(refusal.text.clone()), cx);
                self.warn(refusal);
            }
        }
        cx.notify();
    }

    pub(super) fn stop_export(&mut self, film: bool, cx: &mut Context<Self>) {
        self.end_export(film, Err("The export was cancelled.".into()), cx);
    }

    pub(super) fn end_export(
        &mut self,
        film: bool,
        result: Result<PathBuf, String>,
        cx: &mut Context<Self>,
    ) {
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
        if let Some(writing) = job.writing {
            let _ = writing.set(result);
        }
        self.file_bar.update(cx, |bar, cx| {
            bar.finished(&job.file, cx);
        });
        cx.notify();
    }

    fn made(&mut self, made: Made, moved: bool, cx: &mut Context<Self>) {
        if let Some(report) = &made.loudness {
            self.say(None, format!("{}\n{report}", saved(&made.file)), cx);
        } else if moved || self.cards_of(&made.root, &made.node).next().is_none() {
            self.say(None, saved(&made.file), cx);
        }
        let same = |old: &Made| old.root == made.root && old.node == made.node;
        self.made.retain(|old| !same(old));
        self.made.push(made);
        cx.notify();
    }

    pub(super) fn loudness_by(&self, id: &str) -> Option<&str> {
        self.made_for(id)?.loudness.as_deref()
    }

    pub(super) fn made_by(&self, id: &str) -> Option<&Path> {
        Some(&self.made_for(id)?.file)
    }

    fn made_for(&self, id: &str) -> Option<&Made> {
        let mut made = self.made.iter().rev();
        made.find(|made| self.cards_of(&made.root, &made.node).any(|at| at == id))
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
    use crate::editor::{
        catalog::{Catalog, Destination},
        sources::Paths,
        workspace::Workspace,
    };
    use std::sync::mpsc::channel;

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
            ]
            .into(),
            ..Graph::default()
        };
        let starts = ["heard", "seen"].map(|id| (id.to_owned(), "start".to_owned()));
        let sound = heard(&graph, "save").unwrap();
        let feeding = graph.feeding(&Interfaces::default(), [&*sound.node]);
        press_start(&mut graph, &feeding.unwrap(), &starts.into(), 4.);
        let started = |id: &str| {
            let start = port(id, "start");
            graph.connections.iter().any(|wire| wire.to == start)
        };
        assert!(started("heard") && !started("seen"));
    }

    #[test]
    fn a_take_starts_edited_nodes_or_says_why_not() {
        let (folder, paths) = Paths::fixture();
        let source = |said: &str| {
            format!(
                "import {{ internal }} from '@gemma/core/internal.ts';
                import {{ write }} from '@gemma/core';
                export default class {{
                    static meta = {{ name: 'Rise', description: '{said}' }};
                    static [internal] = {{ starts: 'start' }};
                    start = false;
                    static test = 'fields start:boolean; in start; out value:number';
                    execute({{ start }}) {{
                        const value = Number(start);
                        write('channel:loud', value);
                        return {{ value }};
                    }}
                }}"
            )
        };
        let hear = "import { read } from '@gemma/core';
            export default class {
                static meta = { name: 'Hear' };
                static test = 'out value:number';
                execute() { return { value: read('channel:loud') ?? 0 }; }
            }";
        std::fs::write(folder.path().join("nodes/rise.ts"), source("One")).unwrap();
        std::fs::write(folder.path().join("nodes/hear.ts"), hear).unwrap();
        let (mut doc, mut catalog) = Catalog::open(paths.read().unwrap()).unwrap();
        let [rise, hear] = ["rise", "hear"].map(|kind| {
            catalog.ensure(&mut doc, kind).unwrap();
            doc.add(kind).unwrap()
        });
        let dest = Destination::of(&catalog.entries["rise"], &catalog.sources.project);
        catalog.apply(&mut doc, dest, source("Two")).unwrap();
        doc.live.step().unwrap();
        doc.live.step().unwrap();
        let kind = |graph: &Graph| {
            graph
                .nodes
                .iter()
                .find(|node| node.id == rise)
                .unwrap()
                .kind
                .clone()
        };
        assert_ne!(kind(&doc.graph), "rise");

        let specs = doc.live.interfaces().clone();
        let starts = starting(&doc.graph, &catalog.entries);
        let take = |seen| {
            let graph = Workspace::capture(
                &doc.graph,
                &catalog.entries,
                &specs,
                &HashMap::new(),
                Default::default(),
            )
            .graph;
            assert_eq!(kind(&graph), "rise");
            started(graph, &specs, &starts, &(hear.clone(), seen), 4.)
        };
        let from = Endpoint {
            node: hear.clone(),
            port: "value".into(),
        };
        let (tell, seen) = channel();
        tell.send(doc.live.feeds(&from)).unwrap();
        let graph = take(seen).unwrap();
        let mut wires = graph.connections.iter();
        assert!(wires.any(|wire| wire.to.node == rise && wire.to.port == "start"));

        let (tell, seen) = channel();
        let nobody = Endpoint {
            node: "nobody".into(),
            ..from
        };
        tell.send(doc.live.feeds(&nobody)).unwrap();
        assert!(take(seen).unwrap_err().contains("what makes the sound"));
        let (_, seen) = channel();
        assert!(take(seen).unwrap_err().contains("has stopped"));
    }
}
