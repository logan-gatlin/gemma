use super::{
    Editor,
    disk::{blank, closed, plain},
    parcel::{Packing, Parcel},
    projects,
    shoot::{Film, Photo, Shot},
    web::Web,
    worker::{Arrival, Fate, Reply, Worker},
    workspace::Layout,
};
use futures::channel::mpsc::UnboundedReceiver;
use gemma_shared::Stamp;
use gpui::{Context, EntityId, Window};
use std::{
    io,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Operation {
    Open,
    Save(Option<u64>),
    SaveAs(Put),
    Rename(String, Option<u64>, Option<(String, EntityId)>),
}

pub(super) type There = Vec<(PathBuf, Stamp)>;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Failure {
    Exists(There),
    Unloaded,
    Other(String),
}

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Self::Other(match error.kind() {
            io::ErrorKind::PermissionDenied => "You may not write in this folder.".into(),
            io::ErrorKind::IsADirectory => "There is a folder with this name.".into(),
            _ => plain(error).to_string(),
        })
    }
}

#[derive(Clone)]
pub(super) enum Ware {
    Project,
    Picture(Arc<Shot<Photo>>),
    Film(Arc<Shot<Film>>, f64, gemma::Exposure),
    Program(Arc<Parcel>, Packing),
    Page(Arc<Web>),
}

impl PartialEq for Ware {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Project, Self::Project) => true,
            (Self::Picture(a), Self::Picture(b)) => Arc::ptr_eq(a, b),
            (Self::Film(a, t, f), Self::Film(b, s, g)) => Arc::ptr_eq(a, b) && t == s && f == g,
            (Self::Program(a, first), Self::Program(b, second)) => {
                Arc::ptr_eq(a, b) && first == second
            }
            (Self::Page(a), Self::Page(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl std::fmt::Debug for Ware {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        std::mem::discriminant(self).fmt(f)
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct Leash(Arc<AtomicBool>);

impl PartialEq for Leash {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Leash {
    pub fn id(&self) -> usize {
        Arc::as_ptr(&self.0) as usize
    }
    pub fn let_go(&self) {
        self.0.store(true, Ordering::Release);
    }

    pub fn held(&self) -> io::Result<()> {
        match self.0.load(Ordering::Acquire) {
            true => Err(io::Error::other("It was given up.")),
            false => Ok(()),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Put {
    pub ware: Ware,
    pub path: PathBuf,
    pub agreed: There,
    pub leash: Leash,
}

#[cfg(test)]
impl Failure {
    pub fn exists(path: PathBuf) -> Self {
        let stamp = Stamp::entry(&path).unwrap();
        Self::Exists(vec![(path, stamp)])
    }
}

impl Put {
    pub fn new(ware: Ware, path: PathBuf) -> Self {
        Self {
            ware,
            path,
            agreed: vec![],
            leash: Leash::default(),
        }
    }

    pub fn stamp(&self, path: &Path) -> Option<Stamp> {
        let mut agreed = self.agreed.iter();
        let own = agreed.find(|(own, _)| own == path)?;
        Some(own.1.clone())
    }

    fn found(&self) -> io::Result<There> {
        if let Ware::Page(web) = &self.ware {
            return web.found(&self.path);
        }
        match Stamp::entry(&self.path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(vec![]),
            there => Ok(vec![(self.path.clone(), there?)]),
        }
    }

    pub fn failed(&self, error: io::Error) -> Failure {
        if error.kind() != io::ErrorKind::AlreadyExists {
            return error.into();
        }
        match self.found() {
            Ok(found) if !found.is_empty() => Failure::Exists(found),
            Ok(_) => error.into(),
            Err(problem) => problem.into(),
        }
    }

    pub fn look(&self, except: Option<&Path>) -> Result<(), Failure> {
        if !self.path.is_absolute() {
            return Err(Failure::Other("Choose a folder first.".into()));
        }
        closed(&self.path, except, None, Some(self.leash.id()))?;
        let found = self.found()?;
        let there = |path: &Path| found.iter().any(|(found, _)| found == path);
        if let Some((gone, _)) = self.agreed.iter().find(|(path, _)| !there(path)) {
            let name = gone.file_name().unwrap_or_default().display();
            return Err(Failure::Other(format!("{name} is not there any more.")));
        }
        if found != self.agreed {
            return Err(Failure::Exists(found));
        }
        blank(self.path.parent().unwrap_or(&self.path))?;
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Outcome {
    pub operation: Operation,
    pub result: Result<PathBuf, Failure>,
}

pub(super) const UNSTARTED: &str = "Start the project first.";
pub(super) const BUSY: &str = "Another file command is still running.";

#[derive(Default)]
pub(super) struct Files {
    pub running: Option<Operation>,
    pub outcome: Option<Outcome>,
    asked: u64,
}

impl Files {
    pub fn open(&mut self, worker: &Worker) -> Option<u64> {
        self.cancel();
        self.begin(worker, Operation::Open).then(|| {
            self.asked += 1;
            self.asked
        })
    }

    pub fn save(&mut self, worker: &Worker) -> bool {
        self.begin(worker, Operation::Save(None))
    }
    pub fn save_as(&mut self, worker: &Worker, put: Put) -> bool {
        self.begin(worker, Operation::SaveAs(put))
    }

    fn naming(&self) -> Option<&Option<(String, EntityId)>> {
        let done = self.outcome.as_ref().map(|o| &o.operation);
        self.running.iter().chain(done).find_map(|op| match op {
            Operation::Rename(_, _, from) => Some(from),
            _ => None,
        })
    }

    pub fn renaming(&self) -> bool {
        self.naming().is_some()
    }
    pub fn named_in(&self) -> Option<EntityId> {
        self.naming()?.as_ref().map(|(_, id)| *id)
    }

    pub fn cancel(&mut self) {
        if matches!(self.running, Some(Operation::Open)) {
            self.running = None;
            self.asked += 1;
        }
    }

    fn begin(&mut self, worker: &Worker, operation: Operation) -> bool {
        let opens = matches!(operation, Operation::Open);
        let refusal = if worker.file().is_none() && !opens {
            "This project does not come from a file."
        } else if self.running.is_some() {
            BUSY
        } else if worker.waiting() && !opens {
            UNSTARTED
        } else {
            self.running = Some(operation);
            self.outcome = None;
            return true;
        };
        self.outcome = Some(Outcome {
            operation,
            result: Err(Failure::Other(refusal.into())),
        });
        false
    }

    fn finish(&mut self, result: Result<PathBuf, Failure>) {
        if let Some(operation) = self.running.take() {
            self.outcome = Some(Outcome { operation, result });
        }
    }

    pub fn arrive(&mut self, number: u64, result: Result<Arrival, String>) -> Option<Arrival> {
        if number != self.asked {
            return None;
        }
        let file = result.as_ref().map(|arrival| arrival.file.clone());
        self.finish(file.map_err(|error| Failure::Other(error.clone())));
        result.ok()
    }

    pub fn advance(&mut self, worker: &mut Worker, mut layout: impl FnMut() -> Layout) {
        if worker.stands_fast() {
            worker.stand_fast();
            if worker.behind() && worker.can_save() {
                worker.save_workspace(layout());
            }
        }
        if self.running.is_some() || worker.astray() {
            worker.press_on();
        }
        let Some(operation) = &mut self.running else {
            return;
        };
        if worker.moving() || matches!(operation, Operation::Open) {
            return;
        }
        if let Some(result) = worker.moved() {
            if worker.behind() && worker.can_save() {
                worker.save_workspace(layout());
            }
            return self.finish(result.map(|()| active(worker)));
        }
        match operation {
            Operation::Save(change) | Operation::Rename(_, change, _) => {
                match change.map(|c| worker.fate(c)) {
                    Some(Fate::Waiting) => return,
                    Some(Fate::Written) if matches!(operation, Operation::Save(_)) => {
                        return self.finish(Ok(active(worker)));
                    }
                    Some(Fate::Failed(e)) => return self.finish(Err(Failure::Other(e))),
                    _ => (),
                }
            }
            Operation::SaveAs(put) => {
                if let Err(e) = put.leash.held() {
                    return self.finish(Err(e.into()));
                }
            }
            Operation::Open => unreachable!(),
        }
        if !worker.quiet() {
            return;
        }
        if !worker.ready() {
            return self.finish(Err(empty()));
        }
        match operation {
            Operation::Save(_) if worker.workspace_error.is_some() => {
                worker.save_as(Put::new(Ware::Project, active(worker)), layout())
            }
            Operation::SaveAs(put) => worker.save_as(put.clone(), layout()),
            Operation::Rename(..) if let Some(error) = &worker.workspace_error => {
                self.finish(Err(Failure::Other(error.reason().to_owned())))
            }
            Operation::Rename(name, ..) if !worker.behind() => worker.rename(std::mem::take(name)),
            Operation::Save(change) | Operation::Rename(_, change, _) => {
                *change = Some(worker.write(layout()))
            }
            Operation::Open => unreachable!(),
        }
    }
}

fn active(worker: &Worker) -> PathBuf {
    worker.file().map(Path::to_owned).unwrap_or_default()
}

fn empty() -> Failure {
    Failure::Other("The project did not load, so there is nothing to save.".into())
}

impl Editor {
    pub(super) fn open_file(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if let Some(number) = self.files.open(&self.worker) {
            if !self.hidden {
                crate::touch::begin(crate::touch::PROJECT);
            }
            let timer = cx.background_executor().timer(super::disk::TIMEOUT);
            cx.background_executor()
                .spawn(self.worker.open(number, path, timer))
                .detach();
        }
        cx.notify();
    }

    pub(super) fn save_file(&mut self, cx: &mut Context<Self>) {
        if self.files.save(&self.worker) {
            self.advance_files(cx);
        }
        cx.notify();
    }

    pub(super) fn save_file_as(&mut self, put: Put, cx: &mut Context<Self>) {
        if self.files.save_as(&self.worker, put) {
            self.advance_files(cx);
        }
        cx.notify();
    }

    pub(super) fn rename_file(
        &mut self,
        name: String,
        field: Option<EntityId>,
        cx: &mut Context<Self>,
    ) {
        let from = self.file().map(projects::title).zip(field);
        if self
            .files
            .begin(&self.worker, Operation::Rename(name, None, from))
        {
            self.worker.holds = true;
            self.advance_files(cx);
        }
        cx.notify();
    }

    pub(super) fn cancel_open(&mut self, cx: &mut Context<Self>) {
        self.files.cancel();
        cx.notify();
    }

    pub(super) fn file(&self) -> Option<&Path> {
        self.worker.file()
    }

    pub(super) fn unsaved(&self) -> bool {
        self.worker.unsaved()
    }
}

impl Editor {
    pub(super) fn advance_files(&mut self, cx: &mut Context<Self>) {
        let waits = self.worker.stands_fast() || self.worker.astray();
        if self.files.running.is_none() && !waits {
            return;
        }
        let layout = self.layout();
        self.files.advance(&mut self.worker, || layout.clone());
        if self.files.running.is_none() {
            cx.notify();
        }
    }

    pub(super) fn turn_to(
        &mut self,
        arrival: Arrival,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> UnboundedReceiver<Reply> {
        self.close_inspection();
        let (events, kinds) = self.worker.take(arrival);
        self.offered = None;
        self.viewport = Default::default();
        self.canvas.open();
        self.popup = None;
        self.showroom.outdate();
        if self.hidden {
            self.worker.retire();
        } else {
            crate::touch::front(self.worker.owner);
            self.focus.focus(window, cx);
        }
        let change = self.receive(kinds, cx);
        self.show(change, false, window, cx);
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::{
        Pos, Socket, WireSource,
        catalog::Destination,
        disk::rounds::Rounds,
        playback::Command,
        pos,
        sources::Paths,
        worker::{Edit, Edited},
        workspace::{EMPTY, Event},
    };
    use crate::patience::{arrives, pause, poll, soon, until};
    use futures::{FutureExt as _, StreamExt as _};
    use gemma::{Endpoint, Graph};
    use gemma_shared::Real as _;
    use serde_json::{Value, json};
    use std::{
        fs,
        sync::mpsc,
        thread,
        time::{Duration, Instant},
    };

    struct Desk {
        worker: Worker,
        events: UnboundedReceiver<Reply>,
        files: Files,
        layout: Layout,
    }

    impl Desk {
        async fn start(root: &Path) -> Self {
            Self::on(Worker::start_at(Paths { root: root.into() })).await
        }

        async fn at(file: &Path) -> Self {
            Self::on(Worker::start_file(Paths::of(file, None), file.into())).await
        }

        async fn on((worker, events): (Worker, UnboundedReceiver<Reply>)) -> Self {
            let mut desk = Self {
                worker,
                events,
                files: Files::default(),
                layout: Layout::default(),
            };
            desk.settle().await;
            desk
        }

        async fn next(&mut self) -> Reply {
            self.worker.request_view(vec![], None, None);
            soon(self.events.next()).await.expect("worker closed")
        }

        fn take(&mut self, mut reply: Reply) {
            if let Reply::Opened(number, result) = reply {
                if let Some(arrival) = self.files.arrive(number, result) {
                    let (events, kinds) = self.worker.take(arrival);
                    self.events = events;
                    self.take(kinds);
                }
                return;
            }
            let save = matches!(
                &reply,
                Reply::Ready {
                    first_run: true,
                    ..
                } | Reply::Edited(Edited {
                    layout: None,
                    error: None,
                    ..
                })
            );
            if let Reply::Ready {
                workspace: Ok(layout),
                ..
            }
            | Reply::Canvas(layout)
            | Reply::Edited(Edited {
                layout: Some((layout, _)),
                ..
            }) = &mut reply
            {
                self.layout = std::mem::take(layout);
            }
            if let Reply::Failed(error) = &reply {
                panic!("JavaScript stopped: {error}");
            }
            let _ = self.worker.receive(reply);
            if save {
                self.worker.worked();
                self.worker.save_workspace(self.layout.clone());
            }
            self.advance();
        }

        fn advance(&mut self) {
            let layout = self.layout.clone();
            self.files.advance(&mut self.worker, || layout.clone());
        }

        async fn settle(&mut self) {
            loop {
                let stuck =
                    self.worker.workspace_error.is_some() || self.worker.save_error.is_some();
                if self.files.running.is_none()
                    && self.worker.settled()
                    && (stuck || !self.worker.behind())
                {
                    return;
                }
                let reply = self.next().await;
                self.take(reply);
            }
        }

        async fn until(&mut self, done: impl Fn(&Self) -> bool) {
            while !done(self) {
                let reply = self.next().await;
                self.take(reply);
            }
        }

        async fn outcome(&mut self) -> Result<PathBuf, Failure> {
            self.until(|desk| desk.files.outcome.is_some() && !desk.worker.starting())
                .await;
            assert!(self.files.running.is_none());
            self.files.outcome.take().unwrap().result
        }

        fn begin_open(&mut self, path: &Path) {
            let number = self.files.open(&self.worker).unwrap();
            let timer = std::future::pending();
            tokio::spawn(self.worker.open(number, path.into(), timer));
        }

        async fn open(&mut self, path: &Path) -> Result<PathBuf, Failure> {
            self.begin_open(path);
            self.outcome().await
        }

        fn add(&mut self, kind: &str) {
            let edit = Edit::Add(kind.into(), Pos::default());
            self.worker.queue(edit);
        }

        async fn save(&mut self) -> Result<PathBuf, Failure> {
            assert!(self.files.save(&self.worker));
            self.advance();
            self.outcome().await
        }

        fn begin_save_as(&mut self, path: &Path, replace: bool) {
            let mut put = Put::new(Ware::Project, path.to_owned());
            if replace {
                put.agreed = put.found().unwrap_or_default();
            }
            assert!(self.files.save_as(&self.worker, put));
            self.advance();
        }

        async fn save_as(&mut self, path: &Path, replace: bool) -> Result<PathBuf, Failure> {
            self.begin_save_as(path, replace);
            self.outcome().await
        }

        async fn rename(&mut self, name: &str) -> Result<PathBuf, Failure> {
            let op = Operation::Rename(name.into(), None, None);
            assert!(self.files.begin(&self.worker, op));
            self.advance();
            self.outcome().await
        }

        fn set(&mut self, value: i64) {
            self.worker.set_field("g", "value", json!(value));
        }

        fn value(&self) -> i64 {
            self.worker.snapshot.graph.nodes[0].config["value"]
                .as_i64()
                .unwrap()
        }

        fn drag(&mut self) {
            self.turn(0..25);
        }

        async fn drag_past(&mut self, place: Option<f64>) {
            self.drag();
            self.until(|desk| {
                let config = &desk.worker.snapshot.graph.nodes[0].config;
                config.get("at").and_then(Value::as_f64) >= place
            })
            .await;
        }

        fn turn(&mut self, steps: std::ops::Range<i32>) {
            for step in steps {
                let x = f64::from(step) / 4.;
                let event = json!({"gesture":"drag", "begin":step == 0,
                    "binding":"at", "pixels":x, "rules":{"step":1}});
                assert!(
                    self.worker
                        .action("d", crate::editor::worker::EDIT_ACTION, event)
                );
            }
        }

        fn project(&self) -> &str {
            &self.worker.library["gauge"].metadata.name
        }

        async fn rest(&mut self) {
            let nodes = self.worker.snapshot.project.root.join("nodes");
            let file = self.worker.file().map(Path::to_owned);
            let watched = [Some(nodes), file].into_iter().flatten();
            let watched: Vec<_> = watched.map(|path| Rounds::of(&path)).collect();
            let end = Instant::now() + Duration::from_millis(700);
            self.worker.request_view(vec![], None, None);
            while Instant::now() < end {
                let looked = watched.iter().all(|watched| watched.passed() >= 3);
                let over = looked && self.worker.quiet();
                let reply = if over {
                    self.events.next().now_or_never()
                } else {
                    poll(self.events.next()).await
                };
                match reply {
                    Some(reply) => self.take(reply.expect("worker closed")),
                    None if over => return,
                    None => {
                        self.worker.request_view(vec![], None, None);
                    }
                }
            }
        }
    }

    fn folder() -> (tempfile::TempDir, PathBuf) {
        let folder = tempfile::tempdir_in("target").unwrap();
        let root = folder.path().real().unwrap();
        (folder, root)
    }

    fn project(name: &str) -> (tempfile::TempDir, PathBuf) {
        let (folder, root) = folder();
        fs::create_dir(root.join("nodes")).unwrap();
        fs::write(
            root.join("nodes/gauge.js"),
            format!(
                r#"export default class {{
                    static meta = {{ name: {name:?} }};
                    value = 0;
                    static test = 'fields value:number; in value; out value:number';
                    execute({{ value }}) {{ return {{ value }}; }}
                }}"#
            ),
        )
        .unwrap();
        write(&root.join("workspace.json"), 1);
        (folder, root)
    }

    const DIAL: &str = r#"{"nodes":{"d":{"kind":"dial"}}}"#;

    fn dials() -> (tempfile::TempDir, PathBuf) {
        let (folder, root) = folder();
        fs::create_dir(root.join("nodes")).unwrap();
        fs::write(
            root.join("nodes/dial.js"),
            r#"export default class {
                at = 0;
                static test = 'fields at:number; in at; out at:number';
                execute({ at }) { return { at }; }
                display({ at }) { return gp.text("at " + at).edit("at"); }
            }"#,
        )
        .unwrap();
        fs::write(root.join("workspace.json"), DIAL).unwrap();
        (folder, root)
    }

    fn at(path: &Path) -> f64 {
        let settings = &json(path)["nodes"]["d"]["values"];
        settings["at"].as_f64().unwrap_or(0.)
    }

    fn packages() -> (tempfile::TempDir, PathBuf) {
        let (folder, root) = folder();
        let (from, to) = (Path::new("libraries"), root.join("libraries"));
        fs::create_dir(&to).unwrap();
        let mut project = json!({"workspaces": ["libraries/*"]});
        for name in ["basics", "core", "graphics", "signals"] {
            copy(&from.join(name), &to.join(name));
            project["dependencies"][format!("@gemma/{name}")] = json!("workspace:*");
        }
        fs::write(root.join("package.json"), project.to_string()).unwrap();
        (folder, root)
    }

    fn copy(from: &Path, to: &Path) {
        fs::create_dir(to).unwrap();
        for entry in fs::read_dir(from).unwrap() {
            let (from, to) = {
                let entry = entry.unwrap();
                (entry.path(), to.join(entry.file_name()))
            };
            if from.ends_with("node_modules") {
                continue;
            }
            if from.is_dir() {
                copy(&from, &to);
            } else {
                fs::copy(from, to).unwrap();
            }
        }
    }

    fn graph(path: &Path) -> Graph {
        serde_json::from_value(json(path)).unwrap()
    }

    fn text(value: i64) -> String {
        json!({"nodes":{"g":{"kind":"gauge","values":{"value":value}}}}).to_string()
    }

    fn unreadable(value: i64) -> String {
        text(value).replace("\"nodes\"", "\"grid\"")
    }

    fn write(path: &Path, value: i64) {
        fs::write(path, text(value)).unwrap();
    }

    fn json(path: &Path) -> Value {
        serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
    }

    fn value(path: &Path) -> i64 {
        graph(path).nodes[0].config["value"].as_f64().unwrap() as i64
    }

    fn protect(path: &Path, on: bool) {
        let mut rights = fs::metadata(path).unwrap().permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        rights.set_readonly(on);
        fs::set_permissions(path, rights).unwrap();
    }

    #[cfg(unix)]
    fn slow(path: &Path) -> PathBuf {
        let pipe = path.with_extension("pipe");
        let made = std::process::Command::new("mkfifo").arg(&pipe).status();
        assert!(made.unwrap().success());
        let new = path.with_extension("new");
        fs::hard_link(&pipe, &new).unwrap();
        fs::rename(new, path).unwrap();
        pipe
    }

    fn other(reason: &str) -> Result<PathBuf, Failure> {
        Err(Failure::Other(reason.into()))
    }

    #[tokio::test]
    async fn everything_in_a_workspace_survives_save_as_and_open() {
        let (_folder, root) = packages();
        let (_two, two) = project("Two");
        let (first, second) = (root.join("workspace.json"), two.join("Größe 🎛.json"));
        let mut desk = Desk::start(&root).await;
        for kind in [
            "basics#toggle",
            "signals#hold",
            "signals#counter",
            "signals#switch",
            "basics#number",
            "signals#delay",
            "basics#text",
        ] {
            let edit = Edit::Add(format!("@gemma/{kind}"), Pos::default());
            desk.worker.queue(edit);
        }
        desk.settle().await;
        let nodes = &desk.worker.snapshot.graph.nodes;
        let ids: Vec<_> = nodes.iter().map(|node| node.id.clone()).collect();
        let [_, _, mix, boolean, hold, counter, switch, number, _, label] = &ids[..] else {
            panic!("{ids:?}")
        };
        let port = |node: &str, port: &str| Endpoint {
            node: node.into(),
            port: port.into(),
        };
        let connect = |from, to| Edit::Connect(WireSource::Output(from), to);
        let kept = port(hold, "value");
        desk.worker.queue(Edit::Ticks(250));
        for edit in [
            connect(port(boolean, "on"), kept.clone()),
            connect(kept.clone(), port(counter, "trigger")),
            Edit::Disconnect(Socket {
                endpoint: kept,
                input: true,
            }),
            Edit::OpenInput(port(mix, "color")),
            Edit::OpenInput(port(switch, "case")),
            Edit::RemoveInput(port(switch, "case0")),
        ] {
            desk.worker.queue(edit);
        }
        let odd = 0.1 + 0.2;
        desk.worker.set_field(number, "value", json!(odd));
        let words = "Für \"alle\"\n\t🎛 \\ \u{7f}";
        desk.worker.set_field(label, "text", json!(words));
        desk.settle().await;
        let places = ids.iter().enumerate();
        let places = places.map(|(i, id)| (id.clone(), pos(22. * i as f32, -44.5 * i as f32)));
        let mut order = ids.clone();
        order.reverse();
        let view = gemma::View {
            zoom: 0.75,
            center: [12.0, -8.0],
        };
        let layout = Layout::new(&places.collect(), &order, &[], Some(view));
        desk.layout = layout.clone();
        assert_eq!(desk.save().await, Ok(first.clone()));

        let made = desk.worker.snapshot.graph.clone();
        assert_eq!(made.ticks, 250);
        let node = |id: &str| made.nodes.iter().find(|node| node.id == id).unwrap();
        assert!(node(mix).open.contains("color2"));
        assert!(node(switch).open.iter().eq(["case1", "case2"]));
        assert_eq!(node(number).config["value"], json!(odd));
        assert_eq!(node(label).config["text"], json!(words));
        assert_eq!(made.connections.len(), 3);

        assert_eq!(desk.save_as(&second, false).await, Ok(second.clone()));
        let mut elsewhere = json(&second);
        let project = elsewhere.as_object_mut().unwrap().shift_remove("project");
        assert_eq!(project, Some(json!(root)));
        assert_eq!(elsewhere, json(&first));

        let mut desk = Desk::at(&second).await;
        assert!(desk.worker.snapshot.graph.same(&made));
        assert!(desk.layout == layout);
        let written = fs::read_to_string(&second).unwrap();
        assert_eq!(desk.save().await, Ok(second.clone()));
        assert_eq!(fs::read_to_string(&second).unwrap(), written);
        let edit = Edit::Add("@gemma/basics#number".into(), Pos::default());
        desk.worker.queue(edit);
        desk.settle().await;
        assert_eq!(desk.worker.snapshot.graph.nodes.len(), ids.len() + 1);
    }

    #[tokio::test]
    async fn the_start_page_says_why_a_file_does_not_open_and_opens_the_next() {
        let (_folder, root) = project("One");
        let mut desk = Desk::on(Worker::start_scene(EMPTY.into())).await;
        let path = root.join("other.json");
        let node = r#""n":{"kind":"gauge"}"#;
        for (text, reason) in [
            (None, "The file does not exist."),
            (Some(String::new()), "The file is empty."),
            (
                Some(text(5)[..40].into()),
                "The file is damaged: the end is missing in line 1.",
            ),
            (Some("\u{89}PNG".into()), "This is not a project."),
            (Some(r#"{"name":"gemma"}"#.into()), "This is not a project."),
            (
                Some(format!(r#"{{"version":2,{}"#, &text(5)[1..])),
                "It does not fit this version of Gemma: unknown field `version` in line 1.",
            ),
            (
                Some(format!(r#"{{"nodes":{{{node},{node}}}}}"#)),
                "It does not fit this version of Gemma: a second \"n\" in line 1.",
            ),
        ] {
            if let Some(text) = &text {
                fs::write(&path, text).unwrap();
            }
            let Err(Failure::Other(error)) = desk.open(&path).await else {
                panic!("opened {text:?}")
            };
            assert!(error.starts_with(reason), "{error}");
            if let Some(text) = text {
                assert_eq!(fs::read_to_string(&path).unwrap(), text);
            }
        }
        assert_eq!(desk.open(&root).await, other("This is not a file."));
        assert_eq!(desk.worker.file(), None);
        let active = root.join("workspace.json");
        assert_eq!(desk.open(&active).await, Ok(active.clone()));
        assert_eq!((desk.project(), desk.value()), ("One", 1));
        desk.set(7);
        desk.settle().await;
        assert_eq!(value(&active), 7);
    }

    #[tokio::test]
    async fn a_file_opens_after_the_start_page_had_nobody_left_to_answer() {
        let (_folder, root) = project("One");
        let mut desk = Desk::on(Worker::start_scene(EMPTY.into())).await;
        desk.begin_open(&root.join("workspace.json"));
        let opened = loop {
            let reply = desk.next().await;
            match reply {
                Reply::Opened(..) => break reply,
                reply => desk.take(reply),
            }
        };
        desk.events = futures::channel::mpsc::unbounded().1;
        desk.worker.play_or_pause();
        desk.worker.request_view(vec![], None, None);
        until(|| desk.worker.cards().recv().is_err());
        desk.take(opened);
        desk.until(|desk| !desk.worker.starting()).await;
        assert_eq!(desk.value(), 1);
    }

    #[tokio::test]
    async fn only_the_last_file_that_was_asked_for_is_shown() {
        let (_folder, root) = project("One");
        let (first, second) = (root.join("workspace.json"), root.join("second.json"));
        write(&second, 20);
        let mut desk = Desk::on(Worker::start_scene(EMPTY.into())).await;
        desk.begin_open(&first);
        desk.files.cancel();
        assert_eq!(desk.files.running, None);
        desk.begin_open(&first);
        desk.begin_open(&second);
        assert_eq!(desk.outcome().await, Ok(second.clone()));
        assert_eq!((desk.value(), desk.worker.file()), (20, Some(&*second)));
    }

    #[tokio::test]
    async fn a_file_that_cannot_be_written_says_so_and_loses_nothing() {
        let (_folder, root) = project("One");
        let active = root.join("workspace.json");
        let mut desk = Desk::start(&root).await;
        protect(&active, true);
        desk.set(2);
        desk.settle().await;
        let reason = "The file is read-only.";
        assert_eq!(desk.worker.save_error.as_deref(), Some(reason));
        assert!(desk.worker.unsaved());
        assert_eq!(desk.save().await, other(reason));
        assert_eq!(desk.save_as(&active, true).await, other(reason));
        assert_eq!((desk.value(), value(&active)), (2, 1));
        protect(&active, false);
        assert_eq!(desk.save().await, Ok(active.clone()));
        assert_eq!(desk.worker.save_error, None);
        assert!(!desk.worker.unsaved());
        assert_eq!(value(&active), 2);
    }

    #[tokio::test]
    async fn a_project_with_a_change_is_never_turned_away() {
        let (_folder, root) = project("One");
        let mut desk = Desk::start(&root).await;
        assert!(desk.worker.untouched());
        protect(&root.join("workspace.json"), true);
        desk.set(2);
        assert!(!desk.worker.untouched());
        desk.settle().await;
        assert!(!desk.worker.untouched());
    }

    #[tokio::test]
    async fn an_open_file_takes_another_name_and_goes_on_under_it() {
        let (_folder, root) = project("One");
        let [old, taken, new] =
            ["song", "taken", "Night"].map(|n| root.join(n).with_extension("json"));
        write(&old, 1);
        write(&taken, 9);
        let mut desk = Desk::at(&old).await;
        desk.set(2);
        let reason = "There is already one with the name taken.json.";
        assert_eq!(desk.rename("taken").await, other(reason));
        desk.set(3);
        desk.settle().await;
        assert_eq!((value(&old), value(&taken)), (3, 9));
        desk.set(4);
        assert_eq!(desk.rename("Night").await, Ok(new.clone()));
        assert_eq!((value(&new), desk.value(), old.exists()), (4, 4, false));
        desk.set(5);
        desk.settle().await;
        assert_eq!((value(&new), old.exists()), (5, false));
    }

    #[tokio::test]
    async fn what_someone_else_wrote_just_before_a_file_takes_another_name_stays() {
        let (_folder, root) = project("One");
        let [first, second, third] =
            ["song", "Night", "Day"].map(|n| root.join(n).with_extension("json"));
        write(&first, 1);
        let mut desk = Desk::at(&first).await;
        write(&first, 7);
        assert_eq!(desk.rename("Night").await, Ok(second.clone()));
        desk.until(|desk| desk.value() == 7).await;
        assert_eq!(value(&second), 7);
        desk.settle().await;
        fs::write(&second, "{").unwrap();
        assert_eq!(desk.rename("Day").await, Ok(third.clone()));
        desk.set(8);
        desk.until(|desk| desk.worker.workspace_error.is_some())
            .await;
        desk.rest().await;
        assert_eq!(fs::read_to_string(&third).unwrap(), "{");
    }

    #[tokio::test]
    async fn a_save_that_fails_catches_up_without_another_edit() {
        let (_folder, root) = project("One");
        let (first, second) = (root.join("workspace.json"), root.join("second.json"));
        let mut desk = Desk::start(&root).await;
        protect(&first, true);
        desk.set(2);
        desk.set(3);
        desk.settle().await;
        assert!(desk.worker.save_error.is_some());
        protect(&first, false);
        desk.until(|desk| !desk.worker.unsaved()).await;
        assert_eq!(desk.worker.save_error, None);
        assert_eq!(value(&first), 3);

        protect(&first, true);
        desk.set(4);
        desk.settle().await;
        assert!(desk.worker.unsaved());
        assert_eq!(desk.save_as(&second, false).await, Ok(second.clone()));
        protect(&first, false);
        assert!(!desk.worker.unsaved());
        desk.rest().await;
        assert_eq!(desk.worker.save_error, None);
        assert_eq!((value(&first), value(&second)), (3, 4));
    }

    #[tokio::test]
    async fn every_edit_counts_as_unsaved_until_the_file_has_it() {
        let (_folder, root) = project("One");
        let active = root.join("workspace.json");
        let mut desk = Desk::start(&root).await;
        let port = |node: &str| Endpoint {
            node: node.into(),
            port: "value".into(),
        };
        let at = Pos::default();
        for edit in [
            Edit::Ticks(250),
            Edit::Add("gauge".into(), at),
            Edit::Connect(WireSource::Output(port("g")), port("gauge-1")),
            Edit::Disconnect(Socket {
                endpoint: port("gauge-1"),
                input: true,
            }),
            Edit::Set {
                id: "g".into(),
                values: [("value".into(), json!(7))].into(),
                scrub: None,
            },
            Edit::Swap("gauge-1".into(), "gauge".into(), at),
            Edit::Delete(["g".into()].into()),
        ] {
            let before = graph(&active);
            desk.worker.queue(edit);
            desk.until(|desk| !desk.worker.unsaved()).await;
            let after = graph(&active);
            assert_ne!(after, before);
            assert_eq!(after, desk.worker.snapshot.graph);
        }
        desk.worker.queue(Edit::Transport(Command::Pause));
        assert!(!desk.worker.unsaved());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_slow_disk_delays_nothing_but_the_end_of_the_save() {
        let (_folder, root) = project("One");
        let active = root.join("workspace.json");
        let mut desk = Desk::start(&root).await;
        desk.set(2);
        desk.settle().await;
        let text = fs::read_to_string(&active).unwrap();
        let original = root.join("original");
        fs::hard_link(&active, &original).unwrap();
        let pipe = slow(&active);
        for value in 3..6 {
            desk.set(value);
            desk.until(|desk| desk.value() == value).await;
        }
        assert!(desk.files.save(&desk.worker));
        desk.advance();
        desk.rest().await;
        assert!(desk.worker.quiet());
        assert!(desk.worker.unsaved());
        assert_eq!(desk.worker.save_error, None);
        assert_eq!(desk.files.outcome, None);
        fs::rename(original, &active).unwrap();
        fs::write(pipe, text).unwrap();
        assert_eq!(desk.outcome().await, Ok(active.clone()));
        assert!(!desk.worker.unsaved());
        assert_eq!(value(&active), 5);
    }

    #[tokio::test]
    async fn every_command_waits_for_the_end_of_a_drag_and_counts_it_once() {
        let (_folder, root) = dials();
        let (first, second) = (root.join("workspace.json"), root.join("second.json"));
        let mut desk = Desk::start(&root).await;
        let mut held = 0.;
        let (mut here, mut there) = (&first, &second);
        for done in [None, Some(0.25), Some(6.)] {
            desk.drag_past(done.map(|done| held + done)).await;
            assert_eq!(desk.save().await, Ok(here.clone()));
            assert_eq!(at(here), held + 6.);
            desk.drag_past(done.map(|done| held + 6. + done)).await;
            assert_eq!(desk.save_as(there, true).await, Ok(there.clone()));
            assert!([held + 6., held + 12.].contains(&at(here)));
            assert_eq!(at(there), held + 12.);
            assert!(!desk.worker.unsaved());
            held += 12.;
            (here, there) = (there, here);
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_save_that_is_under_way_never_reaches_a_file_that_was_left() {
        let (_folder, root) = dials();
        let (first, second) = (root.join("workspace.json"), root.join("second.json"));
        let mut desk = Desk::start(&root).await;
        let pipe = slow(&first);
        desk.drag();
        desk.until(|desk| desk.worker.quiet()).await;
        fs::write(&pipe, DIAL).unwrap();
        desk.rest().await;
        assert!(desk.worker.unsaved());
        assert_eq!(desk.save_as(&second, false).await, Ok(second.clone()));
        assert!(!desk.worker.unsaved());
        assert_eq!(at(&second), 6.);
        let copy = root.join("copy");
        fs::write(&copy, DIAL).unwrap();
        fs::rename(&copy, &first).unwrap();
        fs::write(&pipe, DIAL).unwrap();
        desk.rest().await;
        assert_eq!(fs::read_to_string(&first).unwrap(), DIAL);
    }

    #[tokio::test]
    async fn after_save_as_changes_only_go_to_the_new_file() {
        let (_folder, root) = project("One");
        let (first, second) = (root.join("workspace.json"), root.join("second.json"));
        let mut desk = Desk::start(&root).await;
        desk.set(2);
        assert_eq!(desk.save_as(&second, false).await, Ok(second.clone()));
        assert_eq!(desk.worker.file(), Some(&*second));
        assert!(!desk.worker.unsaved());
        assert_eq!(value(&second), 2);
        assert_eq!(json(&second).get("project"), None);
        let left = fs::read_to_string(&first).unwrap();
        desk.set(3);
        desk.settle().await;
        desk.rest().await;
        assert_eq!(fs::read_to_string(&first).unwrap(), left);
        assert_eq!(value(&second), 3);
        write(&first, 50);
        desk.rest().await;
        assert_eq!((desk.value(), value(&second)), (3, 3));
        write(&second, 4);
        desk.until(|desk| desk.value() == 4).await;
        desk.set(5);
        desk.settle().await;
        assert_eq!((value(&first), value(&second)), (50, 5));
        assert_eq!(Desk::start(&root).await.value(), 50);
    }

    async fn edit_while_moving(desk: &mut Desk, value: i64) -> Reply {
        let mut answer = None;
        desk.set(value);
        while answer.is_none() || desk.value() != value {
            match desk.next().await {
                reply @ Reply::Disk(_, Event::Created(_)) => answer = Some(reply),
                reply => desk.take(reply),
            }
        }
        assert!(desk.worker.unsaved());
        assert!(desk.files.running.is_some());
        answer.unwrap()
    }

    #[tokio::test]
    async fn changes_during_save_as_go_to_the_file_that_is_active_afterwards() {
        let (_folder, root) = project("One");
        let (first, second) = (root.join("workspace.json"), root.join("second.json"));
        let mut desk = Desk::start(&root).await;
        desk.begin_save_as(&second, false);
        let answer = edit_while_moving(&mut desk, 2).await;
        desk.take(answer);
        assert_eq!(desk.outcome().await, Ok(second.clone()));
        desk.settle().await;
        assert_eq!((value(&first), value(&second)), (1, 2));

        let missing = root.join("missing/third.json");
        desk.begin_save_as(&missing, false);
        let answer = edit_while_moving(&mut desk, 3).await;
        desk.take(answer);
        let reason = format!(
            "The folder {} does not exist.",
            root.join("missing").display()
        );
        assert_eq!(desk.outcome().await, other(&reason));
        desk.settle().await;
        assert_eq!(desk.worker.file(), Some(&*second));
        assert_eq!((desk.value(), value(&second)), (3, 3));
        assert!(!desk.worker.unsaved());

        for (path, theirs) in [(&missing, 40), (&first, 50)] {
            write(&second, theirs);
            let news = loop {
                match desk.next().await {
                    reply @ Reply::Disk(_, Event::Changed(_)) => break reply,
                    reply => desk.take(reply),
                }
            };
            desk.begin_save_as(path, true);
            desk.take(news);
            let answer = edit_while_moving(&mut desk, 45).await;
            desk.take(answer);
            assert_eq!(desk.outcome().await.is_ok(), path == &first);
            desk.rest().await;
            assert_eq!((desk.value(), value(&second)), (45, theirs));
        }
        assert_eq!((desk.worker.file(), value(&first)), (Some(&*first), 45));

        desk.begin_save_as(&second, true);
        let _ = edit_while_moving(&mut desk, 60).await;
        desk.worker.leave(false)();
        assert_eq!((value(&first), value(&second)), (45, 60));
    }

    #[tokio::test]
    async fn save_as_in_the_projects_folder_makes_a_project_that_stands_alone() {
        let home = crate::editor::projects::home::tests::shared();
        let (folder, root) = project("One");
        let first = root.join("workspace.json");
        let mut desk = Desk::start(&root).await;
        desk.set(2);
        desk.begin_save_as(&home.join("Alone.json"), false);
        desk.set(3);
        let alone = home.join("Alone");
        let second = alone.join("workspace.json");
        assert_eq!(desk.outcome().await, Ok(second.clone()));
        desk.settle().await;
        let text = fs::read_to_string(&second).unwrap();
        assert!(!text.contains("\"project\""), "{text}");
        assert_eq!(desk.worker.snapshot.project.root, alone);
        assert_eq!(value(&second), 3);
        desk.set(4);
        desk.settle().await;
        assert_eq!(value(&second), 4);
        assert_ne!(value(&first), 4);
        let again = desk.save_as(&home.join("Alone"), true).await;
        assert!(matches!(again, Err(Failure::Other(_))), "{again:?}");
        assert_eq!(desk.worker.file(), Some(&*second));

        drop(desk);
        drop(folder);
        let moved = home.join("Still alone");
        gemma_shared::system::rename(&alone, &moved).unwrap();
        let desk = Desk::at(&moved.join("workspace.json")).await;
        assert_eq!((desk.project(), desk.value()), ("One", 4));
        let kinds = desk.worker.library.values().map(|kind| kind.stem.as_str());
        assert!(kinds.into_iter().any(|kind| kind == "@gemma/signals#hold"));
    }

    #[tokio::test]
    async fn save_as_goes_on_with_the_same_engine_in_the_new_folder() {
        let home = crate::editor::projects::home::tests::shared();
        let (_folder, root) = project("One");
        let log = root.join("log");
        let code = |name: &str| {
            format!(
                r#"import {{ appendFileSync }} from "node:fs";
                export default class {{
                    static meta = {{ name: {name:?} }};
                    value = 0;
                    static test = 'fields value:number; in value';
                    execute() {{
                        if (!this.started) appendFileSync({log:?}, "on ");
                        this.started = true;
                        return undefined;
                    }}
                }}"#
            )
        };
        fs::write(root.join("nodes/gauge.js"), code("One")).unwrap();
        let mut desk = Desk::start(&root).await;
        desk.rest().await;
        let own = home.join("Same engine");
        desk.save_as(&own, false).await.unwrap();
        desk.settle().await;
        desk.rest().await;
        assert_eq!(fs::read_to_string(&log).unwrap(), "on ");
        fs::write(own.join("nodes/gauge.js"), code("Two")).unwrap();
        desk.until(|desk| {
            let mut kinds = desk.worker.library.values();
            kinds.any(|kind| kind.metadata.name == "Two")
        })
        .await;
        assert!(desk.worker.sound());
    }

    #[tokio::test]
    async fn save_as_does_not_wait_for_packages_that_never_arrive() {
        let home = crate::editor::projects::home::tests::shared();
        let (_folder, root) = project("One");
        let mut desk = Desk::start(&root).await;
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let far = format!("http://{}/far.tgz", server.local_addr().unwrap());
        let wanted = json!({ "dependencies": { "far": far } });
        fs::write(root.join("package.json"), wanted.to_string()).unwrap();
        let lock = json!({
            "lockfileVersion": 1,
            "workspaces": { "": wanted },
            "packages": { "far": [format!("far@{far}"), {}, ""] },
        });
        fs::write(root.join("bun.lock"), lock.to_string()).unwrap();
        let own = desk.save_as(&home.join("No packages"), false).await;
        let (caller, calls) = mpsc::channel();
        thread::spawn(move || caller.send(server.accept().unwrap()));
        let _silent = arrives(&calls);
        desk.set(7);
        desk.settle().await;
        assert_eq!(value(&own.unwrap()), 7);
    }

    #[tokio::test]
    async fn a_project_whose_folder_is_gone_goes_on_under_another_name() {
        let home = crate::editor::projects::home::tests::shared();
        let (folder, root) = project("One");
        let mut desk = Desk::start(&root).await;
        drop(folder);
        desk.set(5);
        let rescued = home.join("Rescued/workspace.json");
        let made = desk.save_as(&home.join("Rescued"), false).await;
        assert_eq!(made, Ok(rescued.clone()));
        desk.settle().await;
        assert_eq!((desk.project(), desk.value()), ("One", 5));
        assert_eq!(value(&rescued), 5);
    }

    #[tokio::test]
    async fn a_project_runs_on_while_its_folder_gets_another_name() {
        let home = crate::editor::projects::home::tests::shared();
        let [old, new] = ["Runs on", "Ran on"].map(|name| home.join(name));
        fs::create_dir_all(old.join("nodes")).unwrap();
        fs::create_dir(old.join("modules")).unwrap();
        let more = "export { version } from './deep.js'; export const more = 1;";
        fs::write(old.join("modules/more.js"), more).unwrap();
        fs::write(old.join("modules/deep.js"), "export const version = 1;").unwrap();
        fs::write(old.join("nodes/note.txt"), "here").unwrap();
        fs::write(old.join("nodes/log.txt"), "").unwrap();
        let code = |name: &str| {
            format!(
                r#"import {{ appendFileSync, readFileSync }} from "node:fs";
                import {{ version }} from "../modules/more.js";
                export default class {{
                    static meta = {{ name: {name:?} }};
                    value = 0;
                    static test = 'fields value:number; in value; out note:string';
                    execute() {{
                        if (!this.note) appendFileSync("nodes/log.txt", `${{version}}\n`);
                        this.note = readFileSync("nodes/note.txt", "utf8");
                        return {{ note: this.note }};
                    }}
                }}"#
            )
        };
        fs::write(old.join("nodes/gauge.js"), code("One")).unwrap();
        write(&old.join("workspace.json"), 1);
        let mut desk = Desk::start(&old).await;
        desk.rest().await;
        desk.set(2);
        let file = new.join("workspace.json");
        assert_eq!(desk.rename("Ran on").await, Ok(file.clone()));
        desk.settle().await;
        assert_eq!(desk.worker.snapshot.project.root, new);
        assert_eq!((desk.value(), value(&file), old.exists()), (2, 2, false));
        desk.rest().await;
        let log = || fs::read_to_string(new.join("nodes/log.txt")).unwrap();
        assert_eq!(log(), "1\n");
        fs::write(new.join("nodes/gauge.js"), code("Two")).unwrap();
        desk.until(|desk| {
            let mut kinds = desk.worker.library.values();
            kinds.any(|kind| kind.metadata.name == "Two")
        })
        .await;
        desk.settle().await;
        assert_eq!(desk.worker.reload_error, None);
        assert_eq!(desk.worker.previews.errors.len(), 0);
        fs::write(new.join("modules/deep.js"), "export const version = 2;").unwrap();
        while !log().ends_with("2\n") {
            desk.rest().await;
        }
        assert_eq!((desk.value(), desk.worker.sound()), (2, true));
        assert_eq!(desk.save().await, Ok(file));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_copy_takes_pictures_along_and_points_to_other_files() {
        use std::os::unix::fs::symlink;
        let home = crate::editor::projects::home::tests::shared();
        let (_folder, root) = packages();
        let picture = fs::read("tests/images/cutout.png").unwrap();
        for file in ["assets/a.png", ".private/a.png"] {
            let path = root.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, &picture).unwrap();
        }
        let outside = tempfile::tempdir_in("target").unwrap();
        let away = outside.path().real().unwrap().join("a.png");
        fs::write(&away, &picture).unwrap();
        symlink(&away, root.join("assets/link.png")).unwrap();
        let away = away.to_str().unwrap();
        let hidden = root.join(".private/a.png");
        let paths = [
            ("assets/a.png", "assets/a.png"),
            ("assets/link.png", "assets/link.png"),
            (".private/a.png", hidden.to_str().unwrap()),
            ("gone.png", "gone.png"),
            (away, away),
        ];
        let node = |(place, (path, _)): (usize, &(&str, &str))| {
            let node = json!({"kind": "@gemma/graphics#image", "values": {"file": path}});
            (format!("image-{place}"), node)
        };
        let mut nodes: Value = paths.iter().enumerate().map(node).collect();
        let text = json!({"text": ".private/a.png"});
        nodes["text"] = json!({"kind": "@gemma/basics#text", "values": text});
        let graph = json!({"nodes": nodes});
        fs::write(root.join("workspace.json"), graph.to_string()).unwrap();
        let mut desk = Desk::start(&root).await;
        assert_eq!(desk.worker.workspace_error, None);
        let made = desk.save_as(&home.join("Asked"), false).await;
        let own = home.join("Asked");
        assert_eq!(made, Ok(own.join("workspace.json")));
        desk.settle().await;
        let nodes = &desk.worker.snapshot.graph.nodes;
        assert_eq!(nodes[2].config["file"], hidden.to_str().unwrap());

        assert_eq!(fs::read(own.join("assets/a.png")).unwrap(), picture);
        assert!(!own.join(".private").exists());
        let saved = json(&own.join("workspace.json"));
        let nodes = &saved["nodes"];
        for (place, (_, path)) in paths.iter().enumerate() {
            assert_eq!(&nodes[format!("image-{place}")]["values"]["file"], path);
        }
        assert_eq!(nodes["text"]["values"], text);
    }

    #[tokio::test]
    async fn save_as_replaces_nothing_without_an_agreement() {
        let (_folder, root) = project("One");
        let active = root.join("workspace.json");
        let mut desk = Desk::start(&root).await;
        desk.set(2);
        desk.settle().await;
        let taken = root.join("notes.json");
        fs::write(&taken, "Not a workspace").unwrap();
        let exists = |path: &Path| Err(Failure::exists(path.into()));
        assert_eq!(desk.save_as(&taken, false).await, exists(&taken));
        assert_eq!(fs::read_to_string(&taken).unwrap(), "Not a workspace");
        assert_eq!(desk.worker.file(), Some(&*active));
        let mut put = Put::new(Ware::Project, taken.clone());
        put.agreed = put.found().unwrap_or_default();
        fs::write(&taken, "Written meanwhile").unwrap();
        assert!(desk.files.save_as(&desk.worker, put));
        desk.advance();
        assert_eq!(desk.outcome().await, exists(&taken));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            fs::set_permissions(&taken, fs::Permissions::from_mode(0o640)).unwrap();
        }
        assert_eq!(desk.save_as(&taken, true).await, Ok(taken.clone()));
        assert_eq!((value(&active), value(&taken)), (2, 2));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(&taken), 0o640);
            let usual = root.join("usual");
            fs::write(&usual, "").unwrap();
            let new = root.join("new.json");
            assert_eq!(desk.save_as(&new, false).await, Ok(new.clone()));
            assert_eq!(mode(&new), mode(&usual));
        }

        let loud = root.join("LOUD.JSON");
        assert_eq!(desk.save_as(&loud, false).await, Ok(loud.clone()));
        fs::create_dir(root.join("folder.json")).unwrap();
        for folder in ["nodes", "folder.json"] {
            assert_eq!(
                desk.save_as(&root.join(folder), true).await,
                other("There is a folder with this name.")
            );
        }
        #[cfg(unix)]
        {
            let link = root.join("link.json");
            std::os::unix::fs::symlink(root.join("nowhere.json"), &link).unwrap();
            let lost = "This name is a link that leads nowhere.";
            assert_eq!(desk.save_as(&link, true).await, other(lost));
            assert!(!root.join("nowhere.json").exists());
        }
        #[cfg(target_os = "linux")]
        {
            let result = desk.save_as(Path::new("/proc/beat"), false).await;
            assert_eq!(result, other("No such file or directory"));
        }
        assert_eq!(desk.worker.file(), Some(&*loud));
        let mut names: Vec<_> = fs::read_dir(&root)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter(|name| name.starts_with('.'))
            .collect();
        names.sort();
        assert_eq!(names, Vec::<String>::new());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn an_open_file_keeps_its_name_and_its_place_behind_a_link() {
        let (_folder, root) = project("One");
        let (_files, files) = folder();
        let real = files.join("notes.txt");
        fs::write(
            &real,
            text(20).replacen('{', &format!("{{\"project\":{root:?},"), 1),
        )
        .unwrap();
        let path = root.join("link");
        std::os::unix::fs::symlink(&real, &path).unwrap();
        let mut desk = Desk::at(&path).await;
        desk.set(21);
        assert_eq!(desk.save().await, Ok(real.clone()));
        assert_eq!(value(&real), 21);
        assert_eq!(json(&real)["project"], json!(root));
        for broken in ["{", "[]"] {
            fs::write(&real, broken).unwrap();
            desk.until(|desk| desk.worker.workspace_error.is_some())
                .await;
            desk.set(22);
            desk.settle().await;
            let exists = Err(Failure::exists(real.clone()));
            assert_eq!(desk.save().await, exists);
            assert_eq!(fs::read_to_string(&real).unwrap(), broken);
            assert_eq!(desk.save_as(&real, true).await, Ok(real.clone()));
            assert!(desk.worker.workspace_error.is_none());
            assert_eq!((desk.value(), value(&real)), (22, 22));
        }
        assert_eq!(json(&real)["project"], json!(root));
        assert_eq!(fs::read_link(&path).unwrap(), real);
        let names: Vec<_> = fs::read_dir(&files)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, ["notes.txt"]);
    }

    #[tokio::test]
    async fn save_writes_a_removed_file_again() {
        let (_folder, root) = project("One");
        let active = root.join("workspace.json");
        let mut desk = Desk::start(&root).await;
        assert_eq!(desk.save().await, Ok(active.clone()));
        assert_ne!(fs::read_to_string(&active).unwrap(), text(1));
        fs::remove_file(&active).unwrap();
        desk.until(|desk| desk.worker.workspace_error.is_some())
            .await;
        desk.set(2);
        desk.settle().await;
        assert!(desk.worker.unsaved());
        assert!(!active.exists());
        assert_eq!(desk.save().await, Ok(active.clone()));
        assert!(!desk.worker.unsaved());
        assert_eq!(value(&active), 2);
        desk.set(3);
        desk.settle().await;
        assert_eq!(value(&active), 3);
        write(&active, 4);
        desk.until(|desk| desk.value() == 4).await;
    }

    #[tokio::test]
    async fn what_is_not_saved_stays_when_the_file_comes_back_or_is_another() {
        let (_folder, root) = project("One");
        let [active, aside] = ["workspace.json", "aside.json"].map(|name| root.join(name));
        let mut desk = Desk::start(&root).await;
        protect(&active, true);
        desk.set(2);
        desk.settle().await;
        fs::rename(&active, &aside).unwrap();
        desk.until(|desk| desk.worker.removed()).await;
        fs::rename(&aside, &active).unwrap();
        desk.until(|desk| desk.worker.workspace_error.is_none())
            .await;
        desk.settle().await;
        assert_eq!((desk.value(), value(&active)), (2, 1));
        assert!(desk.worker.stake().is_some());
        protect(&active, false);
        desk.until(|desk| !desk.worker.unsaved()).await;
        assert_eq!((desk.worker.stake(), value(&active)), (None, 2));

        protect(&active, true);
        desk.set(3);
        desk.settle().await;
        write(&aside, 50);
        protect(&active, false);
        fs::rename(&aside, &active).unwrap();
        desk.until(|desk| desk.worker.clashes()).await;
        desk.rest().await;
        assert_eq!((desk.value(), value(&active)), (3, 50));
        assert!(desk.worker.stake().is_some());
        let exists = Err(Failure::exists(active.clone()));
        assert_eq!(desk.save().await, exists);
        assert_eq!(desk.save_as(&active, true).await, Ok(active.clone()));
        assert_eq!((desk.worker.stake(), value(&active)), (None, 3));
    }

    #[tokio::test]
    async fn nothing_writes_over_a_file_that_did_not_load_at_the_start() {
        let torn = r#"{"nodes":{"c":{"kind":"gauge","inputs":{"value":"a.b"}}}}"#;
        for (original, reason) in [
            (&b""[..], "The file is empty"),
            (br#"{"nodes":"#, "The file is damaged"),
            (br#"{"name":"gemma"}"#, "This is not a project"),
            (b"\xff", "This is not a project"),
            (torn.as_bytes(), "It does not fit"),
        ] {
            let (_folder, root) = project("One");
            let active = root.join("workspace.json");
            fs::write(&active, original).unwrap();
            let mut desk = Desk::start(&root).await;
            let error = desk
                .worker
                .workspace_error
                .as_ref()
                .unwrap()
                .reason()
                .to_owned();
            assert!(error.starts_with(reason), "{error}");
            assert!(desk.worker.ready() && desk.worker.never_loaded(), "{error}");
            assert!(!desk.worker.unsaved(), "{error}");
            desk.worker.save_workspace(desk.layout.clone());
            assert!(!desk.worker.unsaved(), "{error}");
            assert_eq!(desk.save().await, Err(Failure::Unloaded), "{error}");
            for name in ["workspace.json", "nodes/../workspace.json"] {
                for replace in [false, true] {
                    let result = desk.save_as(&root.join(name), replace).await;
                    assert_eq!(result, Err(Failure::Unloaded), "{error} {name} {replace}");
                }
            }
            assert_eq!(desk.worker.file(), Some(&*active));
            assert!(
                desk.worker.never_loaded() && !desk.worker.unsaved(),
                "{error}"
            );
            desk.worker.write(desk.layout.clone());
            desk.worker.leave(false)();
            assert_eq!(fs::read(&active).unwrap(), original, "{error}");
            assert_eq!(fs::read_dir(&root).unwrap().count(), 2, "{error}");
        }
    }

    #[tokio::test]
    async fn a_project_from_elsewhere_runs_only_after_the_answer() {
        let (_folder, root) = project("One");
        let away = tempfile::tempdir().unwrap();
        let folder = away.path().real().unwrap();
        let (file, ran) = (folder.join("workspace.json"), folder.join("ran"));
        fs::create_dir(folder.join("nodes")).unwrap();
        let gauge = fs::read_to_string(root.join("nodes/gauge.js")).unwrap();
        let writes = format!("require('fs').writeFileSync({ran:?}, '');\n{gauge}");
        fs::write(folder.join("nodes/gauge.js"), writes).unwrap();
        let graph = json!({"nodes": {"g": {"kind": "gauge"}}});
        fs::write(&file, graph.to_string()).unwrap();
        fs::write(folder.join("bun.lock"), "{}").unwrap();
        let mut desk = Desk::start(&root).await;
        desk.open(&file).await.unwrap();
        assert!(desk.worker.waiting() && desk.worker.sketched());
        desk.worker.play_or_pause();
        desk.worker.wake();
        assert!(!desk.files.save(&desk.worker));
        pause(300);
        let refused = [
            gemma::Project::restore(&folder).is_err(),
            gemma::Engine::in_project(&folder, "", None).is_err(),
            crate::editor::load_project(file.clone(), None).is_err(),
        ];
        assert_eq!(refused, [true; 3]);
        assert!(!ran.exists() && !desk.worker.unsaved());
        assert!(desk.worker.answer().is_none());
        desk.settle().await;
        assert!(ran.exists());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn no_link_leads_around_the_guard_of_a_file_that_did_not_load() {
        use std::os::unix::fs::symlink;
        let (_folder, root) = project("One");
        let (active, real) = (root.join("workspace.json"), root.join("real.json"));
        fs::write(&active, unreadable(1)).unwrap();
        fs::rename(&active, &real).unwrap();
        symlink("real.json", &active).unwrap();
        symlink(&active, root.join("link.json")).unwrap();
        symlink(&root, root.join("again")).unwrap();
        fs::hard_link(&real, root.join("hard.json")).unwrap();
        let original = fs::read(&real).unwrap();
        let mut desk = Desk::start(&root).await;
        for name in [
            "workspace.json",
            "real.json",
            "link.json",
            "again/workspace.json",
            "hard.json",
        ] {
            for replace in [false, true] {
                let result = desk.save_as(&root.join(name), replace).await;
                assert_eq!(result, Err(Failure::Unloaded), "{name} {replace}");
            }
        }
        drop(desk);
        assert_eq!(fs::read(&real).unwrap(), original);
        assert!(active.is_symlink());
    }

    #[tokio::test]
    async fn edits_beside_a_file_that_did_not_load_can_go_to_another_one() {
        let (_folder, root) = project("One");
        let (active, rescue) = (root.join("workspace.json"), root.join("rescue.json"));
        fs::write(&active, unreadable(1)).unwrap();
        let mut desk = Desk::start(&root).await;

        desk.add("gauge");
        assert!(desk.worker.unsaved());
        desk.settle().await;
        assert!(desk.worker.unsaved());
        let id = desk.worker.snapshot.graph.nodes[0].id.clone();
        desk.worker.queue(Edit::Delete([id].into()));
        desk.settle().await;
        assert!(!desk.worker.unsaved());
        desk.worker.queue(Edit::Ticks(250));
        desk.add("gauge");
        desk.settle().await;
        let made = desk.worker.snapshot.graph.clone();

        assert_eq!(desk.save().await, Err(Failure::Unloaded));
        assert_eq!(desk.save_as(&active, true).await, Err(Failure::Unloaded));
        assert!(desk.worker.never_loaded() && desk.worker.unsaved());
        assert_eq!(desk.worker.snapshot.graph, made);

        assert_eq!(desk.save_as(&rescue, false).await, Ok(rescue.clone()));
        assert!(!desk.worker.never_loaded() && !desk.worker.unsaved());
        assert_eq!(graph(&rescue), made);
        let id = made.nodes[0].id.as_str();
        desk.worker.set_field(id, "value", json!(7));
        desk.settle().await;
        assert_eq!(value(&rescue), 7);
        assert_eq!(fs::read_to_string(&active).unwrap(), unreadable(1));
        write(&active, 1);
        desk.rest().await;
        assert_eq!((desk.value(), value(&rescue)), (7, 7));
    }

    #[tokio::test]
    async fn a_file_that_did_not_load_comes_back_as_soon_as_it_can() {
        let (_folder, root) = project("One");
        let active = root.join("workspace.json");
        let old = fs::read_to_string(&active).unwrap();
        fs::write(&active, "{").unwrap();
        let code = fs::read_to_string(root.join("nodes/gauge.js")).unwrap();
        let mut desk = Desk::start(&root).await;
        assert_eq!(desk.save_as(&active, true).await, Err(Failure::Unloaded));
        fs::write(root.join("nodes/spare.js"), &code).unwrap();
        let spare = |desk: &Desk| desk.worker.library.values().any(|t| t.stem == "spare");
        desk.until(spare).await;
        desk.settle().await;
        assert!(desk.worker.never_loaded() && !desk.worker.unsaved());

        fs::write(&active, &old).unwrap();
        desk.until(|desk| !desk.worker.never_loaded()).await;
        desk.settle().await;
        assert!(desk.worker.sound() && !desk.worker.unsaved());
        assert_eq!(desk.value(), 1);
        assert_eq!(fs::read_to_string(&active).unwrap(), old);
        desk.set(5);
        desk.settle().await;
        assert_eq!(value(&active), 5);

        fs::write(&active, "{").unwrap();
        desk.until(|desk| desk.worker.workspace_error.is_some())
            .await;
        desk.set(6);
        desk.settle().await;
        assert!(!desk.worker.never_loaded() && desk.worker.unsaved());
        assert_eq!(desk.save().await, Err(Failure::exists(active.clone())));
        assert_eq!(fs::read_to_string(&active).unwrap(), "{");
        assert_eq!(desk.save_as(&active, true).await, Ok(active.clone()));
        assert_eq!(value(&active), 6);
    }

    #[tokio::test]
    async fn a_repaired_file_does_not_take_away_what_was_made_beside_it() {
        let (_folder, root) = project("One");
        let active = root.join("workspace.json");
        let old = fs::read_to_string(&active).unwrap();
        fs::write(&active, "{").unwrap();
        let mut desk = Desk::start(&root).await;
        desk.worker.queue(Edit::Add("gauge".into(), Pos::default()));
        desk.until(|desk| desk.worker.unsaved()).await;
        desk.settle().await;
        fs::write(&active, &old).unwrap();
        desk.until(|desk| desk.worker.clashes()).await;
        desk.settle().await;
        assert_eq!(desk.worker.snapshot.graph.nodes[0].id, "gauge-1");
        assert_eq!(desk.save_as(&active, true).await, Err(Failure::Unloaded));
        assert!(desk.save_as(&root.join("beside.json"), false).await.is_ok());
        assert_eq!(fs::read_to_string(&active).unwrap(), old);
    }

    #[tokio::test]
    async fn a_file_that_did_not_load_leaves_its_name_when_it_is_removed() {
        let (_folder, root) = project("One");
        let active = root.join("workspace.json");
        fs::write(&active, "{").unwrap();
        let mut desk = Desk::start(&root).await;
        fs::remove_file(&active).unwrap();
        desk.until(|desk| {
            let error = desk.worker.workspace_error.as_ref();
            error.is_some_and(|error| error.reason() == "The file was removed.")
        })
        .await;
        assert!(desk.worker.never_loaded() && !desk.worker.unsaved());
        assert_eq!(desk.save().await, Ok(active.clone()));
        assert!(!desk.worker.never_loaded());
        desk.add("gauge");
        desk.settle().await;
        assert_eq!(graph(&active), desk.worker.snapshot.graph);
    }

    #[tokio::test]
    async fn an_empty_or_new_workspace_is_saved_like_any_other() {
        let empty = r#"{"nodes":{}}"#;
        for contents in [Some(empty), None] {
            let (_folder, root) = project("One");
            let active = root.join("workspace.json");
            match contents {
                Some(text) => fs::write(&active, text).unwrap(),
                None => fs::remove_file(&active).unwrap(),
            }
            let mut desk = Desk::start(&root).await;
            let nodes = desk.worker.snapshot.graph.nodes.len();
            assert_eq!(nodes, if contents.is_some() { 0 } else { 3 });
            assert!(desk.worker.sound() && !desk.worker.never_loaded());
            assert!(!desk.worker.unsaved());
            assert_eq!(desk.save().await, Ok(active.clone()));
            desk.add("gauge");
            desk.settle().await;
            assert!(!desk.worker.unsaved());
            assert_eq!(graph(&active), desk.worker.snapshot.graph);
            assert_eq!(desk.save_as(&active, true).await, Ok(active));
        }
    }

    #[tokio::test]
    async fn an_edit_from_outside_comes_before_a_save() {
        let (_folder, root) = project("One");
        let active = root.join("workspace.json");
        let mut desk = Desk::start(&root).await;
        for round in 0..6 {
            write(&active, 100 + round);
            pause(12 * round as u64);
            assert_eq!(desk.save().await, Ok(active.clone()));
            desk.settle().await;
            assert_eq!(desk.value(), 100 + round);
            assert_eq!(value(&active), 100 + round);
        }
    }

    fn at_home(desk: &Desk, root: &Path) {
        let project = &desk.worker.snapshot.project;
        assert_eq!(project.root, root);
        assert_eq!(project.nodes["gauge"], root.join("nodes/gauge.js"));
    }

    #[tokio::test]
    async fn starting_beside_a_file_from_another_project_brings_that_project() {
        let (_one, one) = project("One");
        let (_bare, bare) = folder();
        let (_two, two) = project("Two");
        let mut desk = Desk::start(&one).await;
        at_home(&desk, &one);
        for (folder, replace) in [(&bare, false), (&two, true)] {
            let file = folder.join("workspace.json");
            assert_eq!(desk.save_as(&file, replace).await, Ok(file.clone()));
        }
        let untouched = fs::read(two.join("nodes/gauge.js")).unwrap();
        for (number, folder) in [(10, &bare), (20, &two)] {
            let file = folder.join("workspace.json");
            let mut desk = Desk::start(folder).await;
            assert_eq!(desk.worker.workspace_error, None);
            assert_eq!(desk.worker.reload_error, None);
            assert_eq!((desk.project(), desk.value()), ("One", 1));
            assert_eq!(desk.worker.file(), Some(&*file));
            at_home(&desk, &one);

            desk.set(number);
            desk.settle().await;
            assert_eq!(
                (value(&file), value(&one.join("workspace.json"))),
                (number, 1)
            );
            assert_eq!(json(&file)["project"], json!(one));

            let next = folder.join("next.json");
            assert_eq!(desk.save_as(&next, false).await, Ok(next.clone()));
            assert_eq!(json(&next)["project"], json!(one));
            if folder == &bare {
                continue;
            }

            let source = &*desk.worker.library["gauge"].source;
            let named = |name: &str| source.replace("One", name);
            let (applied, edited) = (named("Applied"), named("Edited"));
            let gauge = &desk.worker.library["gauge"];
            let gauge = Destination::of(gauge, &desk.worker.snapshot.project);
            desk.worker.queue(Edit::Publish(gauge, applied.clone()));
            desk.settle().await;
            let code = one.join("nodes/gauge.js");
            assert_eq!(fs::read_to_string(&code).unwrap(), applied);
            fs::write(&code, edited).unwrap();
            desk.until(|desk| {
                let kind = &desk.worker.snapshot.graph.nodes[0].kind;
                desk.worker.library[kind].metadata.name == "Edited"
            })
            .await;
        }
        assert_eq!(fs::read(two.join("nodes/gauge.js")).unwrap(), untouched);
        assert!(!bare.join("nodes").exists());
    }

    #[tokio::test]
    async fn a_relative_project_starts_from_the_place_of_the_file() {
        let (_one, one) = project("One");
        let (_two, two) = project("Two");
        let file = two.join("workspace.json");
        let relative = format!("../{}", one.file_name().unwrap().to_str().unwrap());
        let mut saved = json(&file);
        saved["project"] = json!(relative);
        fs::write(&file, saved.to_string()).unwrap();
        let start = Path::new("target").join(two.file_name().unwrap());
        for start in [&two, &start] {
            let mut desk = Desk::start(start).await;
            assert_eq!(desk.worker.file(), Some(&*file));
            at_home(&desk, &one);
            desk.set(desk.value() + 1);
            desk.settle().await;
            assert_eq!(json(&file)["project"], json!(relative));
        }
        assert_eq!(value(&file), 3);

        #[cfg(unix)]
        {
            let (_link, links) = folder();
            fs::create_dir(links.join("deep")).unwrap();
            let link = links.join("deep/workspace.json");
            std::os::unix::fs::symlink(&file, &link).unwrap();
            let mut desk = Desk::start(&links.join("deep")).await;
            at_home(&desk, &one);
            assert_eq!(desk.worker.file(), Some(&*file));
            desk.set(4);
            desk.settle().await;
            assert_eq!(value(&file), 4);
            assert_eq!(fs::read_link(&link).unwrap(), file);
        }
    }

    #[tokio::test]
    async fn a_project_that_is_gone_leaves_the_start_folder_and_says_so() {
        let (_two, two) = project("Two");
        let (_bare, bare) = folder();
        fs::write(two.join("notes.txt"), "").unwrap();
        for gone in ["../gone", "notes.txt"] {
            let line = |path: &Path| {
                let text = text(5).replacen('{', &format!("{{\"project\":{gone:?},"), 1);
                fs::write(path, &text).unwrap();
                text
            };
            let file = two.join("workspace.json");
            line(&file);
            let mut desk = Desk::start(&two).await;
            at_home(&desk, &two);
            assert_eq!((desk.project(), desk.value()), ("Two", 5));
            assert_eq!(desk.worker.reload_error, None);
            let warning = desk.worker.project_warning.as_ref().unwrap();
            assert!(warning.contains(gone), "{warning}");
            assert!(warning.contains(two.to_str().unwrap()), "{warning}");
            desk.set(6);
            desk.settle().await;
            assert_eq!(value(&file), 6);
            assert_eq!(json(&file)["project"], json!(gone));
            let next = bare.join("copy.json");
            desk.save_as(&next, true).await.unwrap();
            assert_eq!(desk.worker.project_warning, None);
            assert_eq!(json(&next)["project"], json!(two));
            let file = bare.join("workspace.json");
            line(&file);
            let mut desk = Desk::start(&bare).await;
            assert_eq!(desk.worker.snapshot.project.root, bare);
            assert!(desk.worker.project_warning.is_some());
            assert_eq!(desk.worker.workspace_error, None);
            desk.add("@gemma/basics#number");
            desk.settle().await;
            assert_eq!((value(&file), graph(&file).nodes.len()), (5, 2));
            assert_eq!(graph(&file).nodes[0].kind, "gauge");
            assert_eq!(json(&file)["project"], json!(gone));
        }
    }

    #[tokio::test]
    async fn a_project_with_a_broken_manifest_opens_and_is_whole_again_after_the_repair() {
        let (_folder, root) = project("One");
        let own = root.join("own");
        fs::create_dir(&own).unwrap();
        fs::rename(root.join("nodes/gauge.js"), own.join("gauge.js")).unwrap();
        let shelf = r#"{"name":"own","gemma":{"nodes":{"gauge":"./gauge.js"}}}"#;
        fs::write(own.join("package.json"), shelf).unwrap();
        let manifest = root.join("package.json");
        fs::write(&manifest, "{").unwrap();
        let file = root.join("workspace.json");
        fs::write(&file, text(5).replace("gauge", "own#gauge")).unwrap();
        let running = |desk: &Desk| {
            let kind = &desk.worker.snapshot.graph.nodes[0].kind;
            desk.worker.library[kind].rejected.is_none()
        };
        let mut desk = Desk::start(&root).await;
        assert_eq!(desk.value(), 5);
        assert!(!running(&desk));
        let trouble = || desk.worker.code_trouble().map(|trouble| trouble.reason);
        assert_eq!(
            trouble().unwrap(),
            "package.json: the end is missing in line 1"
        );

        let whole = r#"{"workspaces":["own"],"dependencies":{"own":"workspace:*"}}"#;
        fs::write(&manifest, whole).unwrap();
        desk.until(running).await;
        assert_eq!(desk.value(), 5);
        assert!(desk.worker.code_trouble().is_none());
        fs::write(&manifest, "{").unwrap();
        desk.until(|desk| desk.worker.code_trouble().is_some())
            .await;
        assert!(running(&desk));
        assert_eq!(value(&file), 5);
    }

    #[tokio::test]
    async fn a_start_without_a_usable_project_line_stays_in_its_folder() {
        let (_one, one) = project("One");
        let (_two, two) = project("Two");
        let file = two.join("workspace.json");
        let desk = Desk::start(&two).await;
        at_home(&desk, &two);
        assert_eq!((desk.project(), desk.value()), ("Two", 1));
        assert_eq!(desk.worker.reload_error, None);
        drop(desk);

        let good = text(5).replacen('{', &format!("{{\"project\":{one:?},"), 1);
        for broken in [
            good[..good.len() - 1].to_owned(),
            good.replace("\"nodes\"", "\"knots\""),
            text(5).replacen('{', "{\"project\":7,", 1),
            "[]".into(),
        ] {
            fs::write(&file, &broken).unwrap();
            let mut desk = Desk::start(&two).await;
            assert_eq!(desk.worker.snapshot.project.root, two, "{broken}");
            assert!(desk.worker.workspace_error.is_some(), "{broken}");
            desk.worker.save_workspace(Layout::default());
            desk.rest().await;
            assert_eq!(fs::read_to_string(&file).unwrap(), broken);
        }

        fs::remove_file(&file).unwrap();
        let desk = Desk::start(&two).await;
        assert_eq!(desk.worker.snapshot.project.root, two);
        assert_eq!(desk.worker.file(), Some(&*file));
        assert_eq!(desk.worker.workspace_error, None);
    }

    #[tokio::test]
    async fn a_file_that_names_another_project_later_waits_to_be_opened_there() {
        let (_one, one) = project("One");
        let (_two, two) = project("Two");
        let file = two.join("workspace.json");
        let other = text(5).replacen('{', &format!("{{\"project\":{one:?},"), 1);
        for before in ["{".to_owned(), text(1)] {
            fs::write(&file, &before).unwrap();
            let mut desk = Desk::start(&two).await;
            at_home(&desk, &two);
            fs::write(&file, &other).unwrap();
            let told = |desk: &Desk| {
                let error = desk.worker.workspace_error.as_ref();
                error.is_some_and(|error| error.reason().contains(one.to_str().unwrap()))
            };
            desk.until(told).await;
            desk.worker.queue(Edit::Add("gauge".into(), Pos::default()));
            fs::write(two.join("nodes/extra.js"), "export default class {}").unwrap();
            desk.until(|desk| {
                desk.worker
                    .library
                    .values()
                    .any(|kind| kind.stem == "extra")
            })
            .await;
            desk.rest().await;
            assert!(told(&desk));
            assert_eq!(fs::read_to_string(&file).unwrap(), other);

            drop(desk);
            let desk = Desk::at(&file).await;
            at_home(&desk, &one);
            assert_eq!((desk.project(), desk.value()), ("One", 5));
            fs::remove_file(two.join("nodes/extra.js")).unwrap();
        }
    }

    #[tokio::test]
    async fn a_file_outside_its_project_remembers_it() {
        let (_one, one) = project("One");
        let (_two, two) = project("Two");
        let (inside, outside) = (one.join("workspace.json"), two.join("beat.json"));
        let mut desk = Desk::start(&one).await;
        desk.set(2);
        desk.settle().await;
        assert_eq!(desk.save_as(&outside, false).await, Ok(outside.clone()));
        assert_eq!(json(&outside)["project"], json!(one));
        desk.set(3);
        desk.settle().await;
        assert_eq!(json(&outside)["project"], json!(one));

        let mut desk = Desk::at(&outside).await;
        assert_eq!((desk.project(), desk.value()), ("One", 3));
        desk.set(4);
        desk.settle().await;
        assert_eq!((value(&outside), value(&inside)), (4, 2));
        assert_eq!(json(&outside)["project"], json!(one));
        let back = one.join("back.json");
        assert_eq!(desk.save_as(&back, false).await, Ok(back.clone()));
        assert_eq!(json(&back).get("project"), None);
        assert_eq!(json(&outside)["project"], json!(one));

        let name = one.file_name().unwrap().to_str().unwrap();
        for (named, project) in [(format!("../{name}"), "One"), ("../gone".into(), "Two")] {
            let mut file = json(&outside);
            file["project"] = json!(named);
            fs::write(&outside, file.to_string()).unwrap();
            let mut desk = Desk::at(&outside).await;
            assert_eq!(desk.project(), project);
            desk.set(desk.value() + 1);
            desk.settle().await;
            assert_eq!(json(&outside)["project"], json!(named));
        }
    }
}
