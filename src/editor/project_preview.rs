mod card;
mod graph;
mod ink;
mod store;
mod surface;

use super::{
    Editor, Pos,
    catalog::{Catalog, Library, NodeKind},
    controls::Target,
    display::Display,
    sources::{Paths, Sources},
    workspace::{Workspace, make_portable},
};
use gemma::{Graph, Interface, Node, project::Project};
use gpui::{AsyncApp, Context, Task, WeakEntity};
use graph::{Canvas, Live};
use image::{ExtendedColorType, ImageEncoder as _, codecs::png};
use resvg::tiny_skia::{FilterQuality, IntRect, Pixmap, PixmapPaint, Transform};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    sync::{Arc, Condvar, LazyLock, Mutex, OnceLock, PoisonError},
    time::{Duration, Instant},
};
pub(super) use store::bounded;
use store::{Origin, Store, print};

const LOOK: &str = "2";
const LARGEST: u64 = 8 << 20;
const PATIENCE: Duration = Duration::from_secs(4);
const PORTRAIT: (u32, u32) = (640, 400);
const REST: Duration = Duration::from_millis(1500);

pub(crate) fn preview(path: &Path) -> Option<Vec<u8>> {
    find(path, Store::open().as_ref(), Kinds::latest)
}

fn find(path: &Path, store: Option<&Store>, kinds: impl FnOnce() -> Kinds) -> Option<Vec<u8>> {
    let file = File::read(path)?;
    let load = |origin, state: &str| store?.load(&file.path, origin, state);
    let known = load(Origin::Output, &file.graph).or_else(|| load(Origin::Cards, &file.canvas));
    if known.is_some() {
        return known;
    }
    let kinds = kinds();
    let file = file.named(&kinds);
    let state = file.state(&kinds);
    if let Some(png) = store.and_then(|store| store.load(&file.path, Origin::Drawn, &state)) {
        return Some(png);
    }
    let path = file.path.clone();
    let whole = file.complete(&kinds);
    let png = careful(|| file.draw(&kinds).and_then(encode))?;
    if let Some(store) = store.filter(|_| whole) {
        let _ = store.save(&path, Origin::Drawn, &state, &png);
    }
    Some(png)
}

fn careful<T>(draw: impl FnOnce() -> Option<T>) -> Option<T> {
    catch_unwind(AssertUnwindSafe(draw)).ok().flatten()
}

struct File {
    path: PathBuf,
    workspace: Workspace,
    graph: String,
    canvas: String,
}

impl File {
    fn read(path: &Path) -> Option<Self> {
        let path = path.canonicalize().ok()?;
        let bytes = bounded(&path, LARGEST)?;
        let workspace = Workspace::parse(&bytes).ok()?;
        let graph = print(&[&serde_json::to_vec(&workspace.graph).ok()?]);
        let [places, _] = workspace.layout.places();
        let mut places: Vec<_> = places.into_iter().collect();
        places.sort_by(|a, b| a.0.cmp(&b.0));
        let (order, open) = workspace.layout.stack();
        let mut open: Vec<_> = open.iter().map(|t| format!("{t:?}")).collect();
        open.sort();
        let layout = format!("{places:?}{order:?}{open:?}");
        let canvas = print(&[graph.as_bytes(), layout.as_bytes()]);
        Some(Self {
            path,
            workspace,
            graph,
            canvas,
        })
    }

    fn named(mut self, kinds: &Kinds) -> Self {
        let Workspace { project, graph, .. } = &mut self.workspace;
        let project = project.as_ref();
        let named = project.and_then(|project| Paths::named(&self.path, project));
        let root = named.or_else(|| Paths::around(&self.path));
        for node in &mut graph.nodes {
            if let Some(kind) = kinds.name(&node.kind, root.as_deref()) {
                node.kind = kind;
            }
        }
        kinds.apply_renames(graph);
        self
    }

    fn state(&self, kinds: &Kinds) -> String {
        let nodes = self.workspace.graph.nodes.iter();
        let used: BTreeSet<&str> = nodes.map(|node| &*node.kind).collect();
        let mut parts = vec![LOOK.as_bytes(), env!("CARGO_PKG_VERSION").as_bytes()];
        parts.push(self.canvas.as_bytes());
        let sources: Vec<_> = used.iter().map(|kind| kinds.source(kind)).collect();
        for (kind, source) in used.iter().zip(&sources) {
            parts.push(kind.as_bytes());
            parts.push(source.as_ref().map_or(b"?", |source| source.as_bytes()));
        }
        print(&parts)
    }

    fn complete(&self, kinds: &Kinds) -> bool {
        let mut nodes = self.workspace.graph.nodes.iter();
        nodes.all(|node| kinds.source(&node.kind).is_none() || kinds.get(&node.kind).is_some())
    }

    fn draw(self, kinds: &Kinds) -> Option<Pixmap> {
        let Workspace {
            graph, mut layout, ..
        } = self.workspace;
        if !named_well(&graph) {
            return None;
        }
        layout.complete(&graph);
        let [positions, _] = layout.places();
        let (order, expanded) = layout.stack();
        Canvas {
            graph: &graph,
            positions: &positions,
            order,
            expanded: &expanded,
            kinds: &|node| kinds.get(&node.kind),
            live: None,
        }
        .draw()
    }
}

fn named_well(graph: &Graph) -> bool {
    let nodes = graph.nodes.iter().flat_map(|node| [&node.id, &node.kind]);
    let groups = graph.groups.iter().flat_map(|group| {
        let ports = group.inputs.iter().chain(&group.outputs);
        [&group.id, &group.name].into_iter().chain(ports)
    });
    let ends = graph.connections.iter();
    let ends = ends.flat_map(|wire| [&wire.from.port, &wire.to.port]);
    let mut names = nodes.chain(groups).chain(ends);
    names.all(|name| name.len() <= 300)
}

fn encode(map: Pixmap) -> Option<Vec<u8>> {
    let (width, height) = (map.width(), map.height());
    let clear = map.pixels().iter().any(|pixel| pixel.alpha() < 255);
    let colors = map.pixels().iter().map(|pixel| pixel.demultiply());
    let (data, kind): (Vec<u8>, _) = if clear {
        let data = colors.flat_map(|c| [c.red(), c.green(), c.blue(), c.alpha()]);
        (data.collect(), ExtendedColorType::Rgba8)
    } else {
        let data = colors.flat_map(|c| [c.red(), c.green(), c.blue()]);
        (data.collect(), ExtendedColorType::Rgb8)
    };
    let mut out = vec![];
    let quick = png::CompressionType::Fast;
    png::PngEncoder::new_with_quality(&mut out, quick, png::FilterType::Adaptive)
        .write_image(&data, width, height, kind)
        .ok()?;
    Some(out)
}

struct Shelf {
    project: Arc<Project>,
    sources: BTreeMap<String, Arc<str>>,
    faces: OnceLock<BTreeMap<String, Arc<NodeKind>>>,
    files: Option<Sources>,
}

fn ours(stem: &str) -> bool {
    stem.starts_with("@gemma/")
}

fn faces(library: &Library) -> BTreeMap<String, Arc<NodeKind>> {
    let kinds = library.values();
    let kinds = kinds.filter(|kind| ours(&kind.stem) && kind.rejected.is_none());
    kinds
        .map(|kind| (kind.stem.clone(), kind.clone()))
        .collect()
}

impl Shelf {
    fn open(library: &Library, project: Arc<Project>) -> Self {
        let faces = faces(library);
        let sources = faces.iter();
        let sources = sources.map(|(stem, kind)| (stem.clone(), kind.source.clone()));
        Self {
            project,
            sources: sources.collect(),
            faces: faces.into(),
            files: None,
        }
    }

    fn shipped() -> Option<Arc<Self>> {
        static SHIPPED: LazyLock<Option<Arc<Shelf>>> = LazyLock::new(|| {
            let program = std::env::current_exe().ok();
            let beside = program.as_deref().and_then(Path::parent);
            let checkout = Path::new(env!("CARGO_MANIFEST_DIR"));
            let folders = [Some(checkout), beside].into_iter().flatten();
            let mut folders = folders.filter(|dir| dir.join("package.json").is_file());
            folders.find_map(Shelf::of).map(Arc::new)
        });
        SHIPPED.clone()
    }

    fn of(root: &Path) -> Option<Self> {
        let root = root.to_owned();
        let mut files = Paths { root }.read().ok()?;
        files.nodes.retain(|stem, _| ours(stem));
        Arc::make_mut(&mut files.project)
            .nodes
            .retain(|stem, _| ours(stem));
        let sources = files.nodes.iter();
        let sources = sources.map(|(stem, source)| (stem.clone(), Arc::from(source.as_str())));
        Some(Self {
            project: files.project.clone(),
            sources: sources.collect(),
            faces: OnceLock::new(),
            files: Some(files),
        })
        .filter(|shelf| !shelf.sources.is_empty())
    }

    fn face(&self, stem: &str) -> Option<Arc<NodeKind>> {
        let faces = self.faces.get_or_init(|| {
            let run = || Catalog::open(self.files.clone()?).ok();
            careful(run).map_or_else(BTreeMap::new, |(_, catalog)| faces(&catalog.entries))
        });
        faces.get(stem).cloned()
    }

    fn name(&self, kind: &str) -> Option<String> {
        let known = |stem: &str| self.sources.contains_key(stem);
        if kind.contains('#') {
            let stem = self.project.resolve(kind).ok()?;
            return known(stem).then(|| stem.to_owned());
        }
        let stems = self.sources.keys();
        let mut found = stems.filter(|stem| stem.rsplit('#').next() == Some(kind));
        let stem = found.next()?;
        found.next().is_none().then(|| stem.clone())
    }
}

struct Kinds {
    open: Option<Arc<Shelf>>,
    shipped: fn() -> Option<Arc<Shelf>>,
}

static OPEN: (Mutex<Option<Arc<Shelf>>>, Condvar) = (Mutex::new(None), Condvar::new());

impl Kinds {
    fn latest() -> Self {
        static START: OnceLock<Instant> = OnceLock::new();
        let end = *START.get_or_init(Instant::now) + PATIENCE;
        let (open, news) = &OPEN;
        let open = open.lock().unwrap_or_else(PoisonError::into_inner);
        let wait = end.saturating_duration_since(Instant::now());
        let found = news.wait_timeout_while(open, wait, |open| open.is_none());
        Self {
            open: found.unwrap_or_else(PoisonError::into_inner).0.clone(),
            shipped: Shelf::shipped,
        }
    }

    fn search<T>(&self, find: impl Fn(&Shelf) -> Option<T>) -> Option<T> {
        let open = self.open.as_deref().and_then(&find);
        open.or_else(|| find(&*(self.shipped)()?))
    }

    fn source(&self, stem: &str) -> Option<Arc<str>> {
        self.search(|shelf| shelf.sources.get(stem).cloned())
            .filter(|_| ours(stem))
    }

    fn get(&self, stem: &str) -> Option<Arc<NodeKind>> {
        self.search(|shelf| shelf.sources.get(stem).and_then(|_| shelf.face(stem)))
            .filter(|_| ours(stem))
    }

    fn name(&self, kind: &str, root: Option<&Path>) -> Option<String> {
        if kind.contains('#') {
            return self.search(|shelf| shelf.name(kind));
        }
        let own = root
            .filter(|_| !kind.contains(['/', '\\']))
            .and_then(|root| {
                let folders = ["nodes", "library"].map(|folder| root.join(folder));
                let files = folders.map(|folder| folder.join(format!("{kind}.js")));
                files.into_iter().find(|file| file.exists())
            });
        let name = match own {
            Some(file) => passed_on(&bounded(&file, 1024)?)?,
            None => kind.to_owned(),
        };
        self.search(|shelf| shelf.name(&name))
    }

    fn apply_renames(&self, graph: &mut Graph) {
        let ours = |shelf: &&Arc<Shelf>| !shelf.sources.is_empty();
        let shelf = self.open.as_ref().filter(ours).cloned();
        let Some(shelf) = shelf.or_else(self.shipped) else {
            return;
        };
        let mut current = graph.clone();
        if shelf.project.apply_renames(&mut current).is_ok() {
            *graph = current;
        }
    }
}

fn passed_on(source: &[u8]) -> Option<String> {
    let source = std::str::from_utf8(source).ok()?;
    let lines = source.lines().map(str::trim);
    let mut lines = lines.filter(|line| !line.is_empty() && !line.starts_with("//"));
    let line = lines.next().filter(|_| lines.next().is_none())?;
    let from = line.strip_prefix("export { default } from ")?;
    let from = from.trim_end_matches(';').trim_matches(['"', '\'']);
    let ours = from.starts_with("@gemma/") || from.contains("/libraries/");
    let name = from.rsplit(['/', '#']).next()?;
    ours.then(|| name.trim_end_matches(".js").to_owned())
}

struct Moment {
    path: PathBuf,
    project: Arc<Project>,
    graph: Graph,
    interfaces: BTreeMap<String, Interface>,
    displays: BTreeMap<String, Arc<Display>>,
    library: Library,
    positions: HashMap<String, Pos>,
    order: Vec<String>,
    expanded: HashSet<Target>,
}

impl Moment {
    fn shows(&self, mut file: Graph) -> bool {
        for node in &mut file.nodes {
            if let Ok(kind) = self.project.resolve(&node.kind) {
                node.kind = kind.to_owned();
            }
        }
        if self.project.apply_renames(&mut file).is_err() {
            return false;
        }
        let plain = |mut graph: Graph| {
            for node in &mut graph.nodes {
                let known = self.library.get(&node.kind);
                let known = known.or_else(|| {
                    let mut kinds = self.library.values();
                    kinds.find(|kind| kind.stem == node.kind)
                });
                if let Some(kind) = known {
                    let display = self.displays.get(&node.id);
                    make_portable(node, kind, display.map(|display| &**display));
                }
            }
            graph.retained_types.clear();
            serde_json::to_value(graph).ok()
        };
        let both = plain(file).zip(plain(self.graph.clone()));
        both.is_some_and(|(file, canvas)| alike(&file, &canvas))
    }

    fn canvas<'a>(&'a self, kinds: &'a dyn Fn(&Node) -> Option<Arc<NodeKind>>) -> Canvas<'a> {
        Canvas {
            graph: &self.graph,
            positions: &self.positions,
            order: &self.order,
            expanded: &self.expanded,
            kinds,
            live: Some(Live {
                interfaces: &self.interfaces,
                displays: &self.displays,
            }),
        }
    }

    fn portrait(&self, cards: &HashSet<String>, main: &str) -> Option<Vec<u8>> {
        let mut own = self.graph.clone();
        own.nodes.retain(|node| cards.contains(&node.id));
        own.groups.retain(|group| cards.contains(&group.id));
        let kinds = |node: &Node| self.library.get(&node.kind).cloned();
        let whole = self.canvas(&kinds);
        let own = Canvas {
            graph: &own,
            ..self.canvas(&kinds)
        };
        let tries: [&dyn Fn() -> Option<Pixmap>; 3] =
            [&|| own.hero(), &|| whole.beyond(main), &|| own.close_up()];
        let map = tries.into_iter().find_map(careful)?;
        careful(|| {
            let map = trimmed(&map)?;
            let large = map.width() > PORTRAIT.0 || map.height() > PORTRAIT.1;
            encode(if large { halved(&map)? } else { map })
        })
    }

    fn keep(self, store: &Store) -> bool {
        let Some(file) = File::read(&self.path) else {
            return false;
        };
        if !self.shows(file.workspace.graph.clone()) {
            return false;
        }
        let kinds = |node: &Node| self.library.get(&node.kind).cloned();
        let canvas = self.canvas(&kinds);
        if let Some(png) = careful(|| canvas.hero().and_then(encode)) {
            let _ = store.save(&file.path, Origin::Output, &file.graph, &png);
            return false;
        }
        if let Some(png) = careful(|| canvas.draw().and_then(encode)) {
            let _ = store.save(&file.path, Origin::Cards, &file.canvas, &png);
        }
        canvas.has_pictures()
    }
}

fn trimmed(map: &Pixmap) -> Option<Pixmap> {
    let [width, height] = [map.width(), map.height()];
    let (mut from, mut to) = ([width, height], [0, 0]);
    for (i, pixel) in (0..).zip(map.pixels()) {
        if pixel.alpha() > 0 {
            let at = [i % width, i / width];
            for (axis, at) in at.into_iter().enumerate() {
                from[axis] = from[axis].min(at);
                to[axis] = to[axis].max(at + 1);
            }
        }
    }
    if from[0] >= to[0] {
        return Some(map.clone());
    }
    let margin = (to[0] - from[0]).max(to[1] - from[1]).div_ceil(12);
    let [left, top] = from.map(|v| v.saturating_sub(margin));
    let [right, bottom] = [(to[0], width), (to[1], height)].map(|(v, most)| most.min(v + margin));
    map.clone_rect(IntRect::from_ltrb(
        left as i32,
        top as i32,
        right as i32,
        bottom as i32,
    )?)
}

fn halved(map: &Pixmap) -> Option<Pixmap> {
    let [width, height] = [map.width(), map.height()].map(|v| v.div_ceil(2));
    let mut small = Pixmap::new(width, height)?;
    let paint = PixmapPaint {
        quality: FilterQuality::Bilinear,
        ..PixmapPaint::default()
    };
    let half = Transform::from_scale(0.5, 0.5);
    small.draw_pixmap(0, 0, map.as_ref(), &paint, half, None);
    Some(small)
}

fn alike(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (
                a.as_f64().unwrap_or(f64::NAN),
                b.as_f64().unwrap_or(f64::NAN),
            );
            (a - b).abs() <= 1e-14 * a.abs().max(b.abs())
        }
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| alike(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            let same = |(key, a)| b.get(key).is_some_and(|b| alike(a, b));
            a.len() == b.len() && a.iter().all(same)
        }
        _ => a == b,
    }
}

#[derive(Default)]
pub(super) struct Camera {
    changed: Option<Instant>,
    task: Option<Task<()>>,
}

impl Editor {
    pub(super) fn publish_kinds(&self) {
        let project = self.worker.snapshot.project.clone();
        let next = Arc::new(Shelf::open(&self.worker.library, project));
        let (open, news) = &OPEN;
        let old = open
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .replace(next);
        drop(old);
        news.notify_all();
    }

    fn moment(&self) -> Option<Moment> {
        let worker = &self.worker;
        let ready = worker.sound()
            && worker.quiet()
            && !worker.never_loaded()
            && !worker.unsaved()
            && !worker.snapshot.graph.nodes.is_empty();
        Some(self.present(worker.file().filter(|_| ready)?.to_owned()))
    }

    pub(super) fn portrait(
        &self,
        cards: HashSet<String>,
        main: String,
    ) -> impl FnOnce() -> Option<Vec<u8>> + Send + use<> {
        let moment = self.present(PathBuf::new());
        move || moment.portrait(&cards, &main)
    }

    fn present(&self, path: PathBuf) -> Moment {
        let worker = &self.worker;
        Moment {
            path,
            project: worker.snapshot.project.clone(),
            graph: worker.snapshot.graph.clone(),
            interfaces: worker.snapshot.interfaces.clone(),
            displays: worker.previews.displays.clone(),
            library: worker.library.clone(),
            positions: self.positions.clone(),
            order: self.order.clone(),
            expanded: self.controls.expanded.clone(),
        }
    }

    pub(super) fn part_with_picture(&mut self, cx: &mut Context<Self>) {
        self.album = Camera::default();
        if let (Some(store), Some(moment)) = (Store::open(), self.moment()) {
            let work = async move { moment.keep(&store) };
            cx.background_executor().spawn(work).detach();
        }
    }

    pub(super) fn picture_later(&mut self, cx: &mut Context<Self>) {
        self.album.changed = Some(Instant::now());
        if self.album.task.is_some() || Store::open().is_none() || self.worker.file().is_none() {
            return;
        }
        let work = async move |editor: WeakEntity<Self>, cx: &mut AsyncApp| {
            let mut tries = 0;
            let mut rest = REST;
            while tries < 4 {
                cx.background_executor().timer(rest).await;
                let moment = editor.update(cx, |editor, _| {
                    let changed = editor.album.changed.as_ref();
                    let early = changed.is_some_and(|at| at.elapsed() < REST);
                    if early || editor.controls.busy() || editor.drag.is_some() {
                        return None;
                    }
                    editor.album.changed = None;
                    editor.moment()
                });
                let Ok(moment) = moment else { return };
                let Some(moment) = moment else { continue };
                let keep = async move { Store::open().is_some_and(|store| moment.keep(&store)) };
                let better = cx.background_executor().spawn(keep).await;
                let Ok(changed) = editor.update(cx, |editor, _| editor.album.changed.is_some())
                else {
                    return;
                };
                if changed {
                    (tries, rest) = (0, REST);
                } else if better {
                    (tries, rest) = (tries + 1, rest * 2);
                } else {
                    break;
                }
            }
            let _ = editor.update(cx, |editor, _| editor.album.task = None);
        };
        self.album.task = Some(cx.spawn(work));
    }
}

#[cfg(test)]
mod tests;
