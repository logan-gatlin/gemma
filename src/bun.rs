use crate::profiler;
use serde_json::{Value, json};
use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    io::{self, BufRead, BufReader, Read, Seek, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Stdio},
    sync::{Arc, Condvar, Mutex},
    time::{Duration, Instant},
};
use tempfile::NamedTempFile;

mod bundle;
mod preview;
pub use bundle::bun_command;
pub use preview::{Ahead, Basis, NumberEntry, Presenter, PreviewFrame};

#[derive(Default)]
struct State {
    child: Option<Child>,
    beat: Option<Beat>,
    limit: Duration,
    deadline: Option<Instant>,
    expired: bool,
    cancelled: bool,
    stopped: bool,
    broken: bool,
    running: bool,
    unwatched: bool,
    validation: Option<Interrupt>,
    stuck: Option<usize>,
}

struct Beat {
    file: NamedTempFile,
    count: u32,
    node: u32,
}

impl Beat {
    fn new() -> io::Result<Self> {
        let mut file = tempfile::Builder::new().suffix(".beat").tempfile()?;
        file.write_all(&[0; 8])?;
        Ok(Self {
            file,
            count: 0,
            node: 0,
        })
    }

    fn moves(&mut self) -> bool {
        let mut cells = [0; 8];
        let mut file = self.file.as_file();
        if file.rewind().is_err() || file.read_exact(&mut cells).is_err() {
            return false;
        }
        let [count, node] =
            [0, 4].map(|at| u32::from_ne_bytes(*cells[at..].first_chunk().unwrap()));
        self.node = node;
        std::mem::replace(&mut self.count, count) != count
    }
}

#[derive(Clone, Default)]
pub struct Interrupt(Arc<(Mutex<State>, Condvar)>);

impl Interrupt {
    pub fn terminate_execution(&self) -> bool {
        let mut state = self.0.0.lock().unwrap();
        state.cancelled = true;
        if !state.running {
            let validation = state.validation.take();
            drop(state);
            return validation.is_some_and(|stage| stage.terminate_execution());
        }
        state.broken = true;
        state.child.as_mut().is_some_and(|c| c.kill().is_ok())
    }

    pub fn cancel_terminate_execution(&self) -> bool {
        std::mem::take(&mut self.0.0.lock().unwrap().cancelled)
    }

    pub fn stopped(&self) -> bool {
        self.0.0.lock().unwrap().stopped
    }

    fn watch(&self, budget: Duration) {
        {
            let mut state = self.0.0.lock().unwrap();
            state.beat = Beat::new().ok();
            state.limit = budget * 9 / 8 + Duration::from_secs(1);
        }
        let shared = self.0.clone();
        std::thread::spawn(move || {
            let (lock, wake) = &*shared;
            let mut state = lock.lock().unwrap();
            while !state.stopped {
                if let Some(deadline) = state.deadline {
                    let limit = state.limit;
                    if state.beat.as_mut().is_some_and(Beat::moves) {
                        state.deadline = Some(Instant::now() + limit);
                        state = wake.wait_timeout(state, limit / 16).unwrap().0;
                        continue;
                    }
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
            for _ in 0..30 {
                if matches!(child.try_wait(), Ok(Some(_))) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(1));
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
    pub json: Vec<u8>,
}

#[derive(Default)]
pub(crate) struct Plan {
    steps: Vec<Arc<PlanStep>>,
    hz: u32,
}

impl Plan {
    fn new(steps: Vec<PlanStep>, hz: u32, previous: Option<&Plan>) -> Self {
        let old: HashMap<_, _> = previous
            .into_iter()
            .flat_map(|plan| &plan.steps)
            .map(|step| (step.id.as_str(), step))
            .collect();
        let steps = steps
            .into_iter()
            .map(|step| match old.get(step.id.as_str()) {
                Some(same) if same.json == step.json => Arc::clone(same),
                _ => Arc::new(step),
            })
            .collect();
        Self { steps, hz }
    }

    fn has(&self, step: &Arc<PlanStep>) -> bool {
        self.steps.iter().any(|own| Arc::ptr_eq(own, step))
    }

    fn keep<T>(&self, entries: &mut HashMap<String, T>) {
        let ids: HashSet<_> = self.steps.iter().map(|step| step.id.as_str()).collect();
        entries.retain(|id, _| ids.contains(id.as_str()));
    }

    fn request(&self, operation: &str, previous: Option<&Plan>) -> Vec<u8> {
        let known: HashSet<_> = previous
            .filter(|plan| plan.hz == self.hz)
            .into_iter()
            .flat_map(|plan| &plan.steps)
            .map(Arc::as_ptr)
            .collect();
        let ids: Vec<_> = self.steps.iter().map(|step| &step.id).collect();
        let mut bytes = serde_json::to_vec(&(operation, ids)).expect("plan header");
        bytes.pop();
        bytes.extend(b",[");
        let changed = self
            .steps
            .iter()
            .filter(|step| !known.contains(&Arc::as_ptr(step)));
        for (i, step) in changed.enumerate() {
            if i > 0 {
                bytes.push(b',');
            }
            bytes.extend(&step.json);
        }
        bytes.extend(format!("],{}]\n", self.hz).bytes());
        bytes
    }
}

#[derive(Clone)]
struct Stuck {
    step: Arc<PlanStep>,
    display: bool,
}

impl Stuck {
    fn request(&self) -> Vec<u8> {
        format!("{}\n", json!(["disable", self.step.id, self.display])).into_bytes()
    }

    fn find(interrupt: &Interrupt, plan: &Plan, known: &[Self]) -> Option<Self> {
        let code = interrupt.0.0.lock().unwrap().stuck.take()?;
        let step = plan.steps.get(code / 2)?.clone();
        let display = code % 2 == 1;
        let old = |old: &Self| old.display == display && Arc::ptr_eq(&old.step, &step);
        (!known.iter().any(old)).then_some(Self { step, display })
    }
}

fn one_line(request: &[u8]) -> Cow<'_, [u8]> {
    let separator = |bytes: &[u8]| matches!(bytes, [0xe2, 0x80, 0xa8 | 0xa9]);
    if !request.contains(&0xe2) || !request.windows(3).any(separator) {
        return request.into();
    }
    let text = String::from_utf8_lossy(request);
    let text = text.replace('\u{2028}', "\\u2028");
    text.replace('\u{2029}', "\\u2029").into_bytes().into()
}

struct Pipes {
    input: ChildStdin,
    output: BufReader<ChildStdout>,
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
        for block in blocks {
            writeln!(self.input, "m{}", block.len())?;
            self.input.write_all(block)?;
        }
        self.input.write_all(&one_line(bytes))?;
        let mut blocks = Vec::new();
        let (kind, line) = loop {
            let mut kind = [0];
            if self.output.read(&mut kind)? == 0 {
                return Err(io::Error::other("Bun exited without a response"));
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
                b'm' => blocks.push(self.block(&line)?),
                kind => break (kind, line),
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
            _ => Err(io::Error::other(
                "Unexpected output on the Bun control pipe",
            )),
        }
    }

    fn block(&mut self, size: &[u8]) -> io::Result<Vec<u8>> {
        let mut bytes = vec![0; serde_json::from_slice(size)?];
        self.output.read_exact(&mut bytes)?;
        Ok(bytes)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scripts {
    pub bun: String,
    pub clock: String,
    pub nodes: String,
    pub simulation: String,
    pub io: String,
    pub background: String,
}

impl Scripts {
    pub fn embedded() -> Self {
        Self {
            bun: script!("src/bun.js").into(),
            clock: script!("src/clock.js").into(),
            nodes: script!("src/nodes.js").into(),
            simulation: script!("src/simulation.js").into(),
            io: script!("src/io.js").into(),
            background: script!("src/background.js").into(),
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
    session: Arc<()>,
    setup: Arc<Vec<Arc<Vec<u8>>>>,
    plan: Option<(&'static str, Arc<Plan>)>,
    samples: preview::Samples,
    stuck: Vec<Stuck>,
    pub restarted: bool,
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
            if state.cancelled {
                return Err("JavaScript execution cancelled".into());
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
            setup: Arc::default(),
            plan: None,
            samples: Default::default(),
            stuck: Vec::new(),
            restarted: false,
        };
        bun.request(&json!(["init", {
            "timeout":budget.map(|t| t.as_millis().max(1)),
            "clock":scripts.clock,
            "nodes":scripts.nodes,
            "core":script!("libraries/core/index.js"),
            "simulation":scripts.simulation,
            "defaultHz":crate::DEFAULT_SIMULATION_HZ,
            "io":scripts.io,
            "background":scripts.background,
            "bun":scripts.bun,
            "libraries":crate::project::libraries(),
            "prelude":prelude,
            "ui":ui,
            "overlay":overlay,
        }]))?;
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

    fn spawn(&mut self) -> Result<(), String> {
        let beat = {
            let state = self.interrupt.0.0.lock().unwrap();
            state.beat.as_ref().map(|beat| beat.file.path().to_owned())
        };
        let mut child = bun_command()?
            .current_dir(&self.root)
            .args(["--no-install", "--eval", &self.scripts.bun])
            .args(beat)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| {
                format!(
                    "Cannot start Bun in {}: {e}. Check executable permissions or set GEMMA_BUN.",
                    self.root.display()
                )
            })?;
        let pipes = Pipes {
            input: child.stdin.take().unwrap(),
            output: BufReader::new(child.stdout.take().unwrap()),
            recording: None,
        };
        self.interrupt.0.0.lock().unwrap().child = Some(child);
        self.pipes = Some(pipes);
        let plan = self
            .plan
            .as_ref()
            .map(|(operation, plan)| Arc::new(plan.request(operation, None)));
        let stuck: Vec<_> = self.stuck.iter().map(|s| Arc::new(s.request())).collect();
        for command in self.setup.iter().chain(&plan).chain(&stuck) {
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
            if state.cancelled {
                return Err("JavaScript execution cancelled".into());
            }
            state.running = true;
            if budget.is_some() {
                state.deadline = Some(Instant::now() + state.limit);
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
            return Err("The engine stopped responding".into());
        }
        if state.cancelled {
            return Err("JavaScript execution cancelled".into());
        }
        result.map_err(|e| e.to_string())?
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

    fn call(&mut self, bytes: &[u8]) -> Result<Response, String> {
        loop {
            let result = self.attempt(bytes);
            let Some(("live", plan)) = &self.plan else {
                return result;
            };
            let Some(stuck) = Stuck::find(&self.interrupt, plan, &self.stuck) else {
                return result;
            };
            self.stuck.push(stuck);
            self.restarted = true;
        }
    }

    fn attempt(&mut self, bytes: &[u8]) -> Result<Response, String> {
        let dead = {
            let mut state = self.interrupt.0.0.lock().unwrap();
            if state.cancelled {
                return Err("JavaScript execution cancelled".into());
            }
            std::mem::take(&mut state.broken)
        };
        if dead {
            self.stop();
        }
        if self.pipes.is_none()
            && let Err(error) = self.spawn()
        {
            self.stop();
            return Err(error);
        }
        self.forward(bytes)
    }

    pub fn request(&mut self, request: &Value) -> Result<Response, String> {
        let op = request[0].as_str().unwrap();
        let mut bytes = serde_json::to_vec(request).map_err(|e| e.to_string())?;
        bytes.push(b'\n');
        let result = self.call(&bytes)?;
        match op {
            "init" | "register" => Arc::make_mut(&mut self.setup).push(Arc::new(bytes)),
            "installUi" => {
                self.ui = request[1].as_str().unwrap().to_owned();
                let mut init: Value = serde_json::from_slice(&self.setup[0]).unwrap();
                init[1]["ui"] = request[1].clone();
                let mut data = serde_json::to_vec(&init).unwrap();
                data.push(b'\n');
                Arc::make_mut(&mut self.setup)[0] = Arc::new(data);
            }
            "clearBuffers" => self.plan = None,
            "reset" => {
                self.session = Arc::new(());
                self.stuck.clear();
            }
            _ => {}
        }
        Ok(result)
    }

    pub fn install(
        &mut self,
        operation: &'static str,
        steps: Vec<PlanStep>,
        hz: u32,
    ) -> Result<(), String> {
        let previous = self
            .plan
            .as_ref()
            .filter(|(installed, _)| *installed == operation && operation == "live")
            .map(|(_, plan)| plan.clone());
        let plan = Plan::new(steps, hz, previous.as_deref());
        self.call(&plan.request(operation, previous.as_deref()))?;
        self.samples.forget(&plan);
        self.stuck.retain(|stuck| plan.has(&stuck.step));
        self.plan = Some((operation, Arc::new(plan)));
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
