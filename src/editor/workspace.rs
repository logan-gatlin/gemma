use super::{
    Camera, Drag, Editor, GRID, LEAST_ZOOM, Pos, Socket,
    catalog::{Catalog, Library},
    controls::{Input, Target},
    disk::{Seen, blank, pace, rights, same_file},
    document::Document,
    files::{Failure, Put},
    placement::Placement,
    pos,
    projects::home,
    sources::{Code, Paths},
};
use gemma::{
    Endpoint, FileRole, FileSlot, Form, Graph, Interfaces, LEAVING, Node, NodeGroup, Sheet, Spot,
    Values, View, project, words::misread,
};
use gemma_shared::{Real as _, Stamp, publish};
use gpui::{Bounds, Context, Pixels, Size};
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

pub(super) const EMPTY: &str = r#"{"nodes":{}}"#;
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
pub(super) const PATIENCE: Duration = Duration::from_secs(5);

#[derive(Default)]
pub(super) struct Look {
    seen: Option<View>,
    moves: bool,
    pub(super) early: bool,
    due: Option<Instant>,
}

#[derive(Clone)]
pub(super) struct Workspace {
    pub project: Option<PathBuf>,
    pub graph: Graph,
    pub layout: Layout,
    pub brought: BTreeMap<String, String>,
    pub(super) resources: BTreeMap<String, gemma::Resources>,
    titles: HashMap<String, String>,
    pub code: Code,
}

#[derive(Clone)]
pub(super) struct Pick {
    pub node: String,
    pub title: String,
    pub slot: FileSlot,
}

pub(super) fn neighbors(path: &Path, role: FileRole) -> io::Result<Vec<PathBuf>> {
    if role != FileRole::Model {
        return Ok(vec![]);
    }
    let read = concat!(
        include_str!("../../libraries/scene/model-sources.ts"),
        "\nconsole.log(JSON.stringify(neighbors(process.env.GEMMA_MODEL)));"
    );
    let answer = gemma::bun_command()
        .args(["--no-install", "-e", read])
        .env("GEMMA_MODEL", std::path::absolute(path)?)
        .output()?;
    if !answer.status.success() {
        return Err(io::Error::other(format!(
            "Cannot read the files of {}.",
            path.display()
        )));
    }
    Ok(serde_json::from_slice(&answer.stdout)?)
}

pub(super) fn local(path: &str) -> Option<PathBuf> {
    if path
        .split_once("://")
        .is_some_and(|(scheme, _)| scheme.bytes().all(|c| c.is_ascii_alphabetic()))
    {
        return url::Url::parse(path).ok()?.to_file_path().ok();
    }
    (!path.is_empty()).then(|| PathBuf::from(gemma::address::unescape(path).as_ref()))
}

impl Pick {
    pub fn setting<'a>(
        &self,
        config: &'a mut gemma::Settings,
    ) -> Option<(&'a mut String, PathBuf)> {
        let value = config.get_mut(&self.slot.key)?;
        let Value::String(text) = value.pointer_mut(&self.slot.at)? else {
            return None;
        };
        let path = local(text)?;
        Some((text, path))
    }

    pub fn address(&self, name: &str) -> String {
        gemma::address::file(name, self.slot.role == FileRole::Folder)
    }
}

pub(super) struct Applied {
    pub layout: Layout,
    pub graph_changed: bool,
}

#[derive(Clone, Default, PartialEq)]
pub(super) struct Layout {
    positions: BTreeMap<String, Spot>,
    found: BTreeSet<String>,
    order: Vec<String>,
    pub(super) plugs: Vec<Socket>,
    pub(super) camera: Option<View>,
    pub(super) exposure: gemma::Exposure,
}

fn xy(p: Pos) -> Spot {
    [f32::from(p.x) as f64, f32::from(p.y) as f64]
}

fn centroid(points: impl ExactSizeIterator<Item = Spot>) -> Spot {
    let count = points.len().max(1) as f64;
    let sum = points.fold([0., 0.], |[x, y], [dx, dy]| [x + dx, y + dy]);
    sum.map(|v| v / count)
}

#[derive(Clone, Default)]
pub(super) struct Viewport {
    size: Option<Size<Pixels>>,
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
            zoom: (f64::from(camera.scale()) * 1e4).round() / 1e4,
            center: xy(camera.unproject(size.center())).map(f64::round),
        })
    }

    fn restore(&mut self, layout: &Layout, positions: &HashMap<String, Pos>) -> bool {
        let known = |(id, at): (&String, &Pos)| layout.positions.get(id) == Some(&xy(*at));
        let anchored = positions.iter().any(known);
        if !anchored {
            self.goal.clone_from(&layout.camera);
            self.size = None;
            self.framed = None;
        }
        anchored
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
                self.framed = goal
                    .is_none()
                    .then(|| Camera::over(cards, view, 1.))
                    .flatten();
                *camera = self.framed.unwrap_or_else(|| {
                    let goal = goal.map(|View { zoom, center }| (zoom as f32, center));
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

pub(super) fn left_behind(node: &Node, files: &[FileSlot], (from, to): (&Path, &Path)) -> Values {
    let mut left = Values::new();
    for file in files.iter().filter(|file| file.role != FileRole::Target) {
        let Some(value) = node.saved(&file.key) else {
            continue;
        };
        let Some(path) = value.pointer(&file.at).and_then(Value::as_str) else {
            continue;
        };
        if let Some(path) = local(path)
            && path.is_relative()
            && !to.join(&path).exists()
            && let Ok(old) = from.join(path).real()
            && let Some(old) = old.to_str()
        {
            let new = left
                .entry(file.key.clone())
                .or_insert_with(|| value.clone());
            if let Some(place) = new.pointer_mut(&file.at) {
                *place = gemma::address::file(old, file.role == FileRole::Folder).into();
            }
        }
    }
    left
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
        node.set_kind(key);
    }
    for id in graph.project().map(|entry| entry.id) {
        if let Some((_, number)) = id.rsplit_once('-')
            && let Ok(number) = number.parse::<u32>()
        {
            next_id = next_id.max(number as usize + 1);
        }
    }
    Ok(next_id)
}

impl From<Sheet> for Workspace {
    fn from(sheet: Sheet) -> Self {
        Self {
            project: sheet.project,
            graph: sheet.graph,
            layout: Layout {
                positions: sheet.places,
                found: BTreeSet::new(),
                order: sheet.order,
                plugs: sheet
                    .closed
                    .into_iter()
                    .flat_map(|(node, ports)| {
                        ports.into_iter().map(move |port| {
                            let output = port.strip_prefix(LEAVING);
                            Socket {
                                endpoint: Endpoint {
                                    node: node.clone(),
                                    port: output.unwrap_or(&port).to_owned(),
                                },
                                input: output.is_none(),
                            }
                        })
                    })
                    .collect(),
                camera: sheet.view,
                exposure: gemma::Exposure {
                    fps: sheet.fps.unwrap_or_default(),
                    shutter: sheet.shutter.unwrap_or_default(),
                },
            },
            brought: sheet.brought,
            resources: sheet.resources,
            titles: HashMap::new(),
            code: Code::new(),
        }
    }
}

impl Workspace {
    pub fn starter() -> Self {
        Self::parse(Self::fresh().as_bytes()).expect("built-in workspace")
    }

    pub fn fresh() -> &'static str {
        include_str!("starter.json")
    }

    #[cfg(test)]
    pub fn bare() -> Self {
        let text = Self::fresh().replace("@gemma/graphics#", "");
        Self::parse(text.as_bytes()).unwrap()
    }

    pub fn project(
        mut file: PathBuf,
        setup: Option<&str>,
    ) -> Result<(PathBuf, Paths, Self), String> {
        if file.is_dir() {
            file.push(super::projects::USUAL);
        }
        let file = file
            .real()
            .map_err(|_| format!("There is no project in {}.", file.display()))?;
        let mut workspace = Self::read(&file)?;
        if let Some(name) = setup {
            let change = gemma::Change::Pick(name.into());
            workspace = workspace
                .sheet()
                .setup(change, crate::peers::group_identity)?
                .into();
        }
        let paths = Paths::of(&file, workspace.project.as_deref());
        if !gemma::trust::opens(&file, &paths.root) {
            return Err(gemma::trust::ASKS.into());
        }
        Ok((file, paths, workspace))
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
        Ok(Self::of(bytes, Form::Project)?.0)
    }

    pub fn of(bytes: &[u8], form: Form) -> Result<(Self, Sheet), String> {
        let text = str::from_utf8(bytes).map_err(|_| NO_PROJECT)?;
        let mut sheet = Sheet::read(text, form).map_err(|said| unread(bytes, &said))?;
        let own = Sheet {
            source: sheet.source.take(),
            files: std::mem::take(&mut sheet.files),
            main: sheet.main.take(),
            description: sheet.description.take(),
            tags: std::mem::take(&mut sheet.tags),
            ..Sheet::default()
        };
        Ok((Self::from(sheet), own))
    }

    pub fn sheet(&self) -> Sheet {
        let layout = &self.layout;
        let there = |id: &str| self.graph.place(id).is_some();
        let mut closed = BTreeMap::<String, Vec<String>>::new();
        for Socket { endpoint, input } in &layout.plugs {
            let names = closed.entry(endpoint.node.clone()).or_default();
            names.push(if *input {
                endpoint.port.clone()
            } else {
                format!("{LEAVING}{}", endpoint.port)
            });
        }
        let mut brought = self.brought.clone();
        brought.retain(|id, main| there(id) && there(main));
        let bounded = |spot: Spot| spot.map(|v| v.clamp(-Sheet::REACH, Sheet::REACH));
        let mut view = layout.camera.clone();
        if let Some(view) = &mut view {
            view.center = bounded(view.center);
        }
        Sheet {
            project: self.project.clone(),
            view,
            fps: (layout.exposure.fps != gemma::FrameRate::default())
                .then_some(layout.exposure.fps),
            shutter: (layout.exposure.shutter != 0).then_some(layout.exposure.shutter),
            graph: self.graph.clone(),
            places: layout
                .positions
                .iter()
                .map(|(id, at)| (id.clone(), bounded(*at)))
                .collect(),
            order: layout.order.clone(),
            closed,
            brought,
            resources: if self.graph.groups.iter().any(|g| g.variants.is_some()) {
                self.resources.clone()
            } else {
                BTreeMap::new()
            },
            ..Sheet::default()
        }
    }

    pub fn text(&self) -> String {
        self.sheet().text()
    }

    pub(super) fn checked(&self) -> io::Result<String> {
        Self::check(self.text())
    }

    fn check(json: String) -> io::Result<String> {
        readable(Self::parse(json.as_bytes()).map(drop))?;
        Ok(json)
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
        interfaces: &Interfaces,
        unfinished: &HashMap<String, super::document::Starting>,
        layout: Layout,
    ) -> Self {
        let mut workspace = Self {
            project: None,
            graph: graph.clone(),
            layout,
            brought: BTreeMap::new(),
            resources: BTreeMap::new(),
            titles: HashMap::new(),
            code: Code::new(),
        };
        for node in &mut workspace.graph.nodes {
            for before in unfinished.values() {
                before.restore(node);
            }
        }
        workspace.find_files(library, interfaces);
        for node in &mut workspace.graph.nodes {
            node.set_kind(&library[&node.kind].stem);
        }
        workspace
    }

    pub fn find_files(&mut self, library: &Library, interfaces: &Interfaces) {
        self.resources.clear();
        self.titles.clear();
        for node in &self.graph.nodes {
            let kind = &library[&node.kind];
            let spec = interfaces
                .get(&node.id)
                .map_or(&kind.interface, Arc::as_ref);
            if let Some(fields) = gemma::Resources::of(spec) {
                self.resources.insert(node.id.clone(), fields);
                self.titles.insert(
                    node.id.clone(),
                    node.name.as_ref().unwrap_or(&kind.metadata.name).clone(),
                );
            }
        }
    }

    pub fn each_file<E>(
        &mut self,
        mut visit: impl FnMut(&mut gemma::Settings, &Pick) -> Result<(), E>,
    ) -> Result<(), E> {
        self.graph.edit_project(|node| {
            let fields = node
                .resources
                .as_deref()
                .or_else(|| self.resources.get(node.id));
            if let Some(fields) = fields {
                let title = self.titles.get(node.id).map_or(node.id, String::as_str);
                for slot in &fields.files {
                    visit(
                        if node.args.contains_key(&slot.key) {
                            node.args
                        } else {
                            node.config
                        },
                        &Pick {
                            node: node.id.to_owned(),
                            title: title.to_owned(),
                            slot: slot.clone(),
                        },
                    )?;
                }
            }
            Ok(())
        })
    }

    pub fn anchor_files(&mut self, root: &Path) {
        let Ok(()) = self.each_file(|config, pick| {
            if pick.slot.role != FileRole::Target
                && let Some((text, path)) = pick.setting(config)
                && let Some(whole) = root.join(path).to_str()
            {
                *text = pick.address(whole);
            }
            Ok::<_, std::convert::Infallible>(())
        });
    }

    pub fn carry_files(&mut self, carry: &mut home::Carry) -> io::Result<()> {
        self.each_file(|config, pick| {
            if pick.slot.role != FileRole::Target
                && let Some((text, path)) = pick.setting(config)
                && let Some(name) = path.to_str()
            {
                *text = pick.address(&carry(name, pick.slot.accepts(&path))?);
            }
            Ok(())
        })
    }

    pub fn resolve(&mut self, doc: &mut Document, catalog: &mut Catalog) -> Result<usize, String> {
        find_kinds(&mut self.graph, doc, catalog)
    }

    pub fn apply(mut self, doc: &mut Document, catalog: &mut Catalog) -> Result<Applied, String> {
        let next_id = self.resolve(doc, catalog)?;
        self.apply_resolved(doc, catalog, next_id)
    }

    pub fn apply_resolved(
        mut self,
        doc: &mut Document,
        catalog: &mut Catalog,
        next_id: usize,
    ) -> Result<Applied, String> {
        for group in &mut self.graph.groups {
            if group.independent {
                group
                    .identity
                    .get_or_insert_with(crate::peers::group_identity);
            }
        }
        let known = self.graph.same(&doc.graph);
        let graph_changed = !known || self.brought != doc.untouched();
        if graph_changed {
            for node in &self.graph.nodes {
                catalog.ensure(doc, &node.kind)?;
            }
            doc.fit(&self.graph)?;
            doc.next_id = next_id;
            doc.recall(self.brought);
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
        order: &[String],
        plugs: &[Socket],
        view: Option<View>,
    ) -> Self {
        Self {
            positions: positions
                .iter()
                .map(|(id, p)| (id.clone(), xy(*p)))
                .collect(),
            found: BTreeSet::new(),
            order: order.to_vec(),
            plugs: plugs.to_vec(),
            camera: view,
            exposure: gemma::Exposure::default(),
        }
    }

    pub(super) fn move_from(&mut self, before: &Self, id: &str) {
        if let Some(at) = before.positions.get(id) {
            self.positions.insert(id.into(), *at);
        }
    }

    pub fn places(&self) -> HashMap<String, Pos> {
        let places = self.positions.iter();
        let places = places.map(|(id, [x, y])| (id.clone(), pos(*x as f32, *y as f32)));
        places.collect()
    }

    pub fn stack(&self) -> &[String] {
        &self.order
    }

    pub fn dissolve(&mut self, group: &NodeGroup) {
        let [x, y] = self.positions.get(&group.id).copied().unwrap_or_default();
        for id in &group.members {
            if let Some(at) = self.positions.get_mut(id) {
                *at = [at[0] + x, at[1] + y];
            }
        }
        self.forget(&[group.id.clone(), group.inlet(), group.outlet()]);
    }

    pub fn replace_inside(&mut self, group: &str, inside: &HashSet<String>, mut clip: Layout) {
        self.positions.retain(|id, _| !inside.contains(id));
        self.plugs.retain(|p| !inside.contains(&p.endpoint.node));
        self.order.retain(|id| !inside.contains(id));
        clip.forget(&[group.to_owned()]);
        self.positions.extend(clip.positions);
        self.plugs.extend(clip.plugs);
        self.order.extend(clip.order);
    }

    pub fn forget(&mut self, ids: &[String]) {
        self.positions.retain(|id, _| !ids.contains(id));
        self.order.retain(|id| !ids.contains(id));
        self.plugs.retain(|p| !ids.contains(&p.endpoint.node));
    }

    pub fn rename(&mut self, ids: &HashMap<String, String>) {
        fn renamed<T>(
            old: &mut BTreeMap<String, T>,
            ids: &HashMap<String, String>,
        ) -> BTreeMap<String, T> {
            let old = std::mem::take(old).into_iter();
            old.filter_map(|(id, own)| Some((ids.get(&id)?.clone(), own)))
                .collect()
        }
        self.positions = renamed(&mut self.positions, ids);
        self.plugs.retain_mut(|p| {
            let id = &mut p.endpoint.node;
            let Some(next) = ids.get(id) else {
                return false;
            };
            id.clone_from(next);
            true
        });
        self.order = self
            .order
            .iter()
            .filter_map(|id| ids.get(id).cloned())
            .collect();
    }

    pub fn complete(&mut self, graph: &Graph) {
        let nodes = graph.nodes.iter().map(|node| node.id.clone());
        let groups = graph.groups.iter();
        let groups = groups.flat_map(|group| [group.id.clone(), group.inlet(), group.outlet()]);
        let ids: Vec<_> = nodes.chain(groups).collect();
        let mut remaining: HashSet<_> = ids.iter().map(String::as_str).collect();
        self.plugs
            .retain(|p| remaining.contains(p.endpoint.node.as_str()));
        self.plugs.sort_by(|a, b| {
            (&a.endpoint.node, a.input, &a.endpoint.port).cmp(&(
                &b.endpoint.node,
                b.input,
                &b.endpoint.port,
            ))
        });
        self.positions.retain(|id, _| remaining.contains(&**id));
        self.order.retain(|id| remaining.remove(&**id));
        let missing = ids.iter().filter(|id| remaining.contains(id.as_str()));
        self.order.extend(missing.cloned());

        let inside: HashSet<_> = graph
            .groups
            .iter()
            .flat_map(|group| &group.members)
            .collect();
        let cards = ids
            .iter()
            .filter(|id| !inside.contains(id) && !id.contains('/'));
        self.find_places(&cards.collect::<Vec<_>>());
        for group in &graph.groups {
            self.find_places(&group.members.iter().collect::<Vec<_>>());
            self.place_ends(group);
        }
    }

    fn known<'a>(&self, ids: impl Iterator<Item = &'a String>) -> Vec<Spot> {
        ids.filter_map(|id| self.positions.get(id).copied())
            .collect()
    }

    fn find_places(&mut self, ids: &[&String]) {
        let step = f64::from(GRID);
        let known = self.known(ids.iter().copied()).into_iter();
        let corner = known.reduce(|a, b| [a[0].min(b[0]), a[1].max(b[1])]);
        let below = corner.map(|[x, y]| [x, y + 14. * step]);
        let [left, top] = below.unwrap_or_default().map(|v| (v / step).round() * step);
        let free = ids.iter().filter(|id| !self.positions.contains_key(**id));
        let free: Vec<_> = free.copied().cloned().collect();
        for (place, id) in free.into_iter().enumerate() {
            let x = (place % 3) as f64 * 16. * step;
            let y = (place / 3) as f64 * 14. * step;
            self.found.insert(id.clone());
            self.positions.insert(id, [left + x, top + y]);
        }
    }

    pub fn complete_body(nodes: &mut gemma::Items, ends: &mut Option<[Spot; 2]>) {
        if ends.is_some() && nodes.0.values().all(|n| n.at.is_some()) {
            return;
        }
        let mut layout = Self::default();
        layout.positions.extend(
            nodes
                .0
                .iter()
                .filter_map(|(id, n)| Some((id.clone(), n.at?))),
        );
        layout.find_places(&nodes.0.keys().collect::<Vec<_>>());
        for (id, node) in &mut nodes.0 {
            node.at = layout.positions.get(id).copied();
        }
        ends.get_or_insert_with(|| Self::ends(&layout.known(nodes.0.keys())));
    }

    fn ends(members: &[Spot]) -> [Spot; 2] {
        let step = f64::from(GRID);
        let [x, y] = centroid(members.iter().copied()).map(|v| (v / step).round() * step);
        let edges = members.iter().map(|[x, _]| *x);
        let left = edges.clone().fold(x, f64::min) - 16. * step;
        let right = edges.fold(x, f64::max) + 24. * step;
        [[left, y], [right, y]]
    }

    fn place_ends(&mut self, group: &NodeGroup) {
        let ends = Self::ends(&self.known(group.members.iter()));
        for (id, at) in [group.inlet(), group.outlet()].into_iter().zip(ends) {
            if !self.positions.contains_key(&id) {
                self.found.insert(id.clone());
                self.positions.insert(id, at);
            }
        }
    }
}

impl Editor {
    pub(super) fn workspace_view(&mut self) -> Option<View> {
        if self.visiting() {
            return self.look.seen.clone();
        }
        let goal = self.destination();
        let (camera, viewport) = self.levels.outermost(goal, &mut self.viewport);
        viewport.seen(camera)
    }

    pub(super) fn follow_look(&mut self, opened: bool, cx: &mut Context<Self>) {
        let seen = self.workspace_view();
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
        self.publish();
        self.look.due.get_or_insert_with(|| Instant::now() + LATEST);
        self.save_soon(cx);
    }

    fn save_soon(&mut self, cx: &mut Context<Self>) {
        if self.worker.starting() || self.worker.waiting() {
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
        let layout = self.layout();
        self.worker.save_workspace(layout);
    }

    fn current_layout(&self, view: Option<View>) -> Layout {
        let mut layout = Layout::new(&self.positions, &self.order, &self.controls.plugs, view);
        layout.exposure = self.exposure();
        layout
    }

    pub(super) fn layout(&mut self) -> Layout {
        let view = self.workspace_view();
        self.current_layout(view)
    }

    pub(super) fn layout_of(&self, graph: &Graph) -> Layout {
        let mut layout = self.current_layout(None);
        layout.complete(graph);
        layout
    }

    pub(super) fn add_layout(&mut self, layout: Layout) {
        self.positions.extend(layout.places());
        self.controls.plugs.extend(layout.plugs);
        self.order.extend(layout.order);
    }

    pub(super) fn meet_view(&self, layout: &mut Layout) -> bool {
        let graph = &self.worker.snapshot.graph;
        layout.complete(graph);
        let mut mine = self.layout_of(graph);
        mine.camera.clone_from(&layout.camera);
        mine.found.clone_from(&layout.found);
        mine == *layout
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

    fn keep_work(&mut self) {
        let known = &self.worker.snapshot.interfaces;
        let gone = |target: &Target| !known.contains_key(&target.node);
        let lost = match &self.drag {
            Some(Drag::Control(drag)) => gone(drag.gesture.target()),
            Some(Drag::Jack { socket, .. }) => !socket.stands(&self.worker.snapshot),
            Some(Drag::Move(carry)) => !carry.cards().all(|id| known.contains_key(id)),
            _ => false,
        };
        if lost {
            self.drag = None;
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
        self.end_inspection();
        self.saving = None;
        self.look.due = None;
        self.cables = Default::default();
        self.hovered_wire = None;
        self.hovered_port = None;
        if !kept {
            self.glides.forget();
            self.drop_work();
        }
        layout.complete(&self.worker.snapshot.graph);
        self.settle_view();
        let mut views = self.levels.views(&mut self.camera, &mut self.viewport);
        let (_, viewport) = views.next().expect("at least one canvas");
        if !viewport.restore(&layout, &self.positions) {
            views
                .by_ref()
                .for_each(|(_, viewport)| *viewport = Viewport::default());
        }
        drop(views);
        let seconds = if kept {
            self.keep_work();
            self.film_length()
        } else {
            super::shoot::USUAL
        };
        self.lasting = (seconds != super::shoot::USUAL
            || layout.exposure != gemma::Exposure::default())
        .then_some((seconds, layout.exposure));
        *self.positions = layout.places();
        let seats = self.positions.keys().map(|id| {
            let found = layout.found.contains(id);
            (
                id.clone(),
                if found {
                    Placement::Found
                } else {
                    Placement::Read
                },
            )
        });
        self.crowd = seats.collect();
        self.controls.plugs = layout.plugs;
        *self.order = layout.order;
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

pub(super) fn with_nodes(text: &[u8]) -> serde_json::Result<bool> {
    let json: Value = serde_json::from_slice(text)?;
    Ok(json.get("nodes").is_some())
}

fn unread(text: &[u8], said: &str) -> String {
    match with_nodes(text) {
        Ok(true) => format!("It does not fit this version of Gemma: {said}."),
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
    parsed: Arc<std::sync::OnceLock<Result<Option<Workspace>, String>>>,
    serial: u64,
    contents: Contents,
    stamp: Option<Stamp>,
}

impl Revision {
    pub fn scene(text: String) -> Self {
        Self {
            contents: Ok(Some(text.into())),
            ..Self::first()
        }
    }

    pub fn first() -> Self {
        Self {
            parsed: Default::default(),
            serial: 0,
            contents: Ok(None),
            stamp: None,
        }
    }

    fn read(path: &Path) -> io::Result<Self> {
        let stamp = match Stamp::entry(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            stamp => Some(stamp?),
        };
        Ok(Self {
            stamp,
            contents: read(path)?,
            ..Self::first()
        })
    }

    pub fn removed(&self) -> bool {
        self.serial > 0 && matches!(self.contents, Ok(None))
    }

    pub fn parse(&self) -> &Result<Option<Workspace>, String> {
        self.parsed
            .get_or_init(|| match self.contents.as_ref().map_err(Clone::clone)? {
                Some(text) => Workspace::parse(text.as_bytes()).map(Some),
                None if self.removed() => Err("The file was removed.".into()),
                None => Ok(None),
            })
    }

    pub fn text(&self) -> Option<Arc<str>> {
        self.contents.as_ref().ok()?.clone()
    }

    pub fn workspace(&self) -> Option<&Workspace> {
        self.parse().as_ref().ok()?.as_ref()
    }

    fn named_project(&self) -> Option<PathBuf> {
        if let Ok(workspace) = self.parse() {
            return workspace.as_ref()?.project.clone();
        }
        let json: Value = serde_json::from_str(&self.text()?).ok()?;
        Some(json.get("project")?.as_str()?.into())
    }

    pub fn loaded(&self) -> Option<&Workspace> {
        self.parsed.get()?.as_ref().ok()?.as_ref()
    }
}

#[derive(Clone)]
pub(super) struct Created {
    pub path: PathBuf,
    pub revision: Revision,
    pub moves: Option<(PathBuf, PathBuf)>,
    pub copied: bool,
    pub beside: Option<String>,
}

pub(super) enum Event {
    Created(Result<Created, Failure>),
    Installed(Result<bool, String>),
    Changed(Revision),
    Saved(u64, Result<Option<Arc<str>>, String>),
    Beside(String),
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

static FINISHING: Mutex<Vec<mpsc::Receiver<()>>> = Mutex::new(Vec::new());

pub(super) struct Store {
    shared: Arc<Shared>,
    stop: mpsc::Sender<()>,
    ended: mpsc::Receiver<()>,
}

impl Store {
    pub fn start(path: PathBuf, notify: impl Fn(Event) + Send + 'static) -> (Self, Revision) {
        let initial = Revision::read(&path).unwrap_or_else(|e| Revision {
            contents: match e.kind() {
                io::ErrorKind::NotFound => Ok(None),
                _ => Err(e.to_string()),
            },
            ..Revision::first()
        });
        let disk = initial.clone();
        let store = Self::spawn(move |inbox, shared| watch(&path, disk, inbox, shared, &notify));
        (store, initial)
    }

    pub fn create(
        &self,
        put: Put,
        workspace: Workspace,
        active: PathBuf,
        loaded: bool,
        wait: Option<mpsc::Receiver<()>>,
        notify: impl Fn(Event) + Send + 'static,
    ) -> Self {
        self.follow(wait, notify, move |present| {
            create(&put, workspace, &active, loaded, present)
        })
    }

    pub fn rename(
        &self,
        from: PathBuf,
        name: String,
        held: Option<Arc<str>>,
        wait: Option<mpsc::Receiver<()>>,
        notify: impl Fn(Event) + Send + 'static,
    ) -> Self {
        self.follow(wait, notify, move |present| {
            rename(&from, &name, held, present)
        })
    }

    fn follow(
        &self,
        wait: Option<mpsc::Receiver<()>>,
        notify: impl Fn(Event) + Send + 'static,
        make: impl FnOnce(&Shared) -> Result<Created, Failure> + Send + 'static,
    ) -> Self {
        let present = self.shared.clone();
        Self::spawn(move |inbox, shared| {
            let ready = wait
                .map(|wait| wait.recv_timeout(super::disk::PATIENCE))
                .transpose();
            let created = match ready {
                Ok(_) => make(&present),
                Err(_) => Err(Failure::Other(
                    "The project is still in use. Try again.".into(),
                )),
            };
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

    pub fn end(&self, patience: Duration) -> bool {
        let _ = self.stop.send(());
        self.ended.recv_timeout(patience) != Err(mpsc::RecvTimeoutError::Timeout)
    }

    pub fn finish(self) {
        FINISHING.lock().unwrap().push(self.ended);
    }

    pub fn settle() {
        let until = Instant::now() + PATIENCE;
        for waiting in FINISHING.lock().unwrap().drain(..) {
            let _ = waiting.recv_timeout(until.saturating_duration_since(Instant::now()));
        }
    }
}

fn watch(
    path: &Path,
    mut disk: Revision,
    inbox: &mpsc::Receiver<()>,
    shared: &Shared,
    notify: &impl Fn(Event),
) {
    let mut project = disk.named_project();
    let mut previous = disk.clone();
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
            Revision::read(path)
        });
        let (current, trouble) = match look {
            None => (previous.clone(), None),
            Some(Ok(contents)) => (contents, None),
            Some(Err(error)) => {
                seen.forget();
                (disk.clone(), Some(error))
            }
        };
        if current.contents != disk.contents {
            if current.contents == previous.contents {
                disk = Revision {
                    serial: disk.serial + 1,
                    ..current.clone()
                };
                project = disk.named_project();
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
                    None => save(path, &mut disk, &pending.workspace, shared, notify),
                };
                previous = disk.clone();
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

pub(super) fn readable(said: Result<(), String>) -> io::Result<()> {
    said.map_err(|said| io::Error::other(format!("Gemma could not read it again. {said}")))
}

fn draft(path: &Path, json: &str) -> io::Result<tempfile::NamedTempFile> {
    let mut file = blank(path.parent().unwrap())?;
    file.write_all(json.as_bytes())?;
    Ok(file)
}

fn save(
    path: &Path,
    disk: &mut Revision,
    workspace: &Workspace,
    shared: &Shared,
    notify: &impl Fn(Event),
) -> io::Result<bool> {
    let json = workspace.text();
    let known = &disk.contents;
    if matches!(known, Ok(Some(text)) if text.as_ref() == json) {
        return Ok(true);
    }
    let json = Workspace::check(json)?;
    let new = match known {
        Ok(text) => text.is_none(),
        Err(e) => return Err(io::Error::other(e.clone())),
    };
    let file = draft(path, &json)?;
    let _turn = shared.replacing.lock().unwrap();
    let current = Revision::read(path)?;
    if current.contents != *known || shared.is_left() {
        return Ok(false);
    }
    let approved = if new {
        None
    } else {
        let original = disk.stamp.as_ref().zip(current.stamp.as_ref());
        if !original.is_some_and(|(old, now)| old.same_file(now)) || path.is_symlink() {
            return Err(io::Error::other(
                "The project file was replaced. Save under another name.",
            ));
        }
        file.as_file().set_permissions(rights(path)?)?;
        current.stamp
    };
    let stamp = Stamp::entry(file.path())?;
    let said = match publish(file.into_temp_path(), path, approved.as_ref()) {
        Err(e) if !new && e.error.kind() == io::ErrorKind::AlreadyExists => return Ok(false),
        done => done?,
    };
    said.map(Event::Beside).into_iter().for_each(notify);
    disk.stamp = Some(stamp);
    disk.contents = Ok(Some(json.into()));
    disk.parsed = Default::default();
    Ok(true)
}

pub(super) fn place(path: &Path) -> io::Result<PathBuf> {
    path.real().or_else(|_| destination(path))
}

fn destination(path: &Path) -> io::Result<PathBuf> {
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

fn rename(
    from: &Path,
    name: &str,
    held: Option<Arc<str>>,
    present: &Shared,
) -> Result<Created, Failure> {
    let turn = present.replacing.lock().unwrap();
    let path = home::rename(from, name).map_err(|refusal| Failure::Other(refusal.text()))?;
    present.leave();
    drop(turn);
    let folders = folder(from).zip(folder(&path));
    let stamp = Stamp::entry(&path).ok();
    Ok(Created {
        moves: folders.filter(|_| path.ends_with("workspace.json")),
        copied: false,
        beside: None,
        path,
        revision: Revision {
            contents: Ok(held),
            stamp,
            ..Revision::first()
        },
    })
}

fn create(
    put: &Put,
    mut workspace: Workspace,
    active: &Path,
    loaded: bool,
    present: &Shared,
) -> Result<Created, Failure> {
    let path = destination(&put.path)?;
    if !loaded && path.is_file() && same_file(&path, active) {
        return Err(Failure::Unloaded);
    }
    if path.is_symlink() && !path.try_exists()? {
        return Err(Failure::Other(
            "This name is a link that leads nowhere.".into(),
        ));
    }
    let agreed = put.stamp(&put.path);
    let lock = || (path == active).then(|| present.replacing.lock().unwrap());
    let turn = agreed.as_ref().and_then(|_| lock());
    put.look(Some(active))?;
    if let Some(root) = &workspace.project
        && agreed.is_none()
        && home::portable(root)
        && let Some((place, file)) = home::claimed(&put.path)?
    {
        let root = root.clone();
        workspace.project = None;
        let code = std::mem::take(&mut workspace.code);
        let copied = home::copy(&root, (&place, &file), &code, |carry| {
            workspace.carry_files(carry)?;
            let json = workspace.checked()?;
            put.leash.held()?;
            Ok(json)
        });
        let (path, json) = copied?;
        gemma::trust::allow(&path, &place);
        let moves = Some(root).zip(folder(&path));
        present.leave();
        present.settle();
        home::sweep(active);
        return Ok(Created {
            revision: Revision {
                stamp: Stamp::entry(&path).ok(),
                ..Revision::scene(json)
            },
            moves,
            copied: true,
            beside: None,
            path,
        });
    }
    let old = agreed.as_ref().filter(|_| !path.is_symlink());
    let old = old.map(|_| rights(&path)).transpose()?;
    let near = Paths::around(&path);
    let far = |root: &PathBuf| near.as_ref() != Some(root) && root.to_str().is_some();
    workspace.project = workspace.project.filter(far);
    let json = workspace.checked()?;
    let file = draft(&path, &json)?;
    if let Some(rights) = old {
        file.as_file().set_permissions(rights)?;
    }
    let stamp = Stamp::entry(file.path())?;
    let turn = turn.or_else(lock);
    put.leash.held()?;
    let done = publish(file.into_temp_path(), &path, agreed.as_ref());
    let beside = done.map_err(|error| put.failed(error.error))?;
    let root = Paths::of(&path, workspace.project.as_deref()).root;
    if gemma::trust::runs(&root) {
        gemma::trust::allow(&path, &root);
    }
    present.leave();
    drop(turn);
    present.settle();
    if path != active {
        home::sweep(active);
    }
    Ok(Created {
        path,
        revision: Revision {
            stamp: Some(stamp),
            ..Revision::scene(json)
        },
        moves: None,
        copied: true,
        beside,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::{disk::rounds::Rounds, sources::Paths};
    use crate::patience::{arrives, until};
    use serde_json::json;
    use std::sync::Barrier;

    #[test]
    fn the_edge_of_the_canvas_keeps_a_block_together_and_the_project_writable() {
        let edge = Sheet::REACH as f32;
        let a = pos(edge - 100., -edge + 20.);
        let b = a + pos(540., 300.);
        let by = crate::editor::placement::within([a, b].into_iter(), pos(0., -80.));
        assert_eq!(b + by, pos(edge, -edge + 300.));
        assert_eq!(a + by, pos(edge - 540., -edge));
        let mut workspace = Workspace::bare();
        let id = workspace.graph.nodes[0].id.clone();
        workspace.layout.positions.insert(id.clone(), xy(b));
        workspace.layout.camera = Some(View {
            center: xy(-b),
            zoom: 1.,
        });
        let text = workspace.checked().unwrap();
        let saved = Workspace::parse(text.as_bytes()).unwrap();
        assert_eq!(saved.layout.positions[&id][0], Sheet::REACH);
        assert_eq!(saved.layout.camera.unwrap().center[0], -Sheet::REACH);
    }

    #[test]
    fn opening_shows_what_one_saw_last() {
        let window = |x, y| gpui::size(gpui::px(x), gpui::px(y));
        let far = pos(1100000., -2200000.);
        let at = HashMap::from([("a".to_owned(), far), ("b".into(), far + pos(330., 22.))]);
        let mut camera = Camera {
            pan: pos(200., 100.) - far * 0.75,
            log_zoom: 0.75_f32.log2(),
        };
        let viewport = Viewport::of(window(1210., 780.));
        let layout = Layout::new(&at, &[], &[], viewport.seen(camera));
        let before = camera.project(at["b"]) - viewport.size().unwrap().center();

        let view = window(1600., 900.);
        let mut viewport = Viewport::default();
        assert!(!viewport.restore(&layout, &HashMap::new()));
        assert_eq!(viewport.seen(camera), layout.camera);
        let places = layout.places();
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
            viewport.restore(&layout, &HashMap::new());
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
    fn a_reload_keeps_the_view_while_a_card_stands_where_it_stood() {
        let window = gpui::size(gpui::px(1200.), gpui::px(800.));
        let at = pos(1100000., -2200000.);
        let places = HashMap::from([("a".to_owned(), at), ("b".into(), at + pos(22., -22.))]);
        let mut camera = Camera {
            pan: pos(180., 240.) - at,
            ..Camera::default()
        };
        let mut viewport = Viewport::of(window);
        let file = |x: f64| {
            let text = json!({"nodes":{
                "a":{"kind":"number","at":[x, -2200000]},
                "b":{"kind":"number","at":[0, 0]}
            }});
            let workspace = Workspace::parse(text.to_string().as_bytes()).unwrap();
            workspace.layout
        };
        for (x, stays) in [(1100000., true), (1100001., false)] {
            assert_eq!(viewport.restore(&file(x), &places), stays);
            let card = Bounds::new(at, Size::default());
            assert_eq!(viewport.update(&mut camera, window, &[card]), !stays);
            assert_eq!(camera.project(at) == pos(180., 240.), stays);
        }
    }

    #[test]
    fn a_workspace_with_one_card_or_none_opens_on_it() {
        let view = gpui::size(gpui::px(1000.), gpui::px(700.));
        let middle = crate::editor::view::clear_area(view).center();
        let far = Bounds::new(pos(-2200000., 1100000.), Size::default());
        for (cards, at) in [(vec![], view.center()), (vec![far], middle)] {
            let (mut viewport, mut camera) = (Viewport::default(), Camera::default());
            viewport.restore(&Layout::default(), &HashMap::new());
            viewport.update(&mut camera, view, &cards);
            let card = cards.first().map_or(Pos::default(), |card| card.origin);
            assert_eq!(camera.project(card), at);
        }
    }

    #[test]
    fn cards_without_a_place_find_one_around_the_others() {
        let text = json!({"nodes":{
            "a":{"kind":"number","at":[-11, 13]},
            "outer":{"name":"Outer","at":[-22, 440],"nodes":{
                "inner":{"name":"Inner","nodes":{
                    "b":{"kind":"number","at":[0, 0]},
                    "c":{"kind":"number","at":[440, 220]}
                }},
                "d":{"kind":"number"}
            }},
            "empty":{"name":"Empty","nodes":{}},
            "e":{"kind":"number"}
        }});
        let Workspace {
            graph, mut layout, ..
        } = Workspace::parse(text.to_string().as_bytes()).unwrap();
        layout.complete(&graph);
        let at = |id: &str| layout.positions[id];
        assert_eq!(at("a"), [-11., 13.]);
        assert_eq!(at("outer"), [-22., 440.]);
        let mut ids: Vec<_> = layout.order.clone();
        ids.sort();
        assert!(layout.positions.keys().eq(&ids));
        assert_eq!(ids.len(), 14);
        for level in [
            &["a", "outer", "empty", "e"][..],
            &["inner", "d"],
            &["b", "c"],
        ] {
            for (i, one) in level.iter().enumerate() {
                for other in &level[..i] {
                    let [x, y] = [0, 1].map(|axis| (at(one)[axis] - at(other)[axis]).abs());
                    assert!(x >= 300. || y >= 200., "{one} covers {other}");
                }
            }
        }
        for (group, members) in [("inner", ["b", "c"]), ("outer", ["inner", "d"])] {
            let [left, right] = ["in", "out"].map(|side| at(&format!("{group}/{side}")));
            assert_eq!(left[1], right[1]);
            for member in members {
                assert!(at(member)[0] - left[0] >= 350. && right[0] - at(member)[0] >= 350.);
            }
        }
        let before = layout.clone();
        layout.complete(&graph);
        assert!(layout == before);
    }

    #[test]
    fn saving_after_a_library_reload_uses_portable_names_and_keeps_settings() {
        let (folder, paths) = Paths::fixture();
        let (mut doc, mut catalog) = Catalog::open(paths.read().unwrap()).unwrap();
        let mut workspace = Workspace::bare();
        workspace.graph.ticks = 125;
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
        let order = ["mix-3", "color-1", "color-2", "button-4"].map(str::to_owned);
        let layout = Layout::new(
            &[("button-4".into(), pos(220., 66.))].into(),
            &order,
            &[],
            Some(View {
                zoom: 0.5,
                center: [0., 0.],
            }),
        );
        let workspace = Workspace::capture(
            &doc.graph,
            &catalog.entries,
            doc.live.interfaces(),
            &Default::default(),
            layout,
        );
        let encoded = workspace.text();
        let page: Value = serde_json::from_str(&encoded).unwrap();
        assert_eq!(page["ticks"], 125);
        assert!(page["nodes"].as_object().unwrap().keys().eq(&order));
        assert_eq!(page["nodes"]["color-1"]["kind"], "color");
        assert_eq!(page["nodes"]["button-4"]["values"]["pressed"], true);
        assert_eq!(doc.graph.nodes[3].config["pressed"], true);
        let (mut fresh, mut library) = Catalog::open(paths.read().unwrap()).unwrap();
        let reloaded = Workspace::parse(encoded.as_bytes()).unwrap();
        let layout = reloaded.apply(&mut fresh, &mut library).unwrap().layout;
        assert_eq!(fresh.live.ticks(), 125);
        let again = Workspace::capture(
            &fresh.graph,
            &library.entries,
            fresh.live.interfaces(),
            &Default::default(),
            layout,
        );
        assert_eq!(again.text(), encoded);
        assert_eq!(fresh.live.interfaces()[&button].config["pressed"], true);
        library.ensure(&mut fresh, "button").unwrap();
        assert_eq!(fresh.add("button").unwrap(), "button-5");
    }

    #[test]
    fn stale_writes_cannot_replace_a_newer_external_save() {
        let folder = tempfile::tempdir_in("target").unwrap();
        let path = folder.path().join("workspace.json");
        let (tx, rx) = mpsc::channel();
        let (store, old) = Store::start(path.clone(), move |event| {
            tx.send(event).unwrap();
        });
        let external = r#"{"nodes":{}}"#;
        fs::write(&path, external).unwrap();
        store.save(1, &old, Workspace::starter());
        let Event::Changed(new) = arrives(&rx) else {
            panic!("missing reload")
        };
        assert!(new.workspace().unwrap().graph.nodes.is_empty());
        store.save(2, &old, Workspace::starter());
        drop(store);
        assert!(rx.recv().is_err(), "a lost change has no answer");
        assert_eq!(fs::read_to_string(path).unwrap(), external);
    }

    fn with(hz: u32) -> Workspace {
        let mut workspace = Workspace::starter();
        workspace.graph.ticks = hz;
        workspace
    }

    fn hz(path: &Path) -> u32 {
        Workspace::read(path).unwrap().graph.ticks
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

    #[test]
    fn a_save_looks_once_more_before_it_replaces_the_file() {
        type Meanwhile = fn(&Path, &Shared);
        let nothing: Meanwhile = |_, _| ();
        let write: Meanwhile = |path, _| fs::write(path, with(50).text()).unwrap();
        let replace: Meanwhile = |path, _| {
            let twin = path.with_file_name("copy");
            fs::copy(path, &twin).unwrap();
            fs::rename(twin, path).unwrap();
        };
        let leave: Meanwhile = |_, shared| shared.leave();
        let lock: Meanwhile = |path, _| protect(path, true);
        let old = with(1).text();
        for (meanwhile, result) in [
            (nothing, Ok(true)),
            (write, Ok(false)),
            (
                replace,
                Err("The project file was replaced. Save under another name.".to_owned()),
            ),
            (leave, Ok(false)),
            (lock, Err("The file is read-only.".to_owned())),
        ] {
            let folder = tempfile::tempdir_in("target").unwrap();
            let path = folder.path().join("beat.json");
            fs::write(&path, &old).unwrap();
            let shared = Shared::default();
            let turn = shared.replacing.lock().unwrap();
            thread::scope(|threads| {
                let save = threads.spawn(|| {
                    let mut known = Revision::read(&path).unwrap();
                    save(&path, &mut known, &with(2), &shared, &drop).map_err(|e| e.to_string())
                });
                until(|| fs::read_dir(folder.path()).unwrap().count() == 2);
                meanwhile(&path, &shared);
                drop(turn);
                assert_eq!(save.join().unwrap(), result);
            });
            assert_eq!(hz(&path) == 2, result == Ok(true));
            protect(&path, false);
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
        let theirs = with(50).text();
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
                        protect(&shelf.path, false);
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
                    assert!(store.end(PATIENCE));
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
            assert!(shelf.store.end(PATIENCE));
            assert!(start.elapsed() < PATIENCE);
            assert_eq!(hz(&shelf.path), if left { 1 } else { 2 });
        }
        let shelf = Shelf::new();
        protect(&shelf.path, true);
        shelf.save(2);
        let start = Instant::now();
        assert!(shelf.store.end(PATIENCE));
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
                let writer = threads.spawn(|| {
                    create(
                        &Put::new(super::super::files::Ware::Project, path.clone()),
                        with(2),
                        &path,
                        loaded,
                        &shared,
                    )
                    .err()
                });
                until(|| fs::read_dir(&root).unwrap().count() > 0);
                fs::write(&path, "back").unwrap();
                drop(turn);
                let exists = Failure::exists(path.clone());
                assert_eq!(writer.join().unwrap(), Some(exists));
            });
            assert_eq!(fs::read_to_string(&path).unwrap(), "back");
        }
    }

    #[test]
    fn an_older_save_never_ends_up_on_top_of_save_as_to_the_same_file() {
        let folder = tempfile::tempdir_in("target").unwrap();
        let path = folder.path().real().unwrap().join("beat.json");
        let first = with(1).text();
        for round in 0..200 {
            let new = if round % 2 == 0 { 3 } else { 1 };
            fs::write(&path, &first).unwrap();
            let shared = Shared::default();
            let start = Barrier::new(2);
            thread::scope(|threads| {
                threads.spawn(|| {
                    let mut known = Revision::read(&path).unwrap();
                    start.wait();
                    save(&path, &mut known, &with(2), &shared, &drop).unwrap();
                });
                start.wait();
                (0..round % 40 * 200).for_each(|_| std::hint::spin_loop());
                let mut put = Put::new(super::super::files::Ware::Project, path.clone());
                while let Err(failure) = create(&put, with(new), &path, true, &shared) {
                    let Failure::Exists(there) = failure else {
                        panic!("{failure:?}");
                    };
                    put.agreed = there;
                }
            });
            assert_eq!(hz(&path), new, "round {round}");
        }
    }
}
