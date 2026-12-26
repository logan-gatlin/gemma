use super::{
    BAR, Editor, Pos,
    motion::{self, Clock, Glide},
    pos,
    view::{
        files::{BAR_NAME, NamePlace, Plan, Stack, margin, name_top},
        leaf::Leaf,
        look::{Face, Look},
    },
};
use gpui::{
    AnyElement, App, Bounds, Element, ElementId, Entity, Global, GlobalElementId,
    InspectorElementId, LayoutId, Pixels, Size, Window,
};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

pub(super) const FRAME: Duration = Duration::from_millis(16);
const LONGEST: Duration = Duration::from_secs(1);
pub(super) const LONG: f32 = 480.;
pub(super) const SHORT: f32 = 260.;
const LIFT: f32 = 200.;
const DELAY: f32 = 40.;
const TALL: f32 = 41.;
const LEAN: f32 = 5.;
const ROUND: f32 = 9.;
const WIDER: f32 = 14.;
const HIDDEN: f32 = -BAR - 4.;

struct Lead(Option<Instant>);

impl Global for Lead {}

pub(super) fn lead(cx: &App) -> bool {
    let since = cx.try_global::<Lead>().and_then(|lead| lead.0);
    since.is_some_and(|since| since.elapsed() < LONGEST)
}

pub(super) struct Line {
    pub cut: f32,
    pub slot: [f32; 2],
    pub look: Look,
}

pub(super) enum Place {
    Line(Line),
    Folder(usize, Look),
}

pub(super) struct Trip {
    pub tab: usize,
    pub path: PathBuf,
    pub place: Place,
    pub goal: [f32; 2],
    pub face: Face,
    pub tint: u32,
}

pub(super) struct Ground {
    pub plan: Plan,
    pub seats: [f32; 3],
    pub bare: bool,
    pub headed: bool,
    pub tops: Vec<(PathBuf, f32)>,
}

struct Flight {
    tab: usize,
    path: PathBuf,
    from: Look,
    to: Look,
    face: Face,
    tint: u32,
    along: Glide,
    side: Glide,
}

struct Desk {
    editor: Entity<Editor>,
    x: Glide,
    y: Glide,
}

struct Way {
    tab: usize,
    path: PathBuf,
    folder: Option<usize>,
    slot: [f32; 2],
    cut: f32,
    start: f32,
    seats: [f32; 3],
    turned: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Stage {
    Home,
    Way,
    Work,
}

pub(super) struct Seen {
    pub editor: Entity<Editor>,
    pub by: Pos,
    pub clear: f32,
}

pub(super) struct Flown {
    pub look: Look,
    pub face: Face,
    pub tint: u32,
}

pub(super) struct Pose {
    pub stage: Stage,
    pub shifts: HashMap<PathBuf, f32>,
    pub flown: Vec<PathBuf>,
    pub leaf: Leaf,
    pub slid: f32,
    pub near: f32,
    pub high: f32,
    pub under: bool,
    pub drum: f32,
    pub top: f32,
    pub sheet: f32,
    pub stack: Stack,
    pub name: Option<NamePlace>,
    pub line: f32,
    pub shows: bool,
    pub flies: bool,
}

pub(super) struct Ways {
    edge: Glide,
    low: Glide,
    left: Glide,
    wide: Glide,
    high: Glide,
    grow: Glide,
    lean: Glide,
    round: Glide,
    drum: Glide,
    top: Glide,
    word: Glide,
    fine: Glide,
    sheet: Glide,
    folders: [Glide; 3],
    lifts: [Glide; 2],
    shifts: HashMap<PathBuf, Glide>,
    seats: HashMap<usize, [Glide; 2]>,
    flights: Vec<Flight>,
    desks: Vec<Desk>,
    way: Option<Way>,
    home: bool,
    printed: bool,
    lined: bool,
    under: bool,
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

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

impl Ways {
    pub fn new(front: &Entity<Editor>, cx: &App) -> Self {
        let home = front.read(cx).at_home();
        let rest = Glide::rest;
        let mut ways = Self {
            edge: rest(BAR),
            low: rest(BAR),
            left: rest(0.),
            wide: rest(0.),
            high: rest(TALL),
            grow: rest(1.),
            lean: rest(LEAN),
            round: rest(ROUND),
            drum: rest(f32::from(u8::from(!home))),
            top: rest(0.),
            word: rest(1.),
            fine: rest(1.),
            sheet: rest(0.),
            folders: [rest(0.); 3],
            lifts: [rest(0.); 2],
            shifts: HashMap::new(),
            seats: HashMap::new(),
            flights: vec![],
            desks: vec![],
            way: None,
            home,
            printed: false,
            lined: false,
            under: false,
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
                y: Glide::rest(0.),
            });
            self.desks.len() - 1
        });
        &mut self.desks[at]
    }

    pub fn tick(&mut self, now: Instant) {
        let moves = self.moving();
        self.clock.tick(now, moves);
    }

    fn glides(&self) -> impl Iterator<Item = &Glide> {
        let own = [
            &self.edge,
            &self.low,
            &self.left,
            &self.wide,
            &self.high,
            &self.grow,
            &self.lean,
            &self.round,
            &self.drum,
            &self.top,
            &self.word,
            &self.fine,
            &self.sheet,
        ];
        let flights = self.flights.iter();
        own.into_iter()
            .chain(&self.folders)
            .chain(&self.lifts)
            .chain(self.shifts.values())
            .chain(self.seats.values().flatten())
            .chain(flights.flat_map(|flight| [&flight.along, &flight.side]))
            .chain(self.desks.iter().flat_map(|desk| [&desk.x, &desk.y]))
    }

    pub fn moving(&self) -> bool {
        let mut glides = self.glides();
        glides.any(|glide| glide.moving(self.clock.time))
    }

    pub fn open(&self) -> bool {
        self.way.is_some()
    }

    pub fn turns(&self) -> bool {
        self.way.as_ref().is_some_and(|way| way.turned)
    }

    pub fn emerges(&self) -> bool {
        self.turns() && self.edge.moving(self.clock.time)
    }

    pub fn tab(&self) -> Option<usize> {
        self.way.as_ref().map(|way| way.tab)
    }

    pub fn returns(&self, tab: usize) -> bool {
        let way = self.way.as_ref();
        way.is_some_and(|way| way.tab == tab && !way.turned)
    }

    pub fn goal(&self) -> [f32; 2] {
        [self.left.end(), self.wide.end()]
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

    fn gapes(&self) -> bool {
        self.low.at(self.clock.time) - self.edge.at(self.clock.time) > 1.
    }

    pub fn stage(&self) -> Stage {
        match self.way {
            Some(_) => Stage::Way,
            None if self.home => Stage::Home,
            None => Stage::Work,
        }
    }

    pub fn fit(&mut self, view: Size<Pixels>, plan: Option<Plan>) -> bool {
        let fits = self.view == view && (plan.is_none() || self.plan == plan);
        self.view = view;
        self.plan = plan.or(self.plan);
        if !fits && !self.home && self.way.is_none() {
            self.low = Glide::rest(self.high() + 50.);
        }
        !fits
    }

    pub fn launch(&mut self, to: &Entity<Editor>, trip: Trip, ground: &Ground, cx: &mut App) {
        let (now, high) = (self.clock.time, self.high());
        let anew = !self.gapes();
        let [left, wide] = trip.goal;
        let (cut, slot, folder, look) = match trip.place {
            Place::Line(line) => (line.cut, line.slot, None, line.look),
            Place::Folder(which, look) => {
                let tab = ground.plan.tabs[which];
                (0., [tab.from, tab.till - tab.from], Some(which), look)
            }
        };
        let mut way = Way {
            tab: trip.tab,
            path: trip.path.clone(),
            folder,
            slot,
            cut,
            start: self.edge.at(now),
            seats: self.folders.map(|folder| folder.end()),
            turned: false,
        };
        let rest = Glide::rest;
        self.home = false;
        if anew {
            self.lined = folder.is_none();
            self.printed = folder.is_some();
            self.under = folder == Some(1);
            if let Some(which) = folder {
                let lift = self.lifts.get(which).map_or(0., |lift| lift.at(now));
                way.cut = self.folders[which].at(now) - lift;
                self.low = rest(high + 80.);
                self.high = rest(ground.plan.tall);
                self.lean = rest(ground.plan.lean());
                self.round = rest(ground.plan.round());
                self.grow = rest(1.);
            } else {
                self.low = rest(way.cut);
                self.high = rest(TALL);
                self.lean = rest(0.);
                self.round = rest(WIDER);
                self.grow = rest(0.);
            }
            self.edge = rest(way.cut);
            (self.left, self.wide) = (rest(slot[0]), rest(slot[1]));
            way.start = way.cut;
        } else if folder.is_some() {
            way.cut = self.low.at(now);
            way.folder = None;
        }
        let end = look.in_tab(left, wide);
        match self
            .flights
            .iter_mut()
            .find(|flight| flight.tab == trip.tab)
        {
            Some(flight) => flight.to = end,
            None => self.flights.push(Flight {
                tab: trip.tab,
                path: trip.path,
                from: look,
                to: end,
                face: trip.face,
                tint: trip.tint,
                along: rest(0.),
                side: rest(0.),
            }),
        }
        let climbs = way.folder.is_some() && self.sheet.at(now) < 0.;
        self.way = Some(way);
        self.desks.retain(|desk| desk.editor == *to);
        let desk = self.desk(to, 0.);
        desk.x = rest(0.);
        if climbs {
            desk.y = rest(high * 0.5);
            send(&mut desk.y, 0., LONG, 30., now);
        }
        self.rise(trip.goal, ground);
        self.set_out(cx);
    }

    fn rise(&mut self, [left, wide]: [f32; 2], ground: &Ground) {
        let Some(way) = &self.way else { return };
        let (now, high, cut) = (self.clock.time, self.high(), way.cut);
        let from_folder = way.folder.is_some();
        let own = self.flights.iter().find(|flight| flight.tab == way.tab);
        let start = own.map_or(0., |flight| flight.from.picture.left().into());
        let eager = from_folder || left > start;
        let below = if from_folder { high + 80. } else { high + 50. };
        let [file, new, _] = self.folders.map(|folder| folder.at(now));
        let down = if from_folder {
            high + 2. * ground.plan.tall - file.min(new)
        } else {
            below - cut
        };
        let place = way.seats;
        let sunk = down.max(high + 30. + ground.plan.tall - place[0].min(place[1]));
        let swift = if from_folder || !eager {
            LONG
        } else {
            LONG * 0.7
        };
        let pull = if eager { LONG } else { LONG * 0.8 };
        let late = if eager { 0. } else { DELAY };
        send(&mut self.edge, BAR, pull, 0., now);
        send(&mut self.low, below, LONG, 0., now);
        send(&mut self.left, left, swift, late, now);
        send(&mut self.wide, wide, pull, 0., now);
        send(&mut self.high, TALL, LONG, 0., now);
        send(&mut self.grow, 1., LONG * 0.3, 0., now);
        send(&mut self.lean, LEAN, LONG, 0., now);
        send(&mut self.round, ROUND, LONG, 0., now);
        send(&mut self.drum, 1., LONG, 0., now);
        send(&mut self.top, 0., LONG * 0.7, 0., now);
        send(&mut self.word, 1., LONG * 0.87, LONG * 0.13, now);
        send(&mut self.fine, 1., LONG * 0.35, 0., now);
        for (at, folder) in self.folders.iter_mut().enumerate() {
            if at > 0 || !self.under {
                send(folder, place[at] + sunk, LONG, 0., now);
            }
        }
        if !from_folder {
            for (path, top) in &ground.tops {
                let above = *top < cut;
                let to = match above {
                    _ if *path == way.path => 0.,
                    true => BAR - cut,
                    false => below - cut,
                };
                let span = if above { LONG * 0.5 } else { LONG };
                let shift = self.shifts.entry(path.clone());
                send(shift.or_insert(Glide::rest(0.)), to, span, 0., now);
            }
        }
        let tab = way.tab;
        let own = self.flights.iter_mut().find(|flight| flight.tab == tab);
        if let Some(flight) = own {
            send(&mut flight.along, 1., pull, 0., now);
            send(&mut flight.side, 1., swift, late, now);
        }
        self.let_down();
    }

    fn let_down(&mut self) {
        for lift in &mut self.lifts {
            send(lift, 0., LONG, 0., self.clock.time);
        }
    }

    pub fn back(&mut self, trip: Option<Trip>, ground: &Ground, cx: &mut App) {
        self.home = true;
        if let Some(trip) = trip {
            self.leave(trip, ground);
        }
        self.fall(ground);
        self.set_out(cx);
    }

    fn leave(&mut self, trip: Trip, ground: &Ground) {
        let (now, high, rest) = (self.clock.time, self.high(), Glide::rest);
        let low = self.low.at(now).max(high + 50.);
        self.shifts.clear();
        self.flights.clear();
        (self.edge, self.low) = (rest(BAR), rest(low));
        let place = ground.seats;
        let end = |look: &Look| look.in_tab(trip.goal[0], trip.goal[1]);
        let (way, from, to) = match trip.place {
            Place::Line(line) => {
                let down = low - line.cut;
                (self.lined, self.printed, self.under) = (true, false, false);
                self.sheet = rest(0.);
                self.grow = rest(1.);
                self.folders = [0, 1, 2].map(|at| {
                    let by = if at < 2 { down } else { 0. };
                    rest(place[at] + by)
                });
                for (path, top) in &ground.tops {
                    let by = match *top < line.cut {
                        _ if *path == trip.path => 0.,
                        true => BAR - line.cut,
                        false => down,
                    };
                    self.shifts.insert(path.clone(), rest(by));
                }
                let way = (None, line.slot, line.cut);
                let to = end(&line.look);
                (way, line.look, to)
            }
            Place::Folder(which, look) => {
                let tab = ground.plan.tabs[which];
                let down = high + 2. * ground.plan.tall - place[1];
                (self.lined, self.printed, self.under) = (false, true, which == 1);
                self.sheet = rest(if ground.bare { -high - 60. } else { 0. });
                self.folders = [0, 1, 2].map(|at| {
                    let by = if at == 0 && which == 1 { 0. } else { down };
                    rest(place[at] + by)
                });
                let way = (Some(which), [tab.from, tab.till - tab.from], place[which]);
                let to = end(&look);
                (way, look, to)
            }
        };
        let (folder, slot, cut) = way;
        self.way = Some(Way {
            tab: trip.tab,
            path: trip.path.clone(),
            folder,
            slot,
            cut,
            start: cut,
            seats: place,
            turned: false,
        });
        self.flights.push(Flight {
            tab: trip.tab,
            path: trip.path,
            from,
            to,
            face: trip.face,
            tint: trip.tint,
            along: rest(1.),
            side: rest(1.),
        });
    }

    fn fall(&mut self, ground: &Ground) {
        let Some(way) = &self.way else { return };
        let (now, high, place) = (self.clock.time, self.high(), ground.seats);
        let [left, wide] = way.slot;
        let line = way.folder.is_none();
        let swift = if line { LONG * 0.78 } else { LONG };
        let low = if line { way.cut } else { high + 80. };
        send(&mut self.edge, way.cut, swift, 0., now);
        send(&mut self.low, low, swift, 0., now);
        send(&mut self.left, left, LONG, 0., now);
        send(&mut self.wide, wide, swift, 0., now);
        if line {
            send(&mut self.high, 0., LONG, 0., now);
            send(&mut self.grow, 0., LONG * 0.3, 0., now);
        } else {
            send(&mut self.high, ground.plan.tall, LONG, 0., now);
        }
        let (lean, round) = match line {
            true => (0., WIDER),
            false => (ground.plan.lean(), ground.plan.round()),
        };
        send(&mut self.lean, lean, LONG, 0., now);
        send(&mut self.round, round, LONG, 0., now);
        send(&mut self.drum, 0., LONG * 0.5, 0., now);
        self.go_word(ground.headed);
        for (folder, to) in self.folders.iter_mut().zip(place) {
            send(folder, to, swift, 0., now);
        }
        for shift in self.shifts.values_mut() {
            send(shift, 0., swift, 0., now);
        }
        for flight in &mut self.flights {
            send(&mut flight.along, 0., swift, 0., now);
            send(&mut flight.side, 0., LONG, 0., now);
        }
        self.let_down();
    }

    fn go_word(&mut self, headed: bool) {
        let now = self.clock.time;
        let (top, word, fine) = match headed {
            true => ((0., 1.), (1., 0.87, 0.13), (1., 0.35, 0.)),
            false => ((HIDDEN, 1.), (0., 0.62, 0.), (0., 0.72, 0.28)),
        };
        send(&mut self.top, top.0, LONG * top.1, 0., now);
        send(&mut self.word, word.0, LONG * word.1, LONG * word.2, now);
        send(&mut self.fine, fine.0, LONG * fine.1, LONG * fine.2, now);
    }

    pub fn turn(
        &mut self,
        to: &Entity<Editor>,
        (tab, path): (usize, PathBuf),
        goal: [f32; 2],
        side: f32,
        cx: &mut App,
    ) {
        let now = self.clock.time;
        self.home = false;
        if self.lined {
            let leaf = self.leaf();
            self.lined = false;
            self.high = Glide::rest(leaf.edge - leaf.up);
            send(&mut self.high, TALL, SHORT, 0., now);
        }
        self.way = Some(Way {
            tab,
            path,
            folder: None,
            slot: goal,
            cut: 0.,
            start: BAR,
            seats: self.folders.map(|folder| folder.end()),
            turned: true,
        });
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

    pub fn emerge(
        &mut self,
        to: &Entity<Editor>,
        (tab, path): (usize, PathBuf),
        goal: [f32; 2],
        edge: f32,
        cx: &mut App,
    ) {
        let (now, rest) = (self.clock.time, Glide::rest);
        let sunk = self.high() * 2.;
        self.home = false;
        self.rest();
        self.desks.clear();
        self.desk(to, 0.);
        self.folders = [rest(sunk); 3];
        self.edge = rest(edge + TALL);
        send(&mut self.edge, BAR, LONG, 0., now);
        self.drum = rest(0.);
        send(&mut self.drum, 1., LONG, 0., now);
        self.put_leaf(goal);
        self.way = Some(Way {
            tab,
            path,
            folder: None,
            slot: goal,
            cut: 0.,
            start: BAR,
            seats: self.folders.map(|folder| folder.end()),
            turned: true,
        });
        self.set_out(cx);
    }

    pub fn swap(&mut self, old: &Entity<Editor>, new: &Entity<Editor>) {
        for desk in &mut self.desks {
            if desk.editor == *old {
                desk.editor = new.clone();
            }
        }
    }

    pub fn renamed(&mut self, former: &Path, new: &Path) {
        let flights = self.flights.iter_mut().map(|flight| &mut flight.path);
        let own = self.way.iter_mut().map(|way| &mut way.path);
        for path in flights.chain(own).filter(|path| **path == former) {
            *path = new.to_owned();
        }
        if let Some(shift) = self.shifts.remove(former) {
            self.shifts.insert(new.to_owned(), shift);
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
        if at_once {
            let rest = Glide::rest;
            let there = f32::from(u8::from(ground.headed));
            self.folders = ground.seats.map(rest);
            self.lifts = [rest(0.); 2];
            self.sheet = rest(sheet);
            self.top = rest(if ground.headed { 0. } else { HIDDEN });
            (self.word, self.fine) = (rest(there), rest(there));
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
        if (self.word.end() == 1.) != ground.headed {
            self.go_word(ground.headed);
        }
    }

    pub fn end(&mut self, cx: &mut App) -> bool {
        cx.set_global(Lead(None));
        self.clock.stop();
        let ended = self.way.take().is_some();
        if ended {
            self.rest();
        }
        ended
    }

    fn rest(&mut self) {
        let rest = Glide::rest;
        self.flights.clear();
        self.shifts.clear();
        (self.printed, self.lined, self.under) = (false, false, false);
        (self.edge, self.grow) = (rest(BAR), rest(1.));
        if self.home {
            self.low = rest(BAR);
            self.desks.clear();
        } else {
            self.low = rest(self.high() + 50.);
            (self.lean, self.round, self.high) = (rest(LEAN), rest(ROUND), rest(TALL));
            self.drum = rest(1.);
            self.sheet = rest(0.);
            (self.top, self.word, self.fine) = (rest(0.), rest(1.), rest(1.));
            self.desks.retain(|desk| desk.x.end() == 0.);
        }
    }

    pub fn settle(&mut self, front: Option<&Entity<Editor>>, cx: &mut App) {
        self.clock.time += LONGEST * 2;
        self.way = None;
        self.end(cx);
        self.home = front.is_none();
        self.desks.clear();
        if let Some(front) = front {
            self.desk(front, 0.);
        }
        self.drum = Glide::rest(f32::from(u8::from(!self.home)));
        self.rest();
    }

    pub fn desks(&self) -> Vec<Seen> {
        let slid = self.slid();
        let wide = f32::from(self.view.width);
        let desks = self.desks.iter().map(|desk| {
            let x = desk.x.at(self.clock.time);
            Seen {
                editor: desk.editor.clone(),
                by: pos(x * wide, slid + desk.y.at(self.clock.time)),
                clear: 1. - x.abs().min(1.),
            }
        });
        desks.collect()
    }

    fn slid(&self) -> f32 {
        if self.printed {
            self.edge.at(self.clock.time) - BAR
        } else {
            0.
        }
    }

    fn shift(&self, path: &Path) -> f32 {
        let shift = self.shifts.get(path);
        shift.map_or(0., |shift| shift.at(self.clock.time))
    }

    fn shifts(&self) -> HashMap<PathBuf, f32> {
        let shifts = self.shifts.iter();
        shifts
            .map(|(path, by)| (path.clone(), by.at(self.clock.time)))
            .collect()
    }

    pub fn flights(&self) -> Vec<Flown> {
        let flights = self.flights.iter().map(|flight| {
            let (along, side) = (
                flight.along.at(self.clock.time),
                flight.side.at(self.clock.time),
            );
            let lift = self.shift(&flight.path);
            Flown {
                look: flight.from.between(&flight.to, along, side, lift),
                face: flight.face.clone(),
                tint: flight.tint,
            }
        });
        flights.collect()
    }

    pub fn flies(&self, tab: usize) -> bool {
        self.flights.iter().any(|flight| flight.tab == tab)
    }

    fn leaf(&self) -> Leaf {
        let at = |glide: &Glide| glide.at(self.clock.time);
        let edge = at(&self.edge);
        let way = self.way.as_ref();
        let main = way.filter(|_| self.lined).and_then(|way| {
            let flight = self.flights.iter().find(|flight| flight.tab == way.tab)?;
            let along = at(&flight.along);
            let top = |look: &Look| f32::from(look.picture.top());
            let lift = self.shift(&flight.path) * (1. - along);
            let own = mix(top(&flight.from), top(&flight.to), along) + lift;
            Some(own - mix(WIDER, 5., along))
        });
        let up = match main {
            Some(top) => edge.min(mix(edge, top, at(&self.grow))),
            None => edge - at(&self.high),
        };
        let left = at(&self.left);
        Leaf {
            from: left,
            till: left + at(&self.wide),
            up,
            edge,
            low: at(&self.low),
            lean: at(&self.lean),
            round: at(&self.round),
        }
    }

    pub fn pose(&self) -> Pose {
        let at = |glide: &Glide| glide.at(self.clock.time);
        let (leaf, high) = (self.leaf(), self.high());
        let (edge, way) = (leaf.edge, self.way.as_ref());
        let shows = way.is_some_and(|way| {
            let gapes = [&self.edge, &self.low, &self.top];
            !way.turned || gapes.into_iter().any(|glide| glide.moving(self.clock.time))
        });
        let start = way.map_or(BAR, |way| way.start);
        let far = (edge - BAR) / (start - BAR).max(1.);
        let sheet = at(&self.sheet);
        let mut edges = self.folders.map(|folder| folder.at(self.clock.time));
        for (edge, lift) in edges.iter_mut().zip(&self.lifts) {
            *edge -= at(lift);
        }
        let (word, fine) = (at(&self.word), at(&self.fine));
        let name = self.plan.filter(|_| word < 1. || fine < 1.).map(|plan| {
            let (cover, place) = (plan.name(), bar_name(self.view));
            let [from, to] = [cover.at, place.at].map(|at| at.map(f32::from));
            NamePlace {
                at: pos(mix(from.x, to.x, fine), mix(from.y, to.y, word)),
                scale: mix(cover.scale, place.scale, fine),
            }
        });
        let top = at(&self.top);
        let flown = self.flights.iter().map(|flight| flight.path.clone());
        Pose {
            stage: self.stage(),
            shifts: self.shifts(),
            flown: flown.collect(),
            leaf,
            slid: self.slid(),
            near: if self.printed {
                (1. - far * 2.5).max(0.)
            } else {
                1.
            },
            high: if self.printed {
                (far * 1.4).clamp(0., 1.)
            } else {
                0.
            },
            under: self.under,
            drum: at(&self.drum),
            top,
            sheet,
            stack: Stack {
                edges,
                page: high + sheet,
            },
            name,
            line: (top + BAR).max((high + sheet).min(edges[0])).max(0.),
            shows,
            flies: shows || self.word.moving(self.clock.time) || self.fine.moving(self.clock.time),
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
        window.with_placing(1., self.by, reach, |window| {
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
        window.with_placing(1., self.by, clip, |window| {
            self.child.paint(window, cx);
        });
    }
}
