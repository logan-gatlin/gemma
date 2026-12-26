use super::{
    BAR, Editor, Pos,
    motion::{self, Clock, Glide},
    pos,
    view::{
        files::{BAR_NAME, Fold, NamePlace, Plan, Stack, margin, name_top},
        leaf::Leaf,
    },
};
use gpui::{
    AnyElement, App, Bounds, Element, ElementId, Entity, Global, GlobalElementId,
    InspectorElementId, LayoutId, Pixels, Size, Window,
};
use std::{
    collections::HashMap,
    rc::Rc,
    time::{Duration, Instant},
};

pub(super) const FRAME: Duration = Duration::from_millis(16);
const LONGEST: Duration = Duration::from_secs(1);
pub(super) const LONG: f32 = 480.;
pub(super) const SHORT: f32 = 260.;
const LIFT: f32 = 200.;
const TALL: f32 = 41.;
const LEAN: f32 = 5.;
const ROUND: f32 = 9.;

struct Lead(Option<Instant>);

impl Global for Lead {}

pub(super) fn lead(cx: &App) -> bool {
    let since = cx.try_global::<Lead>().and_then(|lead| lead.0);
    since.is_some_and(|since| since.elapsed() < LONGEST)
}

pub(super) struct Ground {
    pub seats: [f32; 3],
    pub bare: bool,
    pub headed: bool,
}

struct Desk {
    editor: Entity<Editor>,
    x: Glide,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Stage {
    Home,
    Sheet,
    Turn,
    Work,
}

pub(super) struct Seen {
    pub editor: Entity<Editor>,
    pub by: Pos,
    pub clear: f32,
}

pub(super) struct Pose {
    pub stage: Stage,
    pub leaf: Leaf,
    pub sheet: f32,
    pub stack: Stack,
    pub headed: bool,
}

pub(super) struct Ways {
    left: Glide,
    wide: Glide,
    sheet: Glide,
    headed: bool,
    travel: motion::Slide,
    pub fold: Option<Rc<Fold>>,
    pub browser: bool,
    folders: [Glide; 3],
    lifts: [Glide; 2],
    seats: HashMap<usize, [Glide; 2]>,
    desks: Vec<Desk>,
    way: Option<usize>,
    home: bool,
    turning: bool,
    view: Size<Pixels>,
    plan: Option<Plan>,
    clock: Clock,
}

fn send(glide: &mut Glide, to: f32, span: f32, wait: f32, now: Instant) {
    if !motion::enabled() {
        *glide = Glide::rest(to);
    } else if glide.end() != to || glide.moving(now) {
        glide.go(to, span, wait, now);
    }
}

impl Ways {
    pub fn new(front: &Entity<Editor>, cx: &App) -> Self {
        let home = front.read(cx).at_home();
        let rest = Glide::rest;
        let mut ways = Self {
            left: rest(0.),
            wide: rest(0.),
            sheet: rest(0.),
            headed: false,
            travel: motion::Slide::rest(if home { 0. } else { 1. }),
            fold: None,
            browser: false,
            folders: [rest(0.); 3],
            lifts: [rest(0.); 2],
            seats: HashMap::new(),
            desks: vec![],
            way: None,
            home,
            turning: false,
            view: Size::default(),
            plan: None,
            clock: Clock::default(),
        };
        if !home {
            ways.desk(front, 0.);
        }
        ways
    }

    fn high(&self) -> f32 {
        self.view.height.into()
    }

    fn desk(&mut self, editor: &Entity<Editor>, x: f32) -> &mut Desk {
        let known = self.desks.iter().position(|desk| desk.editor == *editor);
        let at = known.unwrap_or_else(|| {
            self.desks.push(Desk {
                editor: editor.clone(),
                x: Glide::rest(x),
            });
            self.desks.len() - 1
        });
        &mut self.desks[at]
    }

    pub fn tick(&mut self, now: Instant) {
        let moves = self.moving();
        self.clock.tick(now, moves);
    }

    pub fn moving(&self) -> bool {
        let now = self.clock.time;
        self.travel.moving(now)
            || [&self.left, &self.wide, &self.sheet]
                .into_iter()
                .chain(&self.folders)
                .chain(&self.lifts)
                .chain(self.seats.values().flatten())
                .chain(self.desks.iter().map(|desk| &desk.x))
                .any(|glide| glide.moving(now))
    }

    pub fn open(&self) -> bool {
        self.way.is_some() || self.browsing()
    }

    pub fn turns(&self) -> bool {
        self.turning
    }

    pub fn tab(&self) -> Option<usize> {
        self.way
    }

    pub fn returns(&self, tab: usize) -> bool {
        !self.turning && self.way == Some(tab)
    }

    pub fn project(&self) -> Option<&Entity<Editor>> {
        self.desks.first().map(|desk| &desk.editor)
    }

    pub fn sit(&mut self, tab: usize, goal: [f32; 2], at_once: bool) {
        let known = self.seats.contains_key(&tab) && !at_once;
        let seat = self.seats.entry(tab).or_insert(goal.map(Glide::rest));
        if !known {
            *seat = goal.map(Glide::rest);
            return;
        }
        for (glide, to) in seat.iter_mut().zip(goal) {
            if (glide.end() - to).abs() > 0.01 {
                send(glide, to, SHORT, 0., self.clock.time);
            }
        }
    }

    pub fn hold(&mut self, tab: usize, left: f32) {
        if let Some([own, _]) = self.seats.get_mut(&tab) {
            *own = Glide::rest(left);
        }
    }

    pub fn narrow(&mut self, tab: usize) {
        if let Some([_, wide]) = self.seats.get_mut(&tab) {
            send(wide, 0., SHORT, 0., self.clock.time);
        }
    }

    pub fn seat(&self, tab: usize) -> Option<[f32; 2]> {
        let seat = self.seats.get(&tab)?;
        Some([0, 1].map(|at| seat[at].at(self.clock.time)))
    }

    pub fn clear(&mut self, stays: impl Fn(usize) -> bool) {
        self.seats.retain(|tab, _| stays(*tab));
    }

    pub fn stage(&self) -> Stage {
        match self.way {
            Some(_) if self.turning => Stage::Turn,
            Some(_) => Stage::Sheet,
            None if self.home => Stage::Home,
            None => Stage::Work,
        }
    }

    pub fn fit(&mut self, view: Size<Pixels>, plan: Option<Plan>) -> bool {
        let fits = self.view == view && (plan.is_none() || self.plan == plan);
        self.view = view;
        self.plan = plan.or(self.plan);
        !fits
    }

    pub fn start(&mut self, tab: usize, editor: &Entity<Editor>, fold: Fold) {
        self.desks.clear();
        self.desk(editor, 0.);
        self.way = Some(tab);
        self.turning = false;
        self.fold = Some(Rc::new(fold));
        self.browser = false;
        self.travel = motion::Slide::rest(if self.home { 0. } else { 1. });
    }

    pub fn go(&mut self, home: bool, cx: &mut App) {
        self.home = home;
        self.open_to(!home, cx);
    }

    pub fn browsing(&self) -> bool {
        self.way.is_none() && self.fold.is_some()
    }

    pub fn browse(&mut self, show: bool, cx: &mut App) {
        if self.browser != show {
            self.browser = show;
            self.fold.get_or_insert_with(|| Rc::new(Fold::stack(0)));
            self.open_to(show, cx);
        }
    }

    fn open_to(&mut self, show: bool, cx: &mut App) {
        let from = self.part();
        let to = if show { 1. } else { 0. };
        let span = motion::span((500. * (to - from).abs()).round() as u64);
        self.travel = motion::Slide::new(from, to, span, self.clock.time);
        self.set_out(cx);
    }

    pub fn part(&self) -> f32 {
        self.travel.linear(self.clock.time)
    }

    pub fn turn(
        &mut self,
        to: &Entity<Editor>,
        tab: usize,
        goal: [f32; 2],
        side: f32,
        cx: &mut App,
    ) {
        let now = self.clock.time;
        self.home = false;
        self.turning = true;
        self.way = Some(tab);
        self.travel = motion::Slide::rest(1.);
        self.fold = None;
        let outer = self.desks.iter().map(|desk| desk.x);
        let outer = outer.max_by(|a, b| (a.end() * side).total_cmp(&(b.end() * side)));
        let beside = outer.map_or(Glide::rest(side), |outer| outer.beside(side));
        let known = self.desks.iter().any(|desk| desk.editor == *to);
        let own = self.desk(to, 0.);
        if !known {
            own.x = beside;
        }
        let far = own.x.end();
        for desk in &mut self.desks {
            let to = desk.x.end() - far;
            send(&mut desk.x, to, SHORT + 40., 0., now);
        }
        self.point(goal);
        self.set_out(cx);
    }

    pub fn swap(&mut self, old: &Entity<Editor>, new: &Entity<Editor>) {
        for desk in &mut self.desks {
            if desk.editor == *old {
                desk.editor = new.clone();
            }
        }
    }

    pub fn point(&mut self, [left, wide]: [f32; 2]) {
        let now = self.clock.time;
        for (glide, to) in [(&mut self.left, left), (&mut self.wide, wide)] {
            if (glide.end() - to).abs() > 0.01 {
                send(glide, to, SHORT, 0., now);
            }
        }
    }

    pub fn put_leaf(&mut self, [left, wide]: [f32; 2]) {
        (self.left, self.wide) = (Glide::rest(left), Glide::rest(wide));
    }

    fn set_out(&self, cx: &mut App) {
        cx.set_global(Lead(self.moving().then(Instant::now)));
    }

    pub fn lift(&mut self, over: Option<usize>) {
        if self.way.is_some() || !self.home {
            return;
        }
        let rise = self.plan.map_or(0., |plan| plan.rise());
        for (at, lift) in self.lifts.iter_mut().enumerate() {
            let to = if over == Some(at) { rise } else { 0. };
            if lift.end() != to {
                send(lift, to, LIFT, 0., self.clock.time);
            }
        }
    }

    pub fn settle_home(&mut self, ground: &Ground, at_once: bool) {
        let sheet = if ground.bare { -self.high() - 60. } else { 0. };
        self.headed = ground.headed;
        if at_once {
            self.folders = ground.seats.map(Glide::rest);
            self.lifts = [Glide::rest(0.); 2];
            self.sheet = Glide::rest(sheet);
            return;
        }
        let now = self.clock.time;
        for (folder, to) in self.folders.iter_mut().zip(ground.seats) {
            if folder.end() != to {
                send(folder, to, LONG, 0., now);
            }
        }
        if self.way.is_none() && self.sheet.end() != sheet {
            send(&mut self.sheet, sheet, LONG, 0., now);
        }
    }

    pub fn end(&mut self, cx: &mut App) -> bool {
        cx.set_global(Lead(None));
        self.clock.stop();
        self.turning = false;
        self.fold = None;
        if self.home {
            self.desks.clear();
        } else {
            self.desks.retain(|desk| desk.x.end() == 0.);
        }
        self.way.take().is_some()
    }

    pub fn settle(&mut self, front: Option<&Entity<Editor>>, cx: &mut App) {
        self.clock.time += LONGEST * 2;
        self.travel = motion::Slide::rest(if front.is_some() || self.browser {
            1.
        } else {
            0.
        });
        self.home = front.is_none();
        self.desks.clear();
        if let Some(front) = front {
            self.desk(front, 0.);
        }
        self.end(cx);
    }

    pub fn desks(&self) -> Vec<Seen> {
        let wide = f32::from(self.view.width);
        let desks = self.desks.iter().map(|desk| {
            let x = desk.x.at(self.clock.time);
            Seen {
                editor: desk.editor.clone(),
                by: pos(x * wide, 0.),
                clear: 1. - x.abs().min(1.),
            }
        });
        desks.collect()
    }

    pub fn pose(&self) -> Pose {
        let at = |glide: &Glide| glide.at(self.clock.time);
        let sheet = at(&self.sheet);
        let mut edges = self.folders.map(|folder| at(&folder));
        for (edge, lift) in edges.iter_mut().zip(&self.lifts) {
            *edge -= at(lift);
        }
        let left = at(&self.left);
        Pose {
            stage: self.stage(),
            leaf: Leaf {
                from: left,
                till: left + at(&self.wide),
                up: BAR - TALL,
                edge: BAR,
                low: self.high() + 50.,
                lean: LEAN,
                round: ROUND,
            },
            sheet,
            stack: Stack {
                edges,
                page: self.high() + sheet,
            },
            headed: self.headed,
        }
    }
}

pub(super) fn bar_name(view: Size<Pixels>) -> NamePlace {
    NamePlace {
        at: pos(margin(view.width.into()) + 30., name_top()),
        scale: BAR_NAME,
    }
}

pub(super) struct Stood {
    pub child: AnyElement,
    pub frozen: Option<Rc<gpui::FrozenPaint>>,
    pub scale: f32,
    pub by: Pos,
    pub clip: Option<Bounds<Pixels>>,
    pub heard: bool,
}

impl Element for Stood {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let clip = self.clip.unwrap_or(bounds);
        let reach = if self.heard { clip } else { Bounds::default() };
        window.with_placing(self.scale, self.by, reach, |window| {
            self.child.prepaint(window, cx);
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let clip = self.clip.unwrap_or(bounds);
        window.with_placing(self.scale, self.by, clip, |window| {
            if let Some(frozen) = &self.frozen {
                window.paint_frozen(frozen, |window| self.child.paint(window, cx));
            } else {
                self.child.paint(window, cx);
            }
        });
    }
}
