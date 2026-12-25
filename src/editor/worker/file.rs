use super::{Job, Origin, Replies, Reply, State, Worker};
use crate::editor::{
    catalog::Kinds,
    files::Failure,
    projects::home,
    sources::{Code, Paths},
    workspace::{Event, Layout, MISSING, Revision, Store, Workspace},
};
use futures::{StreamExt as _, channel::mpsc as asynchronous, executor::block_on};
use gemma::{Graph, Project, project::moved};
use std::{
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

pub(super) struct File {
    path: PathBuf,
    root: PathBuf,
    store: Store,
    loaded: bool,
    number: u64,
    changes: u64,
    written: u64,
    answered: u64,
    overtaken: u64,
    next: Option<Next>,
    moved: Option<Result<bool, Failure>>,
    away: bool,
}

struct Next {
    store: Store,
    number: u64,
    change: u64,
}

impl File {
    pub fn start(path: PathBuf, root: PathBuf, replies: &Replies) -> (Self, Revision) {
        let events = replies.clone();
        let (store, revision) = Store::start(path.clone(), move |event| {
            let _ = events.unbounded_send(Reply::Disk(0, event));
        });
        let file = Self {
            path,
            root: root.canonicalize().unwrap_or(root),
            store,
            loaded: false,
            number: 0,
            changes: 0,
            written: 0,
            answered: 0,
            overtaken: 0,
            next: None,
            moved: None,
            away: false,
        };
        (file, revision)
    }

    pub fn find_project(&mut self, revision: &Revision, paths: &mut Paths) -> Option<String> {
        let named = revision.project()?;
        if let Some(root) = Paths::named(&self.path, &named) {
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
    }
}

pub enum Fate {
    Waiting,
    Written,
    Failed(String),
    Overtaken,
}

pub enum Arrival {
    Here(Paths, PathBuf),
    Apart(Box<Apart>),
}

pub struct Apart {
    worker: Worker,
    events: asynchronous::UnboundedReceiver<Reply>,
    ready: Reply,
    start: mpsc::Sender<Option<bool>>,
    plays: Option<bool>,
}

impl Arrival {
    pub fn file(&self) -> Option<&Path> {
        match self {
            Self::Here(_, file) => Some(file),
            Self::Apart(apart) => apart.worker.file(),
        }
    }

    pub fn play(&mut self, plays: bool) {
        if let Self::Apart(apart) = self {
            apart.plays = Some(plays);
        }
    }

    pub fn relieve(self, worker: &mut Worker) -> (asynchronous::UnboundedReceiver<Reply>, Reply) {
        match self {
            Self::Here(paths, file) => worker.take(paths, file),
            Self::Apart(apart) => apart.relieve(worker),
        }
    }
}

impl Apart {
    fn relieve(self, worker: &mut Worker) -> (asynchronous::UnboundedReceiver<Reply>, Reply) {
        let mut old = std::mem::replace(worker, self.worker);
        if let Some(file) = &old.file {
            file.store.leave();
        }
        let (start, plays) = (self.start, self.plays);
        let goes = old.file() != worker.file();
        let left = old.leave(goes);
        thread::Builder::new()
            .name("gemma-close".into())
            .spawn(move || {
                left();
                let _ = start.send(plays);
            })
            .expect("close a workspace");
        (self.events, self.ready)
    }
}

pub fn close<T: Send + 'static>(old: T) {
    let _ = thread::Builder::new()
        .name("gemma-close".into())
        .spawn(move || drop(old));
}

impl Worker {
    pub(super) fn take(
        &mut self,
        paths: Paths,
        file: PathBuf,
    ) -> (asynchronous::UnboundedReceiver<Reply>, Reply) {
        self.interrupt = None;
        let old = &mut self.snapshot.project;
        let project = if old.root.as_os_str().is_empty() {
            Project {
                root: paths.root.clone(),
                ..Project::default()
            }
        } else {
            old.moved(&old.root, &paths.root)
        };
        let kinds = Kinds {
            library: std::mem::take(&mut self.library),
            port_cap: self.snapshot.port_cap.clone(),
            project: project.into(),
        };
        let origin = Origin::File(file, None);
        let (worker, turn, events) =
            Self::with(paths, origin, self.jobs.clone(), self.devices.clone());
        let _ = self.jobs.send(Job::Take(Box::new(turn)));
        *self = worker;
        (events, Reply::Kinds(Box::new(kinds)))
    }

    pub fn forward(&self) -> impl Fn(Reply) + Send + use<> {
        let replies = self.replies.clone();
        move |reply| {
            if matches!(reply, Reply::Kinds(_)) {
                let _ = replies.unbounded_send(reply);
            }
        }
    }

    pub fn leave(&mut self, goes: bool) -> impl FnOnce() + Send + use<> {
        let file = self.file.take();
        let engine = self.interrupt.take();
        self.jobs = mpsc::channel().0.into();
        move || {
            let path = file.as_ref().filter(|_| goes);
            let path = path.map(|file| file.path.clone());
            drop(file);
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
        if !self.unsaved()
            && let Some(file) = self.file.take()
        {
            let path = file.path.clone();
            drop(file);
            home::sweep(&path);
        }
    }

    pub fn file(&self) -> Option<&Path> {
        self.file.as_ref().map(|file| file.path.as_path())
    }

    pub(super) fn moving(&self) -> bool {
        self.file.as_ref().is_some_and(|file| file.next.is_some())
    }

    pub fn can_save(&self) -> bool {
        let sound = self.moving() || !self.restore && self.workspace_error.is_none();
        self.file.is_some()
            && sound
            && !matches!(
                self.state,
                State::Starting | State::Restoring | State::Stopped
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

    fn capture(&self, layout: Layout) -> Workspace {
        let mut workspace = Workspace::capture(
            &self.snapshot.graph,
            &self.library,
            &self.previews.displays,
            layout,
        );
        workspace.brought.clone_from(&self.snapshot.brought);
        workspace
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

    pub fn save_as(&mut self, path: PathBuf, replace: bool, layout: Layout) {
        let mut workspace = self.capture(layout);
        workspace.code = self.code();
        self.move_file(|file, notify| {
            workspace.project = Some(file.root.clone());
            let (active, loaded) = (file.path.clone(), file.loaded);
            (file.store).create(path, replace, workspace, active, loaded, notify)
        });
    }

    pub fn rename(&mut self, name: String) {
        self.move_file(|file, notify| {
            file.away = true;
            file.store.rename(file.path.clone(), name, notify)
        });
    }

    fn move_file(&mut self, begin: impl FnOnce(&mut File, Box<dyn Fn(Event) + Send>) -> Store) {
        let Some(file) = &mut self.file else { return };
        let number = file.number + 1;
        let events = self.replies.clone();
        let notify = move |event| {
            let _ = events.unbounded_send(Reply::Disk(number, event));
        };
        let store = begin(file, Box::new(notify));
        file.next = Some(Next {
            store,
            number,
            change: file.changes,
        });
    }

    pub(super) fn away(&self) -> bool {
        self.file.as_ref().is_some_and(|file| file.away)
    }

    pub fn moved(&mut self) -> Option<Result<bool, Failure>> {
        self.file.as_mut()?.moved.take()
    }

    pub(super) fn receive_event(&mut self, number: u64, event: Event) {
        let Some(file) = &mut self.file else { return };
        match event {
            Event::Created(result) => {
                let Some(next) = file.next.take_if(|next| next.number == number) else {
                    return;
                };
                let renamed = std::mem::take(&mut file.away);
                file.moved = Some(result.map(|made| {
                    close(std::mem::replace(&mut file.store, next.store));
                    let folder = |path: &Path| path.parent().map(Path::to_owned);
                    let step = folder(&file.path).zip(folder(&made.path));
                    let step = step.filter(|_| renamed && made.path.ends_with("workspace.json"));
                    if let Some((from, to)) = step {
                        file.root = moved(&file.root, &from, &to);
                        let from = self.moved.take().map_or(from, |(first, _)| first);
                        self.moved = Some((from, to));
                    }
                    file.path = made.path;
                    self.project_warning = None;
                    file.loaded = true;
                    file.number = number;
                    file.written = next.change;
                    self.revision = made.revision;
                    self.restore = false;
                    self.workspace_error = None;
                    self.save_error = None;
                    made.apart
                }));
            }
            _ if number != file.number => {}
            Event::Changed(revision) => {
                self.project_warning = None;
                file.overtaken = file.changes;
                self.revision = revision;
                self.restore = true;
                self.save_error = None;
            }
            Event::Saved(change, error) => {
                file.answered = change;
                if error.is_none() {
                    file.written = change;
                }
                self.save_error = error;
            }
        }
    }

    pub fn nudge(&self) {
        let _ = self.replies.unbounded_send(Reply::Nudge);
    }

    pub fn open(&self, number: u64, path: PathBuf, anew: bool) {
        let replies = self.replies.clone();
        let active = self.file().filter(|_| self.sound() && !anew);
        let active = active.map(Path::to_owned);
        let here = self.file.is_none() && !self.stopped();
        thread::Builder::new()
            .name("gemma-open".into())
            .spawn(move || {
                let result = load(&path, active.as_deref(), here);
                let _ = replies.unbounded_send(Reply::Opened(number, result));
            })
            .expect("start loading a workspace");
    }
}

fn load(path: &Path, active: Option<&Path>, here: bool) -> Result<Option<Arrival>, String> {
    let workspace = Workspace::read(path)?;
    workspace.graph.routes().map_err(|e| e.to_string())?;
    let path = path.canonicalize().map_err(|e| e.to_string())?;
    if active == Some(&*path) {
        return Ok(None);
    }
    let paths = Paths::of(&path, workspace.project.as_deref());
    if here {
        return Ok(Some(Arrival::Here(paths, path)));
    }
    let (start, hold) = mpsc::channel();
    let (mut worker, mut events) = Worker::start_with(paths, Origin::File(path, Some(hold)));
    let ready = loop {
        match block_on(events.next()).ok_or("JavaScript worker stopped.")? {
            Reply::Failed(error) => return Err(error),
            kinds @ Reply::Kinds(_) => break kinds,
            Reply::Ready {
                first_run: true, ..
            } => return Err(MISSING.into()),
            Reply::Ready {
                workspace: Err(error),
                ..
            } => return Err(error),
            ready @ Reply::Ready { .. } => break ready,
            other => worker.receive(other)?,
        }
    };
    Ok(Some(Arrival::Apart(Box::new(Apart {
        worker,
        events,
        ready,
        start,
        plays: None,
    }))))
}
