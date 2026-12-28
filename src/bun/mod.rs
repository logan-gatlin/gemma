use crate::{
    FrameRate,
    project::moved,
    scripts::{Scripts, embedded_ui, wrapped},
};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    io::{self, Read, Seek, Write},
    path::{Path, PathBuf},
    process::{Child, Command},
    sync::{
        Arc, Condvar, Mutex, Weak,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};
use tempfile::NamedTempFile;

#[cfg_attr(target_family = "wasm", path = "../../website/engine/src/pipes.rs")]
mod pipes;
mod preview;
#[cfg(not(target_family = "wasm"))]
mod program;
#[cfg(not(target_family = "wasm"))]
pub use program::script;
mod starved;
use pipes::Pipes;
#[cfg(not(target_family = "wasm"))]
pub use pipes::force;
pub(crate) use preview::Asks;
pub use preview::{
    Ahead, Basis, Numbered, Presenter, PreviewFrame, PreviewTicket, PreviewView, RemoteCards,
};
pub use starved::Starved;
use starved::this_thread;

#[derive(Default)]
struct State {
    child: Option<Child>,
    #[cfg(not(target_family = "wasm"))]
    closing: Option<pipes::Reports>,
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
    ready: Option<Box<dyn Fn() + Send>>,
    unheard: bool,
    validation: Option<Interrupt>,
    stuck: Option<usize>,
}

impl State {
    fn halted(&self) -> bool {
        self.ended || self.job && self.cancelled
    }
}

static LEAVING: Mutex<Vec<(PathBuf, JoinHandle<()>)>> = Mutex::new(Vec::new());

pub fn left() {
    static EXIT: std::sync::Once = std::sync::Once::new();
    EXIT.call_once(|| {
        #[cfg(not(target_family = "wasm"))]
        pipes::finish();
        drain(None);
    });
}

fn drain(root: Option<&Path>) {
    loop {
        {
            let mut leaving = LEAVING.lock().unwrap();
            leaving.retain(|(_, engine)| !engine.is_finished());
            if !leaving
                .iter()
                .any(|(path, _)| root.is_none_or(|root| root == path))
            {
                return;
            }
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

static REHEARSES: AtomicBool = AtomicBool::new(false);

pub fn rehearse() {
    REHEARSES.store(true, Ordering::Relaxed);
}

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
        file.write_all(&[0; 16])?;
        Ok(Self {
            file,
            count: 0,
            node: 0,
        })
    }

    fn end(&mut self) -> io::Result<()> {
        self.file.seek(io::SeekFrom::Start(12))?;
        self.file.write_all(&1_u32.to_ne_bytes())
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

type Shared = (Mutex<State>, Condvar);

#[derive(Clone, Default)]
pub struct Interrupt(Arc<Shared>);

impl Interrupt {
    pub fn on_ready(&self, notify: impl Fn() + Send + 'static) {
        let mut state = self.0.0.lock().unwrap();
        if std::mem::take(&mut state.unheard) {
            notify();
        }
        state.ready = Some(Box::new(notify));
    }

    #[cfg(not(target_family = "wasm"))]
    fn ready(&self) {
        let mut state = self.0.0.lock().unwrap();
        match &state.ready {
            Some(notify) => notify(),
            None => state.unheard = true,
        }
    }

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
        let ended = state.ended;
        order(&mut state);
        if ended || !state.halted() {
            return;
        }
        if state.running && state.ended {
            state.deadline = None;
            if let Some(beat) = state.beat.as_mut() {
                let _ = beat.end();
            }
            #[cfg(not(target_family = "wasm"))]
            pipes::ending(self.clone());
        } else if state.running {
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

    pub fn allowed_time(&self) -> bool {
        self.0
            .0
            .try_lock()
            .is_ok_and(|state| state.deadline.is_some_and(|until| until > Instant::now()))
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

    #[cfg(not(target_family = "wasm"))]
    fn close(&self, root: &Path) {
        let mut leaving = LEAVING.lock().unwrap();
        let mut state = self.0.0.lock().unwrap();
        if let Some(child) = state.child.take() {
            let reports = state.closing.take().unwrap();
            leaving.retain(|(_, engine)| !engine.is_finished());
            leaving.push((
                root.to_owned(),
                std::thread::spawn(move || Pipes::leave(child, reports)),
            ));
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
    pub kind: String,
    pub json: Vec<u8>,
}

#[derive(Default)]
pub(crate) struct Plan {
    steps: Vec<Arc<PlanStep>>,
    ticks: FrameRate,
    away: Vec<String>,
}

impl Plan {
    fn new(steps: Vec<Arc<PlanStep>>, ticks: FrameRate, previous: Option<&Plan>) -> Self {
        let old: HashMap<_, _> = previous
            .into_iter()
            .flat_map(|plan| &plan.steps)
            .map(|step| (step.id.as_str(), step))
            .collect();
        let steps = steps
            .into_iter()
            .map(|step| match old.get(step.id.as_str()) {
                Some(same) if same.json == step.json => Arc::clone(same),
                _ => step,
            })
            .collect();
        Self {
            steps,
            ticks,
            away: vec![],
        }
    }

    fn has(&self, step: &Arc<PlanStep>) -> bool {
        self.steps.iter().any(|own| Arc::ptr_eq(own, step))
    }

    fn kinds(&self) -> HashMap<&str, &str> {
        let steps = self.steps.iter();
        steps.map(|step| (&*step.id, &*step.kind)).collect()
    }

    fn keep<T>(&self, entries: &mut HashMap<String, T>, before: &Plan) {
        if std::ptr::eq(self, before) {
            return;
        }
        let (old, now) = (before.kinds(), self.kinds());
        entries.retain(|id, _| {
            let kind = now.get(&**id);
            kind.is_some() && kind == old.get(&**id)
        });
    }

    fn request(&self, operation: &str, previous: Option<&Plan>) -> Vec<u8> {
        let known: HashMap<_, _> = previous
            .filter(|plan| plan.ticks == self.ticks)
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
            bytes.extend(&step.json);
        }
        bytes.extend(b"],");
        if operation == "compile" {
            serde_json::to_writer(&mut bytes, &self.ticks).expect("film rate");
        } else {
            bytes.extend(self.ticks.0.to_string().bytes());
        }
        if !self.away.is_empty() {
            bytes.push(b',');
            bytes.extend(gemma_shared::json(&json!(self.away)));
        }
        bytes.extend(b"]\n");
        bytes
    }
}

struct Stuck {
    step: Arc<PlanStep>,
    display: bool,
    stops: u32,
}

impl Stuck {
    fn request(&self) -> Vec<u8> {
        format!(
            "{}\n",
            json!(["disable", self.step.id, self.display, self.stops])
        )
        .into_bytes()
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
        if let Some(old) = self
            .0
            .iter_mut()
            .find(|old| old.display == display && Arc::ptr_eq(&old.step, step))
        {
            old.stops += 1;
            return display;
        }
        let step = step.clone();
        self.0.push(Stuck {
            step,
            display,
            stops: 1,
        });
        true
    }

    fn keep(&mut self, plan: &Plan) {
        self.0.retain(|stuck| plan.has(&stuck.step));
    }

    fn requests(&self) -> Vec<Arc<Vec<u8>>> {
        self.0.iter().map(|s| Arc::new(s.request())).collect()
    }
}

#[derive(Default)]
struct Session {
    owner: gemma_shared::profiler::Owner,
    aside: AtomicBool,
    painters: Mutex<Vec<Weak<Shared>>>,
}

impl Session {
    fn joins(&self, painter: &Interrupt) {
        let mut painters = self.painters.lock().unwrap();
        painters.retain(|painter| painter.strong_count() > 0);
        painters.push(Arc::downgrade(&painter.0));
    }

    fn step(&self, aside: bool) {
        self.aside.store(aside, Ordering::Relaxed);
        let painters = self.painters.lock().unwrap();
        for painter in painters.iter().filter_map(Weak::upgrade) {
            let mut state = painter.0.lock().unwrap();
            if aside && !state.running {
                state.broken = true;
                if let Some(child) = &mut state.child {
                    let _ = child.kill();
                }
            }
        }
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
    session: Arc<Session>,
    aside: bool,
    resets: usize,
    setup: Arc<Vec<Arc<Vec<u8>>>>,
    plan: Option<(&'static str, Arc<Plan>)>,
    samples: preview::Samples,
    pub picks: Vec<usize>,
    pub channels: Vec<String>,
    pub later: HashSet<String>,
    disabled: Disabled,
    pub restarted: bool,
    pub starts: u64,
}

pub(crate) fn recorded(steps: Vec<Arc<PlanStep>>, hz: u32) -> Vec<u8> {
    Plan::new(steps, hz.into(), None).request("live", None)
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

static STAYS: AtomicBool = AtomicBool::new(false);

pub fn stay() {
    STAYS.store(true, Ordering::Relaxed);
}

pub fn bun_command() -> Command {
    helper("gemma-engine")
}

pub fn helper(name: &str) -> Command {
    #[cfg(windows)]
    {
        let mut command = Command::new(program(name));
        gemma_shared::system::unseen(&mut command);
        command
    }
    #[cfg(not(windows))]
    Command::new(program(name))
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
        } else if parent.is_some() {
            interrupt.0.0.lock().unwrap().beat = Beat::new().ok();
        }
        let mut bun = Self {
            root: root.to_owned(),
            scripts: scripts.clone(),
            prelude: prelude.to_owned(),
            ui: ui.to_owned(),
            budget,
            interrupt,
            pipes: None,
            session: Arc::default(),
            aside: false,
            resets: 0,
            setup: Arc::default(),
            plan: None,
            samples: Default::default(),
            picks: Vec::new(),
            channels: Vec::new(),
            later: HashSet::new(),
            disabled: Disabled::default(),
            restarted: false,
            starts: 0,
        };
        bun.request(&json!(["init", {
            "timeout":budget.map(|t| t.as_millis().max(1)),
            "file":scripts.program()?,
            "libraries":scripts.libraries,
            "linked":crate::project::linked(root),
            "apart":scripts.apart,
            "programs":{"film": program("gemma-film"), "live": program("gemma-live"), "save": program("gemma")},
            "defaultHz":crate::DEFAULT_TICKS,
            "prelude":prelude,
            "ui":toolkit(ui),
            "overlay":overlay,
            "mute":REHEARSES.load(Ordering::Relaxed),
        }]))?;
        Ok(bun)
    }

    pub fn isolated(&self) -> Result<Self, String> {
        let init: Value = serde_json::from_slice(&self.setup[0]).map_err(|e| e.to_string())?;
        let overlay = init[1]["overlay"]
            .as_array()
            .and_then(|pair| Some((Path::new(pair[0].as_str()?), pair[1].as_str()?)));
        let budget = (!cfg!(target_family = "wasm")).then_some(Duration::from_secs(1));
        Self::new(
            &self.root,
            self.scripts.clone(),
            &self.prelude,
            &self.ui,
            budget,
            overlay,
            None,
        )
    }

    pub fn last_registration(&self) -> usize {
        self.setup.len() - 1
    }

    pub fn repeat(&mut self, original: &Self, at: usize) -> Result<Response, String> {
        let source = &original.setup[at];
        let response = self.call(source, &[])?;
        Arc::make_mut(&mut self.setup).push(source.clone());
        Ok(response)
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

    pub fn step(&mut self, aside: bool) -> Result<(), String> {
        self.session.step(aside);
        self.request(&json!(["aside", aside])).map(drop)
    }

    fn follow(&mut self) -> Result<(), String> {
        let aside = self.session.aside.load(Ordering::Relaxed);
        if aside != self.aside {
            self.request(&json!(["aside", aside]))?;
            self.aside = aside;
        }
        Ok(())
    }

    pub fn profile_as(&mut self, owner: gemma_shared::profiler::Owner) {
        self.session = Arc::new(Session {
            owner,
            ..Session::default()
        });
    }

    pub fn move_to(&mut self, from: &Path, to: &Path, copied: bool) -> Result<(), String> {
        self.root = moved(&self.root, from, to);
        self.profile_as(self.session.owner);
        let linked = crate::project::linked(&self.root);
        for command in Arc::make_mut(&mut self.setup) {
            let mut request: Value = serde_json::from_slice(command).map_err(|e| e.to_string())?;
            if request[0] == "init" {
                request[1]["linked"] = json!(linked);
            } else if request[0] == "register"
                && let Some(origin) = request[3].as_str()
            {
                request[3] = json!(moved(Path::new(origin), from, to));
            } else {
                continue;
            }
            let mut bytes = gemma_shared::json(&request);
            bytes.push(b'\n');
            *command = Arc::new(bytes);
        }
        self.request(&json!(["move", from, to, copied, linked]))
            .map(drop)
    }

    #[cfg(not(target_family = "wasm"))]
    pub fn on_wait(&mut self, waits: impl Fn(bool) + Send + 'static) {
        if let Some(pipes) = &mut self.pipes {
            pipes.waits = Some(Box::new(waits));
        }
    }

    fn spawn(&mut self) -> Result<(), String> {
        let beat = {
            let state = self.interrupt.0.0.lock().unwrap();
            state.beat.as_ref().map(|beat| beat.file.path().to_owned())
        };
        let pipes = Pipes::open(&self.root, &self.scripts, beat, self.interrupt.clone())?;
        {
            let mut state = self.interrupt.0.0.lock().unwrap();
            state.starting = true;
        }
        self.pipes = Some(pipes);
        self.starts += 1;
        if self.starts > 1 && matches!(self.plan, Some(("live", _))) {
            self.resets += 1;
            self.samples.restart();
            self.later.clear();
        }
        let plan = self
            .plan
            .as_ref()
            .map(|(operation, plan)| Arc::new(plan.request(operation, None)));
        let disabled = self.disabled.requests();
        for command in self.setup.iter().chain(&plan).chain(&disabled) {
            Self::send(
                &self.session,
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
        _session: &Session,
        interrupt: &Interrupt,
        budget: Option<Duration>,
        pipes: &mut Pipes,
        bytes: &[u8],
        blocks: &[&[u8]],
    ) -> Result<Response, String> {
        let (lock, wake) = &*interrupt.0;
        let mut input;
        {
            let mut state = lock.lock().unwrap();
            if state.halted() {
                return Err(HALTED.into());
            }
            state.running = true;
            input = state.child.as_mut().and_then(|child| child.stdin.take());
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
        let result = pipes.send(
            #[cfg(not(target_family = "wasm"))]
            _session.owner,
            input.as_mut(),
            bytes,
            blocks,
        );
        let mut state = lock.lock().unwrap();
        if let Some(child) = &mut state.child {
            child.stdin = input;
        }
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
            &self.session,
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

    pub fn query(&mut self, bytes: &[u8]) -> Result<Response, String> {
        self.call(bytes, &[])
    }

    pub fn request(&mut self, request: &Value) -> Result<Response, String> {
        self.request_with(request, &[[0_u8; 0]; 0])
    }

    pub fn request_with(
        &mut self,
        request: &Value,
        blocks: &[impl AsRef<[u8]>],
    ) -> Result<Response, String> {
        let op = request[0].as_str().unwrap();
        let mut bytes = gemma_shared::json(request);
        bytes.push(b'\n');
        let blocks: Vec<_> = blocks.iter().map(AsRef::as_ref).collect();
        let result = self.call(&bytes, &blocks)?;
        match op {
            "init" | "register" | "waits" => Arc::make_mut(&mut self.setup).push(Arc::new(bytes)),
            "installUi" => {
                let mut init: Value = serde_json::from_slice(&self.setup[0]).unwrap();
                init[1]["ui"] = request[1].clone();
                let mut data = gemma_shared::json(&init);
                data.push(b'\n');
                Arc::make_mut(&mut self.setup)[0] = Arc::new(data);
            }
            "finish" => self.plan = None,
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
        ticks: FrameRate,
        away: Vec<String>,
    ) -> Result<(), String> {
        if self.plan.is_none() && self.root.is_absolute() {
            drain(Some(&self.root));
        }
        let previous = self
            .plan
            .as_ref()
            .filter(|(installed, _)| *installed == operation && operation == "live")
            .map(|(_, plan)| plan.clone());
        let mut plan = Plan::new(steps, ticks, previous.as_deref());
        plan.away = away;
        self.call(&plan.request(operation, previous.as_deref()), &[])?;
        self.samples.forget(&plan, previous.as_deref());
        self.disabled.keep(&plan);
        self.plan = Some((operation, Arc::new(plan)));
        Ok(())
    }

    pub fn part(&mut self, away: Vec<String>) -> Result<(), String> {
        let Some(("live", plan)) = &self.plan else {
            return Ok(());
        };
        if plan.away == away {
            return Ok(());
        }
        let (steps, hz) = (plan.steps.clone(), plan.ticks);
        self.install("live", steps, hz, away)
    }

    fn stop(&mut self) {
        #[cfg(not(target_family = "wasm"))]
        self.interrupt.close(&self.root);
        self.pipes = None;
    }
}

impl Drop for Bun {
    fn drop(&mut self) {
        self.stop();
        self.interrupt.0.0.lock().unwrap().stopped = true;
        self.interrupt.0.1.notify_one();
    }
}
