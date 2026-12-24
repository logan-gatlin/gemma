use super::{
    Camera, Editor, GRID, LEAST_ZOOM, Pos,
    catalog::{Catalog, Library, NodeKind},
    controls::Target,
    disk::{Seen, same_file},
    display::{Display, Widget},
    document::Document,
    files::Failure,
    pos,
    projects::home,
    sources::Paths,
    surface::Press,
};
use gemma::{Graph, Node, NodeGroup};
use gpui::{Bounds, Pixels, Size};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

const VERSION: u32 = 1;
const CLOCK: &str = "@gemma/motion#clock";
pub(super) const MISSING: &str = "The file does not exist.";
pub(super) const UNLOADED: &str =
    "This file did not load, so Gemma does not write over it. Save under another name.";

const RETRY: [Duration; 2] = [Duration::from_millis(500), Duration::from_secs(8)];
const PATIENCE: Duration = Duration::from_secs(5);

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Workspace {
    version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<PathBuf>,
    pub graph: Graph,
    #[serde(default)]
    pub layout: Layout,
    #[serde(skip)]
    files: BTreeMap<(usize, String), bool>,
}

pub(super) struct Applied {
    pub layout: Layout,
    pub graph_changed: bool,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Layout {
    positions: BTreeMap<String, [f64; 2]>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    placed: BTreeMap<String, [f64; 2]>,
    order: Vec<String>,
    expanded: BTreeSet<Target>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    closed: Vec<super::Socket>,
    camera: Option<View>,
    #[serde(skip)]
    pub notes: Vec<String>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct View {
    #[serde(default, skip_serializing)]
    pan: [f32; 2],
    zoom: f32,
}

fn xy(p: Pos) -> [f64; 2] {
    [f32::from(p.x) as f64, f32::from(p.y) as f64]
}

fn centroid(points: impl ExactSizeIterator<Item = [f64; 2]>) -> [f64; 2] {
    let count = points.len().max(1) as f64;
    let sum = points.fold([0., 0.], |[x, y], [dx, dy]| [x + dx, y + dy]);
    sum.map(|v| v / count)
}

#[derive(Default)]
pub(super) struct Viewport {
    size: Option<Size<Pixels>>,
    file_origin: [f64; 2],
}

impl Viewport {
    pub(super) fn of(size: Size<Pixels>) -> Self {
        Self {
            size: Some(size),
            ..Self::default()
        }
    }

    pub(super) fn has(&self, size: Size<Pixels>) -> bool {
        self.size == Some(size)
    }

    pub(super) fn size(&self) -> Option<Size<Pixels>> {
        self.size
    }

    fn save(&mut self, layout: &mut Layout) {
        self.file_origin = layout.rebase().map(|v| -v);
    }

    fn restore(
        &mut self,
        layout: &mut Layout,
        camera: &mut Camera,
        positions: &HashMap<String, Pos>,
    ) -> (Pos, bool) {
        let zoom = layout.camera.as_ref().map_or(1., |view| view.zoom);
        let [ox, oy] = self.file_origin;
        let anchored = positions.iter().any(|(id, &at)| {
            layout
                .positions
                .get(id)
                .is_some_and(|[x, y]| at == pos((x - ox) as f32, (y - oy) as f32))
        });
        self.file_origin = layout.rebase();
        let [x, y] = self.file_origin;
        let moved = pos((x - ox) as f32, (y - oy) as f32);
        if anchored && (saved_zoom(*camera) - zoom).abs() <= f32::EPSILON * zoom {
            camera.pan += moved * camera.scale();
        } else {
            camera.log_zoom = zoom.log2();
            self.size = None;
        }
        (moved, anchored)
    }

    pub(super) fn update(
        &mut self,
        camera: &mut Camera,
        view: Size<Pixels>,
        cards: &[Bounds<Pixels>],
    ) -> bool {
        match self.size.replace(view) {
            Some(old) if old == view => return false,
            Some(old) => camera.pan += view.center() - old.center(),
            None => {
                if camera.log_zoom <= LEAST_ZOOM {
                    camera.log_zoom = Camera::least_zoom(cards, view);
                }
                let [x, y] = centroid(cards.iter().map(|card| xy(card.center())));
                camera.pan = view.center() - pos(x as f32, y as f32) * camera.scale();
                camera.keep_visible(cards, view);
            }
        }
        true
    }
}

fn saved_zoom(camera: Camera) -> f32 {
    camera.scale().max(LEAST_ZOOM.exp2())
}

fn visit_presses(widgets: &[Widget], visit: &mut dyn FnMut(&Press)) {
    for widget in widgets {
        match widget {
            Widget::Surface(s) => s.root.visit(&mut |element| {
                element.press.iter().for_each(&mut *visit);
            }),
            Widget::Ports { widget, .. } => visit_presses(std::slice::from_ref(widget), visit),
            Widget::Details { children, .. }
            | Widget::Row { children, .. }
            | Widget::Grid { children, .. }
            | Widget::Column { children, .. } => visit_presses(children, visit),
            _ => (),
        }
    }
}

fn clear_presses(widgets: &[Widget], config: &mut gemma::Values) {
    visit_presses(widgets, &mut |press| {
        if let Press::Hold { binding } = press {
            config.shift_remove(binding);
        }
    });
}

fn named_files(node: &Node, display: &Display) -> Vec<(String, bool)> {
    let mut files = vec![];
    visit_presses(&display.widgets, &mut |press| {
        let file = press.file(&node.config);
        files.extend(file.map(|(key, wanted)| (key.to_owned(), wanted)));
    });
    files
}

pub(super) fn make_portable(node: &mut Node, definition: &NodeKind, display: Option<&Display>) {
    node.kind.clone_from(&definition.stem);
    clear_presses(&definition.display.widgets, &mut node.config);
    if let Some(display) = display {
        clear_presses(&display.widgets, &mut node.config);
    }
}

pub(super) fn apply_names(graph: &mut Graph, catalog: &Catalog) -> Result<(), String> {
    let project = &catalog.sources.project;
    for node in &mut graph.nodes {
        if let Ok(kind) = project.resolve(&node.kind) {
            node.kind = kind.to_owned();
        }
    }
    project.apply_renames(graph)
}

pub(super) fn find_kinds(
    graph: &mut Graph,
    doc: &mut Document,
    catalog: &mut Catalog,
) -> Result<usize, String> {
    catalog.recover_packages(doc, graph)?;
    let kinds = catalog
        .entries
        .iter()
        .map(|(id, entry)| (entry.stem.as_str(), id))
        .collect::<BTreeMap<_, _>>();
    let mut next_id = 1;
    for node in &mut graph.nodes {
        let portable = node.kind.as_str();
        let key = kinds
            .get(portable)
            .ok_or_else(|| format!("{} uses missing library node {:?}", node.id, node.kind))?;
        let definition = &catalog.entries[*key];
        if !portable.contains('#')
            && definition.listed
            && definition.rejected.as_ref().is_some_and(|r| r.placeholder)
        {
            return Err(format!(
                "Fix {} to load {}",
                catalog.sources.path(portable).display(),
                node.id
            ));
        }
        clear_presses(&definition.display.widgets, &mut node.config);
        node.kind.clone_from(key);
    }
    let nodes = graph.nodes.iter().map(|node| &node.id);
    let groups = graph.groups.iter().map(|group| &group.id);
    for id in nodes.chain(groups) {
        if let Some((_, number)) = id.rsplit_once('-')
            && let Ok(n) = number.parse::<usize>()
            && let Some(next) = n.checked_add(1)
            && next < usize::MAX
        {
            next_id = next_id.max(next);
        }
    }
    Ok(next_id)
}

impl Workspace {
    pub fn starter() -> Self {
        serde_json::from_str(Self::fresh()).expect("built-in workspace")
    }

    pub fn fresh() -> &'static str {
        include_str!("starter.json")
    }

    pub fn read(path: &Path) -> Result<Self, String> {
        let broken = |e: io::Error| match e.kind() {
            io::ErrorKind::NotFound => MISSING.to_owned(),
            _ => e.to_string(),
        };
        if !fs::metadata(path).map_err(broken)?.is_file() {
            return Err("This is not a file.".into());
        }
        let file = io::BufReader::new(fs::File::open(path).map_err(broken)?);
        let workspace: Self =
            serde_json::from_reader(file).map_err(|e| format!("This is not a workspace: {e}"))?;
        workspace.check()?;
        Ok(workspace)
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let workspace: Self = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        workspace.check()?;
        Ok(workspace)
    }

    pub fn text(&self) -> Result<String, String> {
        encode(self).map_err(|e| e.to_string())
    }

    pub fn check(&self) -> Result<(), String> {
        if self.version != VERSION {
            return Err(format!("Unsupported workspace version {}", self.version));
        }
        self.layout.validate()
    }

    pub fn belongs(&self, file: &Path, root: &Path) -> Result<(), String> {
        let named = self.project.as_ref();
        match named.and_then(|project| Paths::named(file, project)) {
            Some(other) if other != root => Err(format!(
                "It belongs to the project {}. Open the file again to load it there.",
                other.display()
            )),
            _ => Ok(()),
        }
    }

    pub fn capture(
        graph: &Graph,
        library: &Library,
        displays: &BTreeMap<String, Arc<Display>>,
        layout: Layout,
    ) -> Self {
        let mut graph = graph.clone();
        let mut files = BTreeMap::new();
        for (index, node) in graph.nodes.iter_mut().enumerate() {
            let definition = &library[&node.kind];
            let display = displays.get(&node.id).map(|d| &**d);
            for display in [Some(&*definition.display), display].into_iter().flatten() {
                for (key, wanted) in named_files(node, display) {
                    *files.entry((index, key)).or_default() |= wanted;
                }
            }
            make_portable(node, definition, display);
        }
        Self {
            version: VERSION,
            project: None,
            graph,
            layout,
            files,
        }
    }

    pub fn anchor_files(&mut self, root: &Path) {
        for (node, key) in self.files.keys() {
            if let Some(Value::String(path)) = self.graph.nodes[*node].config.get_mut(key)
                && !path.is_empty()
                && let Some(whole) = root.join(&path).to_str()
            {
                *path = whole.to_owned();
            }
        }
    }

    pub fn carry_files(&mut self, carry: &mut home::Carry) -> io::Result<()> {
        for ((node, key), wanted) in &self.files {
            let setting = self.graph.nodes[*node].config.get_mut(key);
            if let Some(Value::String(path)) = setting {
                *path = carry(path, *wanted)?;
            }
        }
        Ok(())
    }

    pub fn adopt_files(&mut self, catalog: &Catalog) {
        for node in &mut self.graph.nodes {
            for (key, _) in named_files(node, &catalog.entries[&node.kind].display) {
                if let Some(Value::String(path)) = node.config.get_mut(&key)
                    && Path::new(path).is_absolute()
                {
                    *path = home::within(&catalog.sources.project.root, Path::new(path));
                }
            }
        }
    }

    pub fn resolve(&mut self, doc: &mut Document, catalog: &mut Catalog) -> Result<usize, String> {
        self.check()?;
        apply_names(&mut self.graph, catalog)?;
        self.layout.notes = std::mem::take(&mut self.graph.notes);
        let clock = catalog.sources.project.resolve(CLOCK).unwrap_or(CLOCK);
        self.layout.place_clock(&self.graph, clock);
        find_kinds(&mut self.graph, doc, catalog)
    }

    pub fn apply(mut self, doc: &mut Document, catalog: &mut Catalog) -> Result<Applied, String> {
        let next_id = self.resolve(doc, catalog)?;
        let graph_changed = self.graph != doc.graph;
        if graph_changed {
            for node in &self.graph.nodes {
                catalog.ensure(doc, &node.kind)?;
            }
            doc.commit(self.graph, false)?;
            doc.next_id = next_id;
            doc.brought.clear();
        }
        Ok(Applied {
            layout: self.layout,
            graph_changed,
        })
    }
}

impl Layout {
    pub fn new(
        positions: &HashMap<String, Pos>,
        placed: &HashMap<String, Pos>,
        order: &[String],
        expanded: &HashSet<Target>,
        closed: &[super::Socket],
        camera: Camera,
        viewport: &mut Viewport,
    ) -> Self {
        let places = |places: &HashMap<String, Pos>| {
            let places = places.iter().map(|(id, p)| (id.clone(), xy(*p)));
            places.collect()
        };
        let mut layout = Self {
            positions: places(positions),
            placed: places(placed),
            order: order.to_vec(),
            expanded: expanded.iter().cloned().collect(),
            closed: closed.to_vec(),
            camera: Some(View {
                pan: [0.; 2],
                zoom: saved_zoom(camera),
            }),
            notes: vec![],
        };
        viewport.save(&mut layout);
        layout
    }

    fn validate(&self) -> Result<(), String> {
        if self
            .positions
            .values()
            .chain(self.placed.values())
            .flatten()
            .any(|v| !(*v as f32).is_finite())
        {
            return Err("Node positions must be finite".into());
        }
        if let Some(camera) = &self.camera
            && (camera.pan.iter().any(|v| !v.is_finite()) || !(0.25..=4.).contains(&camera.zoom))
        {
            return Err("Camera needs a finite pan and zoom between 0.25 and 4".into());
        }
        Ok(())
    }

    fn grid_origin(&self) -> [f64; 2] {
        let step = f64::from(GRID);
        centroid(self.positions.values().copied()).map(|v| (v / step + 0.5).floor() * step)
    }

    fn rebase(&mut self) -> [f64; 2] {
        let [x, y] = self.grid_origin();
        for p in self.positions.values_mut().chain(self.placed.values_mut()) {
            p[0] -= x;
            p[1] -= y;
        }
        [x, y]
    }

    fn place_clock(&mut self, graph: &Graph, kind: &str) {
        let at = |id: &String| self.positions.get(id).copied();
        let mut nodes = graph.nodes.iter();
        let Some(clock) = nodes.find(|n| n.kind == kind && at(&n.id).is_none()) else {
            return;
        };
        let wires = graph.connections.iter();
        let fed = wires.filter(|wire| wire.from.node == clock.id);
        let by_x = |a: &[f64; 2], b: &[f64; 2]| a[0].total_cmp(&b[0]);
        let level = fed.filter_map(|wire| at(&wire.to.node)).min_by(by_x);
        let edge = self.positions.values().copied().min_by(by_x);
        if let (Some([x, _]), Some([_, y])) = (edge, level) {
            let x = x - 16. * f64::from(GRID);
            self.positions.insert(clock.id.clone(), [x, y]);
        }
    }

    pub fn places(&self) -> [HashMap<String, Pos>; 2] {
        [&self.positions, &self.placed].map(|places| {
            let places = places.iter();
            let places = places.map(|(id, [x, y])| (id.clone(), pos(*x as f32, *y as f32)));
            places.collect()
        })
    }

    pub fn stack(&self) -> (&[String], HashSet<Target>) {
        (&self.order, self.expanded.iter().cloned().collect())
    }

    pub fn dissolve(&mut self, group: &NodeGroup) {
        let place = |places: &BTreeMap<String, [f64; 2]>| places.get(&group.id).copied();
        if let Some(([x, y], [from_x, from_y])) = place(&self.positions).zip(place(&self.placed)) {
            for id in &group.members {
                if let Some(at) = self.positions.get_mut(id) {
                    *at = [at[0] + x - from_x, at[1] + y - from_y];
                }
            }
        }
        self.forget(&[group.id.clone(), group.inlet(), group.outlet()]);
    }

    pub fn forget(&mut self, ids: &[String]) {
        for places in [&mut self.positions, &mut self.placed] {
            places.retain(|id, _| !ids.contains(id));
        }
        self.order.retain(|id| !ids.contains(id));
        self.expanded.retain(|section| !ids.contains(&section.node));
        self.closed
            .retain(|socket| !ids.contains(&socket.endpoint.node));
    }

    pub fn rename(&mut self, ids: &HashMap<String, String>) {
        let new = |id: &String| ids.get(id).cloned();
        for places in [&mut self.positions, &mut self.placed] {
            let old = std::mem::take(places).into_iter();
            *places = old.filter_map(|(id, at)| Some((new(&id)?, at))).collect();
        }
        self.order = self.order.iter().filter_map(new).collect();
        let sections = std::mem::take(&mut self.expanded).into_iter();
        self.expanded = sections
            .filter_map(|mut section| {
                section.node = new(&section.node)?;
                Some(section)
            })
            .collect();
        self.closed.retain_mut(|socket| {
            let id = new(&socket.endpoint.node);
            id.map(|id| socket.endpoint.node = id).is_some()
        });
    }

    pub fn complete(&mut self, graph: &Graph) {
        let nodes = graph.nodes.iter().map(|node| node.id.clone());
        let groups = graph.groups.iter();
        let groups = groups.flat_map(|group| [group.id.clone(), group.inlet(), group.outlet()]);
        let ids: Vec<_> = nodes.chain(groups).collect();
        let mut remaining: HashSet<_> = ids.iter().map(String::as_str).collect();
        self.expanded
            .retain(|t| remaining.contains(t.node.as_str()));
        self.closed
            .retain(|socket| remaining.contains(socket.endpoint.node.as_str()));
        self.positions
            .retain(|id, _| remaining.contains(id.as_str()));
        self.placed.retain(|id, _| {
            self.positions.contains_key(id) && !graph.nodes.iter().any(|node| node.id == *id)
        });
        self.order.retain(|id| remaining.remove(id.as_str()));
        let missing = ids.iter().filter(|id| remaining.contains(id.as_str()));
        self.order.extend(missing.cloned());

        let [left, top] = self.grid_origin();
        let mut next = self.positions.len();
        for node in &graph.nodes {
            self.positions.entry(node.id.clone()).or_insert_with(|| {
                let x = (next % 3) as f64 * 16. * f64::from(GRID);
                let y = (next / 3) as f64 * 14. * f64::from(GRID);
                next += 1;
                [left + x, top + y]
            });
        }
        self.place_groups(graph);
    }

    fn place_groups(&mut self, graph: &Graph) {
        let mut groups: Vec<_> = graph.groups.iter().collect();
        groups.sort_by_key(|group| graph.contents(&group.id).len());
        let step = f64::from(GRID);
        for group in groups {
            let members = group.members.iter();
            let members: Vec<_> = members
                .filter_map(|id| self.positions.get(id).copied())
                .collect();
            let [x, y] = centroid(members.iter().copied()).map(|v| (v / step).round() * step);
            let edges = members.iter().map(|[x, _]| *x);
            let left = edges.clone().fold(x, f64::min) - 16. * step;
            let right = edges.fold(x, f64::max) + 24. * step;
            let places = [
                (group.id.clone(), x),
                (group.inlet(), left),
                (group.outlet(), right),
            ];
            for (id, x) in places {
                self.positions.entry(id).or_insert([x, y]);
            }
        }
    }
}

impl Editor {
    pub(super) fn save_workspace(&mut self) {
        if !self.worker.can_save() {
            self.worker.changed();
            return;
        }
        let (camera, viewport) = self.levels.outermost(self.camera, &mut self.viewport);
        let layout = Layout::new(
            &self.positions,
            &self.placed,
            &self.order,
            &self.controls.expanded,
            &self.controls.closed,
            camera,
            viewport,
        );
        self.worker.save_workspace(layout);
    }

    pub(super) fn layout_of(&self, graph: &Graph) -> Layout {
        let mut layout = Layout::new(
            &self.positions,
            &self.placed,
            &self.order,
            &self.controls.expanded,
            &self.controls.closed,
            Camera::default(),
            &mut Viewport::default(),
        );
        layout.complete(graph);
        layout.camera = None;
        layout.rebase();
        layout
    }

    pub(super) fn add_layout(&mut self, layout: Layout) {
        let [positions, placed] = layout.places();
        self.positions.extend(positions);
        self.placed.extend(placed);
        self.order.extend(layout.order);
        self.controls.expanded.extend(layout.expanded);
        self.controls.closed.extend(layout.closed);
    }

    pub(super) fn restore_layout(&mut self, mut layout: Layout) {
        self.drag = None;
        self.wire_source = None;
        self.cables = Default::default();
        self.selected.clear();
        self.selected_wire = None;
        self.hovered_wire = None;
        self.hovered_port = None;
        self.inspector = None;
        self.action_error = None;
        self.menu = Default::default();
        self.controls = Default::default();
        self.conversion = std::mem::take(&mut layout.notes);
        if !self.conversion.is_empty()
            && let Some(name) = self.worker.file().and_then(Path::file_name)
            && let Some(copy) = self.worker.old_copy()
        {
            self.conversion.push(format!(
                "The first save to {} keeps the original as {}.",
                name.to_string_lossy(),
                copy.display()
            ));
        }
        layout.complete(&self.worker.snapshot.graph);
        self.settle_view();
        let mut views = self.levels.views(&mut self.camera, &mut self.viewport);
        let (camera, viewport) = views.next().expect("at least one canvas");
        let (moved, same) = viewport.restore(&mut layout, camera, &self.positions);
        for (camera, viewport) in views {
            if same {
                camera.pan += moved * camera.scale();
            } else {
                *viewport = Viewport::default();
            }
        }
        self.history.shift(moved);
        [self.positions, self.placed] = layout.places();
        self.crowded = true;
        self.order = layout.order;
        self.controls.expanded.extend(layout.expanded);
        self.controls.closed = layout.closed;
    }
}

type Contents = Result<Option<Arc<str>>, String>;

fn read(path: &Path) -> io::Result<Contents> {
    Ok(match fs::read_to_string(path) {
        Ok(s) => Ok(Some(s.into())),
        Err(e) if e.kind() == io::ErrorKind::InvalidData => Err(e.to_string()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => match path.parent() {
            Some(folder) if !folder.is_dir() => return Err(no_folder(folder)),
            _ => Ok(None),
        },
        Err(e) => return Err(e),
    })
}

fn no_folder(folder: &Path) -> io::Error {
    let reason = format!("The folder {} does not exist.", folder.display());
    io::Error::new(io::ErrorKind::NotFound, reason)
}

#[derive(Clone)]
pub(super) struct Revision {
    serial: u64,
    contents: Contents,
}

impl Revision {
    pub fn scene(text: String) -> Self {
        Self {
            serial: 0,
            contents: Ok(Some(text.into())),
        }
    }

    pub fn first() -> Self {
        Self {
            serial: 0,
            contents: Ok(None),
        }
    }

    pub fn old_copy(&self, path: &Path) -> Option<PathBuf> {
        let text = self.contents.as_ref().ok()?.as_ref()?;
        Some(old_copy(path, text).ok()?.file_name()?.into())
    }

    pub fn parse(&self) -> Result<Option<Workspace>, String> {
        match self.contents.as_ref().map_err(Clone::clone)? {
            Some(text) => serde_json::from_str(text)
                .map(Some)
                .map_err(|e| e.to_string()),
            None if self.serial == 0 => Ok(None),
            None => Err("File removed. Use Save to write a new one.".into()),
        }
    }

    pub fn project(&self) -> Option<PathBuf> {
        let workspace = self.parse().ok()??;
        workspace.check().ok()?;
        workspace.project
    }
}

#[derive(Clone)]
pub(super) struct Created {
    pub path: PathBuf,
    pub revision: Revision,
    pub apart: bool,
}

pub(super) enum Event {
    Created(Result<Created, Failure>),
    Changed(Revision),
    Saved(u64, Option<String>),
}

struct Pending {
    change: u64,
    serial: u64,
    workspace: Workspace,
    due: Instant,
    pause: Duration,
}

#[derive(Default)]
struct Shared {
    pending: Mutex<Option<Pending>>,
    replacing: Mutex<()>,
    left: AtomicBool,
}

impl Shared {
    fn leave(&self) {
        self.left.store(true, Ordering::Release);
        self.pending.lock().unwrap().take();
    }

    fn is_left(&self) -> bool {
        self.left.load(Ordering::Acquire)
    }

    fn settle(&self) {
        let limit = Instant::now() + Duration::from_secs(1);
        while self.replacing.try_lock().is_err() && Instant::now() < limit {
            thread::sleep(Duration::from_millis(1));
        }
    }
}

pub(super) struct Store {
    shared: Arc<Shared>,
    stop: mpsc::Sender<()>,
    ended: mpsc::Receiver<()>,
}

impl Store {
    pub fn start(path: PathBuf, notify: impl Fn(Event) + Send + 'static) -> (Self, Revision) {
        let initial = Revision {
            serial: 0,
            contents: read(&path).unwrap_or_else(|e| match e.kind() {
                io::ErrorKind::NotFound => Ok(None),
                _ => Err(e.to_string()),
            }),
        };
        let disk = initial.clone();
        let store = Self::spawn(move |inbox, shared| watch(&path, disk, inbox, shared, &notify));
        (store, initial)
    }

    pub fn create(
        &self,
        path: PathBuf,
        replace: bool,
        workspace: Workspace,
        active: PathBuf,
        loaded: bool,
        notify: impl Fn(Event) + Send + 'static,
    ) -> Self {
        let present = self.shared.clone();
        Self::spawn(move |inbox, shared| {
            let created = create(&path, replace, workspace, &active, loaded, &present);
            let next = created.as_ref().ok().cloned();
            notify(Event::Created(created));
            if let Some(Created { path, revision, .. }) = next {
                watch(&path, revision, inbox, shared, &notify);
            }
        })
    }

    fn spawn(run: impl FnOnce(&mpsc::Receiver<()>, &Shared) + Send + 'static) -> Self {
        let (stop, inbox) = mpsc::channel();
        let (end, ended) = mpsc::channel();
        let shared = Arc::<Shared>::default();
        let theirs = shared.clone();
        thread::Builder::new()
            .name("gemma-workspace".into())
            .spawn(move || {
                let _end = end;
                run(&inbox, &theirs);
            })
            .expect("start workspace storage");
        Self {
            shared,
            stop,
            ended,
        }
    }

    pub fn save(&self, change: u64, revision: &Revision, workspace: Workspace) {
        *self.shared.pending.lock().unwrap() = Some(Pending {
            change,
            serial: revision.serial,
            workspace,
            due: Instant::now(),
            pause: RETRY[0],
        });
    }

    pub fn leave(&self) {
        self.shared.leave();
    }
}

impl Drop for Store {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        let _ = self.ended.recv_timeout(PATIENCE);
    }
}

fn watch(
    path: &Path,
    mut disk: Revision,
    inbox: &mpsc::Receiver<()>,
    shared: &Shared,
    notify: &impl Fn(Event),
) {
    let mut project = named_project(&disk.contents);
    let mut previous = disk.contents.clone();
    let mut seen = Seen::default();
    loop {
        let closing = !matches!(
            inbox.recv_timeout(Duration::from_millis(125)),
            Err(mpsc::RecvTimeoutError::Timeout)
        );
        if shared.is_left() {
            break;
        }
        let look = seen.refresh(|used| {
            used.insert(path.to_owned());
            read(path)
        });
        let (current, trouble) = match look {
            None => (previous.clone(), None),
            Some(Ok(contents)) => (contents, None),
            Some(Err(error)) => {
                seen.forget();
                (disk.contents.clone(), Some(error))
            }
        };
        if current != disk.contents {
            if current == previous {
                disk = Revision {
                    serial: disk.serial + 1,
                    contents: current.clone(),
                };
                project = named_project(&disk.contents);
                notify(Event::Changed(disk.clone()));
            }
            previous = current;
        } else {
            previous = current;
            let due = |pending: &mut Pending| closing || pending.due <= Instant::now();
            let pending = shared.pending.lock().unwrap().take_if(due);
            if let Some(mut pending) = pending
                && pending.serial == disk.serial
            {
                pending.workspace.project.clone_from(&project);
                let change = pending.change;
                let known = &mut disk.contents;
                let result = match trouble {
                    Some(error) => Err(error),
                    None => save(path, known, &pending.workspace, shared),
                };
                previous = disk.contents.clone();
                let keep = |pending| {
                    shared.pending.lock().unwrap().get_or_insert(pending);
                };
                match result {
                    Ok(true) => notify(Event::Saved(change, None)),
                    Ok(false) => {
                        seen.forget();
                        keep(pending);
                    }
                    Err(error) => {
                        pending.due = Instant::now() + pending.pause;
                        pending.pause = RETRY[1].min(pending.pause * 2);
                        keep(pending);
                        notify(Event::Saved(change, Some(error.to_string())));
                    }
                }
            }
        }
        if closing {
            break;
        }
    }
}

fn named_project(contents: &Contents) -> Option<PathBuf> {
    #[derive(Deserialize)]
    struct Head {
        project: Option<PathBuf>,
    }
    let text = contents.as_ref().ok()?.as_ref()?;
    serde_json::from_str::<Head>(text).ok()?.project
}

fn encode(workspace: &Workspace) -> io::Result<String> {
    let mut json = serde_json::to_string_pretty(workspace)?;
    json.push('\n');
    Ok(json)
}

fn rights(path: &Path) -> io::Result<fs::Permissions> {
    let rights = fs::metadata(path)?.permissions();
    if rights.readonly() {
        return Err(io::Error::other("The file is read-only."));
    }
    Ok(rights)
}

fn save(
    path: &Path,
    known: &mut Contents,
    workspace: &Workspace,
    shared: &Shared,
) -> io::Result<bool> {
    let json = encode(workspace)?;
    if matches!(known, Ok(Some(text)) if text.as_ref() == json) {
        return Ok(true);
    }
    let new = match known {
        Ok(text) => text.is_none(),
        Err(e) => return Err(io::Error::other(e.clone())),
    };
    if !new && let Err(e) = rights(path) {
        return match e.kind() {
            io::ErrorKind::NotFound => Ok(false),
            _ => Err(e),
        };
    }
    let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap()).map_err(plain)?;
    file.as_file_mut().write_all(json.as_bytes())?;
    file.as_file().sync_all()?;
    let _turn = shared.replacing.lock().unwrap();
    if read(path)? != *known || shared.is_left() {
        return Ok(false);
    }
    if let Ok(Some(old)) = known
        && !back_up_conversion(path, old)?
    {
        return Ok(false);
    }
    if new {
        file.persist_noclobber(path)?;
    } else {
        file.as_file().set_permissions(rights(path)?)?;
        if shared.is_left() {
            return Ok(false);
        }
        file.persist(path)?;
    }
    *known = Ok(Some(json.into()));
    Ok(true)
}

pub(super) fn place(path: &Path) -> io::Result<PathBuf> {
    if let Ok(path) = path.canonicalize() {
        return Ok(path);
    }
    let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(io::Error::other("Choose a name for the file."));
    };
    match folder.canonicalize() {
        Ok(folder) => Ok(folder.join(name)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Err(no_folder(folder)),
        Err(e) => Err(e),
    }
}

fn blank(folder: &Path) -> io::Result<tempfile::NamedTempFile> {
    let mut options = tempfile::Builder::new();
    options.prefix(".gemma-");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        options.permissions(fs::Permissions::from_mode(0o666));
    }
    options.tempfile_in(folder).map_err(plain)
}

fn plain(error: io::Error) -> io::Error {
    match error.to_string().split_once(" at path ") {
        Some((reason, _)) => io::Error::new(error.kind(), reason),
        None => error,
    }
}

fn create(
    chosen: &Path,
    replace: bool,
    mut workspace: Workspace,
    active: &Path,
    loaded: bool,
    present: &Shared,
) -> Result<Created, Failure> {
    let broken = |e: io::Error| Failure::Other(e.to_string());
    let revision = |json: String| Revision {
        contents: Ok(Some(json.into())),
        ..Revision::first()
    };
    if let Some(root) = &workspace.project
        && home::portable(&workspace.graph, root)
        && let Some((folder, file)) = home::claimed(chosen).map_err(broken)?
    {
        let root = root.clone();
        workspace.project = None;
        let copied = home::copy(&root, (&folder, &file), |carry| {
            workspace.carry_files(carry)?;
            encode(&workspace)
        });
        let (path, json) = copied.map_err(broken)?;
        present.leave();
        present.settle();
        return Ok(Created {
            path,
            revision: revision(json),
            apart: true,
        });
    }
    let mut path = place(chosen).map_err(broken)?;
    let named = path == active
        || path.is_dir()
        || (chosen.extension()).is_some_and(|ending| ending.eq_ignore_ascii_case("json"));
    if !named {
        let mut name = chosen.as_os_str().to_owned();
        name.push(".json");
        path = place(Path::new(&name)).map_err(broken)?;
    }
    let replace = replace && named;
    let old = match fs::metadata(&path) {
        Ok(data) if data.is_dir() => return Err(Failure::Other("This is a folder.".into())),
        Ok(_) if !loaded && same_file(&path, active) => {
            return Err(Failure::Other(UNLOADED.into()));
        }
        Ok(_) if !replace => return Err(Failure::Exists(path)),
        Ok(_) => Some(rights(&path).map_err(broken)?),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(broken(e)),
    };
    let replace = replace && old.is_some();
    let near = Paths::around(&path);
    let far = |root: &PathBuf| near.as_ref() != Some(root) && root.to_str().is_some();
    workspace.project = workspace.project.filter(far);
    let json = encode(&workspace).map_err(broken)?;
    let write = || {
        let mut file = blank(path.parent().unwrap())?;
        file.as_file_mut().write_all(json.as_bytes())?;
        if let Some(rights) = old {
            file.as_file().set_permissions(rights)?;
        }
        file.as_file().sync_all()?;
        Ok(file)
    };
    let file = write().map_err(broken)?;
    let turn = (path == active).then(|| present.replacing.lock().unwrap());
    if path == active
        && let Ok(Some(text)) = read(&path).map_err(broken)?
        && !back_up_conversion(&path, &text).map_err(broken)?
    {
        return Err(Failure::Exists(path));
    }
    if !replace {
        match fs::File::create_new(&path) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                return Err(Failure::Exists(path));
            }
            result => result.map_err(broken)?,
        };
    }
    if let Err(error) = file.persist(&path) {
        if !replace {
            let _ = fs::remove_file(&path);
        }
        return Err(broken(error.error));
    }
    present.leave();
    drop(turn);
    present.settle();
    Ok(Created {
        path,
        revision: revision(json),
        apart: false,
    })
}

fn back_up_conversion(path: &Path, text: &str) -> io::Result<bool> {
    if !serde_json::from_str::<Workspace>(text).is_ok_and(|w| !w.graph.notes.is_empty()) {
        return Ok(true);
    }
    let copy = old_copy(path, text)?;
    if !copy.exists() {
        let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap()).map_err(plain)?;
        file.as_file_mut().write_all(text.as_bytes())?;
        file.as_file().set_permissions(rights(path)?)?;
        file.as_file().sync_all()?;
        file.persist_noclobber(copy)?;
    }
    Ok(matches!(read(path)?, Ok(Some(current)) if current.as_ref() == text))
}

fn old_copy(path: &Path, text: &str) -> io::Result<PathBuf> {
    for n in 1.. {
        let copy = path.with_extension(match n {
            1 => "globals.json".to_owned(),
            n => format!("globals-{n}.json"),
        });
        match fs::read(&copy) {
            Ok(other) if other != text.as_bytes() => {}
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => return Ok(copy),
        }
    }
    unreachable!()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::sources::Paths;
    use serde_json::json;
    use std::sync::Barrier;

    #[test]
    fn opening_centers_the_cards_at_saved_zoom_even_with_a_distant_legacy_pan() {
        let mut layout: Layout = serde_json::from_value(json!({
            "positions":{
                "a":[2200000000.25, -1100000000.5],
                "b":[2200000330.25, -1099999978.5],
                "c":[2200000814.25, -1099999692.5]
            },
            "camera":{"pan":[-300000, 500000], "zoom":0.75}
        }))
        .unwrap();
        layout.validate().unwrap();
        let mut viewport = Viewport::default();
        let mut camera = Camera::default();
        viewport.restore(&mut layout, &mut camera, &HashMap::new());
        let [a, b, c] = ["a", "b", "c"].map(|id| {
            let [x, y] = layout.positions[id];
            assert!(x.abs() < 500. && y.abs() < 500.);
            pos(x as f32, y as f32)
        });
        assert_eq!(b - a, pos(330., 22.));
        assert_eq!(c - a, pos(814., 308.));
        let cards =
            [(a, 200., 100.), (b, 240., 160.), (c, 360., 200.)].map(|(at, width, height)| {
                Bounds::new(at, gpui::size(gpui::px(width), gpui::px(height)))
            });
        let view = gpui::size(gpui::px(1210.), gpui::px(780.));
        assert!(viewport.update(&mut camera, view, &cards));
        assert_eq!(camera.scale(), 0.75);
        let [a, b, c] = cards.map(|card| camera.project(card.center()));
        let error = (a + b + c) / 3. - view.center();
        assert!(error.x.abs().max(error.y.abs()) < gpui::px(0.001));
        assert_eq!(
            serde_json::to_value(&layout).unwrap()["camera"],
            json!({"zoom":0.75})
        );

        camera.pan += pos(55., -85.);
        let focus = camera.unproject(view.center());
        let larger = gpui::size(gpui::px(1600.), gpui::px(900.));
        viewport.update(&mut camera, larger, &cards);
        assert_eq!(camera.project(focus), larger.center());
    }

    #[test]
    fn opening_shows_whole_cards_when_space_allows_and_never_centers_a_void() {
        use gpui::{px, size};
        let view = size(px(1180.), px(760.));
        let card = |x, y| Bounds::new(pos(x, y), size(px(302.), px(200.)));
        let open = |cards: &[Bounds<Pixels>]| {
            let mut camera = Camera::default();
            Viewport::default().update(&mut camera, view, cards);
            assert_eq!(camera.scale(), 1.);
            camera
        };
        for span in [744., 870.] {
            let cards = [
                card(0., 0.),
                card(0., 240.),
                card(372., 120.),
                card(span, 120.),
            ];
            let camera = open(&cards);
            for card in cards {
                assert!(camera.project(card.origin).x >= px(0.));
                assert!(camera.project(card.bottom_right()).x <= view.width);
            }
            assert_eq!(camera.project(pos(0., 220.)).y, view.center().y);
        }
        let far = [card(-3500., -1800.), card(3500., 1800.)];
        let camera = open(&far);
        assert!(
            far.iter()
                .any(|card| camera.project(card.center()) == view.center())
        );
    }

    #[test]
    fn a_view_of_everything_opens_as_one_again() {
        use gpui::{px, size};
        let window = size(px(1180.), px(760.));
        let at = HashMap::from([("a".to_owned(), pos(0., 0.)), ("b".into(), pos(9000., 0.))]);
        let cards = [0., 9000.].map(|x| Bounds::new(pos(x, 0.), size(px(302.), px(200.))));
        let mut camera = Camera {
            log_zoom: Camera::least_zoom(&cards, window),
            ..Camera::default()
        };
        let mut layout = Layout {
            positions: at.iter().map(|(id, &p)| (id.clone(), xy(p))).collect(),
            camera: Some(View {
                pan: [0.; 2],
                zoom: saved_zoom(camera),
            }),
            ..Layout::default()
        };
        assert_eq!(layout.camera.as_ref().unwrap().zoom, 0.25);
        layout.validate().unwrap();

        let mut viewport = Viewport::of(window);
        let before = camera;
        viewport.restore(&mut layout, &mut camera, &at);
        assert!(viewport.has(window) && camera.log_zoom == before.log_zoom);

        let mut camera = Camera::default();
        let mut viewport = Viewport::default();
        viewport.restore(&mut layout, &mut camera, &HashMap::new());
        viewport.update(&mut camera, window, &cards);
        assert_eq!(camera.log_zoom, before.log_zoom);
        for card in cards {
            assert!(camera.project(card.origin).x >= px(0.));
            assert!(camera.project(card.bottom_right()).x <= window.width);
        }
    }

    #[test]
    fn autosave_and_hot_reload_preserve_the_panned_view_across_origin_changes() {
        let mut viewport = Viewport::default();
        let mut camera = Camera::default();
        let view = gpui::size(gpui::px(1200.), gpui::px(800.));
        viewport.update(&mut camera, view, &[]);
        let at = pos(1100000., -2200000.);
        camera.pan = pos(180., 240.) - at;
        let cards = HashMap::from([("a".to_owned(), at), ("b".to_owned(), at + pos(22., -22.))]);
        let mut layout = Layout {
            positions: cards.iter().map(|(id, &p)| (id.clone(), xy(p))).collect(),
            ..Layout::default()
        };
        viewport.save(&mut layout);
        assert_eq!(camera.project(at), pos(180., 240.));
        let saved = layout.positions.clone();
        for p in saved.values().flatten() {
            assert!(p.abs() <= 22. && p % 22. == 0.);
        }
        for _ in 0..3 {
            layout.rebase();
            assert_eq!(layout.positions, saved);
        }
        layout.positions.insert("b".into(), [660., -440.]);
        viewport.restore(&mut layout, &mut camera, &cards);
        let [x, y] = layout.positions["a"];
        let local = pos(x as f32, y as f32);
        viewport.update(&mut camera, view, &[Bounds::new(local, Size::default())]);
        assert_eq!(camera.project(local), pos(180., 240.));
    }

    #[test]
    fn empty_and_single_card_workspaces_have_a_usable_origin() {
        let mut viewport = Viewport::default();
        let mut camera = Camera::default();
        let view = gpui::size(gpui::px(1000.), gpui::px(700.));
        viewport.update(&mut camera, view, &[]);
        assert_eq!(camera.project(Pos::default()), view.center());
        let mut layout: Layout = serde_json::from_value(json!({
            "positions":{"solo":[-2200000,1100000]}
        }))
        .unwrap();
        viewport.restore(&mut layout, &mut camera, &HashMap::new());
        assert_eq!(layout.positions["solo"], [0., 0.]);
        let center = pos(133., 92.);
        viewport.update(&mut camera, view, &[Bounds::new(center, Size::default())]);
        assert_eq!(camera.project(center), view.center());
    }

    #[test]
    fn hand_edits_can_add_and_remove_cards_without_repairing_the_layout() {
        let mut layout: Layout = serde_json::from_value(json!({
            "positions":{"gone":[12,30], "b":[-11,13]},
            "order":["gone","b","b"],
            "expanded":[{"node":"gone","key":"test"}]
        }))
        .unwrap();
        let graph = serde_json::from_value(json!({"nodes":[
            {"id":"a","kind":"number"},{"id":"b","kind":"number"}
        ]}))
        .unwrap();
        layout.complete(&graph);
        assert_eq!(layout.order, ["b", "a"]);
        assert_eq!(layout.positions.len(), 2);
        assert_eq!(layout.positions["b"], [-11., 13.]);
        assert!(layout.positions["a"][0] - layout.positions["b"][0] > 300.);
        assert!(layout.expanded.is_empty());
        layout.camera = Some(View {
            pan: [0., 0.],
            zoom: 0.,
        });
        assert!(layout.validate().is_err());
    }

    #[test]
    fn groups_and_their_panels_find_a_place_around_their_nodes() {
        let graph: Graph = serde_json::from_value(json!({
            "nodes":[{"id":"a","kind":"number"}, {"id":"b","kind":"number"},
                {"id":"c","kind":"number"}],
            "groups":[
                {"id":"outer","name":"Outer","members":["inner","c"]},
                {"id":"inner","name":"Inner","members":["a","b"]},
                {"id":"empty","name":"Empty","members":[]}
            ]
        }))
        .unwrap();
        let mut layout: Layout = serde_json::from_value(json!({
            "positions":{"a":[0,0], "b":[440,220], "c":[0,880], "outer":[-22,44]},
            "order":["b","inner"]
        }))
        .unwrap();
        layout.complete(&graph);
        let mut ids: Vec<_> = layout.order.clone();
        assert_eq!(ids[..2], ["b", "inner"]);
        ids.sort();
        let all = [
            "a",
            "b",
            "c",
            "empty",
            "empty/in",
            "empty/out",
            "inner",
            "inner/in",
            "inner/out",
            "outer",
            "outer/in",
            "outer/out",
        ];
        assert_eq!(ids, all);
        let at = |id: &str| layout.positions[id];
        assert_eq!(at("inner"), [220., 110.]);
        assert_eq!(at("outer"), [-22., 44.], "the place in the file");
        for (group, members) in [("inner", ["a", "b"]), ("outer", ["inner", "c"])] {
            let [left, right] = ["in", "out"].map(|side| at(&format!("{group}/{side}")));
            assert_eq!(left[1], right[1]);
            for member in members {
                assert!(at(member)[0] - left[0] >= 350. && right[0] - at(member)[0] >= 350.);
            }
        }
        let before = layout.positions.clone();
        layout.complete(&graph);
        assert_eq!(layout.positions, before);
    }

    #[test]
    fn saving_after_a_library_reload_uses_portable_names_and_releases_buttons() {
        let (folder, paths) = Paths::fixture();
        let (mut doc, mut catalog) = Catalog::open(paths.read().unwrap()).unwrap();
        let mut workspace = Workspace::starter();
        workspace.graph.simulation_hz = 125;
        workspace.apply(&mut doc, &mut catalog).unwrap();
        let file = folder.path().join("library/color.js");
        fs::write(
            &file,
            fs::read_to_string(&file)
                .unwrap()
                .replace("RGB color source", "RGB source"),
        )
        .unwrap();
        catalog.reload(&mut doc, paths.read().unwrap()).unwrap();
        assert_ne!(doc.graph.nodes[0].kind, "color");
        catalog.ensure(&mut doc, "button").unwrap();
        let button = doc.add("button").unwrap();
        doc.set(&button, [("pressed".into(), json!(true))].into())
            .unwrap();
        let layout = serde_json::from_value(json!({
            "order":["mix-3","color-1","color-2","button-4"],
            "positions":{"button-4":[220,66]},
            "expanded":[{"node":"color-1","key":"details:components:color"}],
            "camera":{"pan":[35,-21],"zoom":0.5}
        }))
        .unwrap();
        let workspace =
            Workspace::capture(&doc.graph, &catalog.entries, &Default::default(), layout);
        let encoded = serde_json::to_value(&workspace).unwrap();
        assert_eq!(encoded["graph"]["simulation_hz"], 125);
        assert_eq!(encoded["graph"]["nodes"][0]["kind"], "color");
        assert!(
            encoded["graph"]["nodes"][3]["config"]
                .get("pressed")
                .is_none()
        );
        assert_eq!(doc.graph.nodes[3].config["pressed"], true);
        let (mut fresh, mut library) = Catalog::open(paths.read().unwrap()).unwrap();
        let reloaded: Workspace = serde_json::from_value(encoded.clone()).unwrap();
        let layout = reloaded.apply(&mut fresh, &mut library).unwrap().layout;
        assert_eq!(fresh.live.simulation_hz(), 125);
        assert_eq!(
            serde_json::to_value(Workspace::capture(
                &fresh.graph,
                &library.entries,
                &Default::default(),
                layout
            ))
            .unwrap(),
            encoded
        );
        assert_eq!(fresh.live.interfaces()[&button].config["pressed"], false);
        library.ensure(&mut fresh, "button").unwrap();
        assert_eq!(fresh.add("button").unwrap(), "button-5");
    }

    #[test]
    fn a_hold_inside_a_conditional_slot_is_never_autosaved_as_pressed() {
        let folder = tempfile::tempdir_in("target").unwrap();
        let paths = Paths {
            root: folder.path().to_owned(),
        };
        fs::create_dir(folder.path().join("library")).unwrap();
        fs::write(folder.path().join("library/hold.js"),r#"
            export default {
              config:{advanced:false,held:false,sticky:false},
              display:({config}) => config.advanced ? [ui.details([ui.column([ui.field(gp.row().children([
                gp.text("Hold").onPress(ui.hold("held")),
                gp.text("Toggle").onPress(ui.flip("sticky")),
              ]))])])] : [],
            }
        "#).unwrap();
        let (mut doc, catalog) = Catalog::open(paths.read().unwrap()).unwrap();
        catalog.ensure(&mut doc, "hold").unwrap();
        let id = doc.add("hold").unwrap();
        doc.set(
            &id,
            serde_json::from_value(json!({"advanced":true,"held":true,"sticky":true})).unwrap(),
        )
        .unwrap();
        let raw = doc
            .live
            .displays(std::slice::from_ref(&id))
            .unwrap()
            .remove(&id)
            .unwrap();
        let displays = [(id, serde_json::from_value(raw).unwrap())].into();
        let saved = Workspace::capture(&doc.graph, &catalog.entries, &displays, Layout::default());
        let config = &saved.graph.nodes[0].config;
        assert!(!config.contains_key("held"));
        assert_eq!(config["sticky"], true);
        assert_eq!(doc.graph.nodes[0].config["held"], true);
    }

    #[test]
    fn the_clock_of_an_older_file_stands_left_of_the_cards_that_it_feeds() {
        let open = |positions: serde_json::Value| {
            let (mut doc, mut catalog) = Catalog::open(Paths::local().read().unwrap()).unwrap();
            let old: Workspace = serde_json::from_value(json!({
                "version":1,
                "graph":{
                    "nodes":[
                        {"id":"far","kind":"@gemma/signals#delay"},
                        {"id":"near","kind":"@gemma/signals#delay"},
                        {"id":"other","kind":"@gemma/signals#boolean"}
                    ],
                    "bindings":{"far":{"value":"Time"},"near":{"value":"Time"}}
                },
                "layout":{"positions":positions}
            }))
            .unwrap();
            let mut layout = old.apply(&mut doc, &mut catalog).unwrap().layout;
            assert_eq!(doc.graph.nodes[3].id, "clock");
            layout.complete(&doc.graph);
            layout.positions
        };
        let cards = open(json!({"far":[704, 88], "near":[22, 220], "other":[0, -66]}));
        assert_eq!(cards["clock"], [-352., 220.]);
        assert_eq!(cards["near"], [22., 220.]);
        let cards = open(json!({}));
        assert_eq!(cards["clock"], [0., 308.]);
    }

    #[test]
    fn a_converted_file_never_replaces_the_only_copy_of_its_old_text() {
        let folder = tempfile::tempdir_in("target").unwrap();
        let path = folder.path().join("workspace.json");
        let text = |name: &str| fs::read_to_string(folder.path().join(name)).unwrap();
        let old = |name: &str| {
            json!({"version":1, "graph":{
                "nodes":[
                    {"id":"n","kind":"number"},
                    {"id":"bar","kind":"@gemma/signals#beat-monitor"}
                ],
                "globals":{name:{"node":"n","port":"value"}},
                "bindings":{"bar":{"modulus":name}}
            }})
            .to_string()
        };
        let save = |text: &str| {
            fs::write(&path, text).unwrap();
            let (tx, rx) = mpsc::channel();
            let (store, revision) = Store::start(path.clone(), move |event| {
                tx.send(event).unwrap();
            });
            store.save(1, &revision, revision.parse().unwrap().unwrap());
            drop(store);
            rx.into_iter().find_map(|event| match event {
                Event::Saved(_, error) => error,
                _ => None,
            })
        };
        let copies = || {
            let files = fs::read_dir(folder.path()).unwrap();
            files.count() - 1
        };
        assert_eq!(save(&old("First")), None);
        assert_eq!(text("workspace.globals.json"), old("First"));
        let saved = text("workspace.json");
        assert!(
            ["globals", "notes", "modulus"]
                .iter()
                .all(|old| !saved.contains(old))
        );
        assert!(saved.contains("@gemma/math#math"));
        assert_eq!(
            save(&json!({"version":1,"graph":{"nodes":[]}}).to_string()),
            None
        );
        assert_eq!(copies(), 1);
        for _ in 0..2 {
            assert_eq!(save(&old("Second")), None);
            assert_eq!(save(&old("First")), None);
        }
        assert_eq!(text("workspace.globals.json"), old("First"));
        assert_eq!(text("workspace.globals-2.json"), old("Second"));
        assert_eq!(copies(), 2);
        fs::remove_file(folder.path().join("workspace.globals.json")).unwrap();
        fs::create_dir(folder.path().join("workspace.globals.json")).unwrap();
        assert!(save(&old("Third")).is_some());
        assert_eq!(text("workspace.json"), old("Third"));
    }

    #[test]
    fn stale_writes_cannot_replace_a_newer_external_save() {
        let folder = tempfile::tempdir_in("target").unwrap();
        let path = folder.path().join("workspace.json");
        let (tx, rx) = mpsc::channel();
        let (store, old) = Store::start(path.clone(), move |event| {
            tx.send(event).unwrap();
        });
        let external = r#"{"version":1,"graph":{"nodes":[]}}"#;
        fs::write(&path, external).unwrap();
        store.save(1, &old, Workspace::starter());
        let Event::Changed(new) = rx.recv_timeout(Duration::from_secs(60)).unwrap() else {
            panic!("missing reload")
        };
        assert!(new.parse().unwrap().unwrap().graph.nodes.is_empty());
        store.save(2, &old, Workspace::starter());
        drop(store);
        assert!(rx.recv().is_err(), "a lost change has no answer");
        assert_eq!(fs::read_to_string(path).unwrap(), external);
    }

    fn with(hz: u32) -> Workspace {
        let mut workspace = Workspace::starter();
        workspace.graph.simulation_hz = hz;
        workspace
    }

    fn hz(path: &Path) -> u32 {
        Workspace::read(path).unwrap().graph.simulation_hz
    }

    struct Shelf {
        folder: tempfile::TempDir,
        path: PathBuf,
        store: Store,
        first: Revision,
        events: mpsc::Receiver<Event>,
    }

    impl Shelf {
        fn new() -> Self {
            let folder = tempfile::tempdir_in("target").unwrap();
            let path = folder.path().join("drive/workspace.json");
            fs::create_dir(path.parent().unwrap()).unwrap();
            let (sender, events) = mpsc::channel();
            let (store, first) = Store::start(path.clone(), move |event| {
                let _ = sender.send(event);
            });
            let shelf = Self {
                folder,
                path,
                store,
                first,
                events,
            };
            shelf.save(1);
            assert_eq!(shelf.answer(), (1, None));
            shelf
        }

        fn save(&self, change: u32) {
            self.store.save(change.into(), &self.first, with(change));
        }

        fn answer(&self) -> (u64, Option<String>) {
            match self.events.recv_timeout(Duration::from_secs(20)).unwrap() {
                Event::Saved(change, error) => (change, error),
                _ => panic!("nobody else has written the file"),
            }
        }

        fn wait(&self, time: Duration) -> Vec<Event> {
            thread::sleep(time);
            self.events.try_iter().collect()
        }
    }

    fn protect(path: &Path, on: bool) {
        let mut rights = fs::metadata(path).unwrap().permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        rights.set_readonly(on);
        fs::set_permissions(path, rights).unwrap();
    }

    #[cfg(unix)]
    fn pipe(path: &Path) {
        let made = std::process::Command::new("mkfifo").arg(path).status();
        assert!(made.unwrap().success());
    }

    #[cfg(unix)]
    #[test]
    fn a_slow_conversion_backup_cannot_overwrite_a_newer_or_abandoned_file() {
        let old = json!({"version":1, "graph":{
            "nodes":[{"id":"n","kind":"number"}],
            "globals":{"Four":{"node":"n","port":"value"}}
        }})
        .to_string();
        for (save_as, switched) in [(false, false), (false, true), (true, false)] {
            let workspace: Workspace = serde_json::from_str(&old).unwrap();
            assert!(!workspace.graph.notes.is_empty());
            let folder = tempfile::tempdir_in("target").unwrap();
            let path = folder.path().canonicalize().unwrap().join("legacy.json");
            let backup = path.with_extension("globals.json");
            fs::write(&path, &old).unwrap();
            pipe(&backup);
            let shared = Shared::default();
            thread::scope(|threads| {
                let writer = threads.spawn(|| {
                    if save_as {
                        let result = create(&path, true, workspace, &path, true, &shared);
                        assert!(matches!(result, Err(Failure::Exists(name)) if name == path));
                    } else {
                        let mut known = Ok(Some(old.as_str().into()));
                        assert!(!save(&path, &mut known, &workspace, &shared).unwrap());
                    }
                });
                let mut gate = fs::OpenOptions::new().write(true).open(&backup).unwrap();
                if switched {
                    shared.leave();
                } else {
                    fs::write(&path, "external edit").unwrap();
                }
                gate.write_all(old.as_bytes()).unwrap();
                drop(gate);
                writer.join().unwrap();
            });
            let expected = if switched {
                old.as_str()
            } else {
                "external edit"
            };
            assert_eq!(fs::read_to_string(&path).unwrap(), expected);
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_save_looks_once_more_before_it_replaces_the_file() {
        type Meanwhile = fn(&Path, &Shared);
        let nothing: Meanwhile = |_, _| ();
        let leave: Meanwhile = |_, shared| shared.leave();
        let lock: Meanwhile = |path, _| protect(path, true);
        let (old, other) = (encode(&with(1)).unwrap(), encode(&with(50)).unwrap());
        for (meanwhile, text, result) in [
            (nothing, &old, Ok(true)),
            (nothing, &other, Ok(false)),
            (leave, &old, Ok(false)),
            (lock, &old, Err("The file is read-only.".to_owned())),
        ] {
            let folder = tempfile::tempdir_in("target").unwrap();
            let path = folder.path().join("beat.json");
            pipe(&path);
            let shared = Shared::default();
            thread::scope(|threads| {
                let save = threads.spawn(|| {
                    let mut known = Ok(Some(old.as_str().into()));
                    save(&path, &mut known, &with(2), &shared).map_err(|e| e.to_string())
                });
                let mut file = fs::OpenOptions::new().write(true).open(&path).unwrap();
                meanwhile(&path, &shared);
                file.write_all(text.as_bytes()).unwrap();
                drop(file);
                assert_eq!(save.join().unwrap(), result);
            });
            let replaced = fs::metadata(&path).unwrap().is_file();
            assert_eq!(replaced, result == Ok(true));
        }
    }

    #[test]
    fn a_save_that_fails_is_tried_again_until_it_works() {
        type Trouble = fn(&Path, bool);
        let read_only: Trouble = protect;
        let drive: Trouble = |path, gone| {
            let drive = path.parent().unwrap();
            let away = drive.with_file_name("away");
            let (from, to) = if gone {
                (drive, &*away)
            } else {
                (&*away, drive)
            };
            fs::rename(from, to).unwrap();
        };
        let mut troubles = vec![(read_only, "read-only"), (drive, "does not exist")];
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let folder: Trouble = |path, on| protect(path.parent().unwrap(), on);
            let hidden: Trouble = |path, on| {
                let mode = if on { 0o200 } else { 0o600 };
                fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
            };
            let probe = tempfile::tempdir_in("target").unwrap();
            protect(probe.path(), true);
            if tempfile::tempfile_in(probe.path()).is_err() {
                troubles.extend([(folder, "denied"), (hidden, "denied")]);
            }
        }
        thread::scope(|threads| {
            for (trouble, reason) in troubles {
                threads.spawn(move || {
                    let shelf = Shelf::new();
                    trouble(&shelf.path, true);
                    shelf.save(2);
                    shelf.save(3);
                    let (change, error) = loop {
                        let answer = shelf.answer();
                        if answer.0 == 3 {
                            break answer;
                        }
                    };
                    let error = error.unwrap();
                    assert_eq!(change, 3);
                    assert!(error.contains(reason), "{error}");
                    let more = shelf.wait(Duration::from_millis(1200));
                    assert!(more.len() <= 2, "{}", more.len());
                    for event in more {
                        let Event::Saved(3, Some(again)) = event else {
                            panic!("{reason}: nobody has changed anything")
                        };
                        assert_eq!(again, error);
                    }
                    trouble(&shelf.path, false);
                    while shelf.answer() != (3, None) {}
                    assert_eq!(hz(&shelf.path), 3);
                    assert!(shelf.wait(Duration::from_millis(300)).is_empty());
                    let drive = fs::read_dir(shelf.path.parent().unwrap()).unwrap();
                    assert_eq!(drive.count(), 1, "a temporary file stays behind");
                });
            }
        });
    }

    #[test]
    fn a_failed_save_never_comes_back_over_a_file_that_has_changed_or_gone() {
        let theirs = encode(&with(50)).unwrap();
        thread::scope(|threads| {
            for removed in [true, false] {
                let theirs = &theirs;
                threads.spawn(move || {
                    let shelf = Shelf::new();
                    protect(&shelf.path, true);
                    shelf.save(2);
                    assert!(shelf.answer().1.is_some());
                    let other = shelf.folder.path().join("other");
                    if removed {
                        fs::rename(&shelf.path, other).unwrap();
                    } else {
                        fs::write(&other, theirs).unwrap();
                        fs::rename(other, &shelf.path).unwrap();
                    }
                    let events = shelf.wait(Duration::from_millis(2500));
                    let saved = |e: &&Event| matches!(e, Event::Saved(_, None));
                    assert_eq!(events.iter().filter(saved).count(), 0);
                    assert!(events.iter().any(|e| matches!(e, Event::Changed(_))));
                    let Shelf {
                        folder: _folder,
                        path,
                        store,
                        ..
                    } = shelf;
                    drop(store);
                    assert_eq!(fs::read_to_string(&path).ok().is_none(), removed);
                    if !removed {
                        assert_eq!(hz(&path), 50);
                    }
                });
            }
        });
    }

    #[test]
    fn the_last_change_gets_one_more_try_at_the_end_unless_the_file_was_left() {
        for left in [false, true] {
            let shelf = Shelf::new();
            protect(&shelf.path, true);
            shelf.save(2);
            assert!(shelf.answer().1.is_some());
            if left {
                shelf.store.leave();
            }
            protect(&shelf.path, false);
            let start = Instant::now();
            drop(shelf.store);
            assert!(start.elapsed() < PATIENCE);
            assert_eq!(hz(&shelf.path), if left { 1 } else { 2 });
        }
        let shelf = Shelf::new();
        protect(&shelf.path, true);
        shelf.save(2);
        let start = Instant::now();
        drop(shelf.store);
        assert!(start.elapsed() < PATIENCE);
        assert_eq!(hz(&shelf.path), 1);
        protect(&shelf.path, false);
    }

    #[cfg(unix)]
    #[test]
    fn a_disk_that_hangs_does_not_keep_gemma_from_ending() {
        let shelf = Shelf::new();
        let new = shelf.folder.path().join("pipe");
        pipe(&new);
        fs::rename(&new, &shelf.path).unwrap();
        shelf.save(2);
        assert!(shelf.wait(Duration::from_millis(400)).is_empty());
        let start = Instant::now();
        drop(shelf.store);
        assert!(start.elapsed() < 2 * PATIENCE);
        fs::write(&shelf.path, "").unwrap();
    }

    #[test]
    fn a_file_that_comes_back_during_save_as_is_not_replaced() {
        for loaded in [false, true] {
            let folder = tempfile::tempdir_in("target").unwrap();
            let root = folder.path().canonicalize().unwrap();
            let path = root.join("beat.json");
            let shared = Shared::default();
            let turn = shared.replacing.lock().unwrap();
            thread::scope(|threads| {
                let writer =
                    threads.spawn(|| create(&path, true, with(2), &path, loaded, &shared).err());
                while fs::read_dir(&root).unwrap().count() == 0 {
                    thread::yield_now();
                }
                fs::write(&path, "back").unwrap();
                drop(turn);
                assert_eq!(writer.join().unwrap(), Some(Failure::Exists(path.clone())));
            });
            assert_eq!(fs::read_to_string(&path).unwrap(), "back");
        }
    }

    #[test]
    fn an_older_save_never_ends_up_on_top_of_save_as_to_the_same_file() {
        let folder = tempfile::tempdir_in("target").unwrap();
        let path = folder.path().canonicalize().unwrap().join("beat.json");
        let first = encode(&with(1)).unwrap();
        for round in 0..200 {
            let new = if round % 2 == 0 { 3 } else { 1 };
            fs::write(&path, &first).unwrap();
            let shared = Shared::default();
            let start = Barrier::new(2);
            thread::scope(|threads| {
                threads.spawn(|| {
                    let mut known = Ok(Some(first.as_str().into()));
                    start.wait();
                    save(&path, &mut known, &with(2), &shared).unwrap();
                });
                start.wait();
                thread::sleep(Duration::from_micros(round % 40 * 10));
                assert!(create(&path, true, with(new), &path, true, &shared).is_ok());
            });
            assert_eq!(hz(&path), new, "round {round}");
        }
    }
}
