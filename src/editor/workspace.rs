use super::{
    Camera, Drag, Editor, GRID, LEAST_ZOOM, Pos, Socket,
    catalog::{Catalog, Library, NodeKind},
    controls::{Input, Target},
    disk::{Seen, blank, pace, rights, same_file},
    display::{Display, Widget},
    document::{Batch, Document, Loose},
    files::Failure,
    panel::Panel,
    pos,
    projects::home,
    sources::{Code, Paths},
    surface::Press,
};
use gemma::{Endpoint, Graph, Node, NodeGroup, Values, project, words::misread};
use gemma_shared::{Real as _, system};
use gpui::{Bounds, Context, Pixels, Size};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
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

pub(super) const EMPTY: &str = r#"{"graph":{"nodes":[]}}"#;
pub(super) const MISSING: &str = "The file does not exist.";
pub const NO_PROJECT: &str = "This is not a project.";
pub(super) const UNLOADED: &str =
    "This file did not load, so Gemma does not write over it. Save under another name.";

const LOOK: Duration = pace(Duration::from_millis(125));
const LATEST: Duration = pace(Duration::from_secs(1));
const RETRY: [Duration; 2] = [
    pace(Duration::from_millis(500)),
    pace(Duration::from_secs(8)),
];
const PATIENCE: Duration = Duration::from_secs(5);

#[derive(Default)]
pub(super) struct Look {
    seen: Option<View>,
    moves: bool,
    pub(super) early: bool,
    due: Option<Instant>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Workspace {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<PathBuf>,
    pub graph: Graph,
    #[serde(default)]
    pub layout: Layout,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub brought: Vec<Batch>,
    #[serde(skip)]
    files: BTreeMap<(usize, String), bool>,
    #[serde(skip)]
    pub code: Code,
}

pub(super) enum Picked {
    File,
    Folder,
    Target,
}

pub(super) struct Pick {
    pub node: usize,
    pub key: String,
    pub title: String,
    pub kind: Picked,
    pub fed: bool,
}

pub(super) struct Applied {
    pub layout: Layout,
    pub graph_changed: bool,
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Layout {
    positions: BTreeMap<String, [f64; 2]>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    placed: BTreeMap<String, [f64; 2]>,
    order: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    closed: Vec<super::Socket>,
    #[serde(skip_serializing_if = "Option::is_none")]
    camera: Option<View>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub film: Option<f64>,
    #[serde(skip_serializing_if = "Panel::is_empty")]
    pub panel: Panel,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct View {
    zoom: f32,
    center: Option<[f64; 2]>,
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
    goal: Option<View>,
    framed: Option<Camera>,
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

    pub(super) fn seen(&self, camera: Camera) -> Option<View> {
        let Some(size) = self.size else {
            return self.goal.clone();
        };
        (camera.log_zoom >= LEAST_ZOOM).then(|| View {
            zoom: camera.scale(),
            center: Some(xy(camera.unproject(size.center())).map(f64::round)),
        })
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
        if anchored {
            camera.pan += moved * camera.scale();
        } else {
            self.goal.clone_from(&layout.camera);
            self.size = None;
            self.framed = None;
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
            Some(old) => {
                let way = view.center() - old.center();
                camera.pan += way;
                self.framed.iter_mut().for_each(|framed| framed.pan += way);
            }
            None => {
                let goal = self.goal.take();
                let goal = goal.and_then(|goal| Some((goal.zoom, goal.center?)));
                self.framed = goal
                    .is_none()
                    .then(|| Camera::over(cards, view, 1.))
                    .flatten();
                *camera = self.framed.unwrap_or_else(|| {
                    let (zoom, [x, y]) = goal.unwrap_or((1., [0., 0.]));
                    let mut camera = Camera {
                        pan: view.center() - pos(x as f32, y as f32) * zoom,
                        log_zoom: zoom.log2(),
                    };
                    camera.keep_visible(cards, view);
                    camera
                });
            }
        }
        true
    }

    pub(super) fn settle(
        &mut self,
        camera: &mut Camera,
        cards: impl FnOnce() -> Vec<Bounds<Pixels>>,
    ) -> bool {
        let framed = self.framed.take().is_some_and(|framed| framed == *camera);
        let next = (self.size.filter(|_| framed)).and_then(|view| Camera::over(&cards(), view, 1.));
        next.is_some_and(|next| std::mem::replace(camera, next) != next)
    }
}

pub(super) fn visit_presses(widgets: &[Widget], visit: &mut dyn FnMut(&Press)) {
    for widget in widgets {
        match widget {
            Widget::Surface(s) => s.root.visit(&mut |element| {
                element.press.iter().for_each(&mut *visit);
            }),
            Widget::Ports { widget, .. } => visit_presses(std::slice::from_ref(widget), visit),
            Widget::Row { children, .. } | Widget::Column { children, .. } => {
                visit_presses(children, visit)
            }
            _ => (),
        }
    }
}

fn clear_presses(widgets: &[Widget], config: &mut gemma::Settings) {
    visit_presses(widgets, &mut |press| {
        if let Press::Hold { binding } = press
            && config.contains_key(binding)
        {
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

pub(super) fn left_behind<'a>(
    node: &Node,
    displays: impl Iterator<Item = &'a Display>,
    (from, to): (&Path, &Path),
) -> Values {
    let files = displays.flat_map(|display| named_files(node, display));
    let left = files.filter_map(|(key, _)| {
        let path = node
            .config
            .get(&key)?
            .as_str()
            .filter(|path| !path.is_empty())?;
        let old = from.join(path);
        let left = Path::new(path).is_relative() && !to.join(path).exists();
        let old = old.real().ok().filter(|_| left)?;
        Some((key, old.to_str()?.into()))
    });
    left.collect()
}

pub(super) fn make_portable(node: &mut Node, definition: &NodeKind, display: Option<&Display>) {
    node.kind.clone_from(&definition.stem);
    clear_presses(&definition.display.widgets, &mut node.config);
    if let Some(display) = display {
        clear_presses(&display.widgets, &mut node.config);
    }
}

pub(super) fn find_kinds(
    graph: &mut Graph,
    doc: &mut Document,
    catalog: &mut Catalog,
) -> Result<usize, String> {
    catalog.fill(doc, graph);
    catalog.stand_in(doc, graph)?;
    let kinds = catalog
        .entries
        .iter()
        .map(|(id, entry)| (entry.stem.as_str(), id))
        .collect::<BTreeMap<_, _>>();
    let mut next_id = 1;
    for node in &mut graph.nodes {
        let key = kinds[&*node.kind];
        clear_presses(&catalog.entries[key].display.widgets, &mut node.config);
        node.kind.clone_from(key);
    }
    let nodes = graph.nodes.iter().map(|node| &node.id);
    let groups = graph.groups.iter().map(|group| &group.id);
    let channels = graph.channels.iter().map(|channel| &channel.id);
    for id in nodes.chain(groups).chain(channels) {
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

    pub fn is_empty(&self) -> bool {
        self.graph.nodes.is_empty() && self.graph.groups.is_empty()
    }

    #[cfg(test)]
    pub fn bare() -> Self {
        let text = Self::fresh().replace("@gemma/graphics#", "");
        Self::parse(text.as_bytes()).unwrap()
    }

    pub fn read(path: &Path) -> Result<Self, String> {
        let broken = |e: io::Error| match e.kind() {
            io::ErrorKind::NotFound => MISSING.to_owned(),
            _ => e.to_string(),
        };
        if !fs::metadata(path).map_err(broken)?.is_file() {
            return Err("This is not a file.".into());
        }
        Self::parse(&fs::read(path).map_err(broken)?)
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let workspace: Self = serde_json::from_slice(bytes).map_err(|e| unread(bytes, &e))?;
        workspace.check()?;
        Ok(workspace)
    }

    pub fn text(&self) -> Result<String, String> {
        encode(self).map_err(|e| e.to_string())
    }

    pub fn check(&self) -> Result<(), String> {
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
            project: None,
            graph,
            layout,
            brought: vec![],
            files,
            code: Code::new(),
        }
    }

    pub fn picks(
        graph: &Graph,
        library: &Library,
        displays: &BTreeMap<String, Arc<Display>>,
        title: impl Fn(&Node) -> String,
    ) -> Vec<Pick> {
        let mut picks = BTreeMap::new();
        for (index, node) in graph.nodes.iter().enumerate() {
            let own = displays.get(&node.id);
            let own = own.unwrap_or(&library[&node.kind].display);
            visit_presses(&own.widgets, &mut |press| {
                let (key, kind) = match press {
                    Press::File { binding, .. } => (binding, Picked::File),
                    Press::Folder { binding } => (binding, Picked::Folder),
                    Press::Target { binding, .. } => (binding, Picked::Target),
                    _ => return,
                };
                let mut wires = graph.connections.iter();
                let pick = Pick {
                    node: index,
                    key: key.clone(),
                    title: title(node),
                    kind,
                    fed: wires.any(|wire| wire.to.node == node.id && wire.to.port == *key),
                };
                picks.insert((index, key.clone()), pick);
            });
        }
        picks.into_values().collect()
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
            let node = &mut self.graph.nodes[*node];
            if let Some(Value::String(path)) = node.config.get_mut(key) {
                *path = carry(path, *wanted)?;
            }
        }
        Ok(())
    }

    pub fn each_file(&mut self, catalog: &Catalog, mut name: impl FnMut(&str, bool) -> String) {
        for node in &mut self.graph.nodes {
            for (key, wanted) in named_files(node, &catalog.entries[&node.kind].display) {
                if let Some(Value::String(path)) = node.config.get_mut(&key)
                    && Path::new(path).is_absolute()
                {
                    *path = name(path, wanted);
                }
            }
        }
    }

    pub fn resolve(&mut self, doc: &mut Document, catalog: &mut Catalog) -> Result<usize, String> {
        self.check()?;
        find_kinds(&mut self.graph, doc, catalog)
    }

    pub fn apply(mut self, doc: &mut Document, catalog: &mut Catalog) -> Result<Applied, String> {
        let next_id = self.resolve(doc, catalog)?;
        let graph_changed = self.graph != doc.graph;
        if graph_changed {
            for node in &self.graph.nodes {
                catalog.ensure(doc, &node.kind)?;
            }
            doc.admit(self.graph)?;
            doc.next_id = next_id;
            doc.recall(self.brought);
            doc.loose = Loose::default();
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
            closed: closed.to_vec(),
            camera: viewport.seen(camera),
            film: None,
            panel: Panel::default(),
        };
        viewport.save(&mut layout);
        layout
    }

    fn validate(&self) -> Result<(), String> {
        if self
            .positions
            .values()
            .chain(self.placed.values())
            .chain(self.camera.iter().filter_map(|view| view.center.as_ref()))
            .flatten()
            .any(|v| !(*v as f32).is_finite())
        {
            return Err("Positions must be finite".into());
        }
        if let Some(camera) = &self.camera
            && !(0.25..=4.).contains(&camera.zoom)
        {
            return Err("Camera needs a zoom between 0.25 and 4".into());
        }
        self.panel.validate()
    }

    fn grid_origin(&self) -> [f64; 2] {
        let step = f64::from(GRID);
        centroid(self.positions.values().copied()).map(|v| (v / step + 0.5).floor() * step)
    }

    fn rebase(&mut self) -> [f64; 2] {
        let [x, y] = self.grid_origin();
        let center = self.camera.as_mut().and_then(|view| view.center.as_mut());
        let places = self.positions.values_mut().chain(self.placed.values_mut());
        for p in places.chain(center) {
            p[0] -= x;
            p[1] -= y;
        }
        [x, y]
    }

    pub fn places(&self) -> [HashMap<String, Pos>; 2] {
        [&self.positions, &self.placed].map(|places| {
            let places = places.iter();
            let places = places.map(|(id, [x, y])| (id.clone(), pos(*x as f32, *y as f32)));
            places.collect()
        })
    }

    #[cfg(test)]
    pub fn stack(&self) -> &[String] {
        &self.order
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
        self.closed
            .retain(|socket| !ids.contains(&socket.endpoint.node));
        self.panel.keep(|id| !ids.iter().any(|gone| gone == id));
    }

    pub fn rename(&mut self, ids: &HashMap<String, String>) {
        let new = |id: &String| ids.get(id).cloned();
        for places in [&mut self.positions, &mut self.placed] {
            let old = std::mem::take(places).into_iter();
            *places = old.filter_map(|(id, at)| Some((new(&id)?, at))).collect();
        }
        self.order = self.order.iter().filter_map(new).collect();
        self.closed.retain_mut(|socket| {
            let id = new(&socket.endpoint.node);
            id.map(|id| socket.endpoint.node = id).is_some()
        });
        self.panel = Panel::default();
    }

    pub fn complete(&mut self, graph: &Graph) {
        let nodes = graph.nodes.iter().map(|node| node.id.clone());
        let groups = graph.groups.iter();
        let groups = groups.flat_map(|group| [group.id.clone(), group.inlet(), group.outlet()]);
        let ids: Vec<_> = nodes.chain(groups).collect();
        let mut remaining: HashSet<_> = ids.iter().map(String::as_str).collect();
        self.closed
            .retain(|socket| remaining.contains(socket.endpoint.node.as_str()));
        self.panel.keep(|id| remaining.contains(id));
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
            let at = self.positions[&group.id];
            self.placed.entry(group.id.clone()).or_insert(at);
        }
    }
}

impl Editor {
    pub(super) fn follow_look(&mut self, opened: bool, cx: &mut Context<Self>) {
        let goal = self.destination();
        let (camera, viewport) = self.levels.outermost(goal, &mut self.viewport);
        let seen = viewport.seen(camera);
        if seen == self.look.seen {
            return;
        }
        self.look.seen = seen;
        self.look.moves = !opened && self.worker.can_save();
        if self.look.moves {
            self.save_soon(cx);
        }
    }

    pub(super) fn save_workspace(&mut self, cx: &mut Context<Self>) {
        self.worker.toiled();
        self.save_as_it_is(cx);
    }

    pub(super) fn save_as_it_is(&mut self, cx: &mut Context<Self>) {
        self.look.due.get_or_insert_with(|| Instant::now() + LATEST);
        self.save_soon(cx);
    }

    fn save_soon(&mut self, cx: &mut Context<Self>) {
        if self.worker.starting() {
            self.look.early = true;
            return;
        }
        self.worker.changed();
        if self.saving.is_none() {
            self.saving = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(LOOK).await;
                    let moves = this.update(cx, |this, _| {
                        let late = this.look.due.is_some_and(|due| due <= Instant::now());
                        let moves = std::mem::take(&mut this.look.moves) && !late;
                        if !moves {
                            this.store_workspace();
                        }
                        moves
                    });
                    if !moves.unwrap_or_default() {
                        break;
                    }
                }
            }));
        }
    }

    pub(super) fn store_workspace(&mut self) {
        self.look.due = None;
        if self.saving.take().is_none() || !self.worker.can_save() {
            return;
        }
        let goal = self.destination();
        let (camera, viewport) = self.levels.outermost(goal, &mut self.viewport);
        let mut layout = Layout::new(
            &self.positions,
            &self.placed,
            &self.order,
            &self.controls.closed,
            camera,
            viewport,
        );
        layout.film = self.lasting;
        layout.panel.clone_from(&self.panel);
        self.worker.save_workspace(layout);
    }

    pub(super) fn layout_of(&self, graph: &Graph) -> Layout {
        let mut layout = Layout::new(
            &self.positions,
            &self.placed,
            &self.order,
            &self.controls.closed,
            Camera::default(),
            &mut Viewport::default(),
        );
        layout.complete(graph);
        layout.rebase();
        layout
    }

    pub(super) fn add_layout(&mut self, layout: Layout) {
        let [positions, placed] = layout.places();
        self.positions.extend(positions);
        self.placed.extend(placed);
        self.order.extend(layout.order);
        self.controls.closed.extend(layout.closed);
    }

    pub(super) fn meet_view(&mut self, layout: &mut Layout) -> bool {
        let graph = &self.worker.snapshot.graph;
        layout.complete(graph);
        let mut mine = self.layout_of(graph);
        mine.film = self.lasting;
        mine.panel.clone_from(&self.panel);
        let mut theirs = layout.clone();
        theirs.camera = None;
        theirs.rebase();
        if mine != theirs {
            return false;
        }
        let origin = self.positions.iter().find_map(|(id, at)| {
            let [x, y] = layout.positions.get(id)?;
            Some([x - f64::from(at.x), y - f64::from(at.y)])
        });
        let (_, viewport) = self.levels.outermost(self.camera, &mut self.viewport);
        viewport.file_origin = origin.unwrap_or_default();
        true
    }

    fn drop_work(&mut self) {
        self.drag = None;
        self.wire_source = None;
        self.laid = None;
        self.selected.clear();
        self.selected_wire = None;
        self.inspector = None;
        self.drop_remark();
        self.popup = None;
        self.controls = Default::default();
    }

    fn keep_work(&mut self, moved: Pos) {
        let known = &self.worker.snapshot.interfaces;
        let gone = |target: &Target| !known.contains_key(&target.node);
        let lost = match &mut self.drag {
            Some(Drag::Control(drag)) => gone(drag.gesture.target()),
            Some(Drag::Jack { socket, .. }) => !socket.stands(&self.worker.snapshot),
            Some(Drag::Move(carry)) => {
                carry.shift(moved);
                !carry.cards().all(|id| known.contains_key(id))
            }
            Some(Drag::Marquee { anchor: at, .. } | Drag::Create { initial: at, .. }) => {
                *at -= moved;
                false
            }
            _ => false,
        };
        if lost {
            self.drag = None;
        }
        self.controls.keep(|target| !gone(target));
        if let Some(laid) = &mut self.laid {
            *laid -= moved;
        }
        let entry = self.controls.entry.as_ref().map(|entry| &entry.target);
        let named = |target: &Target| {
            let [input, output] = [true, false].map(|input| Socket {
                endpoint: Endpoint {
                    node: target.node.clone(),
                    port: target.key.clone(),
                },
                input,
            });
            let snapshot = &self.worker.snapshot;
            target.key.is_empty() || input.stands(snapshot) || output.stands(snapshot)
        };
        if entry.is_some_and(|entry| {
            gone(entry.target()) || matches!(entry, Input::Name(target) if !named(target))
        }) {
            self.controls.entry = None;
        }
        self.inspector.take_if(|id| !known.contains_key(id));
        self.keep_popup();
    }

    pub(super) fn restore_layout(&mut self, mut layout: Layout, kept: bool) {
        self.saving = None;
        self.look.due = None;
        self.cables = Default::default();
        self.hovered_wire = None;
        self.hovered_port = None;
        if !kept {
            self.drop_work();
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
        if kept {
            self.keep_work(moved);
        }
        [*self.positions, self.placed] = layout.places();
        self.crowded = true;
        *self.order = layout.order;
        self.controls.closed = layout.closed;
        self.lasting = layout.film;
        self.panel = layout.panel;
    }
}

type Contents = Result<Option<Arc<str>>, String>;

fn read(path: &Path) -> io::Result<Contents> {
    Ok(match fs::read_to_string(path) {
        Ok(s) => Ok(Some(s.into())),
        Err(e) if e.kind() == io::ErrorKind::InvalidData => Err(NO_PROJECT.into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => match path.parent() {
            Some(folder) if !folder.is_dir() => return Err(no_folder(folder)),
            _ => Ok(None),
        },
        Err(e) => return Err(e),
    })
}

pub(super) fn with_graph(text: &[u8]) -> serde_json::Result<bool> {
    let json: Value = serde_json::from_slice(text)?;
    Ok(json.get("graph").is_some())
}

fn unread(text: &[u8], error: &serde_json::Error) -> String {
    match with_graph(text) {
        Ok(true) => format!("It does not fit this version of Gemma: {}.", misread(error)),
        Err(error) if text.trim_ascii().starts_with(b"{") => {
            format!("The file is damaged: {}.", misread(&error))
        }
        Err(_) if text.trim_ascii().is_empty() => "The file is empty.".into(),
        _ => NO_PROJECT.into(),
    }
}

fn no_folder(folder: &Path) -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, project::no_folder(folder))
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

    pub fn removed(&self) -> bool {
        self.serial > 0 && matches!(self.contents, Ok(None))
    }

    pub fn parse(&self) -> Result<Option<Workspace>, String> {
        match self.contents.as_ref().map_err(Clone::clone)? {
            Some(text) => Workspace::parse(text.as_bytes()).map(Some),
            None if self.removed() => Err("The file was removed.".into()),
            None => Ok(None),
        }
    }

    pub fn text(&self) -> Option<Arc<str>> {
        self.contents.as_ref().ok()?.clone()
    }

    pub fn loads(&self) -> bool {
        self.parse().is_ok_and(|workspace| workspace.is_some())
    }
}

#[derive(Clone)]
pub(super) struct Created {
    pub path: PathBuf,
    pub revision: Revision,
    pub moves: Option<(PathBuf, PathBuf)>,
    pub copied: bool,
}

pub(super) enum Event {
    Created(Result<Created, Failure>),
    Installed(Result<bool, String>),
    Changed(Revision),
    Saved(u64, Result<Option<Arc<str>>, String>),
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
        self.follow(notify, move |present| {
            create(&path, replace, workspace, &active, loaded, present)
        })
    }

    pub fn rename(
        &self,
        from: PathBuf,
        name: String,
        notify: impl Fn(Event) + Send + 'static,
    ) -> Self {
        self.follow(notify, move |present| rename(&from, &name, present))
    }

    fn follow(
        &self,
        notify: impl Fn(Event) + Send + 'static,
        make: impl FnOnce(&Shared) -> Result<Created, Failure> + Send + 'static,
    ) -> Self {
        let present = self.shared.clone();
        Self::spawn(move |inbox, shared| {
            let created = make(&present);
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
}

impl Store {
    fn end(&self, patience: Duration) {
        let _ = self.stop.send(());
        let _ = self.ended.recv_timeout(patience);
    }
}

impl Drop for Store {
    fn drop(&mut self) {
        self.end(PATIENCE);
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
            inbox.recv_timeout(LOOK),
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
                let result = match trouble {
                    Some(error) => Err(error),
                    None => save(path, &mut disk.contents, &pending.workspace, shared),
                };
                previous = disk.contents.clone();
                let keep = |pending| {
                    shared.pending.lock().unwrap().get_or_insert(pending);
                };
                match result {
                    Ok(true) => notify(Event::Saved(change, disk.contents.clone())),
                    Ok(false) => {
                        seen.forget();
                        keep(pending);
                    }
                    Err(error) => {
                        pending.due = Instant::now() + pending.pause;
                        pending.pause = RETRY[1].min(pending.pause * 2);
                        keep(pending);
                        notify(Event::Saved(change, Err(error.to_string())));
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
    let mut file = blank(path.parent().unwrap())?;
    file.as_file_mut().write_all(json.as_bytes())?;
    file.as_file().sync_all()?;
    let _turn = shared.replacing.lock().unwrap();
    if read(path)? != *known || shared.is_left() {
        return Ok(false);
    }
    if new {
        file.persist_noclobber(path)?;
    } else {
        file.as_file().set_permissions(rights(path)?)?;
        if shared.is_left() {
            return Ok(false);
        }
        system::persist(file, path)?;
    }
    *known = Ok(Some(json.into()));
    Ok(true)
}

pub(super) fn place(path: &Path) -> io::Result<PathBuf> {
    if let Ok(path) = path.real() {
        return Ok(path);
    }
    let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(io::Error::other("Choose a name for the file."));
    };
    match folder.real() {
        Ok(folder) => Ok(folder.join(name)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Err(no_folder(folder)),
        Err(e) => Err(e),
    }
}

fn folder(path: &Path) -> Option<PathBuf> {
    path.parent().map(Path::to_owned)
}

fn rename(from: &Path, name: &str, present: &Shared) -> Result<Created, Failure> {
    let turn = present.replacing.lock().unwrap();
    let path = home::rename(from, name).map_err(|refusal| Failure::Other(refusal.text()))?;
    present.leave();
    drop(turn);
    let contents = read(&path).map_err(|e| Failure::Other(e.to_string()))?;
    let folders = folder(from).zip(folder(&path));
    Ok(Created {
        moves: folders.filter(|_| path.ends_with("workspace.json")),
        copied: false,
        path,
        revision: Revision {
            contents,
            ..Revision::first()
        },
    })
}

fn create(
    chosen: &Path,
    replace: bool,
    mut workspace: Workspace,
    active: &Path,
    loaded: bool,
    present: &Shared,
) -> Result<Created, Failure> {
    let broken = |e: io::Error| match e.kind() {
        io::ErrorKind::PermissionDenied => {
            Failure::Other("You may not write in this folder.".into())
        }
        _ => Failure::Other(e.to_string()),
    };
    let revision = |json: String| Revision {
        contents: Ok(Some(json.into())),
        ..Revision::first()
    };
    if let Some(root) = &workspace.project
        && home::portable(root)
        && let Some((place, file)) = home::claimed(chosen).map_err(broken)?
    {
        let root = root.clone();
        workspace.project = None;
        let code = std::mem::take(&mut workspace.code);
        let copied = home::copy(&root, (&place, &file), &code, |carry| {
            workspace.carry_files(carry)?;
            encode(&workspace)
        });
        let (path, json) = copied.map_err(broken)?;
        let moves = Some(root).zip(folder(&path));
        present.leave();
        present.settle();
        home::sweep(active);
        return Ok(Created {
            moves,
            copied: true,
            path,
            revision: revision(json),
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
    if !replace {
        match fs::File::create_new(&path) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                return Err(Failure::Exists(path));
            }
            result => result.map_err(broken)?,
        };
    }
    if let Err(error) = system::persist(file, &path) {
        if !replace {
            let _ = fs::remove_file(&path);
        }
        return Err(broken(error.error));
    }
    present.leave();
    drop(turn);
    present.settle();
    if path != active {
        home::sweep(active);
    }
    Ok(Created {
        path,
        revision: revision(json),
        moves: None,
        copied: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::{disk::rounds::Rounds, sources::Paths};
    use crate::{
        patience::{arrives, until},
        shown::look,
    };
    use serde_json::json;
    use std::sync::Barrier;

    #[test]
    fn opening_shows_what_one_saw_last() {
        let window = |x, y| gpui::size(gpui::px(x), gpui::px(y));
        let far = pos(1100000., -2200000.);
        let at = HashMap::from([("a".to_owned(), far), ("b".into(), far + pos(330., 22.))]);
        let mut camera = Camera {
            pan: pos(200., 100.) - far * 0.75,
            log_zoom: 0.75_f32.log2(),
        };
        let mut viewport = Viewport::of(window(1210., 780.));
        let mut layout = Layout {
            positions: at.iter().map(|(id, &p)| (id.clone(), xy(p))).collect(),
            camera: viewport.seen(camera),
            ..Layout::default()
        };
        let before = camera.project(at["b"]) - viewport.size().unwrap().center();
        viewport.save(&mut layout);
        layout.validate().unwrap();

        let view = window(1600., 900.);
        let mut viewport = Viewport::default();
        viewport.restore(&mut layout, &mut camera, &HashMap::new());
        assert_eq!(viewport.seen(camera), layout.camera);
        let [places, _] = layout.places();
        let card = Bounds::new(places["b"], window(200., 100.));
        assert!(viewport.update(&mut camera, view, &[card]));
        let off = camera.project(places["b"]) - view.center() - before;
        assert!(off.magnitude() < 1.);
        assert_eq!(viewport.seen(camera), layout.camera);
    }

    #[test]
    fn opening_without_a_view_shows_every_card() {
        use gpui::{px, size};
        let window = size(px(1180.), px(760.));
        let mut layout = Layout::default();
        for span in [400., 1400., 9000.] {
            let cards = [0., span].map(|x| Bounds::new(pos(x, 0.), size(px(302.), px(200.))));
            let mut camera = Camera::default();
            let mut viewport = Viewport::default();
            viewport.restore(&mut layout, &mut camera, &HashMap::new());
            viewport.update(&mut camera, window, &cards);
            assert_eq!(camera.scale() == 1., span == 400.);
            for card in cards {
                assert!(camera.project(card.origin).x >= px(0.));
                assert!(camera.project(card.bottom_right()).x <= window.width);
            }
            let mut late = camera;
            let grown =
                cards.map(|card| Bounds::new(card.origin, card.size + size(px(99.), px(99.))));
            assert!(viewport.settle(&mut late, || grown.to_vec()));
            assert!(!viewport.settle(&mut late, || cards.to_vec()));
            layout.camera = viewport.seen(camera);
            assert_eq!(layout.camera.is_none(), span == 9000.);
            layout.camera = None;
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
        assert_eq!(
            camera.project(center),
            crate::editor::view::clear_area(view).center()
        );
    }

    #[test]
    fn hand_edits_can_add_and_remove_cards_without_repairing_the_layout() {
        let mut layout: Layout = serde_json::from_value(json!({
            "positions":{"gone":[12,30], "b":[-11,13]},
            "order":["gone","b","b"]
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
        layout.camera = Some(View {
            zoom: 0.,
            center: None,
        });
        assert!(layout.validate().is_err());
    }

    #[test]
    fn groups_and_their_ends_find_a_place_around_their_nodes() {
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
        let mut workspace = Workspace::bare();
        workspace.graph.simulation_hz = 125;
        workspace.apply(&mut doc, &mut catalog).unwrap();
        let file = folder.path().join("nodes/color.js");
        fs::write(
            &file,
            fs::read_to_string(&file)
                .unwrap()
                .replace("A color that", "A shade that"),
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
            "camera":{"zoom":0.5}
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
        fs::create_dir(folder.path().join("nodes")).unwrap();
        fs::write(
            folder.path().join("nodes/hold.js"),
            r#"
            export default {
              config:{advanced:false,held:false,sticky:false},
              display:({config}) => config.advanced ? [ui.column([ui.field(gp.row().children([
                gp.text("Hold").onPress(ui.hold("held")),
                gp.text("Toggle").onPress(ui.flip("sticky")),
              ]))])] : [],
            }
        "#,
        )
        .unwrap();
        let (mut doc, catalog) = Catalog::open(paths.read().unwrap()).unwrap();
        catalog.ensure(&mut doc, "hold").unwrap();
        let id = doc.add("hold").unwrap();
        doc.set(
            &id,
            serde_json::from_value(json!({"advanced":true,"held":true,"sticky":true})).unwrap(),
        )
        .unwrap();
        let raw = look(&mut doc.live, std::slice::from_ref(&id), None)
            .displays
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
    fn stale_writes_cannot_replace_a_newer_external_save() {
        let folder = tempfile::tempdir_in("target").unwrap();
        let path = folder.path().join("workspace.json");
        let (tx, rx) = mpsc::channel();
        let (store, old) = Store::start(path.clone(), move |event| {
            tx.send(event).unwrap();
        });
        let external = r#"{"graph":{"nodes":[]}}"#;
        fs::write(&path, external).unwrap();
        store.save(1, &old, Workspace::starter());
        let Event::Changed(new) = arrives(&rx) else {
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
            match arrives(&self.events) {
                Event::Saved(change, result) => (change, result.err()),
                _ => panic!("nobody else has written the file"),
            }
        }

        fn wait(&self, rounds: usize) -> Vec<Event> {
            Rounds::of(&self.path).wait(rounds);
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
        #[allow(unused_mut)]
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
                    let start = Instant::now();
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
                    let more = shelf.wait(10);
                    assert!(RETRY[0] * more.len() as u32 <= start.elapsed());
                    for event in more {
                        let Event::Saved(3, Err(again)) = event else {
                            panic!("{reason}: nobody has changed anything")
                        };
                        assert_eq!(again, error);
                    }
                    trouble(&shelf.path, false);
                    while shelf.answer() != (3, None) {}
                    assert_eq!(hz(&shelf.path), 3);
                    assert!(shelf.wait(3).is_empty());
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
                    let saved = |e: &Event| matches!(e, Event::Saved(_, Ok(_)));
                    loop {
                        let event = arrives(&shelf.events);
                        assert!(!saved(&event));
                        if matches!(event, Event::Changed(_)) {
                            break;
                        }
                    }
                    let events = shelf.wait(20);
                    assert!(!events.iter().any(saved));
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
                shelf.store.shared.leave();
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
        shelf.store.end(LOOK);
        assert!(shelf.events.try_recv().is_err());
        fs::write(&shelf.path, "").unwrap();
    }

    #[test]
    fn a_file_that_comes_back_during_save_as_is_not_replaced() {
        for loaded in [false, true] {
            let folder = tempfile::tempdir_in("target").unwrap();
            let root = folder.path().real().unwrap();
            let path = root.join("beat.json");
            let shared = Shared::default();
            let turn = shared.replacing.lock().unwrap();
            thread::scope(|threads| {
                let writer =
                    threads.spawn(|| create(&path, true, with(2), &path, loaded, &shared).err());
                until(|| fs::read_dir(&root).unwrap().count() > 0);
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
        let path = folder.path().real().unwrap().join("beat.json");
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
                (0..round % 40 * 200).for_each(|_| std::hint::spin_loop());
                assert!(create(&path, true, with(new), &path, true, &shared).is_ok());
            });
            assert_eq!(hz(&path), new, "round {round}");
        }
    }
}
