use crate::bun::{Asks, Bun, Interrupt, PlanStep, Response, Rooms};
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
    Config, Connection, Endpoint, Graph, GraphError, Interface, Interfaces, Node, Shape, Values,
    devices::{Driven, News, Watched},
    graph::Step,
    sound::{self, Beat, FILM, Fact, Offline, Recording, Sample, Scout},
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

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Metadata {
    pub name: String,
    pub name_is_default: bool,
    pub config: Config,
    pub choices: IndexMap<String, Config>,
    pub description: String,
    pub tags: Vec<String>,
    pub icon: String,
    pub accent: u32,
    pub delay: Option<String>,
    pub remembers: bool,
    pub connected: bool,
    pub speaker: bool,
    pub drives: bool,
    pub saves: bool,
    pub ahead: Option<String>,
    pub instead: BTreeMap<String, Vec<String>>,
    pub camera: bool,
    pub downloads: Vec<Download>,
    pub view: Vec<String>,
    pub window: Option<String>,
}

#[derive(Clone, Debug, serde::Serialize, Deserialize)]
pub struct Download {
    pub file: PathBuf,
    pub size: u64,
}

impl Metadata {
    pub fn views(&self, key: &str) -> bool {
        self.view.iter().any(|name| name == key)
    }

    fn look(&self, config: &Values) -> Values {
        let keys = self.view.iter();
        let look = keys.filter_map(|key| {
            let value = config.get(key).or_else(|| self.config.get(key));
            Some((key.clone(), value?.clone()))
        });
        look.collect()
    }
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
    pub sound: bool,
    pub nodes: HashSet<String>,
    pub shown: BTreeMap<String, Values>,
}

#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(untagged)]
pub enum Verdict {
    Fault {
        message: String,
        place: Option<(usize, usize)>,
    },
    Sound(bool),
    Unknown,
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
    const ROUNDS: u64 = 8;

    fn resolve(
        &mut self,
        request: &serde_json::Value,
        ask: impl FnOnce() -> Result<T, Error>,
    ) -> Result<T, Error> {
        let key = gemma_shared::json(request);
        if let Some((used, answer)) = self.answers.get_mut(&key) {
            *used = self.round;
            return Ok(answer.clone());
        }
        let answer = ask()?;
        self.answers.insert(key, (self.round, answer.clone()));
        Ok(answer)
    }

    fn next_round(&mut self) {
        self.round += 1;
        let oldest = self.round.saturating_sub(Self::ROUNDS);
        self.answers.retain(|_, (used, _)| *used >= oldest);
    }
}

type Names = BTreeMap<String, String>;

#[derive(Default)]
struct PortCache {
    inputs: Memo<Interface>,
    outputs: Memo<(crate::Ports, Names, Names)>,
}

struct Seen {
    node: Node,
    sources: BTreeMap<String, Endpoint>,
    open: BTreeSet<String>,
    doors: BTreeSet<String>,
    fed: Vec<Option<(Shape, bool)>>,
}

fn feeds<'a>(
    step: &'a Step<'_>,
    interfaces: &'a Interfaces,
) -> impl Iterator<Item = Option<(&'a Shape, bool)>> {
    let sources = step.sources.values();
    sources.map(|from| {
        let spec = interfaces.get(&from.node)?;
        let undecided = spec.undecided.contains(&from.port);
        Some((spec.outputs.get(&from.port)?, undecided))
    })
}

fn undecided(source: &Endpoint, upstream: &Interfaces) -> bool {
    let spec = upstream.get(&source.node);
    spec.is_some_and(|spec| spec.undecided.contains(&source.port))
}

impl Seen {
    fn new(step: &Step<'_>, interfaces: &Interfaces) -> Self {
        let own = |(shape, undecided): (&Shape, bool)| (shape.clone(), undecided);
        Self {
            node: step.node.clone(),
            sources: step.sources.clone(),
            open: step.open.clone(),
            doors: step.doors.clone(),
            fed: feeds(step, interfaces).map(|fed| fed.map(own)).collect(),
        }
    }

    fn holds(&self, step: &Step<'_>, interfaces: &Interfaces) -> bool {
        let fed = self.fed.iter().map(Option::as_ref);
        let fed = fed.map(|fed| fed.map(|(shape, undecided)| (shape, *undecided)));
        self.node == *step.node
            && self.sources == step.sources
            && self.open == step.open
            && self.doors == step.doors
            && feeds(step, interfaces).eq(fed)
    }
}

type Made = Vec<(Arc<Interface>, Arc<PlanStep>)>;

struct Settled {
    feedback: Option<usize>,
    seen: Vec<Seen>,
    made: Made,
}

impl Settled {
    fn holds(&self, steps: &[Step<'_>], feedback: Option<usize>, interfaces: &Interfaces) -> bool {
        self.feedback == feedback
            && self.seen.len() == steps.len()
            && (self.seen.iter().zip(steps)).all(|(seen, step)| seen.holds(step, interfaces))
    }
}

struct Resolved {
    interfaces: Interfaces,
    settled: HashMap<String, Arc<Settled>>,
}

impl Resolved {
    fn strict(self) -> Result<Self, Error> {
        for (node, spec) in &self.interfaces {
            let gone = spec.gone.first().map(|port| {
                GraphError::UnknownOutput(Endpoint {
                    node: node.clone(),
                    port: port.clone(),
                })
            });
            if let Some(error) = spec.misfits.values().next().cloned().or(gone) {
                return Err(error.into());
            }
        }
        Ok(self)
    }
}

pub struct Prepared {
    resolved: Resolved,
    plan: Vec<Arc<PlanStep>>,
    simulation_hz: u32,
}

impl Prepared {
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
        Ok(Self {
            runtime: Bun::new(root, scripts, prelude, ui, timeout, None, parent)
                .map_err(Error::Runtime)?,
            metadata: BTreeMap::new(),
            ports: PortCache::default(),
        })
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
        self.metadata.insert(kind.to_owned(), decode(result)?);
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
        let mut interface = self.resolve_plain(kind, config)?;
        interface.config.extend(self.metadata[kind].look(config));
        Ok(interface)
    }

    fn resolve_plain(&mut self, kind: &str, config: &Values) -> Result<Interface, Error> {
        let mut interface = self.resolve_inputs(kind, kind, config, &[], &Default::default())?;
        let shapes = crate::graph::InputShapes {
            levels: Vec::new(),
            actual: interface.inputs.clone(),
            unsure: Vec::new(),
            single: Vec::new(),
            turns: BTreeMap::new(),
        };
        self.resolve_outputs(kind, kind, &mut interface, &shapes, &[], false)?;
        interface.decide(|_| None);
        Ok(interface)
    }

    fn resolve_inputs(
        &mut self,
        id: &str,
        kind: &str,
        config: &Values,
        names: &[&str],
        groups: &std::collections::BTreeMap<String, crate::InputGroup>,
    ) -> Result<Interface, Error> {
        let payload = json!(["inputs", kind, config, names, groups]);
        self.ports
            .inputs
            .resolve(&payload, || ask(&mut self.runtime, id, kind, &payload))
    }

    fn resolve_outputs(
        &mut self,
        id: &str,
        kind: &str,
        interface: &mut Interface,
        shapes: &crate::graph::InputShapes,
        connected: &[&str],
        feedback: bool,
    ) -> Result<(), Error> {
        let groups = interface.variadic.iter();
        let names: std::collections::BTreeMap<_, _> =
            groups.map(|(k, g)| (k, &g.members)).collect();
        let payload = json!([
            "outputs",
            kind,
            interface.config,
            shapes.actual,
            connected,
            feedback,
            names
        ]);
        (
            interface.outputs,
            interface.labels.outputs,
            interface.words.outputs,
        ) = self
            .ports
            .outputs
            .resolve(&payload, || ask(&mut self.runtime, id, kind, &payload))?;
        Ok(())
    }

    fn resolve_request<T: DeserializeOwned>(
        &mut self,
        id: &str,
        kind: &str,
        payload: serde_json::Value,
    ) -> Result<T, Error> {
        ask(&mut self.runtime, id, kind, &payload)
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
    ) -> Result<(Resolved, Vec<Arc<PlanStep>>), Error> {
        self.ports.inputs.next_round();
        self.ports.outputs.next_round();
        let known = previous.map(|last| &last.interfaces);
        let mut plan = Vec::with_capacity(graph.nodes.len());
        let mut interfaces = Interfaces::new();
        let mut settled = HashMap::new();
        for (index, group) in graph.schedule()?.into_iter().enumerate() {
            let feedback = group.feedback.then_some(index);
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
            let made = self.settle_loosely(group.steps, feedback, &mut interfaces, known)?;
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
                let spec = Arc::make_mut(spec);
                spec.outputs.insert(port.clone(), Shape::NULL);
                spec.gone.insert(port.clone());
            }
        }
        for wire in &graph.connections {
            let ends = [(&wire.from, &wire.lost.from), (&wire.to, &wire.lost.to)];
            for (input, (Endpoint { node, port }, name)) in [false, true].into_iter().zip(ends) {
                let Some(spec) = interfaces.get_mut(node) else {
                    continue;
                };
                if !spec.lost(input, port) {
                    continue;
                }
                let old = known.and_then(|all| all.get(node));
                let old = old.filter(|old| old.told(input, port).is_some());
                let old = old.map(|old| old.name(input, port));
                if let Some(name) = old.or_else(|| name.clone()) {
                    let labels = &mut Arc::make_mut(spec).labels;
                    let labels = match input {
                        true => &mut labels.inputs,
                        false => &mut labels.outputs,
                    };
                    labels.insert(port.clone(), name);
                }
            }
        }
        let resolved = Resolved {
            interfaces,
            settled,
        };
        Ok((resolved, plan))
    }

    fn settle_loosely(
        &mut self,
        mut steps: Vec<Step<'_>>,
        feedback: Option<usize>,
        interfaces: &mut Interfaces,
        known: Option<&Interfaces>,
    ) -> Result<Made, Error> {
        loop {
            let error = match self.settle(&steps, feedback, interfaces, known) {
                Err(Error::Graph(error)) => error,
                Err(error) => self.blame(&steps, feedback, interfaces, error)?,
                done => return done,
            };
            for step in &steps {
                interfaces.remove(&step.node.id);
            }
            let one = error.is_loop();
            if one {
                steps.sort_by_key(|step| self.metadata[&step.node.kind].delay.is_none());
            }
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
        feedback: Option<usize>,
        around: &Interfaces,
        error: Error,
    ) -> Result<GraphError, Error> {
        let Error::Resolve { id, message, .. } = &error else {
            return Err(error);
        };
        let Some(step) = steps.iter().find(|step| step.node.id == *id) else {
            return Err(error);
        };
        let mut works = |ports: &[&String]| {
            let mut step = step.clone();
            for port in ports {
                step.sources.remove(*port);
                step.open.insert((*port).clone());
            }
            let pass = feedback.map_or(Pass::Once, |_| Pass::Infer);
            self.sketch(&step, around, pass).is_ok()
        };
        let ports: Vec<_> = step.sources.keys().collect();
        if ports.is_empty() || !works(&ports) {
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
        Ok(GraphError::Complaint {
            from: step.sources[port].clone(),
            to: Endpoint {
                node: id.clone(),
                port: port.clone(),
            },
            message: message.clone(),
        })
    }

    fn settle(
        &mut self,
        steps: &[Step<'_>],
        feedback: Option<usize>,
        interfaces: &mut Interfaces,
        known: Option<&Interfaces>,
    ) -> Result<Made, Error> {
        let mut made = Vec::with_capacity(steps.len());
        let mut members = Vec::new();
        for step in steps {
            let mut step = step.clone();
            let spec = self.declare_step(&step)?;
            step.sources.retain(|port, _| !spec.unused.contains(port));
            members.push((step, spec));
        }
        if feedback.is_some() {
            let unstable = || {
                GraphError::FeedbackType(members.iter().map(|(s, _)| s.node.id.clone()).collect())
            };
            let indices: BTreeMap<_, _> = members
                .iter()
                .enumerate()
                .map(|(i, (step, _))| (step.node.id.as_str(), i))
                .collect();
            let mut users = vec![vec![]; members.len()];
            for (i, (step, _)) in members.iter().enumerate() {
                for from in step.sources.values() {
                    if let Some(&producer) = indices.get(from.node.as_str()) {
                        users[producer].push(i);
                    }
                }
            }
            let order = self.tick_order(&members, &users)?;
            let mut work: VecDeque<_> = order.iter().copied().collect();
            let mut queued = vec![true; members.len()];
            let mut visits = vec![0; members.len()];
            while let Some(i) = work.pop_front() {
                queued[i] = false;
                visits[i] += 1;
                if visits[i] > members.len() + 16 {
                    return Err(unstable().into());
                }
                let (step, base) = &members[i];
                let (mut spec, inputs) =
                    self.resolve_step(step, base.clone(), interfaces, known, Pass::Infer)?;
                self.collect(step, &mut spec, &inputs, interfaces);
                let mut sources = step.sources.values();
                let complete = sources.all(|from| interfaces.contains_key(&from.node));
                if !complete && spec.undecided.is_empty() {
                    for shape in spec.outputs.values_mut() {
                        if let Some(first) = shape.members().into_iter().next() {
                            *shape = first;
                        }
                    }
                }
                if interfaces.get(&step.node.id).is_some_and(|prev| {
                    prev.outputs == spec.outputs && prev.undecided == spec.undecided
                }) {
                    continue;
                }
                if !crate::graph::finite_feedback(&spec.outputs) {
                    return Err(unstable().into());
                }
                interfaces.insert(step.node.id.clone(), Arc::new(spec));
                for &user in &users[i] {
                    if !std::mem::replace(&mut queued[user], true) {
                        work.push_back(user);
                    }
                }
            }

            let mut rank = vec![0; members.len()];
            for (position, i) in order.into_iter().enumerate() {
                rank[i] = position;
            }
            members.sort_by_key(|(step, _)| rank[indices[step.node.id.as_str()]]);
        }

        for (step, base) in members {
            let (mut spec, inputs) = self.resolve_step(
                &step,
                base,
                interfaces,
                known,
                if feedback.is_some() {
                    Pass::Feedback
                } else {
                    Pass::Once
                },
            )?;
            let json = json!({
                "actual": inputs.actual,
                "id": step.node.id,
                "kind": step.node.kind,
                "sources": step.sources,
                "doors": step.doors,
                "feedback": feedback,
                "unsure": inputs.unsure,
                "single": inputs.single,
                "turns": inputs.turns,
                "spread": inputs.levels.iter().map(|level| &level.ports).collect::<Vec<_>>(),
                "interface": spec,
            });
            let look = self.metadata[&step.node.kind].look(&step.node.config);
            let planned = Arc::new(PlanStep {
                id: step.node.id.clone(),
                kind: step.node.kind.clone(),
                json: gemma_shared::json(&json).into(),
                look: serde_json::to_vec(&look)?,
            });
            self.finish(&step, &mut spec, &inputs, interfaces);
            if feedback.is_some() && interfaces[&step.node.id].outputs != spec.outputs {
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
        &self,
        step: &Step<'_>,
        spec: &mut Interface,
        inputs: &crate::graph::InputShapes,
        upstream: &Interfaces,
    ) {
        for (port, error) in &step.misfits {
            if matches!(error, GraphError::UnknownInput(_)) {
                spec.inputs.insert(port.clone(), Shape::Any);
            }
            spec.misfits.insert(port.clone(), error.clone());
        }
        self.collect(step, spec, inputs, upstream);
        let look = self.metadata[&step.node.kind].look(&step.node.config);
        spec.config.extend(look);
    }

    fn collect(
        &self,
        step: &Step<'_>,
        spec: &mut Interface,
        inputs: &crate::graph::InputShapes,
        upstream: &Interfaces,
    ) {
        if !self.metadata[&step.node.kind].connected {
            spec.collect(&inputs.levels);
        }
        spec.decide(|port| Some(undecided(step.sources.get(port)?, upstream)));
    }

    fn tick_order(
        &self,
        members: &[(Step<'_>, Interface)],
        users: &[Vec<usize>],
    ) -> Result<Vec<usize>, GraphError> {
        let mut dependencies = vec![0; members.len()];
        let mut current = Vec::with_capacity(members.len());
        for ((step, spec), edges) in members.iter().zip(users) {
            let delayed = self.metadata[&step.node.kind]
                .delay
                .as_ref()
                .is_some_and(|port| {
                    !step.sources.contains_key(port)
                        && spec
                            .locals
                            .get(port)
                            .and_then(serde_json::Value::as_f64)
                            .is_some_and(|ms| ms > 0.)
                });
            let edges = if delayed { &[][..] } else { edges.as_slice() };
            for &dest in edges {
                dependencies[dest] += 1;
            }
            current.push(edges);
        }
        let mut order: Vec<_> = (0..members.len())
            .filter(|&i| dependencies[i] == 0)
            .collect();
        let mut next = 0;
        while next < order.len() {
            for &dest in current[order[next]] {
                dependencies[dest] -= 1;
                if dependencies[dest] == 0 {
                    order.push(dest);
                }
            }
            next += 1;
        }
        let stuck = |feeds: &dyn Fn(usize) -> bool| {
            (0..members.len()).find(|&i| dependencies[i] > 0 && feeds(i))
        };
        let mut path = vec![];
        let mut last = stuck(&|_| true);
        while let Some(i) = last {
            if let Some(start) = path.iter().position(|&seen| seen == i) {
                let cycle = path[start..].iter().rev();
                let ids = cycle.map(|&i: &usize| members[i].0.node.id.clone());
                return Err(GraphError::InstantFeedback(ids.collect()));
            }
            path.push(i);
            last = stuck(&|source| current[source].contains(&i));
        }
        Ok(order)
    }

    fn declare_step(&mut self, step: &Step<'_>) -> Result<Interface, Error> {
        let node = step.node;
        let wired = |name: &str| step.sources.contains_key(name) || step.open.contains(name);
        let cables = step.sources.keys().chain(&step.open);
        let pins = node.pinned_inputs.iter().filter(|name| !wired(name));
        let names: Vec<_> = cables.chain(pins).map(String::as_str).collect();
        let mut interface = self.resolve_inputs(
            &node.id,
            &node.kind,
            &node.config,
            &names,
            &node.input_groups,
        )?;
        let lost = |port: &&String| !interface.inputs.contains_key(*port);
        if let Some(port) = step.open.iter().find(lost) {
            return Err(GraphError::UnknownInput(Endpoint {
                node: node.id.clone(),
                port: port.clone(),
            })
            .into());
        }
        if !node.pinned_inputs.is_empty() {
            let mut pins = node.pinned_inputs.clone();
            for group in interface.variadic.values_mut().filter(|g| !g.stays) {
                group.pinned = group
                    .members
                    .iter()
                    .filter_map(|name| pins.take(name))
                    .collect();
            }
        }
        Ok(interface)
    }

    fn resolve_step(
        &mut self,
        step: &Step<'_>,
        mut interface: Interface,
        upstream: &Interfaces,
        previous: Option<&Interfaces>,
        pass: Pass,
    ) -> Result<(Interface, crate::graph::InputShapes), Error> {
        let node = step.node;
        let mut shapes = step.input_shapes(&interface, upstream, matches!(pass, Pass::Infer))?;
        if self.metadata[&node.kind].remembers {
            let last = previous.and_then(|all| all.get(&node.id));
            for (port, shape) in &mut shapes.actual {
                if !interface.inputs[port].is_open() || interface.locals.contains_key(port) {
                    continue;
                }
                let nothing = matches!(pass, Pass::Once) || !step.sources.contains_key(port);
                if nothing
                    && *shape == crate::Shape::NULL
                    && let Some(known) = last.and_then(|spec| spec.kept.get(port))
                {
                    shape.clone_from(known);
                }
                if *shape != crate::Shape::NULL {
                    interface.kept.insert(port.clone(), shape.clone());
                }
            }
        }
        let connected = step
            .sources
            .iter()
            .filter(|(_, source)| {
                !matches!(pass, Pass::Infer) || upstream.contains_key(&source.node)
            })
            .map(|(port, _)| port.as_str())
            .collect::<Vec<_>>();
        let (id, kind, again) = (&node.id, &node.kind, !matches!(pass, Pass::Once));
        let asked = self.resolve_outputs(id, kind, &mut interface, &shapes, &connected, again);
        if let Err(refused) = asked {
            let sources = step.sources.iter();
            let open: Vec<_> = sources
                .filter(|(_, from)| undecided(from, upstream))
                .collect();
            if open.is_empty() {
                return Err(refused);
            }
            for (port, _) in open {
                let own = interface.inputs[port].unknown();
                if let Some(kept) = interface.kept.get_mut(port) {
                    kept.clone_from(&own);
                }
                shapes.actual[port] = own;
            }
            self.resolve_outputs(id, kind, &mut interface, &shapes, &connected, again)?;
        }
        Ok((interface, shapes))
    }

    fn sketch(
        &mut self,
        step: &Step<'_>,
        around: &Interfaces,
        pass: Pass,
    ) -> Result<Interface, Error> {
        let spec = self.declare_step(step)?;
        let (mut spec, inputs) = self.resolve_step(step, spec, around, Some(around), pass)?;
        self.finish(step, &mut spec, &inputs, around);
        Ok(spec)
    }

    pub fn check(&mut self, graph: &Graph) -> Result<Interfaces, Error> {
        let (resolved, _) = self.resolve_graph(graph, None)?;
        Ok(resolved.strict()?.interfaces)
    }

    pub fn compile(&mut self, graph: &Graph) -> Result<CompiledGraph<'_>, Error> {
        let (resolved, plan) = self.resolve_graph(graph, None)?;
        self.compiled(graph, resolved.strict()?, plan)
    }

    pub fn compile_loosely(&mut self, graph: &Graph) -> Result<CompiledGraph<'_>, Error> {
        let (resolved, plan) = self.resolve_graph(graph, None)?;
        self.compiled(graph, resolved, plan)
    }

    fn compiled(
        &mut self,
        graph: &Graph,
        resolved: Resolved,
        plan: Vec<Arc<PlanStep>>,
    ) -> Result<CompiledGraph<'_>, Error> {
        self.install("compile", plan, graph.simulation_hz)?;
        Ok(CompiledGraph {
            engine: self,
            interfaces: resolved.interfaces,
            simulation_hz: graph.simulation_hz,
            film: None,
            recordings: vec![],
            warned: IndexSet::new(),
        })
    }

    pub fn recorded(&mut self, graph: &Graph) -> Result<(Interfaces, Vec<u8>), Error> {
        let (resolved, plan) = self.resolve_graph(graph, None)?;
        let plan = crate::bun::recorded(plan, graph.simulation_hz);
        Ok((resolved.interfaces, plan))
    }

    pub fn live(mut self, graph: &Graph) -> Result<LiveGraph, Error> {
        let (resolved, plan) = self.resolve_graph(graph, None)?;
        let resolved = resolved.strict()?;
        self.install("live", plan, graph.simulation_hz)?;
        Ok(LiveGraph {
            engine: self,
            resolved,
            results: BTreeMap::new(),
            errors: BTreeMap::new(),
            idle_requests: None,
            simulation_hz: graph.simulation_hz,
            shows_clock: Arc::default(),
            asks: Arc::default(),
            beats: vec![],
            driven: vec![],
            ears: Ears::default(),
            film: None,
            performing: false,
            scout: None,
            watched: None,
            sent: vec![],
            taken: vec![],
        })
    }

    fn install(
        &mut self,
        operation: &'static str,
        plan: Vec<Arc<PlanStep>>,
        hz: u32,
    ) -> Result<(), Error> {
        let installed = self.runtime.install(operation, plan, hz);
        installed.map_err(Error::Runtime)
    }

    fn request(&mut self, payload: serde_json::Value) -> Result<Response, String> {
        self.runtime.request(&payload)
    }
}

pub struct LiveGraph {
    engine: Engine,
    resolved: Resolved,
    results: BTreeMap<String, Values>,
    errors: BTreeMap<String, String>,
    idle_requests: Option<Vec<String>>,
    simulation_hz: u32,
    shows_clock: Arc<AtomicBool>,
    asks: Arc<Mutex<Asks>>,
    beats: Vec<Beat>,
    driven: Vec<Driven>,
    ears: Ears,
    performing: bool,
    film: Option<Offline>,
    scout: Option<Scout>,
    watched: Option<Watched>,
    sent: Vec<String>,
    taken: Vec<TakenFile>,
}

pub type TakenFile = (String, String, String);

pub type Rehearsal = (Interfaces, BTreeMap<String, serde_json::Value>);

const REHEARSAL: Duration = Duration::from_millis(100);
const GLANCE: Duration = Duration::from_millis(20);
const BLINK: Duration = Duration::from_millis(1);

type Ears = (u32, Vec<(sound::Id, Vec<Sample>)>);

fn packed(ears: Ears) -> (serde_json::Value, Vec<Vec<u8>>) {
    let (rate, ears) = ears;
    let (ids, blocks): (Vec<_>, Vec<_>) = ears.into_iter().unzip();
    let bytes = |block: &Vec<Sample>| {
        let samples = block.as_flattened().iter();
        samples.flat_map(|sample| sample.to_ne_bytes()).collect()
    };
    (json!([rate, ids]), blocks.iter().map(bytes).collect())
}

#[derive(serde::Deserialize)]
struct Advance {
    #[serde(flatten)]
    progress: Progress,
    beats: Vec<Beat>,
    driven: Vec<Driven>,
    wants: Vec<(PathBuf, bool)>,
    watched: Option<Watched>,
    #[serde(default)]
    sent: Vec<String>,
    #[serde(default)]
    taken: Vec<TakenFile>,
}

#[derive(serde::Deserialize)]
struct Ran {
    values: Option<BTreeMap<String, Values>>,
    beats: Vec<Beat>,
    wants: Vec<(PathBuf, bool)>,
    warned: Vec<(String, String)>,
}

#[derive(Clone, Copy, Debug, Default, serde::Deserialize)]
pub struct Progress {
    pub reached: bool,
    pub time: f64,
    pub tick: Option<u64>,
    pub next: Option<f64>,
    pub steps: usize,
    pub queued: usize,
    #[serde(default)]
    pub listening: bool,
    #[serde(default)]
    pub io_changed: bool,
    #[serde(default)]
    pub running: usize,
    pub look: Option<f64>,
    #[serde(skip)]
    pub restarted: bool,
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
            .into_iter()
            .map(|(id, display)| Ok((id, serde_json::from_str(display.get())?)))
            .collect::<Result<_, serde_json::Error>>()?;
        Ok(Self {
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

    pub fn move_to(&mut self, from: &Path, to: &Path) -> Result<(), Error> {
        let runtime = &mut self.engine.runtime;
        runtime.move_to(from, to).map_err(Error::Runtime)
    }

    pub fn install_ui(&mut self, source: &str) -> Result<(), Error> {
        let runtime = &mut self.engine.runtime;
        runtime.install_ui(source).map_err(Error::Runtime)
    }

    pub fn port_cap(&mut self) -> Result<serde_json::Value, Error> {
        let cap = self.engine.request(json!(["portCap"]));
        decode(cap.map_err(Error::Runtime)?)
    }

    pub fn ui_action(
        &mut self,
        id: &str,
        name: &str,
        event: &serde_json::Value,
    ) -> Result<Values, Error> {
        let value = self
            .engine
            .request(json!(["uiAction", id, name, event]))
            .map_err(Error::Execution)?;
        decode(value)
    }

    pub fn let_go(&mut self) {
        let _ = self.engine.request(json!(["letGo"]));
    }

    pub fn settings_for(&mut self, id: &str, value: &serde_json::Value) -> Result<Values, Error> {
        let asked = json!(["settingsFor", id, value]);
        decode(self.engine.request(asked).map_err(Error::Execution)?)
    }

    pub fn recover_ports(&mut self) -> Result<Interface, Error> {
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
        let found = self.engine.request(json!(["picture", ids]));
        match found.map_err(Error::Execution)? {
            Response::Json(json) if json == b"\"late\"" => Ok(Poll::Pending),
            found => taken(found).map(Poll::Ready),
        }
    }

    pub fn photo(&mut self, from: &Endpoint) -> Result<Option<Picture>, Error> {
        let found = self.engine.request(json!(["photo", from.node, from.port]));
        taken(found.map_err(Error::Execution)?)
    }

    pub fn feeds(&mut self, from: &Endpoint) -> Result<Feeds, Error> {
        let found = self.engine.request(json!(["feeds", from.node, from.port]));
        decode(found.map_err(Error::Execution)?)
    }

    pub fn check(&mut self, node: &str, key: &str, text: &str) -> Result<Poll<Verdict>, Error> {
        let found = self.engine.request(json!(["check", node, key, text]));
        match found.map_err(Error::Execution)? {
            Response::Json(json) if json == b"\"late\"" => Ok(Poll::Pending),
            found => decode(found).map(Poll::Ready),
        }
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

    pub fn template(&mut self, kind: &str) -> Result<(Interface, serde_json::Value), Error> {
        let defaults = Values::new();
        let mut interface = self.engine.resolve_plain(kind, &defaults)?;
        let step = json!({
            "id": kind, "kind": kind, "sources": {},
            "actual": interface.inputs, "interface": interface,
        });
        let request = json!(["preview", [step]]);
        let mut displays: BTreeMap<String, _> = self.engine.resolve_request(kind, kind, request)?;
        let display = displays.remove(kind).unwrap_or_default();
        let look = self.engine.metadata[kind].look(&defaults);
        interface.config.extend(look);
        Ok((interface, display))
    }

    pub fn rehearse(&mut self, graph: &Graph) -> Result<Rehearsal, Error> {
        let (resolved, plan) = self.engine.resolve_graph(graph, None)?;
        let steps = plan.iter().map(|step| {
            let mut bytes = vec![];
            step.write(true, &mut bytes);
            serde_json::from_slice(&bytes)
        });
        let steps: Vec<serde_json::Value> = steps.collect::<Result<_, _>>()?;
        let displays = self.engine.request(json!(["preview", steps]));
        let displays = decode(displays.map_err(Error::Execution)?)?;
        Ok((resolved.interfaces, displays))
    }

    pub fn misfits(&mut self, kind: &str, config: &Values) -> Result<Vec<String>, Error> {
        let result = self.engine.request(json!(["misfits", kind, config]));
        decode(result.map_err(Error::Execution)?)
    }

    pub fn validation(&self, overlay: Option<(&Path, &str)>) -> Result<Self, Error> {
        Engine {
            runtime: self
                .engine
                .runtime
                .validation(overlay)
                .map_err(Error::Runtime)?,
            metadata: BTreeMap::new(),
            ports: PortCache::default(),
        }
        .live(&Graph::default())
    }

    pub fn core(&self) -> &str {
        &self.engine.runtime.core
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
        loop {
            match self
                .engine
                .sketch(&step, &self.resolved.interfaces, Pass::Once)
            {
                Err(Error::Graph(error)) if step.loosen(&error) => {}
                done => return done,
            }
        }
    }

    pub fn update(&mut self, graph: &Graph) -> Result<(), Error> {
        let prepared = self.prepare(graph)?;
        self.install(prepared)
    }

    pub fn prepare(&mut self, graph: &Graph) -> Result<Prepared, Error> {
        let (resolved, plan) = self.engine.resolve_graph(graph, Some(&self.resolved))?;
        Ok(Prepared {
            resolved,
            plan,
            simulation_hz: graph.simulation_hz,
        })
    }

    pub fn install(&mut self, prepared: Prepared) -> Result<(), Error> {
        let Prepared {
            resolved,
            plan,
            simulation_hz,
        } = prepared;
        self.engine.install("live", plan, simulation_hz)?;
        if self.simulation_hz != simulation_hz {
            self.results.clear();
            self.errors.clear();
            self.simulation_hz = simulation_hz;
        }
        self.resolved = resolved;
        self.idle_requests = None;
        Ok(())
    }

    pub fn look(&mut self, node: &Node, values: &Values) -> Result<bool, Error> {
        let meta = &self.engine.metadata[&node.kind];
        if values.is_empty() || !values.keys().all(|key| meta.views(key)) {
            return Ok(false);
        }
        let mut look = meta.look(&node.config);
        look.extend(values.clone());
        let told = self.engine.runtime.look(&node.id, &json!(look));
        told.map_err(|message| Error::Resolve {
            id: node.id.clone(),
            kind: node.kind.clone(),
            message,
        })?;
        if let Some(spec) = self.resolved.interfaces.get_mut(&node.id) {
            Arc::make_mut(spec).config.extend(look);
        }
        Ok(true)
    }

    pub fn simulation_hz(&self) -> u32 {
        self.simulation_hz
    }

    pub fn shows_clock(&self) -> bool {
        self.shows_clock.load(Ordering::Relaxed)
    }

    pub fn step(&mut self) -> Result<Progress, Error> {
        self.advance_inner(None, 1, json!({}))
    }

    pub fn advance_to(&mut self, target: Duration, limit: usize) -> Result<Progress, Error> {
        self.advance_inner(Some(target), limit, json!({}))
    }

    pub fn sleep_to(&mut self, target: Duration) -> Result<Progress, Error> {
        self.advance_inner(Some(target), 1, json!({"skip": true}))
    }

    pub fn leap_to(&mut self, target: Duration) -> Result<Progress, Error> {
        self.advance_inner(Some(target), 1, json!({"leap": true}))
    }

    pub fn play_to(&mut self, target: Duration, slice: Duration) -> Result<Progress, Error> {
        self.play_from(None, target, slice, None)
    }

    fn play_from(
        &mut self,
        began: Option<Duration>,
        target: Duration,
        slice: Duration,
        busy: Option<&str>,
    ) -> Result<Progress, Error> {
        self.idle_requests = None;
        self.learn()?;
        let ms = |time: Duration| time.as_secs_f64() * 1000.;
        let pace = (ms(slice), began.map(ms), busy);
        let mut request = json!(["play", target.as_secs_f64(), pace, self.shows_clock()]);
        let (about, blocks) = packed(std::mem::take(&mut self.ears));
        if !blocks.is_empty()
            && let Some(request) = request.as_array_mut()
        {
            request.push(about);
        }
        let runtime = &mut self.engine.runtime;
        let result = runtime.request_with(&request, &blocks);
        self.progress(result.map_err(Error::Execution)?)
    }

    pub fn rehearse_to(
        &mut self,
        target: Duration,
        began: Duration,
        busy: Option<&str>,
    ) -> Result<Progress, Error> {
        let film = self
            .film
            .get_or_insert_with(|| Offline::new(FILM, self.simulation_hz));
        for beat in self.beats.drain(..) {
            self.ears = (FILM, film.listen(&beat));
            film.sound.clear();
        }
        let mut progress = self.play_from(Some(began), target, REHEARSAL, busy)?;
        while progress.running > 0 {
            if self.settle(GLANCE)? {
                std::thread::sleep(BLINK);
            }
            let now = self.advance_to(Duration::from_secs_f64(progress.time), 1)?;
            progress = Progress {
                reached: progress.reached,
                steps: progress.steps,
                restarted: progress.restarted | now.restarted,
                ..now
            };
        }
        Ok(progress)
    }

    pub fn beats(&mut self) -> Vec<Beat> {
        std::mem::take(&mut self.beats)
    }

    pub fn hear(&mut self, rate: u32, ears: Vec<(sound::Id, Vec<Sample>)>) {
        self.ears = (rate, ears);
    }

    pub fn driven(&mut self) -> Vec<Driven> {
        std::mem::take(&mut self.driven)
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

    pub fn perform(&mut self, performing: bool) -> Result<bool, Error> {
        if self.performing == performing {
            return Ok(false);
        }
        let result = self.engine.request(json!(["perform", performing]));
        self.performing = performing;
        decode(result.map_err(Error::Execution)?)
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

    fn learn(&mut self) -> Result<(), Error> {
        let news = self.scout.as_ref().map_or_else(Vec::new, Scout::news);
        if !news.is_empty() {
            let learned = self.engine.request(json!(["learn", news]));
            learned.map_err(Error::Execution)?;
        }
        Ok(())
    }

    fn progress(&mut self, result: Response) -> Result<Progress, Error> {
        let Advance {
            progress,
            beats,
            driven,
            wants,
            watched,
            sent,
            taken,
        } = decode(result)?;
        self.beats.extend(beats);
        self.driven.extend(driven);
        self.sent.extend(sent);
        self.taken.extend(taken);
        if !wants.is_empty() {
            self.scout.get_or_insert_default().look(wants);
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
        self.learn()?;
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
            .request(json!(["reset"]))
            .map_err(Error::Execution)?;
        self.performing &= !std::mem::take(&mut self.engine.runtime.restarted);
        self.idle_requests = None;
        self.film = None;
        self.results.clear();
        self.errors.clear();
        Ok(())
    }

    pub fn pick(&mut self, items: Vec<usize>) {
        self.engine.runtime.picks = items;
    }

    pub fn show_in(&mut self, rooms: Rooms) {
        self.engine.runtime.rooms = rooms;
    }

    pub fn leave(&mut self, later: impl IntoIterator<Item = String>) {
        self.engine.runtime.later = later.into_iter().collect();
    }

    pub fn prepare_preview(
        &mut self,
        ids: &[String],
        inspect: Option<&Connection>,
        layout: bool,
        playhead: Option<Duration>,
    ) -> impl FnOnce(&mut crate::Presenter) -> Result<DisplayFrame, Error> + Send + use<> {
        let draw = self.draw_frame(ids, inspect, layout, playhead, true);
        move |presenter| draw(presenter)?.try_into()
    }

    pub fn prepare_frame(
        &mut self,
        ids: &[String],
        inspect: Option<&Connection>,
        layout: bool,
        playhead: Option<Duration>,
    ) -> impl FnOnce(&mut crate::Presenter) -> Result<crate::PreviewFrame, Error> + Send + use<>
    {
        self.draw_frame(ids, inspect, layout, playhead, false)
    }

    fn draw_frame(
        &mut self,
        ids: &[String],
        inspect: Option<&Connection>,
        layout: bool,
        playhead: Option<Duration>,
        whole: bool,
    ) -> impl FnOnce(&mut crate::Presenter) -> Result<crate::PreviewFrame, Error> + Send + use<>
    {
        let asks = std::mem::take(&mut *self.asks.lock().unwrap());
        let snapshot = self
            .engine
            .runtime
            .snapshot(ids, inspect, layout, playhead, whole, asks);
        let (shows_clock, asks) = (self.shows_clock.clone(), self.asks.clone());
        move |presenter| {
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
    ) -> impl FnOnce(&str) -> Result<(DisplayFrame, DisplayFrame), Error> + Send + use<> {
        let runtime = &mut self.engine.runtime;
        let snapshot = runtime.snapshot(ids, None, true, None, true, Vec::new());
        move |source| {
            let (old, new) = snapshot
                .and_then(|frame| frame.compare_ui(source))
                .map_err(Error::Execution)?;
            Ok((old.try_into()?, new.try_into()?))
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

pub type Taken = Result<Vec<u8>, String>;

pub struct CompiledGraph<'a> {
    engine: &'a mut Engine,
    interfaces: Interfaces,
    simulation_hz: u32,
    film: Option<Offline>,
    recordings: Vec<Arc<Recording>>,
    warned: IndexSet<(String, String)>,
}

impl Drop for CompiledGraph<'_> {
    fn drop(&mut self) {
        let _ = self.engine.request(json!(["clearBuffers"]));
    }
}

impl CompiledGraph<'_> {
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

    pub fn export_only(
        &mut self,
        from: &Endpoint,
        sound: bool,
        shown: &BTreeMap<String, Values>,
    ) -> Result<(), Error> {
        let order = json!(["export", from, sound, shown]);
        let told = self.engine.request(order);
        told.map(drop).map_err(Error::Execution)
    }

    pub fn recordings(&mut self) -> Result<Vec<(String, Taken)>, Error> {
        self.run_at(Duration::ZERO)?;
        let found = self.engine.request(json!(["recordings"]));
        let found: Vec<(String, Option<String>)> = decode(found.map_err(Error::Execution)?)?;
        let mut made = vec![];
        for (id, moves) in found {
            let taken = match moves {
                Some(moves) => Err(moves),
                None => match self.engine.request(json!(["recording", id])) {
                    Ok(Response::Buffer { bytes, .. }) => Ok(bytes),
                    Ok(_) => return Err(Error::Runtime("Expected a recording".into())),
                    Err(error) => return Err(Error::Execution(error)),
                },
            };
            made.push((id, taken));
        }
        Ok(made)
    }

    pub fn run(&mut self) -> Result<BTreeMap<String, Values>, Error> {
        self.sample(None)
    }

    pub fn run_at(&mut self, time: Duration) -> Result<BTreeMap<String, Values>, Error> {
        self.sample(Some(time))
    }

    fn sample(&mut self, time: Option<Duration>) -> Result<BTreeMap<String, Values>, Error> {
        let request = json!(["run", time.map(|t| t.as_secs_f64())]);
        loop {
            let result = self.engine.request(request.clone());
            let Ran {
                values,
                beats,
                wants,
                warned,
            } = decode(result.map_err(Error::Execution)?)?;
            self.warned.extend(warned);
            for beat in beats {
                let film = self
                    .film
                    .get_or_insert_with(|| Offline::new(FILM, self.simulation_hz));
                let (about, blocks) = packed((FILM, film.listen(&beat)));
                if !blocks.is_empty() {
                    let request = json!(["hear", about[0], about[1]]);
                    let heard = self.engine.runtime.request_with(&request, &blocks);
                    heard.map_err(Error::Execution)?;
                }
            }
            if let Some(values) = values {
                return Ok(values);
            }
            if !wants.is_empty() {
                let mut news = vec![];
                for (file, _) in &wants {
                    let opened = Recording::open(file);
                    news.push(Fact::new(file, 0, &opened));
                    self.recordings.extend(opened);
                }
                let learned = self.engine.request(json!(["learn", news]));
                learned.map_err(Error::Execution)?;
            }
        }
    }

    pub fn warned(&mut self) -> IndexSet<(String, String)> {
        std::mem::take(&mut self.warned)
    }

    pub fn sound(&mut self) -> Vec<Sample> {
        let film = self.film.as_mut();
        film.map_or_else(Vec::new, |film| std::mem::take(&mut film.sound))
    }

    pub fn sound_until(&mut self, end: Duration) -> Result<Vec<Sample>, Error> {
        if self.film.is_some() {
            self.run_at(end)?;
        }
        if let Some(film) = &mut self.film {
            film.run((end.as_secs_f64() * f64::from(FILM)) as u64);
        }
        Ok(self.sound())
    }
}

fn ask<T: DeserializeOwned>(
    runtime: &mut Bun,
    id: &str,
    kind: &str,
    payload: &serde_json::Value,
) -> Result<T, Error> {
    let result = runtime.request(payload).map_err(|message| Error::Resolve {
        id: id.into(),
        kind: kind.into(),
        message,
    })?;
    decode(result)
}

fn decode<T: DeserializeOwned>(response: Response) -> Result<T, Error> {
    let Response::Json(bytes) = response else {
        return Err(Error::Runtime("Expected a JSON response".into()));
    };
    Ok(serde_json::from_slice(&bytes)?)
}
