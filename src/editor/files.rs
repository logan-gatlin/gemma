use super::{
    Editor,
    controls::Entry,
    worker::{Arrival, Fate, Reply, Worker, close},
    workspace::Layout,
};
use futures::channel::mpsc::UnboundedReceiver;
use gpui::{Context, Keystroke, Task, Window};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Operation {
    Open(PathBuf),
    Save,
    SaveAs(PathBuf),
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Failure {
    Exists(PathBuf),
    Unsaved(String),
    Other(String),
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Outcome {
    pub operation: Operation,
    pub result: Result<PathBuf, Failure>,
}

#[derive(Default)]
enum Step {
    #[default]
    Idle,
    Save(Option<u64>),
    SaveAs(PathBuf, bool),
    Moving,
    Open {
        discard: bool,
        anew: bool,
        change: Option<u64>,
    },
}

pub(super) struct Hands<'a> {
    pub busy: bool,
    pub entry: &'a mut Option<Entry>,
}

fn message(error: &str) -> &str {
    let says = |line: &str| {
        let line = line.strip_prefix("execution failed: ").unwrap_or(line);
        line.split_once("Error: ")
            .is_some_and(|(name, _)| name.chars().all(char::is_alphanumeric))
    };
    let line = error.lines().find(|line| says(line));
    line.and_then(|line| line.split_once("Error: "))
        .map_or(error, |(_, message)| message)
}

const UNOPENED: &str = "The project is saved. Open it to go on with its own nodes.";

const LOOK: Duration = Duration::from_millis(100);

#[derive(Default)]
pub(super) struct Files {
    pub running: Option<Operation>,
    pub outcome: Option<Outcome>,
    step: Step,
    asked: u64,
    arrival: Option<Box<Arrival>>,
    refused: Option<String>,
    late: bool,
    look: Option<Task<()>>,
}

impl Files {
    pub fn open(&mut self, worker: &Worker, path: PathBuf, discard: bool, draft: bool) {
        self.cancel();
        if !self.begin(worker, Operation::Open(path.clone())) {
            return;
        }
        if let Some(reason) = lost(worker, None, draft)
            && !discard
        {
            return self.finish(Err(Failure::Unsaved(reason)));
        }
        self.asked += 1;
        self.step = Step::Open {
            discard,
            anew: false,
            change: None,
        };
        worker.open(self.asked, path, false);
    }

    pub fn save(&mut self, worker: &Worker) -> bool {
        let begun = self.begin(worker, Operation::Save);
        if begun {
            self.step = Step::Save(None);
        }
        begun
    }

    pub fn save_as(&mut self, worker: &Worker, path: PathBuf, replace: bool) -> bool {
        let begun = self.begin(worker, Operation::SaveAs(path.clone()));
        if begun {
            self.step = Step::SaveAs(path, replace);
        }
        begun
    }

    pub fn cancel(&mut self) {
        if matches!(self.running, Some(Operation::Open(_))) {
            self.running = None;
            self.asked += 1;
            self.rest();
        }
    }

    fn begin(&mut self, worker: &Worker, operation: Operation) -> bool {
        let opens = matches!(operation, Operation::Open(_));
        let refusal = if worker.file().is_none() && !opens {
            "This workspace does not come from a file."
        } else if self.running.is_some() {
            "Another file command is still running."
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

    fn rest(&mut self) {
        self.step = Step::Idle;
        self.refused = None;
        self.late = false;
        self.look = None;
        if let Some(arrival) = self.arrival.take() {
            close(arrival);
        }
    }

    fn finish(&mut self, result: Result<PathBuf, Failure>) {
        self.rest();
        if let Some(operation) = self.running.take() {
            self.outcome = Some(Outcome { operation, result });
        }
    }

    pub fn arrive(
        &mut self,
        worker: &Worker,
        number: u64,
        result: Result<Option<Box<Arrival>>, String>,
    ) {
        match result {
            late if number != self.asked => close(late),
            Err(error) => {
                let error = match self.running {
                    Some(Operation::SaveAs(_)) => format!("{UNOPENED} {error}"),
                    _ => error,
                };
                self.finish(Err(Failure::Other(error)));
            }
            Ok(None) => self.finish(Ok(active(worker))),
            arrival => self.arrival = arrival.ok().flatten(),
        }
    }

    pub fn hear(&mut self, reply: &Reply) {
        if let Reply::Edited {
            layout: None,
            error: Some(error),
            ..
        } = reply
        {
            self.refuse(message(error));
        }
    }

    pub fn refuse(&mut self, reason: &str) {
        if self.arrival.is_some() {
            self.refused = Some(reason.into());
        }
    }

    pub fn pressed(&mut self) {
        self.late = false;
    }

    pub fn late_key(&mut self, stroke: &Keystroke) -> bool {
        if !self.late || stroke.modifiers.control || stroke.modifiers.platform {
            return false;
        }
        self.late = !matches!(stroke.key.as_str(), "enter" | "return" | "escape");
        true
    }

    pub fn advance(
        &mut self,
        worker: &mut Worker,
        draft: bool,
        hands: Hands<'_>,
        layout: impl FnOnce() -> Layout,
    ) -> Option<Box<Arrival>> {
        if hands.busy && self.arrival.is_some() {
            return None;
        }
        match std::mem::take(&mut self.step) {
            Step::Idle => {}
            Step::Save(change) => match change.map(|change| worker.fate(change)) {
                Some(Fate::Written) => self.finish(Ok(active(worker))),
                Some(Fate::Failed(error)) => self.finish(Err(Failure::Other(error))),
                Some(Fate::Waiting) => self.step = Step::Save(change),
                _ if !worker.quiet() => self.step = Step::Save(None),
                _ if !worker.ready() => self.finish(Err(empty())),
                _ if worker.workspace_error.is_some() => {
                    worker.save_as(active(worker), false, layout());
                    self.step = Step::Moving;
                }
                _ => self.step = Step::Save(Some(worker.write(layout()))),
            },
            Step::SaveAs(path, replace) => {
                if !worker.quiet() {
                    self.step = Step::SaveAs(path, replace);
                } else if !worker.ready() {
                    self.finish(Err(empty()));
                } else {
                    worker.save_as(path, replace, layout());
                    self.step = Step::Moving;
                }
            }
            Step::Moving => match worker.moved() {
                None => self.step = Step::Moving,
                Some(result) => {
                    if worker.behind() && worker.can_save() {
                        worker.save_workspace(layout());
                    }
                    match result {
                        Ok(true) if draft => {
                            let reason = "The code editor has changes that belong to the old one.";
                            let reason = format!("{UNOPENED} {reason}");
                            self.finish(Err(Failure::Other(reason)));
                        }
                        Ok(true) => {
                            self.asked += 1;
                            self.step = Step::Open {
                                discard: false,
                                anew: true,
                                change: None,
                            };
                            worker.open(self.asked, active(worker), true);
                        }
                        result => self.finish(result.map(|_| active(worker))),
                    }
                }
            },
            Step::Open {
                discard,
                anew,
                change,
            } => {
                let busy = worker.ready() && !worker.quiet();
                if self.arrival.is_none() || busy {
                    self.step = Step::Open {
                        discard,
                        anew,
                        change: None,
                    };
                    return None;
                }
                let fate = change.map(|change| worker.fate(change));
                let reason = lost(worker, fate.as_ref(), draft);
                let failed = matches!(fate, Some(Fate::Failed(_)));
                if worker.behind() && worker.workspace_error.is_none() && !failed {
                    let change = match fate {
                        Some(Fate::Waiting) => change,
                        _ => Some(worker.write(layout())),
                    };
                    self.step = Step::Open {
                        discard,
                        anew,
                        change,
                    };
                    return None;
                }
                let loaded = self.arrival.as_ref().and_then(|a| a.worker.file());
                if !anew && worker.sound() && loaded == worker.file() {
                    self.finish(Ok(active(worker)));
                    return None;
                }
                match reason {
                    Some(reason) if !discard => self.finish(Err(Failure::Unsaved(reason))),
                    _ => return self.hand_over(worker, hands.entry, discard, anew),
                }
            }
        }
        None
    }

    fn hand_over(
        &mut self,
        worker: &mut Worker,
        entry: &mut Option<Entry>,
        discard: bool,
        anew: bool,
    ) -> Option<Box<Arrival>> {
        if let Some(entry) = entry.take() {
            self.late = true;
            match entry.commit(worker) {
                Some(Err(reason)) => self.refuse(reason),
                Some(Ok(())) if !worker.quiet() => {
                    self.step = Step::Open {
                        discard,
                        anew,
                        change: None,
                    };
                    return None;
                }
                _ => {}
            }
        }
        if let Some(reason) = self.refused.take() {
            let reason = format!("Your last change was not made. {reason}");
            self.finish(Err(Failure::Unsaved(reason)));
            return None;
        }
        let arrival = self.arrival.take()?;
        let late = self.late;
        self.finish(Ok(active(&arrival.worker)));
        self.late = late;
        Some(arrival)
    }
}

fn lost(worker: &Worker, fate: Option<&Fate>, draft: bool) -> Option<String> {
    let mut reasons = vec![];
    if worker.behind()
        && let Some(error) = &worker.workspace_error
    {
        reasons.push(error.as_str());
    } else if let Some(Fate::Failed(error)) = fate {
        reasons.push(error);
    }
    if draft {
        reasons.push("The code editor has changes that are not applied yet.");
    }
    (!reasons.is_empty()).then(|| reasons.join("\n"))
}

fn active(worker: &Worker) -> PathBuf {
    worker.file().map(Path::to_owned).unwrap_or_default()
}

fn empty() -> Failure {
    Failure::Other("The workspace did not load, so there is nothing to save.".into())
}

impl Editor {
    pub(super) fn open_file(&mut self, path: PathBuf, discard: bool, cx: &mut Context<Self>) {
        let draft = self.authoring.unsaved(cx);
        self.files.open(&self.worker, path, discard, draft);
        cx.notify();
    }

    pub(super) fn save_file(&mut self, cx: &mut Context<Self>) {
        if self.files.save(&self.worker) {
            self.advance_files(cx);
        }
        cx.notify();
    }

    pub(super) fn save_file_as(&mut self, path: PathBuf, replace: bool, cx: &mut Context<Self>) {
        if self.files.save_as(&self.worker, path, replace) {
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
    pub(super) fn advance_files(&mut self, cx: &mut Context<Self>) -> Option<Box<Arrival>> {
        self.files.running.as_ref()?;
        let draft = self.authoring.unsaved(cx);
        let busy = self.drag.is_some() || self.wire_source.is_some() || self.controls.busy();
        let hands = Hands {
            busy,
            entry: &mut self.controls.entry,
        };
        let arrival = self.files.advance(&mut self.worker, draft, hands, || {
            let (camera, viewport) = self.levels.outermost(self.camera, &mut self.viewport);
            Layout::new(
                &self.positions,
                &self.placed,
                &self.order,
                &self.controls.expanded,
                &self.controls.closed,
                camera,
                viewport,
            )
        });
        if self.files.running.is_none() {
            cx.notify();
        } else if busy && self.files.arrival.is_some() {
            self.files.look = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(LOOK).await;
                let _ = this.update(cx, |this, _| this.worker.nudge());
            }));
        }
        arrival
    }

    pub(super) fn turn_to(
        &mut self,
        arrival: Arrival,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> UnboundedReceiver<Reply> {
        self.part_with_picture(cx);
        self.library_layouts.clear();
        for definition in self.worker.library.values() {
            self.retired_images.retire(definition.icon.clone());
        }
        let (events, ready) = arrival.relieve(&mut self.worker);
        self.positions.clear();
        self.placed.clear();
        self.viewport = Default::default();
        self.levels = Default::default();
        self.variants.leave();
        self.tray.outdate();
        self.picker = None;
        self.authoring.leave();
        self.focus.focus(window);
        let change = self.receive(ready, cx);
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
        controls::{Controls, Field, FieldPart, Input, Target},
        display::Control,
        playback::Command,
        sources::Paths,
        worker::Edit,
        workspace::{Event, UNLOADED, Workspace},
    };
    use futures::StreamExt as _;
    use gemma::{Endpoint, Graph};
    use serde_json::{Value, json};
    use std::{
        fs,
        time::{Duration, Instant},
    };

    struct Desk {
        worker: Worker,
        events: UnboundedReceiver<Reply>,
        files: Files,
        layout: Layout,
        draft: bool,
        controls: Controls,
        held: bool,
        edits: usize,
    }

    impl Desk {
        async fn start(root: &Path) -> Self {
            let (worker, events) = Worker::start_at(Paths { root: root.into() });
            let mut desk = Self {
                worker,
                events,
                files: Files::default(),
                layout: Layout::default(),
                draft: false,
                controls: Controls::default(),
                held: false,
                edits: 0,
            };
            desk.settle().await;
            desk
        }

        async fn next(&mut self) -> Reply {
            self.worker.request_view(vec![], None, None, false);
            tokio::time::timeout(Duration::from_secs(20), self.events.next())
                .await
                .expect("worker timed out")
                .expect("worker closed")
        }

        fn take(&mut self, mut reply: Reply) {
            if let Reply::Opened(number, result) = reply {
                self.files.arrive(&self.worker, number, result);
                return self.advance();
            }
            self.files.hear(&reply);
            self.edits += usize::from(matches!(reply, Reply::Edited { .. }));
            let save = matches!(
                &reply,
                Reply::Ready {
                    first_run: true,
                    ..
                } | Reply::Edited {
                    layout: None,
                    error: None,
                    ..
                }
            );
            if let Reply::Ready {
                workspace: Ok(layout),
                ..
            }
            | Reply::Canvas(layout)
            | Reply::Edited {
                layout: Some((layout, _)),
                ..
            } = &mut reply
            {
                self.layout = std::mem::take(layout);
            }
            if let Reply::Failed(error) = &reply {
                panic!("JavaScript stopped: {error}");
            }
            let _ = self.worker.receive(reply);
            if save {
                self.worker.save_workspace(self.layout.clone());
            }
            self.advance();
        }

        fn advance(&mut self) {
            let layout = self.layout.clone();
            let busy = self.held || self.controls.busy();
            let hands = Hands {
                busy,
                entry: &mut self.controls.entry,
            };
            if let Some(arrival) =
                self.files
                    .advance(&mut self.worker, self.draft, hands, move || layout)
            {
                assert!(!busy && self.controls.entry.is_none());
                let (events, ready) = arrival.relieve(&mut self.worker);
                self.events = events;
                self.take(ready);
            } else if busy && self.files.arrival.is_some() {
                std::thread::sleep(Duration::from_millis(5));
                self.worker.nudge();
            }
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

        async fn opened(&mut self) -> Reply {
            loop {
                match self.next().await {
                    reply @ Reply::Opened(..) => return reply,
                    reply => self.take(reply),
                }
            }
        }

        async fn outcome(&mut self) -> Result<PathBuf, Failure> {
            self.until(|desk| desk.files.outcome.is_some()).await;
            assert!(self.files.running.is_none());
            self.files.outcome.take().unwrap().result
        }

        fn begin_open(&mut self, path: &Path, discard: bool) {
            self.files
                .open(&self.worker, path.into(), discard, self.draft);
        }

        async fn open(&mut self, path: &Path) -> Result<PathBuf, Failure> {
            self.begin_open(path, false);
            self.outcome().await
        }

        async fn discard_and_open(&mut self, path: &Path) -> Result<PathBuf, Failure> {
            self.begin_open(path, true);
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
            assert!(self.files.save_as(&self.worker, path.into(), replace));
            self.advance();
        }

        async fn save_as(&mut self, path: &Path, replace: bool) -> Result<PathBuf, Failure> {
            self.begin_save_as(path, replace);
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

        fn turn(&mut self, steps: std::ops::Range<i32>) {
            for step in steps {
                let x = f64::from(step) / 4.;
                let event = json!({"gesture":"drag", "begin":step == 0, "shift":false,
                    "x":x, "y":0.5, "dx":x, "dy":0});
                assert!(self.worker.action("d", "turn", event));
            }
        }

        fn enter(&mut self, target: Input, text: &str) {
            let mut entry = Entry::new(target, Some(1.), String::new());
            entry.buffer.type_text(text);
            self.controls.entry = Some(entry);
            self.controls.typed = Some(Instant::now());
        }

        fn project(&self) -> &str {
            &self.worker.library["gauge"].metadata.name
        }

        async fn rest(&mut self) {
            let end = Instant::now() + Duration::from_millis(700);
            while let Some(left) = end.checked_duration_since(Instant::now()) {
                self.worker.request_view(vec![], None, None, false);
                if let Ok(reply) = tokio::time::timeout(left, self.events.next()).await {
                    self.take(reply.expect("worker closed"));
                }
            }
        }
    }

    fn number(profile: Option<&str>) -> Input {
        let control = Control {
            binding: "value".into(),
            profile: profile.map(Into::into),
            ..Default::default()
        };
        Input::Number(Field::new("g", &control, true, FieldPart::Scalar))
    }

    fn at_place(x: i32, y: i32) -> Layout {
        serde_json::from_value(json!({"positions":{"g":[x, y]}})).unwrap()
    }

    fn key(name: &str) -> Keystroke {
        Keystroke::parse(name).unwrap()
    }

    fn folder() -> (tempfile::TempDir, PathBuf) {
        let folder = tempfile::tempdir_in("target").unwrap();
        let root = folder.path().canonicalize().unwrap();
        (folder, root)
    }

    fn project(name: &str) -> (tempfile::TempDir, PathBuf) {
        let (folder, root) = folder();
        fs::create_dir(root.join("nodes")).unwrap();
        fs::write(
            root.join("nodes/gauge.js"),
            format!(
                r#"export default {{
                    name: {name:?},
                    inputs: {{ value: input(number(), 0) }},
                    outputs: {{ value: number() }},
                    execute: ({{ inputs }}) => ({{ value: inputs.value }}),
                }}"#
            ),
        )
        .unwrap();
        write(&root.join("workspace.json"), 1);
        (folder, root)
    }

    const DIAL: &str = r#"{"version":1, "graph":{"nodes":[{"id":"d", "kind":"dial"}]}}"#;

    fn dials() -> (tempfile::TempDir, PathBuf) {
        let (folder, root) = folder();
        fs::create_dir(root.join("nodes")).unwrap();
        fs::write(
            root.join("nodes/dial.js"),
            r#"export default {
                config: { at: 0 },
                actions: { turn: ({ start, dx }) => ({ at: start.at + dx }) },
                outputs: { at: number() },
                execute: ({ config }) => ({ at: config.at }),
                display: ({ config }) => [
                    ui.field(gp.text("at " + config.at).onDrag(ui.action("turn"))),
                ],
            }"#,
        )
        .unwrap();
        fs::write(root.join("workspace.json"), DIAL).unwrap();
        (folder, root)
    }

    fn at(path: &Path) -> f64 {
        let config = &json(path)["graph"]["nodes"][0]["config"];
        config["at"].as_f64().unwrap_or(0.)
    }

    fn packages() -> (tempfile::TempDir, PathBuf) {
        let (folder, root) = folder();
        let checkout = Path::new(env!("CARGO_MANIFEST_DIR"));
        copy(&checkout.join("libraries"), &root.join("libraries"));
        fs::copy(checkout.join("package.json"), root.join("package.json")).unwrap();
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
        serde_json::from_value(json(path)["graph"].clone()).unwrap()
    }

    fn text(value: i64) -> String {
        json!({"version":1, "graph":{"nodes":[
            {"id":"g", "kind":"gauge", "config":{"value":value}}
        ]}})
        .to_string()
    }

    fn write(path: &Path, value: i64) {
        fs::write(path, text(value)).unwrap();
    }

    fn json(path: &Path) -> Value {
        serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
    }

    fn value(path: &Path) -> i64 {
        json(path)["graph"]["nodes"][0]["config"]["value"]
            .as_i64()
            .unwrap()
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
            "basics#boolean",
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
        desk.worker.queue(Edit::SimulationHz(250));
        for edit in [
            connect(port(boolean, "value"), kept.clone()),
            connect(kept.clone(), port(counter, "count")),
            Edit::Disconnect(Socket {
                endpoint: kept,
                input: true,
            }),
            Edit::OpenInput(port(mix, "in")),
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
        let layout = json!({
            "positions": ids.iter().enumerate()
                .map(|(i, id)| (id.clone(), json!([22. * i as f64, -44.5 * i as f64])))
                .collect::<serde_json::Map<_, _>>(),
            "order": ids.iter().rev().collect::<Vec<_>>(),
            "expanded": [{"node": ids[0], "key": "details:components:color"}],
            "camera": {"zoom": 0.75}
        });
        desk.layout = serde_json::from_value(layout.clone()).unwrap();
        assert_eq!(desk.save().await, Ok(first.clone()));

        let made = desk.worker.snapshot.graph.clone();
        assert_eq!(made.simulation_hz, 250);
        assert!(made.retained_types.contains_key(hold));
        let node = |id: &str| made.nodes.iter().find(|node| node.id == id).unwrap();
        assert!(node(mix).pinned_inputs.contains("in2"));
        assert_eq!(node(switch).input_groups["case"].members, [1, 2]);
        assert_eq!(node(number).config["value"], json!(odd));
        assert_eq!(node(label).config["text"], json!(words));
        assert_eq!(made.connections.len(), 3);

        assert_eq!(desk.save_as(&second, false).await, Ok(second.clone()));
        let mut elsewhere = json(&second);
        assert_eq!(elsewhere["layout"], layout);
        let project = elsewhere.as_object_mut().unwrap().shift_remove("project");
        assert_eq!(project, Some(json!(root)));
        assert_eq!(elsewhere, json(&first));

        let mut desk = Desk::start(&two).await;
        assert_eq!(desk.open(&second).await, Ok(second.clone()));
        assert_eq!(desk.worker.snapshot.graph, made);
        assert_eq!(serde_json::to_value(&desk.layout).unwrap(), layout);
        let written = fs::read_to_string(&second).unwrap();
        assert_eq!(desk.save().await, Ok(second.clone()));
        assert_eq!(fs::read_to_string(&second).unwrap(), written);
        let edit = Edit::Add("@gemma/basics#number".into(), Pos::default());
        desk.worker.queue(edit);
        desk.settle().await;
        assert_eq!(desk.worker.snapshot.graph.nodes.len(), ids.len() + 1);
    }

    #[tokio::test]
    async fn an_old_remap_example_opens_and_keeps_its_ranges_after_a_save() {
        let (_folder, root) = packages();
        let old = include_str!("../../tests/workspaces/remap-a4ef82e.json");
        let (file, copy) = (root.join("old.json"), root.join("copy.json"));
        fs::write(&file, old).unwrap();
        let mut desk = Desk::start(&root).await;
        assert_eq!(desk.open(&file).await, Ok(file.clone()));
        desk.rest().await;
        assert!(!desk.worker.unsaved());
        assert_eq!(fs::read_to_string(&file).unwrap(), old);

        desk.worker.set_field("progress", "fromHigh", json!(4));
        desk.settle().await;
        assert_eq!(desk.save_as(&copy, false).await, Ok(copy.clone()));
        let made = desk.worker.snapshot.graph.clone();
        assert_eq!(made.connections, graph(&file).connections);
        let config = |id: &str| {
            let nodes = json(&copy)["graph"]["nodes"].as_array().unwrap().clone();
            nodes.into_iter().find(|node| node["id"] == id).unwrap()["config"].take()
        };
        assert_eq!(config("progress"), json!({"fromHigh":4, "legacy":true}));
        assert_eq!(
            config("size"),
            json!({"toLow":100, "toHigh":20, "clamp":true, "legacy":true})
        );
        assert_eq!(config("angle"), json!({"toLow":-90, "toHigh":90}));

        assert_eq!(desk.open(&file).await, Ok(file));
        assert_eq!(desk.open(&copy).await, Ok(copy.clone()));
        assert_eq!(desk.worker.snapshot.graph, made);
        assert!(desk.worker.previews.errors.is_empty());
        assert_eq!(desk.worker.workspace_error, None);
    }

    #[tokio::test]
    async fn an_old_file_is_converted_and_only_written_after_a_change() {
        let (_folder, root) = packages();
        let (_other, other) = project("Other");
        let file = root.join("old.json");
        let old = r#"{"version":1,"graph":{
            "nodes":[
                {"id":"clock","kind":"@gemma/signals#time"},
                {"id":"tint","kind":"@gemma/basics#color","config":{"model":"HSV","color":[120,100,100]}},
                {"id":"pulse","kind":"@gemma/signals#pulse"},
                {"id":"mix","kind":"@gemma/basics#mix"},
                {"id":"short","kind":"number","config":{"value":3}},
                {"id":"window","kind":"@gemma/signals#pulse-window","config":{"start":2,"width":50}},
                {"id":"wired","kind":"@gemma/signals#pulse-window","config":{"start":4}},
                {"id":"alarm","kind":"@gemma/signals#alarm","config":{"time":6}}],
            "connections":[
                {"from":{"node":"pulse","port":"color"},"to":{"node":"mix","port":"in0"}},
                {"from":{"node":"tint","port":"color"},"to":{"node":"mix","port":"in1"}},
                {"from":{"node":"short","port":"value"},"to":{"node":"wired","port":"start"}},
                {"from":{"node":"window","port":"value"},"to":{"node":"alarm","port":"start"}}]},
            "layout":{"positions":{"mix":[2200,-440]},"camera":{"pan":[-300000,500000],"zoom":0.5}}}"#;
        fs::write(&file, old).unwrap();
        let mut desk = Desk::start(&other).await;
        assert_eq!(desk.open(&file).await, Ok(file.clone()));
        let opened = desk.worker.snapshot.graph.clone();
        let node = |id: &str| opened.nodes.iter().find(|node| node.id == id).unwrap();
        for (id, kind) in [
            ("clock", "@gemma/motion#clock"),
            ("tint", "@gemma/graphics#color"),
            ("pulse", "@gemma/motion#pulse"),
            ("mix", "@gemma/graphics#mix"),
            ("pulse-rgb", "@gemma/basics#vector"),
            ("short", "@gemma/basics#number"),
            ("window", "@gemma/motion#alarm"),
            ("wired", "@gemma/motion#alarm"),
            ("alarm", "@gemma/motion#alarm"),
        ] {
            assert_eq!(node(id).kind, kind, "{id}");
        }
        assert!(desk.worker.previews.errors.is_empty());
        assert_eq!(node("tint").config["color"], json!([0., 1., 0.]));
        assert_eq!(json!(node("window").config), json!({"width":50, "time":2}));
        assert_eq!(json!(node("wired").config), json!({"time":4}));
        assert_eq!(json!(node("alarm").config), json!({"time":6}));
        let wires = opened.connections.iter().map(|wire| wire.to.to_string());
        assert_eq!(
            wires.collect::<Vec<_>>(),
            [
                "mix.in0",
                "mix.in1",
                "wired.time",
                "alarm.start",
                "pulse-rgb.in0",
                "pulse-rgb.in1",
                "pulse-rgb.in2",
            ]
        );
        desk.rest().await;
        assert!(!desk.worker.unsaved());
        assert_eq!(fs::read_to_string(&file).unwrap(), old);

        desk.worker.set_field("short", "value", json!(4));
        desk.settle().await;
        let new = json(&file);
        assert_eq!(new["layout"]["camera"], json!({"zoom":0.5}));
        assert_eq!(new["layout"]["positions"]["mix"], json!([2200., -440.]));
        assert_eq!(new["graph"]["nodes"][1]["config"].get("model"), None);
        assert_eq!(graph(&file), desk.worker.snapshot.graph);
        let workspace: Workspace = serde_json::from_value(new).unwrap();
        assert_eq!(workspace.graph.nodes.len(), 9);
    }

    const MOVES: [(&str, &str, &[&str]); 9] = [
        ("basics", "graphics", &["color", "mix"]),
        ("geometry", "scene", &["mesh"]),
        ("images", "graphics", &["composite", "mask"]),
        ("math", "motion", &["keyframes"]),
        ("math", "basics", &["repeat"]),
        ("signals", "basics", &["boolean", "button"]),
        ("signals", "math", &["compare", "equals", "logic"]),
        (
            "signals",
            "motion",
            &["alarm", "clock", "progress", "pulse"],
        ),
        (
            "space",
            "scene",
            &["apply-transform", "parent", "transform", "transform-3d"],
        ),
    ];

    fn moves() -> [Vec<String>; 2] {
        let names = |new: bool| {
            let nodes = MOVES.iter().flat_map(move |(from, to, ids)| {
                let package = if new { to } else { from };
                ids.iter().map(move |id| format!("@gemma/{package}#{id}"))
            });
            nodes.collect::<Vec<_>>()
        };
        assert_eq!(names(true).len(), 20);
        [names(false), names(true)]
    }

    fn stock(root: &Path, names: &[String]) {
        let _ = fs::remove_dir_all(root.join("libraries"));
        let mut dependencies = json!({});
        for name in names {
            let (package, id) = name.split_once('#').unwrap();
            dependencies[package] = json!("workspace:*");
            let dir = root.join("libraries").join(package.replace('/', "-"));
            fs::create_dir_all(&dir).unwrap();
            fs::write(
                dir.join(format!("{id}.js")),
                "export default {
                    config: { value: 0 },
                    inputs: { in: variadic(number()) },
                    outputs: { value: number() },
                    execute: ({ config }) => ({ value: config.value }),
                }",
            )
            .unwrap();
            let file = dir.join("package.json");
            let mut manifest = json!({"name":package});
            if file.exists() {
                manifest = json(&file);
            }
            manifest["gemma"]["nodes"][id] = json!(format!("./{id}.js"));
            fs::write(file, manifest.to_string()).unwrap();
        }
        let manifest = json!({"workspaces":["libraries/*"], "dependencies":dependencies});
        fs::write(root.join("package.json"), manifest.to_string()).unwrap();
    }

    fn cards(names: &[String]) -> Value {
        let id = |i: usize| format!("n{}", i % names.len());
        let nodes = names.iter().enumerate().map(|(i, name)| {
            json!({"id":id(i), "kind":name, "config":{"value":i}, "pinned_inputs":["in0", "in3"]})
        });
        let wires = (0..names.len()).map(|i| {
            json!({"from":{"node":id(i), "port":"value"}, "to":{"node":id(i + 1), "port":"in3"}})
        });
        let place = |i| (id(i), json!([22. * i as f64, -44. * i as f64]));
        json!({
            "version":1,
            "graph":{
                "simulation_hz":250,
                "nodes":nodes.collect::<Vec<_>>(),
                "connections":wires.take(names.len() - 1).collect::<Vec<_>>()
            },
            "layout":{
                "positions":(0..names.len()).map(place).collect::<serde_json::Map<_, _>>(),
                "order":(0..names.len()).rev().map(id).collect::<Vec<_>>(),
                "expanded":[{"node":"n3", "key":"details"}],
                "camera":{"zoom":0.5}
            }
        })
    }

    fn kinds(desk: &Desk) -> Vec<String> {
        let nodes = desk.worker.snapshot.graph.nodes.iter();
        nodes
            .map(|node| desk.worker.library[&node.kind].stem.clone())
            .collect()
    }

    fn missing(desk: &Desk) -> Vec<String> {
        let nodes = desk.worker.snapshot.graph.nodes.iter();
        nodes
            .map(|node| &desk.worker.library[&node.kind])
            .filter(|kind| kind.rejected.is_some())
            .map(|kind| kind.stem.clone())
            .collect()
    }

    fn files_in(folder: &Path) -> Vec<String> {
        let entries = fs::read_dir(folder).unwrap();
        let mut names: Vec<_> = entries
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[tokio::test]
    async fn an_old_workspace_finds_every_node_in_its_new_package() {
        let [mut old, mut new] = moves();
        let (_folder, root) = folder();
        stock(&root, &new);
        fs::create_dir(root.join("nodes")).unwrap();
        fs::copy(
            root.join("libraries/@gemma-motion/clock.js"),
            root.join("nodes/clock.js"),
        )
        .unwrap();
        old.extend(["clock".into(), "mesh".into()]);
        new.extend(["clock".into(), "@gemma/scene#mesh".into()]);
        let file = root.join("workspace.json");
        let text = cards(&old).to_string();
        fs::write(&file, &text).unwrap();

        let mut desk = Desk::start(&root).await;
        assert_eq!(desk.worker.workspace_error, None);
        assert_eq!(kinds(&desk), new);
        assert_eq!(missing(&desk), Vec::<String>::new());
        assert!(desk.worker.previews.errors.is_empty());
        assert!(desk.layout.notes.is_empty());
        let mut expected = cards(&new);
        assert_eq!(
            serde_json::to_value(&desk.layout).unwrap(),
            expected["layout"]
        );
        desk.rest().await;
        assert!(!desk.worker.unsaved());
        assert_eq!(fs::read_to_string(&file).unwrap(), text);

        desk.worker.set_field("n11", "value", json!(0.5));
        desk.settle().await;
        expected["graph"]["nodes"][11]["config"]["value"] = json!(0.5);
        assert_eq!(json(&file), expected);
        let names = ["libraries", "nodes", "package.json", "workspace.json"];
        assert_eq!(files_in(&root), names);

        let text = fs::read_to_string(&file).unwrap();
        let graph = desk.worker.snapshot.graph.clone();
        let mut desk = Desk::start(&root).await;
        assert_eq!(desk.worker.snapshot.graph, graph);
        assert_eq!(desk.save().await, Ok(file.clone()));
        assert_eq!(fs::read_to_string(&file).unwrap(), text);
    }

    #[tokio::test]
    async fn an_old_workspace_waits_for_a_new_package_without_losing_a_part() {
        let [old, new] = moves();
        let (_folder, root) = folder();
        let motion = |name: &String| name.starts_with("@gemma/motion#");
        let (gone, here): (Vec<_>, Vec<_>) = new.iter().cloned().partition(motion);
        stock(&root, &here);
        let file = root.join("workspace.json");
        fs::write(&file, cards(&old).to_string()).unwrap();
        let mut desk = Desk::start(&root).await;
        assert_eq!(desk.worker.workspace_error, None);
        assert_eq!(kinds(&desk), new);
        assert_eq!(missing(&desk), gone);
        desk.worker.set_field("n0", "value", json!(30));
        desk.settle().await;
        let mut expected = cards(&new);
        expected["graph"]["nodes"][0]["config"]["value"] = json!(30);
        assert_eq!(json(&file), expected);

        stock(&root, &new);
        desk.until(|desk| missing(desk).is_empty()).await;
        desk.settle().await;
        assert_eq!(kinds(&desk), new);
        assert_eq!(json(&file), expected);
    }

    #[tokio::test]
    async fn a_project_with_the_old_packages_keeps_their_names_until_it_gets_the_new_ones() {
        let [old, new] = moves();
        let (_folder, root) = folder();
        stock(&root, &old);
        let file = root.join("workspace.json");
        for names in [&new, &old] {
            fs::write(&file, cards(names).to_string()).unwrap();
            let mut desk = Desk::start(&root).await;
            assert_eq!(kinds(&desk), old);
            assert_eq!(missing(&desk), Vec::<String>::new());
            desk.worker.set_field("n1", "value", json!(30));
            desk.settle().await;
            let mut expected = cards(&old);
            expected["graph"]["nodes"][1]["config"]["value"] = json!(30);
            assert_eq!(json(&file), expected);
        }

        let named = root.join("named.json");
        let mut late = json!({"version":1, "graph":{
            "nodes":[{"id":"late", "kind":"@gemma/signals#compare"}],
            "bindings":{"late":{"in0":"Time"}}
        }});
        late["layout"]["positions"]["late"] = json!([22, 44]);
        fs::write(&named, late.to_string()).unwrap();
        let mut desk = Desk::start(&root).await;
        assert_eq!(desk.open(&named).await, Ok(named));
        let clock = "@gemma/signals#clock";
        assert_eq!(kinds(&desk), ["@gemma/signals#compare", clock]);
        let layout = serde_json::to_value(&desk.layout).unwrap();
        assert_eq!(layout["positions"]["clock"], json!([-330., 44.]));

        let mut desk = Desk::start(&root).await;
        stock(&root, &new);
        desk.until(|desk| kinds(desk) == new && missing(desk).is_empty())
            .await;
        desk.worker.set_field("n1", "value", json!(31));
        desk.settle().await;
        let mut expected = cards(&new);
        expected["graph"]["nodes"][1]["config"]["value"] = json!(31);
        assert_eq!(json(&file), expected);
    }

    #[tokio::test]
    async fn an_old_progress_example_opens_and_comes_back_the_same_after_a_save() {
        let (_folder, root) = packages();
        let old = include_str!("../../tests/workspaces/progress-9c9a615.json");
        let (file, copy) = (root.join("old.json"), root.join("copy.json"));
        fs::write(&file, old).unwrap();
        let mut desk = Desk::start(&root).await;
        assert_eq!(desk.open(&file).await, Ok(file.clone()));
        let wires = graph(&file).connections;
        let made = desk.worker.snapshot.graph.clone();
        assert_eq!(made.connections, wires);
        desk.rest().await;
        assert!(!desk.worker.unsaved());
        assert_eq!(fs::read_to_string(&file).unwrap(), old);

        assert_eq!(desk.save_as(&copy, false).await, Ok(copy.clone()));
        assert_eq!(fs::read_to_string(&file).unwrap(), old);
        assert_eq!(desk.save().await, Ok(copy.clone()));
        let saved = graph(&copy);
        assert_eq!(saved.connections, wires);
        for id in ["fade", "swing"] {
            let node = saved.nodes.iter().find(|node| node.id == id).unwrap();
            assert_eq!(node.config["legacy"], json!(true));
        }
        assert_eq!(desk.open(&file).await, Ok(file));
        assert_eq!(desk.open(&copy).await, Ok(copy));
        assert_eq!(desk.worker.snapshot.graph, made);
        assert!(desk.worker.previews.errors.is_empty());
        assert_eq!(desk.worker.workspace_error, None);
    }

    #[tokio::test]
    async fn another_file_brings_its_own_project_and_the_first_one_keeps_its_edits() {
        let (_one, one) = project("One");
        let (_two, two) = project("Two");
        fs::create_dir(two.join("songs")).unwrap();
        let (first, second) = (one.join("workspace.json"), two.join("songs/beat.json"));
        write(&second, 20);
        let mut desk = Desk::start(&one).await;
        assert_eq!((desk.project(), desk.value()), ("One", 1));
        assert_eq!(desk.worker.file(), Some(first.as_path()));
        desk.set(2);
        assert_eq!(desk.open(&second).await, Ok(second.clone()));
        assert_eq!((desk.project(), desk.value()), ("Two", 20));
        assert_eq!(desk.worker.file(), Some(second.as_path()));
        assert_eq!(value(&first), 2, "the edit came before the switch");
        assert_eq!(fs::read_to_string(&second).unwrap(), text(20));

        desk.set(21);
        desk.settle().await;
        assert_eq!((value(&first), value(&second)), (2, 21));
        write(&first, 3);
        desk.rest().await;
        assert_eq!((desk.value(), value(&second)), (21, 21));
        assert_eq!(desk.open(&first).await, Ok(first));
        assert_eq!((desk.project(), desk.value()), ("One", 3));
        assert_eq!(value(&second), 21);
    }

    #[tokio::test]
    async fn a_file_that_cannot_be_opened_leaves_the_workspace_as_it_was() {
        let (_folder, root) = project("One");
        let active = root.join("workspace.json");
        let mut desk = Desk::start(&root).await;
        let path = root.join("other.json");
        let node = r#"{"id":"n","kind":"gauge"}"#;
        for (text, reason) in [
            (None, "The file does not exist."),
            (Some(String::new()), "This is not a workspace: EOF"),
            (
                Some(text(5)[..40].into()),
                "This is not a workspace: EOF while parsing",
            ),
            (
                Some("\u{89}PNG".into()),
                "This is not a workspace: expected value",
            ),
            (
                Some(r#"{"name":"gemma"}"#.into()),
                "This is not a workspace: unknown field `name`",
            ),
            (
                Some(text(5).replace("\"version\":1", "\"version\":2")),
                "Unsupported workspace version 2",
            ),
            (
                Some(text(5).replace("gauge", "gone")),
                "g uses missing library node \"gone\"",
            ),
            (
                Some(format!(
                    r#"{{"version":1,"graph":{{"nodes":[{node},{node}]}}}}"#
                )),
                "duplicate node ID \"n\"",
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
        assert_eq!(desk.worker.file(), Some(active.as_path()));
        assert!(desk.worker.workspace_error.is_none());
        desk.set(7);
        assert!(desk.worker.unsaved());
        desk.settle().await;
        assert!(!desk.worker.unsaved());
        assert_eq!((desk.value(), value(&active)), (7, 7));
        write(&active, 8);
        desk.until(|desk| desk.value() == 8).await;
    }

    #[tokio::test]
    async fn edits_during_an_open_reach_the_old_file_before_it_goes() {
        let (_folder, root) = project("One");
        let (first, second) = (root.join("workspace.json"), root.join("other.json"));
        write(&second, 20);
        let mut desk = Desk::start(&root).await;
        desk.begin_open(&second, false);
        let reply = desk.opened().await;
        for value in [2, 3] {
            desk.set(value);
        }
        desk.worker.queue(Edit::Add("gauge".into(), Pos::default()));
        desk.take(reply);
        assert_eq!(desk.value(), 1);
        assert_eq!(desk.outcome().await, Ok(second.clone()));
        assert!(!desk.files.late_key(&key("escape")));
        assert_eq!(desk.value(), 20);
        assert_eq!(value(&first), 3);
        assert_eq!(json(&first)["graph"]["nodes"].as_array().unwrap().len(), 2);
        assert_eq!(fs::read_to_string(&second).unwrap(), text(20));
    }

    #[tokio::test]
    async fn a_number_without_enter_belongs_to_the_file_it_was_typed_in() {
        let (_folder, root) = project("One");
        let (first, second) = (root.join("workspace.json"), root.join("other.json"));
        for profile in [None, Some("default")] {
            write(&first, 1);
            write(&second, 20);
            let mut desk = Desk::start(&root).await;
            let edits = desk.edits;
            desk.begin_open(&second, false);
            let reply = desk.opened().await;
            desk.enter(number(profile), "4");
            desk.controls.typed = Some(Instant::now() + Duration::from_secs(60));
            desk.take(reply);
            for _ in 0..5 {
                let reply = desk.next().await;
                desk.take(reply);
            }
            assert_eq!(desk.worker.file(), Some(&*first));
            assert_eq!((desk.value(), value(&first)), (1, 1));
            desk.enter(number(profile), "42");
            assert_eq!(desk.outcome().await, Ok(second.clone()));
            assert_eq!((desk.value(), value(&first)), (20, 42));
            assert_eq!(
                desk.edits,
                edits + 1,
                "one edit, and none for a half number"
            );

            assert!(!desk.files.late_key(&key("ctrl-s")));
            for late in ["3", "backspace", "enter"] {
                assert!(desk.files.late_key(&key(late)), "{late}");
            }
            assert!(!desk.files.late_key(&key("escape")));
            desk.rest().await;
            assert!(!desk.worker.unsaved());
            assert_eq!(fs::read_to_string(&second).unwrap(), text(20));
            assert_eq!(value(&first), 42);
        }
    }

    #[tokio::test]
    async fn text_that_is_no_edit_stops_an_open_until_it_is_given_up() {
        let (_folder, root) = project("One");
        let (first, second) = (root.join("workspace.json"), root.join("other.json"));
        write(&second, 20);
        let mut desk = Desk::start(&root).await;
        let weight = || Input::Weight(Target::new("g", "value"), "in0".into());
        for (field, reason) in [
            (number(None), "Enter a number, for example 12.5."),
            (number(Some("default")), "Enter a number, for example 12.5."),
            (weight(), "Enter a number that is not negative."),
        ] {
            for discard in [false, true] {
                desk.begin_open(&second, discard);
                let reply = desk.opened().await;
                desk.enter(field.clone(), "4e");
                desk.take(reply);
                let Err(Failure::Unsaved(error)) = desk.outcome().await else {
                    panic!("lost {reason}")
                };
                assert_eq!(error, format!("Your last change was not made. {reason}"));
                assert_eq!((desk.value(), desk.worker.file()), (1, Some(&*first)));
                assert!(!desk.files.late_key(&key("4")), "the question has the keys");
            }
            assert_eq!(desk.discard_and_open(&second).await, Ok(second.clone()));
            assert_eq!(fs::read_to_string(&first).unwrap(), text(1));
            assert_eq!(fs::read_to_string(&second).unwrap(), text(20));
            assert_eq!(desk.open(&first).await, Ok(first.clone()));
        }

        desk.begin_open(&second, false);
        desk.controls.entry = Some(Entry::new(number(None), Some(1.), "4e".into()));
        desk.controls.typed = None;
        assert_eq!(desk.outcome().await, Ok(second.clone()));
        assert_eq!(value(&first), 1);
    }

    #[tokio::test]
    async fn half_a_name_belongs_to_the_groups_of_its_own_file() {
        let (_folder, root) = project("One");
        let (first, second) = (root.join("workspace.json"), root.join("other.json"));
        let mut saved = json(&first);
        saved["graph"]["groups"] = json!([
            {"id":"group-1", "name":"Group", "members":["g"], "outputs":["value"]}
        ]);
        fs::write(&first, saved.to_string()).unwrap();
        let mut desk = Desk::start(&root).await;
        assert_eq!(desk.save_as(&second, false).await, Ok(second.clone()));
        let names = |path: &Path| {
            let group = graph(path).groups.remove(0);
            (group.name, group.outputs.join(", "))
        };
        let before = ("Group".to_owned(), "value".to_owned());
        assert_eq!(
            [&first, &second].map(|path| names(path)),
            [&before; 2].map(Clone::clone)
        );

        let name = |card: &str, port: &str| Input::Name(Target::new(card, port));
        desk.enter(name("group-1", ""), " Fuel ");
        desk.controls.typed = None;
        assert_eq!(desk.open(&first).await, Ok(first.clone()));
        assert_eq!(names(&second), ("Fuel".into(), "value".into()));
        desk.enter(name("group-1/out", "value"), "level");
        desk.controls.typed = None;
        assert_eq!(desk.open(&second).await, Ok(second.clone()));
        assert_eq!(names(&first), ("Group".into(), "level".into()));
        assert_eq!(desk.worker.snapshot.graph, graph(&second));

        desk.enter(name("group-1", ""), "  ");
        desk.controls.typed = None;
        let Err(Failure::Unsaved(error)) = desk.open(&first).await else {
            panic!("lost the name")
        };
        assert_eq!(error, "Your last change was not made. Enter a name.");
        assert_eq!(names(&second).0, "Fuel");
        assert_eq!(desk.worker.file(), Some(&*second));
    }

    #[tokio::test]
    async fn an_edit_that_is_refused_as_the_workspace_goes_is_not_lost_in_silence() {
        let (_folder, root) = project("One");
        let (first, second) = (root.join("workspace.json"), root.join("other.json"));
        write(&second, 20);
        let mut desk = Desk::start(&root).await;
        let port = Endpoint {
            node: "g".into(),
            port: "gone".into(),
        };
        let bad = || Edit::Connect(WireSource::Output(port.clone()), port.clone());
        desk.begin_open(&second, false);
        let reply = desk.opened().await;
        desk.worker.queue(bad());
        desk.take(reply);
        let Err(Failure::Unsaved(error)) = desk.outcome().await else {
            panic!("lost a cable")
        };
        assert!(error.starts_with("Your last change was not made. "));
        let edits = desk.edits;
        desk.begin_open(&second, false);
        desk.worker.queue(bad());
        let reply = desk.opened().await;
        desk.until(|desk| desk.edits > edits).await;
        desk.take(reply);
        assert_eq!(desk.outcome().await, Ok(second));
        assert_eq!(value(&first), 1);
    }

    #[tokio::test]
    async fn another_file_waits_until_someone_lets_go() {
        let (_folder, root) = dials();
        let (first, second) = (root.join("workspace.json"), root.join("second.json"));
        fs::write(&second, DIAL).unwrap();
        let mut desk = Desk::start(&root).await;
        for before in [0, 13] {
            let start = at(&first);
            desk.begin_open(&second, false);
            desk.turn(0..before);
            let reply = desk.opened().await;
            desk.held = true;
            desk.turn(before..13);
            desk.take(reply);
            desk.rest().await;
            assert_eq!(desk.worker.file(), Some(&*first));
            assert!(desk.files.running.is_some() && desk.files.outcome.is_none());
            let config = &desk.worker.snapshot.graph.nodes[0].config;
            assert_eq!(config["at"].as_f64(), Some(start + 3.));
            desk.turn(13..25);
            desk.held = false;
            assert_eq!(desk.outcome().await, Ok(second.clone()));
            assert_eq!(at(&first), start + 6.);
            assert_eq!(fs::read_to_string(&second).unwrap(), DIAL);
            assert_eq!(desk.open(&first).await, Ok(first.clone()));
        }
    }

    #[tokio::test]
    async fn a_card_in_the_hand_gets_its_place_in_the_old_file_only() {
        let (_folder, root) = project("One");
        let (first, second) = (root.join("workspace.json"), root.join("other.json"));
        write(&second, 20);
        let mut desk = Desk::start(&root).await;
        desk.begin_open(&second, false);
        desk.held = true;
        let reply = desk.opened().await;
        desk.layout = at_place(22, 0);
        desk.take(reply);
        for x in 2..12 {
            desk.layout = at_place(22 * x, 0);
            let reply = desk.next().await;
            desk.take(reply);
        }
        assert!(!desk.worker.unsaved());
        assert_eq!(fs::read_to_string(&first).unwrap(), text(1));
        desk.layout = at_place(66, -44);
        desk.held = false;
        desk.worker.save_workspace(desk.layout.clone());
        assert_eq!(desk.outcome().await, Ok(second.clone()));
        assert_eq!(json(&first)["layout"]["positions"]["g"], json!([66., -44.]));
        desk.rest().await;
        assert_eq!(fs::read_to_string(&second).unwrap(), text(20));

        assert_eq!(desk.open(&first).await, Ok(first.clone()));
        desk.begin_open(&second, false);
        let reply = desk.opened().await;
        desk.enter(number(None), "7");
        desk.take(reply);
        desk.files.cancel();
        desk.controls.typed = None;
        desk.rest().await;
        assert_eq!(desk.files.outcome, None);
        assert_eq!((desk.value(), desk.worker.file()), (1, Some(&*first)));
        let entry = desk.controls.entry.take().unwrap();
        assert_eq!(entry.commit(&mut desk.worker), Some(Ok(())));
        desk.settle().await;
        assert_eq!((value(&first), value(&second)), (7, 20));
    }

    #[tokio::test]
    async fn a_number_waits_for_the_other_reasons_to_keep_a_workspace() {
        let (_folder, root) = project("One");
        let [first, second, third] =
            ["workspace", "second", "third"].map(|name| root.join(name).with_extension("json"));
        write(&second, 20);
        let mut desk = Desk::start(&root).await;
        desk.begin_open(&second, false);
        let reply = desk.opened().await;
        desk.draft = true;
        desk.enter(number(None), "42");
        desk.controls.typed = None;
        desk.take(reply);
        let Err(Failure::Unsaved(reason)) = desk.outcome().await else {
            panic!("lost the code")
        };
        assert!(reason.starts_with("The code editor"), "{reason}");
        assert!(desk.controls.entry.is_some());
        assert_eq!(value(&first), 1);
        assert_eq!(desk.discard_and_open(&second).await, Ok(second.clone()));
        assert_eq!(value(&first), 42);
        desk.draft = false;

        assert_eq!(desk.open(&first).await, Ok(first.clone()));
        desk.begin_open(&second, false);
        let reply = desk.opened().await;
        protect(&first, true);
        desk.enter(number(Some("default")), "43");
        desk.take(reply);
        let reason = "The file is read-only.";
        assert_eq!(desk.outcome().await, Err(Failure::Unsaved(reason.into())));
        assert_eq!((desk.value(), desk.worker.file()), (43, Some(&*first)));
        assert_eq!(desk.save_as(&third, false).await, Ok(third.clone()));
        assert_eq!(desk.open(&second).await, Ok(second.clone()));
        assert_eq!([&first, &second, &third].map(|f| value(f)), [42, 20, 43]);
    }

    #[tokio::test]
    async fn only_the_last_file_that_was_asked_for_is_shown() {
        let (_folder, root) = project("One");
        let (first, second) = (root.join("workspace.json"), root.join("second.json"));
        let third = root.join("third.json");
        write(&second, 20);
        write(&third, 30);
        let mut desk = Desk::start(&root).await;
        desk.begin_open(&second, false);
        assert_eq!(
            desk.files.running,
            Some(Operation::Open(second.clone())),
            "the view shows this"
        );
        desk.files.cancel();
        assert_eq!(desk.files.running, None);
        desk.rest().await;
        assert_eq!(desk.files.outcome, None);
        assert_eq!((desk.value(), desk.worker.file()), (1, Some(&*first)));

        desk.begin_open(&second, false);
        desk.begin_open(&third, false);
        assert_eq!(desk.outcome().await, Ok(third.clone()));
        desk.rest().await;
        assert_eq!(desk.files.outcome, None);
        assert_eq!((desk.value(), desk.worker.file()), (30, Some(&*third)));

        desk.begin_open(&root, false);
        desk.until(|desk| desk.files.outcome.is_some()).await;
        assert!(desk.files.save(&desk.worker));
        assert_eq!(desk.files.outcome, None);
        desk.advance();
        assert_eq!(desk.outcome().await, Ok(third));

        desk.begin_save_as(&root.join("fourth.json"), false);
        desk.files.cancel();
        desk.begin_open(&second, false);
        let refused = desk.files.outcome.take().unwrap();
        assert_eq!(refused.operation, Operation::Open(second));
        assert_eq!(
            refused.result,
            other("Another file command is still running.")
        );
        assert_eq!(desk.outcome().await, Ok(root.join("fourth.json")));
    }

    #[tokio::test]
    async fn the_active_file_is_not_loaded_twice() {
        let (folder, root) = project("One");
        let active = root.join("workspace.json");
        let start = Path::new("target").join(folder.path().file_name().unwrap());
        let mut desk = Desk::start(&start).await;
        assert_eq!(desk.worker.file(), Some(&*active));
        desk.set(5);
        assert_eq!(desk.open(&active).await, Ok(active.clone()));
        desk.settle().await;
        assert_eq!((desk.value(), value(&active)), (5, 5));
        fs::write(&active, "{").unwrap();
        desk.until(|desk| desk.worker.workspace_error.is_some())
            .await;
        write(&active, 6);
        assert_eq!(desk.open(&active).await, Ok(active.clone()));
        assert_eq!(desk.value(), 6);
        assert!(desk.worker.workspace_error.is_none());
        protect(&active, true);
        desk.set(7);
        desk.settle().await;
        assert!(desk.worker.save_error.is_some());
        desk.begin_open(&active, false);
        let reply = desk.opened().await;
        protect(&active, false);
        desk.until(|desk| !desk.worker.unsaved()).await;
        desk.take(reply);
        assert_eq!(desk.outcome().await, Ok(active.clone()));
        assert_eq!((desk.value(), value(&active)), (7, 7));
    }

    #[tokio::test]
    async fn the_time_of_a_workspace_starts_when_it_is_shown() {
        let (_folder, root) = project("One");
        let second = root.join("second.json");
        write(&second, 20);
        let mut desk = Desk::start(&root).await;
        desk.begin_open(&second, false);
        let reply = desk.opened().await;
        std::thread::sleep(Duration::from_millis(300));
        let shown = Instant::now();
        desk.take(reply);
        assert_eq!(desk.worker.file(), Some(&*second));
        desk.settle().await;
        let status = &desk.worker.status;
        assert!(status.running);
        assert!(status.position <= shown.elapsed().as_secs_f64());
    }

    #[tokio::test]
    async fn the_process_of_a_workspace_is_gone_before_the_next_one_connects() {
        let (_folder, root) = project("One");
        let log = root.join("log");
        fs::write(&log, "").unwrap();
        fs::write(
            root.join("nodes/gauge.js"),
            format!(
                r#"import {{ appendFileSync, readFileSync }} from "node:fs";
                const log = {log:?};
                function alive(pid) {{
                    try {{
                        return process.kill(Number(pid), 0);
                    }} catch {{
                        return false;
                    }}
                }}
                export default {{
                    inputs: {{ value: input(number(), 0) }},
                    outputs: {{ value: number() }},
                    connect({{ signal }}) {{
                        const before = readFileSync(log, "utf8").match(/^\d+/gm) ?? [];
                        const others = before.filter(alive).length;
                        appendFileSync(log, `${{process.pid}} ${{others}}\n`);
                        signal.addEventListener("abort", () => Bun.sleepSync(20));
                    }},
                }}"#
            ),
        )
        .unwrap();
        let files = [root.join("workspace.json"), root.join("other.json")];
        write(&files[1], 2);
        let mut desk = Desk::start(&root).await;
        for turn in 1..=4 {
            let connected = || fs::read_to_string(&log).unwrap();
            while connected().lines().count() < turn {
                desk.rest().await;
            }
            for line in connected().lines() {
                assert!(line.ends_with(" 0"), "{}", connected());
            }
            let next = &files[turn % 2];
            assert_eq!(desk.open(next).await, Ok(next.clone()));
        }
    }

    #[tokio::test]
    async fn changes_that_would_get_lost_stop_an_open_until_they_are_given_up() {
        let (_folder, root) = project("One");
        let (active, second) = (root.join("workspace.json"), root.join("second.json"));
        write(&second, 20);
        let mut desk = Desk::start(&root).await;
        desk.draft = true;
        desk.set(2);
        let draft = "The code editor has changes that are not applied yet.";
        assert_eq!(
            desk.open(&second).await,
            Err(Failure::Unsaved(draft.into()))
        );
        assert_eq!(desk.value(), 1);
        assert_eq!(desk.discard_and_open(&second).await, Ok(second.clone()));
        assert_eq!(value(&active), 2);
        desk.draft = false;
        assert_eq!(desk.open(&active).await, Ok(active.clone()));

        let broken = r#"{"version":1,"graph":"#;
        fs::write(&active, broken).unwrap();
        desk.until(|desk| desk.worker.workspace_error.is_some())
            .await;
        assert!(!desk.worker.unsaved());
        desk.set(3);
        desk.settle().await;
        assert!(desk.worker.unsaved());
        let Err(Failure::Unsaved(reason)) = desk.open(&second).await else {
            panic!("lost a change")
        };
        assert!(reason.starts_with("EOF"), "{reason}");
        assert_eq!((desk.value(), desk.worker.file()), (3, Some(&*active)));
        assert_eq!(desk.discard_and_open(&second).await, Ok(second.clone()));
        assert_eq!(desk.value(), 20);
        desk.rest().await;
        assert_eq!(fs::read_to_string(&active).unwrap(), broken);
    }

    #[tokio::test]
    async fn a_file_that_cannot_be_written_says_so_and_loses_nothing() {
        let (_folder, root) = project("One");
        let (active, second) = (root.join("workspace.json"), root.join("second.json"));
        write(&second, 20);
        let mut desk = Desk::start(&root).await;
        protect(&active, true);
        desk.set(2);
        desk.settle().await;
        let reason = "The file is read-only.";
        assert_eq!(desk.worker.save_error.as_deref(), Some(reason));
        assert!(desk.worker.unsaved());
        assert_eq!(desk.save().await, other(reason));
        assert_eq!(
            desk.open(&second).await,
            Err(Failure::Unsaved(reason.into()))
        );
        assert_eq!(desk.save_as(&active, true).await, other(reason));
        assert_eq!((desk.value(), value(&active)), (2, 1));
        protect(&active, false);
        assert_eq!(desk.save().await, Ok(active.clone()));
        assert_eq!(desk.worker.save_error, None);
        assert!(!desk.worker.unsaved());
        assert_eq!(value(&active), 2);
        assert_eq!(desk.open(&second).await, Ok(second));
    }

    #[tokio::test]
    async fn a_save_that_fails_catches_up_without_another_edit() {
        let (_folder, root) = project("One");
        let [first, second, third] =
            ["workspace", "second", "third"].map(|name| root.join(name).with_extension("json"));
        write(&second, 20);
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

        for path in [&second, &third] {
            protect(&first, true);
            desk.set(desk.value() + 1);
            desk.settle().await;
            assert!(desk.worker.unsaved());
            if path == &second {
                assert_eq!(desk.discard_and_open(path).await, Ok(path.clone()));
            } else {
                assert_eq!(desk.save_as(path, false).await, Ok(path.clone()));
            }
            protect(&first, false);
            assert!(!desk.worker.unsaved());
            for _ in 0..3 {
                desk.rest().await;
            }
            assert_eq!(value(&first), 3);
            assert_eq!(desk.worker.save_error, None);
            assert_eq!(desk.open(&first).await, Ok(first.clone()));
        }
        assert_eq!((value(&second), value(&third)), (20, 4));

        protect(&first, true);
        desk.set(5);
        desk.settle().await;
        assert_eq!(desk.discard_and_open(&first).await, Ok(first.clone()));
        protect(&first, false);
        for _ in 0..3 {
            desk.rest().await;
        }
        assert_eq!((desk.value(), value(&first)), (3, 3));
    }

    #[tokio::test]
    async fn an_older_file_keeps_its_text_whichever_command_replaces_it() {
        let (_folder, root) = packages();
        let old = json!({"version":1, "graph":{
            "nodes":[
                {"id":"n","kind":"@gemma/basics#number","config":{"value":4}},
                {"id":"bar","kind":"@gemma/signals#beat-monitor"},
                {"id":"window","kind":"@gemma/signals#pulse-window","config":{"width":50}},
                {"id":"late","kind":"@gemma/signals#delay"}
            ],
            "globals":{"Four":{"node":"n","port":"value"}},
            "bindings":{
                "bar":{"modulus":"Four"}, "window":{"start":"Four","time":"Time"},
                "late":{"value":"Time"}
            }
        }})
        .to_string();
        let mut desk = Desk::start(&root).await;
        for (name, how) in [("a", 0), ("b", 1), ("c", 2)] {
            let path = root.join(format!("{name}.json"));
            let copy = root.join(format!("{name}.globals.json"));
            fs::write(&path, &old).unwrap();
            assert_eq!(desk.open(&path).await, Ok(path.clone()));
            for _ in 0..3 {
                desk.rest().await;
            }
            assert_eq!(fs::read_to_string(&path).unwrap(), old);
            assert!(!copy.exists());
            match how {
                0 => assert_eq!(desk.save().await, Ok(path.clone())),
                1 => assert_eq!(desk.save_as(&path, true).await, Ok(path.clone())),
                _ => {
                    desk.worker.queue(Edit::SimulationHz(250));
                    desk.settle().await;
                    desk.until(|desk| !desk.worker.unsaved()).await;
                }
            }
            assert_eq!(fs::read_to_string(&copy).unwrap(), old, "{name}");
            let new = fs::read_to_string(&path).unwrap();
            assert!(!new.contains("globals"), "{name}: {new}");
            for (i, kind) in [
                "@gemma/basics#number",
                "@gemma/math#math",
                "@gemma/motion#alarm",
                "@gemma/signals#delay",
                "@gemma/motion#clock",
            ]
            .into_iter()
            .enumerate()
            {
                assert_eq!(json(&path)["graph"]["nodes"][i]["kind"], kind, "{name}");
            }
            let new = graph(&path);
            assert_eq!(new.nodes.len(), 5);
            let wires = new.connections.iter();
            let wires: Vec<_> = wires.map(|w| format!("{} > {}", w.from, w.to)).collect();
            assert_eq!(
                wires,
                [
                    "n.value > bar.b",
                    "clock.value > late.value",
                    "n.value > window.time"
                ]
            );
        }
        let path = root.join("d.json");
        let next = root.join("e.json");
        fs::write(&path, &old).unwrap();
        assert_eq!(desk.open(&path).await, Ok(path.clone()));
        assert_eq!(desk.save_as(&next, false).await, Ok(next.clone()));
        assert_eq!(fs::read_to_string(&path).unwrap(), old);
        assert!(!root.join("d.globals.json").exists());
        assert!(!root.join("e.globals.json").exists());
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
            Edit::SimulationHz(250),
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
        let pipe = slow(&active);
        for value in 3..6 {
            desk.set(value);
            desk.until(|desk| desk.value() == value).await;
        }
        assert!(desk.files.save(&desk.worker));
        desk.advance();
        for _ in 0..2 {
            desk.rest().await;
            assert!(desk.worker.quiet());
            assert!(desk.worker.unsaved());
            assert_eq!(desk.worker.save_error, None);
            assert_eq!(desk.files.outcome, None);
            fs::write(&pipe, &text).unwrap();
        }
        assert_eq!(desk.outcome().await, Ok(active.clone()));
        assert!(!desk.worker.unsaved());
        assert_eq!(value(&active), 5);
    }

    #[tokio::test]
    async fn every_command_waits_for_the_end_of_a_drag() {
        let (_folder, root) = dials();
        let (first, second) = (root.join("workspace.json"), root.join("second.json"));
        for done in [None, Some(0.), Some(0.25), Some(3.), Some(6.)] {
            for command in 0..3 {
                fs::write(&first, DIAL).unwrap();
                fs::write(&second, DIAL).unwrap();
                let mut desk = Desk::start(&root).await;
                desk.drag();
                desk.until(|desk| {
                    let config = &desk.worker.snapshot.graph.nodes[0].config;
                    config.get("at").and_then(Value::as_f64) >= done
                })
                .await;
                let result = match command {
                    0 => desk.save().await,
                    1 => desk.open(&second).await,
                    _ => desk.save_as(&second, true).await,
                };
                assert!(result.is_ok(), "{result:?}");
                let holder = if command == 2 { &second } else { &first };
                assert_eq!(at(holder), 6., "{command} at {done:?}");
                assert!(!desk.worker.unsaved());
            }
        }
    }

    #[tokio::test]
    async fn a_drag_counts_once_whichever_commands_follow() {
        let (_folder, root) = dials();
        let (first, second) = (root.join("workspace.json"), root.join("second.json"));
        let mut desk = Desk::start(&root).await;
        let mut held = 0.;
        for _ in 0..5 {
            desk.drag();
            assert_eq!(desk.save().await, Ok(first.clone()));
            assert_eq!(at(&first), held + 6.);
            desk.drag();
            assert_eq!(desk.save_as(&second, true).await, Ok(second.clone()));
            held = at(&first);
            desk.drag();
            assert_eq!(desk.open(&first).await, Ok(first.clone()));
            assert_eq!(at(&first), held);
            desk.drag();
            assert_eq!(desk.open(&second).await, Ok(second.clone()));
            assert_eq!(at(&first), held + 6.);
            let before = at(&second);
            desk.drag();
            assert_eq!(desk.open(&first).await, Ok(first.clone()));
            assert_eq!(at(&second), before + 6.);
            held += 6.;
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
        assert_eq!(desk.open(&first).await, Ok(first.clone()));
        fs::write(&pipe, DIAL).unwrap();
        desk.rest().await;
        assert_eq!(fs::read_to_string(&first).unwrap(), DIAL);
        desk.drag();
        assert_eq!(desk.save().await, Ok(first.clone()));
        assert_eq!((at(&first), at(&second)), (6., 6.));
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

        for (path, theirs, shown) in [(&missing, 40, 40), (&first, 50, 45)] {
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
            assert_eq!((desk.value(), value(&second)), (shown, theirs));
        }
        assert_eq!((desk.worker.file(), value(&first)), (Some(&*first), 45));

        desk.begin_save_as(&second, true);
        let _ = edit_while_moving(&mut desk, 60).await;
        drop(desk);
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
        fs::rename(&alone, &moved).unwrap();
        let (_folder, other) = project("Two");
        let mut desk = Desk::start(&other).await;
        let file = moved.join("workspace.json");
        assert_eq!(desk.open(&file).await, Ok(file));
        assert_eq!((desk.project(), desk.value()), ("One", 4));
        let kinds = desk.worker.library.values().map(|kind| kind.stem.as_str());
        assert!(kinds.into_iter().any(|kind| kind == "@gemma/signals#hold"));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_copy_takes_pictures_along_and_points_to_other_files() {
        use std::os::unix::fs::symlink;
        let home = crate::editor::projects::home::tests::shared();
        let (_folder, root) = packages();
        let picture = fs::read("tests/images/cutout.png").unwrap();
        for file in [
            "assets/a.png",
            "assets/B.PNG",
            "assets/text.png",
            "target/a.png",
            ".private/a.png",
            "docs/unnamed.png",
        ] {
            let path = root.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, &picture).unwrap();
        }
        fs::write(root.join(".env"), "KEY=synthetic").unwrap();
        fs::write(root.join("Cargo.toml"), "").unwrap();
        let outside = tempfile::tempdir_in("target").unwrap();
        let outside = outside.path().canonicalize().unwrap();
        fs::write(outside.join("a.png"), &picture).unwrap();
        symlink(outside.join("a.png"), root.join("assets/link.png")).unwrap();
        let away = outside.join("a.png");
        let images = [
            "assets/a.png",
            "assets/B.PNG",
            "assets/link.png",
            "target/a.png",
            ".private/a.png",
            ".env",
            "Cargo.toml",
            "gone.png",
            away.to_str().unwrap(),
        ];
        let texts = ["assets/text.png", ".env", "Cargo.toml", "target/a.png"];
        let node = |kind: &str, key: &str, place: usize, value: &str| json!({"id": format!("{key}-{place}"), "kind": kind, "config": {key: value}});
        let mut nodes = vec![];
        for (place, path) in images.iter().enumerate() {
            nodes.push(node("@gemma/graphics#image", "path", place, path));
        }
        for (place, path) in texts.iter().enumerate() {
            nodes.push(node("@gemma/basics#text", "text", place, path));
        }
        let graph = json!({"version": 1, "graph": {"nodes": nodes}});
        fs::write(root.join("workspace.json"), graph.to_string()).unwrap();
        let mut desk = Desk::start(&root).await;
        assert_eq!(desk.worker.workspace_error, None);
        assert_eq!(
            desk.worker.snapshot.graph.nodes.len(),
            images.len() + texts.len()
        );
        let made = desk.save_as(&home.join("Asked"), false).await;
        let own = home.join("Asked");
        assert_eq!(made, Ok(own.join("workspace.json")));

        let mut found = vec![];
        let mut folders = vec![own.clone()];
        while let Some(dir) = folders.pop() {
            for entry in fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                } else {
                    found.push(path.strip_prefix(&own).unwrap().to_owned());
                }
            }
        }
        found.sort();
        let expected = ["assets/B.PNG", "assets/a.png", "workspace.json"];
        assert_eq!(found, expected.map(PathBuf::from));
        assert_eq!(fs::read(own.join("assets/a.png")).unwrap(), picture);
        let saved = json(&own.join("workspace.json"));
        let there = |path: &str| root.join(path).to_str().unwrap().to_owned();
        let expected = [
            images[0].to_owned(),
            images[1].to_owned(),
            away.to_str().unwrap().to_owned(),
            there("target/a.png"),
            there(".private/a.png"),
            there(".env"),
            there("Cargo.toml"),
            "gone.png".to_owned(),
            away.to_str().unwrap().to_owned(),
        ];
        for (place, path) in expected.iter().enumerate() {
            assert_eq!(&saved["graph"]["nodes"][place]["config"]["path"], path);
        }
        for (place, text) in texts.iter().enumerate() {
            let node = &saved["graph"]["nodes"][images.len() + place];
            assert_eq!(&node["config"]["text"], text);
        }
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
        let exists = |path: &Path| Err(Failure::Exists(path.into()));
        assert_eq!(desk.save_as(&taken, false).await, exists(&taken));
        assert_eq!(fs::read_to_string(&taken).unwrap(), "Not a workspace");
        assert_eq!(desk.worker.file(), Some(&*active));
        let short = root.join("notes");
        fs::write(&short, "Notes").unwrap();
        for replace in [false, true] {
            assert_eq!(desk.save_as(&short, replace).await, exists(&taken));
        }
        assert_eq!(fs::read_to_string(&short).unwrap(), "Notes");
        assert_eq!(fs::read_to_string(&taken).unwrap(), "Not a workspace");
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

        for (name, written) in [
            ("beat", "beat.json"),
            ("v1.2 beat", "v1.2 beat.json"),
            ("LOUD.JSON", "LOUD.JSON"),
        ] {
            assert_eq!(
                desk.save_as(&root.join(name), false).await,
                Ok(root.join(written))
            );
        }
        fs::create_dir(root.join("folder.json")).unwrap();
        for folder in ["nodes", "folder.json"] {
            assert_eq!(
                desk.save_as(&root.join(folder), true).await,
                other("This is a folder.")
            );
        }
        #[cfg(target_os = "linux")]
        {
            let result = desk.save_as(Path::new("/proc/beat"), false).await;
            let Err(Failure::Other(reason)) = result else {
                panic!("{result:?}")
            };
            assert!(reason.ends_with(')'), "{reason}");
        }
        assert_eq!(desk.worker.file(), Some(&*root.join("LOUD.JSON")));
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
        let mut desk = Desk::start(&root).await;
        assert_eq!(desk.open(&path).await, Ok(real.clone()));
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
            let exists = Err(Failure::Exists(real.clone()));
            assert_eq!(desk.save().await, exists);
            assert_eq!(fs::read_to_string(&real).unwrap(), broken);
            assert_eq!(desk.save_as(&path, true).await, Ok(real.clone()));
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
    async fn nothing_writes_over_a_file_that_did_not_load_at_the_start() {
        let lost = r#"{"version":1,"graph":{"nodes":[{"id":"x","kind":"lost"}]}}"#;
        let torn = r#"{"version":1,"graph":{"nodes":[],"connections":[
            {"from":{"node":"a","port":"b"},"to":{"node":"c","port":"d"}}
        ]}}"#;
        let newer = r#"{"version":2,"graph":{"nodes":[]}}"#;
        for (file, contents, reason) in [
            ("nodes/gauge.js", "export default {".as_bytes(), "Fix "),
            ("workspace.json", b"", "EOF"),
            ("workspace.json", br#"{"version":1,"graph":"#, "EOF"),
            ("workspace.json", b"\xff", "stream did not contain"),
            ("workspace.json", newer.as_bytes(), "Unsupported"),
            ("workspace.json", lost.as_bytes(), "x uses missing"),
            ("workspace.json", torn.as_bytes(), "unknown node"),
        ] {
            let (_folder, root) = project("One");
            fs::write(root.join(file), contents).unwrap();
            let active = root.join("workspace.json");
            let original = fs::read(&active).unwrap();
            let mut desk = Desk::start(&root).await;
            let error = desk.worker.workspace_error.clone().unwrap();
            assert!(error.starts_with(reason), "{error}");
            assert!(desk.worker.ready() && desk.worker.never_loaded(), "{error}");
            assert!(!desk.worker.unsaved(), "{error}");
            desk.worker.save_workspace(desk.layout.clone());
            assert!(!desk.worker.unsaved(), "{error}");
            assert_eq!(desk.save().await, other(UNLOADED), "{error}");
            for name in ["workspace.json", "workspace", "nodes/../workspace.json"] {
                for replace in [false, true] {
                    let result = desk.save_as(&root.join(name), replace).await;
                    assert_eq!(result, other(UNLOADED), "{error} {name} {replace}");
                }
            }
            assert_eq!(desk.worker.file(), Some(&*active));
            assert!(
                desk.worker.never_loaded() && !desk.worker.unsaved(),
                "{error}"
            );
            desk.worker.write(desk.layout.clone());
            drop(desk);
            assert_eq!(fs::read(&active).unwrap(), original, "{error}");
            assert_eq!(fs::read_dir(&root).unwrap().count(), 2, "{error}");
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn no_link_leads_around_the_guard_of_a_file_that_did_not_load() {
        use std::os::unix::fs::symlink;
        let (_folder, root) = project("One");
        let (active, real) = (root.join("workspace.json"), root.join("real.json"));
        fs::write(root.join("nodes/gauge.js"), "export default {").unwrap();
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
            "real",
            "link.json",
            "again/workspace.json",
            "hard.json",
        ] {
            for replace in [false, true] {
                let result = desk.save_as(&root.join(name), replace).await;
                assert_eq!(result, other(UNLOADED), "{name} {replace}");
            }
        }
        drop(desk);
        assert_eq!(fs::read(&real).unwrap(), original);
        assert!(active.is_symlink());
    }

    #[tokio::test]
    async fn edits_beside_a_file_that_did_not_load_can_go_to_another_one() {
        let (_folder, root) = project("One");
        let [active, second, rescue] =
            ["workspace", "second", "rescue"].map(|name| root.join(name).with_extension("json"));
        let gauge = root.join("nodes/gauge.js");
        let code = fs::read_to_string(&gauge).unwrap();
        fs::write(root.join("nodes/spare.js"), &code).unwrap();
        fs::write(&gauge, "export default {").unwrap();
        fs::write(&second, text(20).replace("gauge", "spare")).unwrap();
        let original = fs::read(&active).unwrap();
        let mut desk = Desk::start(&root).await;

        desk.add("spare");
        assert!(desk.worker.unsaved());
        desk.settle().await;
        assert!(desk.worker.unsaved());
        let id = desk.worker.snapshot.graph.nodes[0].id.clone();
        desk.worker.queue(Edit::Delete([id].into()));
        desk.settle().await;
        assert!(!desk.worker.unsaved());
        desk.worker.queue(Edit::SimulationHz(250));
        desk.add("spare");
        desk.settle().await;
        let made = desk.worker.snapshot.graph.clone();

        assert_eq!(desk.save().await, other(UNLOADED));
        assert_eq!(desk.save_as(&active, true).await, other(UNLOADED));
        let Err(Failure::Unsaved(reason)) = desk.open(&second).await else {
            panic!("lost an edit")
        };
        assert!(reason.starts_with("Fix "), "{reason}");
        assert!(desk.worker.never_loaded() && desk.worker.unsaved());
        assert_eq!(desk.worker.snapshot.graph, made);

        assert_eq!(desk.save_as(&rescue, false).await, Ok(rescue.clone()));
        assert!(!desk.worker.never_loaded() && !desk.worker.unsaved());
        assert_eq!(graph(&rescue), made);
        let id = made.nodes[0].id.as_str();
        desk.worker.set_field(id, "value", json!(7));
        desk.settle().await;
        assert_eq!(value(&rescue), 7);
        fs::write(&gauge, code).unwrap();
        desk.rest().await;
        assert_eq!((desk.value(), value(&rescue)), (7, 7));
        assert_eq!(fs::read(&active).unwrap(), original);
        assert_eq!(desk.open(&active).await, Ok(active));
        assert_eq!(desk.value(), 1);
    }

    #[tokio::test]
    async fn a_file_that_did_not_load_comes_back_as_soon_as_it_can() {
        let (_folder, root) = project("One");
        let (active, copy) = (
            root.join("workspace.json"),
            root.join("workspace.globals.json"),
        );
        let old = json!({"version":1, "graph":{
            "nodes":[{"id":"g", "kind":"gauge", "config":{"value":1}}],
            "globals":{"Level":{"node":"g", "port":"value"}}
        }})
        .to_string();
        fs::write(&active, &old).unwrap();
        let gauge = root.join("nodes/gauge.js");
        let code = fs::read_to_string(&gauge).unwrap();
        fs::write(&gauge, "export default {").unwrap();
        let mut desk = Desk::start(&root).await;
        assert_eq!(desk.save_as(&active, true).await, other(UNLOADED));
        fs::write(root.join("nodes/spare.js"), &code).unwrap();
        let spare = |desk: &Desk| desk.worker.library.values().any(|t| t.stem == "spare");
        desk.until(spare).await;
        desk.settle().await;
        assert!(desk.worker.never_loaded() && !desk.worker.unsaved());

        fs::write(&gauge, code).unwrap();
        desk.until(|desk| !desk.worker.never_loaded()).await;
        desk.settle().await;
        assert!(desk.worker.sound() && !desk.worker.unsaved());
        assert_eq!(desk.value(), 1);
        assert_eq!(fs::read_to_string(&active).unwrap(), old);
        assert!(!copy.exists());
        desk.set(5);
        desk.settle().await;
        assert_eq!(value(&active), 5);
        assert_eq!(fs::read_to_string(&copy).unwrap(), old);

        fs::write(&active, "{").unwrap();
        desk.until(|desk| desk.worker.workspace_error.is_some())
            .await;
        desk.set(6);
        desk.settle().await;
        assert!(!desk.worker.never_loaded() && desk.worker.unsaved());
        assert_eq!(desk.save().await, Err(Failure::Exists(active.clone())));
        assert_eq!(fs::read_to_string(&active).unwrap(), "{");
        assert_eq!(desk.save_as(&active, true).await, Ok(active.clone()));
        assert_eq!(value(&active), 6);
    }

    #[tokio::test]
    async fn open_goes_on_from_a_file_that_did_not_load() {
        let (_folder, root) = project("One");
        let (active, second) = (root.join("workspace.json"), root.join("second.json"));
        write(&second, 20);
        fs::write(&active, "{").unwrap();
        let mut desk = Desk::start(&root).await;
        desk.worker.save_workspace(desk.layout.clone());
        assert!(matches!(desk.open(&active).await, Err(Failure::Other(_))));
        assert!(desk.worker.never_loaded());
        assert_eq!(desk.open(&second).await, Ok(second.clone()));
        assert!(!desk.worker.never_loaded());
        desk.set(21);
        desk.settle().await;
        assert_eq!(value(&second), 21);
        assert_eq!(fs::read_to_string(&active).unwrap(), "{");

        let mut desk = Desk::start(&root).await;
        assert!(desk.worker.never_loaded());
        write(&active, 2);
        assert_eq!(desk.open(&active).await, Ok(active.clone()));
        assert!(!desk.worker.never_loaded());
        desk.set(desk.value() + 1);
        desk.settle().await;
        assert_eq!(value(&active), 3);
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
            error.is_some_and(|error| error.starts_with("File removed"))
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
        let empty = r#"{"version":1,"graph":{"nodes":[]}}"#;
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
            std::thread::sleep(Duration::from_millis(60 * round as u64));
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

            let source = &*desk.worker.library["gauge"].source;
            let named = |name: &str| source.replace("One", name);
            let (applied, edited) = (named("Applied"), named("Edited"));
            let restored = source.to_owned();
            let kind = Destination::Kind("gauge".into());
            desk.worker.queue(Edit::Publish(kind, applied.clone()));
            desk.settle().await;
            let code = one.join("nodes/gauge.js");
            assert_eq!(fs::read_to_string(&code).unwrap(), applied);
            for (text, name) in [(&edited, "Edited"), (&restored, "One")] {
                fs::write(&code, text).unwrap();
                desk.until(|desk| {
                    let kind = &desk.worker.snapshot.graph.nodes[0].kind;
                    desk.worker.library[kind].metadata.name == name
                })
                .await;
            }

            let next = folder.join("next.json");
            assert_eq!(desk.save_as(&next, false).await, Ok(next.clone()));
            assert_eq!(json(&next)["project"], json!(one));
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
            assert_eq!(desk.open(&link).await, Ok(file.clone()));
            at_home(&desk, &one);
        }
    }

    #[tokio::test]
    async fn a_project_that_is_gone_leaves_the_start_folder_and_says_so() {
        let (_two, two) = project("Two");
        let (_bare, bare) = folder();
        fs::write(two.join("notes.txt"), "").unwrap();
        for gone in ["../gone", "/no such folder", "notes.txt"] {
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
            let text = line(&file);
            let mut desk = Desk::start(&bare).await;
            assert_eq!(desk.worker.snapshot.project.root, bare);
            assert!(desk.worker.project_warning.is_some());
            let error = desk.worker.workspace_error.as_ref().unwrap();
            assert!(error.contains("missing library node"), "{error}");
            desk.worker.save_workspace(Layout::default());
            desk.rest().await;
            assert_eq!(fs::read_to_string(&file).unwrap(), text);
        }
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
            good.replace("\"version\":1", "\"version\":2"),
            good.replace("\"graph\"", "\"graf\""),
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
                error.is_some_and(|error| error.contains(one.to_str().unwrap()))
            };
            desk.until(told).await;
            desk.worker.queue(Edit::Add("gauge".into(), Pos::default()));
            fs::write(two.join("nodes/extra.js"), "export default {}").unwrap();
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

            assert_eq!(desk.discard_and_open(&file).await, Ok(file.clone()));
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

        let mut desk = Desk::start(&two).await;
        assert_eq!(desk.project(), "Two");
        assert_eq!(desk.open(&outside).await, Ok(outside.clone()));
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
            assert_eq!(desk.open(&outside).await, Ok(outside.clone()));
            assert_eq!(desk.project(), project);
            desk.set(desk.value() + 1);
            desk.settle().await;
            assert_eq!(json(&outside)["project"], json!(named));
            assert_eq!(desk.open(&back).await, Ok(back.clone()));
        }
    }
}
