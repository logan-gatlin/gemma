use crate::bun::{Asks, Bun, Interrupt, PlanStep, Response};
use crate::scripts::{Scripts, embedded_prelude, embedded_ui};
use std::path::{Path, PathBuf};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    task::Poll,
    time::{Duration, Instant},
};

use indexmap::{IndexMap, IndexSet};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::json;
use thiserror::Error;

use crate::{
    Config, Connection, Could, Endpoint, FrameRate, Graph, GraphError, Interface, Interfaces, Node,
    Ports, Routes, Shape, Share, Values,
    devices::{News, Said, Watched},
    graph::{Air, Descriptor, Descriptors, Found, InputShapes, Open, Step},
};

#[derive(Debug, Error)]
pub enum Error {
    #[error("{0}")]
    Runtime(String),
    #[error("invalid node kind {0:?} (empty or already registered)")]
    InvalidKind(String),
    #[error("node kind {kind:?}: {message}")]
    Definition { kind: String, message: String },
    #[error("node {id:?} ({kind}): {message}")]
    Resolve {
        id: String,
        kind: String,
        message: String,
    },
    #[error(transparent)]
    Graph(#[from] GraphError),
    #[error("{0}")]
    Execution(String),
    #[error("{0}")]
    Late(String),
    #[error("invalid data from JavaScript: {0}")]
    Data(#[from] serde_json::Error),
}

pub mod ui_metrics {
    pub const FIELD: f32 = 212.;
    pub const CONTROL_HEIGHT: f32 = 28.;
    pub const GAP: f32 = 7.;
    pub const TIGHT_GAP: f32 = 4.;
    pub const SECTION_GAP: f32 = 2. * GAP;
    pub const PORT_RADIUS: f32 = 14.;
    pub const PORT_LINE: f32 = 12.;
    pub const PORT_STEP: f32 = 2. * PORT_RADIUS + PORT_LINE + GAP;
    pub const DISPLAY_RADIUS: f32 = 8.;
    pub const CONTROL_RADIUS: f32 = 4.;
    pub const DETAIL_RADIUS: f32 = 2.;
    pub const INK: u32 = 0x292e32;
    pub const LEGEND: u32 = 0x424b50;
    pub const IVORY: u32 = 0xf5f4ec;
    pub const GLASS: u32 = 0x142326;
    pub const MINT: u32 = 0x78edcb;
    pub const AMBER: u32 = 0xffb45c;
    pub const RED: u32 = 0xff6f63;
    pub const CHECKS: [u32; 2] = [0x7f878a, 0x6c7477];
}

enum Pass {
    Once,
    Infer,
    Feedback,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Deed {
    pub play: Option<i64>,
    pub values: Values,
    #[serde(default)]
    pub free: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Aimed {
    pub refused: Option<String>,
    #[serde(default)]
    pub goal: serde_json::Value,
    #[serde(default)]
    pub was: f64,
    pub best: Option<Pull>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Pull {
    pub at: usize,
    pub press: [f64; 2],
    pub way: [f64; 2],
    pub fine: [f64; 2],
    pub off: f64,
    pub spill: f64,
}

impl Pull {
    pub fn reaches(&self, was: f64) -> bool {
        self.off == 0. || self.off < was.clamp(1., 100.) * 0.0001 && self.off < was
    }
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Metadata {
    #[serde(default)]
    pub compiles_wgsl: bool,
    pub name: String,
    pub name_is_default: bool,
    pub config: Config,
    pub choices: IndexMap<String, Config>,
    pub description: String,
    pub tags: Vec<String>,
    pub icon: String,
    pub accent: u32,
    pub saves: bool,
    pub ahead: Option<String>,
    pub instead: BTreeMap<String, Vec<String>>,
    pub starts: Option<String>,
    pub downloads: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MediaBuffer {
    Bytes(Vec<u8>),
    F32(Vec<f32>),
}

pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

fn taken(answer: Response) -> Result<Option<Picture>, Error> {
    let Response::Blocks { json, mut blocks } = answer else {
        return Ok(None);
    };
    let (width, height) = serde_json::from_slice(&json)?;
    Ok(blocks.pop().map(|pixels| Picture {
        width,
        height,
        pixels,
    }))
}

#[derive(Debug, Deserialize)]
pub struct Feeds {
    pub seconds: Option<f64>,
    pub side: u32,
    pub nodes: HashSet<String>,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum InputRead {
    Read,
    Partial,
    Possible,
    Unused,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum InputSource {
    Cable,
    Default,
    Hand,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Retention {
    Held,
    Mixed,
}

#[derive(Debug, Deserialize)]
pub struct TracedInput {
    pub read: InputRead,
    pub source: InputSource,
    pub value: Option<String>,
    pub raw: Option<String>,
    #[serde(default)]
    pub held: bool,
    #[serde(default)]
    pub via: HashMap<String, TracedOutput>,
}

#[derive(Debug, Deserialize)]
pub struct TracedOutput {
    pub value: Option<String>,
    pub age: Option<f64>,
    #[serde(default)]
    pub held: bool,
    #[serde(default)]
    pub remote: bool,
}

#[derive(Debug, Deserialize)]
pub struct TracedRun {
    pub inputs: HashMap<String, TracedInput>,
    pub outputs: HashMap<String, TracedOutput>,
    pub retention: Option<Retention>,
    pub route: Option<String>,
    pub remote: bool,
    pub senders: Vec<String>,
    pub earlier: bool,
    pub age: Option<f64>,
    pub transmission: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct TraceCapture {
    pub time: f64,
    pub runs: HashMap<String, TracedRun>,
}

struct Memo<T> {
    answers: HashMap<Vec<u8>, (u64, T)>,
    round: u64,
}

impl<T> Default for Memo<T> {
    fn default() -> Self {
        Self {
            answers: HashMap::new(),
            round: 0,
        }
    }
}

impl<T: Clone> Memo<T> {
    const ROUNDS: u64 = 100;

    fn resolve(
        &mut self,
        question: &impl serde::Serialize,
        ask: impl FnOnce(&[u8]) -> Result<T, Error>,
    ) -> Result<T, Error> {
        self.resolve_if(question, |_| true, ask)
    }

    fn resolve_if(
        &mut self,
        question: &impl serde::Serialize,
        fits: impl FnOnce(&T) -> bool,
        ask: impl FnOnce(&[u8]) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let mut key = serde_json::to_vec(question)?;
        key.push(b'\n');
        if let Some((used, answer)) = self.answers.get_mut(&key)
            && fits(answer)
        {
            *used = self.round;
            return Ok(answer.clone());
        }
        let answer = ask(&key)?;
        self.answers.insert(key, (self.round, answer.clone()));
        Ok(answer)
    }

    fn next_round(&mut self) {
        self.round += 1;
        let oldest = self.round.saturating_sub(Self::ROUNDS);
        self.answers.retain(|_, (used, _)| *used >= oldest);
    }
}

#[derive(Clone, Deserialize)]
struct Outputs {
    outputs: Ports,
    written: Values,
    labels: BTreeMap<String, String>,
    words: BTreeMap<String, String>,
    asked: BTreeSet<String>,
    missing: Vec<String>,
}

#[derive(Default)]
struct PortCache {
    inputs: Memo<Interface>,
    outputs: Memo<Outputs>,
    tried: Memo<(crate::Settings, Offer)>,
    trials: Trials,
}

#[derive(Clone, Default, Deserialize)]
struct Offer {
    kinds: Option<Found>,
    read: Option<Vec<String>>,
}

#[derive(Default)]
struct Trials {
    definitions: HashMap<String, usize>,
    worker: Option<Box<Engine>>,
}

impl Trials {
    fn engine(&mut self, runtime: &Bun, kind: &str) -> Result<&mut Engine, Error> {
        let at = self
            .definitions
            .get(kind)
            .ok_or_else(|| Error::InvalidKind(kind.into()))?;
        if self.worker.is_none() {
            let isolated = runtime.isolated().map_err(Error::Runtime)?;
            self.worker = Some(Box::new(Engine::from_runtime(isolated)));
        }
        let worker = self.worker.as_deref_mut().unwrap();
        if !worker.metadata.contains_key(kind) {
            let result = worker
                .runtime
                .repeat(runtime, *at)
                .map_err(Error::Runtime)?;
            worker.registered(kind, result)?;
        }
        worker.ports.inputs.next_round();
        worker.ports.outputs.next_round();
        Ok(worker)
    }
}

type Feed<'a> = (&'a Shape, Option<&'a Could>, Option<&'a serde_json::Value>);
type SavedFeed = (Shape, Option<Could>, Option<serde_json::Value>);

struct Seen {
    node: Node,
    owner: String,
    via: BTreeMap<String, Vec<(String, bool)>>,
    sources: BTreeMap<String, Endpoint>,
    source_groups: BTreeMap<String, String>,
    late: BTreeSet<String>,
    held: BTreeSet<String>,
    open: BTreeSet<String>,
    doors: BTreeSet<String>,
    air: Option<Air>,
    fed: Vec<Option<SavedFeed>>,
}

fn feeds<'a>(
    step: &'a Step<'_>,
    interfaces: &'a Interfaces,
) -> impl Iterator<Item = Option<Feed<'a>>> {
    let sources = step.sources.values().chain(&step.broadcast);
    sources.map(|from| {
        let spec = interfaces.get(&from.node)?;
        Some((
            spec.outputs.get(&from.port)?,
            spec.could.get(&from.port),
            spec.written.get(&from.port),
        ))
    })
}

fn in_turn(users: &[Vec<usize>]) -> Vec<usize> {
    let mut waits = vec![0; users.len()];
    users.iter().flatten().for_each(|&user| waits[user] += 1);
    let mut order: Vec<_> = (0..users.len()).filter(|&i| waits[i] == 0).collect();
    let mut next = 0;
    while next < order.len() {
        for &user in &users[order[next]] {
            waits[user] -= 1;
            if waits[user] == 0 {
                order.push(user);
            }
        }
        next += 1;
    }
    order
}

impl Seen {
    fn new(step: &Step<'_>, interfaces: &Interfaces) -> Self {
        let own =
            |(shape, could, written): Feed<'_>| (shape.clone(), could.cloned(), written.cloned());
        Self {
            node: step.node.clone(),
            owner: step.owner.clone(),
            via: step.via.clone(),
            sources: step.sources.clone(),
            source_groups: step.source_groups.clone(),
            late: step.late.clone(),
            held: step.held.clone(),
            open: step.open.clone(),
            doors: step.doors.clone(),
            air: step.air.clone(),
            fed: feeds(step, interfaces).map(|fed| fed.map(own)).collect(),
        }
    }

    fn holds(&self, step: &Step<'_>, interfaces: &Interfaces) -> bool {
        let fed = self.fed.iter().map(Option::as_ref);
        let fed = fed.map(|fed| {
            fed.map(|(shape, could, written)| (shape, could.as_ref(), written.as_ref()))
        });
        self.node == *step.node
            && self.owner == step.owner
            && self.via == step.via
            && self.sources == step.sources
            && self.source_groups == step.source_groups
            && self.late == step.late
            && self.held == step.held
            && self.open == step.open
            && self.doors == step.doors
            && self.air == step.air
            && feeds(step, interfaces).eq(fed)
    }
}

type Made = Vec<(Arc<Interface>, Arc<PlanStep>)>;

struct Settled {
    feedback: bool,
    seen: Vec<Seen>,
    made: Made,
}

impl Settled {
    fn holds(&self, steps: &[Step<'_>], feedback: bool, interfaces: &Interfaces) -> bool {
        self.feedback == feedback
            && self.seen.len() == steps.len()
            && (self.seen.iter().zip(steps)).all(|(seen, step)| seen.holds(step, interfaces))
    }
}

struct Wiring {
    nodes: Vec<String>,
    connections: crate::SharedList<Connection>,
    groups: crate::SharedList<crate::NodeGroup>,
    routes: Routes,
}

impl Wiring {
    fn matches(&self, graph: &Graph) -> bool {
        self.connections == graph.connections
            && self.groups == graph.groups
            && self
                .nodes
                .iter()
                .eq(graph.nodes.iter().map(|node| &node.id))
    }

    fn new(graph: &Graph) -> Result<Self, GraphError> {
        Ok(Self {
            nodes: graph.nodes.iter().map(|node| node.id.clone()).collect(),
            connections: graph.connections.clone(),
            groups: graph.groups.clone(),
            routes: graph.routes()?,
        })
    }
}

struct Resolved {
    wiring: Arc<Wiring>,
    interfaces: Interfaces,
    settled: HashMap<String, Arc<Settled>>,
}

impl Resolved {
    fn strict(self) -> Result<Self, Error> {
        let mut misfits = self
            .interfaces
            .values()
            .flat_map(|spec| spec.misfits.values());
        if let Some(error) = misfits.next() {
            return Err(error.clone().into());
        }
        Ok(self)
    }
}

pub struct Prepared {
    resolved: Resolved,
    plan: Vec<Arc<PlanStep>>,
    ticks: u32,
    away: Vec<String>,
}

impl Prepared {
    pub fn routes(&self) -> &Routes {
        &self.resolved.wiring.routes
    }

    pub fn same_wiring(&self, graph: &Graph) -> bool {
        self.resolved.wiring.matches(graph)
    }

    pub fn mark_late(&self, graph: &mut Graph) {
        let routes = self.routes();
        for i in 0..graph.connections.len() {
            let wire = &graph.connections[i];
            if !wire.late && routes.waits(&wire.to) {
                graph.connections[i].late = true;
            }
        }
    }

    pub fn interfaces(&self) -> &Interfaces {
        &self.resolved.interfaces
    }
}

pub struct Engine {
    runtime: Bun,
    metadata: BTreeMap<String, Metadata>,
    ports: PortCache,
}

impl Engine {
    pub fn new() -> Result<Self, Error> {
        Self::in_project(Path::new("."), embedded_prelude(), None)
    }

    pub fn for_editor(prelude: &str, timeout: Duration) -> Result<Self, Error> {
        Self::in_project(Path::new("."), prelude, Some(timeout))
    }

    pub fn in_project(
        root: &Path,
        prelude: &str,
        timeout: Option<Duration>,
    ) -> Result<Self, Error> {
        let (ui, scripts) = (embedded_ui(), Scripts::embedded().into());
        Self::in_project_with_scripts(root, prelude, timeout, ui, scripts, None)
    }

    pub fn under(stop: &Interrupt, root: &Path) -> Result<Self, Error> {
        let scripts = Scripts::embedded().into();
        let (prelude, ui) = (embedded_prelude(), embedded_ui());
        let mut engine =
            Self::in_project_with_scripts(root, prelude, None, ui, scripts, Some(stop))?;
        let patient = engine.request(json!(["waits"]));
        patient.map(|_| engine).map_err(Error::Runtime)
    }

    #[cfg(not(target_family = "wasm"))]
    pub fn on_wait(&mut self, waits: impl Fn(bool) + Send + 'static) {
        self.runtime.on_wait(waits);
    }

    pub fn in_project_with_scripts(
        root: &Path,
        prelude: &str,
        timeout: Option<Duration>,
        ui: &str,
        scripts: std::sync::Arc<Scripts>,
        parent: Option<&Interrupt>,
    ) -> Result<Self, Error> {
        let runtime =
            Bun::new(root, scripts, prelude, ui, timeout, None, parent).map_err(Error::Runtime)?;
        Ok(Self::from_runtime(runtime))
    }

    fn from_runtime(runtime: Bun) -> Self {
        Self {
            runtime,
            metadata: BTreeMap::new(),
            ports: PortCache::default(),
        }
    }

    pub async fn register(&mut self, kind: &str, source: impl Into<String>) -> Result<(), Error> {
        self.register_at(kind, &source.into(), None)
    }

    pub fn register_at(
        &mut self,
        kind: &str,
        source: &str,
        origin: Option<&Path>,
    ) -> Result<(), Error> {
        if kind.trim().is_empty() || self.metadata.contains_key(kind) {
            return Err(Error::InvalidKind(kind.to_owned()));
        }
        let result = self
            .request(json!(["register", kind, source, origin]))
            .map_err(|message| Error::Definition {
                kind: kind.to_owned(),
                message,
            })?;
        self.registered(kind, result)
    }

    fn registered(&mut self, kind: &str, result: Response) -> Result<(), Error> {
        self.metadata.insert(kind.to_owned(), decode(result)?);
        self.ports
            .trials
            .definitions
            .insert(kind.into(), self.runtime.last_registration());
        Ok(())
    }

    pub fn config(&self, kind: &str) -> Option<&Config> {
        self.metadata.get(kind).map(|m| &m.config)
    }

    pub fn metadata(&self, kind: &str) -> Option<&Metadata> {
        self.metadata.get(kind)
    }

    pub fn name(&self, kind: &str) -> Option<&str> {
        self.metadata.get(kind).map(|m| m.name.as_str())
    }

    pub fn settled(&self, mut graph: Graph) -> Graph {
        for node in &graph.nodes {
            let Some(kind) = self.metadata(&node.kind) else {
                continue;
            };
            for (key, spared) in &kind.instead {
                let held = node.config.get(key).or_else(|| kind.config.get(key));
                let full = held
                    .and_then(serde_json::Value::as_str)
                    .is_some_and(|text| !text.trim().is_empty());
                let wires = &mut graph.connections;
                if full
                    && !wires
                        .iter()
                        .any(|wire| wire.to.node == node.id && wire.to.port == *key)
                {
                    wires.retain(|wire| wire.to.node != node.id || !spared.contains(&wire.to.port));
                }
            }
        }
        graph
    }

    pub fn resolve(&mut self, kind: &str, config: &Values) -> Result<Interface, Error> {
        let node = Node {
            config: config.clone().into(),
            ..Node::new(kind, kind)
        };
        self.sketch(&Step::new(&node), &Interfaces::new(), Pass::Once)
    }

    fn resolve_inputs(
        &mut self,
        node: &Node,
        [names, open]: [&[&str]; 2],
        types: &Descriptors,
    ) -> Result<Interface, Error> {
        let question = ("inputs", &node.kind, &node.config, names, open, types);
        self.ports
            .inputs
            .resolve(&question, |bytes| ask(&mut self.runtime, node, bytes))
    }

    fn resolve_outputs(
        &mut self,
        node: &Node,
        interface: &mut Interface,
        types: &Descriptors,
        feedback: bool,
        previous: Option<&Interfaces>,
    ) -> Result<(), Error> {
        let kind = &node.kind;
        let own = |name: &&String| !interface.unused.contains(*name);
        let config = interface.config.iter().filter(|(name, _)| own(name));
        let config: IndexMap<_, _> = config.collect();
        let groups = interface.groups.iter().filter(|(name, _)| own(name));
        let groups: BTreeMap<_, _> = groups.map(|(k, g)| (k, &g.members)).collect();
        let question = ("outputs", kind, config, types, feedback, groups);
        let given = self
            .ports
            .outputs
            .resolve(&question, |bytes| ask(&mut self.runtime, node, bytes))?;
        interface.outputs = given.outputs;
        interface.written = given.written;
        interface.labels.outputs = given.labels;
        interface.words.outputs = given.words;
        interface.deciding = given.asked;
        if let Some(last) = previous.and_then(|all| all.get(&node.id)) {
            for name in given.missing {
                if let Some(kind) = last.kept.get(&name) {
                    interface.outputs[&name].clone_from(kind);
                    if let Some(written) = last.kept_written.get(&name) {
                        interface.written.insert(name, written.clone());
                    }
                }
            }
        }
        if interface.deciding.iter().any(|name| {
            interface.inputs.get(name).is_some_and(Shape::is_open) && !interface.holds(name)
        }) {
            interface.kept.clone_from(&interface.outputs);
            interface.kept_written.clone_from(&interface.written);
        }
        Ok(())
    }

    fn resolve_request<T: DeserializeOwned>(
        &mut self,
        id: &str,
        kind: &str,
        payload: serde_json::Value,
    ) -> Result<T, Error> {
        resolved(self.runtime.request(&payload), id, kind)
    }

    pub fn execute(
        &mut self,
        kind: &str,
        config: &Values,
        inputs: &Values,
    ) -> Result<Values, Error> {
        let result = self
            .request(json!(["execute", kind, config, inputs]))
            .map_err(Error::Execution)?;
        decode(result)
    }

    pub fn read_buffer(
        &mut self,
        node: &str,
        port: &str,
        attribute: Option<&str>,
    ) -> Result<MediaBuffer, Error> {
        let result = self
            .request(json!(["buffer", node, port, attribute]))
            .map_err(Error::Execution)?;
        let Response::Buffer { floats, bytes } = result else {
            return Err(Error::Execution("Invalid media buffer".into()));
        };
        Ok(if floats {
            MediaBuffer::F32(
                bytes
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .copied()
                    .map(f32::from_ne_bytes)
                    .collect(),
            )
        } else {
            MediaBuffer::Bytes(bytes)
        })
    }

    fn filmed(&mut self, node: &str, port: &str) -> Result<Option<Picture>, Error> {
        let found = self.request(json!(["filmed", node, port]));
        taken(found.map_err(Error::Execution)?)
    }

    fn resolve_graph(
        &mut self,
        graph: &Graph,
        previous: Option<&Resolved>,
        recover: bool,
    ) -> Result<(Resolved, Vec<Arc<PlanStep>>), Error> {
        self.ports.inputs.next_round();
        self.ports.outputs.next_round();
        self.ports.tried.next_round();
        let known = previous.map(|last| &last.interfaces);
        let mut plan = Vec::with_capacity(graph.nodes.len());
        let mut interfaces = Interfaces::new();
        let mut settled = HashMap::new();
        let wiring = match previous {
            Some(last) if last.wiring.matches(graph) => last.wiring.clone(),
            _ => Arc::new(Wiring::new(graph)?),
        };
        for group in graph.schedule(&wiring.routes)? {
            let feedback = group.feedback;
            let first = group.steps[0].node.id.clone();
            if let Some(same) = previous.and_then(|last| last.settled.get(&first))
                && same.holds(&group.steps, feedback, &interfaces)
            {
                for (interface, step) in &same.made {
                    interfaces.insert(step.id.clone(), interface.clone());
                    plan.push(step.clone());
                }
                settled.insert(first, same.clone());
                continue;
            }
            let steps = group.steps.iter();
            let seen = steps.map(|step| Seen::new(step, &interfaces)).collect();
            let made =
                self.settle_loosely(group.steps, feedback, &mut interfaces, known, recover)?;
            plan.extend(made.iter().map(|(_, step)| step.clone()));
            let same = Settled {
                feedback,
                seen,
                made,
            };
            settled.insert(first, Arc::new(same));
        }
        for wire in &graph.connections {
            let Endpoint { node, port } = &wire.from;
            let given = interfaces.get_mut(node);
            if let Some(spec) = given.filter(|spec| !spec.outputs.contains_key(port)) {
                let label = self.resolve_request(node, port, json!(["print", port]))?;
                let spec = Arc::make_mut(spec);
                spec.outputs.insert(port.clone(), Shape::NULL);
                spec.labels.outputs.insert(port.clone(), label);
                spec.gone.insert(port.clone());
            }
        }
        let resolved = Resolved {
            wiring,
            interfaces,
            settled,
        };
        Ok((resolved, plan))
    }

    fn settle_loosely(
        &mut self,
        mut steps: Vec<Step<'_>>,
        feedback: bool,
        interfaces: &mut Interfaces,
        known: Option<&Interfaces>,
        recover: bool,
    ) -> Result<Made, Error> {
        let mut broken = Vec::new();
        loop {
            let error = match self.settle(&steps, feedback, interfaces, known) {
                Ok(mut made) => {
                    if broken.is_empty() {
                        return Ok(made);
                    }
                    broken.append(&mut made);
                    return Ok(broken);
                }
                Err(Error::Graph(error)) => Ok(error),
                Err(error) => self.blame(&steps, feedback, interfaces, error),
            };
            for step in &steps {
                interfaces.remove(&step.node.id);
            }
            let error = match error {
                Err(Error::Resolve { id, kind, message })
                    if recover && self.config(&kind).is_some() =>
                {
                    let Some(at) = steps.iter().position(|step| step.node.id == id) else {
                        return Err(Error::Resolve { id, kind, message });
                    };
                    let step = steps.remove(at);
                    let spec = Arc::new(Interface {
                        config: (*step.node.config).clone(),
                        ..Interface::default()
                    });
                    let json = gemma_shared::json(&json!({
                        "id": id, "kind": kind, "title": step.node.name, "owner": step.owner,
                        "sources": {}, "actual": {}, "typed": {}, "interface": spec, "portError": message,
                    }));
                    interfaces.insert(id.clone(), spec.clone());
                    broken.push((spec, Arc::new(PlanStep { id, kind, json })));
                    if steps.is_empty() {
                        return Ok(broken);
                    }
                    continue;
                }
                other => other?,
            };
            let one = error.is_loop();
            let mut loosened = false;
            for step in &mut steps {
                loosened |= !(one && loosened) && step.loosen(&error);
            }
            if !loosened {
                return Err(error.into());
            }
        }
    }

    fn blame(
        &mut self,
        steps: &[Step<'_>],
        feedback: bool,
        around: &Interfaces,
        error: Error,
    ) -> Result<GraphError, Error> {
        let Error::Resolve { id, message, .. } = &error else {
            return Err(error);
        };
        let Some(step) = steps.iter().find(|step| step.node.id == *id) else {
            return Err(error);
        };
        let ports: Vec<_> = step.sources.keys().collect();
        if ports.is_empty() {
            return Err(error);
        }
        let Ok(trial) = self.ports.trials.engine(&self.runtime, &step.node.kind) else {
            return Err(error);
        };
        let mut works = |ports: &[&String]| {
            let mut step = step.clone();
            for port in ports {
                step.sources.remove(*port);
            }
            let pass = if feedback { Pass::Infer } else { Pass::Once };
            trial.resolve_step(&step, around, None, pass).is_ok()
        };
        if !works(&ports) {
            return Err(error);
        }
        let alone = ports.iter().rfind(|port| works(&[**port]));
        let first = || {
            let mut kept = (0..ports.len()).rev();
            kept.find(|&kept| works(&ports[kept..])).map(|at| ports[at])
        };
        let Some(port) = alone.copied().or_else(first) else {
            return Err(error);
        };
        let port = port.clone();
        let open = match self.fit_step(step, around, feedback) {
            Ok((step, interface, shapes)) => self
                .completions(&step, interface, &shapes, around, true)?
                .is_none_or(|found| !found.is_empty()),
            Err(_) => false,
        };
        Ok(GraphError::Complaint {
            open,
            from: step.sources[&port].clone(),
            to: Endpoint {
                node: id.clone(),
                port,
            },
            message: message.as_str().into(),
        })
    }

    fn settle(
        &mut self,
        steps: &[Step<'_>],
        feedback: bool,
        interfaces: &mut Interfaces,
        known: Option<&Interfaces>,
    ) -> Result<Made, Error> {
        let mut made = Vec::with_capacity(steps.len());
        let mut order: Vec<_> = (0..steps.len()).collect();
        if feedback {
            let mut members = Vec::with_capacity(steps.len());
            for step in steps {
                let types = step.describe(step.types(interfaces, |_| Some(Shape::Any)), interfaces);
                members.push(self.declare_step(step, &types)?);
            }
            let unstable = || {
                GraphError::FeedbackType(members.iter().map(|(s, _)| s.node.id.clone()).collect())
            };
            let indices: BTreeMap<_, _> = members
                .iter()
                .enumerate()
                .map(|(i, (step, _))| (step.node.id.as_str(), i))
                .collect();
            let mut users = vec![vec![]; members.len()];
            let mut now = users.clone();
            for (i, (step, _)) in members.iter().enumerate() {
                if let Some(from) = &step.broadcast
                    && let Some(&producer) = indices.get(from.node.as_str())
                {
                    users[producer].push(i);
                }
                for (port, from) in &step.sources {
                    if let Some(&producer) = indices.get(from.node.as_str()) {
                        users[producer].push(i);
                        if !step.late.contains(port) {
                            now[producer].push(i);
                        }
                    }
                }
            }
            order = in_turn(&now);
            let mut work: VecDeque<_> = order.iter().copied().collect();
            let mut queued = vec![true; members.len()];
            let mut visits = vec![0; members.len()];
            let mut first = (0, 0);
            while let Some(i) = work.pop_front() {
                queued[i] = false;
                visits[i] += 1;
                if visits[i] > members.len() + 16 {
                    return Err(unstable().into());
                }
                let (step, mut spec, inputs) =
                    self.resolve_step(&steps[i], interfaces, known, Pass::Infer)?;
                self.collect(&step, &mut spec, &inputs, interfaces)?;
                let mut sources = step.sources.values();
                let complete = sources.all(|from| interfaces.contains_key(&from.node));
                let sure = |could: &Could| could.kinds.is_empty();
                if !complete && spec.could.values().all(sure) {
                    for shape in spec.outputs.values_mut() {
                        if let Some(first) = shape.members().into_iter().next() {
                            *shape = first;
                        }
                    }
                }
                let late = visits[i] > members.len();
                if interfaces.get(&step.node.id).is_some_and(|prev| {
                    prev.outputs == spec.outputs && (late || prev.could == spec.could)
                }) {
                    continue;
                }
                let (count, depth) = crate::graph::extent(spec.outputs.values());
                if visits[i] == 1 {
                    first = (first.0 + count, first.1.max(depth));
                } else if count > first.0 + 4096 || depth > first.1 + 32 {
                    return Err(unstable().into());
                }
                interfaces.insert(step.node.id.clone(), Arc::new(spec));
                for &user in &users[i] {
                    if !std::mem::replace(&mut queued[user], true) {
                        work.push_back(user);
                    }
                }
            }
        }

        let pass = || match feedback {
            true => Pass::Feedback,
            false => Pass::Once,
        };
        for step in order.into_iter().map(|i| &steps[i]) {
            let (step, mut spec, inputs) = self.resolve_step(step, interfaces, known, pass())?;
            let sources = step.sources.iter().map(|(port, from)| {
                let late = step.late.contains(port);
                (
                    port,
                    json!({"node": from.node, "port": from.port, "late": late, "via": step.via.get(port)}),
                )
            });
            let sources: BTreeMap<_, _> = sources.collect();
            let json = json!({
                "actual": inputs.actual,
                "typed": inputs.typed,
                "id": step.node.id,
                "title": step.node.name,
                "sourceGroups": step.source_groups,
                "kind": step.node.kind,
                "owner": step.owner,
                "sources": sources,
                "held": step.held,
                "ring": feedback,
                "doors": step.doors,
                "unsure": inputs.unsure,
                "single": inputs.single,
                "turns": inputs.turns,
                "spread": inputs.levels.iter().map(|level| &level.ports).collect::<Vec<_>>(),
                "interface": spec,
            });
            let planned = Arc::new(PlanStep {
                id: step.node.id.clone(),
                kind: step.node.kind.clone(),
                json: gemma_shared::json(&json),
            });
            self.finish(&step, &mut spec, &inputs, interfaces)?;
            if feedback && interfaces[&step.node.id].outputs != spec.outputs {
                let ids = steps.iter().map(|step| step.node.id.clone());
                return Err(GraphError::FeedbackType(ids.collect()).into());
            }
            let interface = Arc::new(spec);
            made.push((interface.clone(), planned));
            interfaces.insert(step.node.id.clone(), interface);
        }
        Ok(made)
    }

    fn finish(
        &mut self,
        step: &Step<'_>,
        spec: &mut Interface,
        inputs: &InputShapes,
        upstream: &Interfaces,
    ) -> Result<(), Error> {
        spec.misfits.clone_from(&step.misfits);
        self.collect(step, spec, inputs, upstream)
    }

    fn collect(
        &mut self,
        step: &Step<'_>,
        spec: &mut Interface,
        inputs: &InputShapes,
        upstream: &Interfaces,
    ) -> Result<(), Error> {
        let own = spec.outputs.clone();
        spec.collect(&inputs.levels);
        if let Some(open) = step.open(spec, inputs, upstream) {
            let found = self.ask_open(step, &inputs.typed, &open, Some(&spec.deciding))?;
            spec.could = open.could(&own, &spec.outputs, found.as_ref());
        }
        Ok(())
    }

    fn declare_step<'a>(
        &mut self,
        step: &Step<'a>,
        types: &Descriptors,
    ) -> Result<(Step<'a>, Interface), Error> {
        let (node, mut step) = (step.node, step.clone());
        let wired = |name: &str| step.sources.contains_key(name) || step.open.contains(name);
        let names: Vec<_> = step.names().map(String::as_str).collect();
        let open = node.open.iter().filter(|name| !wired(name));
        let open: Vec<_> = open.map(String::as_str).collect();
        let mut interface = self.resolve_inputs(node, [&names, &open], types)?;
        if !node.open.is_empty() {
            let mut pins = node.open.clone();
            for group in interface.groups.values_mut().filter(|g| !g.stays) {
                group.pinned = group
                    .members
                    .iter()
                    .filter_map(|name| pins.take(name))
                    .collect();
            }
        }
        step.sources.retain(|port, _| !interface.covers(true, port));
        Ok((step, interface))
    }

    fn fit_step<'a>(
        &mut self,
        step: &Step<'a>,
        upstream: &Interfaces,
        inferring: bool,
    ) -> Result<(Step<'a>, Interface, InputShapes), Error> {
        const TURNS: usize = 4;
        let mut air_types = Ports::new();
        if let Some(air) = &step.air {
            air.fill(&mut air_types, None);
        }
        let mut types = step.describe(air_types, upstream);
        let mut turn = 0;
        let mut initial = Ports::new();
        loop {
            let (own, interface) = self.declare_step(step, &types)?;
            let mut shapes = own.input_shapes(&interface, upstream, inferring)?;
            turn += 1;
            let read = shapes.typed.iter();
            let read = read.filter(|(port, _)| interface.asked.contains(*port));
            let read: Descriptors = read.map(|(k, v)| (k.clone(), v.clone())).collect();
            if turn == TURNS || read == types {
                initial.retain(|name, first| {
                    let Some(wanted) = interface.inputs.get(name) else {
                        return false;
                    };
                    if wanted == first {
                        return false;
                    }
                    *first = Shape::Union {
                        union: vec![wanted.clone(), first.clone()],
                    };
                    true
                });
                shapes.possible = initial;
                return Ok((own, interface, shapes));
            }
            if turn == 1 {
                initial = interface.inputs;
            }
            types = read;
        }
    }

    fn resolve_step<'a>(
        &mut self,
        step: &Step<'a>,
        upstream: &Interfaces,
        previous: Option<&Interfaces>,
        pass: Pass,
    ) -> Result<(Step<'a>, Interface, InputShapes), Error> {
        let node = step.node;
        let inferring = matches!(pass, Pass::Infer);
        let (step, mut interface, mut shapes) = self.fit_step(step, upstream, inferring)?;
        let again = !matches!(pass, Pass::Once);
        if let Err(error) =
            self.resolve_outputs(node, &mut interface, &shapes.typed, again, previous)
        {
            let sources = step.sources.iter().filter(|(_, from)| {
                upstream
                    .get(&from.node)
                    .is_some_and(|spec| spec.could.contains_key(&from.port))
            });
            let open: Vec<_> = sources.map(|(port, _)| port).collect();
            if open.is_empty()
                || !self
                    .completions(&step, interface.clone(), &shapes, upstream, false)?
                    .is_some_and(|found| !found.is_empty())
            {
                return Err(error);
            }
            for port in open {
                let unknown = interface.inputs[port].unknown();
                shapes
                    .typed
                    .insert(port.clone(), Descriptor::Shape(unknown.clone()));
                shapes.actual[port] = unknown;
            }
            let trial = self.ports.trials.engine(&self.runtime, &node.kind)?;
            trial
                .resolve_outputs(node, &mut interface, &shapes.typed, again, previous)
                .map_err(|_| error)?;
        }
        Ok((step, interface, shapes))
    }

    fn completions(
        &mut self,
        step: &Step<'_>,
        mut interface: Interface,
        shapes: &InputShapes,
        upstream: &Interfaces,
        add: bool,
    ) -> Result<Option<Found>, Error> {
        let names = interface.inputs.keys().chain(interface.groups.keys());
        interface.deciding = names.cloned().collect();
        let Some(mut open) = step.open(&interface, shapes, upstream) else {
            return Ok(Some(Found::new()));
        };
        if !add {
            open.ways.retain(|port, _| step.sources.contains_key(port));
        }
        self.ask_open(step, &shapes.typed, &open, None)
    }

    fn ask_open(
        &mut self,
        step: &Step<'_>,
        types: &Descriptors,
        open: &Open,
        deciding: Option<&BTreeSet<String>>,
    ) -> Result<Option<Found>, Error> {
        if open.is_any() || open.ways.is_empty() {
            return Ok((!open.is_any()).then(Found::new));
        }
        let node = step.node;
        let names: BTreeSet<_> = step.names().chain(&node.open).collect();
        let search = (&open.ways, deciding);
        let question = (&node.kind, &names, types, search);
        let fits = |(last, offer): &(crate::Settings, Offer)| {
            last == &node.config
                || offer.read.as_ref().is_some_and(|read| {
                    read.iter().all(|key| last.get(key) == node.config.get(key))
                })
        };
        let (_, offer) = self.ports.tried.resolve_if(&question, fits, |_| {
            let trials = &mut self.ports.trials;
            let mut request =
                serde_json::to_vec(&("could", &node.kind, &node.config, &names, types, search))?;
            request.push(b'\n');
            let answer = trials
                .engine(&self.runtime, &node.kind)
                .and_then(|trial| ask(&mut trial.runtime, node, &request));
            if answer.is_err() {
                trials.worker = None;
            }
            Ok((node.config.clone(), answer.unwrap_or_default()))
        })?;
        Ok(offer.kinds)
    }

    fn sketch(
        &mut self,
        step: &Step<'_>,
        around: &Interfaces,
        pass: Pass,
    ) -> Result<Interface, Error> {
        let (step, mut spec, inputs) = self.resolve_step(step, around, Some(around), pass)?;
        self.finish(&step, &mut spec, &inputs, around)?;
        Ok(spec)
    }

    pub fn check(&mut self, graph: &Graph) -> Result<Interfaces, Error> {
        let (resolved, _) = self.resolve_graph(graph, None, false)?;
        Ok(resolved.strict()?.interfaces)
    }

    pub fn compile(&mut self, graph: &Graph) -> Result<CompiledGraph<'_>, Error> {
        let (resolved, plan) = self.resolve_graph(graph, None, false)?;
        self.compiled(graph.ticks.into(), resolved.strict()?, plan)
    }

    pub fn compile_loosely(&mut self, graph: &Graph) -> Result<CompiledGraph<'_>, Error> {
        self.compile_at(graph, graph.ticks.into())
    }

    pub fn compile_at(
        &mut self,
        graph: &Graph,
        ticks: FrameRate,
    ) -> Result<CompiledGraph<'_>, Error> {
        let (resolved, plan) = self.resolve_graph(graph, None, false)?;
        self.compiled(ticks, resolved, plan)
    }

    fn compiled(
        &mut self,
        ticks: FrameRate,
        resolved: Resolved,
        plan: Vec<Arc<PlanStep>>,
    ) -> Result<CompiledGraph<'_>, Error> {
        self.install("compile", plan, ticks, vec![])?;
        Ok(CompiledGraph {
            engine: self,
            interfaces: resolved.interfaces,
            ticks,
            warned: IndexSet::new(),
            finished: false,
        })
    }

    fn inventory(&mut self) -> Result<Inventory, Error> {
        let kept = self.request(json!(["taken"]));
        decode(kept.map_err(Error::Execution)?)
    }

    pub fn recorded(&mut self, graph: &Graph) -> Result<(Interfaces, Vec<u8>), Error> {
        let (resolved, plan) = self.resolve_graph(graph, None, false)?;
        let plan = crate::bun::recorded(plan, graph.ticks);
        Ok((resolved.interfaces, plan))
    }

    pub fn live(mut self, graph: &Graph) -> Result<LiveGraph, Error> {
        let (resolved, plan) = self.resolve_graph(graph, None, true)?;
        let resolved = resolved.strict()?;
        self.install("live", plan, graph.ticks, vec![])?;
        Ok(LiveGraph {
            engine: self,
            share: Share::Whole,
            gifts: vec![],
            sound_delays: None,
            thin: BTreeMap::new(),
            resolved,
            retuned: false,
            broadcasts: Broadcasts::new(),
            results: BTreeMap::new(),
            errors: BTreeMap::new(),
            idle_requests: None,
            ticks: graph.ticks,
            shows_clock: Arc::default(),
            asks: Arc::default(),
            audio: vec![],
            retry: vec![],
            inputs: vec![],
            intake: Intake::default(),
            said: vec![],
            performing: false,
            watched: None,
            sent: vec![],
            taken: vec![],
            asked: vec![],
        })
    }

    fn install(
        &mut self,
        operation: &'static str,
        plan: Vec<Arc<PlanStep>>,
        ticks: impl Into<FrameRate>,
        away: Vec<String>,
    ) -> Result<(), Error> {
        let installed = self.runtime.install(operation, plan, ticks.into(), away);
        installed.map_err(Error::Runtime)
    }

    fn request(&mut self, payload: serde_json::Value) -> Result<Response, String> {
        self.runtime.request(&payload)
    }
}

#[derive(serde::Deserialize, Default)]
pub struct Borders {
    pub cables: Vec<(String, String, String)>,
    pub listens: std::collections::BTreeMap<String, std::collections::BTreeSet<String>>,
}

pub struct Gift {
    pub owner: String,
    pub clear: bool,
    pub id: String,
    pub to: Vec<String>,
    pub heard: bool,
    pub picture: bool,
    pub waited: u8,
    pub data: Vec<u8>,
}

pub struct LiveGraph {
    engine: Engine,
    share: Share,
    gifts: Vec<Gift>,
    pub sound_delays: Option<BTreeMap<String, u32>>,
    thin: BTreeMap<String, BTreeMap<String, u8>>,
    resolved: Resolved,
    retuned: bool,
    pub broadcasts: Broadcasts,
    results: BTreeMap<String, Values>,
    errors: BTreeMap<String, String>,
    idle_requests: Option<Vec<String>>,
    ticks: u32,
    shows_clock: Arc<AtomicBool>,
    asks: Arc<Mutex<Asks>>,
    audio: Vec<AudioBlock>,
    retry: Vec<String>,
    inputs: Vec<String>,
    intake: Intake,
    said: Vec<Said>,
    performing: bool,
    watched: Option<Watched>,
    sent: Vec<String>,
    taken: Vec<TakenFile>,
    asked: Vec<Load>,
}

pub type Broadcasts = BTreeMap<String, (String, Shape)>;
pub type TakenFile = (String, String, String);
pub type Kept = (String, PathBuf, u64);

#[derive(Default, serde::Deserialize)]
pub struct Inventory {
    pub serves: bool,
    pub film: bool,
    pub captures: Vec<String>,
    pub displays: Vec<String>,
    pub presents: bool,
    pub kept: Vec<Kept>,
    pub read: Vec<(String, PathBuf, String)>,
}

#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct Load {
    pub address: String,
    pub name: String,
    pub from: String,
    pub label: String,
    pub size: Option<u64>,
    pub nodes: Vec<String>,
    pub refused: bool,
}

pub type Rehearsal = (Interfaces, BTreeMap<String, serde_json::Value>);

const REHEARSAL: Duration = Duration::from_millis(100);
const GLANCE: Duration = Duration::from_millis(20);
const BLINK: Duration = Duration::from_millis(1);

#[derive(Debug, Deserialize)]
pub struct AudioBlock {
    pub pairs: u32,
    pub device: String,
    pub group: String,
    pub start: f64,
    pub end: f64,
    #[serde(skip)]
    pub samples: Vec<[f32; 2]>,
}

type Delivery = (String, Vec<String>, bool, String, bool, bool, u8);
type DeviceChange = (String, bool, Result<u16, String>);

#[derive(Default)]
struct Intake {
    devices: Vec<DeviceChange>,
    parts: Vec<(String, u64, u64)>,
    losses: Vec<(String, String, u64)>,
    blocks: Vec<Vec<u8>>,
}

#[derive(serde::Deserialize)]
struct Advance {
    broadcasts: Option<Broadcasts>,
    #[serde(flatten)]
    progress: Progress,
    #[serde(default)]
    audio: Vec<AudioBlock>,
    #[serde(default)]
    retry: Vec<String>,
    #[serde(default)]
    inputs: Vec<String>,
    watched: Option<Watched>,
    #[serde(default)]
    sent: Vec<String>,
    #[serde(default)]
    taken: Vec<TakenFile>,
    #[serde(default)]
    asked: Vec<Load>,
    #[serde(default)]
    said: Vec<Said>,
    #[serde(default)]
    gifts: Vec<Delivery>,
    sound_delays: Option<BTreeMap<String, u32>>,
}

#[derive(serde::Deserialize)]
struct Ran {
    values: BTreeMap<String, Values>,
    warned: Vec<(String, String)>,
}

#[derive(Clone, Copy, Debug, Default, serde::Deserialize)]
pub struct Progress {
    #[serde(default)]
    pub presents: bool,
    pub reached: bool,
    pub time: f64,
    pub tick: Option<u64>,
    pub next: Option<f64>,
    pub steps: usize,
    #[serde(default)]
    pub io_changed: bool,
    #[serde(default)]
    pub running: usize,
    #[serde(default)]
    pub pending: bool,
    pub look: Option<f64>,
    #[serde(skip)]
    pub restarted: bool,
}

impl Progress {
    pub fn active(&self) -> bool {
        self.pending || self.next.is_some()
    }
}

#[derive(serde::Deserialize)]
struct Frame {
    updates: BTreeMap<String, Values>,
    removed: Vec<String>,
    errors: BTreeMap<String, String>,
    animate: bool,
}

#[derive(serde::Deserialize)]
pub struct DisplayFrame {
    #[serde(skip)]
    _sources: Vec<Arc<serde_json::value::RawValue>>,
    pub flowing: std::collections::HashSet<Endpoint>,
    pub displays: BTreeMap<String, serde_json::Value>,
    pub sample: Option<String>,
    pub errors: BTreeMap<String, String>,
    pub animate: bool,
}

impl TryFrom<crate::PreviewFrame> for DisplayFrame {
    type Error = Error;

    fn try_from(frame: crate::PreviewFrame) -> Result<Self, Error> {
        let displays = frame
            .displays
            .iter()
            .map(|(id, display)| Ok((id.clone(), serde_json::from_str(display.get())?)))
            .collect::<Result<_, serde_json::Error>>()?;
        Ok(Self {
            _sources: frame.displays.into_values().collect(),
            flowing: std::sync::Arc::unwrap_or_clone(frame.flowing),
            displays,
            sample: frame.sample,
            errors: frame.errors,
            animate: frame.animate || frame.shows_clock,
        })
    }
}

impl LiveGraph {
    pub fn aside(&mut self, aside: bool) {
        let _ = self.engine.runtime.step(aside);
    }

    pub fn move_to(&mut self, from: &Path, to: &Path, copied: bool) -> Result<(), Error> {
        self.engine.ports.trials.worker = None;
        let runtime = &mut self.engine.runtime;
        runtime.move_to(from, to, copied).map_err(Error::Runtime)
    }

    pub fn install_ui(&mut self, source: &str) -> Result<(), Error> {
        self.engine.ports.trials.worker = None;
        let runtime = &mut self.engine.runtime;
        runtime.install_ui(source).map_err(Error::Runtime)
    }

    pub fn port_cap(&mut self) -> Result<serde_json::Value, Error> {
        let cap = self.engine.request(json!(["portCap"]));
        decode(cap.map_err(Error::Runtime)?)
    }

    pub fn face_of(&self, name: &str) -> Option<Arc<serde_json::value::RawValue>> {
        self.engine.runtime.offered(name)?.0
    }

    pub fn ui_action(
        &mut self,
        id: &str,
        name: &str,
        event: &serde_json::Value,
    ) -> Result<Deed, Error> {
        if !self.runs(id) {
            self.engine
                .runtime
                .prepare_hand(name)
                .map_err(Error::Execution)?;
        }
        let offered = self.engine.runtime.offered(name);
        let facts = offered.map(|(_, facts)| facts);
        let request = json!(["uiAction", id, name, event, facts]);
        decode(self.engine.request(request).map_err(Error::Execution)?)
    }

    pub fn play_press(&mut self, id: &str, value: i64) -> Result<(), Error> {
        if self.runs(id) && self.interfaces().contains_key(id) {
            self.engine
                .request(json!(["playPress", id, value]))
                .map_err(Error::Execution)?;
            self.idle_requests = None;
        }
        Ok(())
    }

    pub fn aim(
        &mut self,
        id: &str,
        key: &str,
        aim: &serde_json::Value,
        hand: Option<&str>,
    ) -> Result<Aimed, Error> {
        if !self.runs(id)
            && let Some(name) = hand
        {
            self.engine
                .runtime
                .prepare_hand(name)
                .map_err(Error::Execution)?;
        }
        let offered = hand.and_then(|hand| self.engine.runtime.offered(hand));
        let facts = offered.map(|(_, facts)| facts);
        let request = json!(["aim", id, key, aim, facts]);
        decode(self.engine.request(request).map_err(Error::Execution)?)
    }

    pub fn let_go(&mut self) {
        let _ = self.engine.request(json!(["letGo"]));
    }

    pub fn recover_ports(&mut self) -> Result<serde_json::Value, Error> {
        let result = self
            .engine
            .request(json!(["recoverPorts"]))
            .map_err(Error::Runtime)?;
        decode(result)
    }

    pub fn read_buffer(
        &mut self,
        node: &str,
        port: &str,
        attribute: Option<&str>,
    ) -> Result<MediaBuffer, Error> {
        self.engine.read_buffer(node, port, attribute)
    }

    pub fn picture(&mut self, ids: &[String]) -> Result<Poll<Option<Picture>>, Error> {
        self.developed(&json!(["picture", ids]))
    }

    fn developed(&mut self, order: &serde_json::Value) -> Result<Poll<Option<Picture>>, Error> {
        let found = self.engine.runtime.request(order);
        match found.map_err(Error::Execution)? {
            Response::Json(json) if json == b"\"late\"" => Ok(Poll::Pending),
            found => taken(found).map(Poll::Ready),
        }
    }

    pub fn pose(&mut self, from: &Endpoint) -> Result<(Option<u32>, bool), Error> {
        let found = self.engine.request(json!(["pose", from.node, from.port]));
        decode(found.map_err(Error::Execution)?)
    }

    pub fn photo(&mut self, pose: u32) -> Result<Poll<Option<Picture>>, Error> {
        self.developed(&json!(["photo", pose]))
    }

    pub fn feeds(&mut self, from: &Endpoint) -> Result<Feeds, Error> {
        let found = self.engine.request(json!(["feeds", from.node, from.port]));
        decode(found.map_err(Error::Execution)?)
    }

    pub fn trace_values(&mut self) -> Result<TraceCapture, Error> {
        let found = self.engine.request(json!(["traceValues"]));
        decode(found.map_err(Error::Execution)?)
    }

    pub fn retuned(&mut self) -> bool {
        std::mem::take(&mut self.retuned)
    }

    pub fn stale(&self) -> bool {
        self.resolved.settled.is_empty() && !self.resolved.interfaces.is_empty()
    }

    pub async fn register(&mut self, kind: &str, source: &str) -> Result<(), Error> {
        self.engine.register(kind, source).await
    }

    pub fn metadata(&self, kind: &str) -> Option<&Metadata> {
        self.engine.metadata(kind)
    }

    pub fn resolve(&mut self, kind: &str, config: &Values) -> Result<Interface, Error> {
        self.engine.resolve(kind, config)
    }

    pub fn template(
        &mut self,
        kind: &str,
        places: &[[f32; 2]],
    ) -> Result<(Interface, serde_json::Value), Error> {
        let defaults = Values::new();
        let interface = self.engine.resolve(kind, &defaults)?;
        let step = json!({
            "id": kind, "kind": kind, "sources": {},
            "actual": interface.inputs, "typed": {}, "interface": interface,
        });
        let sized = |[width, height]: &[f32; 2]| json!({ "width": width, "height": height });
        let places: Vec<_> = places.iter().map(sized).collect();
        let request = json!(["preview", [step], { "places": places }]);
        let mut displays: BTreeMap<String, _> = self.engine.resolve_request(kind, kind, request)?;
        let display = displays.remove(kind).unwrap_or_default();
        Ok((interface, display))
    }

    pub fn rehearse(&mut self, graph: &Graph, shown: bool) -> Result<Rehearsal, Error> {
        let (resolved, plan) = self.engine.resolve_graph(graph, None, true)?;
        if !shown {
            return Ok((resolved.interfaces, BTreeMap::new()));
        }
        let steps = plan.iter().map(|step| serde_json::from_slice(&step.json));
        let steps: Vec<serde_json::Value> = steps.collect::<Result<_, _>>()?;
        let displays = self.engine.request(json!(["preview", steps]));
        let displays = decode(displays.map_err(Error::Execution)?)?;
        Ok((resolved.interfaces, displays))
    }

    pub fn misfits(&mut self, kind: &str, config: &Values) -> Result<Vec<String>, Error> {
        let result = self.engine.request(json!(["misfits", kind, config]));
        decode(result.map_err(Error::Execution)?)
    }

    pub fn compile_wgsl(
        &mut self,
        kind: &str,
        text: &str,
    ) -> Result<Poll<Option<crate::CodeError>>, Error> {
        let answer = self
            .engine
            .request(json!(["compileWGSL", kind, text]))
            .map_err(Error::Execution)?;
        match answer {
            Response::Json(json) if json == b"\"pending\"" => Ok(Poll::Pending),
            found => decode(found).map(Poll::Ready),
        }
    }

    pub fn validation(&self, overlay: Option<(&Path, &str)>) -> Result<Self, Error> {
        let runtime = self
            .engine
            .runtime
            .validation(overlay)
            .map_err(Error::Runtime)?;
        Engine::from_runtime(runtime).live(&Graph::default())
    }

    pub fn profile_as(&mut self, owner: gemma_shared::profiler::Owner) {
        self.engine.runtime.profile_as(owner);
    }

    pub fn interrupt_handle(&self) -> Interrupt {
        self.engine.runtime.interrupt.clone()
    }

    pub fn register_at(
        &mut self,
        kind: &str,
        source: &str,
        origin: Option<&Path>,
    ) -> Result<(), Error> {
        self.engine.register_at(kind, source, origin)
    }

    pub fn config(&self, kind: &str) -> Option<&Config> {
        self.engine.config(kind)
    }

    pub fn name(&self, kind: &str) -> Option<&str> {
        self.engine.name(kind)
    }

    pub fn interfaces(&self) -> &Interfaces {
        &self.resolved.interfaces
    }

    pub fn results(&self) -> &BTreeMap<String, Values> {
        &self.results
    }

    pub fn faults(&mut self) -> Result<BTreeMap<String, String>, Error> {
        let reply = self.engine.request(json!(["faults"]));
        decode(reply.map_err(Error::Execution)?)
    }

    pub fn errors(&self) -> &BTreeMap<String, String> {
        &self.errors
    }

    pub fn preview_node(
        &mut self,
        node: &Node,
        cables: BTreeMap<&str, Option<&Endpoint>>,
    ) -> Result<Interface, Error> {
        let mut step = Step::new(node);
        for (name, source) in cables {
            let name = name.to_owned();
            if let Some(source) = source {
                step.sources.insert(name, source.clone());
            } else {
                step.open.insert(name);
            }
        }
        let around = &self.resolved.interfaces;
        let trial = self
            .engine
            .ports
            .trials
            .engine(&self.engine.runtime, &node.kind)?;
        loop {
            match trial.resolve_step(&step, around, Some(around), Pass::Once) {
                Err(Error::Graph(error)) if step.loosen(&error) => {}
                done => {
                    let (step, mut spec, inputs) = done?;
                    self.engine.finish(&step, &mut spec, &inputs, around)?;
                    return Ok(spec);
                }
            }
        }
    }

    pub fn update(&mut self, graph: &Graph) -> Result<(), Error> {
        let prepared = self.prepare(graph)?;
        self.install(prepared)
    }

    pub fn prepare(&mut self, graph: &Graph) -> Result<Prepared, Error> {
        let (resolved, plan) = self
            .engine
            .resolve_graph(graph, Some(&self.resolved), true)?;
        Ok(Prepared {
            resolved,
            plan,
            ticks: graph.ticks,
            away: self.share.away(graph),
        })
    }

    pub fn share(&mut self, share: Share, graph: &Graph) -> Result<bool, Error> {
        if self.share == share {
            return Ok(false);
        }
        self.engine
            .runtime
            .part(share.away(graph))
            .map_err(Error::Runtime)?;
        self.engine.runtime.hold_pictures(|id| {
            let owner = self.resolved.wiring.routes.owner(id);
            let local = share.runs(owner);
            (self.share.runs(owner) != local).then_some(!local)
        });
        self.engine.runtime.borrow_cards(Default::default());
        self.share = share;
        self.idle_requests = None;
        Ok(true)
    }

    pub fn routes(&self) -> &Routes {
        &self.resolved.wiring.routes
    }

    pub fn runs(&self, node: &str) -> bool {
        self.share.runs(self.routes().owner(node))
    }

    pub fn memories(
        &mut self,
        nodes: &BTreeSet<String>,
    ) -> Result<BTreeMap<String, serde_json::Value>, Error> {
        let reply = self.engine.request(json!(["memories", nodes]));
        decode(reply.map_err(Error::Execution)?)
    }

    pub fn pass_notes(
        &mut self,
        memories: &BTreeMap<String, serde_json::Value>,
    ) -> Result<(), Error> {
        let notes: Vec<_> = memories
            .iter()
            .filter(|(_, value)| {
                value
                    .get("notes")
                    .and_then(serde_json::Value::as_array)
                    .is_some_and(|notes| !notes.is_empty())
            })
            .map(|(id, _)| id)
            .collect();
        if !notes.is_empty() {
            self.engine
                .request(json!(["passNotes", notes]))
                .map_err(Error::Execution)?;
        }
        Ok(())
    }

    pub fn recall(&mut self, memories: &BTreeMap<String, serde_json::Value>) -> Result<(), Error> {
        if memories.is_empty() {
            return Ok(());
        }
        let reply = self.engine.request(json!(["recall", memories]));
        reply.map(drop).map_err(Error::Execution)
    }

    pub fn join(&mut self, time: Duration) -> Result<(), Error> {
        self.reset()?;
        let joined = self.engine.request(json!(["join", time.as_secs_f64()]));
        joined.map(drop).map_err(Error::Execution)
    }

    pub fn retry(&mut self, ids: &std::collections::BTreeSet<String>) -> Result<(), Error> {
        self.engine
            .request(json!(["retry", ids]))
            .map(drop)
            .map_err(Error::Execution)
    }

    pub fn thin(&mut self, ids: BTreeMap<String, BTreeMap<String, u8>>) -> Result<(), Error> {
        if self.thin != ids {
            self.engine
                .request(json!(["thin", ids]))
                .map_err(Error::Execution)?;
            self.thin = ids;
        }
        Ok(())
    }

    pub fn renew(&mut self) -> Result<(), Error> {
        let renewed = self.engine.request(json!(["renew"]));
        renewed.map(drop).map_err(Error::Execution)
    }

    pub fn withdraw(&mut self, owners: &std::collections::BTreeSet<String>) -> Result<(), Error> {
        self.engine
            .request(json!(["withdraw", owners]))
            .map(drop)
            .map_err(Error::Execution)
    }

    pub fn arrive(&mut self, items: &[impl serde::Serialize], data: &[&[u8]]) -> Result<(), Error> {
        let runtime = &mut self.engine.runtime;
        let arrived = runtime.request_with(&json!(["arrive", items]), data);
        self.idle_requests = None;
        arrived.map(drop).map_err(Error::Execution)
    }

    pub fn borders(&mut self) -> Result<Borders, Error> {
        decode(
            self.engine
                .request(json!(["borders"]))
                .map_err(Error::Execution)?,
        )
    }

    pub fn gifts(&mut self) -> Vec<Gift> {
        std::mem::take(&mut self.gifts)
    }

    pub fn install(&mut self, prepared: Prepared) -> Result<(), Error> {
        let Prepared {
            resolved,
            plan,
            ticks,
            away,
        } = prepared;
        self.engine.install("live", plan, ticks, away)?;
        if self.ticks != ticks {
            self.clear_audio();
            self.results.clear();
            self.errors.clear();
            self.ticks = ticks;
        }
        self.resolved = resolved;
        self.idle_requests = None;
        Ok(())
    }

    pub fn ticks(&self) -> u32 {
        self.ticks
    }

    pub fn shows_clock(&self) -> bool {
        self.shows_clock.load(Ordering::Relaxed)
    }

    pub fn try_step(&mut self) -> Result<Progress, Error> {
        self.advance_inner(None, 1, json!({"mode": "exact"}))
    }

    pub fn step(&mut self) -> Result<Progress, Error> {
        let progress = self.try_step()?;
        self.complete(progress)
    }

    fn complete(&mut self, mut progress: Progress) -> Result<Progress, Error> {
        while progress.pending {
            std::thread::sleep(BLINK);
            progress = self.advance_to(Duration::from_secs_f64(progress.time), 1)?;
        }
        Ok(progress)
    }

    pub fn advance_to(&mut self, target: Duration, limit: usize) -> Result<Progress, Error> {
        self.advance_inner(Some(target), limit, json!({}))
    }

    pub fn play_to(&mut self, target: Duration) -> Result<Progress, Error> {
        self.play_from(false, target, Duration::ZERO, None)
    }

    fn play_from(
        &mut self,
        exact: bool,
        target: Duration,
        slice: Duration,
        busy: Option<&str>,
    ) -> Result<Progress, Error> {
        self.idle_requests = None;
        let ms = |time: Duration| time.as_secs_f64() * 1000.;
        let pace = (ms(slice), exact, busy, exact && !self.performing);
        let mut request = json!(["play", target.as_secs_f64(), pace, self.shows_clock()]);
        let Intake {
            parts,
            losses,
            devices,
            blocks,
        } = std::mem::take(&mut self.intake);
        if (!devices.is_empty() || !blocks.is_empty() || !losses.is_empty())
            && let Some(request) = request.as_array_mut()
        {
            request.push(json!([parts, devices, losses]));
        }
        let runtime = &mut self.engine.runtime;
        let result = runtime.request_with(&request, &blocks);
        self.progress(result.map_err(Error::Execution)?)
    }

    pub fn rehearse_to(&mut self, target: Duration, busy: Option<&str>) -> Result<Progress, Error> {
        let progress = self.play_from(true, target, REHEARSAL, busy)?;
        self.finish(progress, None)
    }

    pub fn scout(&mut self, patience: Duration) -> Result<bool, Error> {
        let end = Some(Instant::now() + patience);
        for _ in 0..2 {
            let progress = self.try_step()?;
            if self.finish(progress, end)?.running > 0 {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn finish(&mut self, mut progress: Progress, end: Option<Instant>) -> Result<Progress, Error> {
        while progress.running > 0 && end.is_none_or(|end| Instant::now() < end) {
            if self.settle(GLANCE)? {
                std::thread::sleep(BLINK);
            }
            let time = Duration::from_secs_f64(progress.time);
            let now = self.advance_inner(Some(time), 1, json!({"mode": "rehearsal"}))?;
            progress = Progress {
                reached: if progress.pending {
                    now.reached
                } else {
                    progress.reached
                },
                steps: progress.steps + now.steps,
                restarted: progress.restarted | now.restarted,
                ..now
            };
        }
        Ok(progress)
    }

    pub fn retry_outputs(&mut self) -> Vec<String> {
        std::mem::take(&mut self.retry)
    }

    pub fn audio(&mut self) -> (Vec<AudioBlock>, Vec<String>) {
        (std::mem::take(&mut self.audio), self.inputs.clone())
    }

    pub fn capture(
        &mut self,
        devices: Vec<DeviceChange>,
        losses: Vec<(String, String, u64)>,
        incoming: impl IntoIterator<Item = (String, u64, u64, Vec<[f32; 2]>)>,
    ) {
        self.intake.devices.extend(devices);
        self.intake.losses.extend(losses);
        for (name, generation, lost, samples) in incoming {
            self.intake.parts.push((name, generation, lost));
            self.intake.blocks.push(
                samples
                    .into_iter()
                    .flatten()
                    .flat_map(f32::to_ne_bytes)
                    .collect(),
            );
        }
    }

    pub fn said(&mut self) -> Vec<Said> {
        std::mem::take(&mut self.said)
    }

    pub fn watched(&mut self) -> Option<Watched> {
        self.watched.take()
    }

    pub fn sent(&mut self) -> Vec<String> {
        std::mem::take(&mut self.sent)
    }

    pub fn taken(&mut self) -> Vec<TakenFile> {
        std::mem::take(&mut self.taken)
    }

    pub fn webcams(&mut self) -> Result<Vec<Option<String>>, Error> {
        decode(
            self.engine
                .request(json!(["webcams"]))
                .map_err(Error::Execution)?,
        )
    }

    pub fn listens(&mut self) -> Result<bool, Error> {
        decode(
            self.engine
                .request(json!(["listens"]))
                .map_err(Error::Execution)?,
        )
    }

    pub fn asked(&self) -> &[Load] {
        &self.asked
    }

    pub fn allow(&mut self, address: &str, yes: bool) -> Result<(), Error> {
        let result = self.engine.request(json!(["allow", address, yes]));
        result.map(drop).map_err(Error::Execution)
    }

    pub fn inventory_for(&mut self, ids: &BTreeSet<String>) -> Result<Inventory, Error> {
        let kept = self.engine.request(json!(["taken", ids]));
        decode(kept.map_err(Error::Execution)?)
    }

    pub fn inventory(&mut self) -> Result<Inventory, Error> {
        self.engine.inventory()
    }

    pub fn perform(&mut self, performing: bool) -> Result<bool, Error> {
        if self.performing == performing {
            return Ok(false);
        }
        let result = self.engine.request(json!(["perform", performing]));
        self.performing = performing;
        if !performing {
            self.clear_audio();
        }
        decode(result.map_err(Error::Execution)?)
    }

    fn clear_audio(&mut self) {
        self.audio.clear();
        self.retry.clear();
        self.inputs.clear();
        self.intake = Intake::default();
    }

    pub fn touch(&mut self, news: &[News]) -> Result<(), Error> {
        let result = self.engine.request(json!(["touch", news]));
        result.map(drop).map_err(Error::Execution)
    }

    pub fn windows(
        &mut self,
        sizes: &serde_json::Value,
    ) -> Result<BTreeMap<String, PathBuf>, Error> {
        let files = self.engine.request(json!(["windows", sizes]));
        decode(files.map_err(Error::Execution)?)
    }

    fn progress(&mut self, result: Response) -> Result<Progress, Error> {
        let (header, mut blocks) = match result {
            Response::Blocks { json, blocks } => (Response::Json(json), blocks),
            response => (response, vec![]),
        };
        let Advance {
            broadcasts,
            progress,
            audio,
            retry,
            inputs,
            watched,
            sent,
            taken,
            asked,
            said,
            gifts,
            sound_delays,
        } = decode(whole(header)?)?;
        if sound_delays.is_some() {
            self.sound_delays = sound_delays;
        }
        if audio.len() + gifts.len() != blocks.len() {
            return Err(Error::Runtime("Missing blocks".into()));
        }
        let data = blocks.split_off(audio.len());
        let gifts = gifts.into_iter().zip(data);
        self.gifts.extend(
            gifts.map(
                |((id, to, heard, owner, clear, picture, waited), data)| Gift {
                    waited,
                    picture,
                    owner,
                    clear,
                    id,
                    to,
                    heard,
                    data,
                },
            ),
        );
        self.inputs = inputs;
        self.retry.extend(retry);
        for (mut block, bytes) in audio.into_iter().zip(blocks) {
            let (pairs, []) = bytes.as_chunks::<8>() else {
                return Err(Error::Runtime("Incomplete stereo samples".into()));
            };
            block.samples = pairs
                .iter()
                .map(|pair| {
                    let (channels, []) = pair.as_chunks::<4>() else {
                        unreachable!()
                    };
                    [
                        f32::from_ne_bytes(channels[0]),
                        f32::from_ne_bytes(channels[1]),
                    ]
                })
                .collect();
            self.audio.push(block);
        }
        self.said.extend(said);
        self.sent.extend(sent);
        self.taken.extend(taken);
        self.asked = asked;
        if let Some(broadcasts) = broadcasts {
            self.broadcasts = broadcasts;
            self.engine.ports = PortCache::default();
            self.resolved.settled.clear();
            self.retuned = true;
        }
        if let Some(watched) = watched {
            self.watched.get_or_insert_default().update(watched);
        }
        let restarted = std::mem::take(&mut self.engine.runtime.restarted);
        self.performing &= !restarted;
        Ok(Progress {
            restarted,
            ..progress
        })
    }

    pub fn restarted(&self) -> bool {
        self.engine.runtime.restarted
    }

    pub fn starts(&self) -> u64 {
        self.engine.runtime.starts
    }

    pub fn settle(&mut self, timeout: Duration) -> Result<bool, Error> {
        const SLICE: Duration = Duration::from_millis(100);
        let start = Instant::now();
        loop {
            let left = timeout.saturating_sub(start.elapsed());
            let slice = left.min(SLICE).as_millis() as u64;
            let result = self
                .engine
                .request(json!(["settle", slice]))
                .map_err(Error::Execution)?;
            let settled = decode(result)?;
            if settled || left <= SLICE {
                return Ok(settled);
            }
        }
    }

    fn advance_inner(
        &mut self,
        target: Option<Duration>,
        limit: usize,
        mut options: serde_json::Value,
    ) -> Result<Progress, Error> {
        if limit == 0 {
            return Err(Error::Execution(
                "The simulation step budget must be positive".into(),
            ));
        }
        self.idle_requests = None;
        options["limit"] = json!(limit);
        options["awake"] = json!(self.shows_clock());
        let result = self
            .engine
            .request(json!(["advance", target.map(|d| d.as_secs_f64()), options]))
            .map_err(Error::Execution)?;
        self.progress(result)
    }

    pub fn reset(&mut self) -> Result<(), Error> {
        self.engine
            .request(json!(["reset", self.engine.runtime.picks]))
            .map_err(Error::Execution)?;
        self.performing &= !std::mem::take(&mut self.engine.runtime.restarted);
        self.idle_requests = None;
        self.clear_audio();
        self.gifts.clear();
        self.results.clear();
        self.errors.clear();
        Ok(())
    }

    pub fn send_cards(
        &mut self,
        ids: &[String],
        inside: &std::collections::BTreeSet<String>,
        inspect: Option<&Connection>,
        asks: crate::bun::Asks,
        last: u64,
    ) -> Option<crate::RemoteCards> {
        if ids
            .iter()
            .chain(inside)
            .any(|id| !self.runs(id) || !self.interfaces().contains_key(id))
            || inspect.is_some_and(|wire| !self.runs(&wire.from.node))
        {
            return None;
        }
        self.engine
            .runtime
            .send_cards(ids, inside, inspect, asks, last)
            .ok()
    }

    pub fn card_requests(&self) -> crate::bun::Asks {
        self.asks.lock().unwrap().clone()
    }

    pub fn borrow_cards(&mut self, cards: crate::RemoteCards) {
        self.engine.runtime.borrow_cards(cards);
    }

    pub fn pick(&mut self, items: Vec<usize>) {
        self.engine.runtime.picks = items;
    }

    pub fn show_channels(&mut self, names: Vec<String>) {
        self.engine.runtime.channels = names;
    }

    pub fn leave(&mut self, later: impl IntoIterator<Item = String>) {
        self.engine.runtime.later = later.into_iter().collect();
    }

    pub fn prepare_preview(
        &mut self,
        ids: &[String],
        inspect: Option<&Connection>,
        layout: bool,
    ) -> impl FnOnce(&mut crate::Presenter) -> Result<DisplayFrame, Error> + Send + use<> {
        let draw = self.draw_frame(ids.into(), inspect, layout, true, None);
        move |presenter| draw(presenter)?.try_into()
    }

    pub fn prepare_frame(
        &mut self,
        ids: &[String],
        inspect: Option<&Connection>,
        layout: bool,
    ) -> impl FnOnce(&mut crate::Presenter) -> Result<crate::PreviewFrame, Error> + Send + use<>
    {
        self.draw_frame(ids.into(), inspect, layout, false, None)
    }

    pub fn prepare_changes(
        &mut self,
        ids: Arc<[String]>,
        inspect: Option<&Connection>,
        layout: bool,
        view: crate::PreviewView,
        ticket: crate::PreviewTicket,
    ) -> impl FnOnce(&mut crate::Presenter) -> Result<crate::PreviewFrame, Error> + Send + use<>
    {
        self.draw_frame(ids, inspect, layout, false, Some((view, ticket)))
    }

    fn draw_frame(
        &mut self,
        ids: Arc<[String]>,
        inspect: Option<&Connection>,
        layout: bool,
        whole: bool,
        view: Option<(crate::PreviewView, crate::PreviewTicket)>,
    ) -> impl FnOnce(&mut crate::Presenter) -> Result<crate::PreviewFrame, Error> + Send + use<>
    {
        let asks = std::mem::take(&mut *self.asks.lock().unwrap());
        let snapshot =
            self.engine
                .runtime
                .snapshot(ids, inspect, layout, whole, asks, view.as_ref());
        let (shows_clock, asks) = (self.shows_clock.clone(), self.asks.clone());
        move |presenter| {
            if let Some((view, _)) = view {
                presenter.motion = view.motion;
                presenter.windows = view.windows;
                presenter.held = view.held;
                presenter.popup = view.popup;
                presenter.faces = view.faces;
            }
            let mut frame = snapshot
                .and_then(|frame| presenter.render(&frame, whole))
                .map_err(Error::Execution)?;
            asks.lock().unwrap().append(&mut frame.asks);
            shows_clock.store(frame.shows_clock, Ordering::Relaxed);
            Ok(frame)
        }
    }

    pub fn prepare_ui_check(
        &mut self,
        ids: &[String],
    ) -> impl FnOnce(&str) -> Result<([DisplayFrame; 2], bool), Error> + Send + use<> {
        let asks = std::mem::take(&mut *self.asks.lock().unwrap());
        let runtime = &mut self.engine.runtime;
        let snapshot = runtime.snapshot(ids.into(), None, true, true, asks, None);
        let asks = self.asks.clone();
        move |source| {
            let (mut old, mut new) = snapshot
                .and_then(|frame| frame.compare_ui(source))
                .map_err(Error::Execution)?;
            for frame in [&mut old, &mut new] {
                asks.lock().unwrap().append(&mut frame.asks);
            }
            let late = old.late || new.late;
            Ok(([old.try_into()?, new.try_into()?], late))
        }
    }

    pub fn refresh(&mut self, requested: &[String]) -> Result<bool, Error> {
        if self.idle_requests.as_deref() == Some(requested) {
            return Ok(false);
        }
        self.sample(requested, None)
    }

    pub fn refresh_at(&mut self, requested: &[String], time: Duration) -> Result<bool, Error> {
        self.sample(requested, Some(time))
    }

    fn sample(&mut self, requested: &[String], time: Option<Duration>) -> Result<bool, Error> {
        if let Some(id) = requested
            .iter()
            .find(|id| !self.resolved.interfaces.contains_key(*id))
        {
            return Err(GraphError::UnknownNode(id.clone()).into());
        }
        let result = self
            .engine
            .request(json!(["refresh", requested, time.map(|t| t.as_secs_f64())]))
            .map_err(Error::Execution)?;
        let frame: Frame = decode(result)?;
        for id in frame.removed {
            self.results.remove(&id);
        }
        self.results.extend(frame.updates);
        self.errors = frame.errors;
        self.idle_requests = (!frame.animate).then(|| requested.to_vec());
        Ok(frame.animate)
    }
}

pub type Taken = Result<Vec<u8>, (String, Option<String>)>;

pub struct CompiledGraph<'a> {
    engine: &'a mut Engine,
    interfaces: Interfaces,
    ticks: FrameRate,
    warned: IndexSet<(String, String)>,
    finished: bool,
}

impl Drop for CompiledGraph<'_> {
    fn drop(&mut self) {
        let _ = self.finish();
    }
}

impl CompiledGraph<'_> {
    pub fn inventory(&mut self) -> Result<Inventory, Error> {
        self.engine.inventory()
    }

    pub fn filmed(&mut self, node: &str, port: &str) -> Result<Option<Picture>, Error> {
        self.engine.filmed(node, port)
    }

    pub fn read_buffer(
        &mut self,
        node: &str,
        port: &str,
        attribute: Option<&str>,
    ) -> Result<MediaBuffer, Error> {
        self.engine.read_buffer(node, port, attribute)
    }

    pub fn interfaces(&self) -> &Interfaces {
        &self.interfaces
    }

    pub fn export_only(&mut self, from: &Endpoint, fps: impl Into<FrameRate>) -> Result<(), Error> {
        self.engine
            .request(json!(["export", from, fps.into()]))
            .map(drop)
            .map_err(Error::Execution)
    }

    pub fn save_only(&mut self, id: &str, fps: FrameRate) -> Result<(), Error> {
        self.engine
            .request(json!(["save", id, fps]))
            .map(drop)
            .map_err(Error::Execution)
    }

    pub fn shutter(
        &mut self,
        degrees: u16,
        looks: u16,
        end: Option<Duration>,
    ) -> Result<(), Error> {
        if degrees > 360 || !(1..=256).contains(&looks) {
            return Err(Error::Runtime(
                "Choose a shutter from 0 to 360 degrees and 1 to 256 looks".into(),
            ));
        }
        if end.is_some() || degrees > 0 && looks > 1 {
            self.engine
                .request(json!([
                    "shutter",
                    degrees,
                    looks,
                    end.map(|time| time.as_secs_f64())
                ]))
                .map_err(Error::Execution)?;
        }
        Ok(())
    }

    pub fn saved_file(&mut self, id: &str) -> Result<Option<String>, Error> {
        decode(
            self.engine
                .request(json!(["saved", id]))
                .map_err(Error::Execution)?,
        )
    }

    pub fn loudness(&mut self, id: &str) -> Result<Option<String>, Error> {
        decode(
            self.engine
                .request(json!(["loudness", id]))
                .map_err(Error::Execution)?,
        )
    }

    pub fn recordings(&mut self) -> Result<Vec<(String, Taken)>, Error> {
        let rest = json!(["export", null, self.ticks]);
        self.engine.request(rest).map_err(Error::Execution)?;
        self.run_at(Duration::ZERO)?;
        self.run()?;
        let found = self.engine.request(json!(["recordings"]));
        let found: Vec<(String, Option<String>, Option<String>)> =
            decode(found.map_err(Error::Execution)?)?;
        let taken = found.into_iter().map(|(id, stopped, fault)| {
            let taken = match stopped {
                Some(by) => Err((by, fault)),
                None => match self.engine.request(json!(["recording", id])) {
                    Ok(Response::Buffer { bytes, .. }) => Ok(bytes),
                    Ok(_) => Err((id.clone(), Some("It gave no recording.".into()))),
                    Err(error) => Err((id.clone(), Some(error))),
                },
            };
            (id, taken)
        });
        Ok(taken.collect())
    }

    pub fn run(&mut self) -> Result<BTreeMap<String, Values>, Error> {
        self.sample(None)
    }

    pub fn run_frame(
        &mut self,
        frame: u32,
        fps: impl Into<FrameRate>,
    ) -> Result<BTreeMap<String, Values>, Error> {
        self.run_at(Duration::from_secs_f64(fps.into().seconds(frame)))
    }

    pub fn run_at(&mut self, time: Duration) -> Result<BTreeMap<String, Values>, Error> {
        self.sample(Some(time))
    }

    fn sample(&mut self, time: Option<Duration>) -> Result<BTreeMap<String, Values>, Error> {
        let request = json!(["run", time.map(|t| t.as_secs_f64())]);
        let result = self.engine.request(request).map_err(Error::Execution)?;
        let Ran { values, warned } = decode(whole(result)?)?;
        self.warned.extend(warned);
        Ok(values)
    }

    pub fn finish(&mut self) -> Result<(), Error> {
        self.close(true)
    }

    pub fn abort(&mut self) -> Result<(), Error> {
        self.close(false)
    }

    fn close(&mut self, whole: bool) -> Result<(), Error> {
        if !std::mem::replace(&mut self.finished, true) {
            let answer = self
                .engine
                .request(json!(["finish", whole]))
                .map_err(Error::Execution)?;
            self.warned.extend(decode::<Vec<(String, String)>>(answer)?);
        }
        Ok(())
    }

    pub fn warned(&mut self) -> IndexSet<(String, String)> {
        std::mem::take(&mut self.warned)
    }

    pub fn advance_until(&mut self, end: Duration) -> Result<(), Error> {
        let ticks = self.ticks.before(end);
        if let Some(last) = ticks.checked_sub(1) {
            self.run_at(Duration::from_secs_f64(
                last as f64 * f64::from(self.ticks.1) / f64::from(self.ticks.0),
            ))?;
        }
        self.engine
            .request(json!(["end", end.as_secs_f64()]))
            .map(drop)
            .map_err(Error::Execution)
    }
}

fn ask<T: DeserializeOwned>(runtime: &mut Bun, node: &Node, bytes: &[u8]) -> Result<T, Error> {
    resolved(runtime.query(bytes), &node.id, &node.kind)
}

fn resolved<T: DeserializeOwned>(
    answer: Result<Response, String>,
    id: &str,
    kind: &str,
) -> Result<T, Error> {
    let result = answer.map_err(|message| Error::Resolve {
        id: id.to_owned(),
        kind: kind.to_owned(),
        message,
    })?;
    decode(result)
}

fn whole(response: Response) -> Result<Response, Error> {
    match &response {
        Response::Json(json) if json.starts_with(b"\"") => {
            Err(Error::Late(serde_json::from_slice(json)?))
        }
        _ => Ok(response),
    }
}

fn decode<T: DeserializeOwned>(response: Response) -> Result<T, Error> {
    let Response::Json(bytes) = response else {
        return Err(Error::Runtime("Expected a JSON response".into()));
    };
    Ok(serde_json::from_slice(&bytes)?)
}
