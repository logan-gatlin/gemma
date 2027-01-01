use super::{
    Command, Edit, Job, Origin, Replies, Reply, Stamp, State, Turn, Worker, line, live_on,
};
use crate::editor::{
    catalog::{Checks, Kinds, NodeKind},
    disk,
    files::{Failure, Put},
    project_preview::{Cards, Named, last},
    projects::home,
    sources::{Code, Paths},
    workspace::{Event, Layout, MISSING, Revision, Store, Workspace},
};
use futures::channel::mpsc as asynchronous;
use gemma::{Graph, Project, devices::Devices, project::moved, trust};
use gemma_shared::Real as _;
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
    thread,
    time::{Duration, Instant},
};

pub(super) struct File {
    pub(super) path: PathBuf,
    root: PathBuf,
    store: Store,
    loaded: bool,
    number: u64,
    changes: u64,
    written: u64,
    answered: u64,
    overtaken: u64,
    worked: u64,
    held: Option<Arc<str>>,
    comes: Option<Arc<str>>,
    refused: bool,
    copied: bool,
    next: Option<Next>,
    moved: Option<Result<(), Failure>>,
    away: bool,
}

pub(super) struct Standing {
    turn: Turn,
    requests: Option<mpsc::Receiver<Job>>,
}

struct Next {
    store: Store,
    number: u64,
    change: u64,
}

impl File {
    fn finish(self, goes: bool) -> Option<PathBuf> {
        let done = self.store.end(crate::editor::workspace::PATIENCE);
        if let Some(next) = self.next {
            next.store.end(crate::editor::workspace::PATIENCE);
            return None;
        }
        (goes && done).then_some(self.path)
    }
    pub fn start(path: PathBuf, root: PathBuf, replies: &Replies) -> (Self, Revision) {
        let events = replies.clone();
        let (store, revision) = Store::start(path.clone(), move |event| {
            let _ = events.unbounded_send(Reply::Disk(0, event));
        });
        let file = Self {
            path,
            root: root.real().unwrap_or(root),
            store,
            loaded: false,
            number: 0,
            changes: 0,
            written: 0,
            answered: 0,
            overtaken: 0,
            worked: 0,
            held: None,
            comes: revision.text(),
            refused: false,
            copied: false,
            next: None,
            moved: None,
            away: false,
        };
        (file, revision)
    }

    fn find_project(&mut self, named: &Path, paths: &mut Paths) -> Option<String> {
        if let Some(root) = Paths::named(&self.path, named) {
            self.root.clone_from(&root);
            paths.root = root;
            return None;
        }
        Some(format!(
            "The project names the folder {}, which is not there. Its nodes come from {} instead.",
            named.display(),
            self.root.display()
        ))
    }

    pub fn restored(&mut self) {
        self.loaded = true;
        self.written = self.changes;
        self.held.clone_from(&self.comes);
    }

    pub fn refused(&mut self) {
        self.refused = true;
    }
}

pub const FOREIGN: &str = "Something else has changed this file.";

#[derive(Debug, PartialEq)]
pub enum Problem {
    Changed,
    Broken(String),
}
impl Problem {
    pub fn reason(&self) -> &str {
        match self {
            Self::Changed => FOREIGN,
            Self::Broken(error) => error,
        }
    }
}

pub(super) struct Loaded {
    pub file: File,
    pub revision: Revision,
    pub cards: Option<Arc<Cards>>,
    pub names: Named,
    pub paths: Paths,
    pub lost_project: Option<String>,
}

fn name_in(source: &str) -> Option<String> {
    let (_, meta) = source.split_once("static meta")?;
    let (_, name) = meta.split_once("name")?;
    let name = name.trim_start().strip_prefix(':')?.trim_start();
    let quote = name.chars().next().filter(|c| "\"'`".contains(*c))?;
    let words = name[1..].split_once(quote)?.0.split_whitespace();
    let name = words.collect::<Vec<_>>().join(" ");
    (!name.is_empty() && name.chars().count() < 60).then_some(name)
}

fn names(root: &Path, graph: &Graph) -> Named {
    let Ok(project) = Project::open(root) else {
        return Named::new();
    };
    let kinds: BTreeSet<_> = graph.nodes.iter().map(|node| &node.kind).collect();
    let kinds = kinds.into_iter().filter_map(|kind| {
        let file = project
            .nodes
            .get(kind)
            .filter(|file| file.starts_with(root))?;
        let mut known = NodeKind::unread(kind, None).metadata;
        if let Some(name) = fs::read_to_string(file)
            .ok()
            .and_then(|text| name_in(&text))
        {
            known.name = name;
        }
        Some((kind.clone(), known))
    });
    kinds.collect()
}

impl Loaded {
    pub fn of(path: PathBuf, mut paths: Paths, replies: &Replies) -> Self {
        let (mut file, revision) = File::start(path, paths.root.clone(), replies);
        let workspace = revision.workspace();
        let named = workspace.and_then(|own| own.project.as_deref());
        let cards = workspace
            .and_then(|w| last(&file.path, &w.graph))
            .map(Arc::new);
        let lost_project = named.and_then(|named| file.find_project(named, &mut paths));
        paths.root.clone_from(&file.root);
        let asks = workspace.filter(|_| !trust::opens(&file.path, &file.root));
        let names = asks.map(|own| names(&file.root, &own.graph));
        Self {
            file,
            revision,
            cards,
            names: names.unwrap_or_default(),
            paths,
            lost_project,
        }
    }

    fn may_run(&mut self) -> bool {
        let (path, root) = (&self.file.path, &self.paths.root);
        if trust::opens(path, root) {
            return true;
        }
        let new = !path.exists() && trust::runs(root);
        if new {
            trust::allow(path, root);
        } else {
            self.cards = None;
        }
        new
    }
}

pub struct Hushed {
    runs: bool,
}

pub enum Fate {
    Waiting,
    Written,
    Failed(String),
    Overtaken,
}

pub struct Arrival {
    pub file: PathBuf,
    loaded: Loaded,
    replies: Replies,
    events: asynchronous::UnboundedReceiver<Reply>,
}

impl Arrival {
    pub(super) fn new(file: PathBuf, paths: Paths) -> Self {
        let (replies, events) = asynchronous::unbounded();
        Self {
            loaded: Loaded::of(file.clone(), paths, &replies),
            file,
            replies,
            events,
        }
    }
}

impl Worker {
    pub fn take(&mut self, arrival: Arrival) -> (asynchronous::UnboundedReceiver<Reply>, Reply) {
        let Arrival {
            mut loaded,
            replies,
            events,
            ..
        } = arrival;
        let root = loaded.paths.root.clone();
        let root = &root;
        let may = loaded.may_run();
        self.interrupt = None;
        let old = &mut self.snapshot.project;
        let project = if old.root.as_os_str().is_empty() {
            Project {
                root: root.clone(),
                ..Project::default()
            }
        } else {
            old.moved(&old.root, root)
        };
        let mut library = std::mem::take(&mut self.library);
        for (kind, known) in std::mem::take(&mut loaded.names) {
            let unread = NodeKind::unread(&kind, Some(&known));
            library.insert(kind, unread.into());
        }
        let kinds = Kinds {
            library,
            port_cap: self.snapshot.port_cap.clone(),
            project: project.into(),
            cards: loaded.cards.clone(),
        };
        let origin = Origin::File(Box::new(loaded));
        let (jobs, requests) = match self.stands.take() {
            Some(standing) => (self.jobs.clone(), standing.requests),
            None if matches!(self.state, State::Stopped | State::Resting) => {
                let (jobs, requests) = line();
                (jobs, Some(requests))
            }
            None => (self.jobs.clone(), None),
        };
        let devices = match requests {
            Some(_) => Devices::new(!cfg!(test)),
            None => self.devices.clone(),
        };
        let (worker, turn) = Self::with(origin, replies, jobs, devices);
        *self = worker;
        self.stands = Some(Standing { turn, requests });
        if may {
            self.begin();
        } else {
            self.state = State::Waiting;
        }
        (events, Reply::Kinds(Box::new(kinds)))
    }

    fn begin(&mut self) {
        let Some(Standing { turn, requests }) = self.stands.take() else {
            return;
        };
        self.state = State::Starting;
        self.open_fleet();
        match requests {
            Some(requests) => live_on(turn, requests),
            None => _ = self.jobs.send(Job::Take(Box::new(turn))),
        }
    }

    pub fn redrawn(&self) -> Option<PathBuf> {
        let stale = self.waiting() && self.restore && self.revision.workspace().is_some();
        self.file
            .as_ref()
            .filter(|_| stale)
            .map(|file| file.path.clone())
    }

    pub fn answer(&mut self) -> Option<PathBuf> {
        let standing = self.stands.as_ref()?;
        let path = self.file.as_ref()?.path.clone();
        if self.restore {
            return Some(path);
        }
        trust::allow(&path, &standing.turn.paths.root);
        self.begin();
        None
    }

    pub fn forward(&self) -> impl Fn(Reply) + Send + use<> {
        let replies = self.replies.clone();
        move |reply| {
            if matches!(reply, Reply::Kinds(_)) {
                let _ = replies.unbounded_send(reply);
            }
        }
    }

    pub fn hush(&mut self) -> Hushed {
        let runs = !self.waiting() && self.will_run();
        self.screens = self.windows.close();
        self.devices.play(false);
        self.pending.retain(|(_, edit)| edit.runs().is_none());
        if runs {
            let stamp = Stamp {
                at: Instant::now(),
                step: self.step,
                drag: false,
                touch: 0,
            };
            let pause = Edit::Transport(Command::Pause);
            self.pending.push_front((stamp, pause));
            self.dispatch_controls();
        }
        Hushed { runs }
    }

    pub fn go_on(&mut self, Hushed { runs }: Hushed) {
        self.windows.open_again(std::mem::take(&mut self.screens));
        if runs {
            self.queue(Edit::Transport(Command::Play));
        }
        if std::mem::take(&mut self.asleep) {
            let _ = self.jobs.send(Job::Wake);
        }
        self.dispatch_controls();
    }

    pub fn leave(&mut self, goes: bool) -> impl FnOnce() + Send + use<> {
        self.fleet.close();
        let file = self.file.take();
        if let Some(file) = &file {
            let screens = std::mem::take(&mut self.screens);
            self.windows.leave(&file.path, screens);
        }
        let engine = self.interrupt.take();
        self.stands = None;
        self.jobs = mpsc::channel().0.into();
        self.state = State::Resting;
        move || {
            let path = file.and_then(|file| file.finish(goes));
            if let Some(engine) = engine {
                let limit = Instant::now() + Duration::from_secs(2);
                while !engine.stopped() && Instant::now() < limit {
                    thread::sleep(Duration::from_millis(1));
                }
                engine.end();
            }
            path.iter().for_each(|path| home::sweep(path));
        }
    }

    pub fn part(&mut self) {
        self.fleet.close();
        let saved = !self.unsaved();
        if let Some(file) = self.file.take() {
            if saved {
                drop(disk::apart(move || {
                    file.finish(true).iter().for_each(|path| home::sweep(path))
                }));
            } else {
                file.store.finish();
                if let Some(next) = file.next {
                    next.store.finish();
                }
            }
        }
    }

    pub fn file(&self) -> Option<&Path> {
        self.file.as_ref().map(|file| file.path.as_path())
    }

    pub(in crate::editor) fn moving(&self) -> bool {
        self.file.as_ref().is_some_and(|file| file.next.is_some())
    }

    pub fn can_save(&self) -> bool {
        let sound = self.moving() || !self.restore && self.workspace_error.is_none();
        self.file.is_some()
            && sound
            && !matches!(
                self.state,
                State::Starting | State::Waiting | State::Restoring | State::Stopped
            )
    }

    pub fn ready(&self) -> bool {
        self.interrupt.is_some()
    }

    pub fn never_loaded(&self) -> bool {
        self.file.as_ref().is_some_and(|file| !file.loaded)
    }

    pub fn sound(&self) -> bool {
        self.ready() && self.workspace_error.is_none() && self.save_error.is_none()
    }

    pub fn quiet(&self) -> bool {
        match self.state {
            State::Stopped => true,
            State::Idle | State::Rendering | State::Reloading => {
                (self.pending.is_empty() || self.held()) && !self.restore
            }
            _ => false,
        }
    }

    pub fn removed(&self) -> bool {
        self.workspace_error.is_some() && self.revision.removed()
    }

    pub fn behind(&self) -> bool {
        self.file.as_ref().is_some_and(|file| {
            if file.loaded {
                file.written != file.changes || self.removed()
            } else if self.sketched {
                false
            } else {
                self.snapshot.graph != Graph::default()
            }
        })
    }

    pub fn unsaved(&self) -> bool {
        let waiting = || self.pending.iter().any(|(_, edit)| edit.lasts());
        let edits = self.state != State::Stopped && (self.editing || waiting());
        self.behind() || self.file.is_some() && edits
    }

    pub fn untouched(&self) -> bool {
        self.pending.is_empty() && !self.editing && !self.unsaved()
    }

    fn strays(&self) -> bool {
        let edits = self.editing || self.pending.iter().any(|(_, edit)| edit.lasts());
        self.file.as_ref().is_some_and(|file| {
            edits
                || if file.loaded {
                    file.worked > file.written
                } else {
                    self.behind()
                }
        })
    }

    fn returned(&self) -> bool {
        let text = self.revision.text();
        let held = self.file.as_ref().and_then(|file| file.held.as_ref());
        text.is_some() && text.as_ref() == held
    }

    fn keeps(&self) -> bool {
        self.returned() || self.strays() && self.revision.loaded().is_some()
    }

    pub(super) fn gives_way(&self) -> bool {
        self.restore && !self.moving() && !self.keeps()
    }

    pub fn astray(&self) -> bool {
        self.gives_way() && self.strays()
    }

    pub(super) fn takes(&mut self) {
        self.restore = false;
        if let Some(file) = &mut self.file {
            file.comes = self.revision.text();
        }
    }

    pub fn stands_fast(&self) -> bool {
        let free = self.pending.is_empty() && !self.editing && !self.moving();
        self.restore && free && self.state != State::Restoring && self.keeps()
    }

    pub fn stand_fast(&mut self) {
        self.restore = false;
        if self.returned() {
            self.workspace_error = None;
        } else if self.file.as_ref().is_some_and(|file| !file.refused) {
            self.workspace_error = Some(Problem::Changed);
        }
    }

    pub fn clashes(&self) -> bool {
        matches!(self.workspace_error, Some(Problem::Changed))
    }

    pub fn stake(&self) -> Option<u64> {
        let file = self.file.as_ref()?;
        let lost = if self.restore && file.loaded {
            self.strays()
        } else {
            let astray = file.loaded && self.workspace_error.is_some();
            let early = self.starting() && self.deeds > 0;
            early || self.unsaved() || astray && self.state != State::Stopped
        };
        lost.then_some(self.deeds)
    }

    pub fn copied(&self) -> bool {
        self.file.as_ref().is_some_and(|file| file.copied)
    }

    pub fn went(&mut self, path: PathBuf) {
        if let Some(file) = &mut self.file {
            self.fleet.rename(&path, false);
            file.path = path;
        }
    }

    pub fn press_on(&mut self) {
        if self.retired() && !self.quiet() {
            if std::mem::take(&mut self.asleep) {
                let _ = self.jobs.send(Job::Wake);
            }
            self.request(vec![], None);
        }
    }

    pub fn toiled(&mut self) {
        self.deeds += 1;
        self.worked();
    }

    pub fn worked(&mut self) {
        if self.ready()
            && let Some(file) = &mut self.file
        {
            file.worked = file.changes + 1;
        }
    }

    pub fn changed(&mut self) {
        if self.ready()
            && let Some(file) = &mut self.file
        {
            file.changes += 1;
        }
    }

    pub fn save_workspace(&mut self, layout: Layout) {
        self.changed();
        if self.can_save() {
            self.store(layout);
        }
    }

    pub fn write(&mut self, layout: Layout) -> u64 {
        self.changed();
        self.store(layout);
        self.file.as_ref().map_or(0, |file| file.changes)
    }

    fn store(&self, layout: Layout) {
        let Some(file) = &self.file else { return };
        let workspace = self.capture(layout);
        if let Some(next) = &file.next {
            next.store.save(file.changes, &Revision::first(), workspace);
        } else if file.loaded {
            file.store.save(file.changes, &self.revision, workspace);
        }
    }

    pub(in crate::editor) fn capture(&self, layout: Layout) -> Workspace {
        let mut workspace = Workspace::capture(
            &self.snapshot.graph,
            &self.library,
            &self.snapshot.interfaces,
            &self.unfinished,
            layout,
        );
        workspace.brought.clone_from(&self.snapshot.brought);
        workspace
    }

    pub fn written(&self) -> Graph {
        self.capture(Layout::default()).graph
    }

    pub fn fate(&self, change: u64) -> Fate {
        match &self.file {
            Some(file) if change <= file.written => Fate::Written,
            Some(file) if change > file.overtaken => match &self.save_error {
                Some(error) if change <= file.answered => Fate::Failed(error.clone()),
                _ => Fate::Waiting,
            },
            _ => Fate::Overtaken,
        }
    }

    fn code(&self) -> Code {
        let project = &self.snapshot.project;
        let nodes = self.library.values().filter_map(|node| {
            let path = project.nodes.get(&node.stem)?;
            Some((path.clone(), node.source.as_bytes().to_vec()))
        });
        let mut code = Code::clone(&self.snapshot.shared);
        code.extend(project.manifests.clone());
        code.extend(nodes);
        code
    }

    pub fn save_as(&mut self, put: Put, layout: Layout) {
        let mut workspace = self.capture(layout);
        workspace.code = self.code();
        self.move_file(|file, wait, notify| {
            workspace.project = Some(file.root.clone());
            let (active, loaded) = (file.path.clone(), file.loaded);
            (file.store).create(put, workspace, active, loaded, wait, notify)
        });
    }

    pub fn rename(&mut self, name: String) {
        self.move_file(|file, wait, notify| {
            file.away = true;
            let held = file.held.clone();
            file.store
                .rename(file.path.clone(), name, held, wait, notify)
        });
    }

    fn move_file(
        &mut self,
        begin: impl FnOnce(&mut File, Option<mpsc::Receiver<()>>, Box<dyn Fn(Event) + Send>) -> Store,
    ) {
        let wait =
            (cfg!(windows) && self.file.is_some()).then(|| self.ask(|live| live.aside(true)));
        let Some(file) = &mut self.file else { return };
        let number = file.number + 1;
        let events = self.replies.clone();
        let notify = move |event| {
            let _ = events.unbounded_send(Reply::Disk(number, event));
        };
        let store = begin(file, wait, Box::new(notify));
        file.next = Some(Next {
            store,
            number,
            change: file.changes,
        });
    }

    pub(super) fn away(&self) -> bool {
        self.file.as_ref().is_some_and(|file| file.away)
    }

    pub fn moved(&mut self) -> Option<Result<(), Failure>> {
        self.file.as_mut()?.moved.take()
    }

    pub(super) fn install(&mut self) {
        let project = &self.snapshot.project;
        if self
            .snapshot
            .shared
            .contains_key(&project.root.join("bun.lock"))
        {
            let number = self.file.as_ref().map_or(0, |file| file.number);
            self.installing = install(&project.root, number, self.replies.clone());
        }
    }

    fn installed(&mut self, result: Result<bool, String>) {
        self.installing = false;
        let project = &self.snapshot.project;
        let lacks = !project.missing.is_empty()
            || self.reload_error.is_some()
            || self.library.values().any(|node| node.rejected.is_some());
        match result {
            Ok(true) if lacks => self.dirty = Some(Checks::anew()),
            Ok(_) => {}
            Err(_) if project.trouble().is_some() => {}
            Err(error) => self.package_message = Some(Err(error)),
        }
    }

    pub(super) fn receive_event(&mut self, number: u64, event: Event) {
        if let Event::Installed(result) = event {
            if self.file.as_ref().is_none_or(|file| file.number == number) {
                self.installed(result);
            }
            return;
        }
        let Some(file) = &mut self.file else { return };
        match event {
            Event::Created(result) => {
                let Some(next) = file.next.take_if(|next| next.number == number) else {
                    return;
                };
                let stays = result.as_ref().map_or(true, |made| made.moves.is_none());
                file.away = false;
                file.moved = Some(result.map(|made| {
                    self.beside.extend(made.beside);
                    file.store = next.store;
                    if let Some((from, to)) = made.moves {
                        self.installing = install(&to, number, self.replies.clone());
                        file.root = moved(&file.root, &from, &to);
                        self.moved.push_back((from, to, made.copied));
                    }
                    self.fleet.rename(&made.path, made.copied);
                    file.path = made.path;
                    file.copied = made.copied;
                    file.held = made.revision.text();
                    self.project_warning = None;
                    file.loaded = true;
                    file.number = number;
                    file.written = next.change;
                    self.revision = made.revision;
                    self.restore = false;
                    self.workspace_error = None;
                    self.save_error = None;
                }));
                if cfg!(windows) && stays {
                    self.ask(|live| live.aside(false));
                }
            }
            _ if number != file.number => {}
            Event::Installed(_) => {}
            Event::Beside(text) => self.beside.push(text),
            Event::Changed(revision) => {
                if let Some(workspace) = revision
                    .workspace()
                    .filter(|_| self.state != State::Waiting)
                {
                    self.fleet.saved(&workspace.graph);
                }
                self.project_warning = None;
                file.overtaken = file.changes;
                file.refused = false;
                if self.state == State::Waiting {
                    let fault = revision.parse().as_ref().err().cloned();
                    self.workspace_error = fault.map(Problem::Broken);
                }
                self.revision = revision;
                self.save_error = None;
                self.restore = true;
            }
            Event::Saved(change, result) => {
                file.answered = change;
                self.save_error = match result {
                    Ok(text) => {
                        if change == file.changes {
                            self.fleet.saved(&self.snapshot.graph);
                        }
                        (file.written, file.held) = (change, text);
                        None
                    }
                    Err(error) => Some(error),
                };
            }
        }
    }

    pub fn open<T: Future<Output = ()> + Send + 'static>(
        &self,
        number: u64,
        path: PathBuf,
        timer: T,
    ) -> impl Future<Output = ()> + Send + use<T> {
        let replies = self.replies.clone();
        async move {
            let result = disk::single(timer, path, false, load)
                .await
                .unwrap_or_else(|| Err(disk::SILENT.into()));
            let _ = replies.unbounded_send(Reply::Opened(number, result));
        }
    }
}

fn install(root: &Path, number: u64, replies: Replies) -> bool {
    let root = root.to_owned();
    let work = thread::Builder::new()
        .name("gemma-install".into())
        .spawn(move || {
            let installed = Event::Installed(Project::restore(&root));
            let _ = replies.unbounded_send(Reply::Disk(number, installed));
        });
    work.is_ok()
}

fn load(path: &Path) -> Result<Arrival, String> {
    let file = match path.real() {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            if let Some((paths, asked)) = Paths::asked_for()
                && path == asked
                && !path.is_symlink()
            {
                let file =
                    crate::editor::workspace::place(path).map_err(|error| error.to_string())?;
                return Ok(Arrival::new(file, paths));
            }
            return Err(MISSING.into());
        }
        Err(error) => return Err(error.to_string()),
    };
    if !file.is_file() {
        return Err("This is not a file.".into());
    }
    let paths = Paths::of(&file, None);
    let arrival = Arrival::new(file, paths);
    arrival
        .loaded
        .revision
        .parse()
        .as_ref()
        .map_err(Clone::clone)?
        .as_ref()
        .ok_or(MISSING)?;
    Ok(arrival)
}

#[cfg(all(test, unix))]
#[test]
fn a_link_opens_the_workspace_and_nodes_together() {
    let (_first, a) = Paths::fixture();
    let (_second, b) = Paths::fixture();
    let file = b.root.join("workspace.json");
    let alias = a.root.join("alias.json");
    std::os::unix::fs::symlink(&file, &alias).unwrap();
    let linked = load(&alias).unwrap();
    assert_eq!(linked.file, file);
    assert_eq!(linked.loaded.paths.root, b.root);
    assert_eq!(linked.loaded.file.root, b.root);
    let copy = a.root.join("saved.json");
    let mut workspace = Workspace::bare();
    workspace.project = Some(Path::new("..").join(b.root.file_name().unwrap()));
    std::fs::write(&copy, workspace.text()).unwrap();
    assert_eq!(crate::editor::load_project(copy, None).unwrap().1, b.root);
}
