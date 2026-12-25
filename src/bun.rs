use crate::{
    profiler,
    project::moved,
    scripts::{Scripts, embedded_ui, wrapped},
    words,
};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    fs::File,
    io::{self, BufRead, BufReader, Read, Seek, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    sync::{Arc, Condvar, Mutex},
    time::{Duration, Instant},
};
use tempfile::NamedTempFile;

mod preview;
mod program;
mod starved;
pub use preview::{Ahead, Basis, Presenter, PreviewFrame, Rooms};
pub use starved::Starved;
use starved::this_thread;

#[derive(Default)]
struct State {
    child: Option<Child>,
    beat: Option<Beat>,
    starved: Option<Starved>,
    limit: Duration,
    deadline: Option<Instant>,
    asking: u32,
    expired: bool,
    job: bool,
    cancelled: bool,
    ended: bool,
    stopped: bool,
    broken: bool,
    running: bool,
    starting: bool,
    unwatched: bool,
    validation: Option<Interrupt>,
    stuck: Option<usize>,
}

impl State {
    fn halted(&self) -> bool {
        self.ended || self.job && self.cancelled
    }
}

pub const SHIPPED_CORE: &str = "gemma:core";
fn toolkit(source: &str) -> Option<String> {
    (source != embedded_ui()).then(|| wrapped(source))
}

const HALTED: &str = "This was stopped.";
const ENDLESS: &str = "The code never finished and was stopped.";
const CRASHED: &str = "The engine crashed.";
const START: Duration = Duration::from_secs(30);

fn patience(budget: Duration) -> Duration {
    budget * 9 / 8 + Duration::from_secs(1)
}

struct Beat {
    file: NamedTempFile,
    count: u32,
    node: u32,
}

impl Beat {
    fn new() -> io::Result<Self> {
        let mut file = tempfile::Builder::new().suffix(".beat").tempfile()?;
        file.write_all(&[0; 12])?;
        Ok(Self {
            file,
            count: 0,
            node: 0,
        })
    }

    fn moves(&mut self) -> Option<Duration> {
        let mut cells = [0; 12];
        let mut file = self.file.as_file();
        if file.rewind().is_err() || file.read_exact(&mut cells).is_err() {
            return None;
        }
        let [count, node, wait] =
            [0, 4, 8].map(|at| u32::from_ne_bytes(*cells[at..].first_chunk().unwrap()));
        self.node = node;
        let moved = std::mem::replace(&mut self.count, count) != count;
        moved.then(|| Duration::from_millis(wait.into()))
    }
}

#[derive(Clone, Default)]
pub struct Interrupt(Arc<(Mutex<State>, Condvar)>);

impl Interrupt {
    pub fn job<T>(&self, work: impl FnOnce() -> T) -> T {
        self.0.0.lock().unwrap().job = true;
        let result = work();
        self.0.0.lock().unwrap().job = false;
        result
    }

    pub fn cancel(&self) {
        self.halt(|state| state.cancelled = true);
    }

    pub fn resume(&self) {
        self.0.0.lock().unwrap().cancelled = false;
    }

    pub fn end(&self) {
        self.halt(|state| state.ended = true);
    }

    fn halt(&self, order: impl FnOnce(&mut State)) {
        let mut state = self.0.0.lock().unwrap();
        order(&mut state);
        if !state.halted() {
            return;
        }
        if state.running {
            state.broken = true;
            if let Some(child) = &mut state.child {
                let _ = child.kill();
            }
        } else if let Some(stage) = state.validation.take() {
            drop(state);
            stage.end();
        }
    }

    pub fn ended(&self) -> bool {
        self.0.0.lock().unwrap().ended
    }

    pub fn stopped(&self) -> bool {
        self.0.0.lock().unwrap().stopped
    }

    fn watch(&self, budget: Duration) {
        {
            let mut state = self.0.0.lock().unwrap();
            state.beat = Beat::new().ok();
            state.limit = patience(budget);
        }
        let shared = self.0.clone();
        std::thread::spawn(move || {
            let (lock, wake) = &*shared;
            let mut state = lock.lock().unwrap();
            while !state.stopped {
                if let Some(deadline) = state.deadline {
                    let limit = state.limit;
                    if let Some(wait) = state.beat.as_mut().and_then(Beat::moves) {
                        let limit = limit.max(patience(wait));
                        state.deadline = Some(Instant::now() + limit);
                        state.starved = None;
                        state = wake.wait_timeout(state, limit / 16).unwrap().0;
                        continue;
                    }
                    let process = state.child.as_ref().map_or(0, Child::id);
                    let asking = state.asking;
                    let first = state.starved.is_none();
                    let starved = state.starved.get_or_insert_default();
                    let waited = starved.turns_since(process, asking);
                    let deadline = if first {
                        deadline.max(Instant::now() + limit)
                    } else {
                        deadline + waited
                    };
                    state.deadline = Some(deadline);
                    let left = deadline.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        state.expired = true;
                        state.deadline = None;
                        let node = state.beat.as_ref().map_or(0, |beat| beat.node as usize);
                        state.stuck = node.checked_sub(1);
                        if let Some(child) = &mut state.child {
                            let _ = child.kill();
                        }
                    } else {
                        state = wake.wait_timeout(state, left.min(limit / 16)).unwrap().0;
                    }
                } else {
                    state.unwatched = true;
                    state = wake.wait(state).unwrap();
                    state.unwatched = false;
                }
            }
        });
    }

    fn close(&self) {
        let mut state = self.0.0.lock().unwrap();
        if let Some(mut child) = state.child.take() {
            drop(state);
            let mut starved = Starved::default();
            let mut more = starved.since(child.id()) + Duration::from_millis(150);
            while more > Duration::from_millis(10) {
                let end = Instant::now() + more;
                while Instant::now() < end {
                    if matches!(child.try_wait(), Ok(Some(_))) {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(1));
                }
                more = starved.since(child.id());
            }
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

pub(crate) enum Response {
    Json(Vec<u8>),
    Blocks { json: Vec<u8>, blocks: Vec<Vec<u8>> },
    Buffer { floats: bool, bytes: Vec<u8> },
}

pub(crate) struct PlanStep {
    pub id: String,
    pub json: Arc<Vec<u8>>,
    pub look: Vec<u8>,
}

impl PlanStep {
    pub fn write(&self, whole: bool, bytes: &mut Vec<u8>) {
        bytes.extend(b"{\"look\":");
        bytes.extend(&self.look);
        bytes.push(b',');
        if whole {
            bytes.extend(&self.json[1..]);
        } else {
            bytes.extend(b"\"id\":");
            serde_json::to_writer(&mut *bytes, &self.id).expect("plan entry");
            bytes.push(b'}');
        }
    }
}

#[derive(Default)]
pub(crate) struct Plan {
    steps: Vec<Arc<PlanStep>>,
    hz: u32,
}

impl Plan {
    fn new(steps: Vec<Arc<PlanStep>>, hz: u32, previous: Option<&Plan>) -> Self {
        let old: HashMap<_, _> = previous
            .into_iter()
            .flat_map(|plan| &plan.steps)
            .map(|step| (step.id.as_str(), step))
            .collect();
        let steps = steps
            .into_iter()
            .map(|step| match old.get(step.id.as_str()) {
                Some(same) if same.json == step.json => {
                    if same.look == step.look {
                        return Arc::clone(same);
                    }
                    Arc::new(PlanStep {
                        id: step.id.clone(),
                        json: same.json.clone(),
                        look: step.look.clone(),
                    })
                }
                _ => step,
            })
            .collect();
        Self { steps, hz }
    }

    fn with_look(&self, id: &str, look: &[u8]) -> Self {
        let steps = self.steps.iter().map(|step| {
            if step.id != id {
                return step.clone();
            }
            Arc::new(PlanStep {
                id: step.id.clone(),
                json: step.json.clone(),
                look: look.to_vec(),
            })
        });
        Self {
            steps: steps.collect(),
            hz: self.hz,
        }
    }

    fn has(&self, step: &Arc<PlanStep>) -> bool {
        self.steps.iter().any(|own| Arc::ptr_eq(own, step))
    }

    fn keep<T>(&self, entries: &mut HashMap<String, T>) {
        let ids: HashSet<_> = self.steps.iter().map(|step| step.id.as_str()).collect();
        entries.retain(|id, _| ids.contains(id.as_str()));
    }

    fn request(&self, operation: &str, previous: Option<&Plan>) -> Vec<u8> {
        let known: HashMap<_, _> = previous
            .filter(|plan| plan.hz == self.hz)
            .into_iter()
            .flat_map(|plan| &plan.steps)
            .map(|step| (step.id.as_str(), step))
            .collect();
        let ids: Vec<_> = self.steps.iter().map(|step| &step.id).collect();
        let mut bytes = serde_json::to_vec(&(operation, ids)).expect("plan header");
        bytes.pop();
        bytes.extend(b",[");
        let mut first = true;
        for step in &self.steps {
            let old = known.get(step.id.as_str());
            if old.is_some_and(|old| Arc::ptr_eq(old, step)) {
                continue;
            }
            if !std::mem::take(&mut first) {
                bytes.push(b',');
            }
            let whole = old.is_none_or(|old| !Arc::ptr_eq(&old.json, &step.json));
            step.write(whole, &mut bytes);
        }
        bytes.extend(format!("],{}]\n", self.hz).bytes());
        bytes
    }
}

struct Stuck {
    step: Arc<PlanStep>,
    display: bool,
}

impl Stuck {
    fn request(&self) -> Vec<u8> {
        format!("{}\n", json!(["disable", self.step.id, self.display])).into_bytes()
    }
}

#[derive(Default)]
struct Disabled(Vec<Stuck>);

impl Disabled {
    fn add(&mut self, interrupt: &Interrupt, plan: &Plan) -> bool {
        let Some(code) = interrupt.0.0.lock().unwrap().stuck.take() else {
            return false;
        };
        let Some(step) = plan.steps.get(code / 2) else {
            return false;
        };
        let display = code % 2 == 1;
        let known = |old: &Stuck| old.display == display && Arc::ptr_eq(&old.step, step);
        if self.0.iter().any(known) {
            return false;
        }
        let step = step.clone();
        self.0.push(Stuck { step, display });
        true
    }

    fn keep(&mut self, plan: &Plan) {
        self.0.retain(|stuck| plan.has(&stuck.step));
    }

    fn requests(&self) -> Vec<Arc<Vec<u8>>> {
        self.0.iter().map(|s| Arc::new(s.request())).collect()
    }
}

struct Pipes {
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    ours: Option<NamedTempFile>,
    theirs: Option<File>,
    recording: Option<u64>,
}

impl Pipes {
    fn send(&mut self, bytes: &[u8], blocks: &[&[u8]]) -> io::Result<Result<Response, String>> {
        let recording = profiler::recording();
        if recording != self.recording {
            let command = format!("[\"profile\",{}]\n", recording.is_some());
            self.recording = recording;
            let _ = self.exchange(command.as_bytes(), &[])?;
        }
        let _span = profiler::named_span(|| {
            let name = bytes[2..].split(|b| *b == b'"').next().unwrap_or_default();
            format!("request: {}", String::from_utf8_lossy(name))
        });
        self.exchange(bytes, blocks)
    }

    fn exchange(&mut self, bytes: &[u8], blocks: &[&[u8]]) -> io::Result<Result<Response, String>> {
        self.lend(blocks)?;
        self.input.write_all(bytes)?;
        let mut blocks = Vec::new();
        let (kind, line) = loop {
            let mut kind = [0];
            if self.output.read(&mut kind)? == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            let mut line = Vec::new();
            self.output.read_until(b'\n', &mut line)?;
            line.pop();
            match kind[0] {
                b'p' => {
                    if let Some(epoch) = self.recording {
                        profiler::merge(serde_json::from_slice(&line)?, epoch);
                    }
                }
                b's' => {
                    let path: PathBuf = serde_json::from_slice(&line)?;
                    self.theirs = Some(gemma_shared::open(&path)?);
                }
                b'm' => blocks.push(self.block(&line)?),
                kind => break (kind, words::spell(line)),
            }
        };
        match kind {
            b'j' if blocks.is_empty() => Ok(Ok(Response::Json(line))),
            b'j' => Ok(Ok(Response::Blocks { json: line, blocks })),
            b'e' => Ok(Err(serde_json::from_slice(&line)
                .unwrap_or_else(|_| String::from_utf8_lossy(&line).into_owned()))),
            b'b' | b'f' => Ok(Ok(Response::Buffer {
                floats: kind == b'f',
                bytes: self.block(&line)?,
            })),
            _ => Err(io::ErrorKind::InvalidData.into()),
        }
    }

    fn lend(&mut self, blocks: &[&[u8]]) -> io::Result<()> {
        if blocks.is_empty() {
            return Ok(());
        }
        if self.ours.is_none() {
            let ours = self.ours.insert(gemma_shared::make()?);
            writeln!(self.input, "s{}", json!(ours.path()))?;
        }
        let Some(ours) = &mut self.ours else {
            return Ok(());
        };
        ours.rewind()?;
        let mut at = 0;
        for block in blocks {
            ours.write_all(block)?;
            writeln!(self.input, "m[{at},{}]", block.len())?;
            at += block.len();
        }
        Ok(())
    }

    fn block(&self, place: &[u8]) -> io::Result<Vec<u8>> {
        let (at, size) = serde_json::from_slice(place)?;
        let theirs = self.theirs.as_ref().ok_or(io::ErrorKind::InvalidData)?;
        gemma_shared::read(theirs, at, size)
    }
}

pub(crate) struct Bun {
    root: PathBuf,
    scripts: Arc<Scripts>,
    prelude: String,
    ui: String,
    budget: Option<Duration>,
    pub interrupt: Interrupt,
    pipes: Option<Pipes>,
    session: Arc<()>,
    resets: usize,
    setup: Arc<Vec<Arc<Vec<u8>>>>,
    plan: Option<(&'static str, Arc<Plan>)>,
    samples: preview::Samples,
    pub picks: Vec<usize>,
    pub rooms: Rooms,
    disabled: Disabled,
    pub restarted: bool,
    pub starts: u64,
    pub core: String,
}

pub fn program(name: &str) -> PathBuf {
    let name = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    let own = std::env::current_exe().unwrap_or_default();
    let beside = own.ancestors().skip(1).map(|folder| folder.join(&name));
    beside
        .into_iter()
        .find(|path| path.is_file())
        .unwrap_or(name.into())
}

pub fn bun_command() -> Command {
    Command::new(program("gemma-engine"))
}

impl Bun {
    pub fn new(
        root: &Path,
        scripts: Arc<Scripts>,
        prelude: &str,
        ui: &str,
        budget: Option<Duration>,
        overlay: Option<(&Path, &str)>,
        parent: Option<&Interrupt>,
    ) -> Result<Self, String> {
        let interrupt = Interrupt::default();
        if let Some(parent) = parent {
            let mut state = parent.0.0.lock().unwrap();
            if state.halted() {
                return Err(HALTED.into());
            }
            state.validation = Some(interrupt.clone());
        }
        if let Some(budget) = budget {
            interrupt.watch(budget);
        }
        let mut bun = Self {
            root: root.to_owned(),
            scripts: scripts.clone(),
            prelude: prelude.to_owned(),
            ui: ui.to_owned(),
            budget,
            interrupt,
            pipes: None,
            session: Arc::new(()),
            resets: 0,
            setup: Arc::default(),
            plan: None,
            samples: Default::default(),
            picks: Vec::new(),
            rooms: None,
            disabled: Disabled::default(),
            restarted: false,
            starts: 0,
            core: String::new(),
        };
        let core = bun.request(&json!(["init", {
            "timeout":budget.map(|t| t.as_millis().max(1)),
            "file":scripts.program()?,
            "libraries":scripts.libraries,
            "apart":scripts.apart,
            "programs":{"film": program("gemma-film"), "live": program("gemma-live"), "save": program("gemma")},
            "defaultHz":crate::DEFAULT_SIMULATION_HZ,
            "prelude":prelude,
            "ui":toolkit(ui),
            "overlay":overlay,
        }]))?;
        if let Response::Json(core) = core {
            bun.core = serde_json::from_slice(&core).unwrap_or_default();
        }
        Ok(bun)
    }

    pub fn validation(&self, overlay: Option<(&Path, &str)>) -> Result<Self, String> {
        Self::new(
            &self.root,
            self.scripts.clone(),
            &self.prelude,
            &self.ui,
            self.budget,
            overlay,
            Some(&self.interrupt),
        )
    }

    pub fn move_to(&mut self, from: &Path, to: &Path) -> Result<(), String> {
        self.root = moved(&self.root, from, to);
        self.session = Arc::new(());
        for command in Arc::make_mut(&mut self.setup) {
            let mut request: Value = serde_json::from_slice(command).map_err(|e| e.to_string())?;
            if request[0] == "register"
                && let Some(origin) = request[3].as_str()
            {
                request[3] = json!(moved(Path::new(origin), from, to));
                let mut bytes = serde_json::to_vec(&request).map_err(|e| e.to_string())?;
                bytes.push(b'\n');
                *command = Arc::new(bytes);
            }
        }
        self.request(&json!(["move", from, to])).map(drop)
    }

    fn spawn(&mut self) -> Result<(), String> {
        let beat = {
            let state = self.interrupt.0.0.lock().unwrap();
            state.beat.as_ref().map(|beat| beat.file.path().to_owned())
        };
        let start = format!("require({})", json!(self.scripts.program()?));
        let mut child = bun_command()
            .current_dir(&self.root)
            .args(["--no-install", "--eval", &start])
            .args(beat)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| match e.kind() {
                std::io::ErrorKind::NotFound if self.root.is_dir() => {
                    "Gemma's engine is missing. Install Gemma again.".into()
                }
                _ => format!("Cannot start Bun in {}: {e}.", self.root.display()),
            })?;
        let pipes = Pipes {
            input: child.stdin.take().unwrap(),
            output: BufReader::new(child.stdout.take().unwrap()),
            ours: None,
            theirs: None,
            recording: None,
        };
        {
            let mut state = self.interrupt.0.0.lock().unwrap();
            state.child = Some(child);
            state.starting = true;
        }
        self.pipes = Some(pipes);
        self.starts += 1;
        let plan = self
            .plan
            .as_ref()
            .map(|(operation, plan)| Arc::new(plan.request(operation, None)));
        let disabled = self.disabled.requests();
        for command in self.setup.iter().chain(&plan).chain(&disabled) {
            Self::send(
                &self.interrupt,
                self.budget,
                self.pipes.as_mut().unwrap(),
                command,
                &[],
            )?;
        }
        Ok(())
    }

    fn send(
        interrupt: &Interrupt,
        budget: Option<Duration>,
        pipes: &mut Pipes,
        bytes: &[u8],
        blocks: &[&[u8]],
    ) -> Result<Response, String> {
        let (lock, wake) = &*interrupt.0;
        {
            let mut state = lock.lock().unwrap();
            if state.halted() {
                return Err(HALTED.into());
            }
            state.running = true;
            if budget.is_some() {
                let start = std::mem::take(&mut state.starting).then_some(START);
                state.deadline = Some(Instant::now() + state.limit + start.unwrap_or_default());
                state.starved = None;
                state.asking = this_thread();
                if state.unwatched {
                    wake.notify_one();
                }
            }
        }
        let result = pipes.send(bytes, blocks);
        let mut state = lock.lock().unwrap();
        state.deadline = None;
        state.running = false;
        state.broken |= result.is_err() || state.expired;
        if std::mem::take(&mut state.expired) {
            return Err(ENDLESS.into());
        }
        if state.halted() {
            return Err(HALTED.into());
        }
        result.map_err(|_| CRASHED.to_owned())?
    }

    fn forward(&mut self, bytes: &[u8]) -> Result<Response, String> {
        self.forward_blocks(bytes, &[])
    }

    fn forward_blocks(&mut self, bytes: &[u8], blocks: &[&[u8]]) -> Result<Response, String> {
        Self::send(
            &self.interrupt,
            self.budget,
            self.pipes.as_mut().unwrap(),
            bytes,
            blocks,
        )
    }

    fn call(&mut self, bytes: &[u8], blocks: &[&[u8]]) -> Result<Response, String> {
        loop {
            let result = self.attempt(bytes, blocks);
            let Some(("live", plan)) = &self.plan else {
                return result;
            };
            if !self.disabled.add(&self.interrupt, plan) {
                return result;
            }
        }
    }

    fn attempt(&mut self, bytes: &[u8], blocks: &[&[u8]]) -> Result<Response, String> {
        let dead = {
            let mut state = self.interrupt.0.0.lock().unwrap();
            if state.halted() {
                return Err(HALTED.into());
            }
            std::mem::take(&mut state.broken)
        };
        if dead {
            self.stop();
            self.restarted |= matches!(self.plan, Some(("live", _)));
        }
        if self.pipes.is_none()
            && let Err(error) = self.spawn()
        {
            self.stop();
            return Err(error);
        }
        self.forward_blocks(bytes, blocks)
    }

    pub fn request(&mut self, request: &Value) -> Result<Response, String> {
        self.request_with(request, &[])
    }

    pub fn request_with(
        &mut self,
        request: &Value,
        blocks: &[Vec<u8>],
    ) -> Result<Response, String> {
        let op = request[0].as_str().unwrap();
        let mut bytes = serde_json::to_vec(request).map_err(|e| e.to_string())?;
        bytes.push(b'\n');
        let blocks: Vec<_> = blocks.iter().map(Vec::as_slice).collect();
        let result = self.call(&bytes, &blocks)?;
        match op {
            "init" | "register" => Arc::make_mut(&mut self.setup).push(Arc::new(bytes)),
            "installUi" => {
                let mut init: Value = serde_json::from_slice(&self.setup[0]).unwrap();
                init[1]["ui"] = request[1].clone();
                let mut data = serde_json::to_vec(&init).unwrap();
                data.push(b'\n');
                Arc::make_mut(&mut self.setup)[0] = Arc::new(data);
            }
            "clearBuffers" => self.plan = None,
            "reset" => {
                self.resets += 1;
                self.disabled = Disabled::default();
            }
            _ => {}
        }
        Ok(result)
    }

    pub fn install_ui(&mut self, source: &str) -> Result<(), String> {
        self.request(&json!(["installUi", toolkit(source)]))?;
        source.clone_into(&mut self.ui);
        Ok(())
    }

    pub fn install(
        &mut self,
        operation: &'static str,
        steps: Vec<Arc<PlanStep>>,
        hz: u32,
    ) -> Result<(), String> {
        let previous = self
            .plan
            .as_ref()
            .filter(|(installed, _)| *installed == operation && operation == "live")
            .map(|(_, plan)| plan.clone());
        let plan = Plan::new(steps, hz, previous.as_deref());
        self.call(&plan.request(operation, previous.as_deref()), &[])?;
        self.samples.forget(&plan);
        self.disabled.keep(&plan);
        self.plan = Some((operation, Arc::new(plan)));
        Ok(())
    }

    pub fn look(&mut self, id: &str, look: &Value) -> Result<(), String> {
        let Some(("live", plan)) = &self.plan else {
            return Err("No live plan".into());
        };
        let bytes = serde_json::to_vec(look).map_err(|error| error.to_string())?;
        let next = Arc::new(plan.with_look(id, &bytes));
        self.request(&json!(["look", id, look]))?;
        self.disabled.keep(&next);
        self.plan = Some(("live", next));
        Ok(())
    }

    fn stop(&mut self) {
        self.pipes = None;
        self.interrupt.close();
    }
}

impl Drop for Bun {
    fn drop(&mut self) {
        self.stop();
        self.interrupt.0.0.lock().unwrap().stopped = true;
        self.interrupt.0.1.notify_one();
    }
}
