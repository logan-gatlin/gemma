mod ahead;
mod file;
mod scrub;

use std::{
    collections::{BTreeMap, HashMap, HashSet, VecDeque},
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};

use futures::channel::mpsc as asynchronous;
use gemma::{Endpoint, Graph, Interface, Routes, Values};
use serde_json::Value;

use super::{
    Pos, WireSource,
    catalog::{Catalog, Checks, Destination, Library},
    clipboard::{Paste, Pasted},
    controls::NumberDraft,
    display::Display,
    document::{Brought, Document},
    groups::Inside,
    history::{Parts, Way},
    packages::Action,
    parts::Displays,
    playback::{Command, Playback, Status},
    sources::{Paths, Sources},
    variants::{Fit, Fitted, Goal},
    workspace::{self, Layout, Revision, Workspace},
};
pub(super) use file::{Arrival, Fate, close};

#[derive(Default)]
pub struct Snapshot {
    pub project: Arc<gemma::Project>,
    pub graph: Graph,
    pub interfaces: BTreeMap<String, Interface>,
    pub routes: Routes,
    pub insides: HashMap<String, Inside>,
}

impl Snapshot {
    fn new(doc: &Document, catalog: &Catalog) -> Self {
        let routes = doc.routes();
        Self {
            project: catalog.sources.project.clone(),
            graph: doc.graph.clone(),
            interfaces: doc.interfaces(&routes),
            insides: Inside::of_all(&doc.graph, &routes),
            routes,
        }
    }
}

const NUMBER_ACTION: &str = "$gemma.number";
const FACE_PATIENCE: Duration = Duration::from_millis(100);

enum Submission {
    Discrete,
    Release,
    Scrub(Instant),
}

pub enum Edit {
    Package(Action),
    Transport(Command),
    SimulationHz(u32),
    Add(String, Pos),
    AddTo(String, String, Pos),
    Swap(String, String, Pos),
    Paste(Box<Paste>),
    Fit(Box<Fit>),
    Reset(Vec<String>),
    Publish(Destination, String),
    Delete(HashSet<String>),
    Connect(WireSource, Endpoint),
    Disconnect(super::Socket),
    OpenInput(Endpoint),
    RemoveInput(Endpoint),
    Group(Vec<String>, Pos, Vec<super::Socket>),
    Ungroup(String),
    RenameGroup(String, String),
    AddPort(String),
    RenamePort(Endpoint, String),
    RemovePort(Endpoint),
    Set {
        id: String,
        values: Values,
        scrub: Option<Instant>,
    },
    Action {
        id: String,
        name: String,
        event: Value,
    },
    Travel(Way, Option<Parts>),
}

#[derive(Clone, Copy)]
struct Stamp {
    at: Instant,
    step: u64,
}

#[derive(Clone, Copy, PartialEq)]
enum Trace {
    None,
    Step(u64, &'static str),
    Travel,
}

impl Edit {
    fn lasts(&self) -> bool {
        match self {
            Self::Transport(_) => false,
            Self::Package(action) => matches!(action, Action::Move { .. }),
            _ => true,
        }
    }

    fn runs(&self) -> Option<bool> {
        match self {
            Self::Transport(Command::Play) => Some(true),
            Self::Transport(
                Command::Pause | Command::Step | Command::Seek(_) | Command::Overflow,
            ) => Some(false),
            _ => None,
        }
    }

    fn name(&self) -> Option<&'static str> {
        Some(match self {
            Self::Add(..) | Self::AddTo(..) => "add node",
            Self::Swap(..) => "swap node",
            Self::Paste(paste) => paste.name,
            Self::Fit(fit) => match fit.goal {
                Goal::Add { .. } => "add variant",
                Goal::Apply(_) => "apply variant",
                Goal::Swap(..) => "swap node",
            },
            Self::Reset(_) => "factory settings",
            Self::Delete(_) => "delete",
            Self::Connect(..) => "connect",
            Self::Disconnect(_) => "disconnect",
            Self::OpenInput(_) => "add input",
            Self::RemoveInput(_) => "remove input",
            Self::Group(..) => "group",
            Self::Ungroup(_) => "ungroup",
            Self::RenameGroup(..) => "rename group",
            Self::AddPort(_) => "add port",
            Self::RenamePort(..) => "rename port",
            Self::RemovePort(_) => "remove port",
            Self::Set { .. } | Self::Action { .. } => "change setting",
            Self::Publish(Destination::Text(_), _) => "change text",
            Self::SimulationHz(_) => "change simulation rate",
            Self::Publish(..) | Self::Package(_) => return None,
            Self::Transport(_) | Self::Travel(..) => return None,
        })
    }

    fn refits(&self) -> bool {
        matches!(self, Self::Fit(_) | Self::Reset(_))
    }

    fn adds(&self) -> Option<(Option<&str>, &str, Pos)> {
        match self {
            Self::Add(kind, at) => Some((None, kind, *at)),
            Self::AddTo(group, kind, at) => Some((Some(group), kind, *at)),
            Self::Fit(fit) => match &fit.goal {
                Goal::Add { canvas, kind, at } => Some((canvas.as_deref(), kind, *at)),
                _ => None,
            },
            _ => None,
        }
    }
}

#[derive(Clone, PartialEq)]
struct FrameRequest {
    visible: Vec<String>,
    inspect: Option<Endpoint>,
    entry: Option<NumberDraft>,
}

enum Job {
    StartScrub(mpsc::Receiver<Option<scrub::Sample>>),
    StartAhead(mpsc::Receiver<ahead::Request>),
    Restore(Revision, Option<PathBuf>),
    Reload(Checks),
    CommitUi(Library, String),
    Edit(Instant, Edit),
    Layout(Option<Vec<String>>, Option<NumberDraft>),
    Frame(FrameRequest),
}

#[derive(Default)]
pub struct Previews {
    scrolling: bool,
    transitioning: bool,
    shows_clock: bool,
    pub flowing: Arc<HashSet<Endpoint>>,
    pub sample: Option<(Endpoint, String)>,
    pub displays: BTreeMap<String, Arc<Display>>,
    pub errors: BTreeMap<String, String>,
    basis: gemma::Basis,
}

impl Previews {
    fn lend_samples(&self, faces: &mut BTreeMap<String, Arc<Display>>) {
        for (id, face) in faces {
            if let Some(previous) = self.displays.get(id)
                && !face.same_samples(previous)
            {
                Arc::make_mut(face).keep_samples(previous);
            }
        }
    }
}

pub(super) struct Replacement {
    jobs: mpsc::Sender<Job>,
    interrupt: gemma::Interrupt,
}

pub enum Reply {
    Scrub(u64, Option<scrub::Readout>),
    Ahead(ahead::Face),
    Disk(u64, workspace::Event),
    Opened(u64, Result<Option<Box<Arrival>>, String>),
    Canvas(Layout),
    RestoreFailed(String),
    SourcesChanged(Checks),
    ReloadStatus(Option<String>),
    Ui {
        source: String,
        library: Library,
        displays: BTreeMap<String, Arc<Display>>,
    },
    SimulationDue,
    Nudge,
    Transport(Status),
    Ready {
        controls: Option<Box<Previews>>,
        workspace: Result<Layout, String>,
        first_run: bool,
        warning: Option<String>,
        library: Library,
        snapshot: Snapshot,
        interrupt: gemma::Interrupt,
    },
    Edited {
        package: Option<(Result<String, String>, bool)>,
        layout: Option<(Layout, Box<Previews>)>,
        checked: Vec<String>,
        replacement: Option<Replacement>,
        library: Option<Library>,
        snapshot: Snapshot,
        added: Option<(String, Pos)>,
        pasted: Option<Box<Pasted>>,
        fitted: Option<Box<Fitted>>,
        faces: BTreeMap<String, Arc<Display>>,
        port: Option<Box<Endpoint>>,
        error: Option<String>,
    },
    Layout {
        result: Result<Previews, String>,
        sampled: bool,
    },
    Frame(Result<(Previews, Status), String>),
    Failed(String),
}

#[derive(Default)]
struct Painter {
    presenter: gemma::Presenter,
    displays: Displays,
}

fn preview(
    doc: &mut Document,
    visible: &[String],
    inspect: Option<Endpoint>,
    playhead: Option<Duration>,
    entry: Option<NumberDraft>,
) -> impl FnOnce(&mut Painter) -> Result<Previews, String> + Send + use<> {
    let pending = doc
        .live
        .prepare_frame(visible, inspect.as_ref(), playhead.is_none(), playhead);
    move |painter| {
        painter.presenter.entry_selection = entry.as_ref().map(|draft| draft.selection);
        painter.presenter.entry = entry.map(|draft| draft.entry);
        painter.presenter.motion = super::motion::enabled();
        let frame = pending(&mut painter.presenter).map_err(|e| e.to_string())?;
        Ok(Previews {
            scrolling: frame.animate,
            transitioning: frame.transitioning,
            shows_clock: frame.shows_clock,
            flowing: frame.flowing,
            sample: inspect.zip(frame.sample),
            displays: {
                let _span = gemma::profiler::span("displays: decode");
                painter.displays.decode(frame.displays, frame.parts)
            },
            errors: frame.errors,
            basis: frame.basis,
        })
    }
}

fn ports(doc: &Document) -> HashMap<String, u64> {
    let nodes = doc.live.interfaces().iter();
    let nodes = nodes.map(|(id, spec)| {
        let mut hasher = DefaultHasher::new();
        for name in spec.inputs.keys() {
            name.hash(&mut hasher);
        }
        spec.inputs.len().hash(&mut hasher);
        for name in spec.outputs.keys() {
            name.hash(&mut hasher);
        }
        (id.clone(), hasher.finish())
    });
    nodes.collect()
}

fn layouts(
    doc: &mut Document,
    ids: Option<Vec<String>>,
    entry: Option<NumberDraft>,
) -> impl FnOnce(&mut Painter) -> Result<Previews, String> + Send + use<> {
    let nodes = doc.live.interfaces();
    let ids = match ids {
        Some(mut ids) => {
            ids.retain(|id| nodes.contains_key(id));
            ids
        }
        None => nodes.keys().cloned().collect(),
    };
    preview(doc, &ids, None, None, entry)
}

fn evaluate(doc: &mut Document, catalog: &mut Catalog, edit: Edit) -> Reply {
    let _span = gemma::profiler::span("edit");
    let mut added = None;
    let mut pasted = None;
    let mut fitted = None;
    let mut port = None;
    let number = matches!(&edit, Edit::Action {name,event,..} if name == NUMBER_ACTION && event["gesture"].is_object());
    let mut checked = match &edit {
        Edit::Set { id, .. } | Edit::Action { id, .. } => vec![id.clone()],
        Edit::Publish(Destination::Text(target), _) => vec![target.node.clone()],
        Edit::Reset(ids) => ids.clone(),
        Edit::Fit(fit) => fit.applied().into_iter().map(str::to_owned).collect(),
        _ => vec![],
    };
    let passing = matches!(
        edit,
        Edit::Swap(..) | Edit::Paste(_) | Edit::Fit(_) | Edit::Delete(_) | Edit::Travel(..)
    );
    let before = passing.then(|| catalog.entries.clone());
    let mut changed = false;
    let mut package = None;
    let result = match edit {
        Edit::Package(action) => {
            let result = catalog.manage(&action);
            changed = matches!(action, Action::Move { .. }) && result.is_ok();
            package = Some((result, action.changes_files()));
            Ok(())
        }
        Edit::Transport(_) => unreachable!(),
        Edit::SimulationHz(hz) => {
            let mut graph = doc.graph.clone();
            graph.simulation_hz = hz;
            doc.commit(graph, false)
        }
        Edit::Publish(dest, source) => {
            changed = !matches!(dest, Destination::Text(_));
            catalog.apply(doc, dest, source)
        }
        Edit::Add(kind, _) | Edit::AddTo(_, kind, _) | Edit::Swap(_, kind, _)
            if !catalog.entries.get(&kind).is_some_and(|t| t.listed) =>
        {
            Err("Node kind changed while placing it. Select it again in the library.".into())
        }
        Edit::Add(kind, p) => catalog
            .ensure(doc, &kind)
            .and_then(|()| doc.add(&kind))
            .map(|id| added = Some((id, p))),
        Edit::AddTo(group, kind, p) => catalog
            .ensure(doc, &kind)
            .and_then(|()| doc.add_to(Some(&group), &kind))
            .map(|id| added = Some((id, p))),
        Edit::Swap(id, kind, p) => catalog
            .ensure(doc, &kind)
            .and_then(|()| doc.swap(&id, &kind))
            .map(|id| added = Some((id, p))),
        Edit::Paste(paste) => paste
            .make(doc, catalog)
            .map(|new| pasted = Some(Box::new(new))),
        Edit::Fit(fit) => fit
            .make(doc, catalog)
            .map(|new| fitted = Some(Box::new(new))),
        Edit::Reset(ids) => doc.reset(&ids),
        Edit::Delete(ids) => doc.delete(&ids),
        Edit::Connect(WireSource::Output(from), to) => doc.connect(from, to),
        Edit::Connect(WireSource::EmptyInput(to), from) => doc.connect(from, to),
        Edit::Connect(WireSource::Move(wire), to) => doc.rewire(wire, to),
        Edit::Disconnect(socket) => doc.disconnect(&socket.endpoint, socket.input),
        Edit::OpenInput(group) => doc.open_input(group),
        Edit::RemoveInput(input) => doc.remove_input(&input),
        Edit::Group(ids, p, closed) => doc.group(&ids, &closed).map(|id| added = Some((id, p))),
        Edit::Ungroup(id) => doc.ungroup(&id),
        Edit::RenameGroup(id, name) => doc.rename_group(&id, &name),
        Edit::AddPort(panel) => doc.add_port(&panel).map(|new| port = Some(Box::new(new))),
        Edit::RenamePort(port, name) => doc.rename_port(&port, &name),
        Edit::RemovePort(port) => doc.remove_port(&port),
        Edit::Set { id, values, .. } => doc.set(&id, values),
        Edit::Action { id, name, event } => doc
            .live
            .ui_action(&id, &name, &event)
            .map_err(|e| match e {
                gemma::Error::Execution(message) if number => message,
                e => e.to_string(),
            })
            .and_then(|values| {
                if values.is_empty()
                    || (number
                        && values.iter().all(|(key, value)| {
                            doc.live.interfaces()[&id].config.get(key) == Some(value)
                        }))
                {
                    Ok(())
                } else {
                    doc.set(&id, values)
                }
            }),
        Edit::Travel(way, parts) => parts
            .map_or(Ok(vec![]), |parts| parts.restore(doc, catalog))
            .map(|settings| checked = settings)
            .map_err(|error| format!("Could not {}. {error}", way.name().to_lowercase())),
    };
    changed &= result.is_ok();
    if let Some(before) = before {
        catalog.prune(doc);
        let same = |(a, b): (&Arc<_>, &Arc<_>)| Arc::ptr_eq(a, b);
        changed = before.len() != catalog.entries.len()
            || !before.values().zip(catalog.entries.values()).all(same);
    }
    Reply::Edited {
        package,
        layout: None,
        checked,
        replacement: None,
        library: changed.then(|| catalog.entries.clone()),
        snapshot: Snapshot::new(doc, catalog),
        added,
        pasted,
        fitted,
        faces: BTreeMap::new(),
        port,
        error: result.err(),
    }
}

type Replies = asynchronous::UnboundedSender<Reply>;
const MAX_PENDING: usize = 4096;

const EMPTY: &str = r#"{"version":1,"graph":{"nodes":[],"connections":[]}}"#;

enum Origin {
    Scene(String),
    File(PathBuf, Option<mpsc::Receiver<()>>),
}

fn run(
    paths: Paths,
    revision: Revision,
    mut clock: Playback,
    turn: Option<mpsc::Receiver<()>>,
    stop: mpsc::Receiver<()>,
    jobs: mpsc::Receiver<Job>,
    replies: &Replies,
) -> Result<(), Box<dyn std::error::Error>> {
    let restore_warning = gemma::Project::restore(&paths.root).err();
    let initial = paths.read()?;
    let mut first = initial.clone();
    let mut opened = Catalog::open(first.clone());
    let mut broken = None;
    if opened.is_err() && *first.scripts != gemma::Scripts::embedded() {
        first.scripts = Arc::new(gemma::Scripts::embedded());
        let retried = Catalog::open(first.clone());
        if retried.is_ok() {
            broken = std::mem::replace(&mut opened, retried).err();
        } else {
            first.scripts = initial.scripts.clone();
        }
    }
    let ((mut doc, mut catalog), warning) = match opened {
        Ok(opened) => (opened, broken),
        Err(error)
            if initial.prelude != gemma::embedded_prelude()
                || initial.ui != gemma::embedded_ui() =>
        {
            let mut files = first;
            if error.contains("ui:") {
                files.ui = gemma::embedded_ui();
            } else {
                files.prelude = gemma::embedded_prelude().into();
            }
            (Catalog::open(files)?, Some(error))
        }
        Err(error) => return Err(error.into()),
    };
    let saved = revision.parse();
    let first_run = matches!(saved, Ok(None));
    let workspace = saved.and_then(|saved| {
        let workspace = saved.unwrap_or_else(Workspace::starter);
        match workspace.apply(&mut doc, &mut catalog) {
            Ok(applied) => Ok(applied.layout),
            Err(_) if first_run => Ok(Layout::default()),
            Err(error) => Err(error),
        }
    });
    let mut painter = Painter::default();
    replies.unbounded_send(Reply::Ready {
        first_run,
        controls: layouts(&mut doc, None, None)(&mut painter)
            .ok()
            .map(Box::new),
        workspace,
        warning: warning.or(restore_warning),
        library: catalog.entries.clone(),
        snapshot: Snapshot::new(&doc, &catalog),
        interrupt: doc.live.interrupt_handle(),
    })?;
    let events = replies.clone();
    let watch = paths.clone();
    thread::Builder::new()
        .name("gemma-files".into())
        .spawn(move || {
            watch.watch(Ok(initial), stop, |old, new| {
                let checks = new
                    .map(|files| Catalog::check_changes(old, files))
                    .unwrap_or_default();
                events.unbounded_send(Reply::SourcesChanged(checks)).is_ok()
            });
        })?;
    if let Some(turn) = turn {
        if turn.recv().is_err() {
            return Ok(());
        }
        clock = Playback::new(Instant::now());
    }
    serve(doc, catalog, paths, jobs, replies, clock, painter);
    Ok(())
}

fn refreshed(doc: &Document, catalog: &Catalog, replacement: Option<Replacement>) -> Reply {
    Reply::Edited {
        package: None,
        layout: None,
        checked: vec![],
        library: Some(catalog.entries.clone()),
        snapshot: Snapshot::new(doc, catalog),
        added: None,
        pasted: None,
        fitted: None,
        faces: BTreeMap::new(),
        port: None,
        error: None,
        replacement,
    }
}

struct Restart {
    catalog: Catalog,
    graph: Graph,
    next_id: usize,
    brought: Vec<Brought>,
    files: Sources,
    running: bool,
    rate: f64,
}

impl Restart {
    fn run(mut self, paths: Paths, replies: &Replies) -> Result<(), Box<dyn std::error::Error>> {
        let saved = Workspace::capture(
            &self.graph,
            &self.catalog.entries,
            &Default::default(),
            Layout::default(),
        );
        let (mut doc, mut catalog) = Catalog::open(self.files)?;
        for (key, entry) in &catalog.entries {
            if let Some(rejected) = &entry.rejected
                && self
                    .catalog
                    .entries
                    .values()
                    .any(|old| old.stem == *key && old.rejected.is_none())
            {
                return Err(rejected.trace.to_string().into());
            }
        }
        saved.apply(&mut doc, &mut catalog)?;
        doc.next_id = self.next_id;
        doc.brought = self.brought;
        self.catalog = catalog;
        let (jobs, requests) = mpsc::channel();
        let replacement = Replacement {
            jobs,
            interrupt: doc.live.interrupt_handle(),
        };
        replies.unbounded_send(refreshed(&doc, &self.catalog, Some(replacement)))?;
        let mut clock = Playback::new(Instant::now());
        clock.status.running = self.running;
        clock.status.rate = self.rate;
        clock.status.speed = if self.running { self.rate } else { 0. };
        serve(
            doc,
            self.catalog,
            paths,
            requests,
            replies,
            clock,
            Painter::default(),
        );
        Ok(())
    }
}

#[derive(Default)]
struct Flipped {
    tick: Option<u64>,
    keys: HashSet<(String, String)>,
}

impl Flipped {
    fn by(doc: &Document, edit: &Edit) -> Vec<(String, String)> {
        let Edit::Set { id, values, .. } = edit else {
            return vec![];
        };
        let Some(spec) = doc.live.interfaces().get(id) else {
            return vec![];
        };
        let flips = values
            .iter()
            .filter(|(key, value)| value.is_boolean() && spec.config.get(*key) != Some(*value));
        flips.map(|(key, _)| (id.clone(), key.clone())).collect()
    }

    fn hides(&self, tick: Option<u64>, keys: &[(String, String)]) -> bool {
        self.tick == tick && keys.iter().any(|key| self.keys.contains(key))
    }

    fn add(&mut self, tick: Option<u64>, keys: Vec<(String, String)>) {
        if self.tick != tick {
            self.tick = tick;
            self.keys.clear();
        }
        self.keys.extend(keys);
    }
}

fn serve(
    mut doc: Document,
    mut catalog: Catalog,
    paths: Paths,
    jobs: mpsc::Receiver<Job>,
    replies: &Replies,
    mut clock: Playback,
    mut painter: Painter,
) {
    if let Err(error) = doc.live.reset() {
        clock.fault(error.to_string());
    }
    type Paint = Box<dyn FnOnce(&mut Painter) -> Option<Reply> + Send>;
    let (paint, frames) = mpsc::channel::<Paint>();
    let decoded = replies.clone();
    thread::Builder::new()
        .name("gemma-preview".into())
        .spawn(move || {
            for finish in frames {
                if let Some(reply) = finish(&mut painter)
                    && decoded.unbounded_send(reply).is_err()
                {
                    break;
                }
            }
        })
        .expect("start preview renderer");
    let mut simulation_hz = doc.live.simulation_hz();
    let mut evaluate_plan = true;
    let mut structural_layout = true;
    let mut notified = false;
    let mut flipped = Flipped::default();
    loop {
        let wake = clock.progress.next.is_none() && doc.live.shows_clock() || doc.live.restarted();
        if evaluate_plan || wake {
            if simulation_hz != doc.live.simulation_hz() {
                simulation_hz = doc.live.simulation_hz();
                clock.restart(Instant::now());
            }
            structural_layout |= evaluate_plan;
            let at = Duration::from_secs_f64(clock.progress.time);
            if let Err(error) = clock.advance(&mut doc.live, at) {
                clock.fault(error);
            }
            evaluate_plan = false;
        }
        let now = Instant::now();
        let wait = if notified {
            clock.sleep_until_window(now)
        } else {
            clock.sleep_until_next(now)
        };
        let job = if let Some(wait) = wait {
            match jobs.recv_timeout(wait) {
                Ok(job) => job,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    let now = Instant::now();
                    let changed = if clock.window_due(now) {
                        clock.play(&mut doc.live, now).unwrap_or_else(|e| {
                            clock.fault(e);
                            true
                        })
                    } else {
                        clock.due(now)
                    };
                    if changed && !notified {
                        if replies.unbounded_send(Reply::SimulationDue).is_err() {
                            break;
                        }
                        notified = true;
                    }
                    continue;
                }
            }
        } else if let Ok(job) = jobs.recv() {
            job
        } else {
            break;
        };
        let at = match &job {
            Job::StartScrub(_)
            | Job::StartAhead(_)
            | Job::Edit(
                _,
                Edit::Transport(Command::Reset | Command::Seek(_) | Command::Overflow),
            ) => None,
            Job::Edit(at, _) => Some(*at),
            _ => Some(Instant::now()),
        };
        if at.is_some_and(|at| clock.due(at)) {
            let changed = clock.play(&mut doc.live, at.unwrap()).unwrap_or_else(|e| {
                clock.fault(e);
                true
            });
            if changed && !notified && !matches!(job, Job::Frame(_)) {
                if replies.unbounded_send(Reply::SimulationDue).is_err() {
                    break;
                }
                notified = true;
            }
        }
        let reply = if let Job::StartScrub(requests) = job {
            scrub::start(&catalog.sources, requests, replies);
            continue;
        } else if let Job::StartAhead(requests) = job {
            ahead::start(requests, replies);
            continue;
        } else if let Job::Edit(at, Edit::Transport(command)) = job {
            if let Err(error) = clock.command(&mut doc.live, command, at) {
                clock.fault(error);
            }
            evaluate_plan = false;
            Reply::Transport(clock.status.clone())
        } else if let Job::Frame(request) = job {
            notified = false;
            structural_layout = false;
            let playhead = clock.presentation_time(Instant::now());
            let pending = preview(
                &mut doc,
                &request.visible,
                request.inspect,
                Some(playhead),
                request.entry,
            );
            let status = clock.status.clone();
            let finish = move |painter: &mut Painter| {
                let frame = pending(painter).map(|previews| (previews, status));
                Some(Reply::Frame(frame))
            };
            if paint.send(Box::new(finish)).is_err() {
                break;
            }
            continue;
        } else if let Job::Restore(revision, file) = job {
            let result = revision
                .parse()
                .and_then(|saved| saved.ok_or_else(|| "Missing workspace".to_owned()))
                .and_then(|workspace| {
                    if let Some(file) = &file {
                        workspace.belongs(file, &catalog.sources.project.root)?;
                    }
                    workspace.apply(&mut doc, &mut catalog)
                });
            match result {
                Ok(applied) if !applied.graph_changed => Reply::Canvas(applied.layout),
                Ok(applied) => {
                    clock.held = file.is_none();
                    evaluate_plan = true;
                    let pending = layouts(&mut doc, None, None);
                    let library = catalog.entries.clone();
                    let snapshot = Snapshot::new(&doc, &catalog);
                    if paint
                        .send(Box::new(move |painter| {
                            let (controls, error) = match pending(painter) {
                                Ok(controls) => (controls, None),
                                Err(error) => (Previews::default(), Some(error)),
                            };
                            Some(Reply::Edited {
                                package: None,
                                layout: Some((applied.layout, Box::new(controls))),
                                checked: vec![],
                                replacement: None,
                                library: Some(library),
                                snapshot,
                                added: None,
                                pasted: None,
                                fitted: None,
                                faces: BTreeMap::new(),
                                port: None,
                                error,
                            })
                        }))
                        .is_err()
                    {
                        break;
                    }
                    continue;
                }
                Err(error) => Reply::RestoreFailed(error),
            }
        } else if let Job::Reload(checks) = job {
            match paths.read() {
                Err(error) => Reply::ReloadStatus(Some(error)),
                Ok(files) if files == catalog.sources => Reply::ReloadStatus(None),
                Ok(files) if files.needs_restart(&catalog.sources) => {
                    let restart = Restart {
                        catalog: catalog.clone(),
                        graph: doc.graph.clone(),
                        next_id: doc.next_id,
                        brought: doc.brought.clone(),
                        files,
                        running: clock.status.running,
                        rate: clock.status.rate,
                    };
                    let events = replies.clone();
                    let new_paths = paths.clone();
                    match thread::Builder::new()
                        .name("gemma-js".into())
                        .spawn(move || {
                            if let Err(e) = restart.run(new_paths, &events) {
                                let _ =
                                    events.unbounded_send(Reply::ReloadStatus(Some(e.to_string())));
                            }
                        }) {
                        Ok(_) => continue,
                        Err(e) => Reply::ReloadStatus(Some(e.to_string())),
                    }
                }
                Ok(files) if catalog.ui_only(&files, &checks) => {
                    let check = catalog.prepare_ui(&mut doc, files, checks);
                    if paint
                        .send(Box::new(move |_| {
                            Some(match check() {
                                Ok((library, displays, source)) => Reply::Ui {
                                    library,
                                    displays,
                                    source,
                                },
                                Err(e) => Reply::ReloadStatus(Some(e)),
                            })
                        }))
                        .is_err()
                    {
                        break;
                    }
                    continue;
                }
                Ok(files) => match catalog.reload_checked(&mut doc, files, &checks) {
                    Ok(()) => {
                        evaluate_plan = true;
                        refreshed(&doc, &catalog, None)
                    }
                    Err(e) => Reply::ReloadStatus(Some(e)),
                },
            }
        } else if let Job::CommitUi(library, source) = job {
            match doc.live.install_ui(&source) {
                Ok(()) => {
                    catalog.entries = library;
                    catalog.sources.ui = source;
                    continue;
                }
                Err(e) => Reply::ReloadStatus(Some(e.to_string())),
            }
        } else if let Job::Layout(ids, entry) = job {
            let pending = layouts(&mut doc, ids, entry);
            let sampled = !structural_layout;
            if paint
                .send(Box::new(move |painter| {
                    Some(Reply::Layout {
                        result: pending(painter),
                        sampled,
                    })
                }))
                .is_err()
            {
                break;
            }
            continue;
        } else {
            let Job::Edit(at, edit) = job else {
                unreachable!()
            };
            let travel = matches!(edit, Edit::Travel(..));
            let mut setting = matches!(edit, Edit::Set { .. } | Edit::Action { .. });
            let flips = Flipped::by(&doc, &edit);
            if flipped.hides(clock.progress.tick, &flips)
                && let Err(error) = clock.finish_tick(&mut doc.live, at)
            {
                clock.fault(error);
            }
            let known = ports(&doc);
            let refits = edit.refits();
            let reply = evaluate(&mut doc, &mut catalog, edit);
            setting |=
                travel && matches!(&reply, Reply::Edited { checked, .. } if !checked.is_empty());
            if matches!(reply, Reply::Edited { error: None, .. }) {
                evaluate_plan = true;
            }
            if setting {
                structural_layout = false;
                let target = clock.target(at);
                let tick = clock.progress.tick;
                if let Err(error) = clock.advance(&mut doc.live, target) {
                    clock.fault(error);
                }
                if clock.progress.tick == tick {
                    flipped.add(tick, flips);
                }
                evaluate_plan = false;
            }
            let mut other = ports(&doc);
            let again = match &reply {
                Reply::Edited { checked, .. } if refits => checked.as_slice(),
                _ => &[],
            };
            other.retain(|id, ports| known.get(id) != Some(ports) || again.contains(id));
            if !other.is_empty() {
                let pending = layouts(&mut doc, Some(other.into_keys().collect()), None);
                let reply = Arc::new(Mutex::new(Some(reply)));
                let (late, sender) = (reply.clone(), replies.clone());
                let finish = move |painter: &mut Painter| {
                    let waits = reply.lock().unwrap().is_some();
                    let shown = waits.then(|| pending(painter));
                    let mut reply = reply.lock().unwrap().take()?;
                    if let (Reply::Edited { faces, .. }, Some(Ok(previews))) = (&mut reply, shown) {
                        *faces = previews.displays;
                    }
                    Some(reply)
                };
                if paint.send(Box::new(finish)).is_err() {
                    break;
                }
                thread::spawn(move || {
                    thread::sleep(FACE_PATIENCE);
                    if let Some(reply) = late.lock().unwrap().take() {
                        let _ = sender.unbounded_send(reply);
                    }
                });
                continue;
            }
            reply
        };
        if replies.unbounded_send(reply).is_err() {
            break;
        }
    }
}

#[derive(PartialEq)]
enum State {
    Starting,
    Reloading,
    Restoring,
    Idle,
    Editing,
    Connecting(WireSource, Endpoint),
    Disconnecting,
    Adding(Option<String>, String, Pos),
    Publishing,
    Managing,
    Cancelling,
    Validating,
    Rendering,
    Stopped,
}

struct Refresh {
    visible: Vec<String>,
    asked: Instant,
    whole: bool,
    done: Instant,
    cost: Duration,
}

impl Refresh {
    fn ask(&mut self, whole: bool) {
        self.asked = Instant::now();
        self.whole = whole;
    }

    fn arrive(&mut self) {
        if std::mem::take(&mut self.whole) {
            self.done = Instant::now();
            self.cost = self.done - self.asked;
        }
    }

    fn due(&self) -> bool {
        self.done.elapsed() >= self.cost
    }
}

pub struct Worker {
    jobs: mpsc::Sender<Job>,
    state: State,
    editing: bool,
    interrupt: Option<gemma::Interrupt>,
    stale_preview: bool,
    passing: bool,
    dragging: bool,
    needs_layout: bool,
    commanded: Option<bool>,
    touched: Option<HashSet<String>>,
    painting: Option<HashSet<String>>,
    refresh: Refresh,
    making: Option<String>,
    unseen: Option<Instant>,
    lag: Duration,
    moving: Vec<String>,
    entry: Option<NumberDraft>,
    paint_due: bool,
    dirty: Option<Checks>,
    _watch: mpsc::Sender<()>,
    pub project_warning: Option<String>,
    pub reload_error: Option<String>,
    pub package_message: Option<Result<String, String>>,
    replies: Replies,
    file: Option<file::File>,
    revision: Revision,
    restore: bool,
    pub workspace_error: Option<String>,
    pub save_error: Option<String>,
    locked: HashSet<String>,
    pending: VecDeque<(Stamp, Edit)>,
    step: u64,
    trace: Trace,
    pub status: Status,
    idle_frame: Option<FrameRequest>,
    pub library: Library,
    pub snapshot: Snapshot,
    pub previews: Previews,
    scrub: scrub::Feedback,
    lead: ahead::Lead,
}

impl Worker {
    pub fn start() -> (Self, asynchronous::UnboundedReceiver<Reply>) {
        match Paths::first() {
            (paths, Some(file)) => Self::start_file(paths, file),
            (paths, None) => Self::start_with(paths, Origin::Scene(EMPTY.into())),
        }
    }

    pub fn start_scene(workspace: String) -> (Self, asynchronous::UnboundedReceiver<Reply>) {
        Self::start_with(Paths::local(), Origin::Scene(workspace))
    }

    #[cfg(test)]
    pub(super) fn start_at(paths: Paths) -> (Self, asynchronous::UnboundedReceiver<Reply>) {
        let file = paths.root.join("workspace.json");
        Self::start_file(paths, file)
    }

    fn start_file(paths: Paths, file: PathBuf) -> (Self, asynchronous::UnboundedReceiver<Reply>) {
        let file = workspace::place(&file).unwrap_or(file);
        Self::start_with(paths, Origin::File(file, None))
    }

    fn start_with(
        mut paths: Paths,
        origin: Origin,
    ) -> (Self, asynchronous::UnboundedReceiver<Reply>) {
        let (jobs, requests) = mpsc::channel();
        let (watch, stop) = mpsc::channel();
        let (replies, events) = asynchronous::unbounded();
        let now = Instant::now();
        let mut lost_project = None;
        let (clock, file, revision, turn) = match origin {
            Origin::Scene(text) => (Playback::held(now), None, Revision::scene(text), None),
            Origin::File(path, turn) => {
                let (mut file, revision) = file::File::start(path, paths.root.clone(), &replies);
                if turn.is_none() {
                    lost_project = file.find_project(&revision, &mut paths);
                }
                (Playback::new(now), Some(file), revision, turn)
            }
        };
        let status = clock.status.clone();
        let initial = revision.clone();
        let answers = replies.clone();
        thread::Builder::new()
            .name("gemma-js".into())
            .spawn(move || {
                if let Err(error) = run(paths, initial, clock, turn, stop, requests, &replies) {
                    let _ = replies.unbounded_send(Reply::Failed(error.to_string()));
                }
            })
            .expect("start JavaScript worker");
        (
            Self {
                jobs,
                state: State::Starting,
                editing: false,
                interrupt: None,
                stale_preview: false,
                passing: false,
                dragging: false,
                needs_layout: true,
                commanded: None,
                touched: None,
                painting: None,
                refresh: Refresh {
                    visible: vec![],
                    asked: now,
                    whole: false,
                    done: now,
                    cost: Duration::ZERO,
                },
                making: None,
                unseen: None,
                lag: Duration::ZERO,
                moving: vec![],
                entry: None,
                paint_due: false,
                dirty: None,
                _watch: watch,
                project_warning: lost_project,
                reload_error: None,
                package_message: None,
                replies: answers,
                file,
                revision,
                restore: false,
                workspace_error: None,
                save_error: None,
                locked: HashSet::new(),
                pending: VecDeque::new(),
                step: 0,
                trace: Trace::None,
                status,
                idle_frame: None,
                library: BTreeMap::new(),
                snapshot: Snapshot::default(),
                previews: Previews::default(),
                scrub: scrub::Feedback::default(),
                lead: ahead::Lead::default(),
            },
            events,
        )
    }

    pub fn load_scene(&mut self, workspace: String) {
        self.revision = Revision::scene(workspace);
        self.restore = true;
    }

    pub fn loaded(&self) -> bool {
        !self.restore
            && !matches!(
                self.state,
                State::Starting | State::Restoring | State::Reloading | State::Stopped
            )
    }

    pub fn starting(&self) -> bool {
        self.state == State::Starting
    }

    pub fn stopped(&self) -> bool {
        self.state == State::Stopped
    }

    pub fn settled(&self) -> bool {
        self.state == State::Idle
            && self.idle_frame.is_some()
            && self.pending.is_empty()
            && self.dirty.is_none()
            && !self.restore
            && !self.needs_layout
            && !self.stale_preview
    }

    pub fn awaits_faces(&self) -> bool {
        self.needs_layout
    }

    pub fn managing(&self) -> bool {
        self.state == State::Managing
            || self
                .pending
                .iter()
                .any(|(_, edit)| matches!(edit, Edit::Package(_)))
    }

    pub fn publishing(&self) -> bool {
        matches!(self.state, State::Publishing | State::Cancelling)
    }

    pub fn submission_stopped(&self, reply: &Reply) -> bool {
        self.state == State::Cancelling && matches!(reply, Reply::Edited { error: Some(_), .. })
    }

    pub fn cancel_submission(&mut self) -> bool {
        self.pending
            .retain(|(_, edit)| !matches!(edit, Edit::Publish(..)));
        if self.state == State::Publishing
            && let Some(handle) = &self.interrupt
        {
            handle.terminate_execution();
            self.state = State::Cancelling;
        }
        self.state == State::Cancelling
    }

    pub fn queue(&mut self, edit: Edit) {
        if let Edit::Set { id, .. } | Edit::Action { id, .. } = &edit
            && self.config_locked(id)
        {
            return;
        }
        if !matches!(
            edit,
            Edit::Set { .. } | Edit::Action { .. } | Edit::Transport(_)
        ) {
            self.lead.end();
        }
        let at = Instant::now();
        if self.pending.is_empty() {
            self.idle_frame = None;
        }
        let step = self.step;
        self.pending.push_back((Stamp { at, step }, edit));
        self.dispatch_controls();
    }

    pub fn begin_step(&mut self) -> u64 {
        self.step += 1;
        self.step
    }

    pub fn step_made(&self) -> Option<(u64, &'static str)> {
        match self.trace {
            Trace::Step(step, name) => Some((step, name)),
            _ => None,
        }
    }

    pub fn travels(&self) -> bool {
        self.trace == Trace::Travel
    }

    pub fn will_travel(&self) -> bool {
        let mut waiting = self.pending.iter();
        self.travels() || waiting.any(|(_, edit)| matches!(edit, Edit::Travel(..)))
    }

    pub fn departs(&self) -> Option<Way> {
        match self.pending.front() {
            Some((_, Edit::Travel(way, None))) if self.state == State::Idle => Some(*way),
            _ => None,
        }
    }

    pub fn send_to(&mut self, parts: Option<Parts>) {
        if self.departs().is_none() {
            return;
        }
        match (parts, self.pending.front_mut()) {
            (Some(parts), Some((_, Edit::Travel(_, goal)))) => *goal = Some(parts),
            _ => drop(self.pending.pop_front()),
        }
    }

    pub fn dispatch_controls(&mut self) -> bool {
        if self.state == State::Idle
            && self.needs_layout
            && self.pending.is_empty()
            && !self.stale_preview
            && self.dirty.is_none()
            && !self.restore
        {
            self.request(vec![], None);
            return self.state != State::Stopped;
        }
        if matches!(self.state, State::Idle | State::Rendering)
            && matches!(
                self.pending.front(),
                Some((
                    _,
                    Edit::Set { .. } | Edit::Action { .. } | Edit::Transport(_)
                ))
            )
        {
            if self.state == State::Rendering {
                self.passing = self.dragging && (self.passing || !self.stale_preview);
                self.stale_preview = true;
                self.state = State::Idle;
            }
            self.request(vec![], None);
            return self.state != State::Stopped;
        }
        false
    }

    pub fn play_or_pause(&mut self) {
        let command = if self.will_run() {
            Command::Pause
        } else {
            Command::Play
        };
        self.queue(Edit::Transport(command));
    }

    pub fn will_run(&self) -> bool {
        let mut waiting = self.pending.iter().rev();
        waiting
            .find_map(|(_, edit)| edit.runs())
            .or(self.commanded.filter(|_| self.state == State::Editing))
            .unwrap_or(self.status.running)
    }

    pub fn config_locked(&self, id: &str) -> bool {
        self.locked.contains(id)
    }

    fn reconcile_config(&mut self) {
        self.locked.clear();
        for node in &self.snapshot.graph.nodes {
            if self.library[&node.kind].rejected.is_some() {
                self.locked.insert(node.id.clone());
            }
        }
        self.pending.retain(|(_, edit)| {
            if let Edit::Action { id, .. } = edit {
                return !self.locked.contains(id) && self.snapshot.interfaces.contains_key(id);
            }
            if let Edit::Set { id, values, .. } = edit {
                if self.locked.contains(id) {
                    return false;
                }
                if let Some(spec) = self.snapshot.interfaces.get_mut(id) {
                    spec.config.extend(values.clone());
                }
            }
            true
        });
    }

    pub fn set_field(&mut self, id: &str, key: &str, value: Value) {
        self.set(id, Values::from([(key.into(), value)]));
    }

    pub fn action(&mut self, id: &str, name: &str, event: Value) -> bool {
        if self.config_locked(id) {
            return false;
        }
        self.lead_action(id, name, &event);
        let moves = |event: &Value| event["gesture"] == "drag" && event["begin"] == false;
        if moves(&event)
            && let Some((
                stamp,
                Edit::Action {
                    id: node,
                    name: last,
                    event: unsent,
                },
            )) = self.pending.back_mut()
            && node == id
            && last == name
            && moves(unsent)
        {
            stamp.at = Instant::now();
            *unsent = event;
            return true;
        }
        if self.pending.len() >= MAX_PENDING {
            if !self.input_queue_full() {
                self.queue(Edit::Transport(Command::Overflow));
            }
            return false;
        }
        self.queue(Edit::Action {
            id: id.into(),
            name: name.into(),
            event,
        });
        true
    }

    pub fn input_queue_full(&self) -> bool {
        self.pending
            .iter()
            .any(|(_, edit)| matches!(edit, Edit::Transport(Command::Overflow)))
    }

    pub fn release_button(&mut self, id: &str, key: &str) {
        self.submit(
            id,
            Values::from([(key.into(), Value::Bool(false))]),
            Submission::Release,
        );
    }

    pub fn set(&mut self, id: &str, values: Values) {
        self.submit(id, values, Submission::Discrete);
    }

    pub fn scrub_field(&mut self, id: &str, key: &str, value: Value, start: Instant) {
        self.submit(
            id,
            Values::from([(key.into(), value)]),
            Submission::Scrub(start),
        );
    }

    fn submit(&mut self, id: &str, mut values: Values, source: Submission) {
        if self.config_locked(id) {
            return;
        }
        let Some(spec) = self.snapshot.interfaces.get_mut(id) else {
            return;
        };
        if let Some(display) = self.previews.displays.get(id) {
            values.retain(|key, value| {
                if display.driven.contains_key(key) && spec.locals.contains_key(key) {
                    return false;
                }
                if let Some(mask) = display.masked.get(key)
                    && let Some(channels) = value.as_array_mut()
                {
                    for (i, channel) in channels.iter_mut().enumerate() {
                        if mask.get(i) == Some(&true) {
                            *channel = spec.config[key][i].clone();
                        }
                    }
                }
                true
            });
        }
        if values
            .iter()
            .all(|(key, value)| spec.config.get(key) == Some(value))
        {
            return;
        }
        self.lead_settings(id, &values, matches!(source, Submission::Scrub(_)));
        let Some(spec) = self.snapshot.interfaces.get_mut(id) else {
            return;
        };
        let scrub = match source {
            Submission::Scrub(start) => Some(start),
            _ => None,
        };
        if scrub.is_some()
            && let Some((
                stamp,
                Edit::Set {
                    id: node,
                    values: last,
                    scrub: previous,
                },
            )) = self.pending.back_mut()
            && scrub == *previous
            && id == node
            && last.keys().eq(values.keys())
        {
            stamp.at = Instant::now();
            spec.config.extend(values.clone());
            *last = values;
            return;
        }
        if !matches!(source, Submission::Release) && self.pending.len() >= MAX_PENDING {
            if !self.input_queue_full() {
                self.queue(Edit::Transport(Command::Overflow));
            }
            return;
        }
        spec.config.extend(values.clone());
        self.queue(Edit::Set {
            id: id.into(),
            scrub,
            values,
        });
    }

    pub fn pending_adds<'a>(
        &'a self,
        canvas: Option<&'a str>,
    ) -> impl Iterator<Item = (&'a str, Pos)> + 'a {
        let active = match &self.state {
            State::Adding(canvas, kind, at) => Some((canvas.as_deref(), kind.as_str(), *at)),
            _ => None,
        };
        let waiting = self.pending.iter().filter_map(|(_, edit)| edit.adds());
        let all = active.into_iter().chain(waiting);
        all.filter(move |(to, ..)| *to == canvas)
            .map(|(_, kind, at)| (kind, at))
    }

    pub fn connecting(&self) -> Option<(&WireSource, &Endpoint)> {
        match &self.state {
            State::Connecting(from, to) => Some((from, to)),
            _ => None,
        }
    }

    pub fn pending_connections(&self) -> impl Iterator<Item = (&WireSource, &Endpoint)> {
        self.connecting()
            .into_iter()
            .chain(self.pending.iter().filter_map(|(_, edit)| match edit {
                Edit::Connect(from, to) => Some((from, to)),
                _ => None,
            }))
    }

    pub fn wiring(&self) -> bool {
        matches!(self.state, State::Connecting(..) | State::Disconnecting)
    }

    fn layout_job(&mut self) -> Job {
        self.state = State::Rendering;
        self.needs_layout = false;
        self.paint_due = false;
        self.painting = self.touched.replace(HashSet::new());
        let ids = self.painting.as_ref().map(|touched| self.reached(touched));
        let whole = self.dragging && self.refresh.due();
        self.refresh.ask(whole || ids.is_none());
        let mut ids: Option<Vec<_>> = ids.map(|ids| ids.into_iter().collect());
        self.moving = ids.clone().unwrap_or_default();
        if whole && let Some(ids) = &mut ids {
            ids.extend(self.refresh.visible.iter().cloned());
            ids.sort();
            ids.dedup();
        }
        Job::Layout(ids, None)
    }

    fn repaint(&mut self, ids: Vec<String>, entry: Option<NumberDraft>) -> Job {
        self.state = State::Rendering;
        self.painting = Some(HashSet::new());
        self.refresh.ask(false);
        self.moving.clone_from(&ids);
        Job::Layout(Some(ids), entry)
    }

    fn reached(&self, from: &HashSet<String>) -> HashSet<String> {
        let mut feeds: HashMap<&str, Vec<&str>> = HashMap::new();
        for wire in &self.snapshot.graph.connections {
            if let Some(source) = self.snapshot.routes.source(&wire.from) {
                feeds.entry(&source.node).or_default().push(&wire.to.node);
            }
        }
        let mut reached = from.clone();
        let mut next: Vec<_> = from.iter().map(String::as_str).collect();
        while let Some(id) = next.pop() {
            for to in feeds.remove(id).unwrap_or_default() {
                if reached.insert(to.to_owned()) {
                    next.push(to);
                }
            }
        }
        reached
    }

    fn owe_faces(&mut self, nodes: Option<HashSet<String>>) {
        self.touched = self.touched.take().zip(nodes).map(|(mut all, more)| {
            all.extend(more);
            all
        });
    }

    pub fn request_view(
        &mut self,
        visible: Vec<String>,
        inspect: Option<Endpoint>,
        entry: Option<NumberDraft>,
        dragging: bool,
    ) -> bool {
        if !dragging && self.state == State::Rendering {
            self.dispatch_controls();
        }
        self.dragging = dragging;
        self.refresh.visible.clone_from(&visible);
        self.paint_due = dragging && self.state == State::Validating;
        let idle = self.state == State::Idle;
        self.request_frame(FrameRequest {
            visible,
            inspect,
            entry,
        });
        !idle
            || matches!(
                self.state,
                State::Idle | State::Validating | State::Rendering
            )
    }

    fn request(&mut self, visible: Vec<String>, inspect: Option<Endpoint>) {
        self.request_frame(FrameRequest {
            visible,
            inspect,
            entry: None,
        });
    }

    fn request_frame(&mut self, request: FrameRequest) {
        if self.state != State::Idle {
            return;
        }
        if self.stale_preview && self.pending.is_empty() {
            self.state = State::Rendering;
            return;
        }
        let mut trace = Trace::None;
        let job = if !self.stale_preview
            && self.paint_due
            && self.needs_layout
            && matches!(
                self.pending.front(),
                Some((_, Edit::Set { .. } | Edit::Action { .. }))
            ) {
            self.layout_job()
        } else if let Some((Stamp { at, step }, edit)) = self.pending.pop_front() {
            self.editing = edit.lasts();
            self.making = match &edit {
                Edit::Set { id, .. } | Edit::Action { id, .. } => {
                    self.unseen.get_or_insert(at);
                    Some(id.clone())
                }
                _ => None,
            };
            self.commanded = edit.runs();
            trace = match (&edit, edit.name()) {
                (Edit::Travel(..), _) => Trace::Travel,
                (_, Some(name)) => Trace::Step(step, name),
                _ => Trace::None,
            };
            self.state = match &edit {
                Edit::Set { .. } | Edit::Action { .. } => State::Validating,
                Edit::Add(kind, at) => State::Adding(None, kind.clone(), *at),
                Edit::AddTo(group, kind, at) => {
                    State::Adding(Some(group.clone()), kind.clone(), *at)
                }
                Edit::Fit(fit) => match &fit.goal {
                    Goal::Add { canvas, kind, at } => {
                        State::Adding(canvas.clone(), kind.clone(), *at)
                    }
                    _ => State::Editing,
                },
                Edit::Publish(..) => State::Publishing,
                Edit::Package(_) => State::Managing,
                Edit::Connect(from, to) => State::Connecting(from.clone(), to.clone()),
                Edit::Disconnect(_)
                | Edit::Delete(_)
                | Edit::RemoveInput(_)
                | Edit::RemovePort(_) => State::Disconnecting,
                _ => State::Editing,
            };
            self.passing &= self.state == State::Validating;
            self.idle_frame = None;
            Job::Edit(at, edit)
        } else if let Some(checks) = self.dirty.take() {
            self.state = State::Reloading;
            Job::Reload(checks)
        } else if self.restore && !self.moving() {
            self.restore = false;
            self.state = State::Restoring;
            Job::Restore(self.revision.clone(), self.file().map(Path::to_owned))
        } else if self.needs_layout {
            self.layout_job()
        } else if self.entry != request.entry {
            let old = std::mem::replace(&mut self.entry, request.entry.clone());
            let nodes = [&old, &request.entry].into_iter().flatten();
            let mut nodes: Vec<_> = nodes.map(|draft| draft.entry.node.clone()).collect();
            nodes.dedup();
            self.repaint(nodes, request.entry)
        } else if !self.moving.is_empty() && !self.refresh.due() {
            let moving = std::mem::take(&mut self.moving);
            self.repaint(moving, request.entry)
        } else if self.idle_frame.as_ref() != Some(&request) {
            self.state = State::Rendering;
            self.refresh.ask(true);
            self.idle_frame = Some(request.clone());
            Job::Frame(request)
        } else {
            return;
        };
        self.trace = trace;
        if self.jobs.send(job).is_err() {
            self.state = State::Stopped;
        }
    }

    pub fn obsolete(&self, reply: &Reply) -> bool {
        self.stale_preview
            && match reply {
                Reply::Layout { .. } => !self.passing,
                Reply::Frame(_) => true,
                _ => false,
            }
    }

    pub fn receive(&mut self, reply: Reply) -> Result<(), String> {
        if self.obsolete(&reply) {
            self.stale_preview = false;
            if matches!(reply, Reply::Layout { .. }) {
                let lost = self.painting.take();
                self.owe_faces(lost);
            }
            if self.state == State::Rendering {
                self.state = State::Idle;
            }
            return Ok(());
        }
        if let Reply::Scrub(epoch, readout) = reply {
            self.scrub.receive(epoch, readout);
            return Ok(());
        }
        if let Reply::Ahead(face) = reply {
            self.receive_ahead(face);
            return Ok(());
        }
        if let Reply::Disk(number, event) = reply {
            self.receive_event(number, event);
            return Ok(());
        }
        if matches!(reply, Reply::SimulationDue) {
            self.idle_frame = None;
            return Ok(());
        }
        if matches!(reply, Reply::Nudge) {
            return Ok(());
        }
        if let Reply::SourcesChanged(checks) = reply {
            self.dirty = Some(checks);
            return Ok(());
        }
        let reloading = self.state == State::Reloading;
        let setting = self.state == State::Validating;
        if matches!(reply, Reply::Edited { .. }) {
            self.trace = Trace::None;
        }
        if reloading {
            self.reload_error = None;
        }
        let interrupted = self.state == State::Cancelling;
        if interrupted && let Some(handle) = &self.interrupt {
            handle.cancel_terminate_execution();
        }
        let passing =
            matches!(reply, Reply::Layout { .. }) && std::mem::take(&mut self.stale_preview);
        if !passing || self.state == State::Rendering {
            self.state = State::Idle;
            self.editing = false;
        }
        match reply {
            Reply::Canvas(_) => {
                self.workspace_error = None;
                self.file.iter_mut().for_each(file::File::restored);
                self.reconcile_config();
            }
            Reply::RestoreFailed(error) => self.workspace_error = Some(error),
            Reply::ReloadStatus(error) => self.reload_error = error,
            Reply::Ui {
                library,
                displays,
                source,
            } => {
                self.scrub.reload();
                self.lead.end();
                self.jobs
                    .send(Job::CommitUi(library.clone(), source))
                    .map_err(|_| "Worker stopped")?;
                self.library = library;
                self.previews.displays = displays;
                self.idle_frame = None;
            }
            Reply::Transport(status) => self.status = status,
            Reply::Scrub(..)
            | Reply::Ahead(_)
            | Reply::Disk(..)
            | Reply::Opened(..)
            | Reply::SourcesChanged(_)
            | Reply::SimulationDue
            | Reply::Nudge => {
                unreachable!("handled independently of worker jobs")
            }
            Reply::Ready {
                controls,
                workspace,
                warning,
                library,
                snapshot,
                interrupt,
                ..
            } => {
                self.snapshot = snapshot;
                self.interrupt = Some(interrupt);
                if let Some(controls) = controls {
                    self.previews = *controls;
                    self.needs_layout = false;
                    self.touched = Some(HashSet::new());
                    self.painting = Some(HashSet::new());
                } else {
                    for node in &self.snapshot.graph.nodes {
                        self.previews
                            .displays
                            .insert(node.id.clone(), library[node.kind.as_str()].display.clone());
                    }
                }
                self.library = library;
                self.reload_error = warning;
                if workspace.is_ok() {
                    self.file.iter_mut().for_each(file::File::restored);
                }
                self.workspace_error = workspace.err();
                self.reconcile_config();
            }
            Reply::Edited {
                package,
                layout,
                checked,
                replacement,
                snapshot,
                error,
                mut faces,
                library,
                ..
            } => {
                if !setting || error.is_some() {
                    self.lead.end();
                }
                if reloading || replacement.is_some() {
                    self.scrub.reload();
                    self.lead.reload();
                } else if !setting
                    || (error.is_some()
                        && !self
                            .pending
                            .iter()
                            .any(|(_, edit)| self.scrub.previews(edit)))
                {
                    self.scrub.settle();
                }
                if let Some((result, modified)) = package {
                    if modified && result.is_ok() {
                        self.dirty.get_or_insert_with(Checks::new);
                    }
                    self.package_message = Some(result);
                }
                let restored = layout.is_some();
                if let Some((_, controls)) = layout {
                    self.previews = *controls;
                    self.workspace_error = None;
                    self.file.iter_mut().for_each(file::File::restored);
                } else if reloading && self.workspace_error.is_some() {
                    self.restore = true;
                }
                let touched = (setting
                    && !checked.is_empty()
                    && snapshot.graph.connections == self.snapshot.graph.connections)
                    .then(|| checked.into_iter().collect());
                let replaced = replacement.is_some();
                if let Some(next) = replacement {
                    self.jobs = next.jobs;
                    self.interrupt = Some(next.interrupt);
                }
                if let Some(library) = library {
                    self.library = library;
                    for (old, node) in self.snapshot.graph.nodes.iter().zip(&snapshot.graph.nodes) {
                        if old.id == node.id && (replaced || old.kind != node.kind) {
                            self.previews.errors.remove(&node.id);
                            self.previews
                                .displays
                                .insert(node.id.clone(), self.library[&node.kind].display.clone());
                        }
                    }
                }
                self.previews
                    .displays
                    .retain(|id, _| snapshot.interfaces.contains_key(id));
                self.previews.lend_samples(&mut faces);
                self.previews.displays.extend(faces);
                for node in &snapshot.graph.nodes {
                    if !self.previews.displays.contains_key(&node.id) {
                        let display = self.library[&node.kind].display.clone();
                        self.previews.displays.insert(node.id.clone(), display);
                    }
                }
                let same_scene = reloading
                    && !replaced
                    && self
                        .snapshot
                        .graph
                        .nodes
                        .iter()
                        .map(|n| &n.kind)
                        .eq(snapshot.graph.nodes.iter().map(|n| &n.kind));
                self.snapshot = snapshot;
                self.reconcile_config();
                self.idle_frame = None;
                if restored {
                    self.needs_layout = error.is_some();
                    self.touched = error.is_none().then(HashSet::new);
                } else if !same_scene {
                    self.needs_layout = true;
                    self.owe_faces(touched);
                }
                if !interrupted && let Some(error) = error {
                    return Err(error);
                }
            }
            Reply::Layout { result, sampled } => {
                if (sampled || self.pending.is_empty()) && !interrupted {
                    let mut layout = result?;
                    self.refresh.arrive();
                    self.painting = Some(HashSet::new());
                    self.lag = self.unseen.take().map_or(self.lag, |at| at.elapsed());
                    self.keep_ahead(&mut layout.displays);
                    if !layout.transitioning {
                        self.moving.clear();
                    }
                    if self.pending.is_empty() && !passing {
                        self.scrub.settle();
                    }
                    layout.flowing = std::mem::take(&mut self.previews.flowing);
                    layout.errors = std::mem::take(&mut self.previews.errors);
                    layout
                        .errors
                        .retain(|id, _| self.snapshot.interfaces.contains_key(id));
                    if !sampled {
                        self.previews.lend_samples(&mut layout.displays);
                    }
                    let mut displays = std::mem::take(&mut self.previews.displays);
                    displays.extend(std::mem::take(&mut layout.displays));
                    layout.displays = displays;
                    let mut basis = std::mem::take(&mut self.previews.basis);
                    basis.update(std::mem::take(&mut layout.basis));
                    layout.basis = basis;
                    self.previews = layout;
                } else {
                    let lost = self.painting.take();
                    self.owe_faces(lost);
                }
            }
            Reply::Frame(result) => {
                if self.pending.is_empty() && !interrupted {
                    let (mut previews, status) = result?;
                    self.refresh.arrive();
                    self.keep_ahead(&mut previews.displays);
                    self.previews.basis.update(previews.basis);
                    self.scrub.settle();
                    let wake = previews.shows_clock && !status.active;
                    if !previews.transitioning {
                        self.moving.clear();
                    }
                    if previews.transitioning || (status.running && (previews.scrolling || wake)) {
                        self.idle_frame = None;
                    }
                    self.status = status;
                    self.previews.sample = previews.sample;
                    self.previews.flowing = previews.flowing;
                    self.previews.displays.extend(previews.displays);
                    self.previews.errors = previews.errors;
                }
            }
            Reply::Failed(error) => {
                self.state = State::Stopped;
                return Err(error);
            }
        }
        Ok(())
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        if let Some(handle) = &self.interrupt {
            handle.terminate_execution();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::StreamExt;

    fn previews(raw: BTreeMap<String, Value>, errors: BTreeMap<String, String>) -> Previews {
        let decode = |(id, value): (String, _)| {
            let display =
                serde_json::from_value(value).unwrap_or_else(|e| Display::failed(&id, &e));
            (id, Arc::new(display))
        };
        Previews {
            displays: raw.into_iter().map(decode).collect(),
            errors,
            ..Default::default()
        }
    }

    async fn next(events: &mut asynchronous::UnboundedReceiver<Reply>) -> Reply {
        tokio::time::timeout(Duration::from_secs(60), events.next())
            .await
            .expect("worker timed out")
            .expect("worker closed")
    }

    async fn next_from_graph(
        worker: &mut Worker,
        events: &mut asynchronous::UnboundedReceiver<Reply>,
    ) -> Reply {
        loop {
            match next(events).await {
                reply @ Reply::Ahead(_) => worker.receive(reply).unwrap(),
                reply => return reply,
            }
        }
    }

    async fn drain(
        worker: &mut Worker,
        events: &mut asynchronous::UnboundedReceiver<Reply>,
        ids: &[String],
    ) {
        loop {
            worker.request(ids.to_owned(), None);
            if worker.state == State::Idle {
                break;
            }
            worker.receive(next(events).await).unwrap();
        }
    }
    async fn until_edited(
        worker: &mut Worker,
        events: &mut asynchronous::UnboundedReceiver<Reply>,
    ) {
        loop {
            let reply = next(events).await;
            let edited = matches!(reply, Reply::Edited { .. });
            worker.receive(reply).unwrap();
            if edited {
                return;
            }
        }
    }
    fn port(node: &str, name: &str) -> Endpoint {
        Endpoint {
            node: node.to_owned(),
            port: name.to_owned(),
        }
    }

    #[tokio::test]
    async fn saved_workspaces_do_not_depend_on_the_sample_colors() {
        let (folder, paths) = Paths::fixture();
        let color = folder.path().join("library/color.js");
        let source = std::fs::read_to_string(&color).unwrap().replace(
            "holds: channels,",
            "holds: color => { if (color[0] === 1) throw Error('no red'); return true; },",
        );
        std::fs::write(&color, source).unwrap();
        {
            let (mut worker, mut events) = Worker::start_at(paths.clone());
            worker.receive(next(&mut events).await).unwrap();
            assert!(worker.can_save());
            assert!(worker.snapshot.graph.nodes.is_empty());
            assert!(worker.library["color"].rejected.is_none());
        }
        let saved = r#"{"version":1,"graph":{"nodes":[{"id":"green","kind":"color","config":{"color":[0,1,0]}}]}}"#;
        std::fs::write(folder.path().join("workspace.json"), saved).unwrap();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        assert!(worker.can_save(), "{:?}", worker.workspace_error);
        assert!(!worker.config_locked("green"));
        assert_eq!(worker.snapshot.interfaces.len(), 1);
        assert_eq!(
            worker.snapshot.interfaces["green"].config["color"],
            serde_json::json!([0, 1, 0])
        );
    }

    #[tokio::test]
    async fn a_scene_stays_in_the_project_that_it_is_drawn_for() {
        let (_folder, other) = Paths::fixture();
        let scene = |value: u32| {
            let node = serde_json::json!({"id":"n", "kind":"@gemma/basics#number",
                "config":{"value":value}});
            serde_json::json!({"version":1, "project":other.root, "graph":{"nodes":[node]}})
                .to_string()
        };
        let checkout = Path::new(env!("CARGO_MANIFEST_DIR"));
        let (mut worker, mut events) = Worker::start_scene(scene(1));
        for value in [1, 2] {
            if value == 2 {
                worker.load_scene(scene(value));
            }
            while !worker.loaded() {
                worker.request(vec![], None);
                worker.receive(next(&mut events).await).unwrap();
            }
            assert_eq!(worker.workspace_error, None);
            assert_eq!(worker.reload_error, None);
            assert_eq!(worker.file(), None);
            assert_eq!(worker.snapshot.interfaces["n"].config["value"], value);
            let root = &worker.snapshot.project.root;
            assert_eq!(*root, checkout.canonicalize().unwrap());
        }
    }

    #[tokio::test]
    async fn missing_workspace_kind_recovers_when_its_source_arrives() {
        use std::fs;
        let (folder, paths) = Paths::fixture();
        let file = folder.path().join("workspace.json");
        let original = r#"{"version":1,"graph":{"nodes":[{"id":"late","kind":"new-source"}]}}"#;
        fs::write(&file, original).unwrap();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        assert!(!worker.can_save());
        assert!(
            worker
                .workspace_error
                .as_ref()
                .unwrap()
                .contains("new-source")
        );
        worker.save_workspace(Layout::default());
        fs::write(
            folder.path().join("library/new-source.js"),
            r#"export default {name:"New source",outputs:{v:number()},execute:()=>({v:5})}"#,
        )
        .unwrap();
        worker.receive(next(&mut events).await).unwrap();
        drain(&mut worker, &mut events, &["late".into()]).await;
        assert!(worker.can_save(), "{:?}", worker.workspace_error);
        assert!(worker.snapshot.interfaces.contains_key("late"));
        assert_eq!(worker.snapshot.graph.nodes.len(), 1);
        assert_eq!(fs::read_to_string(&file).unwrap(), original);
    }

    #[tokio::test]
    async fn workspace_reload_keeps_live_cards_and_skips_temporary_defaults() {
        use crate::editor::display::Widget;
        use std::fs;
        let (folder, paths) = Paths::fixture();
        fs::write(
            folder.path().join("library/marker.js"),
            r#"export default {
              inputs: { value: input(number(), 0) },
              outputs: { value: number() },
              execute: ({inputs}) => ({ value: inputs.value }),
              display: ({config}) => [ui.text(String(config.value)),
                ui.vector(ui.output("value"), {compact:true})]
            }"#,
        )
        .unwrap();
        let file = folder.path().join("workspace.json");
        let write = |x, value| {
            let workspace = serde_json::json!({
                "version":1,
                "graph":{"nodes":[{"id":"n","kind":"marker","config":{"value":value}}]},
                "layout":{"positions":{"n":[x,0]}}
            });
            fs::write(&file, workspace.to_string()).unwrap();
        };
        write(0, 7);
        let (mut worker, mut events) = Worker::start_at(paths);
        let ids = ["n".to_string()];
        worker.receive(next(&mut events).await).unwrap();
        assert!(matches!(&worker.previews.displays["n"].widgets[0],
            Widget::Text { text, .. } if text == "7"));
        assert!(!worker.needs_layout);
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(worker.previews.displays["n"].output["value"], 7);

        write(22, 7);
        worker.receive(next(&mut events).await).unwrap();
        worker.request(ids.to_vec(), None);
        let canvas = next(&mut events).await;
        assert!(matches!(canvas, Reply::Canvas(_)));
        worker.receive(canvas).unwrap();
        assert_eq!(worker.previews.displays["n"].output["value"], 7);
        worker.request(ids.to_vec(), None);
        assert!(worker.state == State::Idle);

        write(44, 9);
        worker.receive(next(&mut events).await).unwrap();
        worker.request(ids.to_vec(), None);
        worker.receive(next(&mut events).await).unwrap();
        assert!(matches!(&worker.previews.displays["n"].widgets[0],
            Widget::Text { text, .. } if text == "9"));
        assert!(!worker.needs_layout);
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(worker.previews.displays["n"].output["value"], 9);
    }

    #[tokio::test]
    async fn workspace_autosave_restart_and_external_repair() {
        use std::fs;
        let (folder, paths) = Paths::fixture();
        let file = folder.path().join("workspace.json");
        let (mut worker, mut events) = Worker::start_at(paths.clone());
        worker.receive(next(&mut events).await).unwrap();
        worker.queue(Edit::Add("number".into(), Pos::default()));
        drain(&mut worker, &mut events, &[]).await;
        worker.set_field("number-4", "value", serde_json::json!(42));
        drain(&mut worker, &mut events, &[]).await;
        worker.save_workspace(Layout::default());
        drop(worker);

        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        drain(&mut worker, &mut events, &[]).await;
        assert_eq!(worker.snapshot.interfaces["number-4"].config["value"], 42);
        worker.save_workspace(Layout::default());
        assert!(worker.unsaved());
        worker.receive(next(&mut events).await).unwrap();
        assert!(!worker.unsaved());
        assert!(
            tokio::time::timeout(Duration::from_millis(400), events.next())
                .await
                .is_err()
        );

        for bad in [
            r#"{"version":1,"graph":"#,
            r#"{"version":33,"graph":{"nodes":[]}}"#,
            r#"{"version":1,"graph":{"nodes":[{"id":"bad","kind":"missing"}]}}"#,
            r#"{"version":1,"graph":{"nodes":[{"id":"n","kind":"number"}],"connections":[{"from":{"node":"missing","port":"value"},"to":{"node":"n","port":"value"}}]}}"#,
        ] {
            fs::write(&file, bad).unwrap();
            worker.receive(next(&mut events).await).unwrap();
            drain(&mut worker, &mut events, &[]).await;
            assert!(worker.workspace_error.is_some());
            assert!(!worker.can_save());
            assert_eq!(worker.snapshot.interfaces["number-4"].config["value"], 42);
            worker.save_workspace(Layout::default());
            assert_eq!(fs::read_to_string(&file).unwrap(), bad);
        }
        let swap = folder.path().join("atomic-save");
        let fixed = r#"{"version":1,"graph":{"nodes":[{"id":"number-20","kind":"number","config":{"value":77}}]}}"#;
        fs::write(&swap, fixed).unwrap();
        fs::rename(swap, &file).unwrap();
        worker.receive(next(&mut events).await).unwrap();
        drain(&mut worker, &mut events, &["number-20".into()]).await;
        assert!(worker.workspace_error.is_none());
        assert_eq!(worker.snapshot.interfaces.len(), 1);
        assert_eq!(worker.snapshot.interfaces["number-20"].config["value"], 77);
        assert!(worker.can_save());
        worker.queue(Edit::Add("number".into(), Pos::default()));
        drain(&mut worker, &mut events, &[]).await;
        assert!(worker.snapshot.interfaces.contains_key("number-21"));
        assert_eq!(fs::read_to_string(file).unwrap(), fixed);
    }

    #[tokio::test]
    async fn an_edit_of_a_group_tells_what_is_new_and_the_nodes_run_on() {
        use std::fs;
        async fn edit(
            worker: &mut Worker,
            events: &mut asynchronous::UnboundedReceiver<Reply>,
            edit: Edit,
        ) -> (Option<(String, Pos)>, Option<Endpoint>, Option<String>) {
            worker.queue(edit);
            loop {
                worker.request(vec!["mix-3".into()], None);
                let reply = next(events).await;
                let news = match &reply {
                    Reply::Edited {
                        added, port, error, ..
                    } => Some((added.clone(), port.as_deref().cloned(), error.clone())),
                    _ => None,
                };
                let _ = worker.receive(reply);
                if let Some(news) = news {
                    return news;
                }
            }
        }
        let (folder, paths) = Paths::fixture();
        let file = folder.path().join("workspace.json");
        let (mut worker, mut events) = Worker::start_at(paths.clone());
        worker.receive(next(&mut events).await).unwrap();
        let mix = ["mix-3".to_owned()];
        drain(&mut worker, &mut events, &mix).await;
        let mean = |worker: &Worker| worker.previews.displays["mix-3"].output["mean"].clone();
        let before = mean(&worker);
        assert!(before.is_array());

        let at = crate::editor::pos(44., -66.);
        let nodes = vec!["mix-3".to_owned(), "color-2".to_owned()];
        let (added, ..) = edit(&mut worker, &mut events, Edit::Group(nodes, at, vec![])).await;
        assert_eq!(added, Some(("group-4".to_owned(), at)));
        assert_eq!(worker.snapshot.routes.home("mix-3"), Some("group-4"));
        assert!(worker.snapshot.interfaces.contains_key("group-4/out"));
        assert_eq!(mean(&worker), before, "the display stays");
        drain(&mut worker, &mut events, &mix).await;
        assert_eq!(mean(&worker), before);

        let add = Edit::AddTo("group-4".into(), "number".into(), at);
        worker.queue(add);
        assert_eq!(worker.pending_adds(None).count(), 0);
        let inside: Vec<_> = worker.pending_adds(Some("group-4")).collect();
        assert_eq!(inside, [("number", at)]);
        drain(&mut worker, &mut events, &mix).await;
        assert_eq!(worker.snapshot.routes.home("number-5"), Some("group-4"));

        let inlet = "group-4/in".to_owned();
        let (_, new, _) = edit(&mut worker, &mut events, Edit::AddPort(inlet.clone())).await;
        assert_eq!(new, Some(port(&inlet, "input")));
        let taken = Edit::RenamePort(port(&inlet, "input"), "color".into());
        let (.., error) = edit(&mut worker, &mut events, taken).await;
        assert!(error.unwrap().contains("color"));
        let name = Edit::RenamePort(port(&inlet, "input"), "Glow".into());
        assert_eq!(
            edit(&mut worker, &mut events, name).await,
            Default::default()
        );
        let name = Edit::RenameGroup("group-4".into(), "Warm mix".into());
        assert_eq!(
            edit(&mut worker, &mut events, name).await,
            Default::default()
        );

        worker.save_workspace(Layout::default());
        let graph = worker.snapshot.graph.clone();
        drop(worker);
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        assert_eq!(worker.snapshot.graph, graph);
        assert_eq!(graph.groups[0].name, "Warm mix");
        assert_eq!(graph.groups[0].inputs, ["color", "Glow"]);
        drain(&mut worker, &mut events, &mix).await;
        assert_eq!(mean(&worker), before);
        let (gone, ..) = edit(&mut worker, &mut events, Edit::Ungroup("group-4".into())).await;
        assert_eq!(gone, None);
        assert!(worker.snapshot.graph.groups.is_empty());
        drain(&mut worker, &mut events, &mix).await;
        assert_eq!(mean(&worker), before);

        let saved = r#"{"version":1,"graph":{"nodes":[{"id":"n","kind":"number"}],
            "groups":[{"id":"group-20","name":"Late","members":["n"]}]}}"#;
        fs::write(&file, saved).unwrap();
        worker.receive(next(&mut events).await).unwrap();
        drain(&mut worker, &mut events, &[]).await;
        assert_eq!(worker.workspace_error, None);
        let add = Edit::Add("number".into(), Pos::default());
        let (added, ..) = edit(&mut worker, &mut events, add).await;
        assert_eq!(added.unwrap().0, "number-21");
    }

    #[tokio::test]
    async fn new_nodes_come_with_the_faces_of_their_own_settings() {
        use crate::editor::display::Widget;
        let (folder, paths) = Paths::fixture();
        std::fs::write(
            folder.path().join("library/marker.js"),
            r#"export default {
              inputs: { value: input(number(), 0) },
              outputs: { value: number() },
              execute: ({inputs}) => ({ value: inputs.value }),
              display: ({config}) => [ui.text(String(config.value))]
            }"#,
        )
        .unwrap();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        drain(&mut worker, &mut events, &[]).await;
        let clip = r#"{"version":1, "graph":{"nodes":[
            {"id":"m", "kind":"marker", "config":{"value":7}}]}}"#;
        let paste = Paste {
            name: "duplicate",
            clip: Workspace::parse(clip.as_bytes()).unwrap(),
            canvas: None,
            feeds: vec![],
            aim: Pos::default(),
        };
        worker.queue(Edit::Paste(Box::new(paste)));
        worker.queue(Edit::Swap("mix-3".into(), "marker".into(), Pos::default()));
        for (id, shown) in [("marker-4", "7"), ("marker-5", "0")] {
            worker.request(vec![], None);
            let reply = next(&mut events).await;
            assert!(matches!(&reply, Reply::Edited { pasted, error: None, .. }
                if pasted.is_some() == (id == "marker-4")));
            worker.receive(reply).unwrap();
            let face = &worker.previews.displays[id].widgets;
            assert!(matches!(&face[0], Widget::Text { text, .. } if text == shown));
        }
        let before = worker.library.clone();
        worker.queue(Edit::Delete(HashSet::from(["marker-4".to_owned()])));
        drain(&mut worker, &mut events, &[]).await;
        assert!(!worker.previews.displays.contains_key("marker-4"));
        assert!(before.keys().eq(worker.library.keys()));
    }

    #[tokio::test]
    async fn cards_with_other_ports_come_with_their_new_faces() {
        let (_folder, paths) = Paths::fixture();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        drain(&mut worker, &mut events, &["mix-3".into()]).await;
        let shown = worker.previews.displays["mix-3"].output["mean"].clone();
        assert!(shown.is_array());
        let mut change = async |edit: Edit| {
            worker.queue(edit);
            worker.request(vec![], None);
            loop {
                let reply = next(&mut events).await;
                if let Reply::Edited { faces, error, .. } = &reply {
                    assert_eq!(*error, None);
                    let ids: Vec<_> = faces.keys().cloned().collect();
                    worker.receive(reply).unwrap();
                    assert_eq!(worker.previews.displays["mix-3"].output["mean"], shown);
                    return ids;
                }
                worker.receive(reply).unwrap();
            }
        };
        let more = Endpoint {
            node: "mix-3".into(),
            port: "in".into(),
        };
        assert_eq!(change(Edit::OpenInput(more.clone())).await, ["mix-3"]);
        let red = Values::from([("color".into(), serde_json::json!([1, 0, 0]))]);
        let set = |values| Edit::Set {
            id: "color-1".into(),
            values,
            scrub: None,
        };
        assert!(change(set(red)).await.is_empty());
        let clear = Values::from([("alpha".into(), serde_json::json!(true))]);
        assert_eq!(change(set(clear)).await, ["mix-3"]);
    }

    #[tokio::test]
    async fn a_new_node_does_not_wait_for_a_slow_face() {
        let (folder, paths) = Paths::fixture();
        let hold = folder.path().join("hold");
        std::fs::write(
            folder.path().join("library/slow.js"),
            r#"
            import {existsSync} from "node:fs";
            export default {
                outputs:{value:number()},
                execute:() => ({value:1}),
                display() {
                    const held = existsSync("hold");
                    while (existsSync("hold")) Bun.sleepSync(2);
                    return [ui.text(held ? "late" : "early")];
                }
            }
        "#,
        )
        .unwrap();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        drain(&mut worker, &mut events, &[]).await;
        std::fs::write(&hold, "").unwrap();
        worker.queue(Edit::Add("slow".into(), Pos::default()));
        worker.request(vec![], None);
        until_edited(&mut worker, &mut events).await;
        let text = |worker: &Worker| match &worker.previews.displays["slow-4"].widgets[0] {
            crate::editor::display::Widget::Text { text, .. } => text.clone(),
            _ => unreachable!(),
        };
        assert_eq!(text(&worker), "early");
        std::fs::remove_file(hold).unwrap();
        drain(&mut worker, &mut events, &["slow-4".into()]).await;
        assert!(["early", "late"].contains(&text(&worker).as_str()));
    }

    #[tokio::test]
    async fn names_in_an_older_workspace_become_cables_and_the_old_file_stays() {
        use std::fs;
        let (folder, paths) = Paths::fixture();
        let file = folder.path().join("workspace.json");
        let old = r#"{"version":1,"graph":{
            "nodes":[{"id":"n","kind":"number","config":{"value":4}},{"id":"c","kind":"compare"}],
            "globals":{"Level":{"node":"n","port":"value"}},
            "bindings":{"c":{"a":"Level", "b":"Lost"}}}}"#;
        fs::write(&file, old).unwrap();
        let (mut worker, mut events) = Worker::start_at(paths.clone());
        let ready = next(&mut events).await;
        let Reply::Ready {
            workspace: Ok(layout),
            ..
        } = &ready
        else {
            panic!("missing workspace")
        };
        assert_eq!(
            layout.notes,
            [
                "c.b used the name Lost, but no output had it.",
                "The name Level is gone. A cable from n.value takes its place.",
            ]
        );
        worker.receive(ready).unwrap();
        let copy = folder.path().join("workspace.globals.json");
        assert_eq!(
            worker.old_copy().as_deref(),
            copy.file_name().map(Path::new)
        );
        drain(&mut worker, &mut events, &["c".into()]).await;
        let wire = &worker.snapshot.graph.connections[0];
        assert_eq!(
            (&wire.from, &wire.to),
            (&port("n", "value"), &port("c", "a"))
        );
        assert!(worker.previews.errors.is_empty());
        assert_eq!(fs::read_to_string(&file).unwrap(), old);
        assert!(!copy.exists());
        worker.save_workspace(Layout::default());
        drop(worker);
        assert_eq!(fs::read_to_string(&copy).unwrap(), old);

        let (mut worker, mut events) = Worker::start_at(paths);
        let ready = next(&mut events).await;
        assert!(matches!(&ready, Reply::Ready { workspace: Ok(layout), .. }
            if layout.notes.is_empty()));
        worker.receive(ready).unwrap();
        assert_eq!(worker.snapshot.graph.connections.len(), 1);
        fs::write(&file, old).unwrap();
        worker.receive(next(&mut events).await).unwrap();
        worker.request(vec![], None);
        let reply = next(&mut events).await;
        assert!(matches!(&reply, Reply::Canvas(layout) if layout.notes.len() == 2));
    }

    #[tokio::test]
    async fn starting_at_empty_inputs_creates_two_branches_from_one_output() {
        let (_folder, paths) = Paths::fixture();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        worker.queue(Edit::Add("button".into(), Pos::default()));
        worker.queue(Edit::Add("counter".into(), Pos::default()));
        let output = port("button-4", "value");
        for name in ["count", "reset"] {
            worker.queue(Edit::Connect(
                WireSource::EmptyInput(port("counter-5", name)),
                output.clone(),
            ));
        }
        drain(&mut worker, &mut events, &["counter-5".into()]).await;
        for name in ["count", "reset"] {
            let input = port("counter-5", name);
            assert!(
                worker
                    .snapshot
                    .graph
                    .connections
                    .iter()
                    .any(|wire| wire.from == output && wire.to == input)
            );
        }
    }

    #[tokio::test]
    async fn paused_edits_set_levels_and_only_ticks_can_count_presses() {
        let (_folder, paths) = Paths::fixture();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        worker.queue(Edit::Transport(Command::Pause));
        worker.queue(Edit::Add("button".into(), Pos::default()));
        worker.queue(Edit::Add("counter".into(), Pos::default()));
        worker.queue(Edit::Connect(
            WireSource::Output(port("button-4", "value")),
            port("counter-5", "count"),
        ));
        let ids = ["counter-5".to_owned()];
        worker.queue(Edit::Transport(Command::Reset));
        drain(&mut worker, &mut events, &ids).await;
        let position = worker.status.position;
        assert!(!worker.status.running);
        for _ in 0..7 {
            worker.set_field("button-4", "pressed", Value::Bool(true));
            worker.set_field("button-4", "pressed", Value::Bool(false));
        }
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(worker.status.position, position);
        assert_eq!(
            worker.snapshot.interfaces["button-4"].config["pressed"],
            false
        );
        assert_eq!(worker.previews.displays["counter-5"].output["value"], 0);
        for _ in 0..7 {
            worker.set_field("button-4", "pressed", Value::Bool(true));
            worker.queue(Edit::Transport(Command::Step));
            worker.set_field("button-4", "pressed", Value::Bool(false));
            worker.queue(Edit::Transport(Command::Step));
        }
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(worker.previews.displays["counter-5"].output["value"], 7);
        assert_eq!(
            worker.status.position,
            14. / f64::from(worker.snapshot.graph.simulation_hz)
        );
        worker.queue(Edit::Transport(Command::Reset));
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(worker.previews.displays["counter-5"].output["value"], 0);
        assert_eq!(worker.status.position, 0.);
    }

    #[tokio::test]
    async fn a_preview_after_step_never_consumes_another_delayed_button_change() {
        let (_folder, paths) = Paths::fixture();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        worker.queue(Edit::Transport(Command::Pause));
        for kind in ["button", "delay", "counter"] {
            worker.queue(Edit::Add(kind.into(), Pos::default()));
        }
        for (from, to, input) in [
            ("button-4", "delay-5", "value"),
            ("delay-5", "counter-6", "count"),
        ] {
            worker.queue(Edit::Connect(
                WireSource::Output(port(from, "value")),
                port(to, input),
            ));
        }
        let ids = ["counter-6".to_owned()];
        worker.queue(Edit::SimulationHz(10));
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(worker.snapshot.graph.simulation_hz, 10);
        assert!(!worker.status.running);
        assert_eq!(worker.status.position, 0.);
        for (tick, expected) in [0, 1, 1, 2, 2].into_iter().enumerate() {
            worker.set_field("button-4", "pressed", Value::Bool(tick % 2 == 0));
            worker.queue(Edit::Transport(Command::Step));
            drain(&mut worker, &mut events, &ids).await;
            assert_eq!(worker.status.position, (tick + 1) as f64 / 10.);
            assert_eq!(
                worker.previews.displays["counter-6"].output["value"],
                expected
            );
        }
        worker.queue(Edit::Transport(Command::Rate(0.5)));
        worker.queue(Edit::SimulationHz(240));
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(worker.status.position, 0.);
        assert_eq!(worker.status.rate, 0.5);
        assert!(!worker.status.running);
        assert_eq!(worker.previews.displays["counter-6"].output["value"], 0);
        worker.queue(Edit::Transport(Command::Step));
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(worker.status.position, 1. / 240.);
    }

    #[tokio::test]
    async fn a_saturated_input_queue_still_accepts_a_button_release_and_reset() {
        let (_folder, paths) = Paths::fixture();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        worker.queue(Edit::Transport(Command::Pause));
        worker.queue(Edit::Add("button".into(), Pos::default()));
        let ids = ["button-4".to_owned()];
        drain(&mut worker, &mut events, &ids).await;
        worker.set_field("button-4", "pressed", Value::Bool(true));
        let reply = next(&mut events).await;
        let now = Stamp {
            at: Instant::now(),
            step: 0,
        };
        worker
            .pending
            .extend((0..MAX_PENDING).map(|_| (now, Edit::Delete(HashSet::new()))));
        for _ in 0..3 {
            worker.set_field("color-1", "color", serde_json::json!([0, 1, 0]));
        }
        assert!(worker.input_queue_full());
        assert_eq!(worker.snapshot.interfaces["color-1"].config["color"][0], 1);
        worker.release_button("button-4", "pressed");
        assert_eq!(worker.pending.len(), MAX_PENDING + 2);
        assert_eq!(
            worker.snapshot.interfaces["button-4"].config["pressed"],
            false
        );
        worker.pending.drain(..MAX_PENDING);
        worker.receive(reply).unwrap();
        drain(&mut worker, &mut events, &ids).await;
        assert!(
            worker
                .status
                .fault
                .as_deref()
                .unwrap()
                .contains("Input queue full")
        );
        worker.queue(Edit::Transport(Command::Reset));
        drain(&mut worker, &mut events, &ids).await;
        assert!(worker.status.fault.is_none() && !worker.input_queue_full());
        assert_eq!(
            worker.snapshot.interfaces["button-4"].config["pressed"],
            false
        );
    }

    async fn tapped(hz: u32, paused: bool, taps: usize) -> (Worker, Duration) {
        let folder = tempfile::tempdir_in("target").unwrap();
        let root = folder.path().to_owned();
        std::fs::create_dir(root.join("library")).unwrap();
        for (name, source) in [
            (
                "tap",
                r#"export default {
                    config: { pressed: false }, outputs: { on: boolean() },
                    execute: ({ config }) => ({ on: config.pressed }),
                    display: [ui.vector(ui.output("on"))],
                }"#,
            ),
            (
                "count",
                r#"export default {
                    stateful: true, inputs: { on: boolean() }, outputs: { n: number() },
                    execute: ({ inputs, previous }) => ({ n: (previous?.outputs.n ?? 0)
                        + (inputs.on && !previous?.inputs.on ? 1 : 0) }),
                    display: [ui.vector(ui.output("n"))],
                }"#,
            ),
        ] {
            std::fs::write(root.join(format!("library/{name}.js")), source).unwrap();
        }
        std::fs::write(
            root.join("workspace.json"),
            serde_json::json!({"version": 1, "graph": {
                "simulation_hz": hz,
                "nodes": [{"id": "b", "kind": "tap"}, {"id": "c", "kind": "count"}],
                "connections": [{"from": {"node": "b", "port": "on"}, "to": {"node": "c", "port": "on"}}],
            }})
            .to_string(),
        )
        .unwrap();
        let (mut worker, mut events) = Worker::start_at(Paths { root });
        worker.receive(next(&mut events).await).unwrap();
        assert_eq!(worker.workspace_error, None);
        if paused {
            worker.queue(Edit::Transport(Command::Pause));
        }
        let ids = ["b".to_owned(), "c".to_owned()];
        drain(&mut worker, &mut events, &ids).await;
        let start = Instant::now();
        let from = worker.status.position;
        for _ in 0..taps {
            worker.set_field("b", "pressed", true.into());
            worker.release_button("b", "pressed");
        }
        for (stamp, _) in &mut worker.pending {
            stamp.at = start;
        }
        while !worker.pending.is_empty() || worker.state != State::Idle {
            worker.dispatch_controls();
            worker.receive(next(&mut events).await).unwrap();
        }
        let took = start.elapsed();
        if paused {
            assert_eq!(worker.status.position, from);
            worker.queue(Edit::Transport(Command::Step));
        }
        drain(&mut worker, &mut events, &ids).await;
        let time = worker.status.position - from;
        let limit = if paused {
            0.
        } else {
            start.elapsed().as_secs_f64()
        };
        assert!(
            time <= limit + 1.001 / f64::from(hz),
            "{time} s in {limit} s"
        );
        assert_eq!(worker.previews.displays["b"].output["on"], false);
        (worker, took)
    }

    #[tokio::test]
    async fn taps_within_one_tick_all_reach_the_graph() {
        let count = |worker: &Worker| worker.previews.displays["c"].output["n"].as_u64();
        for hz in [20, 100, 120, 1000] {
            let (worker, _) = tapped(hz, false, 6).await;
            assert_eq!(count(&worker), Some(6), "{hz} Hz");
        }
        assert_eq!(count(&tapped(100, true, 6).await.0), Some(0));
        assert!(tapped(1, false, 20).await.1 < Duration::from_secs(1));
    }

    #[tokio::test]
    async fn a_second_press_of_space_undoes_the_first_before_it_arrives() {
        let (_folder, paths) = Paths::fixture();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        let ids = ["mix-3".to_owned()];
        drain(&mut worker, &mut events, &ids).await;
        for (presses, runs) in [(2, true), (3, false), (2, false), (1, true)] {
            for _ in 0..presses {
                worker.set_field("color-1", "color", serde_json::json!([0, presses, 0]));
                worker.play_or_pause();
            }
            assert_eq!(worker.will_run(), runs);
            drain(&mut worker, &mut events, &ids).await;
            assert_eq!(worker.status.running, runs);
            assert_eq!(worker.will_run(), runs);
        }
        worker.play_or_pause();
        worker.play_or_pause();
        drain(&mut worker, &mut events, &ids).await;
        assert!(worker.status.running);
    }

    #[tokio::test]
    async fn ticks_progress_without_preview_requests_and_send_one_wake() {
        let (folder, paths) = Paths::fixture();
        std::fs::write(
            folder.path().join("library/timers.js"),
            r#"
          export default {
            name:"Timers", stateful:true, outputs:{ticks:number()},
            execute({previous}) {
              return {ticks:(previous?.outputs.ticks ?? 0) + 1};
            },
            display:[ui.vector(ui.output("ticks"))]
          }
        "#,
        )
        .unwrap();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        worker.queue(Edit::Add("timers".into(), Pos::default()));
        worker.request(vec![], None);
        let mut replies = vec![next(&mut events).await, next(&mut events).await];
        replies.sort_by_key(|reply| matches!(reply, Reply::SimulationDue));
        let wake = replies.pop().unwrap();
        assert!(matches!(wake, Reply::SimulationDue));
        worker.receive(replies.pop().unwrap()).unwrap();
        assert!(
            tokio::time::timeout(Duration::from_millis(120), events.next())
                .await
                .is_err()
        );
        worker.receive(wake).unwrap();
        drain(&mut worker, &mut events, &["timers-4".into()]).await;
        assert!(
            worker.previews.displays["timers-4"].output["ticks"]
                .as_u64()
                .unwrap()
                >= 5
        );
        assert!(worker.status.active);
    }

    #[tokio::test]
    async fn a_display_that_reads_the_clock_keeps_the_time_moving() {
        async fn until(
            worker: &mut Worker,
            events: &mut asynchronous::UnboundedReceiver<Reply>,
            visible: &str,
            done: impl Fn(&Worker) -> bool,
        ) {
            let start = Instant::now();
            while !done(worker) {
                assert!(start.elapsed() < Duration::from_secs(60), "never happened");
                worker.request(vec![visible.to_owned()], None);
                let reply = next(events).await;
                worker.receive(reply).unwrap();
            }
        }
        let shown = |worker: &Worker| match &worker.previews.displays["dial-4"].widgets[0] {
            super::super::display::Widget::Text { text, .. } => text.to_string(),
            _ => unreachable!(),
        };
        let check_time = |worker: &Worker| {
            let ms = shown(worker).parse::<f64>().unwrap();
            assert!((ms - worker.status.position * 1000.).abs() < 1e-9);
        };
        let (folder, paths) = Paths::fixture();
        std::fs::write(
            folder.path().join("library/dial.js"),
            r#"export default {
              name:"Dial", inputs:{off:boolean()},
              display:({ports}) => [ui.text(ports.off.value ? "off" : String(performance.now()))],
            }"#,
        )
        .unwrap();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        for kind in ["dial", "boolean", "delay"] {
            worker.queue(Edit::Add(kind.into(), Pos::default()));
        }
        for (from, to, input) in [
            ("boolean-5", "delay-6", "value"),
            ("delay-6", "dial-4", "off"),
        ] {
            let from = WireSource::Output(port(from, "value"));
            worker.queue(Edit::Connect(from, port(to, input)));
        }
        let moved = |worker: &Worker| {
            worker.pending.is_empty() && worker.status.active && worker.status.position >= 0.15
        };
        until(&mut worker, &mut events, "mix-3", moved).await;

        let ids = ["dial-4".to_owned()];
        worker.queue(Edit::Transport(Command::Pause));
        drain(&mut worker, &mut events, &ids).await;
        check_time(&worker);
        let position = worker.status.position;
        worker.queue(Edit::Transport(Command::Step));
        drain(&mut worker, &mut events, &ids).await;
        let step = 1. / f64::from(worker.snapshot.graph.simulation_hz);
        assert!((worker.status.position - position - step).abs() < 1e-9);
        check_time(&worker);

        worker.queue(Edit::Transport(Command::Play));
        worker.set_field("boolean-5", "value", Value::Bool(true));
        let asleep = |worker: &Worker| shown(worker) == "off" && !worker.status.active;
        until(&mut worker, &mut events, &ids[0], asleep).await;
        let position = worker.status.position;
        tokio::time::sleep(Duration::from_millis(40)).await;
        drain(&mut worker, &mut events, &["mix-3".to_owned()]).await;
        assert_eq!(worker.status.position, position);

        worker.set_field("boolean-5", "value", Value::Bool(false));
        let awake = |worker: &Worker| worker.status.position >= position + 0.15;
        until(&mut worker, &mut events, &ids[0], awake).await;
        worker.queue(Edit::Transport(Command::Reset));
        worker.queue(Edit::Transport(Command::Pause));
        drain(&mut worker, &mut events, &ids).await;
        assert!(worker.status.position < position);
        check_time(&worker);
    }

    #[tokio::test]
    async fn a_card_is_busy_until_the_result_is_in_and_the_controls_go_on() {
        use std::fs;
        let (folder, paths) = Paths::fixture();
        fs::write(
            folder.path().join("library/dig.js"),
            r#"import { existsSync } from "node:fs";
            export default {
              config: { depth: 1 }, outputs: { depth: number() },
              async execute({ config }) {
                while (!existsSync("done" + config.depth));
                return { depth: config.depth };
              },
              display: ({ busy, output }) => [ui.text(busy + " " + output("depth"))],
            }"#,
        )
        .unwrap();
        fs::write(
            folder.path().join("library/echo.js"),
            r#"export default {
              config: { value: 0 }, outputs: { value: number() },
              execute: ({ config }) => ({ value: config.value }),
              display: [ui.vector(ui.output("value"))],
            }"#,
        )
        .unwrap();
        fs::write(
            folder.path().join("workspace.json"),
            r#"{"version":1,"graph":{"nodes":[{"id":"dig","kind":"dig"},{"id":"n","kind":"echo"}]}}"#,
        )
        .unwrap();
        let ids = ["dig", "n"].map(String::from);
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        for (depth, before) in [(1, "null"), (2, "1")] {
            worker.set_field("dig", "depth", serde_json::json!(depth));
            worker.set_field("n", "value", serde_json::json!(depth));
            let start = Instant::now();
            for text in [format!("true {before}"), format!("false {depth}")] {
                loop {
                    let display = &worker.previews.displays["dig"];
                    if matches!(&display.widgets[0],
                        super::super::display::Widget::Text { text: shown, .. } if **shown == text)
                    {
                        assert_eq!(display.busy, text.starts_with("true"));
                        break;
                    }
                    assert!(start.elapsed() < Duration::from_secs(60), "not {text}");
                    worker.request(ids.to_vec(), None);
                    let reply = next(&mut events).await;
                    worker.receive(reply).unwrap();
                }
                assert_eq!(worker.previews.displays["n"].output["value"], depth);
                fs::write(folder.path().join(format!("done{depth}")), "").unwrap();
            }
        }
        assert!(worker.previews.errors.is_empty());
        assert!(!worker.status.slow);
    }

    #[tokio::test]
    async fn a_blocked_display_cannot_hold_the_clock_or_controls() {
        let (folder, paths) = Paths::fixture();
        let marker = folder.path().join("drawing");
        let release = folder.path().join("release");
        std::fs::write(
            folder.path().join("library/busy.js"),
            r#"
            import {existsSync, writeFileSync} from "node:fs";
            export default {
                name:"Busy", outputs:{seconds:number()},
                execute:() => ({seconds:process.uptime()}),
                display({output}) {
                    if (output("seconds") !== null && !existsSync("release")) {
                        writeFileSync("drawing", "started");
                        while (!existsSync("release")) Bun.sleepSync(2);
                    }
                    return [ui.readout(ui.output("seconds"), { label: "Time" })];
                }
            }
        "#,
        )
        .unwrap();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        if let Some(rejection) = &worker.library["busy"].rejected {
            panic!("{}", rejection.trace);
        }
        worker.queue(Edit::Add("busy".into(), Pos::default()));
        worker.request(vec![], None);
        until_edited(&mut worker, &mut events).await;
        worker.request(vec!["busy-4".into()], None);
        tokio::time::timeout(Duration::from_secs(60), async {
            while !marker.exists() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap();
        tokio::time::sleep(Duration::from_millis(120)).await;
        worker.queue(Edit::Transport(Command::Pause));
        let reply = tokio::time::timeout(Duration::from_millis(750), async {
            loop {
                let reply = next(&mut events).await;
                if matches!(reply, Reply::Transport(_)) {
                    break reply;
                }
                assert!(!matches!(reply, Reply::Layout { .. }));
                worker.receive(reply).unwrap();
            }
        })
        .await;
        std::fs::write(release, "").unwrap();
        worker
            .receive(reply.expect("pause waited for display"))
            .unwrap();
        assert!(!worker.status.running);
        assert!(
            worker.status.position >= 0.07,
            "clock froze at {}",
            worker.status.position
        );
        drain(&mut worker, &mut events, &["busy-4".into()]).await;
        assert_eq!(
            worker.previews.displays["busy-4"].output["seconds"],
            worker.status.position
        );
    }

    #[tokio::test]
    async fn file_notifications_never_cancel_a_running_frame() {
        let (_folder, paths) = Paths::fixture();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        let ids = vec!["mix-3".into()];
        assert!(!worker.needs_layout);
        worker.request(ids, None);
        worker
            .receive(Reply::SourcesChanged(Checks::new()))
            .unwrap();
        assert!(worker.state == State::Rendering);
        worker.receive(next(&mut events).await).unwrap();
        assert_eq!(worker.previews.displays["mix-3"].output["mean"][0], 0.6);
        assert!(worker.dirty.is_some());
    }

    #[tokio::test]
    async fn changing_hover_wakes_an_idle_graph_and_tags_the_sample() {
        let (_folder, paths) = Paths::fixture();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        let wires = worker.snapshot.graph.connections.clone();
        for (source, value) in [
            (Some(wires[0].from.clone()), Some("[1, 0.35, 0.25]")),
            (Some(wires[1].from.clone()), Some("[0.2, 0.6, 1]")),
            (None, None),
        ] {
            loop {
                worker.request(vec![], source.clone());
                if worker.state == State::Idle {
                    break;
                }
                worker.receive(next(&mut events).await).unwrap();
            }
            assert_eq!(worker.previews.sample, source.zip(value.map(str::to_owned)));
        }
    }

    #[tokio::test]
    async fn custom_components_render_and_edit_a_live_node() {
        use crate::editor::{CardLayout, controls::Target};
        let ui = gemma::ui_source(
            [(
                "gain-strip.js".into(),
                include_str!("../../tests/fixtures/gain-strip.js").to_owned(),
            )]
            .into(),
        );
        let mut engine = gemma::Engine::in_project_with_ui(
            std::path::Path::new("."),
            include_str!("../prelude.js"),
            Some(Duration::from_secs(2)),
            &ui,
        )
        .unwrap();
        for (kind, source) in [
            ("gain", include_str!("../../tests/fixtures/gain.js")),
            ("pair", include_str!("../../tests/fixtures/pair.js")),
            ("face", include_str!("../../tests/fixtures/face.js")),
            ("spacing", include_str!("../../tests/fixtures/spacing.js")),
            (
                "terminals",
                include_str!("../../tests/fixtures/terminals.js"),
            ),
            ("plate", include_str!("../../tests/fixtures/plate.js")),
            ("style", include_str!("../../tests/fixtures/style.js")),
        ] {
            engine.register(kind, source).await.unwrap();
        }
        let graph = serde_json::from_value(
            serde_json::json!({"nodes":[{"id":"n","kind":"gain","config":{"gain":1.5}},
            {"id":"style","kind":"style"},{"id":"pair","kind":"pair"},
            {"id":"spacing","kind":"spacing"},{"id":"terminals","kind":"terminals"},
            {"id":"plate","kind":"plate"},{"id":"face","kind":"face"}]}),
        )
        .unwrap();
        let mut live = engine.live(&graph).unwrap();
        let ids = live.interfaces().keys().cloned().collect::<Vec<_>>();
        let frame = live.render(&ids).unwrap();
        let views = previews(frame.displays, frame.errors);
        for display in views.displays.values() {
            assert_eq!(display.error, None);
        }
        assert_eq!(views.displays["pair"].readouts["output:result"], "3");
        let face = &views.displays["face"];
        let spec = &live.interfaces()["face"];
        let card = CardLayout::new("face", spec, &face.widgets, &HashSet::new());
        let bounds = card.widgets[0].bounds;
        assert_eq!(card.ports.offset(true, 0).y, bounds.top() + gpui::px(50.));
        let meter = &views.displays["n"];
        assert_eq!(meter.readouts["output:result"], "6");
        let spec = &live.interfaces()["n"];
        let open = HashSet::from([Target::new("n", "details:gain")]);
        let card = CardLayout::new("n", spec, &meter.widgets, &open);
        let drawer = &card.widgets[1];
        let strip = &drawer.children[0];
        let top = drawer.bounds.top() + strip.bounds.top();
        let gain = spec.inputs.get_index_of("gain").unwrap();
        assert_eq!(
            card.ports.offset(true, gain).y,
            top + strip.children[0].bounds.center().y
        );
        assert_eq!(
            card.ports.offset(false, 0).y,
            top + strip.children[1].bounds.center().y
        );
        assert_eq!(strip.children[0].label_width, strip.children[1].label_width);
        assert_eq!(
            live.ui_action("n", "reset", &serde_json::json!({"shift":true}))
                .unwrap()["gain"],
            0
        );
    }

    #[tokio::test]
    async fn adding_a_missing_component_recovers_the_node_and_its_workspace() {
        use std::fs;
        let folder = tempfile::tempdir_in("target").unwrap();
        let root = folder.path();
        fs::create_dir(root.join("library")).unwrap();
        fs::write(
            root.join("library/label.js"),
            r#"
            export default {display:[ui.component("Missing")]};
        "#,
        )
        .unwrap();
        fs::write(
            root.join("workspace.json"),
            r#"{"version":1,"graph":{"nodes":[
            {"id":"n","kind":"label"}
        ]}}"#,
        )
        .unwrap();
        let (mut worker, mut events) = Worker::start_at(Paths { root: root.into() });
        worker.receive(next(&mut events).await).unwrap();
        assert!(worker.workspace_error.is_some());
        assert!(worker.library["label"].rejected.is_some());
        fs::create_dir(root.join("ui")).unwrap();
        fs::write(
            root.join("ui/missing.js"),
            r#"components.Missing = () => ui.field(gp.text("Ready"));"#,
        )
        .unwrap();
        worker.receive(next(&mut events).await).unwrap();
        drain(&mut worker, &mut events, &["n".into()]).await;
        assert!(
            worker.workspace_error.is_none(),
            "{:?}",
            worker.workspace_error
        );
        assert_eq!(worker.snapshot.graph.nodes[0].id, "n");
        assert!(worker.previews.displays["n"].error.is_none());
        assert!(!worker.config_locked("n"));
    }

    #[tokio::test]
    async fn toolkit_saves_refresh_the_picker_and_live_instances_as_a_unit() {
        use super::super::display::Widget;
        use std::fs;
        let folder = tempfile::tempdir_in("target").unwrap();
        let root = folder.path();
        fs::create_dir(root.join("library")).unwrap();
        fs::create_dir(root.join("ui")).unwrap();
        let component = root.join("ui/badge.js");
        let original = r#"components.Badge = (props, {config}) =>
            ui.field(gp.text("first " + config.count).onPress(ui.action("bump")));"#;
        fs::write(&component, original).unwrap();
        fs::write(
            root.join("library/meter.js"),
            r#"
            let executions = 0;
            export default {
                config:{count:0}, validate:{count:integer({min:0})},
                outputs:{value:number()}, execute:()=>({value:++executions}),
                actions:{
                    bump:({config})=>({count:config.count+1}),
                    invalid:()=>({count:-1}),
                },
                display:[ui.component("Badge"),ui.readout(ui.output("value"),{label:"Calls"})],
            }
        "#,
        )
        .unwrap();
        fs::write(
            root.join("workspace.json"),
            r#"{"version":1,"graph":{"nodes":[
            {"id":"n","kind":"meter","config":{"count":1}}
        ]}}"#,
        )
        .unwrap();
        let ids = ["n".to_owned()];
        let (mut worker, mut events) = Worker::start_at(Paths {
            root: root.to_owned(),
        });
        worker.receive(next(&mut events).await).unwrap();
        worker.queue(Edit::Transport(Command::Pause));
        worker.queue(Edit::Transport(Command::Step));
        drain(&mut worker, &mut events, &ids).await;
        let label = |d: &Display| {
            let Widget::Surface(s) = &d.widgets[0] else {
                panic!("expected component")
            };
            s.root.text.clone().unwrap()
        };
        assert_eq!(label(&worker.library["meter"].display), "first 0");
        assert_eq!(label(&worker.previews.displays["n"]), "first 1");
        for _ in 0..2 {
            worker.action("n", "bump", serde_json::json!({}));
        }
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(label(&worker.previews.displays["n"]), "first 3");
        let count = worker.previews.displays["n"].readouts["output:value"].clone();
        let position = worker.status.position;
        assert!(position > 0.);
        let bad_instance = original.replace("first ", "bad ").replace(
            "ui.field(",
            "config.count ? ui.field(gp.div().style({typo:true})) : ui.field(",
        );
        for (source, expected, valid) in [
            (original.replace("first ", "second "), "second", true),
            ("components.Badge = ???".to_owned(), "second", false),
            (bad_instance, "second", false),
            (original.replace("first ", "fixed "), "fixed", true),
        ] {
            fs::write(&component, source).unwrap();
            let signal = next(&mut events).await;
            assert!(matches!(signal, Reply::SourcesChanged(_)));
            worker.receive(signal).unwrap();
            drain(&mut worker, &mut events, &ids).await;
            assert_eq!(
                worker.reload_error.is_none(),
                valid,
                "{:?}",
                worker.reload_error
            );
            assert_eq!(
                label(&worker.library["meter"].display),
                format!("{expected} 0")
            );
            assert_eq!(
                label(&worker.previews.displays["n"]),
                format!("{expected} 3")
            );
            assert_eq!(worker.status.position, position);
            assert!(!worker.status.running);
            assert_eq!(
                worker.previews.displays["n"].readouts["output:value"],
                count
            );
            assert!(!worker.config_locked("n"));
        }
        worker.action(
            "n",
            NUMBER_ACTION,
            serde_json::json!({
                "binding":"count","profile":"duration","gesture":{"kind":"parse","text":"bad"}
            }),
        );
        let error = worker.receive(next(&mut events).await).unwrap_err();
        assert_eq!(error, "Enter a time, for example 250ms or 1.5s.");
        assert!(!worker.config_locked("n"));
        worker.action("n", "invalid", serde_json::json!({}));
        let error = worker.receive(next(&mut events).await).unwrap_err();
        assert!(error.contains("count"), "{error}");
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(worker.snapshot.interfaces["n"].config["count"], 3);
        assert!(!worker.config_locked("n"));
    }

    async fn reload(
        worker: &mut Worker,
        events: &mut asynchronous::UnboundedReceiver<Reply>,
        ids: &[String],
    ) {
        let signal = next(events).await;
        assert!(matches!(signal, Reply::SourcesChanged(_)));
        worker.receive(signal).unwrap();
        drain(worker, events, ids).await;
    }

    #[tokio::test]
    async fn a_saved_engine_script_replaces_the_engine_and_keeps_the_graph() {
        use std::fs;
        let (folder, paths) = Paths::fixture();
        let root = folder.path();
        let library = root.join("library");
        fs::create_dir(root.join("src")).unwrap();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        let ids = vec!["mix-3".to_owned()];
        let links = worker.snapshot.graph.connections.clone();
        drain(&mut worker, &mut events, &ids).await;
        let scripts = gemma::Scripts::embedded();
        let engine = root.join("src/simulation.js");
        for (name, text) in [
            ("bun", &scripts.bun),
            ("clock", &scripts.clock),
            ("nodes", &scripts.nodes),
            ("io", &scripts.io),
            ("background", &scripts.background),
        ] {
            fs::write(root.join(format!("src/{name}.js")), text).unwrap();
        }
        fs::write(&engine, "const broken = ;").unwrap();
        reload(&mut worker, &mut events, &ids).await;
        assert!(
            worker
                .reload_error
                .as_ref()
                .unwrap()
                .contains("simulation.js")
        );
        assert_eq!(worker.previews.displays["mix-3"].output["mean"][0], 0.6);
        let patched = scripts.simulation.replacen(
            "return class Simulation {",
            "sameValue(globalThis.patched = true, true);\n  return class Simulation {",
            1,
        );
        assert_ne!(patched, scripts.simulation);
        fs::write(&engine, patched).unwrap();
        let color = library.join("color.js");
        let source = fs::read_to_string(&color).unwrap();
        let lit = source.replace(
            "export default source({",
            "export default source({ execute: () => ({color:[globalThis.patched ? 1 : 0,1,1]}),",
        );
        fs::write(&color, lit).unwrap();
        reload(&mut worker, &mut events, &ids).await;
        assert_eq!(worker.reload_error, None);
        assert_eq!(worker.previews.displays["mix-3"].output["mean"][0], 1.);
        assert_eq!(worker.snapshot.graph.connections, links);
    }

    #[tokio::test]
    async fn disk_saves_wake_idle_cards_and_recover_from_bad_modules_and_preludes() {
        use std::fs;
        let (folder, paths) = Paths::fixture();
        let root = folder.path();
        let library = root.join("library");
        fs::create_dir(root.join("src")).unwrap();
        let prelude = root.join("src/prelude.js");
        fs::write(&prelude, include_str!("../prelude.js")).unwrap();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        let ids = vec!["mix-3".to_owned()];
        let links = worker.snapshot.graph.connections.clone();
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(worker.previews.displays["mix-3"].output["mean"][0], 0.6);
        let color = library.join("color.js");
        let source = fs::read_to_string(&color).unwrap();
        let green = source.replace(
            "export default source({",
            "export default source({ execute: () => ({color:[0,1,0]}),",
        );
        assert_ne!(green, source);
        let new = library.join("new.js");
        fs::write(&new, "export default {name:'Found'}").unwrap();
        fs::write(&color, "export default {").unwrap();
        worker.receive(next(&mut events).await).unwrap();
        worker.request(ids.clone(), None);
        assert!(worker.state == State::Reloading);
        worker.set_field("color-1", "color", serde_json::json!([0, 1, 0]));
        worker.receive(next(&mut events).await).unwrap();
        assert!(worker.pending.is_empty());
        drain(&mut worker, &mut events, &ids).await;
        assert!(worker.reload_error.is_none());
        assert!(
            worker.library["color"]
                .rejected
                .as_ref()
                .unwrap()
                .trace
                .contains("color.js")
        );
        assert!(worker.library.values().any(|t| t.metadata.name == "Found"));
        assert!(worker.config_locked("color-1"));
        assert!(!worker.config_locked("mix-3"));
        worker.set_field("color-1", "color", serde_json::json!([0, 1, 0]));
        assert!(worker.pending.is_empty());
        assert_eq!(worker.snapshot.interfaces["color-1"].config["color"][0], 1);
        assert_eq!(worker.previews.displays["mix-3"].output["mean"][0], 0.6);
        fs::write(library.join("invalid.js"), [0xff, 0xfe]).unwrap();
        fs::create_dir(library.join("mixer")).unwrap();
        fs::write(library.join("mixer/repeat.js"), "export default {}").unwrap();
        fs::write(root.join("temp"), &green).unwrap();
        fs::rename(root.join("temp"), &color).unwrap();
        reload(&mut worker, &mut events, &ids).await;
        assert!(worker.reload_error.is_none());
        assert_eq!(worker.previews.displays["mix-3"].output["mean"][1], 1.);
        assert!(!worker.config_locked("color-1"));
        assert!(worker.library["repeat"].rejected.is_none());
        assert!(worker.library.values().any(|t| {
            t.rejected
                .as_ref()
                .is_some_and(|e| e.trace.contains("invalid.js"))
        }));
        assert_eq!(worker.snapshot.graph.connections, links);
        let key = worker
            .library
            .iter()
            .find(|(_, t)| t.metadata.name == "Found")
            .unwrap()
            .0
            .clone();
        worker.queue(Edit::Add(key, Pos::default()));
        drain(&mut worker, &mut events, &ids).await;
        let added = worker.snapshot.graph.nodes.last().unwrap().id.clone();

        fs::write(&prelude, "const broken = ;").unwrap();
        reload(&mut worker, &mut events, &ids).await;
        assert!(worker.reload_error.is_some());
        assert_eq!(worker.previews.displays["mix-3"].output["mean"][1], 1.);
        fs::write(
            &prelude,
            format!(
                "{}\nconst freshColor = [0,0,1];",
                include_str!("../prelude.js")
            ),
        )
        .unwrap();
        fs::write(&color, green.replace("[0,1,0]", "freshColor")).unwrap();
        fs::write(&new, "export default {name:'Renamed'}").unwrap();
        reload(&mut worker, &mut events, &ids).await;
        assert_eq!(worker.reload_error, None);
        assert_eq!(worker.previews.displays["mix-3"].output["mean"][2], 1.);
        assert_eq!(worker.snapshot.graph.connections, links);
        let node = worker.snapshot.graph.nodes.last().unwrap();
        assert_eq!(node.id, added);
        assert_eq!(worker.library[&node.kind].metadata.name, "Renamed");
        assert_eq!(
            worker.snapshot.interfaces["color-1"].config["color"],
            serde_json::json!([1, 0.35, 0.25])
        );

        fs::remove_file(&new).unwrap();
        reload(&mut worker, &mut events, &ids).await;
        let node = worker.snapshot.graph.nodes.last().unwrap();
        assert!(!worker.library[&node.kind].listed);
        assert_eq!(node.id, added);
        fs::write(&new, "export default {name:'Restored'}").unwrap();
        reload(&mut worker, &mut events, &ids).await;
        let node = worker.snapshot.graph.nodes.last().unwrap();
        assert_eq!(worker.library[&node.kind].metadata.name, "Restored");

        worker.queue(Edit::Publish(
            Destination::New,
            "export default {name:'Inside'}".into(),
        ));
        drain(&mut worker, &mut events, &ids).await;
        let kind = worker
            .library
            .iter()
            .find(|(_, t)| t.metadata.name == "Inside")
            .unwrap()
            .0
            .clone();
        reload(&mut worker, &mut events, &ids).await;
        assert_eq!(worker.library[&kind].metadata.name, "Inside");
        assert_eq!(
            fs::read_to_string(library.join("inside.js")).unwrap(),
            "export default {name:'Inside'}"
        );
    }

    #[tokio::test]
    async fn a_broken_engine_script_on_disk_leaves_the_editor_usable() {
        let (folder, paths) = Paths::fixture();
        let src = folder.path().join("src");
        std::fs::create_dir(&src).unwrap();
        for name in ["bun", "clock", "nodes", "simulation", "io", "background"] {
            std::fs::write(src.join(format!("{name}.js")), "const broken = ;").unwrap();
        }
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        assert!(worker.reload_error.is_some());
        let ids = vec!["mix-3".to_owned()];
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(worker.previews.displays["mix-3"].output["mean"][0], 0.6);
    }

    #[tokio::test]
    async fn cancelling_a_stuck_draft_keeps_the_existing_graph_editable() {
        let (_folder, paths) = Paths::fixture();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        worker.queue(Edit::Publish(
            Destination::Kind("color".into()),
            "export default { inputs() { while (true) {} } }".into(),
        ));
        worker.request(vec![], None);
        assert!(
            tokio::time::timeout(Duration::from_millis(80), events.next())
                .await
                .is_err()
        );
        assert!(worker.cancel_submission());
        let reply = next(&mut events).await;
        assert!(worker.submission_stopped(&reply));
        worker.receive(reply).unwrap();
        assert_eq!(worker.snapshot.graph.nodes[0].kind, "color");
        worker.queue(Edit::Publish(
            Destination::New,
            "export default { name: 'Valid' }".into(),
        ));
        worker.request(vec![], None);
        worker.receive(next(&mut events).await).unwrap();
        assert!(worker.library.values().any(|t| t.metadata.name == "Valid"));
    }

    #[tokio::test]
    async fn stopping_before_a_job_starts_or_after_it_commits_never_resubmits_it() {
        async fn published(
            worker: &mut Worker,
            events: &mut asynchronous::UnboundedReceiver<Reply>,
        ) -> Reply {
            loop {
                let reply = next(events).await;
                if matches!(reply, Reply::SourcesChanged(_)) {
                    worker.receive(reply).unwrap();
                    continue;
                }
                assert!(matches!(reply, Reply::Edited { error: None, .. }));
                return reply;
            }
        }
        let (_folder, paths) = Paths::fixture();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        let add = |name| {
            Edit::Publish(
                Destination::New,
                format!("export default {{ name: '{name}' }}"),
            )
        };
        worker.queue(add("Abandoned"));
        assert!(!worker.cancel_submission());
        worker.queue(add("Finished"));
        worker.request(vec![], None);
        let reply = published(&mut worker, &mut events).await;
        assert!(worker.cancel_submission());
        assert!(!worker.submission_stopped(&reply));
        worker.receive(reply).unwrap();
        worker.queue(add("Next"));
        worker.request(vec![], None);
        let reply = published(&mut worker, &mut events).await;
        worker.receive(reply).unwrap();
        let count = |name: &str| {
            worker
                .library
                .values()
                .filter(|t| t.metadata.name == name)
                .count()
        };
        assert_eq!(count("Abandoned"), 0);
        assert_eq!(count("Finished"), 1);
        assert_eq!(count("Next"), 1);
    }

    #[tokio::test]
    async fn library_card_sizes_follow_their_widgets() {
        let (_folder, paths) = Paths::fixture();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        use crate::editor::{FACE_INSET, INSET, PORT_DIVIDER, PORT_RADIUS, side_rail};
        use gpui::px;
        for (kind, definition) in &worker.library {
            crate::editor::layout::relationships::check_library_card(kind, definition);
            let interface = &definition.interface;
            let card = crate::editor::CardLayout::new(
                kind,
                interface,
                &definition.display.widgets,
                &HashSet::new(),
            )
            .with_housing(definition.metadata.housing);
            let width = match kind.as_str() {
                "color" => Some(252.),
                "mix" | "vector" => Some(212.),
                _ => None,
            };
            if let Some(body) = width {
                assert_eq!(card.bounds.size.width, px(body + 2. * INSET), "{kind}");
            }
            assert_eq!(card.header.size.width, card.bounds.size.width);
            for (input, n) in [
                (true, interface.inputs.len() + interface.variadic.len()),
                (false, interface.outputs.len()),
            ] {
                let mut centers: Vec<gpui::Pixels> = vec![];
                for i in 0..n {
                    if card.hidden.contains(&(input, i)) {
                        continue;
                    }
                    let center = card.ports.offset(input, i);
                    let inset = if input {
                        center.x
                    } else {
                        card.bounds.right() - center.x
                    };
                    let edge = px(FACE_INSET + side_rail(definition.metadata.housing));
                    assert_eq!(inset - edge, px(PORT_DIVIDER) - inset, "{kind}");
                    assert!(px(PORT_DIVIDER) - inset > px(PORT_RADIUS), "{kind}");
                    assert!(inset > px(PORT_RADIUS), "{kind}");
                    assert!(inset + px(PORT_RADIUS) < px(INSET), "{kind}");
                    assert!(
                        center.y - px(PORT_RADIUS) >= card.header.bottom(),
                        "{kind}, {center:?}"
                    );
                    assert!(
                        center.y + px(PORT_RADIUS) < card.bounds.bottom(),
                        "{kind}, {center:?}"
                    );
                    for &y in &centers {
                        assert!(
                            (center.y - y).abs() >= px(2. * PORT_RADIUS),
                            "{kind}, overlapping sockets at {center:?} and {y:?}"
                        );
                    }
                    centers.push(center.y);
                }
            }
        }
    }

    #[tokio::test]
    async fn library_cards_use_defaults_and_stay_visible_until_the_drop_commits() {
        let (_folder, paths) = Paths::fixture();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        assert_eq!(worker.snapshot.graph.nodes.len(), 3);
        assert_eq!(worker.snapshot.interfaces.len(), 3);
        assert_eq!(worker.snapshot.graph.connections.len(), 2);
        for (kind, definition) in &worker.library {
            assert!(definition.display.error.is_none(), "{kind}");
            assert!(definition.display.active.is_empty());
            assert!(!worker.snapshot.interfaces.contains_key(kind));
        }
        let position = crate::editor::pos(-12., 134.);
        worker.queue(Edit::Add("mix".into(), position));
        assert_eq!(
            worker.pending_adds(None).collect::<Vec<_>>(),
            [("mix", position)]
        );
        worker.request(vec![], None);
        assert_eq!(
            worker.pending_adds(None).collect::<Vec<_>>(),
            [("mix", position)]
        );
        let reply = next(&mut events).await;
        let Reply::Edited {
            added: Some((id, at)),
            ..
        } = &reply
        else {
            panic!("missing new node")
        };
        assert_eq!(*at, position);
        let id = id.clone();
        worker.receive(reply).unwrap();
        assert!(worker.pending_adds(None).next().is_none());
        assert_eq!(worker.snapshot.graph.nodes.len(), 4);
        assert_eq!(
            worker.snapshot.interfaces[&id],
            worker.library["mix"].interface
        );
        let display = &worker.previews.displays[&id];
        let count = display.widgets.len();
        assert_eq!(count, 1, "Mix shows an unlit lamp until it has an input");
        assert!(display.output.is_empty(), "An unlit lamp has no color");
        worker.request(vec![id.clone()], None);
        worker.receive(next(&mut events).await).unwrap();
        assert_eq!(worker.previews.displays[&id].widgets.len(), count);
    }

    #[tokio::test]
    async fn index_drag_keeps_the_latest_position_and_the_following_click() {
        let (folder, paths) = Paths::fixture();
        std::fs::write(
            folder.path().join("workspace.json"),
            r#"{"version":1,"graph":{
            "nodes":[{"id":"s","kind":"switch","config":{"choices":[null,null,null]}}]
        }}"#,
        )
        .unwrap();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        drain(&mut worker, &mut events, &["s".to_owned()]).await;

        let press = Instant::now();
        worker.scrub_field("s", "index", 1.into(), press);
        for i in 0..=MAX_PENDING * 2 {
            worker.scrub_field("s", "index", (i % 3).into(), press);
        }
        worker.scrub_field("s", "index", 2.into(), press);
        assert_eq!(worker.pending.len(), 1);
        worker.set_field("s", "index", 0.into());
        for expected in [1, 2, 0] {
            let reply = next_from_graph(&mut worker, &mut events).await;
            worker.receive(reply).unwrap();
            assert_eq!(worker.snapshot.graph.nodes[0].config["index"], expected);
            assert!(worker.dispatch_controls());
        }
        assert!(matches!(
            next_from_graph(&mut worker, &mut events).await,
            Reply::Layout { .. }
        ));
    }

    async fn fader() -> (
        tempfile::TempDir,
        Worker,
        asynchronous::UnboundedReceiver<Reply>,
    ) {
        let folder = tempfile::tempdir_in("target").unwrap();
        let root = folder.path().to_owned();
        std::fs::create_dir(root.join("library")).unwrap();
        std::fs::write(
            root.join("library/fader.js"),
            r#"export default {
                config: { x: 0, at: [0, 0, 0] }, outputs: { x: number() },
                execute: ({ config }) => ({ x: config.x }),
                actions: { move: ({ start, dx }) => ({ x: start.x + dx }) },
                display: [ui.number("x"), ui.vector(ui.output("x"), { compact: true })],
            }"#,
        )
        .unwrap();
        std::fs::write(
            root.join("workspace.json"),
            r#"{"version":1,"graph":{"nodes":[
                {"id":"n","kind":"fader"},{"id":"m","kind":"fader"}]}}"#,
        )
        .unwrap();
        let (mut worker, mut events) = Worker::start_at(Paths { root });
        worker.receive(next(&mut events).await).unwrap();
        worker.queue(Edit::Transport(Command::Pause));
        drain(&mut worker, &mut events, &["n".into(), "m".into()]).await;
        (folder, worker, events)
    }

    fn pull(node: &str, worker: &mut Worker, dx: usize) {
        let event =
            serde_json::json!({"gesture":"drag","begin":dx == 0,"x":0,"y":0,"dx":dx,"dy":0});
        assert!(worker.action(node, "move", event));
    }

    #[tokio::test]
    async fn a_named_drag_keeps_the_press_the_latest_position_and_the_following_click() {
        let (_folder, mut worker, mut events) = fader().await;
        for (node, end) in [("n", 5), ("n", MAX_PENDING * 2), ("m", 7)] {
            for dx in 0..=end {
                pull(node, &mut worker, dx);
            }
        }
        worker.action("m", "move", serde_json::json!({"gesture":"press","dx":100}));
        worker.action("m", "move", serde_json::json!({"gesture":"press","dx":200}));
        assert_eq!(worker.pending.len(), 7);
        assert!(!worker.input_queue_full());
        for (node, x) in [
            ("n", 0),
            ("n", 5),
            ("n", 5),
            ("n", 5 + MAX_PENDING * 2),
            ("m", 0),
            ("m", 7),
            ("m", 100),
            ("m", 200),
        ] {
            let reply = next_from_graph(&mut worker, &mut events).await;
            worker.receive(reply).unwrap();
            assert_eq!(worker.snapshot.interfaces[node].config["x"], x, "{node}");
            worker.dispatch_controls();
        }
    }

    #[tokio::test]
    async fn a_dragged_number_keeps_the_latest_position_of_each_press() {
        use crate::editor::controls::{Field, FieldPart, Target};
        let (_folder, mut worker, mut events) = fader().await;
        let depth = Field {
            target: Target::new("n", "at"),
            path: String::new(),
            part: FieldPart::Component(2),
            min: None,
            max: None,
            integer: false,
            precise: false,
            inline_entry: false,
            profile: None,
            increment: None,
        };
        for end in [MAX_PENDING * 2, 7] {
            let press = Instant::now();
            for n in 1..=end {
                worker.set_number(&depth, n as f64, Some(press));
            }
        }
        worker.set_number(&depth, 8., None);
        worker.set_number(&depth, 9., None);
        assert!(!worker.input_queue_full());
        let press = Instant::now();
        worker.scrub_field("n", "x", 1.into(), press);
        worker.scrub_field("n", "x", 2.into(), press);
        for (z, x) in [
            (1., 0),
            ((MAX_PENDING * 2) as f64, 0),
            (7., 0),
            (8., 0),
            (9., 0),
            (9., 2),
        ] {
            let reply = next_from_graph(&mut worker, &mut events).await;
            worker.receive(reply).unwrap();
            let config = &worker.snapshot.graph.nodes[0].config;
            assert_eq!(config["at"][2].as_f64(), Some(z));
            assert_eq!(config.get("x").map_or(0, |x| x.as_u64().unwrap()), x);
            worker.dispatch_controls();
        }
    }

    #[tokio::test]
    async fn faces_follow_a_pointer_that_never_rests() {
        let ids = ["n".to_owned(), "m".to_owned()];
        type Move = fn(&mut Worker, usize, Instant);
        let named: Move = |worker, x, _| pull("n", worker, x);
        let scrub: Move = |worker, x, press| worker.scrub_field("n", "x", x.into(), press);
        let set: Move = |worker, x, _| worker.set_field("n", "x", x.into());
        for (move_to, slow) in [
            (named, true),
            (named, false),
            (scrub, true),
            (scrub, false),
            (set, true),
        ] {
            let (_folder, mut worker, mut events) = fader().await;
            pull("n", &mut worker, 0);
            let press = Instant::now();
            for x in 1..40 {
                move_to(&mut worker, x, press);
                worker.request_view(ids.to_vec(), None, None, true);
                loop {
                    let reply = next_from_graph(&mut worker, &mut events).await;
                    worker.receive(reply).unwrap();
                    worker.dispatch_controls();
                    if !slow || worker.state == State::Rendering {
                        break;
                    }
                }
                let shown = &worker.previews.displays["n"].output["x"];
                assert!(
                    shown.as_u64().unwrap() + 3 >= x as u64,
                    "the face still shows {shown} at {x}, slow: {slow}"
                );
            }
            drain(&mut worker, &mut events, &ids).await;
            assert_eq!(worker.previews.displays["n"].output["x"], 39);
        }
    }

    #[tokio::test]
    async fn a_setting_paints_its_node_and_those_behind_it_before_the_rest() {
        let folder = tempfile::tempdir_in("target").unwrap();
        let root = folder.path().to_owned();
        std::fs::create_dir(root.join("library")).unwrap();
        std::fs::write(
            root.join("library/gain.js"),
            r#"export default {
                config: { k: 2 }, inputs: { x: input(number(), 1) }, outputs: { x: number() },
                execute: ({ inputs, config }) => ({ x: inputs.x * config.k }),
                display: [ui.number("k"), ui.vector(ui.output("x"), { compact: true })],
            }"#,
        )
        .unwrap();
        std::fs::write(
            root.join("workspace.json"),
            r#"{"version":1,"graph":{"nodes":[
                {"id":"a","kind":"gain"},{"id":"b","kind":"gain"},
                {"id":"c","kind":"gain"},{"id":"d","kind":"gain"}],
              "groups":[{"id":"g","name":"G","members":["b"],"inputs":["in"],"outputs":["out"]}],
              "connections":[
                {"from":{"node":"a","port":"x"},"to":{"node":"g","port":"in"}},
                {"from":{"node":"g/in","port":"in"},"to":{"node":"b","port":"x"}},
                {"from":{"node":"b","port":"x"},"to":{"node":"g/out","port":"out"}},
                {"from":{"node":"g","port":"out"},"to":{"node":"c","port":"x"}}]}}"#,
        )
        .unwrap();
        let (mut worker, mut events) = Worker::start_at(Paths { root });
        worker.receive(next(&mut events).await).unwrap();
        assert_eq!(worker.workspace_error, None);
        let ids = ["a", "b", "c", "d"].map(str::to_owned);
        drain(&mut worker, &mut events, &ids).await;
        let mut faces = async |worker: &mut Worker, node: &str, k: u32| {
            worker.set_field(node, "k", k.into());
            loop {
                let reply = next(&mut events).await;
                let painted = match &reply {
                    Reply::Layout { result, .. } => {
                        let displays = &result.as_ref().unwrap().displays;
                        Some(displays.keys().cloned().collect::<Vec<_>>())
                    }
                    _ => None,
                };
                worker.receive(reply).unwrap();
                worker.dispatch_controls();
                if let Some(painted) = painted {
                    return painted;
                }
            }
        };
        assert_eq!(faces(&mut worker, "a", 3).await, ["a", "b", "c"]);
        assert_eq!(worker.previews.displays["c"].output["x"], 12);
        assert_eq!(worker.previews.displays.len(), 4);
        assert_eq!(faces(&mut worker, "c", 5).await, ["c"]);
        assert_eq!(worker.previews.displays["c"].output["x"], 30);
        worker.refresh.visible = ids.to_vec();
        worker.dragging = true;
        worker.refresh.cost = Duration::ZERO;
        assert_eq!(faces(&mut worker, "c", 4).await, ids);
        worker.refresh.cost = Duration::from_secs(600);
        assert_eq!(faces(&mut worker, "c", 3).await, ["c"]);
    }

    #[tokio::test]
    async fn an_earlier_preview_cannot_mark_the_next_drag_edit_as_saved() {
        let ids = ["n".to_owned(), "m".to_owned()];
        let (_folder, mut worker, mut events) = fader().await;
        pull("n", &mut worker, 0);
        worker.request_view(ids.to_vec(), None, None, true);
        while worker.state != State::Rendering {
            worker.receive(next(&mut events).await).unwrap();
            worker.dispatch_controls();
        }

        let preview = loop {
            let reply = next(&mut events).await;
            if matches!(reply, Reply::Layout { .. }) {
                break reply;
            }
            worker.receive(reply).unwrap();
        };
        pull("n", &mut worker, 1);
        assert!(!worker.obsolete(&preview));
        assert!(worker.pending.is_empty() && worker.unsaved());
        worker.receive(preview).unwrap();
        assert!(worker.state == State::Validating);
        assert!(worker.editing && worker.unsaved());
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(worker.snapshot.interfaces["n"].config["x"], 1);
    }

    #[tokio::test]
    async fn a_late_face_of_a_drag_cannot_bring_back_a_deleted_node() {
        let ids = ["n".to_owned(), "m".to_owned()];
        let (_folder, mut worker, mut events) = fader().await;
        pull("n", &mut worker, 0);
        worker.request_view(ids.to_vec(), None, None, true);
        while worker.state != State::Rendering {
            worker.receive(next(&mut events).await).unwrap();
            worker.dispatch_controls();
        }
        pull("n", &mut worker, 1);
        worker.queue(Edit::Delete(HashSet::from(["m".to_owned()])));
        let mut late = None;
        while worker.snapshot.interfaces.contains_key("m") {
            let reply = next(&mut events).await;
            if matches!(reply, Reply::Layout { .. }) {
                late = Some(reply);
            } else {
                worker.receive(reply).unwrap();
                worker.request(vec![], None);
            }
        }
        let late = match late {
            Some(reply) => reply,
            None => next(&mut events).await,
        };
        assert!(worker.obsolete(&late));
        worker.receive(late).unwrap();
        assert!(!worker.previews.displays.contains_key("m"));
        drain(&mut worker, &mut events, &ids[..1]).await;
        assert_eq!(worker.previews.displays["n"].output["x"], 1);
    }

    #[tokio::test]
    async fn typed_width_supersedes_a_burst_of_pointer_motion_before_the_graph_replies() {
        use crate::editor::{
            controls::{Field, FieldPart},
            display::{Control, Widget},
        };
        use serde_json::json;

        fn width(worker: &Worker) -> &Control {
            let Widget::Integer(control) = worker.previews.displays["n"]
                .widgets
                .last()
                .unwrap()
                .content()
            else {
                panic!("expected the output width field")
            };
            assert_eq!(control.binding, "width");
            control
        }

        let (folder, paths) = Paths::fixture();
        std::fs::write(folder.path().join("workspace.json"), r#"{"version":1,"graph":{
          "nodes":[{"id":"b","kind":"boolean"},{"id":"n","kind":"changed","config":{"width":9007199254740991}}],
          "connections":[{"from":{"node":"b","port":"value"},"to":{"node":"n","port":"value"}}]
        }}"#).unwrap();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        let ids = ["b".to_owned(), "n".to_owned()];
        drain(&mut worker, &mut events, &ids).await;
        let field = Field::new("n", width(&worker), true, FieldPart::Scalar);
        let initial = 9_007_199_254_740_991_i64;
        assert_eq!(width(&worker).unit, "d");
        worker.start_scrub();
        for pixels in 1..=MAX_PENDING * 2 {
            worker.edit_number(
                &field,
                json!({
                    "kind":"scrub", "initial":initial, "pixels":pixels, "fine":false
                }),
            );
        }
        worker.edit_number(
            &field,
            json!({
                "kind":"scrub", "initial":initial, "pixels":-10000, "fine":false
            }),
        );
        assert_eq!(worker.pending.len(), 1);
        assert!(!worker.input_queue_full());
        for text in ["1", "1ms"] {
            worker.start_scrub();
            worker.edit_number(
                &field,
                json!({"kind":"parse","initial":initial,"text":text}),
            );
        }

        let mut ack = None;
        while worker.scrub_readout(&field).is_none() {
            let event = next(&mut events).await;
            if matches!(event, Reply::Edited { .. }) {
                ack = Some(event);
            } else {
                worker.receive(event).unwrap();
            }
        }
        let reading = worker.scrub_readout(&field).unwrap();
        assert_eq!((reading.text.as_str(), reading.unit.as_str()), ("1", "ms"));
        assert_eq!(worker.snapshot.interfaces["n"].config["width"], initial);
        for expected in [initial, 1, 86_400_000, 1] {
            worker.dispatch_controls();
            let reply = match ack.take() {
                Some(event) => event,
                None => next(&mut events).await,
            };
            worker.receive(reply).unwrap();
            assert_eq!(worker.snapshot.interfaces["n"].config["width"], expected);
        }
        drain(&mut worker, &mut events, &ids).await;
        assert!(worker.scrub_readout(&field).is_none());
        assert_eq!(width(&worker).formatted.as_deref(), Some("1"));
        assert_eq!(width(&worker).unit, "ms");
        assert!(worker.status.running && worker.status.fault.is_none());
    }

    #[tokio::test]
    async fn a_timed_out_validation_cannot_discard_a_newer_typed_reading() {
        use crate::editor::{
            controls::{Field, FieldPart},
            display::Widget,
        };
        use serde_json::json;
        use std::fs;

        let folder = tempfile::tempdir_in("target").unwrap();
        let root = folder.path().canonicalize().unwrap();
        fs::create_dir(root.join("library")).unwrap();
        fs::write(
            root.join("library/timer.js"),
            r#"export default {
            config:{ms:100}, validate:{ms:n=>{ while (n > 1e12) {} return true; }},
            display:[ui.integer("ms",{profile:"duration",min:1})]
        }"#,
        )
        .unwrap();
        fs::write(
            root.join("workspace.json"),
            r#"{"version":1,"graph":{"nodes":[{"id":"n","kind":"timer"}]}}"#,
        )
        .unwrap();
        let (mut worker, mut events) = Worker::start_at(Paths { root });
        worker.receive(next(&mut events).await).unwrap();
        let ids = ["n".to_owned()];
        drain(&mut worker, &mut events, &ids).await;
        let Widget::Integer(control) = &worker.previews.displays["n"].widgets[0] else {
            panic!("expected a duration")
        };
        let field = Field::new("n", control, true, FieldPart::Scalar);
        for text in ["10000000000000", "1ms"] {
            worker.start_scrub();
            worker.edit_number(&field, json!({"kind":"parse","initial":100,"text":text}));
        }
        while worker.scrub_readout(&field).is_none() {
            worker.receive(next(&mut events).await).unwrap();
        }
        assert_eq!(worker.scrub_readout(&field).unwrap().value, 1.);
        let error = worker.receive(next(&mut events).await).unwrap_err();
        assert!(error.contains("timed out"), "{error}");
        assert_eq!(worker.scrub_readout(&field).unwrap().value, 1.);
        drain(&mut worker, &mut events, &ids).await;
        assert!(worker.scrub_readout(&field).is_none());
        assert_eq!(worker.snapshot.interfaces["n"].config["ms"], 1);
        assert!(!worker.config_locked("n"));
    }

    #[tokio::test]
    async fn scrub_feedback_skips_superseded_positions_but_commits_every_edit_in_order() {
        use crate::editor::{
            controls::{Field, FieldPart},
            display::Widget,
        };
        use serde_json::json;
        use std::fs;

        let folder = tempfile::tempdir_in("target").unwrap();
        let root = folder.path();
        fs::create_dir(root.join("library")).unwrap();
        fs::write(
            root.join("library/meter.js"),
            r#"export default {
          config:{ms:999},validate:{ms: n=>n<=1100},
          display:[ui.integer("ms",{profile:"duration",min:1})]
        }"#,
        )
        .unwrap();
        fs::write(
            root.join("workspace.json"),
            r#"{"version":1,"graph":{"nodes":[{"id":"n","kind":"meter","config":{"ms":999}}]}}"#,
        )
        .unwrap();
        let ids = ["n".to_owned()];
        let (mut worker, mut events) = Worker::start_at(Paths {
            root: root.to_owned(),
        });
        worker.receive(next(&mut events).await).unwrap();
        worker.queue(Edit::Transport(Command::Pause));
        drain(&mut worker, &mut events, &ids).await;
        let original = worker.previews.displays["n"].clone();
        let Widget::Integer(control) = &original.widgets[0] else {
            panic!("expected a number")
        };
        let field = Field::new("n", control, true, FieldPart::Scalar);
        let drag = |pixels| json!({"kind":"scrub","initial":999,"pixels":pixels,"fine":false});
        for dx in [4, 10, 20] {
            worker.start_scrub();
            worker.edit_number(&field, drag(dx));
        }
        let mut ack = None;
        for text in ["1.019", "1.099"] {
            loop {
                let event = next(&mut events).await;
                match event {
                    Reply::Edited { .. } => ack = Some(event),
                    Reply::Scrub(..) => {
                        worker.receive(event).unwrap();
                        break;
                    }
                    _ => worker.receive(event).unwrap(),
                }
            }
            let readout = worker.scrub_readout(&field).unwrap();
            assert_eq!(readout.text, text);
            assert_eq!(readout.unit, "s");
            assert!(worker.state == State::Validating);
            assert_eq!(worker.snapshot.interfaces["n"].config["ms"], 999);
            assert_eq!(worker.snapshot.graph.nodes[0].config["ms"], 999);
        }
        for expected in [1019, 1049, 1099] {
            worker.dispatch_controls();
            let reply = if let Some(reply) = ack.take() {
                reply
            } else {
                next_from_graph(&mut worker, &mut events).await
            };
            worker.receive(reply).unwrap();
            assert_eq!(worker.snapshot.interfaces["n"].config["ms"], expected);
            assert_eq!(worker.scrub_readout(&field).unwrap().text, "1.099");
        }
        drain(&mut worker, &mut events, &ids).await;
        assert!(worker.scrub_readout(&field).is_none());
        let confirmed = &worker.previews.displays["n"];
        assert!(original.same_layout(confirmed));
        let Widget::Integer(c) = &confirmed.widgets[0] else {
            panic!("expected a number")
        };
        assert_eq!(c.formatted.as_deref(), Some("1.099"));
        assert_eq!(c.unit, "s");

        worker.edit_number(&field, drag(40));
        let first = next_from_graph(&mut worker, &mut events).await;
        let second = next_from_graph(&mut worker, &mut events).await;
        let (rejected, late) = if matches!(first, Reply::Scrub(..)) {
            (second, first)
        } else {
            (first, second)
        };
        assert!(worker.receive(rejected).is_err());
        worker.receive(late).unwrap();
        assert!(worker.scrub_readout(&field).is_none());
        assert!(!worker.config_locked("n"));
        assert_eq!(worker.snapshot.interfaces["n"].config["ms"], 1099);
    }

    #[tokio::test]
    async fn a_pull_shows_its_way_and_sends_only_the_newest_move() {
        use serde_json::json;
        use std::fs;
        let folder = tempfile::tempdir_in("target").unwrap();
        let root = folder.path();
        fs::create_dir(root.join("library")).unwrap();
        fs::write(
            root.join("library/rail.js"),
            r#"export default {
          config:{at:0,from:0,runs:0},
          actions:{
            pull:({config,start,from,dx})=>({at:start.at+dx,from:from.x,runs:config.runs+1}),
          },
          display:({config})=>[ui.field(gp.text("at " + config.at).onDrag(ui.action("pull")))],
        }"#,
        )
        .unwrap();
        fs::write(
            root.join("workspace.json"),
            r#"{"version":1,"graph":{"nodes":[{"id":"n","kind":"rail"}]}}"#,
        )
        .unwrap();
        let ids = vec!["n".to_owned()];
        let (mut worker, mut events) = Worker::start_at(Paths {
            root: root.to_owned(),
        });
        worker.receive(next(&mut events).await).unwrap();
        worker.queue(Edit::Transport(Command::Pause));
        drain(&mut worker, &mut events, &ids).await;
        let event = |x: f64, begin: bool| json!({"gesture":"drag","begin":begin,"shift":false,"x":x,"y":0.5,"dx":x,"dy":0});
        let config = |worker: &Worker| worker.snapshot.interfaces["n"].config.clone();

        worker.action("n", "pull", event(0.25, true));
        assert!(worker.state == State::Validating);
        for step in 1..=50 {
            worker.action("n", "pull", event(0.25 + f64::from(step) / 100., false));
        }
        assert_eq!(worker.pending.len(), 1);
        worker.action("n", "pull", event(0.5, true));
        worker.action("n", "pull", event(0.625, false));
        worker.action("n", "pull", event(0.75, false));
        assert_eq!(worker.pending.len(), 3);

        worker.request_view(ids.clone(), None, None, true);
        worker.receive(next(&mut events).await).unwrap();
        worker.request(ids.clone(), None);
        assert!(worker.state == State::Rendering);
        worker.action("n", "pull", event(0.875, false));
        assert_eq!(worker.pending.len(), 3);
        let drawn = next(&mut events).await;
        assert!(matches!(drawn, Reply::Layout { .. }));
        assert!(!worker.obsolete(&drawn));
        worker.receive(drawn).unwrap();

        drain(&mut worker, &mut events, &ids).await;
        let config = config(&worker);
        assert_eq!(config["runs"], 4);
        assert_eq!(config["from"], 0.5);
        assert_eq!(config["at"], 0.875);
    }

    #[tokio::test]
    async fn newer_clicks_survive_late_frames_and_validation_replies() {
        let (_folder, paths) = Paths::fixture();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        let ids = vec!["color-1".into(), "mix-3".into()];
        assert!(!worker.needs_layout);
        worker.request(ids.clone(), None);
        let stale = next(&mut events).await;
        assert!(matches!(stale, Reply::Frame(_)));
        let previous = worker.previews.displays["mix-3"].output.clone();
        worker.set_field("color-1", "color", serde_json::json!([0.95, 0.35, 0.25]));
        worker.receive(stale).unwrap();
        assert_eq!(worker.previews.displays["mix-3"].output, previous);

        worker.request(ids.clone(), None);
        let validation = next(&mut events).await;
        for red in [0.9, 0.85, 0.8] {
            worker.set_field("color-1", "color", serde_json::json!([red, 0.35, 0.25]));
        }
        assert_eq!(
            worker.snapshot.interfaces["color-1"].config["color"][0],
            0.8
        );
        worker.receive(validation).unwrap();
        assert_eq!(
            worker.snapshot.interfaces["color-1"].config["color"][0],
            0.8
        );

        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(
            worker.snapshot.interfaces["color-1"].config["color"][0],
            0.8
        );
        assert_eq!(worker.previews.displays["mix-3"].output["mean"][0], 0.5);
        worker.request(ids, None);
        assert!(worker.state == State::Idle);
    }

    #[tokio::test]
    async fn wheel_updates_publish_one_complete_color() {
        use super::super::display::Widget;
        let (_folder, paths) = Paths::fixture();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        let ids = vec!["color-1".into(), "mix-3".into()];
        drain(&mut worker, &mut events, &ids).await;
        let sample = |worker: &Worker| {
            let color = worker.previews.displays["color-1"]
                .color_input("color", &worker.snapshot.interfaces["color-1"].config);
            assert_eq!(*color, worker.previews.displays["mix-3"].input["in0"]);
            color.clone()
        };
        let initial = sample(&worker);
        let first = serde_json::json!([0.4, 0.2, 0.5]);
        let last = serde_json::json!([0.8, 0.4, 0.0]);
        worker.set_field("color-1", "color", first.clone());
        worker.request_view(ids.clone(), None, None, true);
        worker.set_field("color-1", "color", last.clone());
        assert_eq!(sample(&worker), initial);
        loop {
            worker.request(ids.clone(), None);
            let reply = next(&mut events).await;
            let drawn = matches!(reply, Reply::Layout { .. });
            worker.receive(reply).unwrap();
            if drawn {
                break;
            }
        }
        assert_eq!(sample(&worker), first);
        assert_eq!(worker.snapshot.interfaces["color-1"].config["color"], last);
        assert_eq!(worker.previews.displays["mix-3"].output["mean"][2], 0.75);
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(sample(&worker), serde_json::json!([0.8, 0.4, 0]));
        assert!(matches!(
            &worker.previews.displays["color-1"].widgets[..],
            [Widget::Ports { .. }, Widget::Row { .. }]
        ));
        assert_eq!(worker.library["mix"].metadata.name, "Mix");
        assert_eq!(
            worker.snapshot.interfaces["color-1"].config["color"],
            serde_json::json!([0.8, 0.4, 0])
        );
        assert_eq!(
            worker.previews.displays["mix-3"].output["mean"],
            serde_json::json!([0.5, 0.5, 0.5])
        );
    }

    #[tokio::test]
    async fn mix_declares_its_preview_only_while_it_has_inputs() {
        use super::super::display::Widget;
        let mut doc = Document::demo().await.unwrap();
        let id = doc.add("mix").unwrap();
        let preview = |doc: &mut Document| {
            let frame = doc.live.render(std::slice::from_ref(&id)).unwrap();
            let mut result = previews(frame.displays, frame.errors);
            let display = result.displays.remove(&id).unwrap();
            assert!(display.error.is_none());
            display
        };
        let bare = |display: Arc<Display>| {
            matches!(display.widgets.as_slice(), [Widget::Surface(_)]) && display.output.is_empty()
        };
        assert!(bare(preview(&mut doc)));
        doc.open_input(port(&id, "in")).unwrap();
        let pinned = preview(&mut doc);
        assert!(matches!(pinned.widgets[0], Widget::Ports { .. }));
        assert!(pinned.output["mean"].is_null());
        doc.connect(port("color-1", "color"), port(&id, "in0"))
            .unwrap();
        assert_eq!(
            preview(&mut doc).output["mean"],
            serde_json::json!([1, 0.35, 0.25])
        );
        doc.disconnect(&port(&id, "in0"), true).unwrap();
        assert!(preview(&mut doc).output["mean"].is_null());
        doc.remove_input(&port(&id, "in0")).unwrap();
        assert!(bare(preview(&mut doc)));
    }

    #[tokio::test]
    async fn mix_shows_the_live_rgb_result_and_only_wired_weights() {
        use super::super::display::Widget;
        let mut doc = Document::demo().await.unwrap();
        let frame = doc.live.render(&["mix-3".into()]).unwrap();
        let result = previews(frame.displays, frame.errors);
        let display = &result.displays["mix-3"];
        let [
            Widget::Ports { output, widget, .. },
            Widget::Details {
                components: true, ..
            },
            Widget::Details {
                components: true, ..
            },
        ] = display.widgets.as_slice()
        else {
            panic!("expected a lamp, RGB channels and expandable weights below the variable inputs")
        };
        let group = &doc.live.interfaces()["mix-3"].variadic["in"];
        assert_eq!(group.members, ["in0", "in1"]);
        assert_eq!(group.weights.as_deref(), Some("weights"));
        assert_eq!(output.as_deref(), Some("mean"));
        let Widget::Color {
            source,
            hide_hex: true,
            ..
        } = widget.as_ref()
        else {
            panic!("expected an unlabeled color lamp")
        };
        let config = &doc.live.interfaces()["mix-3"].config;
        assert_eq!(
            source.read(display, config),
            &serde_json::json!([0.6, 0.475, 0.625])
        );
    }

    #[tokio::test]
    async fn a_refused_setting_says_why_and_leaves_the_card_usable() {
        let (_folder, paths) = Paths::fixture();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        let share = |share: f64| serde_json::json!({"in0": share});
        let press = Instant::now();
        worker.scrub_field("mix-3", "weights", share(-1.), press);
        let refused = next_from_graph(&mut worker, &mut events).await;
        worker.scrub_field("mix-3", "weights", share(0.2), press);
        let error = worker.receive(refused).unwrap_err();
        assert!(error.contains("non-negative weights"), "{error}");
        assert!(!worker.config_locked("mix-3"));
        for _ in 0..2 {
            assert_eq!(
                worker.snapshot.interfaces["mix-3"].config["weights"],
                share(0.2)
            );
            drain(&mut worker, &mut events, &["mix-3".into()]).await;
        }
    }

    #[tokio::test]
    async fn invalid_setting_rolls_back_and_other_edits_still_apply() {
        let (_folder, paths) = Paths::fixture();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        worker.set_field("mix-3", "weights", serde_json::json!({"in0":-1}));
        worker.request(vec![], None);
        worker.set_field("color-1", "color", serde_json::json!([0.95, 0.35, 0.25]));
        let error = worker.receive(next(&mut events).await).unwrap_err();
        assert!(error.contains("non-negative weights"), "{error}");
        assert_eq!(
            worker.snapshot.interfaces["mix-3"].config["weights"],
            serde_json::json!({})
        );
        assert_eq!(
            worker.snapshot.interfaces["color-1"].config["color"][0],
            0.95
        );
        worker.request(vec![], None);
        worker.receive(next(&mut events).await).unwrap();
        assert_eq!(
            worker.snapshot.interfaces["color-1"].config["color"][0],
            0.95
        );
        assert_eq!(worker.snapshot.graph.connections.len(), 2);
    }

    #[tokio::test]
    async fn layout_keeps_the_last_frame_until_the_removed_output_is_cleared() {
        let (_folder, paths) = Paths::fixture();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        let ids = vec!["mix-3".into()];
        drain(&mut worker, &mut events, &ids).await;
        let old = worker.previews.displays["mix-3"].output["mean"].clone();
        assert!(old.is_array());
        assert_eq!(
            worker.previews.displays["mix-3"].active,
            HashSet::from(["in0".to_owned(), "in1".to_owned()])
        );
        worker.queue(Edit::Delete(HashSet::from([
            "color-1".into(),
            "color-2".into(),
        ])));
        for _ in 0..2 {
            worker.request(ids.clone(), None);
            worker.receive(next(&mut events).await).unwrap();
            assert_eq!(worker.previews.displays["mix-3"].output["mean"], old);
        }
        worker.request(ids, None);
        worker.receive(next(&mut events).await).unwrap();
        assert!(worker.previews.displays["mix-3"].output.is_empty());
        assert!(worker.previews.displays["mix-3"].active.is_empty());
    }

    #[tokio::test]
    async fn trig_graphs_show_the_correct_quarter_turns_and_break_at_poles() {
        use super::super::display::Widget;
        let mut doc = Document::demo().await.unwrap();
        let (zero, one, minus) = (Some(45.), Some(26.875), Some(63.125));
        for (name, heights) in [
            ("sin", [zero, one, zero, minus, zero]),
            ("cos", [one, zero, minus, zero, one]),
            ("tan", [zero, None, zero, None, zero]),
            ("cot", [None, zero, None, zero, None]),
            ("sec", [one, None, minus, None, one]),
            ("csc", [None, one, None, minus, None]),
        ] {
            let id = doc.add("trig").unwrap();
            for unit in ["Radians", "Degrees"] {
                doc.set(
                    &id,
                    Values::from([
                        ("function".into(), name.into()),
                        ("unit".into(), unit.into()),
                    ]),
                )
                .unwrap();
                doc.live.advance_to(Duration::ZERO, 1).unwrap();
                let frame = doc.live.present(std::slice::from_ref(&id), None).unwrap();
                let preview = previews(frame.displays, frame.errors);
                assert!(preview.errors.is_empty(), "{:?}", preview.errors);
                let display = &preview.displays[&id];
                let Widget::Ports { widget, .. } = &display.widgets[0] else {
                    panic!()
                };
                let Widget::Surface(scope) = widget.as_ref() else {
                    panic!("expected a chart recorder")
                };
                use super::super::surface::Command;
                use svgtypes::SimplePathSegment::{LineTo, MoveTo};
                let mut trace = Vec::new();
                scope.root.visit(&mut |part| {
                    for mark in part.canvas.iter().flat_map(|drawing| &drawing.commands) {
                        if let Command::Path {
                            d,
                            stroke: Some(_),
                            fill: None,
                            stroke_width,
                            ..
                        } = &**mark
                            && (*stroke_width - 2.4).abs() < 0.001
                        {
                            trace = d.clone();
                        }
                    }
                });
                for (x, expected) in [91.4, 118.2, 145., 171.8, 198.6].into_iter().zip(heights) {
                    let mut intersections = Vec::new();
                    let mut previous = None;
                    for segment in &trace {
                        match *segment {
                            MoveTo { x, y } => previous = Some((x, y)),
                            LineTo { x: end, y: height } => {
                                let (start, y) = previous.unwrap();
                                if (start..=end).contains(&x) {
                                    intersections
                                        .push(y + (height - y) * (x - start) / (end - start));
                                }
                                previous = Some((end, height));
                            }
                            _ => panic!("unexpected curve segment"),
                        }
                    }
                    assert_eq!(
                        intersections.is_empty(),
                        expected.is_none(),
                        "{name} {unit} at {x}"
                    );
                    if let Some(y) = expected {
                        assert!(
                            intersections.iter().all(|i| (i - y).abs() <= 0.5),
                            "{name} {unit} at {x}: {intersections:?}"
                        );
                    }
                }
            }
        }
    }

    #[tokio::test]
    async fn node_button_colors_survive_display_and_reject_invalid_values_locally() {
        use super::super::{display::Widget, surface::Press};
        use gpui::Styled;
        let mut engine =
            gemma::Engine::for_editor(include_str!("../prelude.js"), super::super::catalog::BUDGET)
                .unwrap();
        engine
            .register(
                "buttons",
                r##"
            export default {
                config: { clicks: 0, tint: "#fDb675" },
                display: ({ config: { tint } }) => [
                    ui.button("clicks", { color: "primary" }),
                    ui.button("clicks", { color: "secondary" }),
                    ui.button("clicks", { color: tint }),
                    ui.button("clicks"),
                ],
            }
        "##,
            )
            .await
            .unwrap();
        let graph = serde_json::from_value(serde_json::json!({"nodes":[
            {"id":"valid","kind":"buttons"},
            {"id":"invalid","kind":"buttons","config":{"tint":"#12zz34"}}
        ]}))
        .unwrap();
        let mut live = engine.live(&graph).unwrap();
        let frame = live.render(&["valid".into(), "invalid".into()]).unwrap();
        let result = previews(frame.displays, frame.errors);
        assert!(
            result.displays["invalid"]
                .error
                .as_ref()
                .unwrap()
                .contains("button color")
        );
        let buttons = &result.displays["valid"].widgets;
        assert_eq!(buttons.len(), 4);
        for (w, expected) in buttons.iter().zip([0x75baff, 0x2d333e, 0xfdb675, 0x75baff]) {
            let Widget::Surface(s) = w else {
                panic!("expected a button surface")
            };
            let child = &s.root.children[0];
            assert!(matches!(&child.press,Some(Press::Increment{binding}) if binding=="clicks"));
            assert_eq!(
                child.style.0.background,
                gpui::StyleRefinement::default()
                    .bg(gpui::rgb(expected))
                    .background
            );
        }
    }

    #[tokio::test]
    async fn toolkit_decodes_into_native_controls_and_reads_bound_values() {
        use super::super::display::Widget;
        let mut engine =
            gemma::Engine::for_editor(include_str!("../prelude.js"), super::super::catalog::BUDGET)
                .unwrap();
        engine
            .register(
                "composite",
                r#"
          export default {
            config: { flag:true, mode:"a", axis:[1,0], rgb:[1,0,0], gain:1, count:3 },
            inputs: () => ({ signal:vector() }), outputs: () => ({ v:vector() }),
            display() {
              return [
                ui.row([ui.toggle("flag"),ui.select("mode",{options:["a","b"]})]),
                ui.details([ui.colorEditor("rgb"),ui.vectorEditor("axis"),
                  ui.directionEditor("axis"),ui.number("gain"),ui.integer("count"),
                  ui.slider("gain",{min:0,max:2})]),
                ui.direction(ui.bind("axis")),ui.color(ui.bind("rgb")),
                ui.vector(ui.output("v")),ui.plot(ui.input("signal")),ui.text("test"),
                ui.labelValue("Count", 0)
              ];
            },
            execute() { return { v:[3,4] }; }
          }"#,
            )
            .await
            .unwrap();
        let graph =
            serde_json::from_value(serde_json::json!({"nodes":[{"id":"n","kind":"composite"}]}))
                .unwrap();
        let mut live = engine.live(&graph).unwrap();
        let frame = live.render(&["n".into()]).unwrap();
        let result = previews(frame.displays, frame.errors);
        assert!(result.errors.is_empty(), "{:?}", result.errors);
        let d = &result.displays["n"];
        let config = &live.interfaces()["n"].config;
        assert!(d.error.is_none(), "{:?}", d.error);
        assert!(matches!(&d.widgets[0], Widget::Row {children,..} if children.len()==2));
        assert!(matches!(&d.widgets[1], Widget::Details {children,..} if children.len()==6));
        let Widget::Surface(dial) = &d.widgets[2] else {
            panic!("expected direction dial")
        };
        use svgtypes::SimplePathSegment::{ClosePath, CurveTo, LineTo, MoveTo};
        let marks = &dial.root.canvas.as_ref().unwrap().commands;
        assert!(marks.iter().any(|mark| matches!(&**mark,
        super::super::surface::Command::Path { d, .. } if matches!(d.as_slice(),
            [MoveTo { x, y }, LineTo { x: a, y: top }, .., CurveTo { x: b, y: bottom, .. }, ClosePath]
            if *x > 75. && *x < 99. && (*y - 58.).abs() < 0.01 && (a - b).abs() < 0.01
                && *a < *x && (top + bottom - 116.).abs() < 0.01 && *top < *bottom
        ))));
        let Widget::Ports { output, widget, .. } = &d.widgets[4] else {
            panic!("unique output preview should be anchored")
        };
        assert_eq!(output.as_deref(), Some("v"));
        let Widget::Vector { source, .. } = widget.as_ref() else {
            panic!()
        };
        assert_eq!(source.read(d, config), &serde_json::json!([3, 4]));
        assert!(
            matches!(&d.widgets[7], Widget::LabelValue { label, value, formatted }
            if label == "Count" && value == "0" && formatted.as_deref() == Some("0.000"))
        );
    }

    #[tokio::test]
    async fn manifest_renames_rewire_the_open_graph_and_old_workspaces() {
        use std::fs;
        let dir = tempfile::tempdir_in("target").unwrap();
        let paths = Paths {
            root: dir.path().canonicalize().unwrap(),
        };
        let library = paths.root.join("libraries/test");
        fs::create_dir_all(&library).unwrap();
        fs::write(
            paths.root.join("package.json"),
            r#"{"workspaces":["libraries/*"],"dependencies":{"test":"workspace:*"}}"#,
        )
        .unwrap();
        let manifest = library.join("package.json");
        fs::write(
            &manifest,
            r#"{"name":"test","gemma":{"nodes":{"old":"old.js"}}}"#,
        )
        .unwrap();
        fs::write(
            library.join("old.js"),
            r#"export default {
            inputs:{start:input(number(),0)}, outputs:{value:number()},
            execute:({inputs})=>({value:inputs.start}),
            display:[ui.readout(ui.output("value"),{label:"Result"})]
        }"#,
        )
        .unwrap();
        fs::write(
            library.join("new.js"),
            r#"export default {
            inputs:{time:input(number(),0),start:boolean()}, outputs:{result:number()},
            execute:({inputs})=>({result:inputs.time+1}),
            display:[ui.readout(ui.output("result"),{label:"Result"})]
        }"#,
        )
        .unwrap();
        fs::write(paths.root.join("workspace.json"), r#"{"version":1,"graph":{
            "nodes":[{"id":"a","kind":"test#old","config":{"start":7}},{"id":"b","kind":"test#old"}],
            "connections":[{"from":{"node":"a","port":"value"},"to":{"node":"b","port":"start"}}]
        }}"#).unwrap();
        let ids = ["a".into(), "b".into()];
        let (mut worker, mut events) = Worker::start_at(paths.clone());
        worker.receive(next(&mut events).await).unwrap();
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(worker.workspace_error, None);
        assert_eq!(worker.previews.displays["b"].readouts["output:value"], "7");

        let changed = r#"{"name":"test","gemma":{"nodes":{"new":"new.js"},
            "renames":{"old":{"to":"new","inputs":{"start":"time"},"outputs":{"value":"result"}}}}}"#;
        fs::write(
            &manifest,
            changed.replace(r#""to":"new""#, r#""to":"missing""#),
        )
        .unwrap();
        reload(&mut worker, &mut events, &ids).await;
        assert!(worker.reload_error.as_ref().unwrap().contains("missing"));
        assert_eq!(worker.previews.displays["b"].readouts["output:value"], "7");
        fs::write(&manifest, changed).unwrap();
        reload(&mut worker, &mut events, &ids).await;
        let check = |worker: &Worker| {
            assert_eq!(worker.reload_error, None);
            let graph = &worker.snapshot.graph;
            assert_eq!(graph.nodes[0].kind, "test#new");
            assert_eq!(graph.nodes[0].config["time"], 7);
            assert_eq!(graph.connections[0].from, port("a", "result"));
            assert_eq!(graph.connections[0].to, port("b", "time"));
            assert_eq!(worker.previews.displays["b"].readouts["output:result"], "9");
        };
        check(&worker);
        let (mut reopened, mut events) = Worker::start_at(paths);
        reopened.receive(next(&mut events).await).unwrap();
        drain(&mut reopened, &mut events, &ids).await;
        check(&reopened);
    }

    #[tokio::test]
    async fn package_labels_reload_without_a_new_simulation() {
        use super::super::display::Widget;
        use serde_json::{Value, json};
        use std::fs;
        let dir = tempfile::tempdir_in("target").unwrap();
        let root = dir.path().canonicalize().unwrap();
        let library = root.join("libraries/test");
        fs::create_dir_all(&library).unwrap();
        fs::create_dir(root.join("ui")).unwrap();
        fs::write(
            root.join("package.json"),
            r#"{"workspaces":["libraries/*"],"dependencies":{"test":"workspace:*"}}"#,
        )
        .unwrap();
        fs::write(
            library.join("runs.js"),
            r#"let runs = 0;
            export default {
                outputs:{value:number()}, execute:()=>({value:++runs}),
                display:[ui.component("Badge"),ui.readout(ui.output("value"),{label:"Runs"})],
            }"#,
        )
        .unwrap();
        fs::write(
            root.join("workspace.json"),
            r#"{"version":1,"graph":{"nodes":[{"id":"n","kind":"test#runs"}]}}"#,
        )
        .unwrap();
        let save = |version: &str, mut gemma: Value| {
            gemma["nodes"] = json!({"runs":"./runs.js"});
            let manifest = json!({"name":"test","version":version,"gemma":gemma});
            fs::write(library.join("package.json"), manifest.to_string()).unwrap();
        };
        let toolkit = |text: &str| {
            let source = format!("components.Badge = () => ui.field(gp.text({text:?}));");
            fs::write(root.join("ui/badge.js"), source).unwrap();
        };
        let state = |worker: &Worker| {
            assert_eq!(worker.reload_error, None);
            let display = &worker.previews.displays["n"];
            let Widget::Surface(badge) = &display.widgets[0] else {
                panic!("expected component")
            };
            let label = &worker.snapshot.project.labels["test"];
            (
                [&label.name, &label.description].map(String::clone),
                badge.root.text.clone().unwrap(),
                display.readouts["output:value"].clone(),
                worker.status.position,
            )
        };
        let ids = ["n".to_owned()];
        save("1.0.0", json!({}));
        toolkit("first");
        let (mut worker, mut events) = Worker::start_at(Paths { root: root.clone() });
        worker.receive(next(&mut events).await).unwrap();
        worker.queue(Edit::Transport(Command::Pause));
        worker.queue(Edit::Transport(Command::Step));
        drain(&mut worker, &mut events, &ids).await;
        let (label, badge, runs, position) = state(&worker);
        assert_eq!(
            (label, badge.as_str()),
            (["test", ""].map(String::from), "first")
        );
        assert!(position > 0.);

        for (gemma, name, description) in [
            (
                json!({"displayName":"Titles","description":"Big letters"}),
                "Titles",
                "Big letters",
            ),
            (json!({"displayName":"Captions"}), "Captions", ""),
        ] {
            save("1.0.0", gemma);
            reload(&mut worker, &mut events, &ids).await;
            let label = [name, description].map(String::from);
            assert_eq!(
                state(&worker),
                (label, badge.clone(), runs.clone(), position)
            );
        }
        toolkit("second");
        save("1.0.0", json!({"displayName":"Credits"}));
        reload(&mut worker, &mut events, &ids).await;
        let credits = ["Credits", ""].map(String::from);
        let badge = "second".to_owned();
        assert_eq!(state(&worker), (credits.clone(), badge, runs, position));
        save("1.1.0", json!({"displayName":"Credits"}));
        reload(&mut worker, &mut events, &ids).await;
        let (label, .., position) = state(&worker);
        assert_eq!((label, position), (credits, 0.));
    }

    #[tokio::test]
    async fn a_shared_workspace_import_reloads_all_live_nodes_or_keeps_the_last_good_graph() {
        use std::fs;
        let dir = tempfile::tempdir_in("target").unwrap();
        let paths = Paths {
            root: dir.path().canonicalize().unwrap(),
        };
        let library = paths.root.join("libraries/test");
        fs::create_dir_all(&library).unwrap();
        fs::write(
            paths.root.join("package.json"),
            r#"{"name":"live","workspaces":["libraries/*"],"dependencies":{"test":"workspace:*"}}"#,
        )
        .unwrap();
        fs::write(
            library.join("package.json"),
            r#"{"name":"test","version":"1.0.0","gemma":{"nodes":{"a":"a.ts","b":"b.ts"}}}"#,
        )
        .unwrap();
        let helper = library.join("helper.ts");
        fs::write(&helper, "export const n: number=3;").unwrap();
        for name in ["a", "b"] {
            fs::write(library.join(format!("{name}.ts")),r#"
               import {n} from "./helper.ts";
               export default {name:"Number "+n,outputs:{value:number()},execute:()=>({value:n}),display:[ui.readout(ui.output("value"),{label:"Result"})]};
            "#).unwrap();
        }
        fs::write(paths.root.join("workspace.json"),r#"{"version":1,"graph":{"nodes":[{"id":"a","kind":"test#a"},{"id":"b","kind":"test#b"}]}}"#).unwrap();
        let (mut worker, mut events) = Worker::start_at(paths);
        let ids = vec!["a".into(), "b".into()];
        worker.receive(next(&mut events).await).unwrap();
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(worker.previews.displays["a"].readouts["output:value"], "3");
        worker.queue(Edit::Transport(Command::Pause));
        worker.queue(Edit::Transport(Command::Rate(0.5)));
        drain(&mut worker, &mut events, &ids).await;
        for (source, expected, failed) in [
            ("export const renamed=1;", 3, true),
            ("export const n:number=7;", 7, false),
        ] {
            fs::write(&helper, source).unwrap();
            worker.receive(next(&mut events).await).unwrap();
            drain(&mut worker, &mut events, &ids).await;
            assert_eq!(
                worker.reload_error.is_some(),
                failed,
                "{:?}",
                worker.reload_error
            );
            assert!(!worker.status.running);
            assert_eq!(worker.status.rate, 0.5);
            for id in &ids {
                assert_eq!(
                    worker.library[&format!("test#{id}")].metadata.name,
                    format!("Number {expected}")
                );
                assert_eq!(
                    worker.previews.displays[id].readouts["output:value"],
                    expected.to_string()
                );
            }
        }
    }
}
