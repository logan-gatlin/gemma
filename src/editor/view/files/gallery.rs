use super::{
    cover::{Folders, Stack, shadow},
    front::{Board, Front, Print, panel},
    shelf::{Entry, Shelf, Spot, margin},
    *,
};
use crate::editor::{
    motion::{self, Glide, Slide},
    project_preview::{extent, readable},
    projects::{
        self, Project,
        tints::{self, Tint},
    },
    tabs,
    view::{
        ear::Ear,
        lettering::{Name, RISE},
        look::Face,
        palette::{CREAM, GROUND},
        pictures::{self, Likeness, Pictures},
        wall::{self, Escape, Scroll, Way},
    },
    ways::Ground,
};
use gpui::{App, ContentMask, EntityId, Focusable, SharedString};
use std::cell::RefCell;

const LINGER: Duration = Duration::from_millis(900);
const MANY: usize = 15;
const SLACK: f32 = 12.;
const USUAL: f32 = 1.5;
const AHEAD: f32 = 500.;
const RING: f32 = 3.;
const NONE: f32 = 40.;
const STRIP: f32 = 4.;
const LIFT: f32 = 4.;
pub(super) const CORNER: f32 = 3.;
const SHEET: u32 = 0xf3f7fb;
const SHAPES: [f32; 2] = [0.7, 3.4];

pub(in crate::editor) enum GalleryEvent {
    Pick(PathBuf),
    Unavailable,
    Changed(PathBuf),
    Menu(projects::Target, Pos),
    Ground(Pos),
    Name(Pos),
    New,
    Open,
}

pub(in crate::editor::view) struct Stage {
    pub view: gpui::Size<Pixels>,
    pub now: Instant,
    pub live: bool,
    pub browsing: bool,
    pub faces: Arc<Faces>,
}

#[derive(Clone, Debug, PartialEq)]
enum Mark {
    Project(PathBuf),
    Folder(usize),
}

pub(in crate::editor) enum Sought {
    Project(projects::Target),
    Folder(usize),
}

#[derive(Clone, Copy, PartialEq)]
pub(in crate::editor) struct NameSeat {
    pub bounds: Bounds<Pixels>,
    pub inset: Pixels,
    pub size: f32,
    pub background: u32,
}

#[derive(Default)]
pub(in crate::editor) struct Scene {
    pub rests: bool,
    pub sheet: f32,
    pub stack: Stack,
    pub open: HashMap<PathBuf, bool>,
    pub fold: Option<Rc<Fold>>,
}

struct Stir {
    from: HashMap<PathBuf, Bounds<Pixels>>,
    share: Glide,
}

#[derive(Clone)]
pub(in crate::editor) struct Folder {
    pub(super) path: PathBuf,
    pub(super) bounds: Bounds<Pixels>,
    pub(super) front: Rc<Front>,
    pub(super) tint: Tint,
    pub(super) print: Print,
}

pub(in crate::editor) struct Gallery {
    search: Entity<InputState>,
    query: String,
    found: Vec<Project>,
    pub(in crate::editor) waiting: Vec<PathBuf>,
    projects: Vec<Project>,
    known: HashMap<PathBuf, usize>,
    sizes: HashMap<PathBuf, (u32, u32)>,
    worked: Vec<PathBuf>,
    shown: Vec<usize>,
    marked: Option<Mark>,
    sought: Option<Sought>,
    chosen: bool,
    pointer: Option<Pos>,
    shelf: Shelf,
    paths: Vec<PathBuf>,
    whole: f32,
    edition: usize,
    laid: Option<(gpui::Size<Pixels>, f32, usize)>,
    stir: Option<Stir>,
    scroll: Scroll,
    pictures: Pictures<(usize, PathBuf)>,
    rooms: HashMap<PathBuf, (u32, u32)>,
    visit: usize,
    renewed: HashMap<PathBuf, usize>,
    peeked: Option<PathBuf>,
    looking: Option<Task<()>>,
    looked: bool,
    bare: bool,
    swept: Option<PathBuf>,
    thrown: Vec<PathBuf>,
    trusted: Option<(PathBuf, String, EntityId)>,
    folders: Option<Rc<Folders>>,
    seat: Gap,
    pub(super) scene: Scene,
    shown_faces: RefCell<HashMap<PathBuf, Shown>>,
    lifts: HashMap<PathBuf, Slide>,
}

struct Shown {
    face: Face,
    under: Face,
    slide: Slide,
}

impl EventEmitter<GalleryEvent> for Gallery {}

struct Sight {
    found: Vec<Project>,
    sizes: HashMap<PathBuf, (u32, u32)>,
    cut: bool,
    changes: Arc<projects::Changes>,
}

impl Sight {
    fn of(open: Option<&Path>, whole: bool) -> Self {
        tints::recall();
        let (found, cut, changes) = projects::find(open, &crate::editor::project_root(), whole);
        let size = |project: &Project| Some((project.path.clone(), extent(&project.real)?));
        Self {
            sizes: found.iter().filter_map(size).collect(),
            found,
            cut,
            changes: Arc::new(changes),
        }
    }
}

fn load(
    _: &Path,
    (_, project): &(usize, PathBuf),
    faces: &Faces,
    room: (u32, u32),
) -> Option<Likeness> {
    let mut found = pictures::project(project, faces, room, 1.);
    match &mut found {
        Some(Likeness::Picture(picture)) => picture.lessen(),
        None if !readable(project) => return Some(Likeness::Torn),
        _ => {}
    }
    found
}

struct Drawn {
    folder: Folder,
    lift: f32,
    fade: f32,
    ring: bool,
    open: Option<bool>,
    titled: bool,
}

fn tall(high: f32) -> f32 {
    (high * 0.07).clamp(9., 14.)
}

pub(super) fn above(high: f32) -> f32 {
    tall(high) + STRIP
}

pub(super) fn ear(picture: Bounds<Pixels>) -> Ear {
    let [wide, high] = [picture.size.width, picture.size.height].map(f32::from);
    let [left, top] = [picture.left(), picture.top()].map(f32::from);
    let (tall, edge) = (tall(high), top - STRIP);
    let from = left + tall * 1.6;
    Ear {
        from,
        till: from + (wide * 0.3).clamp(24., 90.),
        up: edge - tall,
        edge,
        lean: tall * 0.6,
        round: tall * 0.35,
    }
}

impl Drawn {
    fn paint(&self, window: &mut Window, cx: &mut App) {
        window.with_element_opacity(Some(self.fade), |window| {
            let Folder {
                front,
                tint,
                print,
                bounds,
                ..
            } = &self.folder;
            if self.lift > 0. {
                shadow(*bounds, 9. * self.lift, 5. * self.lift, 0.3, window);
            }
            let own = Bounds::new(Pos::default(), bounds.size);
            let colors = [tint.face, tint.rim];
            ear(own).paint_at(bounds.origin, own, CORNER, colors, window);
            if self.open.is_some() {
                let sheet = Bounds::from_corners(
                    bounds.origin + pos(4., -2.5),
                    bounds.top_right() + pos(-4., 2.),
                );
                window.paint_quad(fill(sheet, rgb(SHEET)));
            }
            panel(*bounds, CORNER, *tint, window);
            let board = Board {
                bounds: *bounds,
                depth: 0.,
                size: front.size,
            };
            front.paint(&board, print, *tint, self.titled, window, cx);
            if self.ring {
                let ring = fill(bounds.dilate(px(RING)), rgb(INK).opacity(0.));
                let ring = ring.corner_radii(px(2. * RING)).border_widths(px(RING));
                window.paint_quad(ring.border_color(rgb(INK)));
            }
            if self.open == Some(true) {
                ear::calls(bounds.origin, 1., window);
            }
        });
    }
}

impl Gallery {
    pub(in crate::editor) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| line_input(window, cx));
        on_change(&search, window, cx, |this, _, cx| this.searched(cx));
        Self {
            search,
            query: String::new(),
            found: vec![],
            waiting: vec![],
            projects: vec![],
            known: HashMap::new(),
            sizes: HashMap::new(),
            worked: vec![],
            shown: vec![],
            marked: None,
            sought: None,
            chosen: false,
            pointer: None,
            shelf: Shelf::default(),
            paths: vec![],
            whole: 0.,
            edition: 0,
            laid: None,
            stir: None,
            scroll: Scroll::new(),
            pictures: Pictures::default(),
            rooms: HashMap::new(),
            visit: 0,
            renewed: HashMap::new(),
            peeked: None,
            looking: None,
            looked: false,
            bare: false,
            swept: None,
            thrown: vec![],
            trusted: None,
            folders: None,
            seat: Gap::default(),
            scene: Scene::default(),
            shown_faces: RefCell::default(),
            lifts: HashMap::new(),
        }
    }

    pub(in crate::editor::view) fn look_anew(&mut self, cx: &mut Context<Self>) {
        self.visit += 1;
        self.look(cx);
    }

    pub(in crate::editor::view) fn look(&mut self, cx: &mut Context<Self>) {
        let open = tabs::opened(cx).last().cloned();
        let quick = !self.looked;
        self.looking = Some(cx.spawn(async move |this, cx| {
            for whole in [false, true].into_iter().filter(|whole| quick || *whole) {
                let mut limit = crate::editor::disk::TIMEOUT;
                let sight = loop {
                    let near = open.clone();
                    let timer = cx.background_executor().timer(limit);
                    if let Some(sight) =
                        crate::editor::disk::timed(timer, move || Sight::of(near.as_deref(), whole))
                            .await
                    {
                        break sight;
                    }
                    if this
                        .update(cx, |this, cx| {
                            if !this.looked {
                                this.looked = true;
                                cx.emit(GalleryEvent::Unavailable);
                                cx.notify();
                            }
                        })
                        .is_err()
                    {
                        return;
                    }
                    limit = (limit * 2).min(Duration::from_secs(120));
                    cx.background_executor().timer(Duration::from_secs(1)).await;
                };
                let watch = (!sight.cut).then(|| sight.changes.clone());
                if this.update(cx, |this, cx| this.found(sight, cx)).is_err() {
                    return;
                }
                let Some(changes) = watch else { continue };
                loop {
                    cx.background_executor().timer(Duration::from_secs(1)).await;
                    if !this
                        .read_with(cx, |this, _| this.scene.rests)
                        .unwrap_or_default()
                    {
                        continue;
                    }
                    let changes = changes.clone();
                    let changed = crate::editor::disk::read(cx.background_executor(), move || {
                        changes.changed()
                    })
                    .await;
                    if changed != Some(false) {
                        let _ = this.update(cx, |this, cx| this.look_anew(cx));
                        return;
                    }
                }
            }
        }));
    }

    pub(in crate::editor) fn looked(&self) -> bool {
        self.looked
    }

    pub(in crate::editor::view) fn leave_out(
        &mut self,
        project: Option<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        self.swept = project;
        self.sort(cx);
    }

    pub(in crate::editor::view) fn throw(&mut self, project: PathBuf, cx: &mut Context<Self>) {
        self.thrown.push(project);
        self.sort(cx);
    }

    pub(in crate::editor::view) fn thrown(
        &mut self,
        project: &Path,
        gone: bool,
        cx: &mut Context<Self>,
    ) {
        self.thrown.retain(|path| path != project);
        self.found.retain(|own| !gone || own.path != project);
        self.waiting.retain(|path| !gone || path != project);
        self.sort(cx);
    }

    pub(in crate::editor::view) fn trust(
        &mut self,
        name: (PathBuf, String, EntityId),
        cx: &mut Context<Self>,
    ) {
        if self.trusted.as_ref() != Some(&name) {
            self.trusted = Some(name);
            self.sort(cx);
        }
    }

    pub(in crate::editor) fn forget_name(&mut self, field: EntityId, cx: &mut Context<Self>) {
        let own = self.trusted.take_if(|(_, _, own)| *own == field);
        if own.is_some() {
            self.sort(cx);
        }
    }

    fn found(&mut self, sight: Sight, cx: &mut Context<Self>) {
        self.looked = true;
        if self.sizes != sight.sizes {
            self.sizes = sight.sizes;
            self.edition += 1;
        }
        let before = std::mem::replace(&mut self.found, sight.found);
        self.sort(cx);
        for old in before {
            let Some(stamp) = old.stamp else { continue };
            let now = self
                .known(&old.path)
                .and_then(|project| project.stamp.as_ref());
            if !now.is_some_and(|now| now.same_file(&stamp)) {
                if self.marked.as_ref() == Some(&Mark::Project(old.path.clone())) {
                    self.unmark();
                }
                cx.emit(GalleryEvent::Changed(old.path));
            }
        }
        let known = &self.known;
        self.rooms.retain(|path, _| known.contains_key(path));
        self.renewed.retain(|path, _| known.contains_key(path));
    }

    pub(in crate::editor) fn wait_for(&mut self, waiting: Vec<PathBuf>, cx: &mut Context<Self>) {
        self.waiting = waiting;
        self.sort(cx);
    }

    pub(in crate::editor) fn reached(&mut self, path: &Path, cx: &mut Context<Self>) {
        if let Some(at) = self.waiting.iter().position(|old| old == path) {
            self.waiting.remove(at);
            self.sort(cx);
        }
    }

    fn sort(&mut self, cx: &mut Context<Self>) {
        let swept = self.swept.as_ref();
        let same = |project: &Project, path: &Path| project.path == path || project.real == path;
        let gone: Vec<_> = self.thrown.iter().chain(swept).collect();
        let kept = |project: &&Project| !gone.iter().any(|path| same(project, path));
        let mut wanted: Vec<_> = self.found.iter().filter(kept).cloned().collect();
        for path in &self.waiting {
            if !gone.contains(&path) && !wanted.iter().any(|project| same(project, path)) {
                wanted.push(Project {
                    stamp: None,
                    title: projects::title(path),
                    real: path.clone(),
                    path: path.clone(),
                    origin: Some("Try again".into()),
                });
            }
        }
        if let Some((project, name, _)) = &self.trusted
            && let Some(own) = wanted.iter_mut().find(|own| own.path == *project)
        {
            own.title.clone_from(name);
        }
        let names: Vec<_> = wanted.iter().map(|own| [&*own.path, &*own.real]).collect();
        if tints::give(&names, &[]) {
            cx.background_spawn(async { tints::keep() }).detach();
        }
        let worked = |project: &Project| self.worked.iter().position(|path| same(project, path));
        wanted.sort_by_key(|project| worked(project).unwrap_or(usize::MAX));
        let mut open = tabs::opened(cx).iter();
        self.bare = self.looked && wanted.is_empty() && open.all(|path| Some(path) == swept);
        if self.projects != wanted {
            self.projects = wanted;
            self.index();
            self.arrange();
        }
        cx.notify();
    }

    fn index(&mut self) {
        self.known.clear();
        for (at, project) in self.projects.iter().enumerate() {
            self.known.insert(project.real.clone(), at);
        }
        for (at, project) in self.projects.iter().enumerate() {
            self.known.insert(project.path.clone(), at);
        }
    }

    pub(in crate::editor) fn known(&self, path: &Path) -> Option<&Project> {
        Some(&self.projects[*self.known.get(path)?])
    }

    pub(super) fn target(&self, path: &Path) -> Option<projects::Target> {
        let project = self.known(path)?;
        Some(projects::Target {
            path: project.path.clone(),
            stamp: Some(project.stamp.clone()?),
        })
    }

    fn own(&self, path: &Path) -> Option<&PathBuf> {
        self.known(path).map(|project| &project.path)
    }

    pub(in crate::editor) fn raise(&mut self, path: &Path, cx: &mut Context<Self>) {
        let known = self.own(path).cloned();
        let path = known.clone().unwrap_or_else(|| path.to_owned());
        self.worked.retain(|own| *own != path);
        self.worked.insert(0, path.clone());
        if known.is_none() {
            self.found.push(Project {
                stamp: None,
                title: projects::title(&path),
                real: path.clone(),
                path,
                origin: None,
            });
        }
        self.sort(cx);
    }

    pub(in crate::editor::view) fn focus(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.search.focus_handle(cx), cx);
    }

    fn searched(&mut self, cx: &mut Context<Self>) {
        let query = self.search.read(cx).value();
        let query = query.trim().trim_start_matches('/').to_owned();
        if self.query != query {
            self.query = query;
            self.unmark();
            self.arrange();
            self.scroll.rest(0.);
        }
        cx.notify();
    }

    fn unmark(&mut self) {
        (self.marked, self.chosen) = (None, false);
    }

    fn arrange(&mut self) {
        let word = self.query.to_lowercase();
        let rank = |at: &usize| {
            let title = self.projects[*at].title.to_lowercase();
            match title.find(&word) {
                Some(0) => 0,
                Some(at) if title[..at].ends_with(' ') => 1,
                Some(_) => 2,
                None => 3,
            }
        };
        let home = home::known().filter(|_| !word.is_empty());
        let fits =
            |at: &usize| projects::matches(&self.projects[*at], home.as_deref(), &self.query);
        let mut shown: Vec<_> = (0..self.projects.len()).filter(fits).collect();
        if !word.is_empty() {
            shown.sort_by_key(rank);
        }
        self.shown = shown;
        self.edition += 1;
    }

    fn view(&self) -> gpui::Size<Pixels> {
        let folders = self.folders.as_ref();
        folders.map_or(Default::default(), |folders| folders.plan.view)
    }

    pub(in crate::editor) fn folders(&self) -> Option<Rc<Folders>> {
        self.folders.clone()
    }

    pub(in crate::editor) fn ground(&self) -> Option<Ground> {
        let plan = self.folders.as_ref()?.plan;
        let seats = if self.bare {
            plan.tops()
        } else {
            plan.seats(BAR + self.whole)
        };
        Some(Ground {
            seats,
            bare: self.bare,
            headed: !self.bare,
        })
    }

    pub(super) fn berth(&self) -> Option<Berth> {
        let plan = self.folders.as_ref()?.plan;
        let tab = plan.tabs[0];
        Some(Berth {
            edge: self.scene.stack.edges[0],
            tab: Some([tab.from, tab.till]),
        })
    }

    fn level(&self) -> f32 {
        BAR - self.scroll.at(Instant::now())
    }

    fn room(&self) -> f32 {
        f32::from(self.view().height) - BAR
    }

    fn need(&self) -> f32 {
        let folders = self.folders.as_ref();
        folders.map_or(0., |folders| folders.plan.need())
    }

    fn most(&self) -> f32 {
        let most = self.shelf.high + self.need() - self.room();
        if most < SLACK { 0. } else { most }
    }

    pub(in crate::editor) fn scrolled(&self) -> bool {
        self.scroll.at(Instant::now()) > 2.
    }

    pub(in crate::editor) fn fit(
        &mut self,
        view: gpui::Size<Pixels>,
        faces: &Arc<Faces>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if Folders::fit(&mut self.folders, view, window).is_none() {
            return;
        }
        let (now, pixels) = (Instant::now(), window.scale_factor());
        let laid = (view, pixels, self.edition);
        if self.laid != Some(laid) {
            let from = self.cells(now);
            let entry = |&at: &usize| {
                let project = &self.projects[at];
                Entry {
                    title: Name::of(&project.title, None, window),
                    origin: Name::of("", project.origin.as_deref(), window),
                }
            };
            let entries: Vec<_> = self.shown.iter().map(entry).collect();
            let wide = view.width.into();
            let columns = self.shelf.columns;
            (self.shelf, self.whole) = Shelf::new(self.projects.len(), &entries, wide, window);
            let paths = self.shown.iter().map(|&at| self.projects[at].path.clone());
            self.paths = paths.collect();
            let same = self.laid.is_some_and(|(before, ..)| before == view);
            let moved = same || columns != self.shelf.columns;
            if moved && self.scene.rests && !from.is_empty() {
                self.stir = Some(Stir {
                    from,
                    share: Glide::travel(now),
                });
            } else if same || !self.scene.rests {
                self.stir = None;
            }
            self.laid = Some(laid);
            let paths = &self.paths;
            self.marked.take_if(|mark| match mark {
                Mark::Project(path) => !paths.contains(path),
                Mark::Folder(_) => false,
            });
        }
        self.scroll.turn(self.most(), self.room(), now);
        self.order(pixels, faces, now, cx);
    }

    fn cells(&self, now: Instant) -> HashMap<PathBuf, Bounds<Pixels>> {
        let by = pos(0., -self.scroll.at(now));
        let cells = self.paths.iter().zip(&self.shelf.spots);
        let cells = cells.map(|(path, spot)| (path.clone(), self.stirred(path, spot, now) + by));
        cells.collect()
    }

    fn stirred(&self, path: &Path, spot: &Spot, now: Instant) -> Bounds<Pixels> {
        let stir = self.stir.as_ref().filter(|stir| stir.share.moving(now));
        let from = stir.and_then(|stir| Some((stir.from.get(path)?, stir.share.at(now))));
        from.map_or(spot.folder, |(from, t)| {
            let from = *from + pos(0., self.scroll.at(now));
            motion::between(from, spot.folder, t)
        })
    }

    fn stand(&self, path: &Path, spot: &Spot, now: Instant) -> Bounds<Pixels> {
        self.stirred(path, spot, now) + pos(0., BAR - self.scroll.at(now))
    }

    fn lift(&self, path: &Path, now: Instant) -> f32 {
        self.lifts.get(path).map_or(0., |lift| lift.at(now))
    }

    fn stands(
        &self,
        now: Instant,
    ) -> impl DoubleEndedIterator<Item = (&PathBuf, &Spot, Bounds<Pixels>)> {
        let scene = &self.scene;
        let room = Bounds::from_corners(pos(-60., BAR - 60.), pos(f32::MAX, scene.stack.page));
        let spots = self.paths.iter().zip(&self.shelf.spots);
        let stands = spots.map(move |(path, spot)| {
            let stand = self.stand(path, spot, now) + pos(0., scene.sheet);
            (path, spot, stand)
        });
        stands.filter(move |(.., stand)| room.intersects(&stand.dilate(px(20.))))
    }

    fn ratio(&self, path: &Path) -> f32 {
        self.sizes
            .get(path)
            .map_or(USUAL, |&(w, h)| w as f32 / h as f32)
    }

    fn version(&self, path: &Path) -> (usize, PathBuf) {
        let source = self.known(path).map_or(path, |project| &project.real);
        let renewed = self.renewed.get(path).copied().unwrap_or_default();
        (self.visit + renewed, source.to_owned())
    }

    fn order(&mut self, pixels: f32, faces: &Arc<Faces>, now: Instant, cx: &mut Context<Self>) {
        const STEPS: [f32; 4] = [160., 320., 640., 960.];
        const PEEK: f32 = 560.;
        let (offset, room) = (self.scroll.end(), self.room());
        let lit = self.lit();
        self.raise_under(lit.as_ref(), now);
        let mut wanted = vec![];
        for (path, spot) in self.paths.iter().zip(&self.shelf.spots) {
            let [top, foot] = [spot.folder.top(), spot.folder.bottom()].map(f32::from);
            if foot < offset || top > offset + room + AHEAD || self.waiting.contains(path) {
                continue;
            }
            let ratio = self.ratio(path);
            let ratio = ratio.clamp(SHAPES[0], SHAPES[1]);
            let picture = spot.front.window().size.map(f32::from);
            let wide = picture.width.max(picture.height * ratio) * pixels;
            let step = STEPS.into_iter().find(|step| *step >= wide * 0.98);
            let wide = step.unwrap_or(STEPS[3]);
            let extent = (wide as u32, (wide / ratio).round().max(1.) as u32);
            let version = self.version(path);
            let known = self.rooms.entry(path.clone()).or_insert(extent);
            if known.0 < extent.0 || known.0 * extent.1 != known.1 * extent.0 {
                *known = extent;
            }
            let item = |room| (path.clone(), version, room);
            if self.worked.first() == Some(path)
                || matches!(&lit, Some(Mark::Project(over)) if over == path)
            {
                wanted.insert(0, item(self.sizes.get(path).copied().unwrap_or(*known)));
            } else {
                wanted.push(item(*known));
            }
        }
        if let Some(path) = &self.peeked {
            let own = wanted.iter().position(|(own, ..)| own == path);
            let own = own.map(|at| wanted.remove(at)).unwrap_or_else(|| {
                let room = (PEEK as u32, (PEEK / self.shape(path)).round() as u32);
                let room = self.rooms.get(path).copied().unwrap_or(room);
                (path.clone(), self.version(path), room)
            });
            wanted.insert(0, own);
        }
        self.pictures
            .develop(&wanted, faces, load, Self::arrived, cx);
        let pictures = &self.pictures;
        self.shown_faces.get_mut().retain(|path, own| {
            if !own.slide.moving(now) {
                own.under = Face::Coming;
            }
            pictures.get(path).is_some()
        });
    }

    fn raise_under(&mut self, lit: Option<&Mark>, now: Instant) {
        let lit = match lit {
            Some(Mark::Project(path)) if self.scene.rests => Some(path),
            _ => None,
        };
        if let Some(path) = lit.filter(|path| !self.lifts.contains_key(*path)) {
            self.lifts.insert(path.clone(), Slide::rest(false));
        }
        for (path, lift) in &mut self.lifts {
            lift.show(Some(path) == lit, motion::QUICK, now);
        }
        self.lifts.retain(|_, lift| lift.visible(now));
    }

    fn arrived<'a>(
        this: &'a mut Self,
        cx: &mut Context<Self>,
    ) -> &'a mut Pictures<(usize, PathBuf)> {
        cx.notify();
        &mut this.pictures
    }

    pub(in crate::editor) fn preview(
        &mut self,
        real: &Path,
        picture: &pictures::Picture,
        faces: &Arc<Faces>,
    ) {
        let path = self.own(real).map_or(real, |own| own).to_owned();
        let old = self.sizes.insert(path.clone(), picture.extent);
        self.edition += usize::from(old != Some(picture.extent));
        let (version, _) = self.version(&path);
        self.pictures.put(
            path,
            (version, real.into()),
            picture.extent,
            faces.clone(),
            Some(Likeness::Picture(picture.clone())),
        );
    }

    pub(in crate::editor) fn face(&self, path: &Path) -> Face {
        let path = self.own(path).map_or(path, |own| own);
        let (face, _) = Face::of(self.pictures.get(path));
        if !matches!(face, Face::Coming | Face::Blank) {
            return face;
        }
        let faces = self.shown_faces.borrow();
        faces.get(path).map_or(face, |own| own.face.clone())
    }

    fn shown_face(&self, path: &Path, now: Instant) -> (Face, Face, f32) {
        let (face, arrival) = Face::of(self.pictures.get(path));
        let mut faces = self.shown_faces.borrow_mut();
        let own = faces.entry(path.to_owned()).or_insert_with(|| Shown {
            face: Face::Coming,
            under: Face::Coming,
            slide: Slide::rest(true),
        });
        let later = match face {
            Face::Coming => true,
            Face::Blank => matches!(own.face, Face::Picture(_) | Face::Cards(_)),
            _ => false,
        };
        if !later && !face.same(&own.face) {
            own.under = std::mem::replace(&mut own.face, face);
            own.slide = match own.under {
                Face::Coming => arrival,
                _ => Face::arrival(now),
            };
        }
        (own.face.clone(), own.under.clone(), own.slide.at(now))
    }

    pub(in crate::editor) fn shape(&self, path: &Path) -> f32 {
        let path = self.own(path).map_or(path, |own| own);
        self.ratio(path).clamp(SHAPES[0], SHAPES[1])
    }

    pub(in crate::editor) fn want(&mut self, path: &Path, cx: &mut Context<Self>) {
        let own = self.own(path).map_or(path, |own| own).to_owned();
        *self.renewed.entry(own.clone()).or_default() += 1;
        self.peeked = Some(own);
        cx.notify();
    }

    pub(in crate::editor) fn tint(&self, path: &Path) -> Tint {
        match self.known(path) {
            Some(project) => tints::of(&[&project.path, &project.real]),
            None => tints::of(&[path]),
        }
    }

    pub(in crate::editor) fn shown_projects(&self) -> impl Iterator<Item = &Project> {
        self.shown.iter().map(|&at| &self.projects[at])
    }

    pub(in crate::editor) fn filter_text(&self) -> Option<&str> {
        (!self.query.is_empty()).then_some(&self.query)
    }

    pub(in crate::editor) fn scroll_to_project(&self, path: &Path) -> Option<(Pos, f32)> {
        let goal = self.reveal(self.place(path)?);
        Some((self.view().center(), self.scroll.lines_to(goal)))
    }

    pub(in crate::editor) fn project_at(&self, at: Pos, path: Option<&Path>) -> bool {
        match (self.hit(at), path) {
            (Some(Mark::Project(own)), Some(path)) => own == path,
            (Some(Mark::Folder(1)), None) => true,
            _ => false,
        }
    }

    pub(in crate::editor) fn project_sign(&self, path: Option<&Path>) -> Option<Pos> {
        let at = if let Some(path) = path {
            self.bounds(path)?.center()
        } else {
            self.folder_sign(1)?
        };
        self.project_at(at, path).then_some(at)
    }

    pub(in crate::editor) fn folder_sign(&self, which: usize) -> Option<Pos> {
        let plan = &self.folders.as_ref()?.plan;
        let tab = &plan.tabs[which];
        let at = pos(
            (tab.from + tab.till) / 2.,
            self.scene.stack.edges[which] - plan.tall / 2.,
        );
        (self.hit(at) == Some(Mark::Folder(which))).then_some(at)
    }

    fn place(&self, path: &Path) -> Option<usize> {
        self.paths.iter().position(|own| own == path)
    }

    fn bounds(&self, path: &Path) -> Option<Bounds<Pixels>> {
        let path = self.own(path)?;
        let spot = &self.shelf.spots[self.place(path)?];
        let now = Instant::now();
        let bounds = self.stand(path, spot, now) - pos(0., LIFT * self.lift(path, now));
        let room = Bounds::new(Pos::default(), self.view());
        room.intersects(&bounds).then_some(bounds)
    }

    pub(in crate::editor) fn folder(&self, path: &Path) -> Option<Folder> {
        let bounds = self.bounds(path)?;
        let path = self.own(path)?;
        let face = self.face(path);
        Some(Folder {
            path: path.clone(),
            bounds,
            front: self.shelf.spots[self.place(path)?].front.clone(),
            tint: self.tint(path),
            print: Print {
                under: face.clone(),
                face,
                clear: 1.,
            },
        })
    }

    pub(in crate::editor) fn begin_anew(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.clear(window, cx);
        self.scroll.go(0., self.most());
        cx.notify();
    }

    fn reveal(&self, at: usize) -> f32 {
        let Some(spot) = self.shelf.spots.get(at) else {
            return 0.;
        };
        let lead = margin(self.view().width.into()) * 0.7;
        let low = f32::from(spot.folder.bottom()) + 1.4 * lead + self.need() - self.room();
        let top = f32::from(spot.folder.top()) - lead - above(spot.folder.size.height.into());
        let offset = self.scroll.end().max(low).min(top.max(0.));
        offset.clamp(0., self.most())
    }

    pub(in crate::editor) fn seek(&mut self, sought: Option<Sought>) -> bool {
        std::mem::replace(&mut self.sought, sought).is_none()
    }

    fn meets(&mut self, mark: Option<&Mark>) -> bool {
        let own = match (&self.sought, mark) {
            (None, _) => true,
            (Some(Sought::Folder(own)), Some(Mark::Folder(which))) => own == which,
            (Some(Sought::Project(target)), Some(Mark::Project(path))) => {
                let now = self.target(path);
                now.is_some_and(|now| now.same(target)) && target.check().is_ok()
            }
            _ => false,
        };
        if own {
            self.sought = None;
        }
        own
    }

    fn hit(&self, at: Pos) -> Option<Mark> {
        let folders = self.folders.as_ref()?;
        if let Some(which) = folders.plan.over(self.scene.stack.edges, at) {
            return (which < 2).then_some(Mark::Folder(which));
        }
        if at.y < px(self.scene.sheet + BAR) || at.y > px(self.scene.stack.page) {
            return None;
        }
        let own = self.stands(Instant::now()).find(|(.., folder)| {
            let strip = Bounds::from_corners(folder.origin - pos(0., STRIP), folder.top_right());
            folder.contains(&at) || strip.contains(&at) || ear(*folder).holds(at)
        });
        own.map(|(path, ..)| Mark::Project(path.clone()))
    }

    fn lit(&self) -> Option<Mark> {
        let over = || self.pointer.and_then(|at| self.hit(at));
        self.marked.clone().or_else(over)
    }

    pub(in crate::editor) fn risen(&self) -> Option<usize> {
        match self.lit()? {
            Mark::Folder(which) => Some(which),
            Mark::Project(_) => None,
        }
    }

    fn go(&mut self, way: Way, cx: &mut Context<Self>) {
        let last = self.paths.len().checked_sub(1);
        let project = |at: usize| Mark::Project(self.paths[at].clone());
        let known = self.marked.as_ref().map(|mark| match mark {
            Mark::Project(path) => Ok(self.place(path).unwrap_or(0)),
            Mark::Folder(which) => Err(*which),
        });
        let near = |at: usize, down: bool| {
            let from = &self.shelf.spots[at];
            let next = self.shelf.spots.iter().enumerate().filter(|(_, spot)| {
                spot.row
                    == if down {
                        from.row + 1
                    } else {
                        from.row.wrapping_sub(1)
                    }
            });
            let far = |spot: &Spot| f32::from(spot.folder.left() - from.folder.left()).abs();
            let next = next.min_by(|a, b| far(a.1).total_cmp(&far(b.1)));
            next.map(|(at, _)| at)
        };
        let mark = match (known, way) {
            (None, _) => last.map_or(Mark::Folder(1), |_| project(0)),
            (Some(Err(_)), Way::On) => Mark::Folder(0),
            (Some(Err(0)), Way::Back) => Mark::Folder(1),
            (Some(Err(which)), Way::Down | Way::PageDown | Way::Last) => Mark::Folder(which),
            (Some(Err(which)), _) => last.map_or(Mark::Folder(which), project),
            (Some(Ok(at)), Way::On) if Some(at) == last => Mark::Folder(1),
            (Some(Ok(at)), Way::On) => project(at + 1),
            (Some(Ok(at)), Way::Back) => project(at.saturating_sub(1)),
            (Some(Ok(at)), Way::Down) => near(at, true).map_or(Mark::Folder(1), project),
            (Some(Ok(at)), Way::Up) => project(near(at, false).unwrap_or(at)),
            (Some(Ok(_)), Way::First) => project(0),
            (Some(Ok(_)), Way::Last) => project(last.unwrap_or(0)),
            (Some(Ok(at)), Way::PageUp | Way::PageDown) => {
                let down = way == Way::PageDown;
                let next = (0..3).try_fold(at, |at, _| near(at, down).ok_or(at));
                project(next.unwrap_or_else(|last| last))
            }
        };
        if let Mark::Project(path) = &mark
            && let Some(at) = self.place(path)
        {
            let (goal, most) = (self.reveal(at), self.most());
            self.scroll.go(goal, most);
        }
        (self.marked, self.chosen) = (Some(mark), true);
        cx.notify();
    }

    pub(in crate::editor) fn press(&mut self, at: Pos, cx: &mut Context<Self>) -> bool {
        let mark = self.hit(at);
        let mark = self.meets(mark.as_ref()).then_some(mark).flatten();
        let found = mark.is_some();
        if let Some(mark) = mark {
            self.act(mark, cx);
        }
        found
    }

    fn act(&self, mark: Mark, cx: &mut Context<Self>) {
        cx.emit(match mark {
            Mark::Project(path) => GalleryEvent::Pick(path),
            Mark::Folder(0) => GalleryEvent::Open,
            Mark::Folder(_) => GalleryEvent::New,
        });
    }

    pub(in crate::editor::view) fn pick(&mut self, cx: &mut Context<Self>) {
        let first = || self.paths.first().cloned().map(Mark::Project);
        let new = || self.bare.then_some(Mark::Folder(1));
        if let Some(mark) = self.lit().or_else(first).or_else(new) {
            self.act(mark, cx);
        }
    }

    pub(in crate::editor::view) fn chosen(&self) -> Option<(PathBuf, Pos)> {
        let first = || self.paths.first().cloned();
        let path = match self.lit() {
            Some(Mark::Project(path)) => path,
            Some(Mark::Folder(_)) => return None,
            None => first()?,
        };
        let spot = &self.shelf.spots[self.place(&path)?];
        let corner = self.stand(&path, spot, Instant::now()).origin + pos(24., 24.);
        Some((path, corner))
    }

    pub(in crate::editor::view) fn shares(&self, folder: &Path, project: &Path) -> bool {
        let mut paths = self.projects.iter().map(|other| &other.path);
        paths.any(|path| path != project && path.starts_with(folder))
    }

    pub(in crate::editor::view) fn rest(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.scroll.rest(0.);
        self.unmark();
        self.pointer = None;
        self.show_all(window, cx);
        self.look_anew(cx);
    }

    pub(in crate::editor) fn show_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.query.is_empty() || !self.search.read(cx).value().is_empty() {
            self.query.clear();
            self.search
                .update(cx, |input, cx| input.set_value("", window, cx));
            self.arrange();
        }
    }

    pub(super) fn escape(&self, held: bool, cx: &gpui::App) -> Escape {
        Escape::of(&self.search, held, cx)
    }

    pub(super) fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |input, cx| {
            input.set_value("", window, cx);
            input.focus(window, cx);
        });
        self.searched(cx);
    }

    pub(in crate::editor::view) fn name_seat(&self, project: &Path) -> Option<NameSeat> {
        let spot = &self.shelf.spots[self.place(project)?];
        let Front { line, letter, .. } = *spot.front;
        let (side, spare) = (8., (letter * 0.15).round());
        let lift = LIFT * self.lift(project, Instant::now());
        let line = line + spot.folder.origin + pos(0., self.level() - lift);
        let corner = line.origin - pos(side, spare);
        let room = line.size + size(px(2. * side), px(2. * spare));
        Some(NameSeat {
            bounds: Bounds::new(corner, room),
            inset: px(side),
            size: letter,
            background: self.tint(project).face,
        })
    }

    pub(in crate::editor) fn renamed(&mut self, former: &Path, project: &Path) {
        let new = |path: &mut PathBuf| {
            if path == former {
                *path = project.to_owned();
            }
        };
        for own in self.found.iter_mut().chain(&mut self.projects) {
            if own.path == former {
                own.title = projects::title(project);
                own.real = project.to_owned();
            }
            new(&mut own.path);
        }
        self.worked.iter_mut().for_each(new);
        self.waiting.iter_mut().for_each(new);
        self.paths.iter_mut().for_each(new);
        if let Some(size) = self.sizes.remove(former) {
            self.sizes.insert(project.to_owned(), size);
        }
        let faces = self.shown_faces.get_mut();
        if let Some(face) = faces.remove(former) {
            faces.insert(project.to_owned(), face);
        }
        if let Some(room) = self.rooms.remove(former) {
            self.rooms.insert(project.to_owned(), room);
        }
        self.pictures.renamed(former, project);
        self.index();
        self.unmark();
        self.arrange();
    }

    pub(in crate::editor) fn seat(&self) -> Option<Gap> {
        let shown = self.projects.len() > MANY || !self.query.is_empty();
        if !shown {
            self.seat.set(Bounds::default());
        }
        shown.then(|| self.seat.clone())
    }

    fn field(&self, live: bool, cx: &Context<Self>) -> gpui::AnyElement {
        let seat = self.seat.get();
        let field = kit::search(&self.search, "Search", live, Self::clear, cx);
        if seat.size.width <= px(0.) {
            let hidden = div().absolute().top_0().left_0().size_0().overflow_hidden();
            return hidden.child(field).into_any_element();
        }
        let field = field
            .absolute()
            .left(seat.left())
            .top(seat.top())
            .w(seat.size.width)
            .h(seat.size.height)
            .occlude();
        gpui::deferred(field).into_any_element()
    }

    pub(in crate::editor) fn stage(&mut self, scene: Scene) {
        let fold = scene.fold.as_ref();
        if let Some((fold, path)) = fold.and_then(|fold| Some((fold, fold.taken()?))) {
            let (face, under, clear) = self.shown_face(path, Instant::now());
            if !matches!(face, Face::Coming) {
                fold.renew(Print { face, under, clear });
            }
        }
        self.scene = scene;
    }

    pub(in crate::editor::view) fn moving(&self, now: Instant) -> bool {
        let stirs = |stir: &Stir| stir.share.moving(now);
        let faces = self.shown_faces.borrow();
        faces.values().any(|own| own.slide.moving(now))
            || self.scroll.moving(now)
            || self.stir.as_ref().is_some_and(stirs)
            || self.lifts.values().any(|lift| lift.moving(now))
    }

    fn drawn(&self, now: Instant, renamed: Option<&Path>) -> Vec<Drawn> {
        let scene = &self.scene;
        let lit = self.lit();
        let stir = self.stir.as_ref().filter(|stir| stir.share.moving(now));
        let mut drawn = vec![];
        for (path, spot, stand) in self.stands(now).rev() {
            if scene.fold.as_ref().is_some_and(|fold| fold.takes(path)) {
                continue;
            }
            let lift = self.lift(path, now);
            let (face, under, clear) = self.shown_face(path, now);
            let fresh = stir.filter(|stir| !stir.from.contains_key(path));
            drawn.push(Drawn {
                folder: Folder {
                    path: path.clone(),
                    bounds: stand - pos(0., LIFT * lift),
                    front: spot.front.clone(),
                    tint: self.tint(path),
                    print: Print { face, under, clear },
                },
                lift,
                fade: fresh.map_or(1., |stir| stir.share.at(now)),
                ring: self.chosen && lit == Some(Mark::Project(path.clone())),
                open: scene.open.get(path).copied(),
                titled: renamed != Some(path),
            });
        }
        drawn
    }

    fn page(&self, now: Instant, renamed: Option<&Path>, window: &Window) -> gpui::Canvas<()> {
        let folders = self.folders.clone();
        let cells = self.drawn(now, renamed);
        let scene = &self.scene;
        let (stack, sheet, view) = (scene.stack, scene.sheet, self.view());
        let taken = scene.fold.as_ref().and_then(|fold| fold.index());
        let chosen = self.risen().filter(|_| self.chosen);
        let none = (self.paths.is_empty() && !self.query.is_empty()).then(|| {
            let edge = margin(view.width.into());
            let name = Name::of(&format!("No “{}”", self.query), None, window);
            let room = (f32::from(view.width) - 2. * edge) / NONE;
            let row = name.set(room, 1, window).pop().unwrap_or_default();
            let corner = pos(edge, BAR + edge * 0.6 + (1. + RISE) / 2. * NONE);
            (row, corner)
        });
        let paint = move |_, (), window: &mut Window, cx: &mut App| {
            let Some(folders) = folders else { return };
            window.paint_quad(fill(Bounds::new(Pos::default(), view), rgb(GROUND)));
            let page =
                Bounds::from_corners(pos(0., sheet.min(0.)), point(view.width, px(stack.page)));
            if stack.page > 0. {
                window.paint_quad(fill(page, rgb(CREAM)));
                window.with_content_mask(Some(ContentMask { bounds: page }), |window| {
                    for cell in &cells {
                        cell.paint(window, cx);
                    }
                    for (word, x) in none.iter().flat_map(|(row, _)| row) {
                        let corner = none.as_ref().map_or(Pos::default(), |(_, corner)| *corner);
                        let at = corner + pos(x * NONE, 0.);
                        word.paint(at, NONE, rgb(INK).into(), window, cx);
                    }
                });
            }
            if taken.is_none() {
                folders.paint(0..3, &stack, window, cx);
                if let Some(which) = chosen {
                    folders.underline(which, &stack, window);
                }
            }
        };
        canvas(|_, _, _| (), paint)
    }

    fn told(&self, path: &Path) -> String {
        let usual = path.file_name() == Some("workspace.json".as_ref());
        let place = path.parent().filter(|_| usual).unwrap_or(path);
        names::full(place, user_folder().as_deref())
    }

    fn hint(&self) -> Option<impl IntoElement + use<>> {
        let Some(Mark::Project(path)) = self.lit().filter(|_| !self.chosen) else {
            return None;
        };
        let spot = &self.shelf.spots[self.place(&path)?];
        let cell = self.stand(&path, spot, Instant::now());
        let text = SharedString::from(self.told(&path));
        let area = div()
            .absolute()
            .left(cell.left())
            .top(cell.top())
            .w(cell.size.width)
            .h(cell.size.height);
        let id = format!("project:{}", path.display());
        Some(tipped_after(LINGER, area, id, &text))
    }

    pub(in crate::editor::view) fn layer(
        &mut self,
        stage: &Stage,
        renamed: Option<&Path>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let page = self.page(stage.now, renamed, window);
        let under = div().absolute().left_0().right_0().bottom_0().top(px(BAR));
        let pointing = self.lit().is_some() && !self.chosen;
        let area = div()
            .id("projects")
            .absolute()
            .inset_0()
            .when(pointing, |s| s.cursor_pointer())
            .on_hover(cx.listener(|this, inside: &bool, _, cx| {
                if !inside {
                    this.pointer = None;
                    cx.notify();
                }
            }))
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                this.point(e.position, cx);
            }))
            .on_scroll(cx.listener(|this, e: &ScrollEvent, _, cx| {
                cx.stop_propagation();
                this.unmark();
                this.pointer = Some(e.position);
                let most = this.most();
                this.scroll.wheel(e, most);
                cx.notify();
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &MouseDownEvent, window, cx| {
                    window.prevent_default();
                    this.press(e.position, cx);
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, e: &MouseDownEvent, _, cx| this.ask(e.position, cx)),
            );
        let gallery = div()
            .absolute()
            .inset_0()
            .overflow_hidden()
            .child(page.absolute().inset_0())
            .child(area)
            .child(under.children(self.scroll.bar(self.most())))
            .children(self.hint())
            .child(self.field(stage.browsing, cx))
            .occlude();
        let free = self.search.read(cx).value().is_empty();
        if stage.browsing {
            wall::keys(gallery, free, Self::go, cx)
        } else {
            gallery
        }
    }

    fn point(&mut self, at: Pos, cx: &mut Context<Self>) {
        if self.pointer == Some(at) {
            return;
        }
        self.pointer = Some(at);
        self.unmark();
        cx.notify();
    }

    fn ask(&mut self, at: Pos, cx: &mut Context<Self>) {
        cx.stop_propagation();
        if !self.meets(self.hit(at).as_ref()) {
            return;
        }
        self.pointer = Some(at);
        self.unmark();
        let folders = self.folders.as_ref().filter(|_| self.bare);
        let named = folders.is_some_and(|folders| folders.plan.names(at));
        cx.emit(match self.hit(at) {
            Some(Mark::Project(path)) => {
                let Some(project) = self.target(&path) else {
                    return;
                };
                self.marked = Some(Mark::Project(path));
                GalleryEvent::Menu(project, at)
            }
            _ if named => GalleryEvent::Name(at),
            _ => GalleryEvent::Ground(at),
        });
        cx.notify();
    }
}
