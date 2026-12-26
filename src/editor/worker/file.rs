use super::{Job, Origin, Replies, Reply, State, Worker};
use crate::editor::{
    catalog::{Checks, Kinds},
    disk::PATIENCE,
    files::Failure,
    project_preview::{Cards, last},
    projects::home,
    sources::{Code, Paths},
    workspace::{Event, Layout, Revision, Store, Workspace},
};
use futures::channel::mpsc as asynchronous;
use gemma::{Graph, Project, project::moved};
use gemma_shared::Real as _;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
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
    moved: Option<Result<(), Failure>>,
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
            root: root.real().unwrap_or(root),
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

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn root(&self) -> &Path {
        &self.root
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

pub struct Arrival {
    pub file: PathBuf,
    pub(super) paths: Paths,
    pub(super) cards: Option<Arc<Cards>>,
}

pub fn close<T: Send + 'static>(old: T) {
    let _ = thread::Builder::new()
        .name("gemma-close".into())
        .spawn(move || drop(old));
}

impl Worker {
    pub fn take(&mut self, arrival: Arrival) -> (asynchronous::UnboundedReceiver<Reply>, Reply) {
        let Arrival { file, paths, cards } = arrival;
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
            cards,
        };
        let origin = Origin::File(file);
        let (worker, events) = if self.stopped() {
            Self::start_with(paths, origin)
        } else {
            let (worker, turn, events) =
                Self::with(paths, origin, self.jobs.clone(), self.devices.clone());
            let _ = self.jobs.send(Job::Take(Box::new(turn)));
            (worker, events)
        };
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
        if cfg!(windows) && self.file.is_some() {
            let _ = self.ask(|live| live.aside(true)).recv_timeout(PATIENCE);
        }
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
                    close(std::mem::replace(&mut file.store, next.store));
                    if let Some((from, to)) = made.moves {
                        self.installing = install(&to, number, self.replies.clone());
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
                }));
                if cfg!(windows) && stays {
                    self.ask(|live| live.aside(false));
                }
            }
            _ if number != file.number => {}
            Event::Installed(_) => {}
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

    pub fn open(&self, number: u64, path: PathBuf) {
        let replies = self.replies.clone();
        thread::Builder::new()
            .name("gemma-open".into())
            .spawn(move || {
                let _ = replies.unbounded_send(Reply::Opened(number, load(&path)));
            })
            .expect("start loading a workspace");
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
    let workspace = Workspace::read(path)?;
    workspace.graph.routes().map_err(|e| e.to_string())?;
    let file = path.real().map_err(|e| e.to_string())?;
    let paths = Paths::of(&file, workspace.project.as_deref());
    let cards = last(&file, &workspace.graph).map(Arc::new);
    Ok(Arrival { file, paths, cards })
}
