use crate::bun::{Bun, Interrupt, PlanStep, Response};
use crate::scripts::{Scripts, embedded_prelude, embedded_ui};
use crate::signatures::NodeSignature;
use std::path::{Path, PathBuf};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    task::Poll,
    time::{Duration, Instant},
};

use indexmap::{IndexMap, IndexSet};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::json;
use thiserror::Error;

use crate::{
    Config, Connection, Endpoint, FrameRate, Graph, GraphError, Interface, Interfaces, Node, Ports,
    Routes, Shape, Share, Values,
    devices::{News, Said, Watched},
    graph::{Group, InputShapes, Step},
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

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Access {
    Network,
    Camera,
    Microphone,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Metadata {
    #[serde(default)]
    pub args: Ports,
    #[serde(default)]
    pub compiles_wgsl: bool,
    pub name: String,
    pub name_is_default: bool,
    pub inherits_meta: bool,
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
    pub access: Option<Access>,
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

pub enum Inspection {
    Text(String),
    Image([u32; 2], Picture),
}

pub struct Inspector {
    key: u64,
    question: Option<serde_json::Value>,
    pixels: Vec<u8>,
}

impl Inspector {
    pub fn new(question: serde_json::Value) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self {
            key: NEXT.fetch_add(1, Ordering::Relaxed),
            question: Some(question),
            pixels: vec![],
        }
    }

    pub fn poll(&mut self, live: &mut LiveGraph) -> Result<Poll<Inspection>, Error> {
        let order = json!(["inspect", self.key, self.question.take()]);
        match live.engine.request(order).map_err(Error::Execution)? {
            Response::Blocks { json, mut blocks } => {
                let (w, h, width, height): (u32, u32, u32, u32) = serde_json::from_slice(&json)?;
                let part = blocks
                    .pop()
                    .ok_or_else(|| Error::Runtime("Missing pixels".into()))?;
                let size = width as usize * height as usize * 4;
                let pixels = if part.len() == size {
                    part
                } else {
                    if self.pixels.is_empty() {
                        self.pixels.reserve_exact(size);
                    }
                    self.pixels.extend_from_slice(&part);
                    if self.pixels.len() < size {
                        return Ok(Poll::Pending);
                    }
                    std::mem::take(&mut self.pixels)
                };
                Ok(Poll::Ready(Inspection::Image(
                    [w, h],
                    Picture {
                        width,
                        height,
                        pixels,
                    },
                )))
            }
            answer => Ok(match decode::<Option<String>>(answer)? {
                Some(text) => Poll::Ready(Inspection::Text(text)),
                None => Poll::Pending,
            }),
        }
    }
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

struct Wiring {
    nodes: Vec<Arc<crate::graph::Member>>,
    connections: crate::SharedList<Connection>,
    groups: crate::SharedList<crate::NodeGroup>,
    routes: Routes,
}

impl Wiring {
    fn matches(&self, graph: &Graph) -> bool {
        self.connections == graph.connections
            && self.groups == graph.groups
            && self.nodes.len() == graph.nodes.len()
            && self.nodes.iter().zip(&graph.nodes).all(|(before, node)| {
                Arc::ptr_eq(before, &node.member)
                    || before.id == node.id
                        && before.slots == node.slots
                        && before.racks == node.racks
            })
    }

    fn new(graph: &Graph) -> Result<Self, GraphError> {
        Ok(Self {
            nodes: graph.nodes.iter().map(|node| node.member.clone()).collect(),
            connections: graph.connections.clone(),
            groups: graph.groups.clone(),
            routes: graph.routes()?,
        })
    }
}

#[derive(Default)]
struct Solved {
    groups: BTreeMap<String, Arc<SolvedGroup>>,
    interfaces: Interfaces,
}

struct SolvedGroup {
    group: Group,
    plan: Vec<Arc<PlanStep>>,
}

impl Solved {
    fn same(&self, group: &Group) -> Option<&Arc<SolvedGroup>> {
        let key = &group.steps.first()?.node.id;
        self.groups.get(key).filter(|old| old.group == *group)
    }

    fn reusable(&self, group: &Group, now: &Interfaces) -> bool {
        let mut members = HashSet::new();
        if group.feedback {
            members.extend(group.steps.iter().map(|step| &step.node.id));
        }
        let mut sources = group
            .steps
            .iter()
            .flat_map(|step| step.sources.values().chain(&step.broadcast));
        sources.all(|end| {
            if members.contains(&end.node) {
                return true;
            }
            let (Some(before), Some(after)) = (self.interfaces.get(&end.node), now.get(&end.node))
            else {
                return false;
            };
            Arc::ptr_eq(before, after)
                || before.outputs.get(&end.port) == after.outputs.get(&end.port)
                    && before.written.get(&end.port) == after.written.get(&end.port)
        })
    }
}

struct Resolved {
    solved: Solved,
    wiring: Arc<Wiring>,
    interfaces: Interfaces,
    stale: bool,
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

struct Registered {
    metadata: Metadata,
    signature: Arc<NodeSignature>,
}

pub struct Engine {
    runtime: Bun,
    nodes: BTreeMap<String, Registered>,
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
            nodes: BTreeMap::new(),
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
        self.register_signed_at(kind, source, origin, None)
    }

    pub fn register_signed_at(
        &mut self,
        kind: &str,
        source: &str,
        origin: Option<&Path>,
        signature: Option<&NodeSignature>,
    ) -> Result<(), Error> {
        if kind.trim().is_empty() || self.nodes.contains_key(kind) {
            return Err(Error::InvalidKind(kind.to_owned()));
        }
        let invalid = |message| Error::Definition {
            kind: kind.to_owned(),
            message,
        };
        #[cfg(not(target_family = "wasm"))]
        let signature = match signature {
            Some(signature) => Some(signature),
            None => {
                let forwarded = crate::signatures::forwarded(source);
                forwarded
                    .as_deref()
                    .or(origin)
                    .map(|path| crate::signatures::lookup(path, Some(source)))
                    .transpose()
                    .map_err(invalid)?
                    .flatten()
            }
        };
        let signature =
            signature.ok_or_else(|| invalid("Could not read the node types.".into()))?;
        let result = self
            .request(json!(["register", kind, source, origin, signature]))
            .map_err(invalid)?;
        self.nodes.insert(
            kind.to_owned(),
            Registered {
                metadata: decode(result)?,
                signature: Arc::new(signature.clone()),
            },
        );
        Ok(())
    }

    pub fn config(&self, kind: &str) -> Option<&Config> {
        self.metadata(kind).map(|m| &m.config)
    }

    pub fn metadata(&self, kind: &str) -> Option<&Metadata> {
        self.nodes.get(kind).map(|node| &node.metadata)
    }

    pub fn name(&self, kind: &str) -> Option<&str> {
        self.metadata(kind).map(|m| m.name.as_str())
    }

    pub fn settled(&self, mut graph: Graph) -> Graph {
        for node in &graph.nodes {
            let Some(kind) = self.metadata(&node.kind) else {
                continue;
            };
            for (key, spared) in &kind.instead {
                let held = node.saved(key).or_else(|| kind.config.get(key));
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
        let args = self.metadata(kind).map(|info| &info.args);
        let (overrides, values): (Values, Values) = config
            .clone()
            .into_iter()
            .partition(|(name, _)| args.is_some_and(|args| args.contains_key(name)));
        let node = Node {
            args: overrides.into(),
            config: values.into(),
            ..Node::new(kind, kind)
        };
        self.describe(Step::new(&node), &Interfaces::new())
    }

    fn describe(&mut self, mut step: Step, around: &Interfaces) -> Result<Interface, Error> {
        let mut interfaces = Interfaces::new();
        self.declarations(&[&step], false, &mut interfaces)?;
        let mut spec = Arc::unwrap_or_clone(interfaces.remove(&step.node.id).unwrap());
        let inputs = step.checked(&spec, around)?;
        step.infer(&mut spec, &inputs, around);
        Ok(spec)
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

    fn declarations(
        &mut self,
        steps: &[&Step],
        recover: bool,
        interfaces: &mut Interfaces,
    ) -> Result<BTreeMap<String, String>, Error> {
        #[derive(Deserialize)]
        struct Answer {
            spec: Option<Interface>,
            error: Option<String>,
        }
        if steps.is_empty() {
            return Ok(BTreeMap::new());
        }
        let nodes: Vec<_> = steps
            .iter()
            .map(|step| {
                let node = &step.node;
                let mut placement = json!({
                    "kind": node.kind, "args": node.args, "values": node.config,
                    "names": step.names().collect::<Vec<_>>(), "open": node.open,
                });
                if !step.outlets.is_empty() {
                    placement["outlets"] = json!(step.outlets);
                }
                placement
            })
            .collect();
        let answers: Vec<Answer> = decode(
            self.request(json!(["ports", nodes]))
                .map_err(Error::Execution)?,
        )?;
        if answers.len() != steps.len() {
            return Err(Error::Runtime(
                "The port declarations are incomplete.".into(),
            ));
        }
        let mut errors = BTreeMap::new();
        for (step, answer) in steps.iter().zip(answers) {
            let node = &step.node;
            let spec = if let Some(mut spec) = answer.spec {
                spec.declared(step, self.nodes[&node.kind].signature.clone());
                spec
            } else {
                let message = answer.error.unwrap_or_default();
                if !recover {
                    return Err(Error::Resolve {
                        id: node.id.clone(),
                        kind: node.kind.clone(),
                        message,
                    });
                }
                errors.insert(node.id.clone(), message);
                Interface {
                    config: (*node.config).clone(),
                    args: (*node.args).clone(),
                    values: (*node.config).clone(),
                    ..Interface::default()
                }
            };
            interfaces.insert(node.id.clone(), Arc::new(spec));
        }
        Ok(errors)
    }

    fn connect(
        &self,
        mut group: crate::graph::Group,
        graph: &Graph,
        routes: &Routes,
        errors: &BTreeMap<String, String>,
        interfaces: &mut Interfaces,
        plan: &mut Vec<Arc<PlanStep>>,
    ) -> Result<(), Error> {
        for step in &mut group.steps {
            if errors.contains_key(&step.node.id) {
                step.sources.clear();
            }
        }
        if group.steps.iter().any(|step| !step.node.slots.is_empty()) {
            group.infer_slots(graph, routes, interfaces)?;
        } else if group.feedback {
            while let Err(error) = group.infer(interfaces) {
                if !error.is_loop() || !group.steps.iter_mut().any(|step| step.loosen(&error)) {
                    return Err(error.into());
                }
            }
        }
        let steps = &mut group.steps;
        let mut users = vec![vec![]; steps.len()];
        if group.feedback {
            let indices: BTreeMap<_, _> = steps
                .iter()
                .enumerate()
                .map(|(i, s)| (&s.node.id, i))
                .collect();
            for (i, step) in steps.iter().enumerate() {
                for (port, from) in &step.sources {
                    if !step.late.contains(port)
                        && let Some(&producer) = indices.get(&from.node)
                    {
                        users[producer].push(i);
                    }
                }
            }
        }
        for index in in_turn(&users) {
            let step = &mut steps[index];
            let id = &step.node.id.clone();
            let spec = &interfaces[id];
            let error = errors.get(id);
            let mut inputs = step.checked(spec, interfaces)?;
            if !group.feedback && step.node.slots.is_empty() {
                let mut bound = (**spec).clone();
                step.infer(&mut bound, &inputs, interfaces);
                if spec.inputs != bound.inputs {
                    inputs = step.checked(&bound, interfaces)?;
                }
                interfaces.insert(id.clone(), Arc::new(bound));
            }
            plan.push(Self::plan_step(
                step,
                &interfaces[id],
                &inputs,
                error,
                graph,
                routes,
            ));
            let interface = Arc::make_mut(interfaces.get_mut(id).unwrap());
            interface.misfits.extend(step.misfits.clone());
        }
        Ok(())
    }

    fn plan_step(
        step: &Step,
        spec: &Interface,
        inputs: &InputShapes,
        error: Option<&String>,
        graph: &Graph,
        routes: &Routes,
    ) -> Arc<PlanStep> {
        let sources = step.sources.iter().map(|(port, from)| {
                let late = step.late.contains(port);
                (
                    port,
                    json!({"node": from.node, "port": from.port, "late": late, "via": step.via.get(port)}),
                )
            });
        let sources: BTreeMap<_, _> = sources.collect();
        let mut json = json!({
            "actual": inputs.actual,
            "clips": step.clips.keys().collect::<Vec<_>>(),
            "typed": inputs.typed,
            "id": step.node.id,
            "title": step.node.name,
            "sourceGroups": step.source_groups,
            "kind": step.node.kind,
            "owner": step.owner,
            "sources": sources,
            "held": step.held,
            "doors": step.doors,
            "unsure": inputs.unsure,
            "turns": inputs.turns,
            "interface": spec,
        });
        for id in step.node.children() {
            let Some(group) = graph.group(id) else {
                continue;
            };
            let members = graph
                .contents(id)
                .into_iter()
                .filter(|node| matches!(graph.place(node), Some(crate::Place::Node(_))))
                .collect::<Vec<_>>();
            let inputs: BTreeMap<_, _> = group
                .inputs
                .iter()
                .map(|key| (key, graph.fed(group, key)))
                .collect();
            let outputs: BTreeMap<_, _> = group
                .outputs
                .iter()
                .filter_map(|key| {
                    let port = Endpoint {
                        node: id.to_owned(),
                        port: key.clone(),
                    };
                    Some((key, routes.source(&port)?.clone()))
                })
                .collect();
            json["enclosed"][id] = json!({"members":members, "inputs":inputs, "outputs":outputs});
        }
        if let Some(message) = error {
            json["portError"] = json!(message);
        }
        Arc::new(PlanStep {
            id: step.node.id.clone(),
            kind: step.node.kind.clone(),
            json: gemma_shared::json(&json),
        })
    }

    fn resolve_graph(
        &mut self,
        graph: &Graph,
        previous: Option<&Resolved>,
        recover: bool,
    ) -> Result<(Resolved, Vec<Arc<PlanStep>>), Error> {
        let mut plan = Vec::with_capacity(graph.nodes.len());
        let mut interfaces = Interfaces::new();
        let wiring = match previous {
            Some(last) if last.wiring.matches(graph) => last.wiring.clone(),
            _ => Arc::new(Wiring::new(graph)?),
        };
        let mut groups = graph.schedule(&wiring.routes)?;
        let mut outlets = HashMap::new();
        for step in groups.iter_mut().flat_map(|group| &mut group.steps) {
            if self
                .nodes
                .get(&step.node.kind)
                .is_some_and(|node| node.signature.outputs.values().any(|d| d.several.is_some()))
            {
                outlets.insert(step.node.id.as_str(), &mut step.outlets);
            }
        }
        if !outlets.is_empty() {
            for wire in &graph.connections {
                if let Some(end) = wiring.routes.source(&wire.from)
                    && let Some(ports) = outlets.get_mut(end.node.as_str())
                {
                    ports.insert(end.port.clone());
                }
            }
        }
        let mut solved = Solved::default();
        let last = previous.filter(|last| !last.stale).map(|last| &last.solved);
        let cached: Vec<_> = groups
            .iter()
            .map(|group| {
                if group.steps.iter().any(|step| !step.node.slots.is_empty())
                    && previous.is_some_and(|prior| !Arc::ptr_eq(&wiring, &prior.wiring))
                {
                    return None;
                }
                last.and_then(|last| last.same(group))
            })
            .collect();
        let changed: Vec<_> = groups
            .iter()
            .zip(&cached)
            .filter(|(_, old)| old.is_none())
            .flat_map(|(group, _)| &group.steps)
            .collect();
        let errors = self.declarations(&changed, recover, &mut interfaces)?;
        for (group, old) in groups.into_iter().zip(cached) {
            let key = group.steps[0].node.id.clone();
            if let (Some(last), Some(old)) = (last, old) {
                let reusable = last.reusable(&group, &interfaces);
                for step in &group.steps {
                    let id = &step.node.id;
                    let mut spec = last.interfaces[id].clone();
                    if !reusable && !spec.misfits.is_empty() {
                        Arc::make_mut(&mut spec).misfits.clear();
                    }
                    interfaces.insert(id.clone(), spec);
                }
                if reusable {
                    plan.extend(old.plan.iter().cloned());
                    solved.groups.insert(key, old.clone());
                    continue;
                }
            }
            let start = plan.len();
            self.connect(
                group.clone(),
                graph,
                &wiring.routes,
                &errors,
                &mut interfaces,
                &mut plan,
            )?;
            if !group.steps.iter().any(|s| errors.contains_key(&s.node.id)) {
                solved.groups.insert(
                    key,
                    Arc::new(SolvedGroup {
                        group,
                        plan: plan[start..].to_vec(),
                    }),
                );
            }
        }
        solved.interfaces = interfaces.clone();
        for wire in &graph.connections {
            let Endpoint { node, port } = &wire.to;
            if errors.contains_key(node)
                && let Some(spec) = interfaces.get_mut(node)
            {
                let spec = Arc::make_mut(spec);
                spec.inputs.insert(port.clone(), Shape::Undefined);
                spec.labels.inputs.insert(
                    port.clone(),
                    self.resolve_request(node, port, json!(["print", port]))?,
                );
            }
            let Endpoint { node, port } = &wire.from;
            let given = interfaces.get_mut(node);
            if let Some(spec) = given.filter(|spec| !spec.outputs.contains_key(port)) {
                let label = self.resolve_request(node, port, json!(["print", port]))?;
                let spec = Arc::make_mut(spec);
                spec.outputs.insert(port.clone(), Shape::Undefined);
                spec.labels.outputs.insert(port.clone(), label);
                if spec.misfits.is_empty() {
                    spec.gone.insert(port.clone());
                }
            }
        }
        let resolved = Resolved {
            solved,
            wiring,
            interfaces,
            stale: false,
        };
        Ok((resolved, plan))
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

pub fn swatch(color: &serde_json::Value) -> Option<Values> {
    let [r, g, b, rest @ ..] = color.as_array()?.as_slice() else {
        return None;
    };
    let opacity = match rest {
        [] => 1.,
        [a] => a.as_f64()?,
        _ => return None,
    };
    let (r, g, b) = (r.as_f64()?, g.as_f64()?, b.as_f64()?);
    let brightness = r.max(g).max(b);
    let range = brightness - r.min(g).min(b);
    let (hue, saturation) = if range == 0. {
        (0., 0.)
    } else {
        let sector = if brightness == r {
            (g - b) / range
        } else if brightness == g {
            2. + (b - r) / range
        } else {
            4. + (r - g) / range
        };
        (sector.rem_euclid(6.) * 60., range / brightness)
    };
    Some(Values::from([
        ("hue".into(), hue.into()),
        ("saturation".into(), saturation.into()),
        ("brightness".into(), brightness.into()),
        ("opacity".into(), opacity.into()),
        ("alpha".into(), (opacity < 1.).into()),
    ]))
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
    pub tick_input: bool,
    #[serde(default)]
    pub running: usize,
    #[serde(default)]
    pub pending: bool,
    pub look: Option<f64>,
    #[serde(default)]
    pub drew: f64,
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
        let runtime = &mut self.engine.runtime;
        runtime.move_to(from, to, copied).map_err(Error::Runtime)
    }

    pub fn reload_imports(&mut self, paths: BTreeSet<&PathBuf>) -> Result<(), Error> {
        self.engine
            .request(json!(["reloadImports", paths]))
            .map_err(Error::Runtime)?;
        Ok(())
    }

    pub fn install_ui(&mut self, source: &str) -> Result<(), Error> {
        let runtime = &mut self.engine.runtime;
        runtime.install_ui(source).map_err(Error::Runtime)
    }

    pub fn port_cap(&mut self) -> Result<serde_json::Value, Error> {
        let cap = self.engine.request(json!(["portCap"]));
        decode(cap.map_err(Error::Runtime)?)
    }

    pub fn face_of(&self, name: &str) -> Option<Arc<serde_json::value::RawValue>> {
        self.engine.runtime.offered(name)
    }

    pub fn ui_action(
        &mut self,
        id: &str,
        name: &str,
        event: &serde_json::Value,
    ) -> Result<Deed, Error> {
        self.gesture(id, json!(["uiAction", id, name, event, null]))
    }

    fn gesture<T: DeserializeOwned>(
        &mut self,
        id: &str,
        request: serde_json::Value,
    ) -> Result<T, Error> {
        let reply = if self.runs(id) {
            self.card_gesture(request)
        } else {
            self.engine.runtime.gesture(id, request)
        }
        .map_err(Error::Execution)?;
        Ok(serde_json::from_value(reply)?)
    }

    pub fn card_gesture(
        &mut self,
        mut request: serde_json::Value,
    ) -> Result<serde_json::Value, String> {
        let id = request[1].as_str().ok_or("Missing card")?;
        if !self.runs(id) || !self.interfaces().contains_key(id) {
            return Err("This card is not running here.".into());
        }
        match request[0].as_str() {
            Some("uiAction" | "aim") => {}
            Some("letGo") => {
                self.let_go();
                return Ok(serde_json::Value::Null);
            }
            _ => return Err("Unknown card action".into()),
        };
        *request.get_mut(4).ok_or("Missing action details")? = serde_json::Value::Null;
        decode(self.engine.request(request)?).map_err(|e| e.to_string())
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
        self.gesture(id, json!(["aim", id, key, aim, hand]))
    }

    pub fn release_card(&mut self, id: Option<&str>) {
        if let Some(id) = id
            && !self.runs(id)
        {
            let _ = self.engine.runtime.gesture(id, json!(["letGo", id]));
        } else {
            self.let_go();
        }
    }

    pub fn let_go(&mut self) {
        let _ = self.engine.request(json!(["letGo"]));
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
        self.resolved.stale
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
        let node = Node::new(kind, kind);
        let mut interface = self.engine.describe(Step::new(&node), &Interfaces::new())?;
        let step = json!({
            "id": kind, "kind": kind, "sources": {},
            "actual": interface.inputs, "typed": {}, "interface": interface,
        });
        let sized = |[width, height]: &[f32; 2]| json!({ "width": width, "height": height });
        let places: Vec<_> = places.iter().map(sized).collect();
        let request = json!(["preview", [step], { "places": places }]);
        let mut displays: BTreeMap<String, _> = self.engine.resolve_request(kind, kind, request)?;
        let display = displays.remove(kind).unwrap_or_default();
        interface.suggest();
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

    pub fn register_signed_at(
        &mut self,
        kind: &str,
        source: &str,
        origin: Option<&Path>,
        signature: Option<&NodeSignature>,
    ) -> Result<(), Error> {
        self.engine
            .register_signed_at(kind, source, origin, signature)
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

    pub fn sizes(&mut self) -> Result<serde_json::Value, Error> {
        let reply = self.engine.request(json!(["sizes"]));
        decode(reply.map_err(Error::Execution)?)
    }

    pub fn faults(&mut self) -> Result<BTreeMap<String, String>, Error> {
        let reply = self.engine.request(json!(["faults"]));
        decode(reply.map_err(Error::Execution)?)
    }

    pub fn errors(&self) -> &BTreeMap<String, String> {
        &self.errors
    }

    pub fn face_ports<T: DeserializeOwned>(&mut self, id: &str) -> Option<T> {
        decode(self.engine.request(json!(["facePorts", id])).ok()?).ok()
    }

    pub fn preview_change(&mut self, id: &str, next: &Prepared) -> Option<[serde_json::Value; 2]> {
        let groups = self.resolved.solved.groups.values();
        let old = groups
            .flat_map(|group| &group.plan)
            .find(|step| step.id == id)?;
        let new = next.plan.iter().find(|step| step.id == id)?;
        let mut before: serde_json::Value = serde_json::from_slice(&old.json).ok()?;
        let after: serde_json::Value = serde_json::from_slice(&new.json).ok()?;
        before["id"] = json!("");
        let displays = self
            .engine
            .request(json!(["preview", [before, after]]))
            .ok()?;
        let mut pair: BTreeMap<String, serde_json::Value> = decode(displays).ok()?;
        Some([pair.remove("")?, pair.remove(id)?])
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
        self.engine.describe(step, &self.resolved.solved.interfaces)
    }

    pub fn update(&mut self, graph: &Graph) -> Result<(), Error> {
        let prepared = self.prepare(graph)?;
        self.install(prepared)
    }

    pub fn prepare(&mut self, graph: &Graph) -> Result<Prepared, Error> {
        let previous = (graph.ticks == self.ticks).then_some(&self.resolved);
        let (resolved, plan) = self.engine.resolve_graph(graph, previous, true)?;
        Ok(Prepared {
            resolved,
            plan,
            ticks: graph.ticks,
            away: self.share.away(graph),
        })
    }

    pub fn live_steps(&self) -> impl Iterator<Item = &[u8]> {
        self.engine.runtime.live_steps()
    }

    pub fn share(&mut self, share: Share, graph: &Graph) -> Result<bool, Error> {
        if self.share == share {
            return Ok(false);
        }
        self.engine
            .runtime
            .part(share.away(graph))
            .map_err(Error::Runtime)?;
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
            self.resolved.stale = true;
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
            .request(json!(["reset"]))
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
        base: u64,
        view: crate::PreviewView,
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
            .send_cards(ids, inside, inspect, base, view)
            .ok()
    }

    pub fn borrow_cards(&mut self, cards: crate::RemoteCards) {
        self.engine.runtime.borrow_cards(cards);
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

    pub fn landed(
        &mut self,
    ) -> Option<
        impl FnOnce(&mut crate::Presenter) -> Result<crate::PreviewFrame, Error> + Send + use<>,
    > {
        let snapshot = self.engine.runtime.landed().transpose()?;
        Some(move |presenter: &mut crate::Presenter| {
            snapshot
                .and_then(|frame| presenter.render(&frame))
                .map_err(Error::Execution)
        })
    }

    pub fn page(
        &mut self,
        ids: &[String],
        room: Option<Duration>,
        begins: bool,
    ) -> Result<(crate::PreviewFrame, Vec<String>), Error> {
        let page = self.engine.runtime.page(ids, room, begins);
        match page.map_err(Error::Execution)? {
            Some(page) => Ok(page),
            None => {
                let whole = self.draw_frame(ids.into(), None, false, false, None);
                Ok((whole(&mut crate::Presenter::default())?, vec![]))
            }
        }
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
        let default_view = Default::default();
        let starts = self.starts();
        let snapshot = self.engine.runtime.snapshot(
            ids,
            inspect,
            layout,
            whole,
            view.as_ref().unwrap_or(&default_view),
        );
        let interrupted = (self.starts() != starts).then(|| {
            self.idle_requests = None;
            self.errors.clone()
        });
        let shows_clock = self.shows_clock.clone();
        move |presenter| {
            if let Some((view, _)) = view {
                presenter.motion = view.motion;
                presenter.windows = view.windows;
                presenter.held = view.held;
                presenter.popup = view.popup;
                presenter.faces = view.faces;
            }
            let mut frame = snapshot
                .and_then(|frame| presenter.render(&frame))
                .map_err(Error::Execution)?;
            if let Some(errors) = interrupted {
                for (id, error) in errors {
                    frame.errors.entry(id).or_insert(error);
                }
            }
            shows_clock.store(frame.shows_clock, Ordering::Relaxed);
            Ok(frame)
        }
    }

    pub fn check_ui(
        &mut self,
        ids: &[String],
        source: &str,
    ) -> Result<([DisplayFrame; 2], bool), Error> {
        let (old, new) = self
            .engine
            .runtime
            .compare_ui(ids.into(), source)
            .map_err(Error::Execution)?;
        let late = old.late || new.late;
        Ok(([old.try_into()?, new.try_into()?], late))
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

#[test]
fn an_unreadable_signature_does_not_run_or_reserve_the_node() {
    use crate::fixture::Fixture;

    let mut engine = Engine::new().unwrap();
    let error = engine
        .fixture(
            "source",
            "throw new Error('executed'); export default class {}",
        )
        .unwrap_err();
    assert!(matches!(error, Error::Definition { kind, message }
        if kind == "source" && message == "Could not read the node types."));
    engine
        .fixture(
            "source",
            "export default class { static test = 'out x:number'; }",
        )
        .unwrap();
    assert_eq!(
        engine.resolve("source", &Values::new()).unwrap().outputs["x"],
        Shape::Number
    );
}
