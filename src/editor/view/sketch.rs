use super::{
    cables::strung,
    glimpse::Revisions,
    marks::{Pose, Sheet},
    print::Print,
    *,
};
use crate::editor::{
    catalog::Kinds, ports::Berth, project_preview::Feeds, stash::Cast, workspace::Workspace,
};
use gpui::{App, ContentMask, Entity};
use std::{
    cell::RefCell,
    collections::{BTreeMap, VecDeque},
    sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak},
};

const RATIO: f32 = 1.5;
const CLOSE: f32 = 0.74;
const WHOLE: f32 = 0.86;
const LEGIBLE: f32 = 0.6;
const ASIDE: f32 = 0.2;
const DEEPEST: usize = 8;
const MOST: usize = 24;
const CABLES: usize = 64;
const SLICE: Duration = Duration::from_millis(4);
const LONGEST: Duration = Duration::from_millis(40);

pub struct Matter {
    cast: Cast,
    cards: Vec<(String, Bounds<Pixels>)>,
    best: Vec<usize>,
}

pub struct Plan {
    pub(super) group: bool,
    pub(super) revisions: Revisions,
    mark: u64,
    ready: OnceLock<bool>,
    matter: Mutex<Option<Matter>>,
}

struct Plans {
    known: BTreeMap<u64, Weak<Plan>>,
    asked: VecDeque<Weak<Plan>>,
}

static PLANS: Mutex<Plans> = Mutex::new(Plans {
    known: BTreeMap::new(),
    asked: VecDeque::new(),
});

fn plans() -> MutexGuard<'static, Plans> {
    PLANS.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Plans {
    fn reserve(&mut self, mark: u64, revisions: Revisions, group: bool) -> Arc<Plan> {
        if let Some(plan) = self.known.get(&mark).and_then(Weak::upgrade) {
            return plan;
        }
        let plan = Arc::new(Plan {
            group,
            revisions,
            mark,
            ready: OnceLock::new(),
            matter: Mutex::new(None),
        });
        self.known.retain(|_, plan| plan.strong_count() > 0);
        self.known.insert(mark, Arc::downgrade(&plan));
        plan
    }
}

impl Plan {
    pub fn of(
        mark: u64,
        revisions: Revisions,
        group: bool,
        matter: impl FnOnce() -> Option<Matter>,
    ) -> Option<Arc<Self>> {
        let plan = plans().reserve(mark, revisions, group);
        let ready = plan.ready.get_or_init(|| {
            let Some(matter) = matter() else { return false };
            *plan.matter.lock().unwrap() = Some(matter);
            plans().asked.push_back(Arc::downgrade(&plan));
            true
        });
        ready.then_some(plan)
    }
}

fn area(bounds: Bounds<Pixels>) -> f32 {
    f32::from(bounds.size.width) * f32::from(bounds.size.height)
}

impl Matter {
    pub fn of(workspace: Workspace, kinds: Kinds, faces: &Faces) -> Option<Self> {
        let cast = Cast::sketch(workspace, kinds)?;
        let snapshot = cast.snapshot();
        let mut level = cast.level(None);
        for _ in 0..DEEPEST {
            let [(group, None)] = level[..] else { break };
            match cast.level(Some(group)) {
                inside if inside.is_empty() => break,
                inside => level = inside,
            }
        }
        let ids: Vec<_> = level.iter().map(|(id, _)| *id).collect();
        let feeds = Feeds::of(snapshot, &ids);
        let behind: Vec<_> = (0..ids.len()).map(|card| feeds.behind(card)).collect();
        let most = *behind.iter().max()?;
        let cards = level.into_iter().map(|card| {
            let extent = faces.extent(&snapshot.graph, card);
            (card.0.to_owned(), Bounds::new(cast.corner(card.0), extent))
        });
        let cards: Vec<_> = cards.collect();
        let mut best: Vec<_> = (0..cards.len()).filter(|at| behind[*at] == most).collect();
        best.sort_by(|a, b| area(cards[*b].1).total_cmp(&area(cards[*a].1)));
        best.truncate(MOST);
        Some(Self { cast, cards, best })
    }
}

pub(in crate::editor) struct Sketch {
    frame: Bounds<Pixels>,
    cards: Vec<(Rc<Print>, Pos)>,
    cables: Print,
    replay: RefCell<Option<(Place, gpui::FrozenPaint)>>,
}

#[derive(PartialEq)]
struct Place {
    window: gpui::WindowId,
    scale: f32,
    bounds: Bounds<Pixels>,
    clip: Bounds<Pixels>,
}

struct Making {
    plan: Weak<Plan>,
    mark: u64,
    whole: bool,
    matter: Matter,
    weighed: HashSet<usize>,
    unweighed: Vec<usize>,
    near: Option<Vec<usize>>,
    main: usize,
    frame: Option<Bounds<Pixels>>,
    unlaid: Vec<String>,
    unprinted: Vec<usize>,
    printed: HashSet<usize>,
    prints: Vec<(Rc<Print>, Pos)>,
}

#[derive(Default)]
struct Sketches {
    making: Option<Making>,
    paused: Option<Instant>,
    drawn: HashMap<u64, Drawn>,
}

struct Drawn {
    plan: Weak<Plan>,
    sketch: Rc<Sketch>,
    since: Instant,
}

thread_local! {
    static SKETCHES: RefCell<Sketches> = RefCell::default();
}

pub(super) fn drawn(plan: &Plan) -> Option<(Rc<Sketch>, Instant)> {
    SKETCHES.with_borrow(|all| {
        let drawn = all.drawn.get(&plan.mark)?;
        std::ptr::eq(drawn.plan.as_ptr(), plan).then(|| (drawn.sketch.clone(), drawn.since))
    })
}

pub(in crate::editor) fn wanted() -> bool {
    SKETCHES.with_borrow(|all| all.making.is_some()) || !plans().asked.is_empty()
}

pub(in crate::editor) fn draw_some(home: &Entity<Editor>, window: &mut Window, cx: &mut App) {
    let start = Instant::now();
    let text = gpui::TextStyleRefinement {
        font_size: Some(px(14.).into()),
        color: Some(rgb(palette::CHALK).into()),
        ..Default::default()
    };
    let paused = SKETCHES.with_borrow_mut(|all| all.paused.take());
    let slice = paused.map_or(SLICE, |at| ((start - at) / 2).clamp(SLICE, LONGEST));
    while start.elapsed() < slice {
        let making = SKETCHES.with_borrow_mut(|all| all.making.take());
        let Some(mut making) = making.or_else(|| Making::next(home, cx)) else {
            return;
        };
        let made =
            window.with_text_style(Some(text.clone()), |window| making.go_on(home, window, cx));
        SKETCHES.with_borrow_mut(|all| match made {
            None => all.making = Some(making),
            Some(sketch) => {
                all.drawn.retain(|_, drawn| drawn.plan.strong_count() > 0);
                let drawn = Drawn {
                    plan: making.plan,
                    sketch: Rc::new(sketch),
                    since: Instant::now(),
                };
                all.drawn.insert(making.mark, drawn);
            }
        });
    }
    SKETCHES.with_borrow_mut(|all| all.paused = Some(Instant::now()));
}

fn framed(main: Bounds<Pixels>, all: Bounds<Pixels>, legible: f32) -> Bounds<Pixels> {
    let room = |bounds: Bounds<Pixels>, share: f32| {
        let [wide, high] = [bounds.size.width, bounds.size.height].map(f32::from);
        (wide / RATIO).max(high) / share
    };
    let (close, whole) = (room(main, CLOSE), room(all, WHOLE));
    let (center, high) = if whole * legible <= close {
        (all.center(), whole)
    } else {
        (main.center(), close)
    };
    Bounds::centered_at(center, size(px(high * RATIO), px(high)))
}

impl Making {
    fn next(home: &Entity<Editor>, cx: &App) -> Option<Self> {
        loop {
            let plan = plans().asked.pop_front()?;
            let Some(own) = plan.upgrade() else { continue };
            let matter = own.matter.lock().ok().and_then(|mut matter| matter.take());
            let Some(mut matter) = matter else { continue };
            matter.cast.dress(home.read(cx));
            return Some(Self {
                plan,
                mark: own.mark,
                whole: own.group,
                weighed: HashSet::new(),
                unweighed: matter.best.clone(),
                near: None,
                main: 0,
                frame: None,
                unlaid: vec![],
                unprinted: vec![],
                printed: HashSet::new(),
                prints: vec![],
                matter,
            });
        }
    }

    fn go_on(
        &mut self,
        home: &Entity<Editor>,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Sketch> {
        if let Some(card) = self.unweighed.pop() {
            self.weigh(card, home, window, cx);
        } else if self.near.is_none() {
            self.choose();
        } else if self.frame.is_none() {
            self.stand_back();
        } else if let Some(part) = self.unlaid.pop() {
            let cast = &mut self.matter.cast;
            home.update(cx, |home, cx| home.measure_cast(cast, &part, window, cx));
        } else if let Some(card) = self.unprinted.pop() {
            self.print(card, home, window, cx);
        } else if let Some(frame) = self.frame {
            return Some(self.finish(frame, window));
        }
        None
    }

    fn weigh(&mut self, card: usize, home: &Entity<Editor>, window: &mut Window, cx: &mut App) {
        let Matter { cast, cards, .. } = &mut self.matter;
        let (id, bounds) = &mut cards[card];
        home.update(cx, |home, cx| home.measure_cast(cast, id, window, cx));
        bounds.size = cast.extent(id).unwrap_or(bounds.size);
        self.weighed.insert(card);
    }

    fn frame(&self) -> Bounds<Pixels> {
        let cards = self.matter.cards.iter().map(|(_, bounds)| *bounds);
        let main = self.matter.cards[self.main].1;
        let all = cards.reduce(|a, b| a.union(&b)).unwrap_or(main);
        framed(main, all, if self.whole { 0. } else { LEGIBLE })
    }

    fn choose(&mut self) {
        let Matter { cards, best, .. } = &self.matter;
        let larger = |a: &&usize, b: &&usize| area(cards[**a].1).total_cmp(&area(cards[**b].1));
        self.main = best.iter().max_by(larger).copied().unwrap_or(0);
        let room = around(self.frame());
        let most = if self.whole { CABLES } else { MOST };
        let few = cards.len() <= most;
        let near = (0..cards.len()).filter(|card| few || cards[*card].1.intersects(&room));
        let mut near: Vec<_> = near.collect();
        let middle = cards[self.main].1.center();
        near.sort_by_cached_key(|card| {
            let by = cards[*card].1.center() - middle;
            f32::from(by.x).hypot(by.y.into()) as u32
        });
        near.truncate(most);
        let unweighed = near.iter().filter(|card| !self.weighed.contains(card));
        self.unweighed = unweighed.copied().collect();
        self.near = Some(near);
    }

    fn stand_back(&mut self) {
        let frame = self.frame();
        let Matter { cast, cards, .. } = &self.matter;
        let room = around(frame);
        let near = self.near.iter().flatten().copied();
        let mut near: Vec<_> = near
            .filter(|card| cards[*card].1.intersects(&room))
            .collect();
        near.sort_by(|a, b| b.cmp(a));
        let parts = near.iter().flat_map(|card| cast.parts(&cards[*card].0));
        self.unlaid = parts.collect();
        (self.unprinted, self.frame) = (near, Some(frame));
    }

    fn print(&mut self, card: usize, home: &Entity<Editor>, window: &mut Window, cx: &mut App) {
        let Matter { cast, cards, .. } = &mut self.matter;
        let (id, bounds) = &cards[card];
        let part = Bounds::new(Pos::default(), bounds.size);
        let mut print = |cut: Cut<'_>| {
            Print::new(bounds.size, 1., window, cx, |cx| {
                let card = home.update(cx, |home, cx| {
                    home.at_scale(1., |home| cast.play(home, |home| home.stocked(id, cut, cx)))
                });
                Some(cards::place(card??, part))
            })
        };
        let print = print(Cut::Whole).or_else(|| print(Cut::Case));
        let corner = self.frame.map_or(Pos::default(), |frame| frame.origin);
        if let Some(print) = print {
            self.prints.push((Rc::new(print), bounds.origin - corner));
            self.printed.insert(card);
        }
    }

    fn finish(&mut self, frame: Bounds<Pixels>, window: &mut Window) -> Sketch {
        let Matter { cast, cards, .. } = &self.matter;
        let room = around(frame);
        let cards = cards.iter().enumerate();
        let cards =
            cards.filter(|(at, card)| self.printed.contains(at) || !card.1.intersects(&room));
        let cards = cards.map(|(_, (id, bounds))| (&**id, *bounds));
        let mut cables = cast.cables(&cards.collect());
        cables.retain(|ends| {
            let [a, b] = ends.map(|end| end.at);
            Bounds::from_corners(a.min(&b), a.max(&b)).intersects(&room)
        });
        let far = |ends: &[Berth; 2]| !ends.iter().any(|end| room.contains(&end.at));
        cables.sort_by_key(far);
        cables.truncate(CABLES);
        let by = Pos::default() - frame.origin;
        Sketch {
            frame,
            cards: std::mem::take(&mut self.prints),
            cables: Print::of(Sheet::drawn(window, |pen| strung(&cables, by, pen))),
            replay: RefCell::default(),
        }
    }
}

fn around(frame: Bounds<Pixels>) -> Bounds<Pixels> {
    frame.dilate(frame.size.width * ASIDE)
}

impl Sketch {
    pub(super) fn paint(&self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        if window.element_opacity() != 1. {
            return self.draw(bounds, window, cx);
        }
        let place = Place {
            window: window.window_handle().window_id(),
            scale: window.scale_factor(),
            bounds,
            clip: window.content_mask().bounds.intersect(&bounds),
        };
        let mut replay = self.replay.borrow_mut();
        let paint = match replay.as_mut() {
            Some((previous, paint)) if *previous == place => paint,
            _ => &mut replay.insert((place, gpui::FrozenPaint::default())).1,
        };
        window.paint_frozen(paint, |window| self.draw(bounds, window, cx));
    }

    fn draw(&self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        let share = |own: Pixels, frame: Pixels| own / frame;
        let scale = share(bounds.size.width, self.frame.size.width)
            .min(share(bounds.size.height, self.frame.size.height));
        if scale <= 0. {
            return;
        }
        let shown = self.frame.size.map(|v| v * scale);
        let corner = bounds.center() - point(shown.width / 2., shown.height / 2.);
        let pose = Pose {
            scale,
            legend: layout::PRINT.opacity(scale),
            ..Pose::STILL
        };
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            let pan = corner - self.frame.origin * scale - bounds.origin;
            paper::paint(pan, scale, false, bounds, window);
            for (card, at) in &self.cards {
                card.paint(corner + *at * scale, pose, window, cx);
            }
            self.cables.paint(corner, pose, window, cx);
        });
    }
}
