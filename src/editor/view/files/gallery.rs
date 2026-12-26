use super::{
    cover::{Folders, GROUND, NamePlace, Plan, Stack},
    poster::{Entry, Poster, Sheet, Spot, margin, seated},
    *,
};
use crate::editor::{
    motion::{self, QUICK, Slide},
    project_preview::{contents, extent, preview},
    projects::{self, Project},
    tabs,
    view::{
        lettering::{FALL, Name, RISE},
        look::{Face, Look},
        palette::{CREAM, ORANGE},
        pictures::{self, Likeness, Pictures, likeness},
        wall::{self, Escape, Scroll, Way, arriving},
    },
    ways::{Ground, Line},
};
use gpui::{App, ContentMask, EntityId, Focusable, SharedString};
use gpui_component::input::InputEvent;

const FIRST: Duration = Duration::from_millis(40);
const LINGER: Duration = Duration::from_millis(900);
const MANY: usize = 15;
const STIR: u64 = 300;
const SLACK: f32 = 12.;
const USUAL: f32 = 1.5;
const AHEAD: f32 = 500.;
const RING: f32 = 3.;
const NONE: f32 = 40.;
const SHAPES: [f32; 2] = [0.7, 3.4];

pub(in crate::editor) enum GalleryEvent {
    Pick(PathBuf),
    Menu(PathBuf, Pos),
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

#[derive(Clone, Copy)]
pub(in crate::editor::view) struct NameSeat {
    pub bounds: Bounds<Pixels>,
    pub inset: Pixels,
    pub size: f32,
    pub tint: u32,
}

#[derive(Default)]
pub(in crate::editor) struct Scene {
    pub rests: bool,
    pub away: bool,
    pub sheet: f32,
    pub slid: f32,
    pub stack: Stack,
    pub name: Option<NamePlace>,
    pub line: f32,
    pub shifts: HashMap<PathBuf, f32>,
    pub flown: Vec<PathBuf>,
    pub open: HashMap<PathBuf, bool>,
    pub clear: bool,
}

struct Stir {
    from: HashMap<PathBuf, Bounds<Pixels>>,
    slide: Slide,
}

struct Stand {
    from: Bounds<Pixels>,
    cell: Bounds<Pixels>,
}

impl Stand {
    fn scale(&self) -> f32 {
        self.cell.size.height / self.from.size.height
    }

    fn own(&self, bounds: Bounds<Pixels>) -> Bounds<Pixels> {
        let at = |at: Pos| self.cell.origin + (at - self.from.origin) * self.scale();
        Bounds::from_corners(at(bounds.origin), at(bounds.bottom_right()))
    }

    fn look(&self, look: &Look) -> Look {
        look.scaled(self.from.origin, self.cell.origin, self.scale())
    }
}

pub(in crate::editor) struct Gallery {
    search: Entity<InputState>,
    query: String,
    found: Vec<Project>,
    projects: Vec<Project>,
    known: HashMap<PathBuf, usize>,
    ratios: HashMap<PathBuf, f32>,
    worked: Vec<PathBuf>,
    shown: Vec<usize>,
    marked: Option<Mark>,
    chosen: bool,
    pointer: Option<Pos>,
    poster: Poster,
    paths: Vec<PathBuf>,
    whole: f32,
    edition: usize,
    laid: Option<(gpui::Size<Pixels>, f32, usize)>,
    stir: Option<Stir>,
    scroll: Scroll,
    pictures: Pictures<usize>,
    rooms: HashMap<PathBuf, (u32, u32)>,
    visit: usize,
    looking: Option<Task<()>>,
    looked: bool,
    bare: bool,
    swept: Option<PathBuf>,
    thrown: Vec<PathBuf>,
    trusted: Option<(PathBuf, String, EntityId)>,
    folders: Option<Rc<Folders>>,
    seat: Gap,
    pub(in crate::editor) scene: Scene,
    pub(in crate::editor::view) lent: Option<f32>,
}

impl EventEmitter<GalleryEvent> for Gallery {}

struct Sight {
    found: Vec<Project>,
    ratios: HashMap<PathBuf, f32>,
    cut: bool,
}

impl Sight {
    fn of(open: Option<&Path>, whole: bool) -> Self {
        let (found, cut) = projects::find(open, &crate::editor::project_root(), whole);
        let ratio = |project: &Project| {
            let (wide, high) = extent(&project.path)?;
            Some((project.path.clone(), wide as f32 / high.max(1) as f32))
        };
        Self {
            ratios: found.iter().filter_map(ratio).collect(),
            found,
            cut,
        }
    }
}

fn load(project: &Path, faces: &Faces, room: (u32, u32)) -> Option<Likeness> {
    let mut found = likeness(preview(project), || contents(project), faces, room, 1.)?;
    if let Likeness::Picture(picture) = &mut found {
        picture.lessen();
    }
    Some(found)
}

struct Drawn {
    look: Look,
    face: Face,
    tint: Option<u32>,
    round: f32,
    fade: f32,
    clear: f32,
    ring: bool,
    open: Option<bool>,
}

fn ear(picture: Bounds<Pixels>) -> gpui::PaintQuad {
    let [wide, high] = [picture.size.width, picture.size.height].map(f32::from);
    let [wide, high] = [(wide * 0.3).clamp(24., 72.), (high * 0.07).clamp(6., 10.)];
    let area = Bounds::new(
        picture.origin + pos(high, -high),
        size(px(wide), px(high + 4.)),
    );
    fill(area, rgb(GROUND)).corner_radii(gpui::Corners {
        top_left: px(high * 0.6),
        top_right: px(high * 0.6),
        ..Default::default()
    })
}

impl Drawn {
    fn paint(&self, window: &mut Window, cx: &mut App) {
        window.with_element_opacity(Some(self.fade), |window| {
            if let Some((patch, tint)) = self.look.patch.zip(self.tint) {
                window.paint_quad(fill(patch, rgb(tint)).corner_radii(px(self.round)));
            }
            let picture = self.look.picture;
            if self.open.is_some() {
                window.paint_quad(ear(picture));
            }
            if self.clear < 1. {
                Face::Coming.paint(picture, window, cx);
            }
            window.with_element_opacity(Some(self.clear), |window| {
                self.face.paint(picture, window, cx);
            });
            if self.ring {
                let ring = fill(picture.dilate(px(RING)), rgb(INK).opacity(0.));
                let ring = ring.corner_radii(px(2. * RING)).border_widths(px(RING));
                window.paint_quad(ring.border_color(rgb(INK)));
            }
            if self.open == Some(true) {
                let dot = Bounds::centered_at(picture.origin, size(px(14.), px(14.)));
                let dot = fill(dot, rgb(ORANGE)).corner_radii(px(7.));
                window.paint_quad(dot.border_widths(px(2.)).border_color(rgb(CREAM)));
            }
            self.look.write(rgb(INK).into(), window, cx);
        });
    }
}

impl Spot {
    fn look(&self, lit: bool, wide: f32) -> Look {
        Look {
            picture: self.picture,
            said: self.said.clone(),
            patch: lit.then_some(self.patch),
            till: wide + 400.,
        }
    }
}

impl Gallery {
    pub(in crate::editor) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| line_input(window, cx));
        cx.subscribe(&search, |this, _, e: &InputEvent, cx| {
            if matches!(e, InputEvent::Change) {
                this.searched(cx);
            }
        })
        .detach();
        Self {
            search,
            query: String::new(),
            found: vec![],
            projects: vec![],
            known: HashMap::new(),
            ratios: HashMap::new(),
            worked: vec![],
            shown: vec![],
            marked: None,
            chosen: false,
            pointer: None,
            poster: Poster::default(),
            paths: vec![],
            whole: 0.,
            edition: 0,
            laid: None,
            stir: None,
            scroll: Scroll::new(),
            pictures: Pictures::default(),
            rooms: HashMap::new(),
            visit: 0,
            looking: None,
            looked: false,
            bare: false,
            swept: None,
            thrown: vec![],
            trusted: None,
            folders: None,
            seat: Gap::default(),
            scene: Scene::default(),
            lent: None,
        }
    }

    pub(in crate::editor::view) fn look_anew(&mut self, cx: &mut Context<Self>) {
        self.visit += 1;
        self.look(cx);
    }

    pub(in crate::editor::view) fn look(&mut self, cx: &mut Context<Self>) {
        let open = tabs::opened(cx).last().cloned();
        let mut quick = None;
        if !self.looked {
            let near = open.clone();
            let first = cx.background_spawn(async move { Sight::of(near.as_deref(), false) });
            match cx.foreground_executor().block_with_timeout(FIRST, first) {
                Ok(sight) => {
                    let cut = sight.cut;
                    self.found(sight, cx);
                    if !cut {
                        return;
                    }
                }
                Err(first) => quick = Some(first),
            }
        }
        self.looking = Some(cx.spawn(async move |this, cx| {
            if let Some(quick) = quick {
                let sight = quick.await;
                let cut = sight.cut;
                let _ = this.update(cx, |this, cx| this.found(sight, cx));
                if !cut {
                    return;
                }
            }
            let whole = async move { Sight::of(open.as_deref(), true) };
            let sight = cx.background_spawn(whole).await;
            let _ = this.update(cx, |this, cx| this.found(sight, cx));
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

    pub(in crate::editor::view) fn forget_name(&mut self, field: EntityId, cx: &mut Context<Self>) {
        let own = self.trusted.take_if(|(_, _, own)| *own == field);
        if own.is_some() {
            self.sort(cx);
        }
    }

    fn found(&mut self, sight: Sight, cx: &mut Context<Self>) {
        self.looked = true;
        if self.ratios != sight.ratios {
            self.ratios = sight.ratios;
            self.edition += 1;
        }
        self.found = sight.found;
        self.sort(cx);
        let known = &self.known;
        self.rooms.retain(|path, _| known.contains_key(path));
    }

    fn sort(&mut self, cx: &mut Context<Self>) {
        let swept = self.swept.as_ref();
        let same = |project: &Project, path: &Path| project.path == path || project.real == path;
        let gone: Vec<_> = self.thrown.iter().chain(swept).collect();
        let kept = |project: &&Project| !gone.iter().any(|path| same(project, path));
        let mut wanted: Vec<_> = self.found.iter().filter(kept).cloned().collect();
        if let Some((project, name, _)) = &self.trusted
            && let Some(own) = wanted.iter_mut().find(|own| own.path == *project)
        {
            own.title.clone_from(name);
        }
        let worked = |project: &Project| self.worked.iter().position(|path| same(project, path));
        wanted.sort_by_key(|project| worked(project).unwrap_or(usize::MAX));
        let mut open = tabs::opened(cx).iter();
        self.bare = self.looked && wanted.is_empty() && open.all(|path| Some(path) == swept);
        let projects = seated(&self.projects, &wanted);
        if self.projects != projects {
            self.projects = projects;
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

    pub(in crate::editor) fn ground(&self, files: bool) -> Option<Ground> {
        let plan = self.folders.as_ref()?.plan;
        let level = |spot: &Spot| self.level() + f32::from(spot.cell.top());
        let high = f32::from(plan.view.height);
        let tops = self.paths.iter().zip(&self.poster.spots);
        let tops = tops.filter(|(_, spot)| (-high..2. * high).contains(&level(spot)));
        Some(Ground {
            plan,
            seats: self.seats(&plan, files),
            bare: self.bare,
            headed: files || !self.bare,
            tops: tops
                .map(|(path, spot)| (path.clone(), level(spot)))
                .collect(),
        })
    }

    fn seats(&self, plan: &Plan, files: bool) -> [f32; 3] {
        let [file, new, cover] = if self.bare {
            plan.tops()
        } else {
            plan.seats(BAR + self.whole)
        };
        if files {
            [file, plan.sunk(), plan.sunk()]
        } else {
            [file, new, cover]
        }
    }

    pub(in crate::editor) fn parts(&self) -> bool {
        self.bare && self.lent.is_some()
    }

    pub(super) fn berth(&self) -> Option<Berth> {
        let plan = self.folders.as_ref()?.plan;
        let tab = plan.tabs[0];
        Some(Berth {
            edge: self.scene.stack.edges[0],
            tab: Some([tab.from, tab.till]),
            light: !self.bare,
        })
    }

    pub(in crate::editor::view) fn front(&self) -> Option<gpui::Canvas<()>> {
        let folders = self.folders.clone().filter(|_| self.lent.is_some())?;
        let (stack, plan) = (self.scene.stack, folders.plan);
        let sunk = stack.edges[2] - plan.tops()[2];
        let name = self.bare.then(|| NamePlace {
            at: plan.name().at + pos(0., sunk),
            ..plan.name()
        });
        let paint = move |_, (), window: &mut Window, cx: &mut App| {
            folders.paint(1..3, &stack, window, cx);
            if let Some(name) = name {
                folders.paint_name(name, 0., window);
            }
        };
        Some(canvas(|_, _, _| (), paint).absolute().inset_0())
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
        let most = self.poster.high + self.need() - self.room();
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
        let Some(folders) = Folders::fit(&mut self.folders, view, window) else {
            return;
        };
        let (now, pixels) = (Instant::now(), window.scale_factor());
        let laid = (view, pixels, self.edition);
        if self.laid != Some(laid) {
            let from = self.cells(now);
            let sheet = Sheet {
                wide: view.width.into(),
                high: self.room(),
                need: folders.plan.need(),
            };
            let entry = |&at: &usize| {
                let project = &self.projects[at];
                Entry {
                    name: Name::of(&project.title, project.origin.as_deref(), window),
                    ratio: self.ratios.get(&project.path).copied().unwrap_or(USUAL),
                }
            };
            let entries: Vec<_> = self.shown.iter().map(entry).collect();
            (self.poster, self.whole) = Poster::new(self.projects.len(), &entries, &sheet, window);
            let paths = self.shown.iter().map(|&at| self.projects[at].path.clone());
            self.paths = paths.collect();
            let same = self.laid.is_some_and(|(before, ..)| before == view);
            let stirs = same && self.scene.rests && !from.is_empty();
            self.stir = stirs.then(|| Stir {
                from,
                slide: Slide::new(0., 1., motion::span(STIR), now),
            });
            self.laid = Some(laid);
            let paths = &self.paths;
            self.marked.take_if(|mark| match mark {
                Mark::Project(path) => !paths.contains(path),
                Mark::Folder(_) => false,
            });
        }
        self.scroll.turn(self.most(), self.room(), now);
        self.order(pixels, faces, cx);
    }

    fn cells(&self, now: Instant) -> HashMap<PathBuf, Bounds<Pixels>> {
        let by = pos(0., -self.scroll.at(now));
        let cells = self.paths.iter().zip(&self.poster.spots);
        let cells = cells.map(|(path, spot)| (path.clone(), self.stirred(path, spot, now) + by));
        cells.collect()
    }

    fn stirred(&self, path: &Path, spot: &Spot, now: Instant) -> Bounds<Pixels> {
        let stir = self.stir.as_ref().filter(|stir| stir.slide.moving(now));
        let from = stir.and_then(|stir| Some((stir.from.get(path)?, stir.slide.at(now))));
        from.map_or(spot.cell, |(from, t)| {
            let from = *from + pos(0., self.scroll.at(now));
            motion::between(from, spot.cell, t)
        })
    }

    fn stand(&self, path: &Path, spot: &Spot, now: Instant) -> Stand {
        Stand {
            from: spot.cell,
            cell: self.stirred(path, spot, now) + pos(0., BAR - self.scroll.at(now)),
        }
    }

    fn stands(&self, now: Instant) -> impl DoubleEndedIterator<Item = (&PathBuf, &Spot, Stand)> {
        let scene = &self.scene;
        let room = Bounds::from_corners(pos(-60., BAR - 60.), pos(f32::MAX, scene.stack.page));
        let spots = self.paths.iter().zip(&self.poster.spots);
        let there = spots.filter(|(path, _)| !scene.clear && !scene.flown.contains(path));
        let climb = self.lent.unwrap_or(0.);
        let stands = there.map(move |(path, spot)| {
            let mut stand = self.stand(path, spot, now);
            let shift = scene.shifts.get(path).copied().unwrap_or(0.);
            stand.cell.origin.y += px(scene.sheet + shift + climb);
            (path, spot, stand)
        });
        stands.filter(move |(_, spot, stand)| {
            let whole = stand.cell.union(&stand.own(spot.patch));
            room.intersects(&whole)
        })
    }

    fn order(&mut self, pixels: f32, faces: &Arc<Faces>, cx: &mut Context<Self>) {
        const STEPS: [f32; 4] = [160., 320., 640., 960.];
        let (offset, room) = (self.scroll.end(), self.room());
        let mut wanted = vec![];
        for (path, spot) in self.paths.iter().zip(&self.poster.spots) {
            let [top, foot] = [spot.cell.top(), spot.cell.bottom()].map(f32::from);
            if foot < offset || top > offset + room + AHEAD {
                continue;
            }
            let ratio = self.ratios.get(path).copied().unwrap_or(USUAL);
            let ratio = ratio.clamp(SHAPES[0], SHAPES[1]);
            let picture = spot.picture.size.map(f32::from);
            let wide = picture.width.max(picture.height * ratio) * pixels;
            let step = STEPS.into_iter().find(|step| *step >= wide * 0.98);
            let wide = step.unwrap_or(STEPS[3]);
            let extent = (wide as u32, (wide / ratio).round().max(1.) as u32);
            let known = self.rooms.entry(path.clone()).or_insert(extent);
            if known.0 < extent.0 || known.0 * extent.1 != known.1 * extent.0 {
                *known = extent;
            }
            wanted.push((path.clone(), self.visit, *known));
        }
        self.pictures
            .develop(&wanted, faces, load, Self::arrived, cx);
    }

    fn arrived<'a>(this: &'a mut Self, cx: &mut Context<Self>) -> &'a mut Pictures<usize> {
        cx.notify();
        &mut this.pictures
    }

    pub(in crate::editor) fn face(&self, path: &Path) -> Face {
        let path = self.own(path).map_or(path, |own| own);
        let known = self.pictures.get(path);
        known.map_or(Face::Coming, |(likeness, _)| Face::of(likeness))
    }

    pub(in crate::editor) fn tint(&self, path: &Path) -> u32 {
        let path = self.own(path).map_or(path, |own| own);
        let known = self.pictures.get(path).and_then(|(likeness, _)| likeness);
        let own = match known {
            Some(Likeness::Picture(picture)) => picture.tint,
            _ => None,
        };
        own.unwrap_or_else(|| pictures::tinted(path))
    }

    fn place(&self, path: &Path) -> Option<usize> {
        self.paths.iter().position(|own| own == path)
    }

    pub(in crate::editor) fn line(&mut self, path: &Path) -> Option<(PathBuf, Line)> {
        let path = self.own(path)?.clone();
        let at = self.place(&path)?;
        let now = Instant::now();
        let reveal = self.reveal(at);
        if (reveal - self.scroll.at(now)).abs() > 1. {
            self.scroll.rest(reveal);
        }
        let spot = &self.poster.spots[at];
        let wide = f32::from(self.view().width);
        let level = self.level();
        let pad = (margin(wide) * 0.35).min(14.);
        let lit = self.lit() == Some(Mark::Project(path.clone()));
        let line = Line {
            cut: level + self.poster.cuts[spot.row],
            slot: [
                f32::from(spot.cell.left()) - pad,
                f32::from(spot.cell.size.width) + 2. * pad,
            ],
            look: self.stand(&path, spot, now).look(&spot.look(lit, wide)),
        };
        Some((path, line))
    }

    pub(in crate::editor) fn folder_look(
        &self,
        which: usize,
        path: &Path,
        files: bool,
        window: &Window,
    ) -> Option<Look> {
        let plan = self.folders.as_ref()?.plan;
        let tab = plan.tabs[which];
        let edge = self.seats(&plan, files)[which];
        let row = Name::of(&projects::title(path), None, window)
            .set(f32::MAX, 1, window)
            .pop()?;
        let words = row
            .into_iter()
            .map(|(word, _)| (word, Pos::default(), plan.word));
        let look = Look {
            picture: Bounds::default(),
            said: words.collect(),
            patch: None,
            till: 0.,
        };
        let line = edge - plan.tall * 0.47 + (RISE - FALL) / 2. * plan.word;
        let wide = f32::from(plan.view.width);
        Some(look.in_folder([tab.from, tab.till], line, plan.word, wide))
    }

    pub(in crate::editor) fn begin_anew(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.clear(window, cx);
        self.scroll.go(0., self.most());
        cx.notify();
    }

    fn reveal(&self, at: usize) -> f32 {
        let Some(spot) = self.poster.spots.get(at) else {
            return 0.;
        };
        let lead = margin(self.view().width.into()) * 0.7;
        let low = f32::from(spot.cell.bottom()) + 1.4 * lead + self.need() - self.room();
        let top = f32::from(spot.cell.top()) - lead;
        let offset = self.scroll.end().max(low).min(top.max(0.));
        offset.clamp(0., self.most())
    }

    fn hit(&self, at: Pos) -> Option<Mark> {
        let folders = self.folders.as_ref()?;
        if let Some(which) = folders.plan.over(self.scene.stack.edges, at) {
            return (which < 2).then_some(Mark::Folder(which));
        }
        if at.y < px(self.scene.sheet + BAR) || at.y > px(self.scene.stack.page) {
            return None;
        }
        let own = self.stands(Instant::now()).find(|(_, spot, stand)| {
            stand.cell.contains(&at) || stand.own(spot.patch).contains(&at)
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
            let from = &self.poster.spots[at];
            let next = self.poster.spots.iter().enumerate().filter(|(_, spot)| {
                spot.row
                    == if down {
                        from.row + 1
                    } else {
                        from.row.wrapping_sub(1)
                    }
            });
            let far = |spot: &Spot| f32::from(spot.cell.left() - from.cell.left()).abs();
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
        let spot = &self.poster.spots[self.place(&path)?];
        let stand = self.stand(&path, spot, Instant::now());
        let corner = stand.own(spot.picture).origin + pos(24., 24.);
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
        let spot = &self.poster.spots[self.place(project)?];
        let (left, line) = (spot.patch.left(), spot.line);
        let spare = (spot.size * 0.15).round();
        let first = line.bottom() - px(spot.step);
        let wide = line.right() - left + px(14.);
        let corner = point(left, first - px(spare)) + pos(0., self.level());
        Some(NameSeat {
            bounds: Bounds::new(corner, size(wide, px(spot.step + 2. * spare))),
            inset: line.left() - left,
            size: spot.size,
            tint: self.tint(project),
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
        self.paths.iter_mut().for_each(new);
        if let Some(ratio) = self.ratios.remove(former) {
            self.ratios.insert(project.to_owned(), ratio);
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
        let typed = !self.query.is_empty();
        let field = field
            .absolute()
            .left(seat.left())
            .top(px(
                (BAR - f32::from(seat.size.height)) / 2. + self.scene.slid
            ))
            .w(seat.size.width)
            .h(seat.size.height)
            .rounded(px(7.))
            .bg(rgb(bar::PATCH))
            .font_family(fonts::TITLE)
            .font_weight(FontWeight::MEDIUM)
            .occlude()
            .when(typed, |s| s.border_2().border_color(rgb(INK)));
        gpui::deferred(field).into_any_element()
    }

    pub(in crate::editor::view) fn moving(&self, now: Instant) -> bool {
        let stirs = |stir: &Stir| stir.slide.moving(now);
        let arrives = self.paths.iter().any(|path| {
            let known = self.pictures.get(path);
            known.is_some_and(|(_, since)| arriving(since, now))
        });
        arrives || self.scroll.moving(now) || self.stir.as_ref().is_some_and(stirs)
    }

    fn drawn(&self, now: Instant, renamed: Option<&Path>) -> Vec<Drawn> {
        let (scene, view) = (&self.scene, self.view());
        let lit = self.lit();
        let stir = self.stir.as_ref().filter(|stir| stir.slide.moving(now));
        let mut drawn = vec![];
        for (path, spot, stand) in self.stands(now).rev() {
            let marked = lit == Some(Mark::Project(path.clone()));
            let mut look = stand.look(&spot.look(marked, view.width.into()));
            let renames = renamed == Some(path);
            if renames {
                look.said.clear();
                look.patch = None;
            }
            let known = self.pictures.get(path);
            let clear = known.map_or(1., |(_, since)| {
                Slide::new(0., 1., motion::span(QUICK), since).at(now)
            });
            let fresh = stir.filter(|stir| !stir.from.contains_key(path));
            drawn.push(Drawn {
                look,
                face: known.map_or(Face::Coming, |(likeness, _)| Face::of(likeness)),
                tint: marked.then(|| self.tint(path)),
                round: if spot.level == 2 { 7. } else { 10. },
                fade: fresh.map_or(1., |stir| stir.slide.at(now)),
                clear,
                ring: marked && self.chosen,
                open: scene.open.get(path).copied(),
            });
        }
        drawn
    }

    fn page(&self, now: Instant, renamed: Option<&Path>, window: &Window) -> gpui::Canvas<()> {
        let folders = self.folders.clone();
        let cells = self.drawn(now, renamed);
        let scene = &self.scene;
        let (stack, name, line) = (scene.stack, scene.name, scene.line);
        let (away, sheet, view) = (scene.away, scene.sheet, self.view());
        let lent = self.lent;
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
                let mut bounds = page;
                if let Some(climb) = lent {
                    bounds.size.height = px((stack.edges[0] + climb).max(0.)).min(page.size.height);
                }
                window.with_content_mask(Some(ContentMask { bounds }), |window| {
                    for cell in &cells {
                        cell.paint(window, cx);
                    }
                    for (word, x) in none.iter().flat_map(|(row, _)| row) {
                        let corner = none.as_ref().map_or(Pos::default(), |(_, corner)| *corner);
                        let at = corner + pos(x * NONE, 0.);
                        word.paint(at, NONE, rgb(INK).into(), window, cx);
                    }
                });
                if lent.is_none() {
                    folders.soft(&stack, window);
                }
            }
            if away {
                return;
            }
            if lent.is_some() {
                return;
            }
            folders.paint(0..3, &stack, window, cx);
            if let Some(which) = chosen {
                folders.underline(which, &stack, window);
            }
            if let Some(name) = name {
                folders.paint_name(name, line, window);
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
        let spot = &self.poster.spots[self.place(&path)?];
        let Stand { cell, .. } = self.stand(&path, spot, Instant::now());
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
                    if let Some(mark) = this.hit(e.position) {
                        this.act(mark, cx);
                    }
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
        self.pointer = Some(at);
        self.unmark();
        let folders = self.folders.as_ref().filter(|_| self.bare);
        let named = folders.is_some_and(|folders| folders.plan.names(at));
        cx.emit(match self.hit(at) {
            Some(Mark::Project(path)) => {
                self.marked = Some(Mark::Project(path.clone()));
                GalleryEvent::Menu(path, at)
            }
            _ if named => GalleryEvent::Name(at),
            _ => GalleryEvent::Ground(at),
        });
        cx.notify();
    }
}
