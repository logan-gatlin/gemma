mod early;
mod file;
mod lend;
mod pack;
mod play;

use crate::peers::{Ferry, Fleet, Goods};
use gemma_shared::Real as _;
pub use lend::command as lend;
pub use pack::command as pack;
pub use play::{Ended, command as play};

use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap, HashSet, VecDeque},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, OnceLock, Weak,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    task::Poll,
    thread,
    time::{Duration, Instant},
};

use futures::channel::mpsc as asynchronous;
use gemma::{
    Connection, Endpoint, Graph, GraphError, Interfaces, LiveGraph, Node, Routes, Values,
    devices::{Devices, Wish},
    project::moved,
    touch,
};
use serde_json::Value;

use super::{
    Pos, WireSource,
    catalog::{Catalog, Checks, Destination, Kinds, Library, Rewrite},
    clipboard::{Paste, Pasted},
    controls::{GO, Target},
    display::{Display, Source},
    document::{Document, Insertion, Misplaced, Radio, Refusal, Starting, fresh_id},
    groups::Inside,
    guests::Luggage,
    history::{Goal as Past, Parts, Way},
    layout::Survey,
    lists::Lists,
    packages::Action,
    parcel::{Parcel, Portion},
    parts::Displays,
    plan::Tracked,
    playback::{Command, Playback, Status},
    project_preview::{Cards, Named},
    shoot::Still,
    sources::{Code, Paths, Sources},
    stash::{Cast, Cue, Fit, Fitted, Goal, Note, Saved},
    surface::Drawing,
    trace, types,
    windows::Windows,
    workspace::{self, EMPTY, Layout, Revision, Workspace, left_behind},
};
use early::{Answer, Early, Waiting};
pub(super) use file::{Arrival, FOREIGN, Fate, Hushed};

pub(super) struct Wiring {
    parents: Arc<HashMap<String, String>>,
    nodes: Arc<HashMap<String, usize>>,
    routes: Arc<Routes>,
    insides: Arc<HashMap<String, Inside>>,
    interfaces: RefCell<Option<[Interfaces; 2]>>,
}

#[derive(Default)]
pub struct Snapshot {
    pub parents: Arc<HashMap<String, String>>,
    links: OnceLock<HashSet<[String; 2]>>,
    pub project: Arc<gemma::Project>,
    pub outdated: bool,
    shared: Arc<Code>,
    pub graph: Graph,
    pub broadcasts: gemma::Broadcasts,
    nodes: Arc<HashMap<String, usize>>,
    pub brought: BTreeMap<String, String>,
    pub interfaces: Interfaces,
    pub routes: Arc<Routes>,
    pub misfits: Misplaced,
    pub insides: Arc<HashMap<String, Inside>>,
    pub lists: Lists,
    pub port_cap: Arc<Drawing>,
}

impl Snapshot {
    fn same_links(&self, next: &Self) -> bool {
        self.graph.connections == next.graph.connections
            && (Arc::ptr_eq(&self.routes, &next.routes) || self.routes == next.routes)
            && self.links() == next.links()
    }

    fn links(&self) -> &HashSet<[String; 2]> {
        self.links.get_or_init(|| {
            let slots = self
                .graph
                .slot_links()
                .into_iter()
                .flat_map(|(id, others)| others.into_iter().map(move |other| [id, other]));
            slots
                .chain(self.graph.calls(&self.interfaces))
                .map(|pair| pair.map(str::to_owned))
                .collect()
        })
    }

    fn new(doc: &Document, catalog: &Catalog) -> Self {
        let wiring = doc.wiring.get_or_init(|| {
            let routes = doc.routes();
            Wiring {
                parents: Self::parents(&doc.graph),
                nodes: Arc::new(Self::places(&doc.graph)),
                insides: Arc::new(Inside::of_all(&doc.graph, &routes)),
                routes: Arc::new(routes),
                interfaces: RefCell::default(),
            }
        });
        let routes = wiring.routes.clone();
        let nodes = doc.live.interfaces();
        let mut known = wiring.interfaces.borrow_mut();
        let renewed = known
            .as_ref()
            .and_then(|[before, made]| doc.graph.renewed_interfaces(nodes, before, made));
        let interfaces = renewed.unwrap_or_else(|| doc.interfaces(&routes));
        *known = Some([nodes.clone(), interfaces.clone()]);
        Self {
            project: catalog.sources.project.clone(),
            outdated: catalog.sources.kept(),
            shared: catalog.sources.shared.clone(),
            graph: doc.graph.clone(),
            links: OnceLock::new(),
            broadcasts: doc.live.broadcasts.clone(),
            nodes: wiring.nodes.clone(),
            parents: wiring.parents.clone(),
            brought: doc.untouched(),
            misfits: doc.misfits(&routes),
            insides: wiring.insides.clone(),
            lists: Lists::new(&doc.graph, &interfaces, &routes),
            interfaces,
            routes,
            port_cap: catalog.port_cap.clone(),
        }
    }

    fn size_outputs(&mut self, displays: &BTreeMap<String, Arc<Display>>) {
        for (id, display) in displays {
            if let Some(card) = &display.card
                && !card.ports.outlets.is_empty()
                && let Some(spec) = self.interfaces.get_mut(id)
            {
                card.ports.size_outputs(Arc::make_mut(spec));
            }
        }
    }

    fn parents(graph: &Graph) -> Arc<HashMap<String, String>> {
        let mut parents = HashMap::new();
        for node in &graph.nodes {
            for item in node.slots.values().flat_map(gemma::Slot::items) {
                parents.insert(item.node.clone(), node.id.clone());
            }
        }
        Arc::new(parents)
    }

    pub fn ancestors<'a>(&'a self, id: &'a str) -> impl Iterator<Item = &'a str> {
        std::iter::successors(self.parents.get(id).map(String::as_str), |id| {
            self.parents.get(*id).map(String::as_str)
        })
    }

    fn places(graph: &Graph) -> HashMap<String, usize> {
        (graph.nodes.iter().enumerate())
            .map(|(i, node)| (node.id.clone(), i))
            .collect()
    }

    pub fn misfit(&self, end: &Endpoint) -> Option<&str> {
        Some(self.misfits.get(&end.node)?.get(&end.port)?)
    }

    pub fn reshaped(&self, next: &Self) -> Vec<String> {
        let specs = next.interfaces.iter().filter(|(id, spec)| {
            let old = self.interfaces.get(*id);
            old.is_none_or(|old| !Arc::ptr_eq(old, spec) && old != *spec)
        });
        let groups = next.graph.groups.iter().filter(|group| {
            let old = self.graph.group(&group.id);
            old.is_none_or(|old| old.name != group.name)
        });
        let ids = specs.map(|(id, _)| id);
        ids.chain(groups.map(|group| &group.id)).cloned().collect()
    }

    pub fn node(&self, id: &str) -> Option<&gemma::Node> {
        Some(&self.graph.nodes[*self.nodes.get(id)?])
    }

    pub fn traced(&self, wire: &Connection) -> Option<Connection> {
        let from = self.routes.source(&wire.from)?;
        let to = self.graph.end(&wire.to).unwrap_or(&wire.to);
        Some(Connection {
            late: self.routes.late(&wire.from, &wire.to),
            ..Connection::new(from.clone(), to.clone())
        })
    }

    pub fn sketch(graph: Graph, kinds: &Kinds) -> Option<Self> {
        let nodes = kinds.interfaces(&graph);
        let sketch = Self::of(graph, nodes, kinds.project.clone(), kinds.port_cap.clone()).ok()?;
        let Some(cards) = &kinds.cards else {
            return Some(sketch);
        };
        Some(Self {
            lists: Lists::new(&sketch.graph, &cards.interfaces, &sketch.routes),
            interfaces: cards.interfaces.clone(),
            ..sketch
        })
    }

    pub fn of(
        graph: Graph,
        nodes: Interfaces,
        project: Arc<gemma::Project>,
        port_cap: Arc<Drawing>,
    ) -> Result<Self, GraphError> {
        let routes = graph.routes()?;
        let interfaces = graph.interfaces(&routes, &nodes);
        Ok(Self {
            project,
            insides: Arc::new(Inside::of_all(&graph, &routes)),
            lists: Lists::new(&graph, &interfaces, &routes),
            port_cap,
            interfaces,
            routes: Arc::new(routes),
            parents: Self::parents(&graph),
            nodes: Arc::new(Self::places(&graph)),
            graph,
            ..Self::default()
        })
    }
}

pub(super) const EDIT_ACTION: &str = "$gemma.edit";
const FACE_PATIENCE: Duration = Duration::from_millis(if cfg!(test) { 2_000 } else { 100 });
const DEVELOPING: Duration = Duration::from_millis(4);
const PIECE: Duration = Duration::from_millis(8);
const SPARE: Duration = Duration::from_millis(2);
const OVERDUE: Duration = Duration::from_millis(100);
const STALLED: Duration = Duration::from_secs(3);

enum Submission {
    Discrete,
    Restore,
    Held,
    Scrub(Instant),
}

pub enum Edit {
    Insert(Box<(Edit, Insertion)>),
    Package(Action),
    Transport(Command),
    Ticks(u32),
    Add(String, Pos),
    AddTo(String, String, Pos),
    Swap(String, String, Pos),
    Wear(String, String),
    Paste(Box<Paste>),
    Fit(Box<Fit>),
    Plug(Box<Edit>, Vec<WireSource>),
    Reset(Vec<String>),
    ResetArgument(Target),
    Revert(String),
    Trash(String),
    Publish(Destination, String),
    Create(String, Option<String>),
    Delete(HashSet<String>),
    Mount(Insertion),
    Unmount {
        child: String,
        at: Pos,
    },
    Reclip {
        child: String,
        inputs: gemma::Clips,
        outputs: gemma::Clips,
    },
    Connect(WireSource, Endpoint),
    Disconnect(super::Socket),
    Close(super::Socket),
    OpenInput(Endpoint),
    RemoveInput(Endpoint),
    Group(Vec<String>, Pos, Vec<super::Socket>, u8),
    Paper(String, u8),
    Independent(String),
    RunApart(String, Box<dyn FnOnce(&Graph) + Send>),
    Variant(Option<String>, gemma::Change, Box<Layout>),
    Restore(Box<super::compare::Restore>),
    Refresh(Box<super::compare::Refresh>),
    Ungroup(String),
    MoveCard {
        card: String,
        group: String,
        into: bool,
        at: Pos,
    },
    Rename(String, String),
    AddPort(String),
    RenamePort(Endpoint, String),
    RemovePort(Endpoint),
    Radio(Radio),
    Set {
        id: String,
        values: Values,
        scrub: Option<Instant>,
    },
    Action {
        id: String,
        name: String,
        event: Value,
        source: Source,
    },
    Travel(Way, Option<Box<Past>>),
    GiveBack(Box<Luggage>),
}

fn follows(next: &Value, last: &Value) -> bool {
    let moving = |event: &Value| {
        event["gesture"] == "drag" && event["begin"] == false && event["held"] != false
    };
    moving(next)
        && moving(last)
        && next["binding"] == last["binding"]
        && next["path"] == last["path"]
        && next["data"] == last["data"]
}

#[derive(Clone, Copy)]
struct Stamp {
    drag: bool,
    at: Instant,
    step: u64,
    touch: u64,
}

#[derive(Clone, Copy, PartialEq)]
enum Trace {
    None,
    Step(u64, &'static str),
    Drag(u64),
    Travel,
}

pub type Coming<'a> = (&'a str, Option<&'a Arc<Saved>>, Pos);

#[derive(Default)]
struct Owed {
    queued: u64,
    sent: u64,
    made: u64,
    of: Option<String>,
    shown: HashMap<String, Progress>,
}

#[derive(Default, Debug)]
struct Progress {
    needed: u64,
    shown: u64,
}

fn control<'a>(name: &'a str, event: &'a Value) -> &'a str {
    let binding = event["binding"].as_str().filter(|text| !text.is_empty());
    binding.unwrap_or(if name.starts_with('$') { "" } else { name })
}

impl Edit {
    pub fn adding(canvas: Option<String>, kind: String, at: Pos) -> Self {
        match canvas {
            Some(group) => Self::AddTo(group, kind, at),
            None => Self::Add(kind, at),
        }
    }

    fn setting(&self) -> bool {
        matches!(
            self,
            Self::Set { .. } | Self::Action { .. } | Self::Revert(_)
        )
    }

    fn changes_graph(&self) -> bool {
        !self.setting()
            && !matches!(
                self,
                Self::Transport(_) | Self::Publish(..) | Self::Package(_) | Self::Trash(_)
            )
    }

    fn lasts(&self) -> bool {
        match self {
            Self::Transport(_) | Self::Trash(_) => false,
            Self::Package(action) => matches!(action, Action::Move { .. }),
            _ => true,
        }
    }

    fn runs(&self) -> Option<bool> {
        match self {
            Self::Transport(Command::Play) => Some(true),
            Self::Transport(
                Command::Pause | Command::Step | Command::Rehearse { .. } | Command::Overflow,
            ) => Some(false),
            _ => None,
        }
    }

    fn name(&self) -> Option<&'static str> {
        Some(match self {
            Self::Insert(_) => "fill slot",
            Self::Plug(edit, _) => return edit.name(),
            Self::Add(..) | Self::AddTo(..) => "add node",
            Self::Swap(..) => "replace node",
            Self::Wear(..) => "use the copy",
            Self::Paste(paste) => paste.name,
            Self::Fit(fit) => match fit.goal {
                Goal::Add { .. } => "add node",
                Goal::Apply(_) => "apply variant",
                Goal::Swap(..) => "replace node",
            },
            Self::Reset(_) | Self::ResetArgument(_) => "reset",
            Self::Delete(_) => "delete",
            Self::Mount(_) | Self::Reclip { .. } => "connect",
            Self::Unmount { .. } => "disconnect",
            Self::Connect(..) => "connect",
            Self::Disconnect(_) => "disconnect",
            Self::Close(_) => "plug port",
            Self::OpenInput(_) => "add input",
            Self::RemoveInput(_) => "delete input",
            Self::Group(..) => "group",
            Self::Paper(..) => "paper",
            Self::Independent(_) | Self::RunApart(..) => "independent",
            Self::Variant(Some(_), ..) => "variant",
            Self::Variant(None, ..) => "setup",
            Self::Restore(_) => "restore change",
            Self::Refresh(_) => "update groups",
            Self::Ungroup(_) => "ungroup",
            Self::MoveCard { .. } => "move between groups",
            Self::Rename(..) => "rename",
            Self::AddPort(_) => "add port",
            Self::RenamePort(..) => "rename port",
            Self::RemovePort(_) => "remove port",
            Self::Radio(radio) => match radio {
                Radio::New(_) => "new channel",
                Radio::Tune(..) => "tune channel",
                Radio::Tell(..) => "edit channel",
                Radio::Drop(_) => "delete",
                Radio::Air(_) => "wireless",
                Radio::Wire(_) => "cables",
            },
            Self::Action { event, .. } if event["gesture"] == GO => return None,
            Self::Set { .. } | Self::Action { .. } | Self::Revert(_) => "setting",
            Self::Publish(Destination::Text(_), _) => "change text",
            Self::Ticks(_) => "change rate",
            Self::Publish(Destination::File { .. }, _) => "change code",
            Self::Publish(..) | Self::Create(..) => "create node",
            Self::Package(_) | Self::Trash(_) => return None,
            Self::Transport(_) | Self::Travel(..) | Self::GiveBack(_) => return None,
        })
    }

    fn did(&self, drag: bool) -> touch::Did {
        let verb = if drag { "turned" } else { "set" };
        match self {
            Self::Set { id, values, .. } => {
                let part = values.keys().next().map_or("", String::as_str);
                touch::Did::new(verb, id, part)
            }
            Self::Action {
                id, name, event, ..
            } => touch::Did::new(verb, id, control(name, event)),
            Self::Revert(id) => touch::Did::new("setting back", id, ""),
            Self::Travel(..) => touch::Did::new(crate::touch::UNDO, "", ""),
            Self::Transport(_) => touch::Did::new("play or pause", "", ""),
            Self::Connect(_, end) => touch::Did::new("connect", &end.node, &end.port),
            Self::Add(kind, _) | Self::AddTo(_, kind, _) => touch::Did::new("add node", "", kind),
            _ => touch::Did::new(self.name().unwrap_or("change"), "", ""),
        }
    }

    fn refits(&self) -> bool {
        match self {
            Self::Insert(entry) => entry.0.refits(),
            Self::Plug(edit, _) => edit.refits(),
            _ => matches!(self, Self::Fit(_) | Self::Reset(_)),
        }
    }

    fn changes_slots(&self) -> bool {
        matches!(
            self,
            Self::Insert(_) | Self::Mount(_) | Self::Unmount { .. } | Self::MoveCard { .. }
        )
    }

    fn adds(&self) -> Option<(Option<&str>, Coming<'_>)> {
        match self {
            Self::Plug(edit, _) => edit.adds(),
            Self::Add(kind, at) => Some((None, (kind, None, *at))),
            Self::AddTo(group, kind, at) => Some((Some(group), (kind, None, *at))),
            Self::Fit(fit) => match &fit.goal {
                Goal::Add { canvas, kind, at } => {
                    Some((canvas.as_deref(), (kind, Some(&fit.saved), *at)))
                }
                _ => None,
            },
            _ => None,
        }
    }
}

#[derive(Clone, PartialEq)]
struct FrameRequest {
    density: f32,
    view: u64,
    channels: Vec<String>,
    visible: Arc<[String]>,
    inspect: Option<Connection>,
    faces: Arc<Value>,
    later: Vec<String>,
    round: u64,
}

type Ends = (Arc<Saved>, Option<gemma::Interface>);

type ReviewAnswer = Result<super::compare::Before, String>;

enum Study {
    Review(
        Box<super::compare::Review>,
        futures::channel::oneshot::Sender<ReviewAnswer>,
    ),
    Compare(Box<Graph>, futures::channel::oneshot::Sender<Cards>),
    Cast(Arc<Saved>, mpsc::Sender<Box<Cast>>),
    Ends(Vec<Arc<Saved>>, asynchronous::UnboundedSender<Ends>),
}

fn study(catalog: Catalog, requests: mpsc::Receiver<Study>) {
    let Ok(live) = catalog.sources.engine() else {
        return;
    };
    let mut doc = Document::new(live);
    let kinds = super::stash::Kinds::of(&catalog.entries);
    let mut scan = None;
    loop {
        let request = if scan.is_some() {
            match requests.try_recv() {
                Ok(job) => Some(job),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => break,
            }
        } else {
            let Ok(job) = requests.recv() else { break };
            Some(job)
        };
        match request {
            Some(Study::Review(review, tell)) => {
                if !tell.is_canceled() {
                    let _ = tell.send(review.prepare(&mut doc, &catalog));
                }
            }
            Some(Study::Compare(graph, tell)) => {
                if !tell.is_canceled()
                    && let Some(cards) = super::compare::preview(*graph, &mut doc, &catalog)
                {
                    let _ = tell.send(cards);
                }
            }
            Some(Study::Cast(saved, tell)) => {
                let cast = Cue::prepare(&saved, &mut doc, &catalog, &kinds)
                    .and_then(|cue| cue.cast(&mut doc, &catalog));
                if let Ok(cast) = cast {
                    let _ = tell.send(Box::new(cast));
                }
            }
            Some(Study::Ends(all, tell)) => scan = Some((all.into_iter(), tell)),
            None => {
                let (waiting, tell) = scan.as_mut().unwrap();
                let Some(saved) = waiting.next().filter(|_| !tell.is_closed()) else {
                    scan = None;
                    continue;
                };
                let ends = Cue::prepare(&saved, &mut doc, &catalog, &kinds)
                    .and_then(|cue| cue.ends(&mut doc, &catalog));
                let _ = tell.unbounded_send((saved, ends.ok()));
            }
        }
    }
}

enum Job {
    Take(Box<Turn>),
    Restore(Revision, Option<PathBuf>, Option<crate::peers::Update>),
    Reload(Checks),
    CommitUi(Library, Arc<Drawing>, Box<Sources>),
    Move(
        PathBuf,
        PathBuf,
        bool,
        Vec<(String, Values)>,
        mpsc::Receiver<()>,
    ),
    Edit(
        Instant,
        Edit,
        Option<Starting>,
        Option<Vec<String>>,
        gemma::PreviewTicket,
        u64,
        u64,
    ),
    Layout(Option<Vec<String>>, gemma::PreviewTicket, u64, Weak<()>),
    Frame(FrameRequest, gemma::PreviewTicket, Weak<()>),
    Picture(Vec<String>, mpsc::Sender<Option<gemma::Picture>>),
    Photo(Endpoint, mpsc::Sender<Still>),
    Cards(mpsc::Sender<gemma::PreviewFrame>),
    Ask(Box<dyn FnOnce(&mut LiveGraph) + Send>),
    Inspect(Box<dyn FnOnce(&mut LiveGraph) + Send>),
    Freeze(Box<dyn FnOnce(&mut LiveGraph) -> bool + Send>),
    Play(crate::peers::Play),
    Browse(mpsc::Receiver<Study>),
    Refusal(WireSource, Endpoint, mpsc::Sender<Option<String>>),
    News,
    Landed,
    Windows,
    Ferry,
    Hold(Option<String>),
    Unfold(Option<Target>),
    Sleep,
    Wake,
}

#[derive(Default)]
pub struct Previews {
    pub hidden: Vec<String>,
    scrolling: bool,
    late: bool,
    transitioning: bool,
    shows_clock: bool,
    pub flowing: Arc<HashSet<Endpoint>>,
    pub channels: BTreeMap<String, String>,
    pub sample: Option<(Connection, String)>,
    pub displays: BTreeMap<String, Arc<Display>>,
    pub errors: BTreeMap<String, String>,
    basis: gemma::Basis,
    looked: HashMap<String, bool>,
    touch: u64,
    behind: HashMap<String, u64>,
    left: HashSet<String>,
    took: Duration,
}

impl Previews {
    pub fn of(displays: BTreeMap<String, Arc<Display>>) -> Self {
        Self {
            displays,
            ..Self::default()
        }
    }
}

pub(super) struct Replacement {
    jobs: Arc<mpsc::Sender<Job>>,
    interrupt: gemma::Interrupt,
}

#[derive(Default)]
pub struct Edited {
    pub(super) start: Option<Starting>,
    pub package: Option<Box<(Result<String, String>, bool)>>,
    pub layout: Option<(Layout, Box<Previews>)>,
    pub checked: Vec<String>,
    pub(super) drawing: bool,
    pub replacement: Option<Replacement>,
    pub library: Option<Library>,
    pub moved: Option<Box<(PathBuf, PathBuf)>>,
    pub snapshot: Snapshot,
    pub added: Option<(String, Pos)>,
    pub placed: Vec<(String, Pos)>,
    pub channel: Option<String>,
    pub pasted: Option<Box<Pasted>>,
    pub returned: bool,
    pub fitted: Option<Box<Fitted>>,
    pub switched: Option<Box<Layout>>,
    pub rewrite: Option<Box<Rewrite>>,
    pub faces: BTreeMap<String, Arc<Display>>,
    pub basis: gemma::Basis,
    pub port: Option<Box<Endpoint>>,
    pub shut: Option<Box<super::Socket>>,
    pub seated: Option<Box<(WireSource, Option<Connection>)>>,
    pub note: Option<Box<Note>>,
    pub error: Option<Refusal>,
}

pub enum Reply {
    Disk(u64, workspace::Event),
    Opened(u64, Result<Arrival, String>),
    Kinds(Box<Kinds>),
    Canvas(Layout),
    RestoreFailed(String),
    SourcesChanged(Checks),
    ReloadStatus(Option<String>),
    ReloadAgain(Checks),
    Ui {
        files: Box<Sources>,
        library: Library,
        port_cap: Arc<Drawing>,
        displays: BTreeMap<String, Arc<Display>>,
    },
    SimulationDue,
    Learned {
        target: Target,
        value: String,
        asked: bool,
    },
    Sent(Vec<String>),
    Asked(Vec<gemma::Load>),
    Nudge,
    Lent,
    Transport(Status, Option<Note>),
    Ready {
        controls: Option<Box<Previews>>,
        workspace: Result<Layout, String>,
        first_run: bool,
        note: Option<Note>,
        warning: Option<String>,
        library: Library,
        snapshot: Snapshot,
        interrupt: gemma::Interrupt,
    },
    Edited(Edited),
    Layout {
        result: Result<Previews, String>,
        sampled: bool,
    },
    Landed(Result<Previews, String>),
    Frame(Result<(Previews, Status), String>),
    Failed(String),
}

impl Reply {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Edited(_) => "main thread: take in the change",
            Self::Frame(_) | Self::Layout { .. } | Self::Landed(_) => {
                "main thread: take in the cards"
            }
            Self::Ready { .. } => "main thread: take in the project",
            Self::Ui { .. } | Self::SourcesChanged(_) | Self::ReloadStatus(_) => {
                "main thread: take in new code"
            }
            _ => "main thread: take in news",
        }
    }
}

struct Album {
    left: Vec<String>,
    page: mpsc::Sender<gemma::PreviewFrame>,
    begun: bool,
    moved: Instant,
    turned: Instant,
}

impl Album {
    fn turn(&mut self, live: &mut LiveGraph, room: Option<Duration>) -> bool {
        let begins = !std::mem::replace(&mut self.begun, true);
        let Ok((cards, left)) = live.page(&self.left, room, begins) else {
            return false;
        };
        self.turned = Instant::now();
        if left.len() < self.left.len() {
            self.moved = self.turned;
        }
        self.left = left;
        let goes_on = !self.left.is_empty() && self.moved.elapsed() < STALLED;
        self.page.send(cards).is_ok() && goes_on
    }

    fn due(&self, room: Duration) -> bool {
        self.turned.elapsed() >= OVERDUE || self.moved >= self.turned && room >= SPARE
    }

    fn fill(&mut self, live: &mut LiveGraph) {
        self.turn(live, None);
    }
}

#[derive(Default)]
struct Painter {
    presenter: gemma::Presenter,
    displays: Displays,
}

fn screen(doc: &Document, rate: Option<f64>) -> gemma::PreviewView {
    gemma::PreviewView {
        density: Some(doc.density),
        rate,
        motion: super::motion::enabled(),
        touch: doc.touch,
        windows: doc.windows.shown(),
        held: doc.held.clone(),
        popup: serde_json::json!(doc.popup),
        faces: doc.faces.clone(),
        groups: doc.graph.groups.clone(),
    }
}

fn preview(
    doc: &mut Document,
    visible: Arc<[String]>,
    inspect: Option<Connection>,
    layout: bool,
    ticket: gemma::PreviewTicket,
    rate: Option<f64>,
) -> impl FnOnce(&mut Painter) -> Result<Previews, String> + Send + use<> {
    let view = screen(doc, rate);
    let pending = doc
        .live
        .prepare_changes(visible, inspect.as_ref(), layout, view, ticket);
    let round = touch::round();
    move |painter| touch::paint(round, move || present(painter, pending, inspect))
}

fn present<E: std::fmt::Display>(
    painter: &mut Painter,
    pending: impl FnOnce(&mut gemma::Presenter) -> Result<gemma::PreviewFrame, E>,
    inspect: Option<Connection>,
) -> Result<Previews, String> {
    let began = Instant::now();
    let frame = pending(&mut painter.presenter).map_err(|e| e.to_string())?;
    Ok(Previews {
        hidden: frame.hidden,
        scrolling: frame.animate,
        late: frame.late,
        transitioning: frame.transitioning || frame.settling,
        shows_clock: frame.shows_clock,
        flowing: frame.flowing,
        channels: frame.channels,
        sample: inspect.zip(frame.sample),
        displays: {
            let _span = gemma::profiler::span("displays: decode");
            painter
                .displays
                .decode(frame.displays, frame.parts, frame.prints)
        },
        errors: frame.errors,
        basis: frame.basis,
        looked: frame.looked,
        touch: frame.touch,
        behind: frame.behind,
        left: frame.left,
        took: began.elapsed(),
    })
}

fn changed_ports(before: &Interfaces, after: &Interfaces, again: &[String]) -> Vec<String> {
    let mut known = before.iter();
    after
        .iter()
        .filter_map(|(id, spec)| {
            let old = known
                .next()
                .filter(|(key, _)| *key == id)
                .map(|(_, spec)| spec)
                .or_else(|| before.get(id));
            let same = old.is_some_and(|old| {
                Arc::ptr_eq(old, spec)
                    || old.inputs.keys().eq(spec.inputs.keys())
                        && old.outputs.keys().eq(spec.outputs.keys())
            });
            (!same || again.contains(id)).then(|| id.clone())
        })
        .collect()
}

fn layouts(
    doc: &mut Document,
    ids: Option<Vec<String>>,
    ticket: gemma::PreviewTicket,
    rate: Option<f64>,
) -> impl FnOnce(&mut Painter) -> Result<Previews, String> + Send + use<> {
    let nodes = doc.live.interfaces();
    let ids = match ids {
        Some(mut ids) => {
            ids.retain(|id| nodes.contains_key(id));
            ids
        }
        None => nodes.keys().cloned().collect(),
    };
    preview(doc, ids.into(), None, true, ticket, rate)
}

fn evaluate(
    doc: &mut Document,
    catalog: &mut Catalog,
    edit: Edit,
    mut start: Option<Starting>,
    play: &mut Option<(String, i64)>,
) -> Reply {
    let _span = gemma::profiler::span("edit");
    let (edit, insertion) = match edit {
        Edit::Insert(entry) => {
            let (edit, place) = *entry;
            (edit, Some((place, doc.graph.clone())))
        }
        edit => (edit, None),
    };
    let (edit, wires) = match edit {
        Edit::Plug(edit, wires) => (*edit, wires),
        edit => (edit, vec![]),
    };
    let checked = match &edit {
        Edit::Set { id, .. } | Edit::Action { id, .. } | Edit::Revert(id) => vec![id.clone()],
        Edit::Publish(Destination::Text(target), _) | Edit::ResetArgument(target) => {
            vec![target.node.clone()]
        }
        Edit::Reset(ids) => ids.clone(),
        Edit::Fit(fit) => fit.applied().into_iter().map(str::to_owned).collect(),
        _ => vec![],
    };
    let mut edited = Edited {
        checked,
        ..Default::default()
    };
    let passing = matches!(
        edit,
        Edit::Add(..)
            | Edit::AddTo(..)
            | Edit::Swap(..)
            | Edit::Wear(..)
            | Edit::Paste(_)
            | Edit::Fit(_)
            | Edit::Delete(_)
            | Edit::Radio(Radio::Air(_))
            | Edit::Variant(..)
            | Edit::Restore(_)
            | Edit::Refresh(_)
            | Edit::Travel(..)
            | Edit::GiveBack(_)
    );
    let before = passing.then(|| catalog.entries.clone());
    let mut changed = false;
    let result: Result<(), Refusal> = match edit {
        Edit::Package(action) => {
            let result = catalog.manage(&action);
            changed = matches!(action, Action::Move { .. }) && result.is_ok();
            edited.package = Some(Box::new((result, action.changes_files())));
            Ok(())
        }
        Edit::Transport(_) | Edit::Insert(_) | Edit::Plug(..) => unreachable!(),
        Edit::Ticks(hz) => {
            let mut graph = doc.graph.clone();
            graph.ticks = hz;
            doc.commit(graph)
        }
        Edit::Create(source, group) => {
            changed = true;
            let mut id = None;
            let place = super::catalog::Placement {
                group: group.as_deref(),
                added: &mut id,
            };
            catalog
                .publish(doc, Destination::New, source, Some(place))
                .map(|done| {
                    edited.added = id.map(|id| (id, Pos::default()));
                    edited.rewrite = done.map(Box::new);
                })
                .map_err(Refusal::from)
        }
        Edit::Publish(dest, source) => {
            changed = !matches!(dest, Destination::Text(_));
            let done = catalog.apply(doc, dest, source);
            done.map(|done| edited.rewrite = done.filter(Rewrite::changes).map(Box::new))
                .map_err(Refusal::from)
        }
        Edit::Trash(kind) => {
            changed = true;
            catalog.trash(doc, &kind).map_err(Refusal::from)
        }
        Edit::Add(kind, _) | Edit::AddTo(_, kind, _) | Edit::Swap(_, kind, _)
            if !catalog.entries.get(&kind).is_some_and(|t| t.listed) =>
        {
            #[cfg(test)]
            super::samples::expect(&kind);
            Err("The node changed while you placed it. Take it from the library again.".into())
        }
        Edit::Add(kind, p) => catalog
            .bring(doc, &kind)
            .map_err(Refusal::from)
            .and_then(|kind| doc.add(&kind))
            .map(|id| edited.added = Some((id, p))),
        Edit::AddTo(group, kind, p) => catalog
            .bring(doc, &kind)
            .map_err(Refusal::from)
            .and_then(|kind| doc.add_to(Some(&group), &kind))
            .map(|id| edited.added = Some((id, p))),
        Edit::Swap(id, kind, p) => catalog
            .bring(doc, &kind)
            .map_err(Refusal::from)
            .and_then(|kind| doc.swap(&id, &kind))
            .map(|id| edited.added = Some((id, p))),
        Edit::Wear(id, kind) => catalog
            .ensure(doc, &kind)
            .map_err(Refusal::from)
            .and_then(|()| doc.wear(&id, &kind)),
        Edit::Paste(paste) => paste
            .make(doc, catalog)
            .map(|new| edited.pasted = Some(Box::new(new)))
            .map_err(Refusal::from),
        Edit::Fit(fit) => fit
            .make(doc, catalog)
            .map(|new| edited.fitted = Some(Box::new(new)))
            .map_err(Refusal::from),
        Edit::GiveBack(brought) => {
            edited.returned = true;
            let done = catalog.give_back(doc, *brought);
            done.map_err(Refusal::from)
        }
        Edit::Reset(ids) => doc.reset(&ids),
        Edit::ResetArgument(target) => doc
            .change(
                &target.node,
                gemma::Deed {
                    free: vec![target.key],
                    values: Values::new(),
                    play: None,
                },
                None,
            )
            .map(|changed| edited.checked = changed),
        Edit::Delete(ids) => doc.delete(&ids),
        Edit::Mount(place) => doc.mount(place),
        Edit::Unmount { child, at } => doc
            .unmount(&child)
            .map(|()| edited.placed.push((child, at))),
        Edit::Reclip {
            child,
            inputs,
            outputs,
        } => doc.reclip(child, inputs, outputs),
        Edit::Connect(wire, end) => doc.join(wire, end),
        Edit::Disconnect(socket) => doc.disconnect(&socket.endpoint, socket.input),
        Edit::Close(socket) => doc
            .disconnect(&socket.endpoint, socket.input)
            .map(|()| edited.shut = Some(Box::new(socket))),
        Edit::OpenInput(group) => doc.open_input(group),
        Edit::RemoveInput(input) => doc.remove_input(&input),
        Edit::Group(ids, p, plugs, paper) => doc
            .group(&ids, &plugs, paper)
            .map(|id| edited.added = Some((id, p))),
        Edit::Paper(id, paper) => doc.repaper(&id, paper),
        Edit::Independent(id) => doc.independent(&id),
        Edit::RunApart(id, run) => doc.independent(&id).map(|()| run(&doc.graph)),
        Edit::Refresh(request) => request
            .apply(doc, catalog)
            .map(|layout| edited.switched = Some(layout)),
        Edit::Restore(request) => request.apply(doc, catalog).map(|(changed, layout)| {
            edited.checked = changed;
            edited.switched = layout;
        }),
        Edit::Variant(id, change, layout) => (|| {
            let specs = doc.interfaces(&doc.routes());
            let mut workspace = Workspace::capture(
                &doc.graph,
                &catalog.entries,
                &specs,
                &HashMap::new(),
                *layout,
            );
            workspace.brought = doc.untouched();
            let mut sheet = workspace.sheet();
            sheet.resources = workspace.resources;
            let sheet = match id {
                Some(id) => {
                    let spec = specs.get(&id).ok_or("That group is gone.")?;
                    let mut next = doc.next_id;
                    let mut fresh = |kind: &str| fresh_id(&doc.graph, kind, &mut next);
                    sheet.vary(&id, change, spec, &mut fresh, crate::peers::group_identity)?
                }
                None => sheet.setup(change, crate::peers::group_identity)?,
            };
            let mut next = Workspace::from(sheet);
            let next_id = next.resolve(doc, catalog)?;
            doc.keep_untouched(&next.graph, &mut next.brought);
            let mut applied = next.apply_resolved(doc, catalog, next_id)?;
            applied.layout.complete(&doc.graph);
            edited.switched = Some(Box::new(applied.layout));
            Ok(())
        })(),
        Edit::Ungroup(id) => doc.ungroup(&id),
        Edit::MoveCard {
            card,
            group,
            into,
            at,
        } => doc
            .move_card(&card, &group, into)
            .map(|()| edited.placed.push((card, at))),
        Edit::Rename(id, name) => doc.rename(&id, &name),
        Edit::AddPort(end) => doc
            .add_port(&end)
            .map(|new| edited.port = Some(Box::new(new))),
        Edit::RenamePort(port, name) => doc.rename_port(&port, &name),
        Edit::RemovePort(port) => doc.remove_port(&port),
        Edit::Radio(radio) => match radio {
            Radio::New(card) => doc
                .new_channel(card.as_ref())
                .map(|id| edited.channel = Some(id)),
            Radio::Tune(card, channel) => doc.tune(&card, &channel),
            Radio::Tell(name, channel) => doc.tell_channel(&name, *channel),
            Radio::Drop(id) => doc.drop_channel(&id),
            Radio::Air(mut air) => {
                let mut bring = |kind: &str| catalog.bring(doc, kind);
                let kinds = bring(&air.sender.0).and_then(|own| Ok((own, bring(&air.receiver)?)));
                kinds
                    .map_err(Refusal::from)
                    .and_then(|kinds| {
                        (air.sender.0, air.receiver) = kinds;
                        doc.make_wireless(*air)
                    })
                    .map(|new| edited.placed = new)
            }
            Radio::Wire(id) => doc.wire_channel(&id),
        },
        Edit::Revert(_) => match &start {
            Some(start) => doc.revert(start).map(|changed| edited.checked = changed),
            None => Ok(()),
        },
        Edit::Set { id, values, .. } => {
            let free = vec![];
            doc.change(
                &id,
                gemma::Deed {
                    values,
                    free,
                    play: None,
                },
                start.as_mut(),
            )
            .map(|changed| edited.checked = changed)
        }
        Edit::Action {
            id,
            name,
            event,
            source: _held,
        } => doc
            .live
            .ui_action(&id, &name, &event)
            .map_err(|error| Refusal {
                cards: vec![id.clone()],
                ..doc.failure(error)
            })
            .and_then(|deed| {
                *play = deed.play.map(|value| (id.clone(), value));
                doc.change(&id, deed, start.as_mut())
            })
            .map(|changed| {
                if !changed.is_empty() {
                    edited.checked = changed;
                }
            }),
        Edit::Travel(way, goal) => goal
            .map_or(Ok(vec![]), |goal| goal.reach(doc, catalog, &mut edited))
            .map(|settings| edited.checked = settings)
            .map_err(|error| format!("Could not {}. {error}", way.name().to_lowercase()).into()),
    };
    let result = result.and_then(|()| {
        let Some((mut place, before)) = insertion else {
            return Ok(());
        };
        if let Some(pasted) = &edited.pasted {
            place.bindings = pasted
                .cards
                .iter()
                .map(|node| gemma::Binding {
                    node: node.clone(),
                    ..Default::default()
                })
                .collect();
            place.order(&pasted.layout.places());
        } else {
            let added = edited.added.as_ref().map(|(id, _)| id.as_str());
            let fitted = || Some(edited.fitted.as_ref()?.arrival()?.0);
            place.bindings[0].node = added
                .or_else(fitted)
                .ok_or(super::document::NODE_GONE)?
                .to_owned();
        }
        if let Err(error) = doc.mount(place) {
            edited.added = None;
            edited.fitted = None;
            doc.commit(before)?;
            if let Some(pasted) = edited.pasted.take() {
                catalog.give_back(doc, pasted.brought)?;
            }
            return Err(error);
        }
        Ok(())
    });
    for wire in wires {
        let added = edited.added.as_ref().map(|(id, _)| &**id);
        let fitted = || Some(edited.fitted.as_ref()?.arrival()?.0);
        let card = added.or_else(fitted).filter(|_| result.is_ok());
        let cards = edited.fitted.as_ref().map(|fitted| fitted.cards());
        let cards = cards.unwrap_or_default();
        let seated = card.and_then(|card| match doc.plug(&wire, card, &cards) {
            Ok(end) => {
                if matches!(wire, WireSource::EmptyInput(_)) {
                    doc.keep_value(&end);
                }
                Some(end)
            }
            Err(refusal) => {
                doc.note = Some(Note::from(refusal.text));
                None
            }
        });
        let tuned = |id: &str| doc.live.interfaces()[id].tuned().next().is_some();
        let sends = |id: &str| {
            let mut nodes = doc.graph.nodes.iter();
            nodes.any(|node| node.id == id && node.kind == gemma::TRANSMITTER)
        };
        if let Some(card) = card.filter(|card| seated.is_some() && sends(card) && !tuned(card))
            && let Some((key, true)) = doc.live.interfaces()[card].wave()
        {
            _ = doc.new_channel(Some(&Target::new(card, key)));
        }
        edited
            .seated
            .get_or_insert_with(|| Box::new((wire, seated)));
    }
    changed &= result.is_ok();
    if let Some(before) = before {
        catalog.prune(doc);
        let same = |(a, b): (&Arc<_>, &Arc<_>)| Arc::ptr_eq(a, b);
        changed = before.len() != catalog.entries.len()
            || !before.values().zip(catalog.entries.values()).all(same);
    }
    edited.library = changed.then(|| catalog.entries.clone());
    edited.snapshot = Snapshot::new(doc, catalog);
    edited.note = doc.note.take().map(Box::new);
    if result.is_ok() {
        edited.start = start;
    }
    edited.error = result.err();
    Reply::Edited(edited)
}

type Replies = asynchronous::UnboundedSender<Reply>;
const MAX_PENDING: usize = 4096;

enum Origin {
    Scene(Paths, String),
    File(Box<file::Loaded>),
}

type Stage = (Document, Catalog);
type Next = Option<(Option<(Stage, Painter)>, Turn)>;

struct Turn {
    paths: Paths,
    revision: Revision,
    clock: Playback,
    stop: mpsc::Receiver<()>,
    replies: Replies,
    cards: Option<Arc<Cards>>,
}

impl Turn {
    fn reuse(&self, stage: Stage) -> Option<Stage> {
        let (mut doc, mut catalog) = stage;
        let from = catalog.sources.project.root.clone();
        let to = self.paths.root.real().ok()?;
        doc.admit(Graph::default()).ok()?;
        doc.live.move_to(&from, &to, true).ok()?;
        catalog.sources.move_to(&from, &to);
        let files = self.paths.read_again(&catalog.sources).ok()?;
        let same = files.runs_like(&catalog.sources);
        catalog.sources = files;
        same.then_some((Document::new(doc.live), catalog))
    }
}

struct Opened {
    doc: Document,
    catalog: Catalog,
    files: Sources,
    workspace: Result<Layout, String>,
    first_run: bool,
    warning: Option<String>,
}

fn fresh(
    paths: &Paths,
    show: impl Fn(Kinds),
) -> Result<(Stage, Sources, Option<String>), Box<dyn std::error::Error>> {
    let mut initial = paths.read()?;
    let mut opened = Catalog::open_showing(initial.clone(), show);
    if opened.is_err() && initial.misfits() {
        initial = paths.read()?;
        opened = Catalog::open(initial.clone());
    }
    let (stage, warning) = match opened {
        Ok(opened) => {
            initial.fits();
            (opened, None)
        }
        Err(error) => (shipped(&initial).ok_or(&*error)?, Some(error.clone())),
    };
    Ok((stage, initial, warning))
}

fn open(
    paths: &Paths,
    saved: Result<Option<Workspace>, String>,
    stage: Option<Stage>,
    show: impl Fn(Kinds),
) -> Result<Opened, Box<dyn std::error::Error>> {
    let ((mut doc, mut catalog), files, warning) = match stage {
        Some((doc, catalog)) => {
            let files = catalog.sources.clone();
            ((doc, catalog), files, None)
        }
        None => fresh(paths, show)?,
    };
    let first_run = matches!(saved, Ok(None));
    let workspace = saved.and_then(|saved| {
        let starter = || Some(Workspace::starter()).filter(|w| catalog.runs(&w.graph));
        let Some(workspace) = saved.or_else(starter) else {
            return Ok(Layout::default());
        };
        let applied = workspace.apply(&mut doc, &mut catalog)?;
        Ok(applied.layout)
    });
    Ok(Opened {
        doc,
        catalog,
        files,
        workspace,
        first_run,
        warning,
    })
}

fn live(mut next: Next, jobs: &mpsc::Receiver<Job>) {
    while let Some((stage, turn)) = next.take() {
        let replies = turn.replies.clone();
        next = run(turn, stage, jobs).unwrap_or_else(|error| {
            let _ = replies.unbounded_send(Reply::Failed(error.to_string()));
            next_turn(jobs.iter()).map(|turn| (None, *turn))
        });
    }
}

fn next_turn(mut jobs: impl Iterator<Item = Job>) -> Option<Box<Turn>> {
    jobs.find_map(|job| match job {
        Job::Take(turn) => Some(turn),
        _ => None,
    })
}

fn live_on(turn: Turn, requests: mpsc::Receiver<Job>) {
    thread::Builder::new()
        .name("gemma-js".into())
        .spawn(move || live(Some((None, turn)), &requests))
        .expect("start JavaScript worker");
}

fn run(
    turn: Turn,
    stage: Option<(Stage, Painter)>,
    jobs: &mpsc::Receiver<Job>,
) -> Result<Next, Box<dyn std::error::Error>> {
    let (stage, painter) = stage.unzip();
    let stage = stage.and_then(|stage| turn.reuse(stage));
    let show = |mut kinds: Kinds| {
        kinds.cards.clone_from(&turn.cards);
        let _ = turn.replies.unbounded_send(Reply::Kinds(Box::new(kinds)));
    };
    let Opened {
        mut doc,
        catalog,
        files,
        workspace,
        first_run,
        warning,
    } = open(&turn.paths, turn.revision.parse().clone(), stage, show)?;
    let Turn {
        paths,
        clock,
        stop,
        replies,
        cards,
        ..
    } = turn;
    let kept = cards.is_some_and(|cards| {
        let mut nodes = doc.live.interfaces().keys();
        nodes.all(|id| cards.displays.contains_key(id))
    });
    doc.live.profile_as(clock.owner);
    doc.windows = clock.windows.clone();
    let mut painter = painter.unwrap_or_default();
    replies.unbounded_send(Reply::Ready {
        first_run,
        controls: layouts(&mut doc, None, Default::default(), kept.then_some(1.))(&mut painter)
            .ok()
            .map(Box::new),
        workspace,
        note: doc.note.take(),
        warning,
        library: catalog.entries.clone(),
        snapshot: Snapshot::new(&doc, &catalog),
        interrupt: doc.live.interrupt_handle(),
    })?;
    watch(&paths, files, stop, &clock.visits, &replies)?;
    Ok(serve(doc, catalog, paths, jobs, &replies, clock, painter))
}

fn slumber(live: &mut LiveGraph, jobs: &mpsc::Receiver<Job>, later: &mut VecDeque<Job>) -> bool {
    loop {
        match jobs.recv() {
            Ok(Job::Wake) => return true,
            Ok(Job::Inspect(read)) => read(live),
            Ok(Job::Sleep | Job::News | Job::Landed | Job::Windows | Job::Ferry) => {}
            Ok(job) => later.push_back(job),
            Err(_) => return false,
        }
    }
}

fn watch(
    paths: &Paths,
    initial: Sources,
    stop: mpsc::Receiver<()>,
    visits: &Arc<AtomicU64>,
    replies: &Replies,
) -> std::io::Result<()> {
    let (events, paths, visits) = (replies.clone(), paths.clone(), visits.clone());
    let watch = move || {
        let away = || visits.load(Ordering::Relaxed) % 2 == 1;
        types::offer(&initial, true);
        paths.watch(Ok(initial), stop, away, |old, new| {
            new.into_iter().for_each(|new| types::offer(new, false));
            let checks = new
                .map(|files| Catalog::check_changes(old, files))
                .unwrap_or_default();
            events.unbounded_send(Reply::SourcesChanged(checks)).is_ok()
        });
    };
    let thread = thread::Builder::new().name("gemma-files".into());
    thread.spawn(watch).map(drop)
}

fn shipped(files: &Sources) -> Option<(Document, Catalog)> {
    let parts: [fn(&mut Sources); 3] = [
        |files| files.scripts = Arc::new(gemma::Scripts::embedded()),
        |files| files.ui = gemma::embedded_ui().into(),
        |files| files.prelude = gemma::embedded_prelude().into(),
    ];
    let with = |parts: &[fn(&mut Sources)]| {
        let mut files = files.clone();
        parts.iter().for_each(|part| part(&mut files));
        files
    };
    let mut tries = parts.chunks(1).chain([&parts[..]]).map(with);
    tries.find_map(|next| {
        Some(next)
            .filter(|next| next != files)
            .map(Catalog::open)?
            .ok()
    })
}

fn refreshed(doc: &Document, catalog: &Catalog, replacement: Option<Replacement>) -> Reply {
    Reply::Edited(Edited {
        library: Some(catalog.entries.clone()),
        snapshot: Snapshot::new(doc, catalog),
        replacement,
        ..Edited::default()
    })
}

pub struct Notice {
    pub word: &'static str,
    pub title: &'static str,
    pub reason: String,
    pub restore: bool,
}

impl Notice {
    pub fn new(word: &'static str, title: &'static str, reason: impl Into<String>) -> Self {
        Self {
            word,
            title,
            reason: reason.into(),
            restore: false,
        }
    }
}

struct Restart {
    owner: gemma::profiler::Owner,
    catalog: Catalog,
    graph: Graph,
    next_id: usize,
    brought: BTreeMap<String, String>,
    files: Sources,
    running: bool,
    rate: f64,
    devices: Devices,
    windows: Windows,
    visits: Arc<AtomicU64>,
    fleet: Option<Fleet>,
    ferry: Ferry,
}

impl Restart {
    fn run(mut self, paths: Paths, replies: &Replies) -> Result<(), Box<dyn std::error::Error>> {
        let saved = Parts::of(&self.graph, &self.brought, &self.catalog.entries, None);
        let doubtful = self.files.doubtful();
        let (mut doc, mut catalog) = Catalog::open(self.files)?;
        for (key, entry) in &catalog.entries {
            if let Some(rejected) = &entry.rejected
                && self.catalog.entries.values().any(|old| {
                    old.stem == *key && !old.rejected.as_ref().is_some_and(|r| r.placeholder)
                })
            {
                return Err(rejected.trace.to_string().into());
            }
        }
        doc.live.profile_as(self.owner);
        saved.restore(&mut doc, &mut catalog)?;
        if doubtful {
            doc.live.reset()?;
            doc.live.play_to(Duration::ZERO)?;
            layouts(&mut doc, None, Default::default(), None)(&mut Painter::default())?;
        }
        if !catalog.sources.current()
            || !paths
                .read_again(&catalog.sources)?
                .runs_like(&catalog.sources)
        {
            replies.unbounded_send(Reply::ReloadStatus(None))?;
            return Ok(());
        }
        doc.next_id = self.next_id;
        doc.windows = self.windows;
        catalog.sources.fits();
        self.catalog = catalog;
        let (jobs, requests) = line();
        heed(&self.devices, &doc.windows, &jobs);
        self.ferry.on_news(wake(&jobs, || Job::Ferry));
        let replacement = Replacement {
            jobs,
            interrupt: doc.live.interrupt_handle(),
        };
        replies.unbounded_send(refreshed(&doc, &self.catalog, Some(replacement)))?;
        let mut clock = Playback::new(Instant::now());
        clock.owner = self.owner;
        clock.devices = Some(self.devices);
        clock.visits = self.visits;
        (clock.fleet, clock.ferry) = (self.fleet, self.ferry);
        clock.ferry.rerun();
        clock.status.running = self.running;
        clock.status.rate = self.rate;
        clock.status.speed = if self.running { self.rate } else { 0. };
        let next = serve(
            doc,
            self.catalog,
            paths,
            &requests,
            replies,
            clock,
            Painter::default(),
        );
        live(next, &requests);
        Ok(())
    }
}

fn refused(files: &Sources, error: String) -> Reply {
    if files.misfits() {
        Reply::ReloadAgain(Checks::new())
    } else {
        Reply::ReloadStatus(Some(error))
    }
}

fn line() -> (Arc<mpsc::Sender<Job>>, mpsc::Receiver<Job>) {
    let (jobs, requests) = mpsc::channel();
    (Arc::new(jobs), requests)
}

fn wake(jobs: &Arc<mpsc::Sender<Job>>, job: fn() -> Job) -> impl Fn() + Send + use<> {
    let jobs = Arc::downgrade(jobs);
    move || {
        if let Some(jobs) = jobs.upgrade() {
            let _ = jobs.send(job());
        }
    }
}

fn listen(interrupt: &gemma::Interrupt, jobs: &Arc<mpsc::Sender<Job>>) {
    interrupt.on_ready(wake(jobs, || Job::News));
    interrupt.on_landed(wake(jobs, || Job::Landed));
}

fn heed(devices: &Devices, windows: &Windows, jobs: &Arc<mpsc::Sender<Job>>) {
    devices.on_news(wake(jobs, || Job::News));
    windows.on_news(wake(jobs, || Job::Windows));
    let devices = devices.clone();
    windows.on_pointer(move |at, buttons, size, wheel| {
        devices.point(at, buttons, size);
        if wheel != 0. {
            devices.wheel(wheel);
        }
    });
}

fn cargo(
    file: PathBuf,
    groups: std::collections::BTreeSet<String>,
    nodes: std::collections::BTreeSet<String>,
    doc: &mut Document,
    catalog: &Catalog,
) -> (crate::peers::Buttons, crate::peers::Plan) {
    let library = catalog.entries.clone();
    let specs = doc.live.interfaces();
    let workspace = Workspace::capture(
        &doc.graph,
        &library,
        specs,
        &HashMap::new(),
        Layout::default(),
    );
    let mut buttons = BTreeMap::new();
    for id in &nodes {
        for (name, value) in &specs[id].config {
            if let Some(value) = value.as_bool() {
                buttons.insert((id.clone(), name.clone()), value);
            }
        }
    }
    let part = Portion {
        nodes,
        groups,
        specs: specs.clone(),
    };
    let kept = doc
        .live
        .inventory_for(&part.nodes)
        .map_err(|error| error.to_string());
    let sources = catalog.sources.clone();
    (
        buttons,
        Box::new(move || {
            let parcel = Parcel::pack(
                &file,
                &sources,
                &library,
                workspace,
                (kept?, vec![]),
                Some(&part),
            )?;
            Goods::of(parcel).map_err(|error| error.to_string())
        }),
    )
}

fn serve(
    mut doc: Document,
    mut catalog: Catalog,
    mut paths: Paths,
    jobs: &mpsc::Receiver<Job>,
    replies: &Replies,
    mut clock: Playback,
    mut painter: Painter,
) -> Next {
    clock.windows = doc.windows.clone();
    if let Err(error) = doc.live.reset() {
        clock.fault(error.to_string());
    }
    type Paint = Box<dyn FnOnce(&mut Painter) -> Option<Reply> + Send>;
    let (paint, frames) = mpsc::channel::<Paint>();
    let draw_layout = |doc: &mut Document, ids, ticket, sampled, rate| {
        let pending = layouts(doc, ids, ticket, rate);
        touch::leave_round(true);
        paint.send(Box::new(move |painter| {
            Some(Reply::Layout {
                result: pending(painter),
                sampled,
            })
        }))
    };
    let decoded = replies.clone();
    let easel = thread::Builder::new()
        .name("gemma-preview".into())
        .spawn(move || {
            for finish in frames {
                if let Some(reply) = finish(&mut painter)
                    && decoded.unbounded_send(reply).is_err()
                {
                    break;
                }
            }
            painter
        })
        .expect("start preview renderer");
    let mut ticks = doc.live.ticks();
    let mut evaluate_plan = true;
    let mut report_due = Instant::now();
    let mut play = None;
    let mut check_show = clock.alone == Some("play");
    let mut structural_layout = true;
    let mut notified = false;
    let mut asked = vec![];
    let mut portraits: VecDeque<(Vec<String>, mpsc::Sender<_>)> = VecDeque::new();
    let mut poses: Vec<(u32, bool, mpsc::Sender<_>)> = vec![];
    let mut albums: VecDeque<Album> = VecDeque::new();
    let mut taken = None;
    let (mut tired, mut later) = (false, VecDeque::new());
    doc.tend_windows();
    let (mut windows, mut starts) = (Value::Null, 0);
    loop {
        touch::leave_round(false);
        loop {
            let wanted = doc.windows.wants();
            let waits = starts == doc.live.starts()
                || clock.shows_in(Instant::now()) != Some(Duration::ZERO);
            if wanted == windows && waits && !doc.windows.left_out() {
                break;
            }
            match doc.live.windows(&wanted) {
                Ok(files) => doc.windows.give(&wanted, files),
                Err(error) => clock.fault(error.to_string()),
            }
            (windows, starts) = (wanted, doc.live.starts());
        }
        while let Some((nodes, picture)) = portraits.pop_front() {
            let taken = doc.live.picture(&nodes);
            let taken = taken.unwrap_or(Poll::Ready(None));
            if let Poll::Ready(taken) = taken {
                let _ = picture.send(taken);
            } else {
                portraits.push_front((nodes, picture));
                break;
            }
        }
        poses.retain(|(pose, late, still)| {
            let taken = doc.live.photo(*pose);
            let Poll::Ready(picture) = taken.unwrap_or(Poll::Ready(None)) else {
                return true;
            };
            let late = *late;
            let _ = still.send(Still { picture, late });
            false
        });
        if doc.live.retuned() {
            let _ = replies.unbounded_send(Reply::SourcesChanged(Checks::new()));
        }
        if tired
            && !clock.ferry.busy()
            && !doc.windows.play()
            && portraits.is_empty()
            && poses.is_empty()
            && albums.is_empty()
        {
            tired = false;
            clock.sleep(&mut doc.live);
            if !slumber(&mut doc.live, jobs, &mut later) {
                break;
            }
            clock.wake(&mut doc.live);
        }
        if evaluate_plan {
            report_due = Instant::now();
        }
        if clock.ferry.busy()
            && let Some(fleet) = &clock.fleet
        {
            fleet.check_move();
        }
        if evaluate_plan && let Some(fleet) = &clock.fleet {
            fleet.reconcile(&doc.graph);
        }
        if clock.ferry.busy()
            && let Some(fleet) = &clock.fleet
            && doc.windows.hold_screens(fleet.holding())
        {
            doc.tend_windows();
        }
        if clock.ferry.busy() && (evaluate_plan || clock.ferry.regrouped()) {
            match clock.ferry.divide(&doc.graph, &mut doc.live) {
                Ok(moved) => evaluate_plan |= moved,
                Err(error) => clock.fault(error.to_string()),
            }
            if let Some(fleet) = &clock.fleet {
                fleet.pages(|group| {
                    crate::page::browser::Draft::capture(
                        group,
                        &doc.graph,
                        &doc.live,
                        &catalog.sources.project,
                        |kind| {
                            catalog
                                .sources
                                .path(catalog.entries.get(kind).map_or(kind, |entry| &entry.stem))
                        },
                    )
                });
                fleet.load(play.take(), |file, groups, nodes| {
                    cargo(file, groups, nodes, &mut doc, &catalog)
                });
            }
            clock.ferry.borders(&mut doc.live);
            if let Some(screens) = clock.ferry.returning()
                && !screens.is_empty()
            {
                let monitors = doc
                    .monitors()
                    .into_iter()
                    .filter(|(id, _)| screens.contains(*id))
                    .map(|(id, monitor)| (id.to_owned(), monitor.to_owned()))
                    .collect();
                doc.windows.stage(monitors, |_| {});
            }
            if let Some(lender) = clock.lender.clone() {
                let screens = doc
                    .monitors()
                    .into_iter()
                    .filter(|(id, _)| clock.screens.contains(*id));
                let screens = screens.map(|(node, monitor)| (node.to_owned(), monitor.to_owned()));
                let screens: BTreeMap<_, _> = screens.collect();
                let owners: std::collections::BTreeSet<_> = screens
                    .keys()
                    .map(|id| doc.live.routes().owner(id).to_owned())
                    .collect();
                lender.report(|report| report.screens.clear());
                doc.windows.stage(screens, move |end| {
                    if let Err(error) = end {
                        lender.report(|report| {
                            report.screens = owners
                                .into_iter()
                                .map(|owner| (owner, error.clone()))
                                .collect()
                        });
                    }
                });
            }
            doc.tend_windows();
        }
        let wake = !clock.progress.active() && doc.live.shows_clock() || doc.live.restarted();
        if evaluate_plan || wake {
            if ticks != doc.live.ticks() {
                ticks = doc.live.ticks();
                clock.restart(Instant::now());
                clock.ferry.rerun();
            }
            structural_layout |= evaluate_plan;
            let at = clock.target(Instant::now());
            if let Err(error) = clock.advance(&mut doc.live, at) {
                clock.fault(error);
            }
            evaluate_plan = false;
        }
        if check_show && clock.progress.tick.is_some() {
            check_show = false;
            let show = super::parcel::presentation(
                &catalog.sources.project,
                &doc.graph,
                clock.progress.presents,
            );
            if let Err(message) = show.check("play") {
                doc.windows.end(Err(message.into()));
                break;
            }
        }
        if let Some(command) = clock.alone {
            play::say_webcams(&mut doc.live, command);
            for load in doc.live.asked().to_vec() {
                let _ = doc.live.allow(&load.address, true);
            }
        } else if asked != doc.live.asked() {
            asked = doc.live.asked().to_vec();
            if replies.unbounded_send(Reply::Asked(asked.clone())).is_err() {
                break;
            }
        }
        for (node, key, value) in doc.live.taken() {
            let _ = replies.unbounded_send(Reply::Learned {
                target: Target { node, key },
                value,
                asked: false,
            });
        }
        let sent = clock.sent(&mut doc.live);
        if !sent.is_empty() && replies.unbounded_send(Reply::Sent(sent)).is_err() {
            break;
        }
        let now = Instant::now();
        let wait = clock.sleep_until_next(now);
        let look = clock.sleep_until_look(now);
        let shows = clock.shows_in(now).filter(|_| starts != doc.live.starts());
        let room = wait.into_iter().chain(look).chain(shows).min();
        let develops = !portraits.is_empty() || !poses.is_empty() || !albums.is_empty();
        let developing = develops.then_some(DEVELOPING);
        clock.account();
        let report_later = clock.lender.is_some() && !clock.progress.pending && now < report_due;
        if let Some(lender) = &clock.lender
            && now >= report_due
            && !clock.progress.pending
        {
            report_due = now + Duration::from_millis(500);
            let faults = doc.live.faults().unwrap_or_default();
            let mut problems = BTreeMap::new();
            for node in &doc.graph.nodes {
                if !doc.live.runs(&node.id) {
                    continue;
                }
                let kind = &catalog.entries[&node.kind];
                let fault = kind
                    .rejected
                    .as_ref()
                    .map(|r| &*r.trace)
                    .or_else(|| faults.get(&node.id).map(String::as_str));
                if let Some(message) = fault {
                    let owner = doc.live.routes().owner(&node.id);
                    problems
                        .entry(owner.to_owned())
                        .or_insert_with(|| super::problem(message));
                }
            }
            let presented = doc.windows.presented();
            lender.report(|report| {
                report.problems = problems;
                report.presented = presented;
            });
        }
        if !clock.progress.pending
            && clock.ferry.returning().is_some()
            && doc.live.faults().is_ok_and(|faults| {
                !faults
                    .keys()
                    .any(|id| doc.live.routes().owner(id).is_empty())
            })
            && let Err(error) = clock.ferry.started(None, doc.windows.presented())
        {
            clock.fault(error);
        }
        let pending_report = report_later.then(|| report_due.saturating_duration_since(now));
        let wait = room
            .into_iter()
            .chain(developing)
            .chain(pending_report)
            .min();
        let job = if let Some(job) = later.pop_front() {
            job
        } else if let Some(wait) = wait {
            match jobs.recv_timeout(wait) {
                Ok(job) => job,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    let now = Instant::now();
                    let due = look.is_some() || clock.due(now);
                    let result = if due {
                        clock.play(&mut doc.live, now)
                    } else {
                        Ok(false)
                    };
                    let changed = result.unwrap_or_else(|e| {
                        clock.fault(e);
                        true
                    });
                    if changed && !notified {
                        if replies.unbounded_send(Reply::SimulationDue).is_err() {
                            break;
                        }
                        notified = true;
                    }
                    if let Some(album) = albums.front_mut() {
                        let next = clock.sleep_until_next(Instant::now());
                        let room = next.map_or(PIECE, |next| next.saturating_sub(SPARE).min(PIECE));
                        if album.due(room) && !album.turn(&mut doc.live, Some(room)) {
                            albums.pop_front();
                        }
                    }
                    continue;
                }
            }
        } else if let Ok(job) = jobs.recv() {
            job
        } else {
            break;
        };
        let frame = matches!(job, Job::Frame(..));
        let superseded = || match &job {
            Job::Frame(.., current) | Job::Layout(.., current) => current.strong_count() == 0,
            _ => false,
        };
        match &job {
            Job::Edit(_, Edit::Transport(_), ..) => {}
            Job::Edit(..) | Job::Restore(..) | Job::CommitUi(..) | Job::Move(..) => albums.clear(),
            _ => {}
        }
        if let Job::Edit(.., touch, _) = &job {
            doc.touch = doc.touch.max(*touch);
        }
        let at = match &job {
            Job::Ask(_) if clock.lender.is_some() => Some(Instant::now()),
            Job::Take(_)
            | Job::Picture(..)
            | Job::Photo(..)
            | Job::Cards(_)
            | Job::Ask(_)
            | Job::Inspect(_)
            | Job::Browse(_)
            | Job::Refusal(..)
            | Job::News
            | Job::Landed
            | Job::Windows
            | Job::Ferry
            | Job::Hold(_)
            | Job::Unfold(_)
            | Job::Sleep
            | Job::Wake
            | Job::Edit(
                _,
                Edit::Transport(Command::Reset | Command::Rehearse { .. } | Command::Overflow),
                ..,
            ) => None,
            Job::Edit(at, ..) => Some(*at),
            _ => Some(Instant::now()),
        };
        if let Some(at) = at.filter(|&at| clock.due(at) && !superseded()) {
            let result = match &job {
                Job::Edit(_, edit, ..) if edit.changes_graph() => {
                    clock.before_edit(&mut doc.live, at)
                }
                _ => clock.play(&mut doc.live, at),
            };
            let changed = result.unwrap_or_else(|e| {
                clock.fault(e);
                true
            });
            if changed && !notified && !frame {
                if replies.unbounded_send(Reply::SimulationDue).is_err() {
                    break;
                }
                notified = true;
            }
        }
        if let Job::Frame(FrameRequest { round, .. }, ..) | Job::Layout(_, _, round, _) = &job {
            touch::take_round(*round, "engine thread: cards");
        }
        let reply = if superseded() {
            let message = "A graph edit replaced this preview.".into();
            if frame {
                Reply::Frame(Err(message))
            } else {
                Reply::Layout {
                    result: Err(message),
                    sampled: false,
                }
            }
        } else if let Job::Take(turn) = job {
            taken = Some(turn);
            break;
        } else if let Job::Picture(nodes, picture) = job {
            portraits.push_back((nodes, picture));
            continue;
        } else if let Job::Photo(from, still) = job {
            match doc.live.pose(&from).unwrap_or_default() {
                (Some(pose), late) => poses.push((pose, late, still)),
                (None, late) => {
                    let _ = still.send(Still {
                        picture: None,
                        late,
                    });
                }
            }
            continue;
        } else if let Job::Cards(page) = job {
            let now = Instant::now();
            albums.push_back(Album {
                left: doc.live.interfaces().keys().cloned().collect(),
                page,
                begun: false,
                moved: now,
                turned: now,
            });
            continue;
        } else if let Job::Play(press) = job {
            if let Err(error) = clock.heed(&mut doc.live) {
                clock.fault(error);
            } else if clock.ferry.state().run == press.run {
                match doc.live.play_press(&press.node, press.value) {
                    Ok(()) => {
                        if let Err(error) = clock.heed(&mut doc.live) {
                            clock.fault(error);
                        }
                    }
                    Err(error) => clock.fault(error.to_string()),
                }
            }
            continue;
        } else if let Job::Freeze(freeze) = job {
            clock.tend(&mut doc.live);
            if freeze(&mut doc.live) {
                break;
            }
            continue;
        } else if let Job::Ask(ask) | Job::Inspect(ask) = job {
            ask(&mut doc.live);
            continue;
        } else if let Job::Refusal(wire, end, told) = job {
            let _ = told.send(doc.refusal(wire, end));
            continue;
        } else if let Job::Browse(requests) = job {
            let catalog = catalog.clone();
            let thread = thread::Builder::new().name("gemma-library".into());
            drop(thread.spawn(move || study(catalog, requests)));
            continue;
        } else if let Job::Hold(node) = job {
            if node.is_none() {
                doc.live.release_card(doc.held.as_deref());
            }
            doc.held = node;
            continue;
        } else if let Job::Unfold(popup) = job {
            doc.popup = popup;
            continue;
        } else if let Job::Sleep = job {
            tired = true;
            continue;
        } else if let Job::Wake = job {
            tired = false;
            clock.tend(&mut doc.live);
            continue;
        } else if let Job::Ferry = job {
            let changed = clock.heed(&mut doc.live).unwrap_or_else(|e| {
                clock.fault(e);
                true
            });
            if changed && !notified {
                if replies.unbounded_send(Reply::SimulationDue).is_err() {
                    break;
                }
                notified = true;
            }
            continue;
        } else if let Job::Landed = job {
            if let Some(pending) = doc.live.landed()
                && paint
                    .send(Box::new(move |painter| {
                        Some(Reply::Landed(present(painter, pending, None)))
                    }))
                    .is_err()
            {
                break;
            }
            continue;
        } else if let Job::News | Job::Windows = job {
            let changed = clock.progress.next.is_none() && {
                let at = clock.target(Instant::now());
                clock.advance(&mut doc.live, at).unwrap_or_else(|e| {
                    clock.fault(e);
                    true
                })
            };
            let news = match job {
                Job::Windows if notified => Reply::Nudge,
                Job::News if notified || !changed => continue,
                _ => Reply::SimulationDue,
            };
            if replies.unbounded_send(news).is_err() {
                break;
            }
            notified = true;
            continue;
        } else if let Job::Edit(at, Edit::Transport(command), .., round) = job {
            touch::take_round(round, "engine thread: play or pause");
            let late = clock.command(&mut doc.live, command, at);
            let late = late.unwrap_or_else(|error| {
                clock.fault(error);
                None
            });
            evaluate_plan = false;
            Reply::Transport(clock.status.clone(), late.map(Note::from))
        } else if let Job::Frame(request, ticket, _) = job {
            notified = false;
            structural_layout = false;
            doc.faces = request.faces;
            doc.density = request.density;
            let rate = clock.pace();
            if clock.ferry.busy()
                && let Some(fleet) = &clock.fleet
            {
                let screen = screen(&doc, rate);
                fleet.look(
                    &mut doc.live,
                    request.view,
                    &request.visible,
                    request.inspect.as_ref(),
                    &screen,
                );
            }
            doc.live.show_channels(request.channels);
            doc.live.leave(request.later);
            let pending = preview(
                &mut doc,
                request.visible,
                request.inspect,
                false,
                ticket,
                rate,
            );
            let status = clock.status.clone();
            let finish = move |painter: &mut Painter| {
                let frame = pending(painter).map(|previews| (previews, status));
                Some(Reply::Frame(frame))
            };
            touch::leave_round(true);
            if paint.send(Box::new(finish)).is_err() {
                break;
            }
            continue;
        } else if let Job::Restore(revision, file, update) = job {
            let result = revision
                .parse()
                .clone()
                .and_then(|saved| saved.ok_or_else(|| "Missing project".to_owned()))
                .and_then(|workspace| {
                    match &file {
                        Some(file) => workspace.belongs(file, &catalog.sources.project.root)?,
                        None => doc.admit(Graph::default())?,
                    }
                    workspace.apply(&mut doc, &mut catalog)
                });
            if let Some(update) = update {
                match &result {
                    Ok(_) => {
                        clock.apply(update);
                        evaluate_plan = true;
                    }
                    Err(error) => {
                        let _ = update.applied.try_send(Err(error.clone()));
                    }
                }
            }
            match result {
                Ok(applied) if !applied.graph_changed => Reply::Canvas(applied.layout),
                Ok(applied) => {
                    if clock.alone.is_none() {
                        doc.windows.close();
                    }
                    doc.tend_windows();
                    clock.held = file.is_none();
                    evaluate_plan = true;
                    let pending = layouts(&mut doc, None, Default::default(), None);
                    let library = catalog.entries.clone();
                    let snapshot = Snapshot::new(&doc, &catalog);
                    let note = doc.note.take().map(Box::new);
                    if paint
                        .send(Box::new(move |painter| {
                            let (controls, error) = match pending(painter) {
                                Ok(controls) => (controls, None),
                                Err(error) => (Previews::default(), Some(error.into())),
                            };
                            Some(Reply::Edited(Edited {
                                layout: Some((applied.layout, Box::new(controls))),
                                library: Some(library),
                                snapshot,
                                note,
                                error,
                                ..Edited::default()
                            }))
                        }))
                        .is_err()
                    {
                        break;
                    }
                    continue;
                }
                Err(error) => Reply::RestoreFailed(error),
            }
        } else if let Job::Reload(mut checks) = job {
            let files = match checks.files.take() {
                Some(files) => Ok(Arc::unwrap_or_clone(files)),
                None => paths.read_again(&catalog.sources),
            };
            match files {
                Err(error) => Reply::ReloadStatus(Some(error)),
                Ok(files)
                    if files.project.root != catalog.sources.project.root || !files.current() =>
                {
                    Reply::ReloadStatus(None)
                }
                Ok(files)
                    if !checks.held.is_empty()
                        && checks.needs_restart(&files, &catalog.sources) =>
                {
                    Reply::ReloadStatus(None)
                }
                Ok(files)
                    if !checks.anew
                        && files.runs_like(&catalog.sources)
                        && !catalog.entries.values().any(|entry| {
                            !entry.listed && files.nodes.contains_key(&entry.stem)
                        }) =>
                {
                    files.fits();
                    catalog.sources = files;
                    let graph = doc.graph.clone();
                    match doc.live.stale().then(|| doc.recode(&graph)) {
                        Some(Ok(())) => {
                            evaluate_plan = true;
                            refreshed(&doc, &catalog, None)
                        }
                        Some(Err(error)) => Reply::ReloadStatus(Some(doc.failure(error).into())),
                        None => Reply::ReloadStatus(None),
                    }
                }
                Ok(files) if checks.needs_restart(&files, &catalog.sources) => {
                    let restart = Restart {
                        owner: clock.owner,
                        catalog: catalog.clone(),
                        graph: doc.graph.clone(),
                        next_id: doc.next_id,
                        brought: doc.untouched(),
                        files,
                        running: clock.status.running,
                        rate: clock.status.rate,
                        devices: clock.devices.clone().unwrap_or_else(|| Devices::new(false)),
                        windows: doc.windows.clone(),
                        visits: clock.visits.clone(),
                        fleet: clock.fleet.clone(),
                        ferry: clock.ferry.clone(),
                    };
                    let events = replies.clone();
                    let new_paths = paths.clone();
                    let files = restart.files.clone();
                    match thread::Builder::new()
                        .name("gemma-js".into())
                        .spawn(move || {
                            if let Err(e) = restart.run(new_paths, &events) {
                                let _ = events.unbounded_send(refused(&files, e.to_string()));
                            }
                        }) {
                        Ok(_) => continue,
                        Err(e) => Reply::ReloadStatus(Some(e.to_string())),
                    }
                }
                Ok(files) if catalog.ui_only(&files, &checks) => {
                    let check = catalog.prepare_ui(&mut doc, files.clone(), checks);
                    if paint
                        .send(Box::new(move |_| {
                            Some(match check() {
                                Ok(Err(checks)) => Reply::ReloadAgain(checks),
                                Ok(Ok((library, port_cap, displays))) => Reply::Ui {
                                    library,
                                    port_cap,
                                    displays,
                                    files: Box::new(files),
                                },
                                Err(e) => refused(&files, e),
                            })
                        }))
                        .is_err()
                    {
                        break;
                    }
                    continue;
                }
                Ok(files) => match catalog.reload_checked(&mut doc, files.clone(), &checks) {
                    Ok(()) => {
                        files.fits();
                        evaluate_plan = true;
                        doc.tend_windows();
                        refreshed(&doc, &catalog, None)
                    }
                    Err(e) => refused(&files, e),
                },
            }
        } else if let Job::Move(from, to, copied, left, stop) = job {
            evaluate_plan |= clock.ferry.busy();
            paths.root = moved(&paths.root, &from, &to);
            catalog.sources.move_to(&from, &to);
            let told = doc
                .live
                .move_to(&from, &to, copied)
                .map_err(|e| e.to_string());
            let watch = watch(
                &paths,
                catalog.sources.clone(),
                stop,
                &clock.visits,
                replies,
            );
            if let Err(error) = told.and(watch.map_err(|e| e.to_string())) {
                clock.fault(error);
            }
            for (id, values) in left {
                if let Err(refusal) = doc.set(&id, values) {
                    clock.fault(String::from(refusal));
                }
            }
            Reply::Edited(Edited {
                moved: Some(Box::new((from, to))),
                snapshot: Snapshot::new(&doc, &catalog),
                ..Edited::default()
            })
        } else if let Job::CommitUi(library, port_cap, files) = job {
            match doc.live.install_ui(&files.ui) {
                Ok(()) => {
                    files.fits();
                    catalog.entries = library;
                    catalog.port_cap = port_cap;
                    catalog.sources = *files;
                    continue;
                }
                Err(e) => refused(&files, e.to_string()),
            }
        } else if let Job::Layout(ids, ticket, ..) = job {
            if draw_layout(&mut doc, ids, ticket, !structural_layout, clock.pace()).is_err() {
                break;
            }
            continue;
        } else {
            let Job::Edit(at, edit, start, draw, ticket, _, round) = job else {
                unreachable!()
            };
            touch::take_round(round, "engine thread: change");
            let travel = matches!(edit, Edit::Travel(..));
            let immediate = edit.changes_graph() && clock.pace().is_some();
            let mut setting = edit.setting();
            let known = doc.live.interfaces().clone();
            let refits = edit.refits();
            let interrupt = doc.live.interrupt_handle();
            let mut reply =
                interrupt.job(|| evaluate(&mut doc, &mut catalog, edit, start, &mut play));
            doc.tend_windows();
            setting |= travel
                && matches!(&reply, Reply::Edited(Edited { checked, .. }) if !checked.is_empty());
            if matches!(reply, Reply::Edited(Edited { error: None, .. })) {
                evaluate_plan = true;
            }
            let again = match &reply {
                Reply::Edited(Edited { checked, .. }) if refits => checked.as_slice(),
                _ => &[],
            };
            let other = if immediate && !setting {
                vec![]
            } else {
                changed_ports(&known, doc.live.interfaces(), again)
            };
            let early = evaluate_plan && !other.is_empty() && ticks == doc.live.ticks();
            if early && let Some(fleet) = &clock.fleet {
                fleet.reconcile(&doc.graph);
            }
            if (setting || early) && !clock.ferry.busy() {
                structural_layout = !setting;
                if early {
                    report_due = Instant::now();
                }
                let target = clock.target(at);
                if let Err(error) = clock.advance(&mut doc.live, target) {
                    clock.fault(error);
                }
                evaluate_plan = false;
            }
            if other.is_empty()
                && let Some(ids) = draw
                && let Reply::Edited(edited) = &mut reply
                && edited.error.is_none()
                && edited.checked.iter().all(|id| ids.contains(id))
            {
                edited.drawing = true;
                if replies.unbounded_send(reply).is_err()
                    || draw_layout(
                        &mut doc,
                        Some(ids),
                        ticket,
                        !structural_layout,
                        clock.pace(),
                    )
                    .is_err()
                {
                    break;
                }
                continue;
            }
            if !other.is_empty() {
                let pending = layouts(&mut doc, Some(other), ticket, None);
                let reply = Arc::new(Mutex::new(Some(reply)));
                let (late, sender) = (reply.clone(), replies.clone());
                let finish = move |painter: &mut Painter| {
                    let waits = reply.lock().unwrap().is_some();
                    let shown = waits.then(|| pending(painter));
                    let mut reply = reply.lock().unwrap().take()?;
                    if let (Reply::Edited(Edited { faces, basis, .. }), Some(Ok(previews))) =
                        (&mut reply, shown)
                    {
                        *faces = previews.displays;
                        *basis = previews.basis;
                    }
                    Some(reply)
                };
                touch::leave_round(true);
                if paint.send(Box::new(finish)).is_err() {
                    break;
                }
                thread::spawn(move || {
                    thread::sleep(FACE_PATIENCE);
                    if let Some(reply) = late.lock().unwrap().take() {
                        let _ = sender.unbounded_send(reply);
                    }
                });
                continue;
            }
            reply
        };
        touch::leave_round(false);
        if replies.unbounded_send(reply).is_err() {
            break;
        }
    }
    albums
        .iter_mut()
        .for_each(|album| album.fill(&mut doc.live));
    drop((paint, clock));
    if taken.is_none() && replies.is_closed() {
        taken = next_turn(later.into_iter().chain(jobs.iter()));
    }
    let turn = taken?;
    let stage = easel.join().ok().map(|painter| ((doc, catalog), painter));
    Some((stage, *turn))
}

#[derive(PartialEq)]
enum State {
    Starting,
    Waiting,
    Reloading,
    Restoring,
    Idle,
    Editing,
    Mounting,
    Connecting(WireSource, Endpoint),
    Disconnecting,
    Adding(Option<String>, String, Option<Arc<Saved>>, Pos),
    Publishing,
    Managing,
    Cancelling,
    Validating,
    Rendering,
    Resting,
    Stopped,
}

struct Refresh {
    changes: u32,
    visible: Arc<[String]>,
    asked: Instant,
    whole: bool,
    done: Instant,
    cost: Duration,
}

impl Refresh {
    fn ask(&mut self, whole: bool) {
        self.asked = Instant::now();
        self.whole = whole;
    }

    fn owed(&self) -> bool {
        self.changes >= 4
    }

    fn arrive(&mut self) {
        self.changes = 0;
        if std::mem::take(&mut self.whole) {
            self.done = Instant::now();
            self.cost = self.done - self.asked;
        }
    }

    fn due(&self) -> bool {
        self.done.elapsed() >= self.cost
    }
}

#[derive(Default)]
struct Retry {
    count: u32,
    at: Option<Instant>,
}

impl Retry {
    const PAUSE: Duration = Duration::from_millis(100);
    const MOST: u32 = 5;

    fn ask(&mut self) {
        let pause = Self::PAUSE * 2_u32.pow(self.count);
        self.at = (self.count < Self::MOST).then(|| Instant::now() + pause);
        self.count = Self::MOST.min(self.count + 1);
    }

    fn due(&mut self) -> bool {
        self.at.take_if(|at| *at <= Instant::now()).is_some()
    }
}

struct Wait {
    round: u64,
    until: Instant,
}

pub struct Pace {
    pub near: HashSet<String>,
    pub whole: bool,
    round: u64,
    count: f32,
    changing: HashMap<String, Wait>,
}

impl Default for Pace {
    fn default() -> Self {
        Self {
            near: HashSet::new(),
            whole: false,
            round: 0,
            count: f32::INFINITY,
            changing: HashMap::new(),
        }
    }
}

impl Pace {
    const FRAME: Duration = Duration::from_millis(8);
    const QUIET: Duration = Duration::from_millis(500);
    const LEAST: f32 = 4.;

    fn span(&self) -> Duration {
        let near = self.near.iter().any(|id| self.changing.contains_key(id));
        Self::FRAME * if near { 1 } else { 2 }
    }

    fn arrive(&mut self, looked: HashMap<String, bool>, took: Duration, now: Instant) {
        let made = looked.values().filter(|made| **made).count() as f32;
        let span = self.span();
        if made > 0. && (took > span || made > self.count / 2.) {
            let fits = made * span.div_duration_f32(took);
            let old = Some(self.count).filter(|count| count.is_finite());
            let old = old.unwrap_or(fits);
            self.count = fits.clamp(old / 2., 2. * old).max(Self::LEAST);
        }
        self.round += 1;
        self.changing
            .retain(|id, wait| wait.until > now || looked.contains_key(id));
        for (id, made) in looked {
            let until = match self.changing.get(&id) {
                Some(_) if made => Some(now + Self::QUIET),
                Some(old) => Some(old.until).filter(|until| *until > now),
                None => made.then_some(now),
            };
            let round = self.round;
            match until {
                Some(until) => _ = self.changing.insert(id, Wait { round, until }),
                None => _ = self.changing.remove(&id),
            }
        }
    }

    fn left_out(&self, now: Instant) -> impl Iterator<Item = &String> {
        let waits = self.changing.iter().filter(|(_, wait)| wait.until > now);
        let (near, mut far): (Vec<_>, Vec<_>) = waits.partition(|(id, _)| self.near.contains(*id));
        far.sort_by_key(|(id, wait)| (wait.round, *id));
        let room = if self.whole {
            f32::INFINITY
        } else {
            self.count
        };
        let room = (room as usize).max(near.len() + 1) - near.len();
        far.into_iter().skip(room).map(|(id, _)| id)
    }
}

type Compilation = Result<Poll<Option<gemma::CodeError>>, gemma::Error>;
pub type Compiler =
    Arc<dyn Fn(Arc<str>) -> futures::channel::oneshot::Receiver<Compilation> + Send + Sync>;

pub(crate) struct Reader {
    queue: Arc<futures::lock::Mutex<()>>,
    jobs: Weak<mpsc::Sender<Job>>,
    question: Value,
    executor: gpui::BackgroundExecutor,
}

impl Reader {
    pub async fn read(&self) -> Result<gemma::Inspection, String> {
        let _turn = self.queue.lock().await;
        let mut inspector = gemma::Inspector::new(self.question.clone());
        loop {
            let (tell, answer) = futures::channel::oneshot::channel();
            let read = Job::Inspect(Box::new(move |live| {
                if !tell.is_canceled() {
                    let result = inspector.poll(live);
                    let _ = tell.send((inspector, result));
                }
            }));
            let closed = "The project closed during inspection.";
            self.jobs
                .upgrade()
                .ok_or(closed)?
                .send(read)
                .map_err(|_| closed)?;
            let (next, result) = answer.await.map_err(|_| closed)?;
            inspector = next;
            if let Poll::Ready(report) = result.map_err(|error| error.to_string())? {
                return Ok(report);
            }
            self.executor.timer(Duration::from_millis(3)).await;
        }
    }
}

pub struct Worker {
    inspections: Arc<futures::lock::Mutex<()>>,
    pub owner: gemma::profiler::Owner,
    studies: std::sync::OnceLock<mpsc::Sender<Study>>,
    jobs: Arc<mpsc::Sender<Job>>,
    pub(super) devices: Devices,
    pub(super) windows: Windows,
    pub(super) fleet: Fleet,
    walked: Arc<AtomicU64>,
    visits: Arc<AtomicU64>,
    asleep: bool,
    stands: Option<file::Standing>,
    state: State,
    editing: bool,
    interrupt: Option<gemma::Interrupt>,
    preview: Arc<()>,
    stale_preview: bool,
    passing: bool,
    hand: Option<String>,
    pub(super) unfinished: HashMap<String, Starting>,
    setting: Option<(String, u64)>,
    popup: Option<Target>,
    needs_layout: bool,
    commanded: Option<bool>,
    touched: Option<HashSet<String>>,
    deferred: HashSet<String>,
    painting: Option<HashSet<String>>,
    refresh: Refresh,
    retry: Retry,
    making: Option<String>,
    unseen: Option<Instant>,
    lag: Duration,
    moving: Vec<String>,
    paint_due: bool,
    pub holds: bool,
    pub faces: Arc<Value>,
    pub density: f32,
    pub channels: Vec<String>,
    pub later: Vec<String>,
    pub pace: Pace,
    dirty: Option<Checks>,
    reload_after_drag: Option<Checks>,
    installing: bool,
    moved: VecDeque<(PathBuf, PathBuf, bool)>,
    fell: Option<(Instant, String)>,
    watch: mpsc::Sender<()>,
    pub project_warning: Option<String>,
    pub reload_error: Option<String>,
    pub package_message: Option<Result<String, String>>,
    pub beside: Vec<String>,
    replies: Replies,
    file: Option<file::File>,
    revision: Revision,
    sketched: bool,
    screens: BTreeMap<String, String>,
    cards: Option<Arc<Cards>>,
    early: Early,
    restore: bool,
    pub workspace_error: Option<file::Problem>,
    pub save_error: Option<String>,
    pending: VecDeque<(Stamp, Edit)>,
    step: u64,
    deeds: u64,
    trace: Trace,
    owed: Owed,
    arriving: bool,
    pub status: Status,
    idle_frame: Option<FrameRequest>,
    pub library: Library,
    pub snapshot: Tracked<Snapshot>,
    pub connection_edits: u64,
    pub graph_edits: u64,
    feeds: OnceLock<HashMap<String, Vec<String>>>,
    pub worn: Vec<Snapshot>,
    pub previews: Previews,
    pub asked: Vec<gemma::Load>,
}

impl Worker {
    pub fn title<'a>(&'a self, node: &'a Node) -> &'a str {
        let kind = self.library.get(&node.kind);
        let name = kind.map_or(&*node.kind, |kind| &kind.metadata.name);
        node.name.as_deref().unwrap_or(name)
    }

    pub fn named(&self) -> Named {
        let nodes = self.snapshot.graph.nodes.iter();
        let kinds: HashSet<_> = nodes.map(|node| &node.kind).collect();
        let kinds = kinds.into_iter().filter_map(|kind| self.library.get(kind));
        let kinds = kinds.map(|kind| {
            let meta = &kind.metadata;
            let own = gemma::Metadata {
                name: meta.name.clone(),
                icon: meta.icon.clone(),
                accent: meta.accent,
                downloads: meta.downloads,
                ..Default::default()
            };
            (kind.stem.clone(), own)
        });
        kinds.collect()
    }

    pub fn rest() -> (Self, asynchronous::UnboundedReceiver<Reply>) {
        let origin = Origin::Scene(Paths::bare_home(), EMPTY.into());
        let devices = Devices::new(false);
        let (replies, events) = asynchronous::unbounded();
        let (mut worker, _) = Self::with(origin, replies, line().0, devices);
        worker.state = State::Resting;
        (worker, events)
    }

    pub fn start_spare() -> (Self, asynchronous::UnboundedReceiver<Reply>) {
        let (replies, events) = asynchronous::unbounded();
        let origin = Origin::Scene(Paths::bare_home(), EMPTY.into());
        (Self::start_with(origin, replies), events)
    }

    pub fn start_scene(workspace: String) -> (Self, asynchronous::UnboundedReceiver<Reply>) {
        let (replies, events) = asynchronous::unbounded();
        let origin = Origin::Scene(Paths::scene(), workspace);
        (Self::start_with(origin, replies), events)
    }

    #[cfg(test)]
    pub(super) fn start_at(paths: Paths) -> (Self, asynchronous::UnboundedReceiver<Reply>) {
        let file = paths.root.join("workspace.json");
        Self::start_file(paths, file)
    }

    #[cfg(test)]
    pub fn start_file(
        paths: Paths,
        file: PathBuf,
    ) -> (Self, asynchronous::UnboundedReceiver<Reply>) {
        let file = workspace::place(&file).unwrap_or(file);
        let (replies, events) = asynchronous::unbounded();
        let origin = Origin::File(Box::new(file::Loaded::of(file, paths, &replies)));
        (Self::start_with(origin, replies), events)
    }

    fn start_with(origin: Origin, replies: Replies) -> Self {
        let (jobs, requests) = line();
        let devices = Devices::new(!cfg!(test));
        let (worker, turn) = Self::with(origin, replies, jobs, devices);
        live_on(turn, requests);
        worker.open_fleet();
        worker
    }

    fn open_fleet(&self) {
        if let Some(file) = self.file.as_ref().filter(|_| !cfg!(test)) {
            self.fleet.open(&file.path);
            if let Some(workspace) = self.revision.workspace() {
                self.fleet.saved(&workspace.graph);
            }
        }
    }

    fn with(
        origin: Origin,
        replies: Replies,
        jobs: Arc<mpsc::Sender<Job>>,
        devices: Devices,
    ) -> (Self, Turn) {
        let (watch, stop) = mpsc::channel();
        let now = Instant::now();
        let (mut lost_project, mut cards) = (None, None);
        let shows = matches!(origin, Origin::File(_));
        let (mut clock, paths, file, revision) = match origin {
            Origin::Scene(paths, text) => (Playback::held(now), paths, None, Revision::scene(text)),
            Origin::File(loaded) => {
                (lost_project, cards) = (loaded.lost_project, loaded.cards);
                let clock = Playback::opening(now);
                (clock, loaded.paths, Some(loaded.file), loaded.revision)
            }
        };
        let windows = Windows::new(!cfg!(test) && shows);
        if let Some(file) = &file {
            windows.return_to(&file.path);
        }
        heed(&devices, &windows, &jobs);
        let fleet = Fleet::new(clock.ferry.clone());
        fleet.ferry().on_news(wake(&jobs, || Job::Ferry));
        let news = replies.clone();
        fleet.on_change(move || drop(news.unbounded_send(Reply::Lent)));
        clock.fleet = Some(fleet.clone());
        clock.windows = windows.clone();
        clock.devices = Some(devices.clone());
        let (walked, visits) = (clock.walked.clone(), clock.visits.clone());
        let status = clock.status.clone();
        let owner = clock.owner;
        let turn = Turn {
            paths,
            revision: revision.clone(),
            clock,
            stop,
            replies: replies.clone(),
            cards,
        };
        (
            Self {
                owner,
                studies: Default::default(),
                inspections: Default::default(),
                jobs,
                devices,
                windows,
                fleet,
                walked,
                visits,
                asleep: false,
                stands: None,
                state: State::Starting,
                editing: false,
                interrupt: None,
                preview: Arc::default(),
                stale_preview: false,
                passing: false,
                hand: None,
                unfinished: HashMap::new(),
                setting: None,
                popup: None,
                needs_layout: true,
                commanded: None,
                touched: None,
                deferred: HashSet::new(),
                painting: None,
                refresh: Refresh {
                    changes: 0,
                    visible: Arc::default(),
                    asked: now,
                    whole: false,
                    done: now,
                    cost: Duration::ZERO,
                },
                retry: Retry::default(),
                making: None,
                unseen: None,
                lag: Duration::ZERO,
                moving: vec![],
                paint_due: false,
                holds: false,
                faces: Arc::default(),
                density: 1.,
                channels: vec![],
                later: vec![],
                pace: Pace::default(),
                dirty: None,
                reload_after_drag: None,
                installing: false,
                moved: VecDeque::new(),
                fell: None,
                watch,
                project_warning: lost_project,
                reload_error: None,
                package_message: None,
                beside: vec![],
                replies,
                file,
                revision,
                sketched: false,
                screens: BTreeMap::new(),
                cards: None,
                early: Early::default(),
                restore: false,
                workspace_error: None,
                save_error: None,
                pending: VecDeque::new(),
                step: 0,
                deeds: 0,
                trace: Trace::None,
                owed: Owed::default(),
                arriving: false,
                status,
                idle_frame: None,
                library: Library::new(),
                snapshot: Default::default(),
                connection_edits: 0,
                graph_edits: 0,
                feeds: Default::default(),
                worn: vec![],
                previews: Previews::default(),
                asked: vec![],
            },
            turn,
        )
    }

    fn replace_snapshot(&mut self, snapshot: Snapshot) -> bool {
        self.connection_edits +=
            u64::from(self.snapshot.graph.connections != snapshot.graph.connections);
        let rewired = !self.snapshot.same_links(&snapshot);
        if rewired {
            self.graph_edits += 1;
            self.feeds.take();
        }
        let old = std::mem::replace(&mut *self.snapshot, snapshot);
        self.worn.push(old);
        rewired
    }

    pub fn sketch(&mut self, mut kinds: Kinds) -> Option<Layout> {
        let named = self.file.as_ref().and(self.revision.loaded()).cloned();
        kinds.cards = kinds.cards.take().or(self.cards.take());
        self.cards.clone_from(&kinds.cards);
        if let Some(cards) = &self.cards {
            self.early.keep(cards);
        }
        let layout = named.and_then(|Workspace { graph, layout, .. }| {
            kinds.meet(&graph);
            let snapshot = Snapshot::sketch(graph, &kinds)?;
            self.previews.displays = kinds.faces(&snapshot.graph);
            self.replace_snapshot(snapshot);
            if let Some(cards) = &kinds.cards {
                self.snapshot.size_outputs(&cards.displays);
            }
            Some(layout)
        });
        self.snapshot.project = kinds.project;
        self.snapshot.port_cap = kinds.port_cap;
        self.library = kinds.library;
        self.reconcile_config();
        let first = !std::mem::replace(&mut self.sketched, layout.is_some());
        layout.filter(|_| first)
    }

    pub fn sketched(&self) -> bool {
        self.sketched
    }

    pub fn surveyed(&self, id: &str) -> Option<&Arc<Survey>> {
        self.cards.as_ref()?.surveys.get(id)
    }

    pub fn placeholders(&self) -> bool {
        self.sketched && self.cards.is_none()
    }

    pub fn foresaw(&self, next: &Snapshot) -> bool {
        let (old, new) = (&self.snapshot.graph, &next.graph);
        self.sketched
            && self.cards.is_some()
            && old.connections == new.connections
            && old.groups == new.groups
            && self.snapshot.interfaces.keys().eq(next.interfaces.keys())
    }

    pub fn load_scene(&mut self, workspace: String) {
        self.revision = Revision::scene(workspace);
        self.restore = true;
    }

    pub fn loaded(&self) -> bool {
        !self.restore
            && !matches!(
                self.state,
                State::Starting
                    | State::Waiting
                    | State::Restoring
                    | State::Reloading
                    | State::Resting
                    | State::Stopped
            )
    }

    pub fn starting(&self) -> bool {
        self.state == State::Starting
    }

    pub fn waiting(&self) -> bool {
        self.state == State::Waiting
    }

    pub fn look_anew(&mut self) {
        self.dirty = (!self.away()).then(Checks::new);
    }

    pub fn reloading(&self) -> bool {
        self.state == State::Reloading
    }

    pub fn code_trouble(&self) -> Option<Notice> {
        let project = &self.snapshot.project;
        let broken = self.reload_error.as_ref().map(|error| {
            let said = trace::brief(error, &project.root);
            let reason = format!("{said}\nGemma goes on with the last version that worked.");
            Notice::new("Code mistake", "The code has a mistake", reason)
        });
        let manifest = || {
            Some(Notice::new(
                "Project problem",
                "Problem in the project",
                project.trouble()?,
            ))
        };
        let missing = || {
            if self.installing || self.starting() {
                return None;
            }
            let names = gemma::words::list(project.missing.iter().cloned(), 5)?;
            let mut notice = Notice::new(
                "Packages missing",
                "Packages are missing",
                format!("Not installed: {names}."),
            );
            notice.restore = true;
            Some(notice)
        };
        broken.or_else(manifest).or_else(missing)
    }

    fn unless_fallen<T>(&mut self, result: Result<T, String>) -> Option<T> {
        if result.is_ok() {
            self.retry = Retry::default();
        }
        result
            .map_err(|error| {
                self.retry.ask();
                let known = self
                    .fell
                    .take_if(|(at, why)| *why == error && at.elapsed() < Duration::from_secs(10));
                self.fell = known.or_else(|| Some((Instant::now(), error)));
            })
            .ok()
    }

    pub fn tries_again_in(&self) -> Option<Duration> {
        let at = self.retry.at?;
        Some(at.saturating_duration_since(Instant::now()))
    }

    pub fn undrawn(&self) -> Option<String> {
        let (_, why) = self.fell.as_ref().filter(|_| self.retry.count > 0)?;
        Some(why.clone())
    }

    pub fn fell(&self) -> Option<&(Instant, String)> {
        let both = [&self.status.fell, &self.fell].into_iter().flatten();
        both.max_by_key(|(at, _)| *at)
    }

    pub fn stopped(&self) -> bool {
        self.state == State::Stopped
    }

    pub(super) fn changing_slots(&self) -> bool {
        self.state == State::Mounting || self.pending.iter().any(|(_, edit)| edit.changes_slots())
    }

    fn deferred_faces(&self) -> bool {
        self.hand.is_none() && !self.deferred.is_empty()
    }

    pub fn shows_every_edit(&self) -> bool {
        let painted = self.painting.as_ref().is_some_and(HashSet::is_empty);
        self.pending.is_empty()
            && !self.needs_layout
            && !self.deferred_faces()
            && self.previews.left.is_empty()
            && match self.state {
                State::Idle => !self.stale_preview || painted,
                State::Rendering => painted,
                _ => false,
            }
    }

    pub fn caught_up(&self) -> bool {
        self.shows_every_edit() && self.dirty.is_none() && self.moved.is_empty() && !self.restore
    }

    pub fn carries_out(&self) -> bool {
        !self.stopped()
            && !self.waiting()
            && (!self.pending.is_empty() || !matches!(self.state, State::Idle | State::Rendering))
    }

    pub(super) fn confirmed(&self, id: &str) -> bool {
        let without = |nodes: &Option<HashSet<String>>| {
            nodes.as_ref().is_some_and(|nodes| !nodes.contains(id))
        };
        let painting = self.state == State::Rendering || self.stale_preview;
        without(&self.touched)
            && !self.deferred.contains(id)
            && (!painting || without(&self.painting))
            && !self.previews.left.contains(id)
            && self.applied(id)
    }

    pub(super) fn applied(&self, id: &str) -> bool {
        (self.state != State::Validating || self.making.as_deref() != Some(id))
            && !self.pending.iter().any(|(_, edit)| {
                matches!(edit, Edit::Set { id: node, .. } | Edit::Action { id: node, .. } | Edit::Revert(node) if node == id)
            })
    }

    fn stop(&mut self) {
        self.state = State::Stopped;
    }

    pub fn settled(&self) -> bool {
        self.caught_up() && self.state == State::Idle && !self.stale_preview
    }

    pub fn drawn(&self) -> bool {
        let frame = self.idle_frame.as_ref();
        let whole = frame.is_some_and(|frame| frame.later.is_empty());
        self.settled() && whole && self.retry.at.is_none()
    }

    pub fn retire(&self) {
        if self.fleet.used() {
            self.fleet.retire();
        }
        if !self.fleet.station().active() {
            self.visits.fetch_or(1, Ordering::Relaxed);
        }
    }

    pub fn retired(&self) -> bool {
        self.visits.load(Ordering::Relaxed) % 2 == 1
    }

    pub(super) fn show_to_guests(&self) {
        let jobs = Arc::downgrade(&self.jobs);
        self.fleet.station().bind(move |order| {
            if let crate::peers::Order::Look(ask) = order
                && let Some(jobs) = jobs.upgrade()
            {
                let _ = jobs.send(Job::Ask(ask));
            }
        });
        let _ = self.jobs.send(Job::Wake);
    }

    pub fn sleep(&mut self) {
        if self.retired() {
            self.studies.take();
        }
        let idle = self.state == State::Idle && self.pending.is_empty();
        if self.retired() && !self.asleep && idle && !self.windows.play() {
            self.asleep = self.jobs.send(Job::Sleep).is_ok();
        }
    }

    pub fn wake(&mut self) {
        if self.retired() {
            self.visits.fetch_add(1, Ordering::Relaxed);
            self.asleep = false;
            self.idle_frame = None;
            let _ = self.jobs.send(Job::Wake);
        }
    }

    pub fn walked(&self) -> u64 {
        self.walked.load(Ordering::Relaxed)
    }

    pub fn busy(&self, id: &str) -> bool {
        let card = self.previews.displays.get(id);
        card.is_some_and(|card| card.busy)
    }

    pub fn awaits_faces(&self) -> bool {
        self.needs_layout
    }

    pub fn shows_faces(&self) -> bool {
        !self.awaits_faces() && !self.starting() && !self.waiting()
    }

    pub fn knows_cards(&self) -> bool {
        self.shows_faces() || self.starting() && self.sketched && self.cards.is_some()
    }

    pub fn managing(&self) -> bool {
        self.state == State::Managing
            || self
                .pending
                .iter()
                .any(|(_, edit)| matches!(edit, Edit::Package(_)))
    }

    pub fn publishing(&self) -> bool {
        matches!(self.state, State::Publishing | State::Cancelling)
    }

    pub fn submission_stopped(&self, reply: &Reply) -> bool {
        self.state == State::Cancelling
            && matches!(reply, Reply::Edited(Edited { error: Some(_), .. }))
    }

    pub fn cancel_submission(&mut self) -> bool {
        self.pending
            .retain(|(_, edit)| !matches!(edit, Edit::Publish(..) | Edit::Create(..)));
        if self.state == State::Publishing
            && let Some(handle) = &self.interrupt
        {
            handle.cancel();
            self.state = State::Cancelling;
        }
        self.state == State::Cancelling
    }

    pub fn queue(&mut self, edit: Edit) {
        self.enqueue(edit, false);
    }

    pub fn run_on(&mut self, id: String, choose: impl FnOnce(&Fleet, &str) + Send + 'static) {
        if self
            .snapshot
            .graph
            .group(&id)
            .is_some_and(|group| !group.independent)
        {
            let fleet = self.fleet.clone();
            self.queue_apart(Edit::RunApart(
                id.clone(),
                Box::new(move |graph| {
                    fleet.reconcile(graph);
                    choose(&fleet, &id);
                }),
            ));
        } else {
            choose(&self.fleet, &id);
        }
    }

    pub fn queue_apart(&mut self, edit: Edit) {
        self.begin_step();
        self.queue(edit);
        self.begin_step();
    }

    fn enqueue(&mut self, edit: Edit, drag: bool) {
        if self.waiting() {
            return;
        }
        let at = Instant::now();
        if self.pending.is_empty() {
            self.idle_frame = None;
        }
        let (step, drag) = match (&self.setting, &edit) {
            (
                Some((card, step)),
                Edit::Set { id, .. } | Edit::Action { id, .. } | Edit::Revert(id),
            ) if id == card => (*step, true),
            _ => (self.step, drag),
        };
        self.deeds += u64::from(edit.lasts());
        let touch = crate::touch::queued(self.owner, || edit.did(drag));
        self.owed.queued = self.owed.queued.max(touch);
        self.pending.push_back((
            Stamp {
                at,
                step,
                drag,
                touch,
            },
            edit,
        ));
        self.dispatch_controls();
    }

    pub fn begin_step(&mut self) -> u64 {
        self.step += 1;
        self.step
    }

    pub(super) const fn deeds(&self) -> u64 {
        self.deeds
    }

    pub const fn step(&self) -> u64 {
        self.step
    }

    pub fn within(&mut self, step: u64, edit: impl FnOnce(&mut Self)) {
        let now = std::mem::replace(&mut self.step, step);
        edit(self);
        self.step = now;
    }

    pub fn step_made(&self) -> Option<(u64, &'static str)> {
        match self.trace {
            Trace::Step(step, name) => Some((step, name)),
            Trace::Drag(step) => Some((step, "setting")),
            _ => None,
        }
    }

    pub fn left_behind(&self, node: &Node, from: &Path, to: &Path) -> Values {
        let mut kinds = self.library.values();
        let kind = self.library.get(&node.kind);
        let kind = kind.or_else(|| kinds.find(|kind| kind.stem == node.kind));
        let spec = self.snapshot.interfaces.get(&node.id).map(Arc::as_ref);
        let files = spec.or_else(|| kind.map(|kind| &kind.interface));
        left_behind(
            node,
            files.map_or(&[], |spec| spec.files.as_slice()),
            (from, to),
        )
    }

    pub fn travels(&self) -> bool {
        self.trace == Trace::Travel
    }

    pub fn waits(&self) -> bool {
        !self.pending.is_empty()
            || (!self.retired() || self.fleet.station().active())
                && (self.dirty.is_some()
                    || self.gives_way()
                    || !self.moved.is_empty()
                    || self.needs_layout
                    || self.deferred_faces())
    }

    pub fn will_travel(&self) -> bool {
        let mut waiting = self.pending.iter();
        self.travels() || waiting.any(|(_, edit)| matches!(edit, Edit::Travel(..)))
    }

    fn held(&self) -> bool {
        let next = self.pending.front();
        self.holds && matches!(next, Some((_, Edit::Travel(_, None))))
    }

    pub fn departs(&self) -> Option<Way> {
        match self.pending.front() {
            Some((_, Edit::Travel(way, None)))
                if matches!(self.state, State::Idle | State::Rendering)
                    && !self.holds
                    && self.moved.is_empty() =>
            {
                Some(*way)
            }
            _ => None,
        }
    }

    pub fn departs_next(&self) -> Option<Way> {
        match self.pending.get(1) {
            Some((_, Edit::Travel(way, None))) => Some(*way),
            _ => None,
        }
    }

    pub fn joins_next(&mut self) {
        if let Some((next, _)) = self.pending.remove(1)
            && let Some((stamp, _)) = self.pending.front_mut()
        {
            let touch = stamp.touch.max(next.touch);
            *stamp = Stamp { touch, ..next };
        }
    }

    pub fn send_to(&mut self, goal: Option<Past>) {
        if self.departs().is_none() {
            return;
        }
        match (goal, self.pending.front_mut()) {
            (Some(goal), Some((_, Edit::Travel(_, to)))) => *to = Some(Box::new(goal)),
            _ => drop(self.pending.pop_front()),
        }
    }

    pub fn dispatch_controls(&mut self) -> bool {
        if self.asleep {
            return false;
        }
        if self.state == State::Idle
            && self.needs_layout
            && self.pending.is_empty()
            && !self.stale_preview
            && self.dirty.is_none()
            && self.moved.is_empty()
            && !self.restore
        {
            self.request(vec![], None);
            return self.state != State::Stopped;
        }
        let Some((_, next)) = self.pending.front() else {
            return false;
        };
        let control = next.setting() || matches!(next, Edit::Transport(_));
        if !matches!(self.state, State::Idle | State::Rendering)
            || !control
                && (!next.changes_graph()
                    || matches!(next, Edit::Travel(_, None))
                    || !self.moved.is_empty())
        {
            return false;
        }
        if self.state == State::Rendering {
            if !control {
                if self.refresh.owed() {
                    return false;
                }
                self.preview = Arc::default();
            }
            self.passing = control && self.hand.is_some() && (self.passing || !self.stale_preview);
            self.stale_preview = true;
            self.state = State::Idle;
        }
        self.request(vec![], None);
        self.state != State::Stopped
    }

    pub fn play_or_pause(&mut self) {
        let command = if self.will_run() {
            Command::Pause
        } else {
            Command::Play
        };
        self.queue(Edit::Transport(command));
    }

    pub fn will_run(&self) -> bool {
        let mut waiting = self.pending.iter().rev();
        waiting
            .find_map(|(_, edit)| edit.runs())
            .or(self.commanded.filter(|_| self.state == State::Editing))
            .unwrap_or(self.status.running)
    }

    fn reconcile_config(&mut self) {
        self.pending.retain(|(_, edit)| {
            if let Edit::Action { id, .. } = edit {
                return self.snapshot.interfaces.contains_key(id);
            }
            if let Edit::Set { id, values, .. } = edit
                && let Some(spec) = self.snapshot.interfaces.get_mut(id)
            {
                Arc::make_mut(spec).write(values.clone());
            }
            true
        });
    }

    pub fn set_field(&mut self, id: &str, key: &str, value: Value) {
        self.set(id, Values::from([(key.into(), value)]));
    }

    pub fn action(&mut self, id: &str, name: &str, event: Value) -> bool {
        self.act(id, name, event, &None)
    }

    pub fn act(&mut self, id: &str, name: &str, event: Value, source: &Source) -> bool {
        if self.stopped() {
            return false;
        }
        let displays = &self.previews.displays;
        let answer = self.early.answer(id, name, &event, displays);
        let name = match answer {
            Answer::Now(name) => name,
            Answer::Later => {
                let waiting = Waiting {
                    id: id.into(),
                    name: name.into(),
                    event,
                    source: source.clone(),
                    step: self.step,
                };
                return self.early.wait(MAX_PENDING, waiting);
            }
            Answer::Never => return false,
        };
        let name = &*name;
        if !name.starts_with("$gemma.hand ")
            && let Some((
                stamp,
                Edit::Action {
                    id: node,
                    name: last,
                    event: unsent,
                    ..
                },
            )) = self.pending.back_mut()
            && node == id
            && last == name
            && follows(&event, unsent)
        {
            stamp.at = Instant::now();
            *unsent = event.clone();
            let did = || touch::Did::new("turned", id, control(name, unsent));
            stamp.touch = stamp.touch.max(crate::touch::queued(self.owner, did));
            self.owed.queued = self.owed.queued.max(stamp.touch);
            self.deeds += 1;
            return true;
        }
        if self.pending.len() >= MAX_PENDING && event["held"] != false {
            if !self.input_queue_full() {
                self.queue(Edit::Transport(Command::Overflow));
            }
            return false;
        }
        let drag = event["gesture"] == "drag";
        self.enqueue(
            Edit::Action {
                id: id.into(),
                name: name.into(),
                event,
                source: source.clone(),
            },
            drag,
        );
        true
    }

    fn act_late(&mut self) {
        for Waiting {
            id,
            name,
            event,
            source,
            step,
        } in self.early.take()
        {
            if self.snapshot.interfaces.contains_key(&id) {
                self.within(step, |worker| {
                    worker.act(&id, &name, event, &source);
                });
            }
        }
    }

    pub fn input_queue_full(&self) -> bool {
        self.pending
            .iter()
            .any(|(_, edit)| matches!(edit, Edit::Transport(Command::Overflow)))
    }

    pub(super) fn begin_setting(&mut self, card: &str) {
        self.begin_drag(card);
        self.setting = Some((card.to_owned(), self.begin_step()));
    }

    pub(super) fn setting(&self) -> bool {
        self.setting.is_some()
    }

    pub(super) fn finish_setting(&mut self, keep: bool) {
        let Some((card, _)) = &self.setting else {
            return;
        };
        if !keep {
            self.queue(Edit::Revert(card.clone()));
        }
        self.setting = None;
        self.begin_step();
    }

    pub fn begin_drag(&mut self, id: &str) {
        self.unfinished.entry(id.to_owned()).or_default();
    }

    pub(super) fn dragged_edit(&self) -> bool {
        matches!(self.trace, Trace::Drag(_))
    }

    pub fn end_drags(&mut self, held: Option<&str>) -> bool {
        let mut changed = false;
        let dragging = self.dragged_edit();
        let previous = self.unfinished.len();
        self.unfinished.retain(|id, before| {
            let pending = dragging && self.making.as_ref() == Some(id)
                || self.pending.iter().any(|(stamp, edit)| {
                    stamp.drag
                        && matches!(edit,
                    Edit::Set {id: node, ..} | Edit::Action {id: node, ..} | Edit::Revert(node) if node == id)
                });
            if held == Some(id) || pending || self.setting.as_ref().is_some_and(|(card, _)| card == id) {
                return true;
            }
            changed |= before.changed(&self.snapshot);
            false
        });
        if previous != self.unfinished.len() {
            self.resume_reload();
        }
        changed
    }

    fn resume_reload(&mut self) {
        if let Some(checks) = self.reload_after_drag.take() {
            let anew = checks.anew;
            self.dirty.get_or_insert(checks).anew |= anew;
        }
    }

    pub(super) fn restore_field(&mut self, id: &str, key: &str, value: Value) {
        self.submit(id, Values::from([(key.into(), value)]), Submission::Restore);
    }

    pub fn drag_field(&mut self, id: &str, key: &str, value: Value) {
        self.submit(id, Values::from([(key.into(), value)]), Submission::Held);
    }

    pub fn set(&mut self, id: &str, values: Values) {
        self.submit(id, values, Submission::Discrete);
    }

    pub fn scrub_field(&mut self, id: &str, key: &str, value: Value, start: Instant) {
        self.submit(
            id,
            Values::from([(key.into(), value)]),
            Submission::Scrub(start),
        );
    }

    fn submit(&mut self, id: &str, mut values: Values, source: Submission) {
        if self.stopped() {
            return;
        }
        let Some(spec) = self.snapshot.interfaces.get_mut(id) else {
            return;
        };
        if let Some(display) = self.previews.displays.get(id) {
            values.retain(|key, _| {
                !(display.driven.contains_key(key) && spec.locals.contains_key(key))
            });
        }
        gemma::Settings::normalize(&mut values);
        if values.is_empty()
            || !matches!(source, Submission::Restore)
                && values
                    .iter()
                    .all(|(key, value)| spec.written(key) == Some(value))
        {
            return;
        }
        let scrub = match source {
            Submission::Scrub(start) => Some(start),
            _ => None,
        };
        if scrub.is_some()
            && let Some((
                stamp,
                Edit::Set {
                    id: node,
                    values: last,
                    scrub: previous,
                },
            )) = self.pending.back_mut()
            && scrub == *previous
            && node == id
            && last.keys().eq(values.keys())
        {
            stamp.at = Instant::now();
            Arc::make_mut(spec).write(values.clone());
            *last = values.clone();
            stamp.touch = stamp.touch.max(crate::touch::queued(self.owner, || {
                let part = values.keys().next().map_or("", String::as_str);
                touch::Did::new("turned", id, part)
            }));
            self.owed.queued = self.owed.queued.max(stamp.touch);
            self.deeds += 1;
            return;
        }
        if self.pending.len() >= MAX_PENDING {
            if !self.input_queue_full() {
                self.queue(Edit::Transport(Command::Overflow));
            }
            return;
        }
        Arc::make_mut(spec).write(values.clone());
        self.enqueue(
            Edit::Set {
                id: id.into(),
                scrub,
                values,
            },
            matches!(source, Submission::Held | Submission::Scrub(_)),
        );
    }

    fn listen(&mut self, interrupt: gemma::Interrupt) {
        listen(&interrupt, &self.jobs);
        self.interrupt = Some(interrupt);
    }

    pub fn pending_adds<'a>(
        &'a self,
        canvas: Option<&'a str>,
    ) -> impl Iterator<Item = Coming<'a>> + 'a {
        let active = match &self.state {
            State::Adding(canvas, kind, saved, at) => {
                Some((canvas.as_deref(), (kind.as_str(), saved.as_ref(), *at)))
            }
            _ => None,
        };
        let waiting = self.pending.iter().filter_map(|(_, edit)| edit.adds());
        let all = active.into_iter().chain(waiting);
        all.filter(move |(to, _)| *to == canvas)
            .map(|(_, coming)| coming)
    }

    pub fn connecting(&self) -> Option<(&WireSource, &Endpoint)> {
        match &self.state {
            State::Connecting(from, to) => Some((from, to)),
            _ => None,
        }
    }

    pub fn pending_connections(&self) -> impl Iterator<Item = (&WireSource, &Endpoint)> {
        self.connecting()
            .into_iter()
            .chain(self.pending.iter().filter_map(|(_, edit)| match edit {
                Edit::Connect(from, to) => Some((from, to)),
                _ => None,
            }))
    }

    pub fn wiring(&self) -> bool {
        matches!(self.state, State::Connecting(..) | State::Disconnecting)
    }

    fn layout_job(&mut self) -> Job {
        self.state = State::Rendering;
        self.needs_layout = false;
        self.paint_due = false;
        self.painting = self.touched.replace(HashSet::new());
        let ids = self.painting.as_ref();
        let whole = self.hand.is_some() && self.refresh.due();
        self.refresh.ask(whole || ids.is_none());
        let mut ids: Option<Vec<_>> = ids.map(|ids| ids.iter().cloned().collect());
        self.moving = ids.clone().unwrap_or_default();
        if whole && let Some(ids) = &mut ids {
            let left: HashSet<_> = self.pace.left_out(Instant::now()).collect();
            let visible = self.refresh.visible.iter();
            ids.extend(visible.filter(|id| !left.contains(id)).cloned());
            ids.sort();
            ids.dedup();
        }
        Job::Layout(
            ids,
            self.previews.basis.ticket(),
            touch::send_round(self.owner, "cards"),
            Arc::downgrade(&self.preview),
        )
    }

    fn repaint(&mut self, ids: Vec<String>) -> Job {
        self.state = State::Rendering;
        self.painting = Some(HashSet::new());
        self.refresh.ask(false);
        self.moving.clone_from(&ids);
        Job::Layout(
            Some(ids),
            self.previews.basis.ticket(),
            touch::send_round(self.owner, "cards"),
            Arc::downgrade(&self.preview),
        )
    }

    fn changed_faces(&self, next: &Snapshot) -> HashSet<String> {
        let changed = next.graph.nodes.iter().filter(|node| {
            self.snapshot.node(&node.id) != Some(node)
                || self.snapshot.interfaces.get(&node.id) != next.interfaces.get(&node.id)
        });
        let mut cards: HashSet<_> = changed.map(|node| node.id.clone()).collect();
        if self.snapshot.graph.connections != next.graph.connections
            || self.snapshot.routes != next.routes
        {
            fn connections(snapshot: &Snapshot) -> HashSet<(&Endpoint, Option<&Endpoint>, bool)> {
                snapshot
                    .graph
                    .connections
                    .iter()
                    .map(|wire| {
                        let source = snapshot.routes.source(&wire.from);
                        let late = snapshot.routes.late(&wire.from, &wire.to);
                        (&wire.to, source, late)
                    })
                    .collect()
            }
            let ends = [connections(&self.snapshot), connections(next)];
            let sources = ends.each_ref().map(|ends| {
                let sources = ends.iter().filter_map(|(_, from, _)| *from);
                sources.collect::<HashSet<_>>()
            });
            let targets = ends[0].symmetric_difference(&ends[1]).map(|(to, ..)| *to);
            let changed = targets.chain(sources[0].symmetric_difference(&sources[1]).copied());
            cards.extend(changed.map(|end| end.node.clone()));
        }
        for pair in self.snapshot.links().symmetric_difference(next.links()) {
            cards.extend(pair.iter().cloned());
        }
        cards.retain(|id| next.node(id).is_some());
        cards
    }

    fn reached(&self, from: &HashSet<String>) -> (HashSet<String>, HashSet<String>) {
        let feeds = self.feeds.get_or_init(|| {
            let mut feeds = HashMap::<String, Vec<String>>::new();
            for [from, to] in self.snapshot.links() {
                feeds.entry(from.clone()).or_default().push(to.clone());
            }
            for wire in &self.snapshot.graph.connections {
                if self.snapshot.node(&wire.to.node).is_some()
                    && let Some(source) = self.snapshot.routes.source(&wire.from)
                {
                    feeds
                        .entry(source.node.clone())
                        .or_default()
                        .push(wire.to.node.clone());
                }
            }
            feeds
        });
        let mut reached = from.clone();
        let mut next: Vec<_> = from.iter().map(String::as_str).collect();
        while let Some(id) = next.pop() {
            for to in feeds.get(id).into_iter().flatten() {
                if reached.insert(to.clone()) {
                    next.push(to);
                }
            }
        }
        reached.retain(|id| self.snapshot.node(id).is_some());
        if reached.len() == from.len() {
            return (reached, HashSet::new());
        }
        let visible: HashSet<_> = self.refresh.visible.iter().collect();
        reached
            .into_iter()
            .partition(|id| from.contains(id) || visible.contains(id))
    }

    pub fn look_at_feeders(&mut self, id: &str) {
        let wires = self.snapshot.graph.connections.iter();
        let wires = wires.filter(|wire| wire.to.node == id);
        let sources = wires.filter_map(|wire| self.snapshot.routes.source(&wire.from));
        let feeders = sources.map(|source| source.node.clone()).collect();
        self.needs_layout = true;
        let (cards, _) = self.reached(&feeders);
        self.owe_faces(Some(cards));
    }

    fn owe_faces(&mut self, nodes: Option<HashSet<String>>) {
        self.touched = self.touched.take().zip(nodes).map(|(mut all, more)| {
            all.extend(more);
            all
        });
    }

    pub fn unfold(&mut self, popup: Option<Target>) {
        if self.popup == popup {
            return;
        }
        self.popup.clone_from(&popup);
        self.idle_frame = None;
        self.send(Job::Unfold(popup));
    }

    pub fn request_view(
        &mut self,
        visible: impl Into<Arc<[String]>>,
        inspect: Option<Connection>,
        hand: Option<String>,
    ) -> bool {
        let held = hand.is_some();
        if !held && self.state == State::Rendering {
            self.dispatch_controls();
        }
        if self.hand != hand && (held || self.pending.is_empty()) {
            self.hand = hand;
            self.idle_frame = None;
            if !self.send(Job::Hold(self.hand.clone())) {
                return false;
            }
        }
        let visible = visible.into();
        self.refresh.visible = visible.clone();
        let mut later = std::mem::take(&mut self.later);
        later.extend(self.pace.left_out(Instant::now()).cloned());
        later.sort();
        later.dedup();
        self.paint_due = held && self.state == State::Validating;
        let idle = self.state == State::Idle;
        self.request_frame(FrameRequest {
            view: self.fleet.view(),
            density: self.density,
            channels: self.channels.clone(),
            visible,
            inspect,
            faces: self.faces.clone(),
            later,
            round: 0,
        });
        !idle
            || matches!(
                self.state,
                State::Idle | State::Validating | State::Rendering
            )
    }

    fn request(&mut self, visible: Vec<String>, inspect: Option<Connection>) {
        self.request_frame(FrameRequest {
            view: self.fleet.view(),
            density: self.density,
            channels: self.channels.clone(),
            visible: visible.into(),
            inspect,
            faces: self.faces.clone(),
            later: vec![],
            round: 0,
        });
    }

    fn next_edit(&mut self) -> Option<(Stamp, Edit)> {
        let (mut stamp, mut edit) = self.pending.pop_front()?;
        if let Edit::Action {
            id, name, event, ..
        } = &mut edit
            && !self.pending.is_empty()
            && name.starts_with("$gemma.hand ")
            && let Some(spec) = self.snapshot.interfaces.get(id)
            && spec.signature.args.is_empty()
        {
            let mut moves = Vec::new();
            while moves.len() < 32
                && let Some((
                    next,
                    Edit::Action {
                        id: node,
                        name: action,
                        event: value,
                        ..
                    },
                )) = self.pending.front()
                && next.step == stamp.step
                && node == id
                && action == name
                && follows(value, event)
            {
                stamp = Stamp {
                    touch: stamp.touch.max(next.touch),
                    ..*next
                };
                let (_, Edit::Action { event: latest, .. }) = self.pending.pop_front()? else {
                    unreachable!()
                };
                moves.push(std::mem::replace(event, latest));
            }
            if !moves.is_empty() {
                event["earlier"] = Value::Array(moves);
            }
        }
        Some((stamp, edit))
    }

    fn request_frame(&mut self, request: FrameRequest) {
        if self.state != State::Idle || self.held() || self.asleep {
            return;
        }
        if self.stale_preview && self.pending.is_empty() {
            self.state = State::Rendering;
            return;
        }
        if self.retry.due() {
            self.idle_frame = None;
            self.needs_layout |= self.touched.as_ref().is_none_or(|owed| !owed.is_empty());
        }
        let mut trace = Trace::None;
        let job = if !self.stale_preview
            && self.needs_layout
            && (self.refresh.owed()
                || self.paint_due && self.pending.front().is_some_and(|(_, edit)| edit.setting()))
        {
            self.layout_job()
        } else if let Some((from, to, copied)) = self.moved.pop_front() {
            self.state = State::Reloading;
            let (watch, stop) = mpsc::channel();
            self.watch = watch;
            let nodes = self.snapshot.graph.nodes.iter();
            let left = nodes.map(|node| (node.id.clone(), self.left_behind(node, &from, &to)));
            let left = left.filter(|(_, values)| !values.is_empty()).collect();
            Job::Move(from, to, copied, left, stop)
        } else if let Some((stamp, edit)) = self.next_edit() {
            let Stamp { at, step, drag, .. } = stamp;
            self.owed.sent = self.owed.sent.max(stamp.touch);
            self.editing = edit.lasts();
            self.making = match &edit {
                Edit::Set { id, .. } | Edit::Action { id, .. } | Edit::Revert(id) => {
                    self.unseen.get_or_insert(at);
                    Some(id.clone())
                }
                _ => None,
            };
            self.commanded = edit.runs();
            if edit.changes_graph() {
                self.refresh.changes += 1;
            }
            trace = match (&edit, edit.name()) {
                (Edit::Travel(..), _) => Trace::Travel,
                (_, Some(name)) => Trace::Step(step, name),
                _ => Trace::None,
            };
            let adding = edit.adds().map(|(canvas, (kind, saved, at))| {
                State::Adding(canvas.map(str::to_owned), kind.into(), saved.cloned(), at)
            });
            self.state = adding.unwrap_or_else(|| match &edit {
                Edit::Set { .. } | Edit::Action { .. } | Edit::Revert(_) => State::Validating,
                Edit::Publish(..) | Edit::Create(..) => State::Publishing,
                Edit::Package(_) => State::Managing,
                Edit::Connect(from, to) => State::Connecting(from.clone(), to.clone()),
                Edit::Disconnect(_)
                | Edit::Close(_)
                | Edit::Delete(_)
                | Edit::RemoveInput(_)
                | Edit::RemovePort(_) => State::Disconnecting,
                _ if edit.changes_slots() => State::Mounting,
                _ => State::Editing,
            });
            self.passing &= self.state == State::Validating;
            self.idle_frame = None;
            let start = self
                .making
                .as_ref()
                .filter(|_| drag)
                .and_then(|id| self.unfinished.get(id));
            if start.is_some() {
                trace = Trace::Drag(step);
            }
            let draw = self.hand.as_ref().filter(|id| {
                start.is_some()
                    && Some(*id) == self.making.as_ref()
                    && !self.needs_layout
                    && !self.stale_preview
            });
            let draw = draw.map(|id| {
                self.reached(&HashSet::from([id.clone()]))
                    .0
                    .into_iter()
                    .collect()
            });
            let round = touch::send_round(self.owner, "change");
            Job::Edit(
                at,
                edit,
                start.cloned(),
                draw,
                self.previews.basis.ticket(),
                self.owed.sent,
                round,
            )
        } else if let Some(mut checks) = self.dirty.take() {
            checks.held = self.unfinished.keys().cloned().collect();
            if !checks.held.is_empty() {
                checks.anew |= self.reload_after_drag.as_ref().is_some_and(|old| old.anew);
                self.reload_after_drag = Some(checks.clone());
            }
            self.state = State::Reloading;
            crate::touch::begin(crate::touch::CODE);
            Job::Reload(checks)
        } else if self.gives_way() {
            self.takes();
            self.state = State::Restoring;
            Job::Restore(self.revision.clone(), self.file().map(Path::to_owned), None)
        } else if self.needs_layout {
            self.layout_job()
        } else if self.deferred_faces() && self.previews.left.is_empty() {
            let deferred = std::mem::take(&mut self.deferred);
            self.owe_faces(Some(deferred));
            let job = self.layout_job();
            self.moving.clear();
            job
        } else if !self.moving.is_empty() && !self.refresh.due() {
            let moving = std::mem::take(&mut self.moving);
            self.repaint(moving)
        } else if self.idle_frame.as_ref() != Some(&request) {
            self.state = State::Rendering;
            self.refresh.ask(true);
            self.refresh.visible = request.visible.clone();
            self.idle_frame = Some(request.clone());
            self.painting = Some(HashSet::new());
            let round = touch::send_round(self.owner, "cards");
            Job::Frame(
                FrameRequest { round, ..request },
                self.previews.basis.ticket(),
                Arc::downgrade(&self.preview),
            )
        } else {
            self.settle();
            return;
        };
        self.trace = trace;
        self.send(job);
    }

    fn send(&mut self, job: Job) -> bool {
        if self.jobs.send(job).is_err() {
            self.stop();
            return false;
        }
        true
    }

    pub fn learn(&self, target: Target, wish: Wish) {
        let replies = self.replies.clone();
        self.devices.learn(wish, move |value| {
            let _ = replies.unbounded_send(Reply::Learned {
                target,
                value,
                asked: true,
            });
        });
    }

    pub fn picture(&self, nodes: Vec<String>) -> mpsc::Receiver<Option<gemma::Picture>> {
        let (picture, answer) = mpsc::channel();
        let _ = self.jobs.send(Job::Picture(nodes, picture));
        answer
    }

    pub fn photo(&self, from: Endpoint) -> mpsc::Receiver<Still> {
        let (still, answer) = mpsc::channel();
        let _ = self.jobs.send(Job::Photo(from, still));
        answer
    }

    pub fn cards(&self) -> mpsc::Receiver<gemma::PreviewFrame> {
        let (cards, answer) = mpsc::channel();
        let _ = self.jobs.send(Job::Cards(cards));
        answer
    }

    pub fn compiler(&self, kind: String) -> Compiler {
        let jobs = Arc::downgrade(&self.jobs);
        Arc::new(move |text| {
            let (tell, answer) = futures::channel::oneshot::channel();
            let kind = kind.clone();
            if let Some(jobs) = jobs.upgrade() {
                let _ = jobs.send(Job::Ask(Box::new(move |live| {
                    let _ = tell.send(live.compile_wgsl(&kind, &text));
                })));
            }
            answer
        })
    }

    pub fn reader(&self, question: Value, cx: &gpui::App) -> Reader {
        Reader {
            jobs: Arc::downgrade(&self.jobs),
            queue: self.inspections.clone(),
            question,
            executor: cx.background_executor().clone(),
        }
    }

    pub fn ask<T: Send + 'static>(
        &self,
        ask: impl FnOnce(&mut LiveGraph) -> T + Send + 'static,
    ) -> mpsc::Receiver<T> {
        let (tell, answer) = mpsc::channel();
        let ask = Box::new(move |live: &mut LiveGraph| {
            let _ = tell.send(ask(live));
        });
        let _ = self.jobs.send(Job::Ask(ask));
        answer
    }

    pub fn allow(&mut self, address: String, yes: bool) {
        self.asked.retain(|load| load.address != address);
        self.ask(move |live| live.allow(&address, yes));
        let _ = self.jobs.send(Job::News);
    }

    fn study(&self, job: Study) {
        if self.retired() {
            return;
        }
        let send = self.studies.get_or_init(|| {
            let (send, requests) = mpsc::channel();
            let _ = self.jobs.send(Job::Browse(requests));
            send
        });
        let _ = send.send(job);
    }

    pub fn review(
        &self,
        review: super::compare::Review,
    ) -> futures::channel::oneshot::Receiver<ReviewAnswer> {
        let (send, answer) = futures::channel::oneshot::channel();
        self.study(Study::Review(Box::new(review), send));
        answer
    }

    pub fn comparison(&self, graph: Graph) -> futures::channel::oneshot::Receiver<Cards> {
        let (send, answer) = futures::channel::oneshot::channel();
        self.study(Study::Compare(Box::new(graph), send));
        answer
    }

    pub fn cast(&self, saved: Arc<Saved>) -> mpsc::Receiver<Box<Cast>> {
        let (cast, answer) = mpsc::channel();
        self.study(Study::Cast(saved, cast));
        answer
    }

    pub fn ends(&self, all: Vec<Arc<Saved>>) -> asynchronous::UnboundedReceiver<Ends> {
        let (told, answer) = asynchronous::unbounded();
        self.study(Study::Ends(all, told));
        answer
    }

    pub fn refusal(&self, wire: WireSource, end: Endpoint) -> mpsc::Receiver<Option<String>> {
        let (told, answer) = mpsc::channel();
        let _ = self.jobs.send(Job::Refusal(wire, end, told));
        answer
    }

    fn owe(&mut self, one: Option<&str>, touched: Option<&HashSet<String>>, refused: bool) {
        let made = std::mem::take(&mut self.owed.sent);
        if made == 0 {
            return;
        }
        self.owed.made = made;
        self.owed.of = one.map(str::to_owned);
        self.owed
            .shown
            .retain(|id, _| self.snapshot.node(id).is_some());
        if refused {
            self.show_owed();
            return;
        }
        let mut need = |id: &String| {
            self.owed.shown.entry(id.clone()).or_default().needed = made;
        };
        match touched {
            Some(cards) => cards.iter().for_each(&mut need),
            None => self.refresh.visible.iter().for_each(&mut need),
        }
        if let Some(id) = &self.owed.of {
            need(id);
        }
    }

    fn show_owed(&self) {
        let Owed {
            made, of, shown, ..
        } = &self.owed;
        let own = of
            .as_ref()
            .map(|id| shown.get(id).map_or(*made, |card| card.shown));
        let whole = shown.values().map(|card| card.shown).min().unwrap_or(*made);
        for (touch, whole) in own
            .map(|own| (own, false))
            .into_iter()
            .chain([(whole, true)])
        {
            let own = true;
            touch::beat_of(self.owner, touch::What::Shown { touch, own, whole });
        }
    }

    fn pay(&mut self, previews: &Previews, fresh: bool, whole: bool) {
        if self.owed.made == 0 {
            return;
        }
        let visible = &self.refresh.visible;
        self.owed.shown.retain(|id, card| {
            if whole && !visible.contains(id) {
                return false;
            }
            let looked = previews.looked.get(id).copied();
            let busy = previews.displays.get(id).is_some_and(|card| card.busy);
            let waits = || previews.basis.again(id);
            let same = match looked {
                Some(true) => true,
                Some(false) => fresh && !(previews.late && waits()),
                None => whole && !waits(),
            };
            if same && !busy {
                let behind = previews.behind.get(id).copied();
                card.shown = behind.unwrap_or(previews.touch).max(card.shown);
            }
            card.shown < card.needed
        });
        self.show_owed();
        if self.owed.shown.is_empty() {
            self.owed.made = 0;
        }
    }

    fn settle(&mut self) {
        if self.owed.queued == 0 || !self.drawn() {
            return;
        }
        let busy = self.owed.made > 0 && self.owed.shown.keys().any(|id| self.busy(id));
        if busy {
            return;
        }
        self.owed.made = std::mem::take(&mut self.owed.queued);
        self.owed.shown.clear();
        self.show_owed();
        (self.owed.made, self.owed.sent) = (0, 0);
    }

    fn miss(&mut self, Previews { displays, left, .. }: Previews) {
        let mut lost = std::mem::replace(&mut self.previews.left, left);
        lost.retain(|id| displays.contains_key(id) && !self.previews.left.contains(id));
        if !lost.is_empty() {
            self.needs_layout = true;
            self.owe_faces(Some(lost));
        }
    }

    pub fn obsolete(&self, reply: &Reply) -> bool {
        if let Reply::Frame(Ok((previews, _)))
        | Reply::Layout {
            result: Ok(previews),
            ..
        } = reply
            && !self.previews.basis.accepts(&previews.basis)
        {
            return true;
        }
        self.stale_preview
            && match reply {
                Reply::Layout { .. } => !self.passing,
                Reply::Frame(_) => true,
                _ => false,
            }
    }

    pub fn receive(&mut self, reply: Reply) -> Result<(), Refusal> {
        if matches!(
            &reply,
            Reply::Ready { .. }
                | Reply::Ui { .. }
                | Reply::Edited(Edited {
                    library: Some(_),
                    ..
                })
        ) {
            self.studies.take();
        }
        if self.obsolete(&reply) {
            self.idle_frame = None;
            self.stale_preview = false;
            if matches!(reply, Reply::Layout { .. }) {
                let lost = self.painting.take();
                self.owe_faces(lost);
            }
            if self.state == State::Rendering {
                self.state = State::Idle;
            }
            if let Reply::Frame(Ok((previews, _)))
            | Reply::Layout {
                result: Ok(previews),
                ..
            } = reply
            {
                self.miss(previews);
            }
            return Ok(());
        }
        if let Reply::Disk(number, event) = reply {
            self.receive_event(number, event);
            return Ok(());
        }
        if matches!(reply, Reply::SimulationDue) {
            self.idle_frame = None;
            return Ok(());
        }
        if let Reply::Landed(result) = reply {
            if let Ok(mut landed) = result {
                let known = &self.snapshot.interfaces;
                landed.displays.retain(|id, _| known.contains_key(id));
                self.pay(&landed, true, false);
                self.previews.left = landed.left;
                self.snapshot.size_outputs(&landed.displays);
                self.early.shows(landed.displays.keys());
                self.previews.displays.extend(landed.displays);
            }
            self.act_late();
            return Ok(());
        }
        if let Reply::Kinds(kinds) = reply {
            if self.starting() || self.waiting() {
                self.sketch(*kinds);
            }
            return Ok(());
        }
        if matches!(reply, Reply::Lent) {
            if let Some(number) = self.fleet.inspect() {
                let fleet = self.fleet.clone();
                self.ask(move |live| {
                    let nodes = live
                        .interfaces()
                        .keys()
                        .filter(|id| live.runs(id))
                        .cloned()
                        .collect();
                    let reset = live
                        .memories(&nodes)
                        .map(|memories| {
                            memories
                                .into_iter()
                                .filter(|(_, m)| m.is_null())
                                .map(|(id, _)| id)
                                .collect()
                        })
                        .map_err(|e| e.to_string());
                    fleet.inspected(number, reset);
                });
            }
            self.idle_frame = None;
        }
        if matches!(reply, Reply::Nudge | Reply::Lent) {
            return Ok(());
        }
        if let Reply::SourcesChanged(mut checks) = reply {
            checks.anew |= self.dirty.as_ref().is_some_and(|dirty| dirty.anew);
            self.dirty = (!self.away()).then_some(checks);
            return Ok(());
        }
        let reloading = self.state == State::Reloading;
        if reloading {
            crate::touch::finish(crate::touch::CODE);
        }
        self.arriving |= matches!(reply, Reply::Ready { .. });
        if matches!(reply, Reply::Failed(_))
            || matches!(reply, Reply::Frame(_)) && std::mem::take(&mut self.arriving)
        {
            self.arriving = false;
            touch::beat_of(self.owner, touch::What::Finish(crate::touch::PROJECT));
        }
        let setting = self.state == State::Validating || self.travels();
        if matches!(reply, Reply::Edited(_)) {
            self.trace = Trace::None;
        }
        if reloading {
            self.reload_error = None;
        }
        let interrupted = self.state == State::Cancelling;
        if interrupted && let Some(handle) = &self.interrupt {
            handle.resume();
        }
        let passing =
            matches!(reply, Reply::Layout { .. }) && std::mem::take(&mut self.stale_preview);
        if !passing || self.state == State::Rendering {
            self.state = State::Idle;
            self.editing = false;
        }
        let mut result = Ok(());
        let size_outputs = matches!(
            reply,
            Reply::Ready { .. } | Reply::Edited(_) | Reply::Ui { .. }
        );
        match reply {
            Reply::Canvas(_) => {
                self.workspace_error = None;
                self.file.iter_mut().for_each(file::File::restored);
                self.reconcile_config();
            }
            Reply::RestoreFailed(error) => {
                self.workspace_error = Some(file::Problem::Broken(error));
                self.file.iter_mut().for_each(file::File::refused);
            }
            Reply::ReloadStatus(error) => self.reload_error = error,
            Reply::ReloadAgain(checks) => _ = self.dirty.get_or_insert(checks),
            Reply::Ui {
                library,
                port_cap,
                displays,
                files,
            } => {
                if !self.send(Job::CommitUi(library.clone(), port_cap.clone(), files)) {
                    return Err("Worker stopped".into());
                }
                self.library = library;
                self.snapshot.port_cap = port_cap;
                self.previews.displays = displays;
                self.idle_frame = None;
            }
            Reply::Transport(status, _) => {
                if self.status.rate != status.rate {
                    self.needs_layout = true;
                    self.owe_faces(Some(self.refresh.visible.iter().cloned().collect()));
                }
                self.status = status;
                self.owe(None, None, false);
            }
            Reply::Disk(..)
            | Reply::Opened(..)
            | Reply::Kinds(_)
            | Reply::SourcesChanged(_)
            | Reply::SimulationDue
            | Reply::Landed(_)
            | Reply::Learned { .. }
            | Reply::Sent(..)
            | Reply::Asked(_)
            | Reply::Lent
            | Reply::Nudge => {
                unreachable!("handled independently of worker jobs")
            }
            Reply::Ready {
                controls,
                workspace,
                warning,
                library,
                snapshot,
                interrupt,
                ..
            } => {
                self.sketched = false;
                self.replace_snapshot(snapshot);
                self.listen(interrupt);
                let cards = self.cards.take();
                if cards.is_none() {
                    self.early = Early::default();
                }
                if let Some(controls) = controls {
                    self.previews = *controls;
                    self.early.shows(self.previews.displays.keys());
                    for (id, next) in &mut self.previews.displays {
                        let last = cards.as_ref().and_then(|cards| cards.displays.get(id));
                        if let Some(last) = last.filter(|last| last.same_layout(next)) {
                            self.early.knows(id, std::mem::replace(next, last.clone()));
                        }
                    }
                    if let Some(cards) = cards {
                        for (id, last) in &cards.displays {
                            let displays = &mut self.previews.displays;
                            displays.entry(id.clone()).or_insert_with(|| last.clone());
                        }
                    }
                    self.needs_layout = false;
                    self.touched = Some(HashSet::new());
                    self.painting = Some(HashSet::new());
                } else {
                    for node in &self.snapshot.graph.nodes {
                        self.previews
                            .displays
                            .insert(node.id.clone(), library[node.kind.as_str()].display.clone());
                    }
                }
                self.library = library;
                self.reload_error = warning;
                if workspace.is_ok() {
                    self.file.iter_mut().for_each(file::File::restored);
                }
                self.workspace_error = workspace.err().map(file::Problem::Broken);
                self.reconcile_config();
                self.install();
            }
            Reply::Edited(Edited {
                start,
                drawing,
                package,
                layout,
                checked,
                replacement,
                snapshot,
                error,
                faces,
                basis,
                library,
                ..
            }) => {
                if let Some(start) = start
                    && let Some(id) = &self.making
                    && let Some(ongoing) = self.unfinished.get_mut(id)
                {
                    *ongoing = start;
                }
                if let Some((result, modified)) = package.map(|done| *done) {
                    if modified && result.is_ok() {
                        self.dirty.get_or_insert_with(Checks::new);
                    }
                    self.package_message = Some(result);
                }
                let restored = layout.is_some();
                if let Some((_, controls)) = layout {
                    self.unfinished.clear();
                    self.resume_reload();
                    self.setting = None;
                    self.previews = *controls;
                    self.workspace_error = None;
                    self.file.iter_mut().for_each(file::File::restored);
                } else if library.is_some() && self.workspace_error.is_some() {
                    self.restore = true;
                }
                let replaced = replacement.is_some();
                if let Some(next) = replacement {
                    self.jobs = next.jobs;
                    if self.fleet.station().active() {
                        self.show_to_guests()
                    }
                    self.listen(next.interrupt);
                    self.asked.clear();
                    self.popup = None;
                }
                if let Some(library) = library {
                    self.library = library;
                }
                let nodes = &snapshot.graph.nodes;
                let mut same = setting
                    && !restored
                    && !replaced
                    && self.previews.displays.len() == nodes.len()
                    && self.snapshot.graph.nodes.len() == nodes.len();
                for (old, node) in self.snapshot.graph.nodes.iter().zip(nodes) {
                    if old.id != node.id {
                        same = false;
                    } else if replaced || old.kind != node.kind {
                        self.previews.errors.remove(&node.id);
                        self.previews
                            .displays
                            .insert(node.id.clone(), self.library[&node.kind].display.clone());
                    }
                }
                if !same {
                    self.previews
                        .displays
                        .retain(|id, _| snapshot.interfaces.contains_key(id));
                }
                self.previews.basis.update(basis);
                self.early.shows(faces.keys());
                self.previews.displays.extend(faces);
                if !same {
                    for node in nodes {
                        if !self.previews.displays.contains_key(&node.id) {
                            let display = self.library[&node.kind].display.clone();
                            self.previews.displays.insert(node.id.clone(), display);
                        }
                    }
                }
                let toolkit =
                    reloading && !Arc::ptr_eq(&self.snapshot.port_cap, &snapshot.port_cap);
                let same_scene = reloading
                    && !toolkit
                    && !replaced
                    && self
                        .snapshot
                        .graph
                        .nodes
                        .iter()
                        .map(|n| &n.kind)
                        .eq(snapshot.graph.nodes.iter().map(|n| &n.kind));
                let focused = setting && !checked.is_empty() && self.snapshot.same_links(&snapshot);
                let changed = if toolkit || replaced || restored {
                    self.deferred.clear();
                    None
                } else if self.snapshot.graph.ticks != snapshot.graph.ticks {
                    Some(self.refresh.visible.iter().cloned().collect())
                } else if focused {
                    Some(checked.into_iter().collect())
                } else {
                    let mut cards = self.changed_faces(&snapshot);
                    cards.extend(checked);
                    Some(cards)
                };
                let rewired = self.replace_snapshot(snapshot);
                let touched = changed.map(|changed| {
                    let (cards, later) = self.reached(&changed);
                    self.deferred.extend(later);
                    self.deferred
                        .retain(|id| !cards.contains(id) && self.snapshot.node(id).is_some());
                    cards
                });
                let one = self.making.clone().filter(|_| setting);
                self.owe(one.as_deref(), touched.as_ref(), error.is_some());
                self.reconcile_config();
                self.idle_frame = None;
                if drawing {
                    self.state = State::Rendering;
                    self.paint_due = false;
                    if rewired {
                        self.needs_layout = true;
                        self.owe_faces(touched);
                    } else {
                        self.painting = touched;
                    }
                    self.refresh.ask(false);
                    self.moving = self.making.iter().cloned().collect();
                } else if restored {
                    self.needs_layout = error.is_some();
                    self.touched = error.is_none().then(HashSet::new);
                } else if !same_scene {
                    self.needs_layout = true;
                    self.owe_faces(touched);
                }
                if !interrupted && let Some(error) = error {
                    result = Err(error);
                }
            }
            Reply::Layout { result, sampled } => {
                if (sampled || self.pending.is_empty() || self.refresh.owed()) && !interrupted {
                    let Some(mut layout) = self.unless_fallen(result) else {
                        let lost = self.painting.take();
                        self.owe_faces(lost);
                        return Ok(());
                    };
                    self.refresh.arrive();
                    self.pay(&layout, sampled, false);
                    let looked = std::mem::take(&mut layout.looked);
                    self.pace.arrive(looked, layout.took, Instant::now());
                    self.painting = Some(HashSet::new());
                    if let Some(at) = self.unseen.take() {
                        self.lag = at.elapsed();
                    }
                    if !layout.transitioning {
                        self.moving.clear();
                    }
                    if layout.late {
                        self.idle_frame = None;
                    }
                    layout.flowing = std::mem::take(&mut self.previews.flowing);
                    layout.errors = std::mem::take(&mut self.previews.errors);
                    layout
                        .errors
                        .retain(|id, _| self.snapshot.interfaces.contains_key(id));
                    self.snapshot.size_outputs(&layout.displays);
                    let mut displays = std::mem::take(&mut self.previews.displays);
                    self.early.shows(layout.displays.keys());
                    displays.extend(std::mem::take(&mut layout.displays));
                    layout.displays = displays;
                    let mut basis = std::mem::take(&mut self.previews.basis);
                    basis.update(std::mem::take(&mut layout.basis));
                    layout.basis = basis;
                    self.previews = layout;
                } else {
                    let lost = self.painting.take();
                    self.owe_faces(lost);
                    if let Ok(previews) = result {
                        self.miss(previews);
                    }
                }
            }
            Reply::Frame(result) => {
                if self.pending.is_empty() && !interrupted {
                    let Some((previews, status)) = self.unless_fallen(result) else {
                        return Ok(());
                    };
                    self.refresh.arrive();
                    self.pay(&previews, true, true);
                    let looked = previews.looked;
                    self.pace.arrive(looked, previews.took, Instant::now());
                    self.previews.basis.update(previews.basis);
                    let wake = previews.shows_clock && !status.active;
                    if !previews.transitioning {
                        self.moving.clear();
                    }
                    let moves = status.runs() && (previews.scrolling || wake);
                    if previews.late || previews.transitioning || moves {
                        self.idle_frame = None;
                    }
                    self.status = status;
                    self.previews.channels = previews.channels;
                    self.previews.sample = previews.sample;
                    self.previews.flowing = previews.flowing;
                    self.snapshot.size_outputs(&previews.displays);
                    for id in &previews.hidden {
                        if let Some(display) = self.previews.displays.get_mut(id) {
                            Arc::make_mut(display).drop_images();
                        }
                    }
                    self.previews.hidden = previews.hidden;
                    self.previews.left = previews.left;
                    self.early.shows(previews.displays.keys());
                    self.previews.displays.extend(previews.displays);
                    self.previews.errors = previews.errors;
                } else if let Ok((previews, _)) = result {
                    self.miss(previews);
                }
            }
            Reply::Failed(error) => {
                self.stop();
                if std::mem::take(&mut self.sketched) {
                    self.replace_snapshot(Snapshot::default());
                    self.previews = Previews::default();
                }
                self.workspace_error = Some(file::Problem::Broken(error));
            }
        }
        if size_outputs {
            self.snapshot.size_outputs(&self.previews.displays);
        }
        self.act_late();
        self.settle();
        result
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.fleet.close();
        if let Some(handle) = &self.interrupt {
            handle.end();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::Fixture;
    use crate::{
        editor::clipboard::Aim,
        patience::{self, pause, poll, soon},
        shown::look,
    };
    use futures::StreamExt;

    fn previews(raw: BTreeMap<String, Value>, errors: BTreeMap<String, String>) -> Previews {
        let decode = |(id, value): (String, _)| {
            let display = serde_json::from_value(value).unwrap_or_else(|e| Display::failed(&e));
            (id, Arc::new(display))
        };
        Previews {
            displays: raw.into_iter().map(decode).collect(),
            errors,
            ..Default::default()
        }
    }

    fn lamp(display: &Display) -> Option<[u8; 3]> {
        use crate::editor::surface::{Command, Fill};
        let mut lamp = None;
        display.visit(&mut |part| {
            let last = part
                .canvas
                .as_ref()
                .and_then(|drawing| drawing.commands.last());
            if let Some(Command::Rect {
                fill: Some(Fill::Solid(color)),
                ..
            }) = last.map(|command| &**command)
            {
                let color = gpui::Rgba::from(*color);
                let color = [color.r, color.g, color.b].map(|n| (n * 255.).round() as u8);
                lamp = lamp.or(Some(color));
            }
        });
        lamp
    }

    fn mixed(worker: &Worker) -> Option<[u8; 3]> {
        lamp(&worker.previews.displays["mix-3"])
    }

    async fn next(events: &mut asynchronous::UnboundedReceiver<Reply>) -> Reply {
        loop {
            let reply = soon(events.next()).await.expect("worker closed");
            if !matches!(reply, Reply::Kinds(_)) {
                return reply;
            }
        }
    }

    fn written(file: &std::path::Path) {
        patience::until(|| file.exists());
    }

    async fn next_from_graph(
        _worker: &mut Worker,
        events: &mut asynchronous::UnboundedReceiver<Reply>,
    ) -> Reply {
        next(events).await
    }

    fn readout(worker: &Worker, node: &str) -> String {
        let mut last = None;
        worker.previews.displays[node].visit(&mut |part| last = part.text.clone().or(last.take()));
        last.unwrap()
    }

    fn reading(worker: &Worker, node: &str) -> f64 {
        readout(worker, node).parse().unwrap()
    }

    async fn drain(
        worker: &mut Worker,
        events: &mut asynchronous::UnboundedReceiver<Reply>,
        ids: &[String],
    ) {
        loop {
            worker.request(ids.to_owned(), None);
            if worker.state == State::Idle {
                break;
            }
            let reply = next(events).await;
            let frame = matches!(reply, Reply::Frame(_));
            worker.receive(reply).unwrap();
            if frame && worker.status.active && worker.settled() {
                break;
            }
        }
    }
    async fn refused(
        worker: &mut Worker,
        events: &mut asynchronous::UnboundedReceiver<Reply>,
    ) -> Refusal {
        loop {
            if let Err(error) = worker.receive(next(events).await) {
                return error;
            }
        }
    }

    async fn until_edited(
        worker: &mut Worker,
        events: &mut asynchronous::UnboundedReceiver<Reply>,
    ) {
        loop {
            let reply = next(events).await;
            let edited = matches!(reply, Reply::Edited(_));
            worker.receive(reply).unwrap();
            if edited {
                return;
            }
        }
    }
    fn port(node: &str, name: &str) -> Endpoint {
        Endpoint {
            node: node.to_owned(),
            port: name.to_owned(),
        }
    }

    #[tokio::test]
    async fn saved_workspaces_do_not_depend_on_the_sample_colors() {
        let (folder, paths) = Paths::fixture();
        let color = folder.path().join("nodes/color.js");
        let source = std::fs::read_to_string(&color)
            .unwrap()
            .replace("hue:number", r#"hue:{"type":"choice","union":[{"type":"literal","literal":30},{"type":"literal","literal":120}]}"#);
        std::fs::write(&color, source).unwrap();
        {
            let (mut worker, mut events) = Worker::start_at(paths.clone());
            worker.receive(next(&mut events).await).unwrap();
            assert!(worker.can_save());
            assert_eq!(worker.snapshot.graph.nodes.len(), 3);
            assert!(worker.library["color"].rejected.is_none());
        }
        let saved = r#"{"nodes":{"green":{"kind":"color","values":{"hue":120}}}}"#;
        std::fs::write(folder.path().join("workspace.json"), saved).unwrap();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        assert!(worker.can_save(), "{:?}", worker.workspace_error);
        assert_eq!(worker.snapshot.interfaces.len(), 1);
        assert_eq!(worker.snapshot.interfaces["green"].config["hue"], 120);
    }

    #[tokio::test]
    async fn a_scene_stays_in_the_project_that_it_is_drawn_for() {
        let (_folder, other) = Paths::fixture();
        let scene = |value: u32| {
            let node = serde_json::json!({"kind":"@gemma/basics#number",
                "values":{"value":value}});
            serde_json::json!({"project":other.root, "nodes":{"n":node}}).to_string()
        };
        let checkout = Path::new(env!("CARGO_MANIFEST_DIR"));
        let (mut worker, mut events) = Worker::start_scene(scene(1));
        for value in [1, 2] {
            if value == 2 {
                worker.load_scene(scene(value));
            }
            while !worker.loaded() {
                worker.request(vec![], None);
                worker.receive(next(&mut events).await).unwrap();
            }
            assert_eq!(worker.workspace_error, None);
            assert_eq!(worker.reload_error, None);
            assert_eq!(worker.file(), None);
            assert_eq!(worker.snapshot.interfaces["n"].config["value"], value);
            let root = &worker.snapshot.project.root;
            assert_eq!(*root, checkout.real().unwrap());
        }
    }

    #[tokio::test]
    async fn missing_workspace_kind_recovers_when_its_source_arrives() {
        use std::fs;
        let (folder, paths) = Paths::fixture();
        let file = folder.path().join("workspace.json");
        let original = r#"{"nodes":{"late":{"kind":"new-source"}}}"#;
        fs::write(&file, original).unwrap();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        assert!(worker.can_save(), "{:?}", worker.workspace_error);
        let kind = &worker.snapshot.graph.nodes[0].kind;
        assert!(worker.library[kind].rejected.is_some());
        fs::write(
            folder.path().join("nodes/new-source.js"),
            "export default class { static test = 'out v:number'; execute() { return { v: 5 }; } }",
        )
        .unwrap();
        worker.receive(next(&mut events).await).unwrap();
        drain(&mut worker, &mut events, &["late".into()]).await;
        assert!(worker.snapshot.interfaces["late"].outputs.contains_key("v"));
        assert_eq!(fs::read_to_string(&file).unwrap(), original);
    }

    #[test]
    fn the_opening_sketch_keeps_both_ends_of_a_wire_hidden_by_default() {
        use crate::editor::catalog::NodeKind;
        let (folder, paths) = Paths::bare();
        let saved = r#"{"nodes":{"a":{"kind":"rack","inputs":{"feedback":"a.row0"}}}}"#;
        std::fs::write(folder.path().join("workspace.json"), saved).unwrap();
        let (mut worker, _events) = Worker::start_at(paths);
        let mut rack = NodeKind::unread("rack", None);
        rack.interface = serde_json::from_value(serde_json::json!({
            "config": {}, "inputs": {"feedback":{"type":"any"}}, "outputs": {},
            "outputGroups": {"row":{"shape":{"type":"any"},"members":[]}}
        }))
        .unwrap();
        rack.display = Arc::new(
            serde_json::from_value(serde_json::json!({
                "card":{"root":{},"ports":{"hidden":[["feedback"],[]],"outlets":{"row":0}}}
            }))
            .unwrap(),
        );
        let layout = worker.sketch(Kinds {
            library: Library::from([("rack".into(), Arc::new(rack))]),
            port_cap: worker.snapshot.port_cap.clone(),
            project: worker.snapshot.project.clone(),
            cards: None,
        });
        assert!(layout.is_some());
        assert!(worker.placeholders());
        let card = worker.previews.displays["a"].card.as_ref().unwrap();
        assert!(card.ports.hidden[0].is_empty());
        assert!(worker.snapshot.interfaces["a"].outputs.contains_key("row0"));
    }

    #[tokio::test]
    async fn a_project_with_a_missing_node_opens_again_with_its_last_cards() {
        use crate::editor::project_preview::{pack, unpack};
        let (folder, paths) = Paths::fixture();
        let file = folder.path().join("workspace.json");
        let saved = r#"{"nodes":{"late":{"kind":"new-source"}}}"#;
        std::fs::write(&file, saved).unwrap();
        let (mut worker, mut events) = Worker::start_at(paths.clone());
        worker.receive(next(&mut events).await).unwrap();
        let frame = patience::arrives(&worker.cards());
        let known = &worker.snapshot.interfaces;
        let kept = pack(
            &worker.written(),
            worker.named(),
            known,
            &HashMap::new(),
            &frame,
        )
        .unwrap();
        let file = Workspace::read(&file).unwrap();
        let cards = unpack(&kept, &file.graph).unwrap();
        let (mut again, _events) = Worker::start_at(paths);
        let layout = again.sketch(Kinds {
            library: Library::new(),
            port_cap: worker.snapshot.port_cap.clone(),
            project: worker.snapshot.project.clone(),
            cards: Some(cards.into()),
        });
        assert!(layout.is_some());
        assert!(!again.placeholders());
        assert_eq!(again.snapshot.graph, file.graph);
    }

    #[tokio::test]
    async fn a_press_on_the_last_card_goes_to_the_new_one() {
        use crate::editor::{
            project_preview::{pack, unpack},
            surface::Drag,
        };
        let (_folder, paths) = Paths::fixture();
        let path = paths.root.join("workspace.json");
        let saved = r#"{"nodes":{"a":{"kind":"button"},"b":{"kind":"button"}}}"#;
        std::fs::write(&path, saved).unwrap();
        let file = Workspace::read(&path).unwrap();
        let ids = ["a", "b"].map(str::to_owned);
        let (mut worker, mut events) = Worker::start_at(paths.clone());
        worker.receive(next(&mut events).await).unwrap();
        drain(&mut worker, &mut events, &ids).await;
        let frame = patience::arrives(&worker.cards());
        let (written, known) = (worker.written(), &worker.snapshot.interfaces);
        let kept = pack(&written, worker.named(), known, &HashMap::new(), &frame).unwrap();
        let cards = Arc::new(unpack(&kept, &file.graph).unwrap());
        let (replies, mut events) = asynchronous::unbounded();
        let mut loaded = file::Loaded::of(path, paths, &replies);
        loaded.cards = Some(cards.clone());
        let mut again = Worker::start_with(Origin::File(Box::new(loaded)), replies);
        again.sketch(Kinds {
            library: Library::new(),
            port_cap: worker.snapshot.port_cap.clone(),
            project: worker.snapshot.project.clone(),
            cards: Some(cards),
        });
        let mut pulls = vec![];
        for id in &ids {
            again.previews.displays[id].visit(&mut |part| {
                if let Some(Drag::Hand { name, .. }) = &part.drag {
                    pulls.push((id, name.clone()));
                }
            });
        }
        assert_eq!(pulls.len(), 2);
        for held in [true, false] {
            for (id, name) in &pulls {
                let event = serde_json::json!({"gesture":"drag","begin":held,"held":held});
                assert!(again.action(id, name, event));
            }
            while again.starting() {
                again.receive(next(&mut events).await).unwrap();
            }
            drain(&mut again, &mut events, &ids).await;
            for id in &ids {
                assert_eq!(again.snapshot.interfaces[id].config["pressed"], held);
            }
        }
    }

    #[tokio::test]
    async fn a_project_keeps_what_no_longer_fits() {
        let (folder, paths) = Paths::fixture();
        let file = folder.path().join("workspace.json");
        let saved = r#"{"nodes":{
            "a":{"kind":"number","values":{"value":4,"gone":1}},
            "b":{"kind":"math","inputs":{"a":"a.gone"}}
        }}"#;
        std::fs::write(&file, saved).unwrap();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        assert!(worker.can_save());
        let graph = &worker.snapshot.graph;
        assert!(graph.nodes[0].config.keys().eq(["value", "gone"]));
        assert_eq!(graph.connections.len(), 1);
        assert!(worker.snapshot.interfaces["a"].covers(false, "gone"));
        worker.save_workspace(Layout::default());
        worker.leave(false)();
        let kept = Workspace::read(&file).unwrap().graph;
        assert!(kept.same(&serde_json::from_str(saved).unwrap()));
    }

    #[tokio::test]
    async fn workspace_reload_keeps_live_cards_and_skips_temporary_defaults() {
        use std::fs;
        let (folder, paths) = Paths::fixture();
        fs::write(
            folder.path().join("nodes/marker.js"),
            r#"export default class {
              value = 0;
              static test = 'fields value:number; in value; out actual:number';
              execute({ value }) { return { actual: value }; }
              display(_, result) { return gp.text(this.value).child(gp.text(result?.actual ?? null)); }
            }"#,
        )
        .unwrap();
        let file = folder.path().join("workspace.json");
        let write = |x, value| {
            let workspace = serde_json::json!({
                "nodes":{"n":{"kind":"marker","at":[x,0],"values":{"value":value}}}
            });
            fs::write(&file, workspace.to_string()).unwrap();
        };
        write(0, 7);
        let (mut worker, mut events) = Worker::start_at(paths);
        let ids = ["n".to_string()];
        worker.receive(next(&mut events).await).unwrap();
        assert_eq!(
            worker.previews.displays["n"]
                .card
                .as_ref()
                .unwrap()
                .root
                .text
                .as_deref(),
            Some("7")
        );
        assert!(!worker.needs_layout);
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(reading(&worker, "n"), 7.);

        write(22, 7);
        worker.receive(next(&mut events).await).unwrap();
        worker.request(ids.to_vec(), None);
        let canvas = next(&mut events).await;
        assert!(matches!(canvas, Reply::Canvas(_)));
        worker.receive(canvas).unwrap();
        assert_eq!(reading(&worker, "n"), 7.);
        worker.request(ids.to_vec(), None);
        assert!(worker.state == State::Idle);

        write(44, 9);
        worker.receive(next(&mut events).await).unwrap();
        worker.request(ids.to_vec(), None);
        worker.receive(next(&mut events).await).unwrap();
        assert_eq!(
            worker.previews.displays["n"]
                .card
                .as_ref()
                .unwrap()
                .root
                .text
                .as_deref(),
            Some("9")
        );
        assert!(!worker.needs_layout);
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(reading(&worker, "n"), 9.);
    }

    #[tokio::test]
    async fn workspace_autosave_restart_and_external_repair() {
        use std::fs;
        let (folder, paths) = Paths::fixture();
        let file = folder.path().join("workspace.json");
        let (mut worker, mut events) = Worker::start_at(paths.clone());
        worker.receive(next(&mut events).await).unwrap();
        worker.queue(Edit::Add("number".into(), Pos::default()));
        drain(&mut worker, &mut events, &[]).await;
        worker.set_field("number-4", "value", serde_json::json!(42));
        drain(&mut worker, &mut events, &[]).await;
        worker.save_workspace(Layout::default());
        worker.leave(false)();

        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        drain(&mut worker, &mut events, &[]).await;
        assert_eq!(worker.snapshot.interfaces["number-4"].config["value"], 42);
        worker.save_workspace(Layout::default());
        assert!(worker.unsaved());
        worker.receive(next(&mut events).await).unwrap();
        assert!(!worker.unsaved());

        for bad in [
            r#"{"graph":"#,
            r#"{"name":"gemma"}"#,
            r#"{"nodes":{"n":{"kind":"number","inputs":{"value":"missing.value"}}}}"#,
        ] {
            fs::write(&file, bad).unwrap();
            worker.receive(next(&mut events).await).unwrap();
            drain(&mut worker, &mut events, &[]).await;
            assert!(worker.workspace_error.is_some());
            assert!(!worker.can_save());
            assert_eq!(worker.snapshot.interfaces["number-4"].config["value"], 42);
            worker.save_workspace(Layout::default());
            assert_eq!(fs::read_to_string(&file).unwrap(), bad);
        }
        let swap = folder.path().join("atomic-save");
        let fixed = r#"{"nodes":{"number-20":{"kind":"number","values":{"value":77}}}}"#;
        fs::write(&swap, fixed).unwrap();
        fs::rename(swap, &file).unwrap();
        worker.receive(next(&mut events).await).unwrap();
        drain(&mut worker, &mut events, &["number-20".into()]).await;
        assert!(worker.workspace_error.is_none());
        assert_eq!(worker.snapshot.interfaces.len(), 1);
        assert_eq!(worker.snapshot.interfaces["number-20"].config["value"], 77);
        assert!(worker.can_save());
        worker.queue(Edit::Add("number".into(), Pos::default()));
        drain(&mut worker, &mut events, &[]).await;
        assert!(worker.snapshot.interfaces.contains_key("number-21"));
        assert_eq!(fs::read_to_string(file).unwrap(), fixed);
    }

    #[tokio::test]
    async fn an_edit_of_a_group_tells_what_is_new_and_the_nodes_run_on() {
        use std::fs;
        async fn edit(
            worker: &mut Worker,
            events: &mut asynchronous::UnboundedReceiver<Reply>,
            edit: Edit,
        ) -> (Option<(String, Pos)>, Option<Endpoint>, Option<Refusal>) {
            worker.queue(edit);
            loop {
                worker.request(vec!["mix-3".into()], None);
                let reply = next(events).await;
                let news = match &reply {
                    Reply::Edited(Edited {
                        added, port, error, ..
                    }) => Some((added.clone(), port.as_deref().cloned(), error.clone())),
                    _ => None,
                };
                let _ = worker.receive(reply);
                if let Some(news) = news {
                    return news;
                }
            }
        }
        let (folder, paths) = Paths::fixture();
        let file = folder.path().join("workspace.json");
        let (mut worker, mut events) = Worker::start_at(paths.clone());
        worker.receive(next(&mut events).await).unwrap();
        let mix = ["mix-3".to_owned()];
        drain(&mut worker, &mut events, &mix).await;
        let before = mixed(&worker);
        assert!(before.is_some());

        let at = crate::editor::pos(44., -66.);
        let nodes = vec!["mix-3".to_owned(), "color-2".to_owned()];
        let (added, ..) = edit(&mut worker, &mut events, Edit::Group(nodes, at, vec![], 0)).await;
        assert_eq!(added, Some(("group-4".to_owned(), at)));
        assert_eq!(worker.snapshot.routes.home("mix-3"), Some("group-4"));
        assert!(worker.snapshot.interfaces.contains_key("group-4/out"));
        assert_eq!(mixed(&worker), before, "the display stays");
        drain(&mut worker, &mut events, &mix).await;
        assert_eq!(mixed(&worker), before);

        let add = Edit::AddTo("group-4".into(), "number".into(), at);
        worker.queue(add);
        assert_eq!(worker.pending_adds(None).count(), 0);
        let inside: Vec<_> = worker.pending_adds(Some("group-4")).collect();
        assert_eq!(inside, [("number", None, at)]);
        drain(&mut worker, &mut events, &mix).await;
        assert_eq!(worker.snapshot.routes.home("number-5"), Some("group-4"));

        let inlet = "group-4/in".to_owned();
        let (_, new, _) = edit(&mut worker, &mut events, Edit::AddPort(inlet.clone())).await;
        assert_eq!(new, Some(port(&inlet, "Input")));
        let taken = Edit::RenamePort(port(&inlet, "Input"), "Color".into());
        let (.., error) = edit(&mut worker, &mut events, taken).await;
        assert!(error.unwrap().text.contains("Color"));
        let name = Edit::RenamePort(port(&inlet, "Input"), "Glow".into());
        assert_eq!(
            edit(&mut worker, &mut events, name).await,
            Default::default()
        );
        let name = Edit::Rename("group-4".into(), "Warm mix".into());
        assert_eq!(
            edit(&mut worker, &mut events, name).await,
            Default::default()
        );

        worker.save_workspace(Layout::default());
        let graph = worker.snapshot.graph.clone();
        worker.leave(false)();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        assert!(worker.snapshot.graph.same(&graph));
        assert_eq!(graph.groups[0].name, "Warm mix");
        assert_eq!(graph.groups[0].inputs, ["Color", "Glow"]);
        drain(&mut worker, &mut events, &mix).await;
        assert_eq!(mixed(&worker), before);
        let (gone, ..) = edit(&mut worker, &mut events, Edit::Ungroup("group-4".into())).await;
        assert_eq!(gone, None);
        assert!(worker.snapshot.graph.groups.is_empty());
        drain(&mut worker, &mut events, &mix).await;
        assert_eq!(mixed(&worker), before);

        let saved = r#"{"nodes":{"group-20":{"name":"Late","nodes":{"n":{"kind":"number"}}}}}"#;
        fs::write(&file, saved).unwrap();
        worker.receive(next(&mut events).await).unwrap();
        drain(&mut worker, &mut events, &[]).await;
        assert_eq!(worker.workspace_error, None);
        let add = Edit::Add("number".into(), Pos::default());
        let (added, ..) = edit(&mut worker, &mut events, add).await;
        assert_eq!(added.unwrap().0, "number-21");
    }

    #[tokio::test]
    async fn a_graph_change_draws_only_the_cards_in_view() {
        let (folder, paths) = Paths::fixture();
        std::fs::write(
            folder.path().join("nodes/timer.js"),
            r#"export default class {
                static test = 'out t:number';
                execute() { return { t: performance.now() }; }
                display(_, result) { return gp.text(result?.t ?? 0); }
            }"#,
        )
        .unwrap();
        std::fs::write(
            folder.path().join("workspace.json"),
            r#"{"ticks":1000,"nodes":{
                "outside":{"kind":"timer"},
                "group":{"name":"Timers","nodes":{
                    "inside":{"kind":"timer"},
                    "second":{"kind":"timer"},
                    "third":{"kind":"timer"}
                }}
            }}"#,
        )
        .unwrap();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        worker.queue(Edit::Transport(Command::Play));
        let visible = ["outside".to_owned()];
        worker.request_view(visible.to_vec(), None, None);
        drain(&mut worker, &mut events, &visible).await;
        let last = reading(&worker, "inside");
        worker.queue(Edit::Rename("outside".into(), "Now".into()));
        loop {
            worker.request_view(visible.to_vec(), None, None);
            let reply = next(&mut events).await;
            if let Reply::Layout {
                result: Ok(layout), ..
            } = &reply
            {
                let drawn: Vec<_> = layout.displays.keys().map(String::as_str).collect();
                assert_eq!(drawn, ["outside"]);
                worker.receive(reply).unwrap();
                break;
            }
            worker.receive(reply).unwrap();
        }
        assert_eq!(reading(&worker, "inside"), last);
        let open = ["inside".to_owned()];
        for _ in 0..30 {
            worker.request_view(open.to_vec(), None, None);
            worker.receive(next(&mut events).await).unwrap();
            if reading(&worker, "inside") > last {
                return;
            }
        }
        panic!("The clock did not advance when the group opened");
    }

    #[tokio::test]
    async fn a_graph_change_passes_a_waiting_frame_without_extra_ticks() {
        let (folder, paths) = Paths::fixture();
        std::fs::write(
            folder.path().join("nodes/slow.js"),
            r#"const cell = new Int32Array(new SharedArrayBuffer(4));
            export default class {
                static test = 'out t:number';
                execute() {
                    Atomics.wait(cell, 0, 0, 25);
                    return { t: performance.now() };
                }
            }"#,
        )
        .unwrap();
        std::fs::write(
            folder.path().join("workspace.json"),
            r#"{"ticks":1000,"nodes":{"slow":{"kind":"slow"},"gone":{"kind":"number"}}}"#,
        )
        .unwrap();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        worker.queue(Edit::Transport(Command::Play));
        drain(&mut worker, &mut events, &[]).await;
        let (start, wait) = mpsc::channel();
        let (release, blocked) = mpsc::channel();
        worker.ask(move |_| {
            start.send(()).unwrap();
            patience::arrives(&blocked);
        });
        patience::arrives(&wait);
        let before = worker.walked();
        let walked = worker.walked.clone();
        worker.request_view(vec!["slow".into()], None, None);
        worker.queue(Edit::Delete(HashSet::from(["gone".into()])));
        let taken = worker.ask(move |live| {
            (
                walked.load(Ordering::Relaxed),
                !live.interfaces().contains_key("gone"),
            )
        });
        release.send(()).unwrap();
        let (after, gone) = patience::arrives(&taken);
        assert!(
            gone && after - before <= 1,
            "gone {gone}, {before} to {after}"
        );
        until_edited(&mut worker, &mut events).await;
        assert!(worker.snapshot.node("gone").is_none());
    }

    #[tokio::test]
    async fn new_nodes_come_with_the_faces_of_their_own_values() {
        let (folder, paths) = Paths::fixture();
        std::fs::write(
            folder.path().join("nodes/marker.js"),
            r#"export default class {
              value = 0;
              static test = 'fields value:number; in value';
              display() { return gp.text(this.value); }
            }"#,
        )
        .unwrap();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        drain(&mut worker, &mut events, &[]).await;
        let clip = r#"{"nodes":{"m":{"kind":"marker","values":{"value":7}}}}"#;
        let paste = Paste {
            name: "duplicate",
            clip: Workspace::parse(clip.as_bytes()).unwrap(),
            canvas: None,
            feeds: vec![],
            aim: Aim::At(Pos::default()),
        };
        worker.queue(Edit::Paste(Box::new(paste)));
        worker.queue(Edit::Swap("mix-3".into(), "marker".into(), Pos::default()));
        for (id, shown) in [("marker-4", "7"), ("marker-5", "0")] {
            worker.request(vec![], None);
            let reply = next(&mut events).await;
            assert!(
                matches!(&reply, Reply::Edited(Edited { pasted, error: None, .. })
                if pasted.is_some() == (id == "marker-4"))
            );
            worker.receive(reply).unwrap();
            assert_eq!(readout(&worker, id), shown);
        }
        let before = worker.library.clone();
        worker.queue(Edit::Delete(HashSet::from(["marker-4".to_owned()])));
        drain(&mut worker, &mut events, &[]).await;
        assert!(!worker.previews.displays.contains_key("marker-4"));
        assert!(before.keys().eq(worker.library.keys()));
    }

    #[tokio::test]
    async fn opening_an_empty_input_keeps_the_same_swatch() {
        let (_folder, paths) = Paths::fixture();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        drain(&mut worker, &mut events, &["mix-3".into()]).await;
        let shown = mixed(&worker);
        assert!(shown.is_some());
        let inputs = worker.snapshot.interfaces["mix-3"].inputs.len();
        let mut change = async |edit: Edit| {
            worker.queue(edit);
            worker.request(vec![], None);
            loop {
                let reply = next(&mut events).await;
                if let Reply::Edited(Edited { faces, error, .. }) = &reply {
                    assert_eq!(*error, None);
                    let ids: Vec<_> = faces.keys().cloned().collect();
                    worker.receive(reply).unwrap();
                    assert_eq!(mixed(&worker), shown);
                    return (ids, worker.snapshot.interfaces["mix-3"].inputs.len());
                }
                worker.receive(reply).unwrap();
            }
        };
        let more = Endpoint {
            node: "mix-3".into(),
            port: "color".into(),
        };
        let (drawn, now) = change(Edit::OpenInput(more)).await;
        assert_eq!(now, inputs + 1);
        assert!(drawn.is_empty());
        let red = Values::from([("hue".into(), serde_json::json!(0))]);
        let set = Edit::Set {
            id: "color-1".into(),
            values: red,
            scrub: None,
        };
        assert!(change(set).await.0.is_empty());
    }

    #[tokio::test]
    async fn starting_at_empty_inputs_creates_two_branches_from_one_output() {
        let (_folder, paths) = Paths::fixture();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        worker.queue(Edit::Add("button".into(), Pos::default()));
        worker.queue(Edit::Add("counter".into(), Pos::default()));
        let output = port("button-4", "pressed");
        for name in ["trigger", "reset"] {
            worker.queue(Edit::Connect(
                WireSource::EmptyInput(port("counter-5", name)),
                output.clone(),
            ));
        }
        drain(&mut worker, &mut events, &["counter-5".into()]).await;
        for name in ["trigger", "reset"] {
            let input = port("counter-5", name);
            assert!(
                worker
                    .snapshot
                    .graph
                    .connections
                    .iter()
                    .any(|wire| wire.from == output && wire.to == input)
            );
        }
    }

    #[tokio::test]
    async fn a_project_that_listens_opens_paused() {
        for (kind, plays) in [("quiet", true), ("ear", false)] {
            let (folder, paths) = Paths::fixture();
            for (name, value) in [("quiet", "null"), ("ear", "read('sound:')")] {
                let source = format!(
                    "import {{ read }} from '@gemma/core';
                    export default class {{
                        static test = 'out s:sound';
                        execute() {{ return {{ s: {value} }}; }}
                        display() {{ return gp.div(); }}
                    }}"
                );
                std::fs::write(folder.path().join(format!("nodes/{name}.js")), source).unwrap();
            }
            let saved = serde_json::json!({"nodes":{"n":{"kind":kind}}});
            std::fs::write(folder.path().join("workspace.json"), saved.to_string()).unwrap();
            let (mut worker, mut events) = Worker::start_at(paths);
            worker.receive(next(&mut events).await).unwrap();
            let ids = ["n".to_owned()];
            drain(&mut worker, &mut events, &ids).await;
            assert_eq!(worker.status.running, plays, "{kind}");
            worker.queue(Edit::Transport(Command::Play));
            drain(&mut worker, &mut events, &ids).await;
            assert!(worker.status.running);
        }
    }

    #[tokio::test]
    async fn a_socket_is_heard_where_nothing_moves() {
        let line = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let source = format!(
            "import {{ read }} from '@gemma/core';
            export default class {{
                static test = 'out on:boolean';
                execute() {{ return {{ on: read('ws://{}') !== null }}; }}
                display() {{ return gp.div(); }}
            }}",
            line.local_addr().unwrap()
        );
        let (folder, paths) = Paths::fixture();
        std::fs::write(folder.path().join("nodes/ear.js"), source).unwrap();
        let saved = serde_json::json!({"nodes":{"n":{"kind":"ear"}}});
        std::fs::write(folder.path().join("workspace.json"), saved.to_string()).unwrap();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        let dialled = std::thread::spawn(move || line.accept().is_ok());
        worker.request(vec!["n".into()], None);
        patience::until(|| dialled.is_finished());
    }

    #[tokio::test]
    async fn a_picture_opens_during_a_pause() {
        let (folder, paths) = Paths::fixture();
        std::fs::copy("tests/images/cutout.png", folder.path().join("a.png")).unwrap();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        worker.queue(Edit::Transport(Command::Pause));
        worker.queue(Edit::Add("image".into(), Pos::default()));
        let ids = ["image-4".to_owned()];
        drain(&mut worker, &mut events, &ids).await;
        worker.set_field("image-4", "file", Value::String("a.png".into()));
        drain(&mut worker, &mut events, &ids).await;
        let position = worker.status.position;
        let image = port("image-4", "image");
        while !worker.drawn() || !worker.previews.flowing.contains(&image) {
            worker.request(ids.to_vec(), None);
            worker.receive(next(&mut events).await).unwrap();
            drain(&mut worker, &mut events, &ids).await;
        }
        assert!(!worker.previews.displays["image-4"].busy);
        assert_eq!(worker.status.position, position);
    }

    #[tokio::test]
    async fn paused_edits_set_levels_and_only_ticks_can_count_presses() {
        let (_folder, paths) = Paths::fixture();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        worker.queue(Edit::Transport(Command::Pause));
        worker.queue(Edit::Add("button".into(), Pos::default()));
        worker.queue(Edit::Add("counter".into(), Pos::default()));
        worker.queue(Edit::Connect(
            WireSource::Output(port("button-4", "pressed")),
            port("counter-5", "trigger"),
        ));
        let ids = ["counter-5".to_owned()];
        worker.queue(Edit::Transport(Command::Reset));
        drain(&mut worker, &mut events, &ids).await;
        let position = worker.status.position;
        assert!(!worker.status.running);
        for _ in 0..7 {
            worker.set_field("button-4", "pressed", Value::Bool(true));
            worker.set_field("button-4", "pressed", Value::Bool(false));
        }
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(worker.status.position, position);
        assert_eq!(
            worker.snapshot.interfaces["button-4"].config["pressed"],
            false
        );
        assert_eq!(reading(&worker, "counter-5"), 0.);
        for _ in 0..7 {
            worker.set_field("button-4", "pressed", Value::Bool(true));
            worker.queue(Edit::Transport(Command::Step));
            worker.set_field("button-4", "pressed", Value::Bool(false));
            worker.queue(Edit::Transport(Command::Step));
        }
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(reading(&worker, "counter-5"), 7.);
        assert_eq!(
            worker.status.position,
            14. / f64::from(worker.snapshot.graph.ticks)
        );
        worker.queue(Edit::Transport(Command::Reset));
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(reading(&worker, "counter-5"), 0.);
        assert_eq!(worker.status.position, 0.);
    }

    #[tokio::test]
    async fn a_preview_after_step_never_consumes_another_delayed_button_change() {
        let (_folder, paths) = Paths::fixture();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        worker.queue(Edit::Transport(Command::Pause));
        for kind in ["button", "delay", "counter"] {
            worker.queue(Edit::Add(kind.into(), Pos::default()));
        }
        for (from, to) in [
            (port("button-4", "pressed"), port("delay-5", "value")),
            (port("delay-5", "value"), port("counter-6", "trigger")),
        ] {
            worker.queue(Edit::Connect(WireSource::Output(from), to));
        }
        let ids = ["counter-6".to_owned()];
        worker.queue(Edit::Ticks(10));
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(worker.snapshot.graph.ticks, 10);
        assert!(!worker.status.running);
        assert_eq!(worker.status.position, 0.);
        for (tick, expected) in [0., 1., 1., 2., 2.].into_iter().enumerate() {
            worker.set_field("button-4", "pressed", Value::Bool(tick % 2 == 0));
            worker.queue(Edit::Transport(Command::Step));
            drain(&mut worker, &mut events, &ids).await;
            assert_eq!(worker.status.position, (tick + 1) as f64 / 10.);
            assert_eq!(reading(&worker, "counter-6"), expected);
        }
        worker.queue(Edit::Transport(Command::Rate(0.5)));
        worker.queue(Edit::Ticks(240));
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(worker.status.position, 0.);
        assert_eq!(worker.status.rate, 0.5);
        assert!(!worker.status.running);
        assert_eq!(reading(&worker, "counter-6"), 0.);
        worker.queue(Edit::Transport(Command::Step));
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(worker.status.position, 1. / 240.);
    }

    #[tokio::test]
    async fn a_save_keeps_the_starting_values_until_the_last_grip_is_released() {
        let (_folder, paths) = Paths::fixture();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        worker.queue(Edit::Transport(Command::Pause));
        let ids = ["color-1", "color-2"].map(str::to_owned);
        drain(&mut worker, &mut events, &ids).await;
        let mut before = worker.written().nodes[0].config.clone();
        worker.begin_drag(&ids[0]);
        worker.drag_field(&ids[0], "hue", 100.into());
        drain(&mut worker, &mut events, &ids).await;
        worker.begin_drag(&ids[0]);
        worker.drag_field(&ids[0], "brightness", 0.3.into());
        worker.set_field(&ids[1], "hue", 47.into());
        worker.set_field(&ids[0], "saturation", 0.8.into());
        before.insert("saturation".into(), 0.8.into());
        drain(&mut worker, &mut events, &ids).await;
        assert!(!worker.end_drags(Some(&ids[0])));
        let saved = worker.written();
        assert_eq!(saved.nodes[0].config, before);
        assert_eq!(saved.nodes[1].config["hue"], 47);
        worker.drag_field(&ids[0], "hue", 120.into());
        assert!(!worker.end_drags(None));
        assert_eq!(worker.written().nodes[0].config, before);
        drain(&mut worker, &mut events, &ids).await;
        assert!(worker.end_drags(None));
        let saved = worker.written();
        assert_eq!(saved.nodes[0].config["hue"], 120);
        assert_eq!(saved.nodes[0].config["brightness"], 0.3);
    }

    #[tokio::test]
    async fn a_saturated_input_queue_still_accepts_a_button_release_and_reset() {
        let (_folder, paths) = Paths::fixture();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        worker.queue(Edit::Transport(Command::Pause));
        worker.queue(Edit::Add("button".into(), Pos::default()));
        let ids = ["button-4".to_owned()];
        drain(&mut worker, &mut events, &ids).await;
        let root = &worker.previews.displays["button-4"]
            .card
            .as_ref()
            .unwrap()
            .root;
        let Some(crate::editor::surface::Drag::Hand { name, .. }) = &root.drag else {
            panic!()
        };
        let name = name.clone();
        let event =
            |held| serde_json::json!({"gesture":"drag","begin":held,"held":held,"x":0,"y":0});
        worker.action("button-4", &name, event(true));
        let reply = next(&mut events).await;
        let now = Stamp {
            drag: false,
            at: Instant::now(),
            step: 0,
            touch: 0,
        };
        worker
            .pending
            .extend((0..MAX_PENDING).map(|_| (now, Edit::Delete(HashSet::new()))));
        for _ in 0..3 {
            worker.set_field("color-1", "hue", serde_json::json!(120));
        }
        assert!(worker.input_queue_full());
        assert_eq!(worker.snapshot.interfaces["color-1"].config["hue"], 8);
        assert!(worker.action("button-4", &name, event(false)));
        assert_eq!(worker.pending.len(), MAX_PENDING + 2);
        worker.pending.drain(..MAX_PENDING);
        worker.receive(reply).unwrap();
        drain(&mut worker, &mut events, &ids).await;
        let (_, why) = worker.status.fell.as_ref().unwrap();
        assert!(why.contains("Too many changes"), "{why}");
        worker.queue(Edit::Transport(Command::Reset));
        drain(&mut worker, &mut events, &ids).await;
        assert!(worker.status.fell.is_none() && !worker.input_queue_full());
        assert_eq!(
            worker.snapshot.interfaces["button-4"].config["pressed"],
            false
        );
    }

    type Desk = (
        tempfile::TempDir,
        Worker,
        asynchronous::UnboundedReceiver<Reply>,
    );

    async fn counting_taps() -> Desk {
        let folder = tempfile::tempdir_in("target").unwrap();
        let root = folder.path().to_owned();
        std::fs::create_dir(root.join("nodes")).unwrap();
        for (name, source) in [
            (
                "tap",
                r#"export default class {
                    pressed = false;
                    static test = 'fields pressed:boolean; in pressed; out on:boolean';
                    execute({ pressed }) { return { on: pressed }; }
                    display(_, result) { return gp.text(Number(result?.on ?? false)); }
                }"#,
            ),
            (
                "count",
                r#"export default class {
                    static test = 'in on:boolean; out n:number';
                    before = false;
                    n = 0;
                    execute({ on }) {
                        if (on && !this.before) this.n++;
                        this.before = on;
                        return { n: this.n };
                    }
                    display() { return gp.text(this.n); }
                }"#,
            ),
        ] {
            std::fs::write(root.join(format!("nodes/{name}.js")), source).unwrap();
        }
        std::fs::write(
            root.join("workspace.json"),
            serde_json::json!({"nodes":{
                "b":{"kind":"tap"},
                "c":{"kind":"count","inputs":{"on":"b.on"}}
            }})
            .to_string(),
        )
        .unwrap();
        let (mut worker, mut events) = Worker::start_at(Paths { root });
        worker.receive(next(&mut events).await).unwrap();
        assert_eq!(worker.workspace_error, None);
        (folder, worker, events)
    }

    async fn settle_taps(
        worker: &mut Worker,
        events: &mut asynchronous::UnboundedReceiver<Reply>,
        ids: &[String],
    ) {
        while worker.status.active {
            worker.request(ids.to_owned(), None);
            worker.receive(next(events).await).unwrap();
        }
        drain(worker, events, ids).await;
    }

    async fn tapped(desk: &mut Desk, hz: u32, paused: bool, taps: usize) -> u64 {
        let (_, worker, events) = desk;
        let ids = ["b".to_owned(), "c".to_owned()];
        worker.queue(Edit::Transport(Command::Pause));
        worker.queue(Edit::Ticks(hz));
        drain(worker, events, &ids).await;
        let count = |worker: &Worker| reading(worker, "c") as u64;
        let before = count(worker);
        let start = Instant::now();
        let from = worker.status.position;
        if !paused {
            worker.queue(Edit::Transport(Command::Play));
        }
        for _ in 0..taps {
            worker.set_field("b", "pressed", true.into());
            worker.set_field("b", "pressed", false.into());
        }
        for (stamp, _) in &mut worker.pending {
            stamp.at = start;
        }
        while !worker.pending.is_empty() || worker.state != State::Idle {
            worker.dispatch_controls();
            worker.receive(next(events).await).unwrap();
        }
        if paused {
            assert_eq!(worker.status.position, from);
            worker.queue(Edit::Transport(Command::Step));
        }
        drain(worker, events, &ids).await;
        if !paused && hz > 1 {
            settle_taps(worker, events, &ids).await;
        }
        let time = worker.status.position - from;
        let limit = if paused {
            0.
        } else {
            start.elapsed().as_secs_f64()
        };
        assert!(
            time <= limit + 1.001 / f64::from(hz),
            "{time} s in {limit} s"
        );
        if hz > 1 {
            assert_eq!(reading(worker, "b"), 0.);
        }
        count(worker) - before
    }

    #[tokio::test]
    async fn taps_within_one_tick_all_reach_the_graph() {
        let mut desk = counting_taps().await;
        for hz in [20, 100, 120, 1000] {
            assert_eq!(tapped(&mut desk, hz, false, 6).await, 6, "{hz} Hz");
        }
        let (_, worker, events) = &mut desk;
        let ids = ["b".to_owned(), "c".to_owned()];
        for n in 1..=3 {
            let before = reading(worker, "c");
            worker.set_field("b", "pressed", true.into());
            worker.set_field("b", "pressed", false.into());
            drain(worker, events, &ids).await;
            settle_taps(worker, events, &ids).await;
            assert_eq!(
                reading(worker, "c"),
                before + 1.,
                "tap {n} on a graph at rest"
            );
        }
        assert_eq!(tapped(&mut desk, 100, true, 6).await, 1);
        assert!(tapped(&mut desk, 1, false, 20).await < 20);
    }

    #[tokio::test]
    async fn a_second_press_of_space_undoes_the_first_before_it_arrives() {
        let (_folder, paths) = Paths::fixture();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        let ids = ["mix-3".to_owned()];
        drain(&mut worker, &mut events, &ids).await;
        for (presses, runs) in [(2, true), (3, false), (2, false), (1, true)] {
            for _ in 0..presses {
                worker.set_field("color-1", "hue", serde_json::json!(presses));
                worker.play_or_pause();
            }
            assert_eq!(worker.will_run(), runs);
            drain(&mut worker, &mut events, &ids).await;
            assert_eq!(worker.status.running, runs);
            assert_eq!(worker.will_run(), runs);
        }
        worker.play_or_pause();
        worker.play_or_pause();
        drain(&mut worker, &mut events, &ids).await;
        assert!(worker.status.running);
    }

    #[tokio::test]
    async fn a_project_takes_edits_before_the_engine_of_the_start_page_has_come_over() {
        let start = tempfile::tempdir_in("target").unwrap();
        let root = start.path().to_owned();
        let origin = Origin::Scene(Paths { root }, EMPTY.into());
        let (replies, _early) = asynchronous::unbounded();
        let mut worker = Worker::start_with(origin, replies);
        let (folder, paths) = Paths::fixture();
        let file = folder.path().join("workspace.json");
        let (mut events, kinds) = worker.take(Arrival::new(file.clone(), paths));
        worker.receive(kinds).unwrap();
        let known = worker.snapshot.graph.nodes.len();
        assert!(worker.starting() && known > 0 && !worker.unsaved());
        worker.queue(Edit::Add("number".into(), Pos::default()));
        assert!(worker.unsaved());
        drain(&mut worker, &mut events, &[]).await;
        assert_eq!(worker.snapshot.graph.nodes.len(), known + 1);
        assert_eq!(worker.file(), Some(&*file));
    }

    #[tokio::test]
    async fn ticks_progress_without_preview_requests_and_send_one_wake() {
        let (folder, paths) = Paths::fixture();
        std::fs::write(
            folder.path().join("nodes/timers.js"),
            r#"
          import {writeFileSync} from "node:fs";
          export default class {
            static test = 'out ticks:number';
            ticks = 0;
            execute() {
              performance.now();
              if (++this.ticks === 5) writeFileSync("fifth", "");
              return { ticks: this.ticks };
            }
            display() { return gp.text(this.ticks); }
          }
        "#,
        )
        .unwrap();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        worker.queue(Edit::Add("timers".into(), Pos::default()));
        worker.request(vec![], None);
        let mut replies = vec![next(&mut events).await, next(&mut events).await];
        replies.sort_by_key(|reply| matches!(reply, Reply::SimulationDue));
        let wake = replies.pop().unwrap();
        assert!(matches!(wake, Reply::SimulationDue));
        worker.receive(replies.pop().unwrap()).unwrap();
        written(&folder.path().join("fifth"));
        assert!(events.try_recv().is_err());
        worker.receive(wake).unwrap();
        drain(&mut worker, &mut events, &["timers-4".into()]).await;
        assert!(reading(&worker, "timers-4") >= 5.);
        assert!(worker.status.active);
    }

    #[tokio::test]
    async fn a_project_out_of_sight_stands_still_and_goes_on_from_there() {
        let (folder, paths) = Paths::fixture();
        let source = r#"export default class {
            static test = 'out ticks:number';
            ticks = 0;
            execute() { performance.now(); return { ticks: ++this.ticks }; }
            display(_, result) { return gp.text(result?.ticks ?? null); }
        }"#;
        std::fs::write(folder.path().join("nodes/timers.js"), source).unwrap();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        worker.queue(Edit::Add("timers".into(), Pos::default()));
        let ids = ["timers-4".to_owned()];
        drain(&mut worker, &mut events, &ids).await;
        while readout(&worker, "timers-4") == "—" {
            worker.receive(next(&mut events).await).unwrap();
            drain(&mut worker, &mut events, &ids).await;
        }
        let seen = reading(&worker, "timers-4");
        worker.retire();
        worker.sleep();
        assert!(worker.asleep);
        let (send, asleep) = mpsc::channel();
        worker
            .jobs
            .send(Job::Ask(Box::new(move |_| {
                let _ = send.send(());
            })))
            .unwrap();
        patience::until(|| {
            let before = worker.walked();
            assert!(patience::stays_quiet(&asleep, 100));
            before == worker.walked()
        });
        let before = worker.walked();
        worker.wake();
        patience::arrives(&asleep);
        patience::until(|| worker.walked() > before);
        soon(async {
            while reading(&worker, "timers-4") == seen {
                worker.request(ids.to_vec(), None);
                worker.receive(next(&mut events).await).unwrap();
            }
        })
        .await;
        assert!(reading(&worker, "timers-4") > seen);
    }

    #[tokio::test]
    async fn a_display_that_reads_the_clock_keeps_the_time_moving() {
        async fn until(
            worker: &mut Worker,
            events: &mut asynchronous::UnboundedReceiver<Reply>,
            visible: &str,
            done: impl Fn(&Worker) -> bool,
        ) {
            let start = Instant::now();
            while !done(worker) {
                assert!(start.elapsed() < Duration::from_secs(60), "never happened");
                worker.request(vec![visible.to_owned()], None);
                let reply = next(events).await;
                worker.receive(reply).unwrap();
            }
        }
        let shown = |worker: &Worker| readout(worker, "dial-4");
        let check_time = |worker: &Worker| {
            let ms = shown(worker).parse::<f64>().unwrap();
            assert!((ms - worker.status.position * 1000.).abs() < 1e-9);
        };
        let (folder, paths) = Paths::fixture();
        std::fs::write(
            folder.path().join("nodes/dial.js"),
            r#"export default class {
              static test = 'in off:boolean';
              display({ off }) { return gp.text(off ? "off" : String(performance.now())); }
            }"#,
        )
        .unwrap();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        for kind in ["dial", "toggle", "delay"] {
            worker.queue(Edit::Add(kind.into(), Pos::default()));
        }
        for (from, to) in [
            (port("toggle-5", "on"), port("delay-6", "value")),
            (port("delay-6", "value"), port("dial-4", "off")),
        ] {
            worker.queue(Edit::Connect(WireSource::Output(from), to));
        }
        let moved = |worker: &Worker| {
            worker.pending.is_empty() && worker.status.active && worker.status.position >= 0.15
        };
        until(&mut worker, &mut events, "dial-4", moved).await;

        let ids = ["dial-4".to_owned()];
        worker.queue(Edit::Transport(Command::Pause));
        drain(&mut worker, &mut events, &ids).await;
        check_time(&worker);
        let position = worker.status.position;
        worker.queue(Edit::Transport(Command::Step));
        drain(&mut worker, &mut events, &ids).await;
        let step = 1. / f64::from(worker.snapshot.graph.ticks);
        assert!((worker.status.position - position - step).abs() < 1e-9);
        check_time(&worker);

        worker.queue(Edit::Transport(Command::Play));
        worker.set_field("toggle-5", "on", Value::Bool(true));
        let asleep = |worker: &Worker| shown(worker) == "off" && !worker.status.active;
        until(&mut worker, &mut events, &ids[0], asleep).await;
        let position = worker.status.position;
        pause(40);
        drain(&mut worker, &mut events, &["mix-3".to_owned()]).await;
        assert_eq!(worker.status.position, position);

        worker.set_field("toggle-5", "on", Value::Bool(false));
        let awake = |worker: &Worker| worker.status.position >= position + 0.15;
        until(&mut worker, &mut events, &ids[0], awake).await;
        worker.queue(Edit::Transport(Command::Reset));
        worker.queue(Edit::Transport(Command::Pause));
        drain(&mut worker, &mut events, &ids).await;
        assert!(worker.status.position < position);
        check_time(&worker);
    }

    #[tokio::test]
    async fn a_moved_control_wakes_a_sleeping_project_and_waits_while_it_is_paused() {
        async fn until(
            worker: &mut Worker,
            events: &mut asynchronous::UnboundedReceiver<Reply>,
            done: impl Fn(&Worker) -> bool,
        ) {
            let start = Instant::now();
            while !done(worker) {
                assert!(start.elapsed() < Duration::from_secs(20), "never happened");
                worker.request(vec!["k".into()], None);
                if let Some(Some(reply)) = poll(events.next()).await {
                    worker.receive(reply).unwrap();
                }
            }
        }
        let (folder, paths) = Paths::fixture();
        std::fs::write(
            folder.path().join("nodes/knob.js"),
            r#"import {read} from "@gemma/core"; export default class {
              control = "KeyA";
              static test = 'fields control:string; in control; out value:number';
              execute({ control }) { return { value: Number(!!read("key:")?.includes(control)) }; }
              display(_, result) { return gp.text(String(result?.value ?? null)); }
            }"#,
        )
        .unwrap();
        std::fs::write(
            folder.path().join("workspace.json"),
            r#"{"nodes":{"k":{"kind":"knob"}}}"#,
        )
        .unwrap();
        let shows = |text: &'static str| move |worker: &Worker| readout(worker, "k") == text;
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        let listens = |worker: &Worker| worker.devices.takes("key:") && !worker.status.active;
        until(&mut worker, &mut events, listens).await;
        worker.devices.press("KeyA", true);
        until(&mut worker, &mut events, shows("1")).await;
        until(&mut worker, &mut events, |worker| !worker.status.active).await;

        worker.queue(Edit::Transport(Command::Pause));
        until(&mut worker, &mut events, |worker| {
            !worker.devices.takes("key:")
        })
        .await;
        worker.devices.press("KeyA", false);
        drain(&mut worker, &mut events, &["k".into()]).await;
        assert!(shows("1")(&worker));
        worker.queue(Edit::Transport(Command::Play));
        until(&mut worker, &mut events, shows("0")).await;

        worker.learn(Target::new("k", "control"), Wish::default());
        worker.devices.touch("Key B", serde_json::json!(1));
        let learned = loop {
            let reply = next(&mut events).await;
            if let Reply::Learned {
                target,
                value: control,
                ..
            } = reply
            {
                break (target.node, target.key, control);
            }
            worker.receive(reply).unwrap();
        };
        assert_eq!(learned, ("k".into(), "control".into(), "Key B".to_owned()));
    }

    #[tokio::test]
    async fn a_card_is_busy_until_the_result_is_in_and_the_controls_go_on() {
        use std::fs;
        let (folder, paths) = Paths::fixture();
        fs::write(
            folder.path().join("nodes/dig.js"),
            r#"import { existsSync } from "node:fs";
            export default class {
              depth = 1;
              static test = 'fields depth:number; in depth; out depth:number';
              async execute({ depth }) {
                while (!existsSync("done" + depth)) await Bun.sleep(1);
                return { depth };
              }
              display(_, result) { return gp.text(String(result?.depth ?? null)); }
            }"#,
        )
        .unwrap();
        fs::write(
            folder.path().join("nodes/echo.js"),
            r#"export default class {
              value = 0;
              static test = 'fields value:number; in value; out value:number';
              execute(row) { return row; }
              display() { return gp.text(String(this.value)); }
            }"#,
        )
        .unwrap();
        fs::write(
            folder.path().join("workspace.json"),
            r#"{"nodes":{"dig":{"kind":"dig"},"n":{"kind":"echo"}}}"#,
        )
        .unwrap();
        let ids = ["dig", "n"].map(String::from);
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        for (depth, before) in [(1, "null"), (2, "1")] {
            worker.set_field("dig", "depth", serde_json::json!(depth));
            worker.set_field("n", "value", serde_json::json!(depth));
            let start = Instant::now();
            for text in [format!("true {before}"), format!("false {depth}")] {
                loop {
                    let display = &worker.previews.displays["dig"];
                    if readout(&worker, "n") == depth.to_string()
                        && format!("{} {}", display.busy, readout(&worker, "dig")) == text
                    {
                        assert_eq!(display.busy, text.starts_with("true"));
                        break;
                    }
                    assert!(start.elapsed() < Duration::from_secs(60), "not {text}");
                    worker.request(ids.to_vec(), None);
                    let reply = next(&mut events).await;
                    worker.receive(reply).unwrap();
                }
                assert_eq!(reading(&worker, "n"), f64::from(depth));
                fs::write(folder.path().join(format!("done{depth}")), "").unwrap();
            }
        }
        assert!(worker.previews.errors.is_empty());
    }

    #[tokio::test]
    async fn file_notifications_never_cancel_a_running_frame() {
        let (_folder, paths) = Paths::fixture();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        let ids = vec!["mix-3".into()];
        assert!(!worker.needs_layout);
        worker.request(ids, None);
        worker
            .receive(Reply::SourcesChanged(Checks::new()))
            .unwrap();
        assert!(worker.state == State::Rendering);
        worker.receive(next(&mut events).await).unwrap();
        assert_eq!(mixed(&worker).unwrap()[0], 153);
        assert!(worker.dirty.is_some());
    }

    #[tokio::test]
    async fn changing_hover_wakes_an_idle_graph_and_tags_the_sample() {
        let (_folder, paths) = Paths::fixture();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        let wires = worker.snapshot.graph.connections.clone();
        for (wire, value) in [
            (Some(wires[0].clone()), Some("1, 0.35, 0.25, 1")),
            (Some(wires[1].clone()), Some("0.2, 0.6, 1, 1")),
            (None, None),
        ] {
            loop {
                worker.request(vec![], wire.clone());
                if worker.state == State::Idle {
                    break;
                }
                worker.receive(next(&mut events).await).unwrap();
            }
            assert_eq!(worker.previews.sample, wire.zip(value.map(str::to_owned)));
        }
    }

    #[tokio::test]
    async fn a_hand_on_a_drawn_card_edits_the_live_node() {
        let mut engine =
            gemma::Engine::for_editor(include_str!("../prelude.ts"), Duration::from_secs(2))
                .unwrap();
        engine
            .fixture("gain", include_str!("../../tests/fixtures/gain.js"))
            .unwrap();
        let graph = serde_json::from_value(
            serde_json::json!({"nodes":{"n":{"kind":"gain","values":{"gain":1.5}}}}),
        )
        .unwrap();
        let mut live = engine.live(&graph).unwrap();
        let ids = ["n".to_owned()];
        live.refresh(&ids).unwrap();
        let frame = look(&mut live, &ids, None);
        let views = previews(frame.displays, frame.errors);
        let mut reset = None;
        views.displays["n"].visit(&mut |part| {
            if let Some(crate::editor::surface::Press::Hand { name, .. }) = &part.press {
                reset = Some(name.clone());
            }
        });
        assert_eq!(
            live.ui_action("n", &reset.unwrap(), &serde_json::json!({"shift":true}))
                .unwrap()
                .values["gain"],
            0
        );
    }

    #[tokio::test]
    async fn toolkit_saves_refresh_the_picker_and_live_instances_as_a_unit() {
        use std::fs;
        let (_folder, paths) = Paths::bare();
        let root = paths.root.clone();
        copy_program(&root);
        let badge = root.join("ui/badge.ts");
        let original = r#"numberProfiles.default = { ...numberProfiles.default,
            format: n => ({ text: "first " + n }) };"#;
        fs::write(&badge, original).unwrap();
        fs::write(
            root.join("nodes/meter.js"),
            r#"
            import { words } from "@gemma/ui";
            export default class {
                count = 0;
                executions = 0;
                static test = 'fields count:number(0,,1); in count; out value:number';
                execute() { return { value: ++this.executions }; }
                display({ count }, result) {
                    return gp.text(words(count)).child(gp.text(result?.value ?? null))
                        .onPress(() => ({ count: this.count + 1 })).onRightPress({ count: "many" });
                }
            }
        "#,
        )
        .unwrap();
        fs::write(
            root.join("workspace.json"),
            r#"{"nodes":{"n":{"kind":"meter","values":{"count":1}}}}"#,
        )
        .unwrap();
        let ids = ["n".to_owned()];
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        worker.queue(Edit::Transport(Command::Pause));
        worker.queue(Edit::Transport(Command::Step));
        drain(&mut worker, &mut events, &ids).await;
        let label = |d: &Display| d.card.as_ref().unwrap().root.text.clone().unwrap();
        let pressed = |worker: &Worker, right: bool| {
            let root = &worker.previews.displays["n"].card.as_ref().unwrap().root;
            let action = if right {
                &root.right_press
            } else {
                &root.press
            };
            let Some(crate::editor::surface::Press::Hand { name, .. }) = action else {
                panic!()
            };
            name.clone()
        };
        assert_eq!(label(&worker.library["meter"].display), "first 0");
        assert_eq!(label(&worker.previews.displays["n"]), "first 1");
        for _ in 0..2 {
            worker.action("n", &pressed(&worker, false), serde_json::json!({}));
        }
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(label(&worker.previews.displays["n"]), "first 3");
        let count = reading(&worker, "n");
        let position = worker.status.position;
        assert!(position > 0.);
        let bad_instance = original.replace(r#""first " + n"#, r#"n ? 0 : "bad 0""#);
        for (source, expected, valid) in [
            (original.replace("first ", "second "), "second", true),
            ("numberProfiles.default = ???".to_owned(), "second", false),
            (bad_instance, "second", false),
            (original.replace("first ", "fixed "), "fixed", true),
        ] {
            fs::write(&badge, source).unwrap();
            reload(&mut worker, &mut events, &ids).await;
            assert_eq!(
                worker.reload_error.is_none(),
                valid,
                "{:?}",
                worker.reload_error
            );
            assert_eq!(
                label(&worker.library["meter"].display),
                format!("{expected} 0")
            );
            assert_eq!(
                label(&worker.previews.displays["n"]),
                format!("{expected} 3")
            );
            assert_eq!(worker.status.position, position);
            assert!(!worker.status.running);
            assert_eq!(reading(&worker, "n"), count);
        }
        worker.action(
            "n",
            EDIT_ACTION,
            serde_json::json!({
                "binding":"count","rules":{"profile":"duration"},
                "gesture":"type","begin":true,"text":"bad"
            }),
        );
        let error = refused(&mut worker, &mut events).await;
        assert_eq!(error.text, "Enter a time, for example 1.5s or 1:30.");
        worker.action("n", &pressed(&worker, true), serde_json::json!({}));
        let error = refused(&mut worker, &mut events).await;
        assert!(error.text.contains("needs a number"), "{error:?}");
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(worker.snapshot.interfaces["n"].config["count"], 3);
    }

    async fn reload(
        worker: &mut Worker,
        events: &mut asynchronous::UnboundedReceiver<Reply>,
        ids: &[String],
    ) {
        loop {
            let reply = next(events).await;
            let saved = matches!(reply, Reply::SourcesChanged(_));
            worker.receive(reply).unwrap();
            if saved {
                break;
            }
        }
        drain(worker, events, ids).await;
    }

    #[tokio::test]
    async fn a_computed_import_picks_up_a_saved_module() {
        use std::fs;
        let (_folder, paths) = Paths::bare();
        fs::create_dir(paths.root.join("modules")).unwrap();
        let file = paths.root.join("modules/amount.ts");
        fs::write(&file, "export const value = 2;").unwrap();
        fs::write(
            paths.root.join("nodes/reader.ts"),
            "import { gp } from '@gemma/core';
            const name = 'amount';
            const value: number = (await import('../modules/' + name + '.ts')).value;
            export default class Reader {
                execute() { return { value }; }
                display(_: unknown, result?: { value: number }) { return gp.text(String(result?.value)); }
            }",
        )
        .unwrap();
        fs::write(
            paths.root.join("workspace.json"),
            r#"{"nodes":{"n":{"kind":"reader"}}}"#,
        )
        .unwrap();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        let ids = ["n".to_owned()];
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(readout(&worker, "n"), "2");
        fs::write(file, "export const value = 5;").unwrap();
        reload(&mut worker, &mut events, &ids).await;
        assert_eq!(readout(&worker, "n"), "5");
    }

    #[tokio::test]
    async fn a_saved_engine_script_replaces_the_engine_and_keeps_the_graph() {
        use std::fs;
        let (folder, paths) = Paths::fixture();
        let root = folder.path();
        let library = root.join("nodes");
        fs::create_dir(root.join("src")).unwrap();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        let ids = vec!["mix-3".to_owned()];
        let links = worker.snapshot.graph.connections.clone();
        drain(&mut worker, &mut events, &ids).await;
        let nodes = worker.snapshot.project.root.join("nodes");
        crate::editor::disk::rounds::Rounds::of(&nodes).wait(3);
        let scripts = gemma::Scripts::embedded();
        let engine = root.join("src/simulation.ts");
        for (name, text) in &scripts.engine {
            let core = gemma::CORE.iter().find(|(core, _)| core == name);
            let place = core.map_or(format!("src/{name}.ts"), |(_, place)| (*place).into());
            fs::write(root.join(place), text).unwrap();
        }
        fs::write(&engine, "const broken = ;").unwrap();
        until(&mut worker, &mut events, &ids, |worker| {
            let error = worker.reload_error.as_ref();
            error.is_some_and(|error| error.contains("simulation.ts"))
        })
        .await;
        assert_eq!(mixed(&worker).unwrap()[0], 153);
        let patched = scripts.engine["simulation"].replacen(
            "return class Simulation {",
            "sameValue(globalThis.patched = true, true);\n  return class Simulation {",
            1,
        );
        assert_ne!(patched, scripts.engine["simulation"]);
        fs::write(&engine, patched).unwrap();
        let color = library.join("color.js");
        let source = fs::read_to_string(&color).unwrap();
        let lit = source.replace("[...color, 1]", "[globalThis.patched ? 1 : 0, 1, 1, 1]");
        fs::write(&color, lit).unwrap();
        until(&mut worker, &mut events, &ids, |worker| {
            mixed(worker).unwrap()[0] == 255
        })
        .await;
        assert_eq!(worker.reload_error, None);
        assert_eq!(worker.snapshot.graph.connections, links);
    }

    #[tokio::test]
    async fn disk_saves_wake_idle_cards_and_recover_from_bad_modules() {
        use std::fs;
        let (folder, paths) = Paths::fixture();
        let root = folder.path();
        let library = root.join("nodes");
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        let ids = vec!["mix-3".to_owned()];
        let links = worker.snapshot.graph.connections.clone();
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(mixed(&worker).unwrap()[0], 153);
        let color = library.join("color.js");
        let source = fs::read_to_string(&color).unwrap();
        let green = source.replace("[...color, 1]", "[0,1,0,1]");
        assert_ne!(green, source);
        let new = library.join("new.js");
        fs::write(
            &new,
            "export default class { static meta = { name: 'Found' }; }",
        )
        .unwrap();
        fs::write(&color, "export default class {").unwrap();
        worker.receive(next(&mut events).await).unwrap();
        worker.request(ids.clone(), None);
        assert!(worker.state == State::Reloading);
        worker.set_field("color-1", "brightness", serde_json::json!(0));
        worker.receive(next(&mut events).await).unwrap();
        drain(&mut worker, &mut events, &ids).await;
        let refused = |worker: &Worker, file: &str| {
            let mut nodes = worker.library.values();
            nodes.any(|node| {
                node.rejected
                    .as_ref()
                    .is_some_and(|e| e.trace.contains(file))
            })
        };
        let named = |worker: &Worker, name: &str| {
            let mut nodes = worker.library.values();
            nodes.any(|node| node.listed && node.metadata.name == name)
        };
        until(&mut worker, &mut events, &ids, |worker| {
            refused(worker, "color.js") && named(worker, "Found")
        })
        .await;
        assert!(worker.library["color"].rejected.is_some());
        assert_eq!(worker.reload_error, None);
        assert_eq!(mixed(&worker).unwrap()[0], 25);
        worker.set_field("color-1", "brightness", serde_json::json!(1));
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(mixed(&worker).unwrap()[0], 153);
        fs::write(library.join("invalid.js"), [0xff, 0xfe]).unwrap();
        fs::create_dir(library.join("mixer")).unwrap();
        fs::write(library.join("mixer/repeat.js"), "export default class {}").unwrap();
        fs::write(root.join("temp"), &green).unwrap();
        fs::rename(root.join("temp"), &color).unwrap();
        until(&mut worker, &mut events, &ids, |worker| {
            refused(worker, "invalid.js") && mixed(worker).unwrap()[1] == 255
        })
        .await;
        assert_eq!(worker.reload_error, None);
        assert!(worker.library["repeat"].rejected.is_none());
        assert_eq!(worker.snapshot.graph.connections, links);
        let key = worker
            .library
            .iter()
            .find(|(_, t)| t.metadata.name == "Found")
            .unwrap()
            .0
            .clone();
        worker.queue(Edit::Add(key, Pos::default()));
        drain(&mut worker, &mut events, &ids).await;
        let added = worker.snapshot.graph.nodes.last().unwrap().id.clone();

        fs::write(&color, green.replace("[0,1,0,1]", "[0,0,1,1]")).unwrap();
        fs::write(
            &new,
            "export default class { static meta = { name: 'Renamed' }; }",
        )
        .unwrap();
        until(&mut worker, &mut events, &ids, |worker| {
            named(worker, "Renamed") && mixed(worker).unwrap()[2] == 255
        })
        .await;
        assert_eq!(worker.reload_error, None);
        assert_eq!(worker.snapshot.graph.connections, links);
        let node = worker.snapshot.graph.nodes.last().unwrap();
        assert_eq!(node.id, added);
        assert_eq!(worker.library[&node.kind].metadata.name, "Renamed");
        assert_eq!(worker.snapshot.interfaces["color-1"].config["hue"], 8);

        fs::remove_file(&new).unwrap();
        until(&mut worker, &mut events, &ids, |worker| {
            !named(worker, "Renamed")
        })
        .await;
        let node = worker.snapshot.graph.nodes.last().unwrap();
        assert!(!worker.library[&node.kind].listed);
        assert_eq!(node.id, added);
        fs::write(
            &new,
            "export default class { static meta = { name: 'Restored' }; }",
        )
        .unwrap();
        until(&mut worker, &mut events, &ids, |worker| {
            named(worker, "Restored")
        })
        .await;
        let node = worker.snapshot.graph.nodes.last().unwrap();
        assert_eq!(worker.library[&node.kind].metadata.name, "Restored");

        worker.queue(Edit::Publish(
            Destination::New,
            "export default class { static meta = { name: 'Inside' }; }".into(),
        ));
        drain(&mut worker, &mut events, &ids).await;
        let kind = worker
            .library
            .iter()
            .find(|(_, t)| t.metadata.name == "Inside")
            .unwrap()
            .0
            .clone();
        fs::write(
            &new,
            "export default class { static meta = { name: 'Changed' }; }",
        )
        .unwrap();
        until(&mut worker, &mut events, &ids, |worker| {
            named(worker, "Changed")
        })
        .await;
        assert_eq!(worker.library[&kind].metadata.name, "Inside");
        assert_eq!(
            fs::read_to_string(library.join("inside.ts")).unwrap(),
            "export default class { static meta = { name: 'Inside' }; }"
        );
    }

    fn copy_program(root: &Path) {
        use std::fs;
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        for part in ["src", "ui"] {
            fs::create_dir_all(root.join(part)).unwrap();
            for entry in fs::read_dir(here.join(part)).unwrap().flatten() {
                if entry.path().is_file() && entry.path().extension().unwrap() != "rs" {
                    fs::copy(entry.path(), root.join(part).join(entry.file_name())).unwrap();
                }
            }
        }
    }

    #[tokio::test]
    async fn a_running_editor_takes_new_scripts_and_keeps_its_own_when_they_need_a_newer_program() {
        use std::fs;
        let (_folder, paths) = Paths::bare();
        let root = paths.root;
        copy_program(&root);
        let basics = root.join("libraries/basics");
        fs::create_dir_all(&basics).unwrap();
        fs::write(
            basics.join("package.json"),
            r#"{"name":"@gemma/basics","version":"0.1.0","gemma":{"nodes":{"number":"./number.ts","filter":"./filter.ts"}}}"#,
        ).unwrap();
        let sample = "export default class {}";
        for kind in ["filter", "number"] {
            fs::write(basics.join(format!("{kind}.ts")), sample).unwrap();
        }
        let graph = r#"{"nodes":{"m":{"kind":"@gemma/basics#filter"}}}"#;
        fs::write(root.join("workspace.json"), graph).unwrap();
        let (mut worker, mut events) = Worker::start_at(Paths { root: root.clone() });
        worker.receive(next(&mut events).await).unwrap();
        let ids = vec!["m".to_owned()];
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(
            (&worker.reload_error, &worker.workspace_error),
            (&None, &None)
        );

        let nodes = root.join("src/nodes.ts");
        let source = fs::read_to_string(&nodes).unwrap();
        let bun = root.join("src/bun.ts");
        let start = fs::read_to_string(&bun).unwrap();
        let wired = format!("import \"./fresh.ts\";\n{start}");
        for (path, text) in [
            ("src/fresh.ts", "globalThis.fresh = 1"),
            ("src/bun.ts", &*wired),
            (
                "ui/fresh.ts",
                "numberProfiles.default = { ...numberProfiles.default, format: () => ({ text: String(fresh) }) };",
            ),
            (
                "nodes/fresh.js",
                r#"import { readout, words } from "@gemma/ui"; export default class { static meta = { name: "Fresh" }; display() { return readout(words(1)); } }"#,
            ),
        ] {
            fs::write(root.join(path), text).unwrap();
        }
        until(&mut worker, &mut events, &[], |worker| {
            let fresh = worker.library.get("fresh");
            fresh.is_some_and(|node| node.rejected.is_none()) && worker.reload_error.is_none()
        })
        .await;
        assert!(!worker.snapshot.outdated);

        fs::write(&nodes, "const broken = ;").unwrap();
        until(&mut worker, &mut events, &[], |worker| {
            let error = worker.reload_error.as_ref();
            error.is_some_and(|error| error.contains("nodes.ts"))
        })
        .await;
        assert!(!worker.snapshot.outdated);

        let filter = root.join("libraries/basics/filter.ts");
        fs::write(root.join("src/newer.rs"), "").unwrap();
        fs::write(&filter, "export default ???").unwrap();
        until(&mut worker, &mut events, &[], |worker| {
            worker.snapshot.outdated
        })
        .await;
        assert_eq!(worker.reload_error, None);
        assert!(worker.library.values().all(|node| node.rejected.is_none()));
        worker.queue(Edit::Add("@gemma/basics#number".into(), Pos::default()));
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(worker.snapshot.graph.nodes.len(), 2);
        let (mut next_worker, mut replies) = Worker::start_at(Paths { root: root.clone() });
        next_worker.receive(next(&mut replies).await).unwrap();
        assert_eq!(next_worker.reload_error, None);
        assert!(next_worker.snapshot.outdated);
        assert!(
            next_worker
                .library
                .values()
                .all(|node| node.rejected.is_none())
        );

        fs::write(&nodes, format!("{source}\n")).unwrap();
        fs::write(filter, sample).unwrap();
        until(&mut worker, &mut events, &[], |worker| {
            !worker.snapshot.outdated
        })
        .await;
        assert_eq!(worker.reload_error, None);
        assert_eq!(worker.snapshot.graph.nodes.len(), 2);
    }

    async fn until(
        worker: &mut Worker,
        events: &mut asynchronous::UnboundedReceiver<Reply>,
        ids: &[String],
        done: impl Fn(&Worker) -> bool,
    ) {
        while !done(worker) {
            reload(worker, events, ids).await;
        }
    }

    #[tokio::test]
    async fn a_broken_engine_script_on_disk_leaves_the_editor_usable() {
        let (folder, paths) = Paths::fixture();
        let src = folder.path().join("src");
        std::fs::create_dir(&src).unwrap();
        for name in ["bun", "nodes"] {
            std::fs::write(src.join(format!("{name}.ts")), "const broken = ;").unwrap();
        }
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        assert!(worker.reload_error.is_some());
        let ids = vec!["mix-3".to_owned()];
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(mixed(&worker).unwrap()[0], 153);
    }

    #[tokio::test]
    async fn cancelling_a_stuck_draft_keeps_the_existing_graph_editable() {
        let (folder, paths) = Paths::fixture();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        let color = Destination::of(&worker.library["color"], &worker.snapshot.project);
        worker.queue(Edit::Publish(
            color,
            r#"import {writeFileSync} from "node:fs";
            export default class { static test = ''; constructor() { writeFileSync("stuck", ""); while (true) Bun.sleepSync(1); } }"#
                .into(),
        ));
        worker.request(vec![], None);
        written(&folder.path().join("stuck"));
        assert!(worker.cancel_submission());
        let reply = next(&mut events).await;
        assert!(worker.submission_stopped(&reply));
        worker.receive(reply).unwrap();
        assert_eq!(worker.snapshot.graph.nodes[0].kind, "color");
        worker.queue(Edit::Publish(
            Destination::New,
            "export default class { static meta = { name: 'Valid' }; }".into(),
        ));
        worker.request(vec![], None);
        until_edited(&mut worker, &mut events).await;
        assert!(worker.library.values().any(|t| t.metadata.name == "Valid"));
    }

    #[tokio::test]
    async fn stopping_before_a_job_starts_or_after_it_commits_never_resubmits_it() {
        async fn published(
            worker: &mut Worker,
            events: &mut asynchronous::UnboundedReceiver<Reply>,
        ) -> Reply {
            loop {
                let reply = next(events).await;
                if matches!(reply, Reply::SourcesChanged(_)) {
                    worker.receive(reply).unwrap();
                    continue;
                }
                assert!(matches!(reply, Reply::Edited(Edited { error: None, .. })));
                return reply;
            }
        }
        let (_folder, paths) = Paths::fixture();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        let add = |name| {
            Edit::Publish(
                Destination::New,
                format!("export default class {{ static meta = {{ name: '{name}' }}; }}"),
            )
        };
        worker.queue(add("Abandoned"));
        assert!(!worker.cancel_submission());
        worker.queue(add("Finished"));
        worker.request(vec![], None);
        let reply = published(&mut worker, &mut events).await;
        assert!(worker.cancel_submission());
        assert!(!worker.submission_stopped(&reply));
        worker.receive(reply).unwrap();
        worker.queue(add("Next"));
        worker.request(vec![], None);
        let reply = published(&mut worker, &mut events).await;
        worker.receive(reply).unwrap();
        let count = |name: &str| {
            worker
                .library
                .values()
                .filter(|t| t.metadata.name == name)
                .count()
        };
        assert_eq!(count("Abandoned"), 0);
        assert_eq!(count("Finished"), 1);
        assert_eq!(count("Next"), 1);
    }

    #[tokio::test]
    async fn library_cards_use_defaults_and_stay_visible_until_the_drop_commits() {
        let (_folder, paths) = Paths::fixture();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        assert_eq!(worker.snapshot.graph.nodes.len(), 3);
        assert_eq!(worker.snapshot.interfaces.len(), 3);
        assert_eq!(worker.snapshot.graph.connections.len(), 2);
        for (kind, definition) in &worker.library {
            assert!(definition.display.error.is_none(), "{kind}");
            assert!(!worker.snapshot.interfaces.contains_key(kind));
        }
        let position = crate::editor::pos(-12., 134.);
        worker.queue(Edit::Add("mix".into(), position));
        assert_eq!(
            worker.pending_adds(None).collect::<Vec<_>>(),
            [("mix", None, position)]
        );
        worker.request(vec![], None);
        assert_eq!(
            worker.pending_adds(None).collect::<Vec<_>>(),
            [("mix", None, position)]
        );
        let reply = next(&mut events).await;
        let Reply::Edited(Edited {
            added: Some((id, at)),
            ..
        }) = &reply
        else {
            panic!("missing new node")
        };
        assert_eq!(*at, position);
        let id = id.clone();
        worker.receive(reply).unwrap();
        assert!(worker.pending_adds(None).next().is_none());
        assert_eq!(worker.snapshot.graph.nodes.len(), 4);
        assert_eq!(
            *worker.snapshot.interfaces[&id],
            worker.library["mix"].interface
        );
        let display = &worker.previews.displays[&id];
        assert!(display.card.is_some());
        assert_eq!(lamp(display), None);
        worker.request(vec![id.clone()], None);
        worker.receive(next(&mut events).await).unwrap();
        assert!(worker.previews.displays[&id].card.is_some());
    }

    #[tokio::test]
    async fn index_drag_keeps_the_latest_position_and_the_following_click() {
        let (folder, paths) = Paths::fixture();
        std::fs::write(
            folder.path().join("workspace.json"),
            r#"{"nodes":{"s":{"kind":"switch"}}}"#,
        )
        .unwrap();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        drain(&mut worker, &mut events, &["s".to_owned()]).await;

        let press = Instant::now();
        worker.scrub_field("s", "chosen", "case1".into(), press);
        for i in 0..=MAX_PENDING * 2 {
            worker.scrub_field("s", "chosen", format!("case{}", i % 3).into(), press);
        }
        worker.scrub_field("s", "chosen", "case2".into(), press);
        assert_eq!(worker.pending.len(), 1);
        worker.set_field("s", "chosen", "case0".into());
        for expected in ["case1", "case2", "case0"] {
            let reply = next_from_graph(&mut worker, &mut events).await;
            worker.receive(reply).unwrap();
            assert_eq!(worker.snapshot.graph.nodes[0].config["chosen"], expected);
            assert!(worker.dispatch_controls());
        }
        assert!(matches!(
            next_from_graph(&mut worker, &mut events).await,
            Reply::Layout { .. }
        ));
    }

    async fn fader() -> (
        tempfile::TempDir,
        Worker,
        asynchronous::UnboundedReceiver<Reply>,
    ) {
        let folder = tempfile::tempdir_in("target").unwrap();
        let root = folder.path().to_owned();
        std::fs::create_dir(root.join("nodes")).unwrap();
        std::fs::write(
            root.join("nodes/fader.js"),
            r#"export default class {
                x = 0;
                at = [0, 0, 0];
                static test = 'fields x:number at:number[]; in x at; out x:number';
                execute({ x }) { return { x }; }
            }"#,
        )
        .unwrap();
        std::fs::write(
            root.join("workspace.json"),
            r#"{"nodes":{"n":{"kind":"fader"},"m":{"kind":"fader"}}}"#,
        )
        .unwrap();
        let (mut worker, mut events) = Worker::start_at(Paths { root });
        worker.receive(next(&mut events).await).unwrap();
        worker.queue(Edit::Transport(Command::Pause));
        drain(&mut worker, &mut events, &["n".into(), "m".into()]).await;
        (folder, worker, events)
    }

    fn pull(node: &str, worker: &mut Worker, dx: usize) {
        let event = serde_json::json!({"gesture":"drag","begin":dx == 0,"binding":"x","pixels":dx,"rules":{"step":1}});
        assert!(worker.action(node, EDIT_ACTION, event));
    }

    #[tokio::test]
    async fn a_reload_waits_for_the_held_card_only() {
        let (folder, mut worker, mut events) = fader().await;
        let ids = ["n".into(), "m".into()];
        worker.begin_drag("n");
        pull("n", &mut worker, 0);
        pull("n", &mut worker, 4);
        drain(&mut worker, &mut events, &ids).await;
        let path = folder.path().join("nodes/fader.js");
        let source = std::fs::read_to_string(&path).unwrap();
        std::fs::write(path, source.replace("x = 0", "x = 23")).unwrap();
        reload(&mut worker, &mut events, &ids).await;
        assert_eq!(worker.snapshot.interfaces["m"].config["x"], 23);
        let kind = |worker: &Worker, id| worker.snapshot.node(id).unwrap().kind.clone();
        assert_ne!(kind(&worker, "n"), kind(&worker, "m"));
        pull("n", &mut worker, 7);
        let release = serde_json::json!({"gesture":"drag","begin":false,"held":false,"binding":"x","pixels":7,"rules":{"step":1}});
        assert!(worker.action("n", EDIT_ACTION, release));
        assert!(!worker.end_drags(None));
        drain(&mut worker, &mut events, &ids).await;
        assert!(worker.end_drags(None));
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(kind(&worker, "n"), kind(&worker, "m"));
        assert_eq!(worker.snapshot.interfaces["n"].config["x"], 7);
    }

    #[tokio::test]
    async fn a_named_drag_keeps_the_press_the_latest_position_and_the_following_click() {
        let (_folder, mut worker, mut events) = fader().await;
        for (node, end) in [("n", 5), ("n", MAX_PENDING * 2), ("m", 7)] {
            for dx in 0..=end {
                pull(node, &mut worker, dx);
            }
        }
        for x in [100, 200] {
            let event = serde_json::json!({"gesture":"type","begin":true,"binding":"x","text":x.to_string(),"rules":{}});
            worker.action("m", EDIT_ACTION, event);
        }
        assert_eq!(worker.pending.len(), 7);
        assert!(!worker.input_queue_full());
        for (node, x) in [
            ("n", 0),
            ("n", 5),
            ("n", 5),
            ("n", 5 + MAX_PENDING * 2),
            ("m", 0),
            ("m", 7),
            ("m", 100),
            ("m", 200),
        ] {
            let reply = next_from_graph(&mut worker, &mut events).await;
            worker.receive(reply).unwrap();
            assert_eq!(worker.snapshot.interfaces[node].config["x"], x, "{node}");
            worker.dispatch_controls();
        }
    }

    #[tokio::test]
    async fn a_slider_can_be_restored_before_its_first_click_is_answered() {
        let (_folder, mut worker, mut events) = fader().await;
        worker.set_field("n", "x", 10.into());
        let reply = next_from_graph(&mut worker, &mut events).await;
        worker.receive(reply).unwrap();
        let click = serde_json::json!({"gesture":"drag","begin":true,"binding":"x","at":0.8,"press":0.8,"rules":{"min":0,"max":100,"step":1}});
        assert!(worker.action("n", EDIT_ACTION, click));
        worker.restore_field("n", "x", 10.into());
        for x in [80, 10] {
            let reply = next_from_graph(&mut worker, &mut events).await;
            worker.receive(reply).unwrap();
            assert_eq!(worker.snapshot.node("n").unwrap().config["x"], x);
            worker.dispatch_controls();
        }
    }

    #[tokio::test]
    async fn a_dragged_input_keeps_the_latest_position_of_each_press() {
        let (_folder, mut worker, mut events) = fader().await;
        let depth = |z: usize| serde_json::json!([0, 0, z]);
        for end in [MAX_PENDING * 2, 7] {
            let press = Instant::now();
            for n in 1..=end {
                worker.scrub_field("n", "at", depth(n), press);
            }
        }
        worker.set_field("n", "at", depth(8));
        worker.set_field("n", "at", depth(9));
        assert!(!worker.input_queue_full());
        let press = Instant::now();
        worker.scrub_field("n", "x", 1.into(), press);
        worker.scrub_field("n", "x", 2.into(), press);
        for (z, x) in [
            (1., 0),
            ((MAX_PENDING * 2) as f64, 0),
            (7., 0),
            (8., 0),
            (9., 0),
            (9., 2),
        ] {
            let reply = next_from_graph(&mut worker, &mut events).await;
            worker.receive(reply).unwrap();
            let config = &worker.snapshot.graph.nodes[0].config;
            assert_eq!(config["at"][2].as_f64(), Some(z));
            assert_eq!(config.get("x").map_or(0, |x| x.as_u64().unwrap()), x);
            worker.dispatch_controls();
        }
    }

    #[tokio::test]
    async fn faces_follow_a_pointer_that_never_rests() {
        let ids = ["n".to_owned(), "m".to_owned()];
        type Move = fn(&mut Worker, usize, Instant);
        let named: Move = |worker, x, _| pull("n", worker, x);
        let scrub: Move = |worker, x, press| worker.scrub_field("n", "x", x.into(), press);
        let set: Move = |worker, x, _| worker.set_field("n", "x", x.into());
        let (_folder, mut worker, mut events) = fader().await;
        for (move_to, slow) in [
            (named, true),
            (named, false),
            (scrub, true),
            (scrub, false),
            (set, true),
        ] {
            worker.set_field("n", "x", 0.into());
            drain(&mut worker, &mut events, &ids).await;
            assert_eq!(reading(&worker, "n"), 0.);
            pull("n", &mut worker, 0);
            let press = Instant::now();
            let mut shown = 0;
            for x in 1..40 {
                move_to(&mut worker, x, press);
                worker.request_view(ids.to_vec(), None, Some("n".into()));
                loop {
                    let reply = next_from_graph(&mut worker, &mut events).await;
                    worker.receive(reply).unwrap();
                    worker.dispatch_controls();
                    if !slow || worker.state == State::Rendering {
                        break;
                    }
                }
                let mut next = 0;
                worker.previews.displays["n"].visit(&mut |part| {
                    if let Some(edit) = &part.edit {
                        next = edit.text.parse::<usize>().unwrap();
                    }
                });
                assert!(
                    next > 0 || shown == 0,
                    "the face went back to where the pointer began, slow: {slow}"
                );
                shown = next;
            }
            assert!(shown > 0, "the face waits for the pointer, slow: {slow}");
            drain(&mut worker, &mut events, &ids).await;
            assert_eq!(reading(&worker, "n"), 39.);
        }
    }

    #[tokio::test]
    async fn an_input_edit_paints_its_node_and_those_behind_it_before_the_rest() {
        let folder = tempfile::tempdir_in("target").unwrap();
        let root = folder.path().to_owned();
        std::fs::create_dir(root.join("nodes")).unwrap();
        std::fs::write(
            root.join("nodes/gain.js"),
            r#"export default class {
                k = 2;
                x = 1;
                static test = 'fields k:number x:number; in k x; out x:number';
                execute({ x, k }) { return { x: x * k }; }
                display({ k }, result) { return gp.text(k).edit("k").child(gp.text(result?.x ?? null)); }
            }"#,
        )
        .unwrap();
        std::fs::write(
            root.join("workspace.json"),
            r#"{"nodes":{
                "a":{"kind":"gain"},
                "c":{"kind":"gain","inputs":{"x":"g.out"}},
                "g":{
                    "name":"G",
                    "inputs":{"in":"a.x","open":null},
                    "outputs":{"out":"b.x"},
                    "nodes":{
                        "b":{"kind":"gain","inputs":{"x":"in.in"}},
                        "d":{"kind":"gain","inputs":{"x":"in.open"}},
                        "e":{"kind":"gain","inputs":{"x":"in.open"}}
                    }
                }
            }}"#,
        )
        .unwrap();
        let (mut worker, mut events) = Worker::start_at(Paths { root });
        worker.receive(next(&mut events).await).unwrap();
        assert_eq!(worker.workspace_error, None);
        let ids = ["a", "b", "c", "d", "e"].map(str::to_owned);
        drain(&mut worker, &mut events, &ids).await;
        let mut faces = async |worker: &mut Worker, (node, key): (&str, &str), value: u32| {
            worker.set_field(node, key, value.into());
            loop {
                let reply = next(&mut events).await;
                let painted = match &reply {
                    Reply::Layout { result, .. } => {
                        let displays = &result.as_ref().unwrap().displays;
                        Some(displays.keys().cloned().collect::<Vec<_>>())
                    }
                    _ => None,
                };
                worker.receive(reply).unwrap();
                worker.dispatch_controls();
                if let Some(painted) = painted {
                    return painted;
                }
            }
        };
        assert_eq!(faces(&mut worker, ("a", "k"), 3).await, ["a", "b", "c"]);
        assert_eq!(reading(&worker, "c"), 12.);
        assert_eq!(worker.previews.displays.len(), 5);
        assert_eq!(faces(&mut worker, ("c", "k"), 5).await, ["c"]);
        assert_eq!(reading(&worker, "c"), 30.);
        assert_eq!(faces(&mut worker, ("d", "x"), 5).await, ["d", "e"]);
        assert_eq!(reading(&worker, "e"), 10.);
        worker.refresh.visible = ids.to_vec().into();
        worker.hand = Some("a".into());
        worker.pace.whole = true;
        worker.refresh.cost = Duration::ZERO;
        assert_eq!(faces(&mut worker, ("c", "k"), 4).await, ["c"]);
        worker.refresh.cost = Duration::from_secs(600);
        assert_eq!(faces(&mut worker, ("c", "k"), 3).await, ["c"]);
        worker.refresh.visible = ["a", "c"].map(str::to_owned).into();
        assert_eq!(faces(&mut worker, ("a", "k"), 4).await, ["a", "c"]);
        assert_eq!(reading(&worker, "c"), 24.);
    }

    #[test]
    fn changing_faces_take_turns_and_the_near_one_is_in_every_round() {
        let mut pace = Pace {
            near: HashSet::from(["a".to_owned()]),
            ..Pace::default()
        };
        let now = Instant::now();
        let look = |pace: &mut Pace, ids: &str, took| {
            let looked = ids.chars().map(|id| (id.to_string(), true)).collect();
            pace.arrive(looked, took, now);
            pace.left_out(now).cloned().collect::<String>()
        };
        assert_eq!(look(&mut pace, "abcdefgh", 2 * Pace::FRAME), "");
        assert_eq!(look(&mut pace, "abcdefgh", 2 * Pace::FRAME), "efgh");
        assert_eq!(look(&mut pace, "abcd", Pace::FRAME), "hbcd");
        assert_eq!(look(&mut pace, "aefg", Pace::FRAME), "defg");
        assert_eq!(pace.left_out(now + Pace::QUIET).count(), 0);
        pace.whole = true;
        assert_eq!(pace.left_out(now).count(), 0);
    }

    #[tokio::test]
    async fn a_face_left_out_or_lost_keeps_its_error_and_shows_its_last_value_later() {
        let folder = tempfile::tempdir_in("target").unwrap();
        let root = folder.path().to_owned();
        std::fs::create_dir(root.join("nodes")).unwrap();
        let source = r#"export default class {
            bad = false;
            static test = 'fields bad:boolean; in bad; out tick:number';
            execute({ bad }) {
                if (bad) throw Error("bad");
                return { tick: performance.now() };
            }
            display(_, result) { return gp.text(result?.tick ?? null); }
        }"#;
        std::fs::write(root.join("nodes/ticks.js"), source).unwrap();
        let workspace = r#"{"nodes":{
            "a":{"kind":"ticks"},
            "b":{"kind":"ticks"},
            "c":{"kind":"ticks","values":{"bad":true}}
        }}"#;
        std::fs::write(root.join("workspace.json"), workspace).unwrap();
        let ids = ["a", "b", "c"].map(str::to_owned);
        let (mut worker, mut events) = Worker::start_at(Paths { root });
        worker.receive(next(&mut events).await).unwrap();
        worker.queue(Edit::Transport(Command::Pause));
        worker.queue(Edit::Transport(Command::Step));
        drain(&mut worker, &mut events, &ids).await;
        let both = |worker: &Worker| ["a", "b"].map(|id| reading(worker, id));
        let [first, _] = both(&worker);
        worker.queue(Edit::Transport(Command::Step));
        loop {
            worker.later = vec!["a".into(), "c".into()];
            worker.request_view(ids.to_vec(), None, None);
            if worker.state == State::Idle {
                break;
            }
            worker.receive(next(&mut events).await).unwrap();
        }
        let [kept, last] = both(&worker);
        assert!(kept == first && last > first, "{first} {kept} {last}");
        assert!(worker.previews.errors.keys().eq(["c"]));
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(both(&worker), [last; 2]);

        (worker.refresh.visible, worker.owed.sent) = (ids.to_vec().into(), 1);
        worker.queue(Edit::Set {
            id: "a".into(),
            values: serde_json::from_value(serde_json::json!({ "bad": false })).unwrap(),
            scrub: None,
        });
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(worker.owed.made, 0, "{:?}", worker.owed.shown);

        worker.queue(Edit::Transport(Command::Step));
        let mut lost = 0;
        while !worker.drawn() {
            worker.request(ids.to_vec(), None);
            if worker.state != State::Idle {
                let reply = next(&mut events).await;
                let frame = matches!(reply, Reply::Frame(_)) && lost < 2;
                lost += usize::from(frame);
                let reply = if frame {
                    Reply::Frame(Err("lost".into()))
                } else {
                    reply
                };
                worker.receive(reply).unwrap();
                continue;
            }
            assert_eq!(both(&worker), [last; 2]);
            assert!(worker.tries_again_in().is_some());
            worker.retry.at = Some(Instant::now());
        }
        assert!(lost == 2 && both(&worker)[0] > last);
        assert!(worker.previews.errors.keys().eq(["c"]));
        (0..=Retry::MOST).for_each(|_| worker.retry.ask());
        assert_eq!(worker.tries_again_in(), None);
    }

    #[tokio::test]
    async fn an_earlier_preview_cannot_mark_the_next_drag_edit_as_saved() {
        let ids = ["n".to_owned(), "m".to_owned()];
        let (_folder, mut worker, mut events) = fader().await;
        pull("n", &mut worker, 0);
        worker.request_view(ids.to_vec(), None, Some("n".into()));
        while worker.state != State::Rendering {
            worker.receive(next(&mut events).await).unwrap();
            worker.dispatch_controls();
        }

        let preview = loop {
            let reply = next(&mut events).await;
            if matches!(reply, Reply::Layout { .. }) {
                break reply;
            }
            worker.receive(reply).unwrap();
        };
        pull("n", &mut worker, 1);
        assert!(!worker.obsolete(&preview));
        assert!(worker.pending.is_empty() && worker.unsaved());
        worker.receive(preview).unwrap();
        assert!(worker.state == State::Validating);
        assert!(worker.editing && worker.unsaved());
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(worker.snapshot.interfaces["n"].config["x"], 1);
    }

    #[tokio::test]
    async fn a_card_that_keeps_moving_does_not_hide_that_edits_are_shown() {
        let ids = ["n".to_owned(), "m".to_owned()];
        let (_folder, mut worker, mut events) = fader().await;
        drain(&mut worker, &mut events, &ids).await;
        let job = worker.repaint(vec!["m".into()]);
        worker.send(job);
        assert!(worker.shows_every_edit() && !worker.settled());
        pull("n", &mut worker, 0);
        assert!(!worker.shows_every_edit());
        while !worker.shows_every_edit() {
            worker.receive(next(&mut events).await).unwrap();
            worker.request(ids.to_vec(), None);
        }
        assert!(worker.confirmed("n"));
    }

    #[tokio::test]
    async fn a_cable_redraws_its_source_only_when_an_output_starts_or_stops_being_used() {
        let (_folder, mut worker, mut events) = fader().await;
        worker.queue(Edit::Add("fader".into(), Pos::default()));
        drain(&mut worker, &mut events, &["n".into()]).await;
        let added = worker.snapshot.graph.nodes[2].id.clone();
        let ids = ["n", "m", &*added].map(str::to_owned);
        let mut concerned = async |cable: Edit| {
            (worker.owed.sent, worker.refresh.visible) = (1, ids.to_vec().into());
            worker.owed.shown.clear();
            worker.queue(cable);
            until_edited(&mut worker, &mut events).await;
            let mut cards: Vec<_> = worker.owed.shown.keys().cloned().collect();
            cards.sort_by_key(|id| ids.iter().position(|known| known == id));
            drain(&mut worker, &mut events, &ids).await;
            cards
        };
        let join = |to: &str| Edit::Connect(WireSource::Output(port("n", "x")), port(to, "x"));
        assert_eq!(concerned(join("m")).await, ["n", "m"]);
        assert_eq!(concerned(join(&added)).await, [&*added]);
    }

    #[tokio::test]
    async fn a_deletion_cannot_finish_an_earlier_change_of_tick_rate() {
        let (_folder, mut worker, mut events) = fader().await;
        let remove = Edit::Delete(HashSet::from(["m".to_owned()]));
        for (touch, edit) in [(1, Edit::Ticks(20)), (2, remove)] {
            worker.owed.sent = touch;
            worker.queue(edit);
            worker.request_view(vec!["n".into(), "m".into()], None, None);
            until_edited(&mut worker, &mut events).await;
        }
        worker.pay(&Previews::default(), true, false);
        assert_eq!(worker.owed.made, 2);
        let frame = Previews {
            touch: 1,
            looked: [("n".to_owned(), true)].into(),
            ..Default::default()
        };
        worker.pay(&frame, true, false);
        assert_eq!(worker.owed.made, 0);
    }

    #[tokio::test]
    async fn a_change_counts_as_shown_only_when_every_card_it_touches_is_new() {
        let folder = tempfile::tempdir_in("target").unwrap();
        let root = folder.path().to_owned();
        std::fs::create_dir(root.join("nodes")).unwrap();
        let slow = r#"const cell = new Int32Array(new SharedArrayBuffer(4));
            export default class {
                static test = 'in n:number; out m:number';
                execute({ n }) { return { m: n }; }
                display({ n }) {
                    Atomics.wait(cell, 0, 0, 12);
                    return gp.text(n ?? -1);
                }
            }"#;
        let clock = r#"export default class {
            static test = 'fields value:number; in value; out n:number tick:number';
            value = 0;
            execute({ value }) { return { n: value, tick: performance.now() }; }
            display(_, result) { return gp.text(result?.n ?? null); }
        }"#;
        std::fs::write(root.join("nodes/slow.js"), slow).unwrap();
        std::fs::write(root.join("nodes/clock.js"), clock).unwrap();
        let cards: Vec<_> = (0..12).map(|i| format!("c{i}")).collect();
        let mut nodes = serde_json::json!({"s": {"kind": "clock"}});
        for id in &cards {
            nodes[id] = serde_json::json!({"kind": "slow", "inputs": {"n": "s.n"}});
        }
        let workspace = serde_json::json!({ "nodes": nodes }).to_string();
        std::fs::write(root.join("workspace.json"), workspace).unwrap();
        let (mut worker, mut events) = Worker::start_at(Paths { root });
        worker.receive(next(&mut events).await).unwrap();
        assert_eq!(worker.workspace_error, None);
        let visible: Vec<_> = ["s".to_owned()]
            .into_iter()
            .chain(cards.iter().cloned())
            .collect();
        worker.queue(Edit::Transport(Command::Play));
        let mut pieces = false;
        for value in 1..=6 {
            worker.set_field("s", "value", value.into());
            while !worker.shows_every_edit() {
                worker.request_view(visible.clone(), None, None);
                let reply = next(&mut events).await;
                let drops = value % 3 == 0 && matches!(reply, Reply::Frame(Ok(_)));
                if drops && !worker.previews.left.is_empty() {
                    worker.stale_preview = true;
                }
                worker.receive(reply).unwrap();
                pieces |= !worker.previews.left.is_empty();
            }
            let old = cards
                .iter()
                .filter(|id| reading(&worker, id) != f64::from(value));
            assert_eq!(old.count(), 0, "after change {value}");
        }
        assert!(pieces);
    }

    #[tokio::test]
    async fn a_late_face_of_a_drag_cannot_bring_back_a_deleted_node() {
        let ids = ["n".to_owned(), "m".to_owned()];
        let (_folder, mut worker, mut events) = fader().await;
        pull("n", &mut worker, 0);
        worker.request_view(ids.to_vec(), None, Some("n".into()));
        while worker.state != State::Rendering {
            worker.receive(next(&mut events).await).unwrap();
            worker.dispatch_controls();
        }
        pull("n", &mut worker, 1);
        worker.queue(Edit::Delete(HashSet::from(["m".to_owned()])));
        let mut late = None;
        while late.is_none() || worker.snapshot.interfaces.contains_key("m") {
            let reply = next(&mut events).await;
            if matches!(reply, Reply::Layout { .. }) {
                late = Some(reply);
            } else {
                worker.receive(reply).unwrap();
                worker.request(vec![], None);
            }
        }
        let late = late.unwrap();
        assert!(worker.obsolete(&late));
        worker.receive(late).unwrap();
        assert!(!worker.previews.displays.contains_key("m"));
        drain(&mut worker, &mut events, &ids[..1]).await;
        assert_eq!(reading(&worker, "n"), 1.);
    }

    #[tokio::test]
    async fn a_custom_drag_receives_every_move_in_order() {
        use serde_json::json;
        use std::fs;
        let folder = tempfile::tempdir_in("target").unwrap();
        let root = folder.path();
        fs::create_dir(root.join("nodes")).unwrap();
        fs::write(
            root.join("nodes/rail.js"),
            r#"export default class {
                at = 0;
                from = 0;
                moves = [];
                static test = 'fields at:number from:number moves:number[]; in at from moves';
                display({ at }) {
                    return gp.text("at " + at).onDrag({
                        at: ({ x }) => x < 0 ? fail() : x, from: ({ from }) => from.x, moves: ({ x }) => [...this.moves, x],
                    });
                }
            }"#,
        )
        .unwrap();
        fs::write(
            root.join("workspace.json"),
            r#"{"nodes":{"n":{"kind":"rail"}}}"#,
        )
        .unwrap();
        let ids = vec!["n".to_owned()];
        let (mut worker, mut events) = Worker::start_at(Paths {
            root: root.to_owned(),
        });
        worker.receive(next(&mut events).await).unwrap();
        worker.queue(Edit::Transport(Command::Pause));
        drain(&mut worker, &mut events, &ids).await;
        let event = |x: f64, begin: bool| json!({"gesture":"drag","begin":begin,"x":x,"y":0.5});
        let config = |worker: &Worker| worker.snapshot.interfaces["n"].config.clone();

        let root = &worker.previews.displays["n"].card.as_ref().unwrap().root;
        let Some(crate::editor::surface::Drag::Hand { name, .. }) = &root.drag else {
            panic!()
        };
        let pull = name.clone();
        worker.action("n", &pull, event(0.25, true));
        assert!(worker.state == State::Validating);
        for x in [0.625, -1., 0.5] {
            worker.action("n", &pull, event(x, false));
        }
        worker.request_view(ids.clone(), None, Some("n".into()));
        let edited = next_from_graph(&mut worker, &mut events).await;
        worker.receive(edited).unwrap();
        worker.request(ids.clone(), None);
        assert!(worker.state == State::Rendering);
        worker.action("n", &pull, event(0.875, false));
        let drawn = next_from_graph(&mut worker, &mut events).await;
        assert!(matches!(drawn, Reply::Layout { .. }));
        assert!(!worker.obsolete(&drawn));
        worker.receive(drawn).unwrap();

        drain(&mut worker, &mut events, &ids).await;
        let config = config(&worker);
        assert_eq!(config["moves"], json!([0.25, 0.625, 0.5, 0.875]));
        assert_eq!(config["from"], 0.25);
        assert_eq!(config["at"], 0.875);

        let display = &worker.previews.displays["n"];
        let root = &display.card.as_ref().unwrap().root;
        let Some(crate::editor::surface::Drag::Hand { name, .. }) = &root.drag else {
            panic!()
        };
        let (name, source) = (name.clone(), display.source.clone());
        worker.begin_drag("n");
        worker.act("n", &name, event(0.25, true), &source);
        worker.receive(next(&mut events).await).unwrap();
        assert!(worker.state == State::Rendering);
        worker.receive(next(&mut events).await).unwrap();
        assert_eq!(readout(&worker, "n"), "at 0.25");
        assert_eq!(
            worker.snapshot.interfaces["n"].config["moves"],
            json!([0.25, 0.625, 0.5, 0.875, 0.25])
        );
    }

    #[tokio::test]
    async fn a_held_number_and_an_open_field_keep_the_row_they_began_on() {
        use crate::editor::controls::{Entry, Field, Input};
        use serde_json::json;
        use std::fs;
        let folder = tempfile::tempdir_in("target").unwrap();
        let root = folder.path();
        fs::create_dir(root.join("nodes")).unwrap();
        fs::write(
            root.join("nodes/roster.js"),
            r#"import { canvas } from "@gemma/ui";
        export default class {
          all = { a: 10, b: "Birch", c: 30, d: "Dill" };
          static test = 'fields all:unknown; in all; out turn:number';
          turn = 0;
          execute() { delta(); return { turn: ++this.turn }; }
          display({ all: values }, result) {
            const turn = result?.turn;
            const names = turn % 2 ? ["a", "b", "c", "d"] : ["c", "d", "a", "b"];
            return canvas(100, 160, p => names.forEach((name, i) => p.show(values[name], 0, 40 * i, 100, 40, {
              type: { type: i % 2 ? "string" : "number" }, onPress: { all: ({ value }) => ({ ...values, [name]: value }) },
            })));
          }
        }"#,
        )
        .unwrap();
        fs::write(
            root.join("workspace.json"),
            r#"{"nodes":{"n":{"kind":"roster"}}}"#,
        )
        .unwrap();
        let ids = vec!["n".to_owned()];
        let (mut worker, mut events) = Worker::start_at(Paths {
            root: root.to_owned(),
        });
        worker.receive(next(&mut events).await).unwrap();
        worker.queue(Edit::Transport(Command::Pause));
        worker.queue(Edit::Transport(Command::Step));
        drain(&mut worker, &mut events, &ids).await;
        let fields = |worker: &Worker| {
            let (mut all, display) = (vec![], &worker.previews.displays["n"]);
            display.visit(&mut |part| {
                let edit = part.edit.as_ref();
                all.extend(edit.map(|edit| {
                    let field = Field::placed("n", edit, &display.source);
                    (field, edit.text.clone())
                }));
            });
            all
        };
        if fields(&worker)[1].1 != "Birch" {
            worker.queue(Edit::Transport(Command::Step));
            drain(&mut worker, &mut events, &ids).await;
        }
        assert_eq!(fields(&worker)[1].1, "Birch");
        let [(number, _), (word, text), ..] = &fields(&worker)[..] else {
            panic!()
        };
        let mut entry = Entry::new(Input::Field(word.clone()), text.clone());
        entry.begun = worker.confirmed("n");
        for _ in 0..3 {
            worker.queue(Edit::Transport(Command::Step));
            drain(&mut worker, &mut events, &ids).await;
            let (field, text) = fields(&worker).swap_remove(1);
            entry.meet(field, text);
        }
        assert_eq!(fields(&worker)[1].1, "Dill");
        let event = json!({"gesture":"drag","begin":true,"pixels":40,"fine":1});
        assert!(worker.edit_value(number, event));
        entry.buffer.write(None, "Ash");
        assert!(entry.commit(&mut worker).unwrap().is_ok());
        drain(&mut worker, &mut events, &ids).await;
        let all = &worker.snapshot.interfaces["n"].config["all"];
        assert!(all["a"].as_f64().unwrap() > 10., "{all}");
        assert_eq!(
            [&all["b"], &all["c"], &all["d"]],
            [&json!("Ash"), &json!(30), &json!("Dill")]
        );
    }

    #[tokio::test]
    async fn newer_clicks_survive_late_frames_and_validation_replies() {
        let (_folder, paths) = Paths::fixture();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        let ids = vec!["color-1".into(), "mix-3".into()];
        assert!(!worker.needs_layout);
        worker.request(ids.clone(), None);
        let stale = next(&mut events).await;
        assert!(matches!(stale, Reply::Frame(_)));
        let previous = mixed(&worker);
        worker.set_field("color-1", "brightness", serde_json::json!(0.95));
        worker.receive(stale).unwrap();
        assert_eq!(mixed(&worker), previous);

        worker.request(ids.clone(), None);
        let validation = next(&mut events).await;
        for brightness in [0.9, 0.85, 0.8] {
            worker.set_field("color-1", "brightness", serde_json::json!(brightness));
        }
        assert_eq!(
            worker.snapshot.interfaces["color-1"].config["brightness"],
            0.8
        );
        worker.receive(validation).unwrap();
        assert_eq!(
            worker.snapshot.interfaces["color-1"].config["brightness"],
            0.8
        );

        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(
            worker.snapshot.interfaces["color-1"].config["brightness"],
            0.8
        );
        assert_eq!(mixed(&worker).unwrap()[0], 128);
        worker.request(ids, None);
        assert!(worker.state == State::Idle);
    }

    #[tokio::test]
    async fn wheel_updates_publish_one_complete_color() {
        let (_folder, paths) = Paths::fixture();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        let ids = vec!["color-1".into(), "mix-3".into()];
        drain(&mut worker, &mut events, &ids).await;
        let sample = |worker: &Worker| {
            let mut code = None;
            worker.previews.displays["color-1"].visit(&mut |part| {
                code = code
                    .take()
                    .or(part.edit.as_ref().map(|edit| edit.text.clone()));
            });
            code.unwrap()
        };
        let initial = sample(&worker);
        worker.set_field("color-1", "hue", serde_json::json!(120));
        worker.request_view(ids.clone(), None, Some("n".into()));
        worker.set_field("color-1", "hue", serde_json::json!(240));
        assert_eq!(sample(&worker), initial);
        loop {
            worker.request(ids.clone(), None);
            let reply = next(&mut events).await;
            let drawn = matches!(reply, Reply::Layout { .. });
            worker.receive(reply).unwrap();
            if drawn {
                break;
            }
        }
        assert_eq!(sample(&worker), "#40FF40");
        assert_eq!(worker.snapshot.interfaces["color-1"].config["hue"], 240);
        assert_eq!(mixed(&worker).unwrap()[2], 159);
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(sample(&worker), "#4040FF");
        assert_eq!(worker.snapshot.interfaces["color-1"].config["hue"], 240);
        assert_eq!(mixed(&worker), Some([57, 108, 255]));
    }

    #[tokio::test]
    async fn a_refused_edit_keeps_the_outputs_drawn_on_the_card() {
        let (folder, paths) = Paths::bare();
        std::fs::write(
            folder.path().join("nodes/parts.ts"),
            r#"import type { Several } from "@gemma/core";
            export default class Parts {
              amount = 1;
              execute(): { part: Several<number> }{ return { part: [this.amount] }; }
            }"#,
        )
        .unwrap();
        std::fs::write(
            folder.path().join("workspace.json"),
            r#"{"nodes":{"p":{"kind":"parts"}}}"#,
        )
        .unwrap();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        drain(&mut worker, &mut events, &["p".into()]).await;
        assert!(
            worker.snapshot.interfaces["p"]
                .outputs
                .contains_key("part0")
        );
        worker.set_field("p", "amount", "red".into());
        worker.request(vec![], None);
        refused(&mut worker, &mut events).await;
        assert!(
            worker.snapshot.interfaces["p"]
                .outputs
                .contains_key("part0")
        );
    }

    #[tokio::test]
    async fn a_refused_value_says_why_and_leaves_the_card_usable() {
        let (_folder, paths) = Paths::fixture();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        let press = Instant::now();
        worker.scrub_field("color-1", "hue", "red".into(), press);
        let refused = next_from_graph(&mut worker, &mut events).await;
        worker.scrub_field("color-1", "hue", 120.into(), press);
        let error = worker.receive(refused).unwrap_err();
        assert!(error.text.to_lowercase().contains("hue"), "{error:?}");
        for _ in 0..2 {
            assert_eq!(worker.snapshot.interfaces["color-1"].config["hue"], 120);
            drain(&mut worker, &mut events, &["color-1".into()]).await;
        }
    }

    #[tokio::test]
    async fn invalid_input_rolls_back_and_other_edits_still_apply() {
        let (_folder, paths) = Paths::fixture();
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        worker.set_field("color-1", "hue", "red".into());
        worker.request(vec![], None);
        worker.set_field("color-1", "brightness", serde_json::json!(0.95));
        let error = refused(&mut worker, &mut events).await;
        assert!(error.text.to_lowercase().contains("hue"), "{error:?}");
        assert_eq!(worker.snapshot.interfaces["color-1"].config["hue"], 8);
        assert_eq!(
            worker.snapshot.interfaces["color-1"].config["brightness"],
            0.95
        );
        worker.request(vec![], None);
        worker.receive(next(&mut events).await).unwrap();
        assert_eq!(
            worker.snapshot.interfaces["color-1"].config["brightness"],
            0.95
        );
        assert_eq!(worker.snapshot.graph.connections.len(), 2);
    }

    #[tokio::test]
    async fn package_labels_reload_without_a_new_simulation() {
        use serde_json::json;
        use std::fs;
        let (_folder, paths) = Paths::bare();
        let root = paths.root.clone();
        let library = root.join("libraries/test");
        fs::create_dir_all(&library).unwrap();
        let project = r#"{"workspaces":["libraries/*"],"dependencies":{"test":"workspace:*"}}"#;
        fs::write(root.join("package.json"), project).unwrap();
        fs::write(
            library.join("runs.js"),
            r#"export default class {
                runs = 0;
                static test = 'out value:number';
                execute() { return { value: ++this.runs }; }
                display(_, result) { return gp.text(result?.value ?? null); }
            }"#,
        )
        .unwrap();
        fs::write(
            root.join("workspace.json"),
            r#"{"nodes":{"n":{"kind":"test#runs"}}}"#,
        )
        .unwrap();
        let save = |version: &str, name: &str, description: &str| {
            let gemma = json!({"name":name,"nodes":{"runs":"./runs.js"}});
            let manifest =
                json!({"name":"test","version":version,"description":description,"gemma":gemma});
            fs::write(library.join("package.json"), manifest.to_string()).unwrap();
        };
        let state = |worker: &Worker| {
            assert_eq!(worker.reload_error, None);
            let label = &worker.snapshot.project.labels["test"];
            (
                [&label.name, &label.description].map(String::clone),
                reading(worker, "n"),
                worker.status.position,
            )
        };
        let ids = ["n".to_owned()];
        save("1.0.0", "", "");
        let (mut worker, mut events) = Worker::start_at(paths);
        worker.receive(next(&mut events).await).unwrap();
        worker.queue(Edit::Transport(Command::Pause));
        worker.queue(Edit::Transport(Command::Step));
        drain(&mut worker, &mut events, &ids).await;
        let (label, runs, position) = state(&worker);
        assert_eq!(label, ["test", ""].map(String::from));
        assert!(position > 0.);

        for (name, description) in [("Titles", "Big letters"), ("Captions", "")] {
            save("1.0.0", name, description);
            reload(&mut worker, &mut events, &ids).await;
            let label = [name, description].map(String::from);
            assert_eq!(state(&worker), (label, runs, position));
        }
        save("1.1.0", "Captions", "");
        reload(&mut worker, &mut events, &ids).await;
        let (label, _, position) = state(&worker);
        assert_eq!((label, position), (["Captions", ""].map(String::from), 0.));
    }

    #[tokio::test]
    async fn a_shared_workspace_import_reloads_all_live_nodes_or_keeps_the_last_good_graph() {
        use std::fs;
        let dir = tempfile::tempdir_in("target").unwrap();
        let paths = Paths {
            root: dir.path().real().unwrap(),
        };
        let library = paths.root.join("libraries/test");
        fs::create_dir_all(&library).unwrap();
        fs::write(
            paths.root.join("package.json"),
            r#"{"name":"live","workspaces":["libraries/*"],"dependencies":{"test":"workspace:*"}}"#,
        )
        .unwrap();
        fs::write(
            library.join("package.json"),
            r#"{"name":"test","version":"1.0.0","gemma":{"nodes":{"a":"a.ts","b":"b.ts"}}}"#,
        )
        .unwrap();
        let helper = library.join("helper.ts");
        fs::write(&helper, "export const n: number=3;").unwrap();
        for name in ["a", "b"] {
            fs::write(
                library.join(format!("{name}.ts")),
                r#"
               import { n } from "./helper.ts";
               if (n === 11 && import.meta.path.includes("a.ts")) throw Error("Only A is broken");
               export default class {
                   static meta = { name: "Number " + n };
                   static test = 'out value:number';
                   execute() { return { value: n }; }
                   display(_, result) { return gp.text(result?.value ?? null); }
               }
            "#,
            )
            .unwrap();
        }
        fs::write(
            paths.root.join("workspace.json"),
            r#"{"nodes":{"a":{"kind":"test#a"},"b":{"kind":"test#b"}}}"#,
        )
        .unwrap();
        let (mut worker, mut events) = Worker::start_at(paths);
        let ids = vec!["a".into(), "b".into()];
        worker.receive(next(&mut events).await).unwrap();
        drain(&mut worker, &mut events, &ids).await;
        assert_eq!(reading(&worker, "a"), 3.);
        worker.queue(Edit::Transport(Command::Pause));
        worker.queue(Edit::Transport(Command::Rate(0.5)));
        drain(&mut worker, &mut events, &ids).await;
        for (source, expected, failed) in [
            ("export const renamed=1;", [3, 3], true),
            ("export const n:number=11;", [3, 11], false),
            ("export const n:number=7;", [7, 7], false),
        ] {
            fs::write(&helper, source).unwrap();
            worker.receive(next(&mut events).await).unwrap();
            drain(&mut worker, &mut events, &ids).await;
            assert_eq!(
                worker.reload_error.is_some(),
                failed,
                "{:?}",
                worker.reload_error
            );
            assert!(!worker.status.running);
            assert_eq!(worker.status.rate, 0.5);
            for (id, expected) in ids.iter().zip(expected) {
                assert_eq!(
                    worker
                        .library
                        .values()
                        .find(|entry| entry.stem == format!("test#{id}") && entry.listed)
                        .unwrap()
                        .metadata
                        .name,
                    format!("Number {expected}")
                );
                assert_eq!(reading(&worker, id), f64::from(expected));
            }
        }
    }
}
