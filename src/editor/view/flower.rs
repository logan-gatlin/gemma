use super::{
    art::{Art, Sheet},
    menu::Choice,
    nine::{Emblem, Heart, ICON, Nine, PHOTO, Stand},
    palette::{
        self, CREAM, Cut, DROP, HEART, INK, LOW, RIM, SIDE_WORD, SMALL_WORD, WORD, ink, share,
    },
    *,
};
use crate::editor::motion::{self, Spring};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

pub(super) const HUB: usize = 4;
pub(super) const TOP: usize = 1;
const SLIM: f32 = 9.4;
const SLIM_WORD: f32 = 9.;
const SLIM_APART: f32 = 80.;
const WORDS_APART: f32 = 72.;
const FARTHEST: f32 = 190.;
const CLEAR: f32 = PI / 4.;
const CLOSE: f32 = PI / 5.1;
const CROWD: usize = 5;
const BESIDE: f32 = 6.;
const BEYOND: f32 = 14.;
const WITHIN: f32 = 4.;
const ROW: f32 = 14.;
const SIDE_ROW: f32 = 13.;
const LEAST_SIDE: f32 = 24.;
const SIDE_LIMIT: f32 = 36.;
const ART: f32 = 34.;

pub(super) const AROUND: [usize; 8] = [5, 8, 7, 6, 3, 0, 1, 2];
const LATE: f32 = 0.014;
const FOLDS: f32 = 0.006;
const LINGER: f32 = 0.06;
const UNDER: f32 = 0.08;
const BUD: f32 = 34.;
const ROWS: [(f32, f32); 4] = [(-30., 16.), (-6., 16.), (8., 34.), (28., 34.)];
const SMALL: f32 = 0.32;
const UNIT: f32 = 100.;
const MOVES: (f32, f32) = (420., 37.);
const SHUTS: (f32, f32) = (1024., 64.);
const FADES: (f32, f32) = (1600., 80.);
const OPENS: (f32, f32) = (520., 32.);
const LIGHTS: (f32, f32) = (620., 33.);

fn place(seat: usize) -> f32 {
    let place = AROUND.iter().position(|at| *at == seat);
    place.unwrap_or_default() as f32
}

fn turned(seat: usize) -> f32 {
    (place(seat) + 2.) % 8.
}

fn late(seat: usize) -> f32 {
    match seat {
        HUB => 0.,
        _ => LATE * turned(seat),
    }
}

fn stays(seat: usize, chosen: Option<usize>) -> f32 {
    match chosen {
        Some(chosen) if chosen == seat => LINGER,
        _ => FOLDS * (7. - turned(seat)),
    }
}

fn far(at: Pos) -> [f32; 2] {
    [f32::from(at.x) / UNIT, f32::from(at.y) / UNIT]
}

pub(super) fn way_of(at: Pos) -> f32 {
    f32::from(at.y).atan2(f32::from(at.x))
}

pub(super) fn toward(way: f32, far: f32) -> Pos {
    let (sin, cos) = way.sin_cos();
    pos(cos * far, sin * far)
}

fn covers(edge: &[Pos], at: Pos) -> bool {
    let ends = edge.iter().zip(edge.iter().cycle().skip(1));
    let crossed = ends.filter(|(a, b)| {
        (a.y > at.y) != (b.y > at.y) && at.x < a.x + (b.x - a.x) * ((at.y - a.y) / (b.y - a.y))
    });
    crossed.count() % 2 == 1
}

fn off(edge: &[Pos], at: Pos) -> f32 {
    let ends = edge.iter().zip(edge.iter().cycle().skip(1));
    let far = ends.map(|(a, b)| {
        let ([x, y], [wide, high]) = (far(at - *a), far(*b - *a));
        let along = (x * wide + y * high) / (wide * wide + high * high).max(1e-9);
        let along = along.clamp(0., 1.);
        UNIT * (x - along * wide).hypot(y - along * high)
    });
    far.fold(f32::INFINITY, f32::min)
}

fn touched(
    stacked: &[usize],
    edge: impl Fn(usize) -> Vec<Pos>,
    at: Pos,
    beside: f32,
) -> Option<usize> {
    let edges: Vec<_> = stacked.iter().map(|seat| (*seat, edge(*seat))).collect();
    let on = edges.iter().rev().find(|(_, edge)| covers(edge, at));
    let near = edges.iter().map(|(seat, edge)| (off(edge, at), *seat));
    let near = near.filter(|(off, _)| *off < beside);
    let near = near.min_by(|a, b| a.0.total_cmp(&b.0));
    on.map(|(seat, _)| *seat).or(near.map(|(_, seat)| seat))
}

fn turn(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

pub(super) fn apart(a: f32, b: f32) -> f32 {
    turn(a, b).abs()
}

#[derive(Clone, Default)]
pub(super) struct Form {
    pub seats: Vec<usize>,
    ring: Vec<usize>,
    slim: [bool; 9],
    fixed: usize,
    longer: [f32; 9],
    counts: [f32; 9],
    ways: [f32; 9],
    words: [Pos; 9],
}

impl Form {
    pub fn of(nine: &Nine, held: Option<(usize, f32)>) -> Self {
        let holds = |seat| held.is_some_and(|(at, _)| at == seat);
        let stand = |seat: usize| nine.stands[seat].or(holds(seat).then_some(Stand::Always));
        Self::with(stand, |seat| nine[seat].is_some() || holds(seat), held)
    }

    pub fn lines(&self) -> usize {
        if self.fixed < 5 { 3 } else { 2 }
    }

    pub fn full() -> Self {
        Self::with(|_| Some(Stand::Always), |_| true, None)
    }

    pub fn ring(there: impl Fn(usize) -> bool) -> Vec<usize> {
        AROUND.into_iter().filter(|seat| there(*seat)).collect()
    }

    fn with(
        stand: impl Fn(usize) -> Option<Stand>,
        there: impl Fn(usize) -> bool,
        held: Option<(usize, f32)>,
    ) -> Self {
        let between = |seat| matches!(stand(seat), Some(Stand::Between(..)));
        let taken = Self::ring(|seat| stand(seat).is_some() && !between(seat));
        let firm = taken.iter().any(|seat| stand(*seat) == Some(Stand::Always));
        let firm = |seat: usize| !firm || stand(seat) == Some(Stand::Always);
        let seats = Self::ring(|seat| taken.contains(&seat) && firm(seat));
        let step = TAU / seats.len().max(1) as f32;
        let top = seats.iter().position(|seat| *seat == TOP);
        let off = |start: f32| -> f32 {
            let ways = seats.iter().enumerate();
            let off = ways.map(|(n, seat)| {
                let way = start + n as f32 * step;
                apart(way, place(*seat) * FRAC_PI_4).powi(2)
            });
            off.sum()
        };
        let starts = (0..seats.len())
            .filter(|n| top.is_none_or(|top| top == *n))
            .map(|n| -FRAC_PI_2 - n as f32 * step)
            .map(|start| (off(start), start));
        let best = starts.reduce(|a, b| if b.0 < a.0 - 0.01 { b } else { a });
        let start = best.map_or(0., |(_, start)| start);
        let mut form = Self {
            seats: Self::ring(there),
            slim: std::array::from_fn(|seat| !firm(seat)),
            fixed: seats.len(),
            longer: [1.; 9],
            ..Self::default()
        };
        let first = taken.iter().position(|seat| firm(*seat)).unwrap_or(0);
        let around: Vec<_> = taken[first..].iter().chain(&taken[..first]).collect();
        let around = around.chunk_by(|_, next| !firm(**next));
        for (n, part) in around.enumerate() {
            let few = part.len().saturating_sub(2) as f32;
            let even = step / part.len() as f32;
            let lead = even.max(CLEAR.min((step - few * CLOSE) / 2.));
            let apart = (step - 2. * lead) / few.max(1.);
            for (at, seat) in part.iter().enumerate() {
                let between = match at {
                    0 => 0.,
                    at => lead + (at - 1) as f32 * apart,
                };
                form.ways[**seat] = start + n as f32 * step + between;
            }
        }
        for seat in AROUND {
            if let Some(Stand::Between(a, b, _)) = stand(seat) {
                form.ways[seat] = form.ways[a] + turn(form.ways[a], form.ways[b]) / 2.;
            }
        }
        if let Some((held, way)) = held {
            let off = way - form.ways[held];
            form.ways = form.ways.map(|way| way + off);
        }
        form.counts = std::array::from_fn(|seat| {
            let others = seats.iter().filter(|at| **at != seat);
            let near = others.map(|at| apart(form.ways[*at], form.ways[seat]));
            match seats.len() {
                _ if !firm(seat) => SLIM,
                1 => 4.,
                _ => TAU / near.fold(PI, f32::min),
            }
        });
        let slim = Cut::of(SLIM);
        let ring = Self::ring(|seat| stand(seat).is_some());
        for seat in ring.iter().copied().filter(|seat| !firm(*seat)) {
            let others = taken.iter().copied().filter(|at| *at != seat);
            let far = others.map(|at| {
                let way = apart(form.ways[at], form.ways[seat]);
                if !firm(at) {
                    return SLIM_APART / (2. * (way / 2.).sin());
                }
                let Cut { word, tip, .. } = Cut::of(form.counts[at]);
                let (sin, cos) = way.sin_cos();
                let beside = (WORDS_APART.powi(2) - (word * sin).powi(2)).max(0.).sqrt();
                match form.crowded() {
                    true => tip + BEYOND,
                    false if word * sin < WORDS_APART => word * cos + beside,
                    false => 0.,
                }
            });
            let near = slim.word + SLIM_WORD;
            let far = far.fold(near, f32::max).min(FARTHEST);
            form.longer[seat] = (slim.tip + far - near) / slim.tip;
        }
        form.ring = ring;
        for seat in form.seats.clone() {
            form.words[seat] = form.middle(seat);
        }
        form
    }

    fn crowded(&self) -> bool {
        self.fixed >= CROWD
    }

    pub fn cut(&self, seat: usize) -> Cut {
        let mut cut = Cut::of(self.counts[seat]);
        let more = cut.tip * (self.longer[seat] - 1.);
        cut.tip += more;
        cut.word += more;
        cut
    }

    pub fn reach(&self) -> f32 {
        let tips = self.seats.iter().map(|seat| self.cut(*seat).tip);
        tips.fold(HEART, f32::max)
    }

    pub fn way(&self, seat: usize) -> f32 {
        self.ways[seat]
    }

    pub fn petal(&self, seat: usize, long: f32, turn: f32, rim: f32) -> Vec<Pos> {
        let edge = palette::petal(self.counts[seat], rim).into_iter();
        let edge = edge.map(|[x, y]| [x * self.longer[seat], y]);
        let (sin, cos) = (self.ways[seat] + turn).sin_cos();
        edge.map(|[x, y]| pos(x * cos - y * sin, x * sin + y * cos) * long)
            .collect()
    }

    fn middle(&self, seat: usize) -> Pos {
        let edge = self.petal(seat, 1., 0., 0.);
        let at = toward(self.ways[seat], self.cut(seat).word);
        if self.slim[seat] {
            return toward(self.ways[seat], self.cut(seat).word + SLIM_WORD);
        }
        let (mut low, mut high) = (f32::NEG_INFINITY, f32::INFINITY);
        for (row, half) in ROWS {
            let y = f32::from(at.y) + row;
            let ends = edge.iter().zip(edge.iter().skip(1));
            let ends = ends.filter_map(|(a, b)| {
                let [ax, ay, bx, by] = [a.x, a.y, b.x, b.y].map(f32::from);
                ((ay - y) * (by - y) < 0.).then_some(ax + (bx - ax) * (y - ay) / (by - ay))
            });
            let ends: Vec<_> = ends.collect();
            let heart = (HEART.powi(2) - y.powi(2)).max(0.).sqrt();
            let middle = f32::from(at.x);
            let few = self.counts[seat] < 4.;
            let left = ends.iter().copied().filter(|x| !few || *x < middle);
            let right = ends.iter().copied().filter(|x| !few || *x > middle);
            let left = match few {
                true => left.fold(f32::NEG_INFINITY, f32::max),
                false => left.fold(f32::INFINITY, f32::min),
            };
            let right = match few {
                true => right.fold(f32::INFINITY, f32::min),
                false => right.fold(f32::NEG_INFINITY, f32::max),
            };
            if left < right {
                let left = if at.x > px(1.) { left.max(heart) } else { left };
                let right = if at.x < px(-1.) {
                    right.min(-heart)
                } else {
                    right
                };
                (low, high) = (low.max(left + half), high.min(right - half));
            }
        }
        if high < f32::INFINITY {
            return point(px((low + high) / 2.), at.y);
        }
        at
    }

    fn outline(&self, seat: usize) -> Outline {
        let laid = |seat: usize| self.petal(seat, 1., 0., 0.);
        let slim = self.seats.iter().filter(|at| match self.slim[seat] {
            true => self.slim[**at] && **at > seat,
            false => self.slim[**at] && !self.crowded(),
        });
        Outline {
            own: laid(seat),
            over: slim.map(|at| laid(*at)).collect(),
        }
    }

    fn room(&self, seat: usize, outline: &Outline, y: f32) -> Option<(f32, f32)> {
        let rest = f32::from(self.words[seat].x);
        let (left, right) = Self::within(rest, &crossings(&outline.own, y), y)?;
        let over = outline.over.iter().filter_map(|edge| {
            let ends = crossings(edge, y);
            Some((*ends.first()?, *ends.last()?))
        });
        let over = over.filter(|(from, to)| *from < right && *to > left);
        let (left, right) = over.fold((left, right), |(left, right), (from, to)| {
            match from + to > 2. * rest {
                true => (left, right.min(from)),
                false => (left.max(to), right),
            }
        });
        Some((left, right))
    }

    fn within(rest: f32, ends: &[f32], y: f32) -> Option<(f32, f32)> {
        let off = |(left, right): &(f32, f32)| (left - rest).max(rest - right).max(0.);
        let rooms = ends
            .as_chunks()
            .0
            .iter()
            .map(|[left, right]| (*left, *right));
        let (left, right) = rooms.min_by(|a, b| off(a).total_cmp(&off(b)))?;
        let heart = (HEART.powi(2) - y.powi(2)).max(0.).sqrt();
        match heart {
            0. => Some((left, right)),
            _ if rest > heart => Some((left.max(heart), right)),
            _ if rest < -heart => Some((left, right.min(-heart))),
            _ => None,
        }
    }

    fn beside(&self, seat: usize, fit: &Fit, block: &Block) -> f32 {
        let edge = self.outline(seat);
        let at = self.words[seat] + fit.shift;
        let (x, y) = (f32::from(at.x), f32::from(at.y) + fit.scale * block.y);
        let ends = [-1., 1.].map(|end| self.room(seat, &edge, y + end * fit.scale * block.high));
        let halves = ends.into_iter().flatten();
        let halves = halves.map(|(left, right)| (x - left).min(right - x));
        2. * (halves.fold(FARTHEST, f32::min) - WITHIN).max(LEAST_SIDE * fit.scale)
    }

    fn fit(&self, seat: usize, blocks: &[Block]) -> Fit {
        let edge = self.outline(seat);
        let (rest, out) = (self.words[seat], toward(self.ways[seat], 1.));
        let hides = self.slim[seat] && self.crowded();
        let place = |scale: f32, down: f32| {
            let (mut low, mut high) = (f32::NEG_INFINITY, f32::INFINITY);
            for block in blocks {
                for end in [-1., 1.] {
                    let y = f32::from(rest.y) + down + scale * (block.y + end * block.high);
                    let (left, right) = self.room(seat, &edge, y)?;
                    let half = scale * block.wide + WITHIN;
                    (low, high) = (low.max(left + half), high.min(right - half));
                }
            }
            let over = (low - high).max(0.);
            let x = match over > 0. {
                true => (low + high) / 2.,
                false => f32::from(rest.x).clamp(low, high),
            };
            if blocks.iter().any(|block| {
                let dx = (x.abs() - scale * block.wide).max(0.);
                let y = f32::from(rest.y) + down + scale * block.y;
                let dy = (y.abs() - scale * block.high).max(0.);
                dx * dx + dy * dy < HEART * HEART
            }) {
                return None;
            }
            let shift = pos(x - f32::from(rest.x), down);
            let inward = -f32::from(shift.x * f32::from(out.x) + shift.y * f32::from(out.y));
            let hidden = if hides { 4. * inward.max(0.) } else { 0. };
            let cost = shift.magnitude() as f32 + hidden + 90. * (1. - scale) + 40. * over;
            Some((cost, Fit { shift, scale }))
        };
        let mut best = (
            f32::INFINITY,
            Fit {
                shift: Pos::default(),
                scale: 1.,
            },
        );
        for scale in [1., 0.94, 0.88, 0.82, 0.76] {
            for down in [0., -2., 2., -4., 4., -7., 7., -10., 10.] {
                if let Some(found) = place(scale, down)
                    && found.0 < best.0
                {
                    best = found;
                }
            }
        }
        best.1
    }

    pub fn aim(&self, way: Pos, hub: f32) -> Option<usize> {
        if (way.magnitude() as f32) < hub {
            return Some(HUB);
        }
        let whole = |seat| self.petal(seat, 1., 0., 0.);
        let on = touched(&self.stacked(), whole, way, 0.);
        on.or_else(|| self.toward(way_of(way)))
    }

    fn stacked(&self) -> Vec<usize> {
        let mut seats = self.seats.clone();
        seats.sort_by_key(|seat| self.slim[*seat] != self.crowded());
        seats
    }

    pub fn toward(&self, way: f32) -> Option<usize> {
        let seats = self.seats.iter().copied().map(|seat| {
            let others = self.seats.iter().filter(|at| **at != seat);
            let others = others.map(|at| apart(self.ways[*at], self.ways[seat]) / 2.);
            let share = match self.slim[seat] {
                true => others.fold(share(SLIM), f32::min),
                false => share(self.counts[seat]),
            };
            let near = apart(self.ways[seat], way) / (share + 0.01);
            (!self.slim[seat], near, seat)
        });
        let seats = seats.filter(|(_, near, _)| *near < 1.);
        let nearest = seats.min_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        nearest.map(|(.., seat)| seat)
    }

    pub fn extent(&self) -> Bounds<Pixels> {
        self.around(&self.seats)
    }

    pub fn whole(&self) -> Bounds<Pixels> {
        self.around(&self.ring)
    }

    fn around(&self, seats: &[usize]) -> Bounds<Pixels> {
        let heart = Bounds::centered_at(Pos::default(), size(px(2. * HEART), px(2. * HEART)));
        let petals = seats.iter();
        let petals = petals.flat_map(|seat| self.petal(*seat, 1., 0., 0.));
        petals.fold(heart, |whole, at| {
            Bounds::from_corners(whole.origin.min(&at), whole.bottom_right().max(&at))
        })
    }
}

struct Outline {
    own: Vec<Pos>,
    over: Vec<Vec<Pos>>,
}

fn crossings(edge: &[Pos], y: f32) -> Vec<f32> {
    let ends = edge.iter().zip(edge.iter().cycle().skip(1));
    let ends = ends.filter_map(|(a, b)| {
        let [ax, ay, bx, by] = [a.x, a.y, b.x, b.y].map(f32::from);
        ((ay - y) * (by - y) < 0.).then_some(ax + (bx - ax) * (y - ay) / (by - ay))
    });
    let mut ends: Vec<_> = ends.collect();
    ends.sort_by(f32::total_cmp);
    ends
}

#[derive(Clone, Copy)]
struct Block {
    y: f32,
    high: f32,
    wide: f32,
}

#[derive(Clone, Copy)]
struct Fit {
    shift: Pos,
    scale: f32,
}

#[derive(Clone, Copy)]
pub(super) enum Pose {
    Open(Option<usize>),
    Folded { over: bool, picked: usize },
    Gone(Option<usize>),
}

pub(super) struct Bloom {
    pub form: Form,
    shown: Form,
    there: [bool; 9],
    ways: [Spring; 9],
    counts: [Spring; 9],
    at: [Spring; 2],
    fold: Spring,
    open: [Spring; 9],
    lit: [Spring; 9],
    kept: [Spring; 9],
    fade: Spring,
    since: Instant,
    seen: Option<Instant>,
}

impl Bloom {
    pub fn new(at: Pos, since: Instant) -> Self {
        Self {
            form: Form::default(),
            shown: Form::default(),
            there: [true; 9],
            ways: Default::default(),
            counts: Default::default(),
            at: far(at).map(Spring::rest),
            fold: Spring::default(),
            open: Default::default(),
            lit: Default::default(),
            kept: Default::default(),
            fade: Spring::rest(1.),
            since,
            seen: None,
        }
    }

    pub fn again(mut self, now: Instant) -> Self {
        self.since = now;
        self
    }

    pub fn fit(&mut self, nine: &Nine, mark: Option<usize>) {
        self.there = std::array::from_fn(|seat| seat == HUB || nine[seat].is_some());
        let old = &self.form;
        let new = old.seats.is_empty();
        let changed = AROUND
            .into_iter()
            .any(|seat| self.there[seat] != old.seats.contains(&seat));
        if !new && !changed {
            return;
        }
        let held = mark.filter(|seat| old.seats.contains(seat));
        let held = held.map(|seat| (seat, old.way(seat)));
        let form = Form::of(nine, held);
        for seat in &form.seats {
            if new || !old.seats.contains(seat) {
                self.ways[*seat] = Spring::rest(form.way(*seat));
                self.counts[*seat] = Spring::rest(form.counts[*seat]);
            }
        }
        self.form = form;
        if new {
            self.shown = self.form.clone();
        }
    }

    pub fn touched(&self, at: Pos) -> Option<usize> {
        if ((at - self.at()).magnitude() as f32) < HEART {
            return Some(HUB);
        }
        let mut seats = self.form.seats.clone();
        seats.retain(|seat| !self.left(*seat));
        seats.sort_by_key(|seat| (self.over(*seat), self.lit[*seat].at > 0.5));
        touched(&seats, |seat| self.outline(seat), at, BESIDE)
    }

    fn over(&self, seat: usize) -> bool {
        self.form.slim[seat] != self.form.crowded()
    }

    fn outline(&self, seat: usize) -> Vec<Pos> {
        let turn = 1.4 * (self.open[seat].at - 1.);
        let edge = self.shown.petal(seat, self.long(seat), turn, 0.);
        edge.into_iter()
            .map(|at| self.at() + at * self.size())
            .collect()
    }

    pub fn left(&self, seat: usize) -> bool {
        self.open[seat].at < UNDER
    }

    fn folded_up(&self) -> bool {
        AROUND.iter().all(|seat| self.left(*seat))
    }

    pub fn covers(&self) -> bool {
        self.fade.at >= 1.
    }

    fn out(&self) -> f32 {
        let open = AROUND.iter().map(|seat| self.open[*seat].at);
        open.fold(0., f32::max)
    }

    fn shape(&self) -> Form {
        let mut shown = Form {
            seats: self.form.seats.clone(),
            ring: vec![],
            slim: self.form.slim,
            fixed: self.form.fixed,
            longer: self.form.longer,
            counts: self.counts.map(|count| count.at),
            ways: self.ways.map(|way| way.at),
            words: Default::default(),
        };
        shown.words = std::array::from_fn(|seat| match seat {
            HUB => Pos::default(),
            _ => shown.middle(seat),
        });
        shown
    }

    pub fn at(&self) -> Pos {
        pos(self.at[0].at * UNIT, self.at[1].at * UNIT)
    }

    pub fn spot(&self, seat: usize) -> Pos {
        if seat == HUB {
            return self.at();
        }
        self.at() + self.shown.words[seat]
    }

    pub fn step(&mut self, now: Instant, to: Pos, pose: Pose) -> bool {
        let lit = |seat: usize| match pose {
            Pose::Open(lit) => f32::from(lit == Some(seat)),
            Pose::Folded { over, .. } => f32::from(over && seat == HUB),
            Pose::Gone(chosen) => f32::from(chosen == Some(seat)),
        };
        let fold = match pose {
            Pose::Open(_) => 0.,
            Pose::Folded { .. } => 1.,
            Pose::Gone(_) => self.fold.at,
        };
        let kept = |seat: usize, kept: f32| match pose {
            Pose::Folded { picked, .. } => f32::from(picked == seat),
            _ => kept,
        };
        if !motion::enabled() {
            self.at = far(to).map(Spring::rest);
            self.fold = Spring::rest(fold);
            let open = !matches!(pose, Pose::Gone(_));
            self.fade = Spring::rest(f32::from(open));
            self.open = self
                .there
                .map(|there| Spring::rest(f32::from(open && there)));
            self.counts = self.form.counts.map(Spring::rest);
            self.ways = self.form.ways.map(Spring::rest);
            self.shown = self.form.clone();
            self.lit = std::array::from_fn(|seat| Spring::rest(lit(seat)));
            self.kept = std::array::from_fn(|seat| Spring::rest(kept(seat, self.kept[seat].at)));
            return false;
        }
        let Some(passed) = now.checked_duration_since(self.since) else {
            return true;
        };
        let passed = passed.as_secs_f32();
        let gone = self.seen.map_or(Spring::FIRST, |seen| {
            now.saturating_duration_since(seen).as_secs_f32()
        });
        let mut rests = self.fold.go(fold, MOVES, gone);
        let moves = match pose {
            Pose::Gone(_) => SHUTS,
            _ => MOVES,
        };
        for (at, to) in self.at.iter_mut().zip(far(to)) {
            rests &= at.go(to, moves, gone);
        }
        let mut turns = false;
        for seat in &self.form.seats {
            let way = &mut self.ways[*seat];
            let goal = way.at + turn(way.at, self.form.way(*seat));
            turns |= !way.go(goal, MOVES, gone);
            turns |= !self.counts[*seat].go(self.form.counts[*seat], MOVES, gone);
        }
        self.shown = self.shape();
        rests &= !turns;
        for seat in 0..9 {
            let (open, speed) = match pose {
                Pose::Gone(_) if seat == HUB => (self.open[seat].at, SHUTS),
                Pose::Gone(chosen) if passed < stays(seat, chosen) => (self.open[seat].at, SHUTS),
                Pose::Gone(_) => (0., SHUTS),
                _ if self.there[seat] => (1., OPENS),
                _ => (0., SHUTS),
            };
            let due = open == 0. || self.open[seat].at > 0. || passed >= late(seat);
            rests &= due && self.open[seat].go(open, speed, gone);
            rests &= self.lit[seat].go(lit(seat), LIGHTS, gone);
            let kept = kept(seat, self.kept[seat].at);
            rests &= self.kept[seat].go(kept, OPENS, gone);
        }
        let fades = matches!(pose, Pose::Gone(_)) && self.folded_up();
        rests &= self.fade.go(f32::from(!fades), FADES, gone);
        self.seen = (!rests).then_some(now);
        !rests
    }

    pub fn gone(&self) -> bool {
        self.fade.at < 0.02 && self.folded_up()
    }

    fn folded(&self, seat: usize) -> f32 {
        let apart = if seat == HUB { 0. } else { place(seat) };
        (1.3 * self.fold.at - 0.3 * apart / 7.).clamp(0., 1.)
    }

    fn size(&self) -> f32 {
        1. - (1. - SMALL) * self.fold.at
    }

    fn long(&self, seat: usize) -> f32 {
        let short = 0.9 - 0.7 * self.kept[seat].at;
        let long = self.open[seat].at * (1. - short * self.folded(seat));
        let bud = BUD / self.shown.cut(seat).tip;
        (bud + (1. - bud) * long) * (1. + 0.06 * self.lit[seat].at.max(0.))
    }

    pub fn stem(&self, seat: usize, next: &Self) -> Stem {
        let reach = self.shown.cut(seat).tip * self.long(seat) * self.size();
        let tip = self.at() + toward(self.shown.way(seat), reach - 6.);
        let to = next.at();
        let far = (to - tip).magnitude() as f32;
        let from = |at: Pos, way: Pos| {
            let long = (way.magnitude() as f32).max(1.);
            at + way * (0.45 * far / long)
        };
        let clear = [self.open[HUB].at, next.open[HUB].at, self.out(), next.out()];
        let clear = clear.into_iter().fold(1., f32::min);
        Stem {
            points: [
                self.at(),
                tip,
                from(tip, tip - self.at()),
                from(to, tip - to),
                to,
            ],
            clear: (2. * clear - 1.).clamp(0., 1.) * self.fold.at.clamp(0., 1.),
        }
    }

    pub fn draw(&self, nine: &Nine, empty: Option<usize>, window: &Window) -> Drawn {
        let mut drawn = Drawn {
            shade: Sheet::default(),
            petals: Sheet::default(),
            middle: Sheet::default(),
            fade: self.fade.at.clamp(0., 1.),
            labels: vec![],
            heart: None,
        };
        let seats = (0..9).filter_map(|seat| Some((seat, nine[seat].as_ref()?)));
        let mut seats: Vec<_> = seats.collect();
        seats.sort_by_key(|(seat, choice)| {
            (self.over(*seat), self.lit[*seat].at > 0.5, choice.chosen)
        });
        for (seat, choice) in seats {
            let open = self.open[seat].at;
            if !self.left(seat) {
                drawn.petal(
                    choice,
                    Petal {
                        form: &self.shown,
                        settled: &self.form,
                        seat,
                        middle: self.at(),
                        size: self.size(),
                        open,
                        long: self.long(seat),
                        lit: self.lit[seat].at.max(0.),
                        fold: self.folded(seat),
                        empty: empty == Some(seat),
                    },
                    window,
                );
            }
        }
        drawn.heart(&nine.heart, self, window);
        drawn
    }
}

pub(super) struct Stem {
    points: [Pos; 5],
    clear: f32,
}

impl Stem {
    pub fn paint(&self, window: &mut Window) {
        let [from, tip, bend, back, to] = self.points;
        for (color, wide) in [(INK, 7.), (CREAM, 3.)] {
            let mut path = gpui::PathBuilder::stroke(px(wide));
            path.move_to(from);
            path.line_to(tip);
            path.cubic_bezier_to(to, bend, back);
            if let Ok(path) = path.build() {
                window.paint_path(path, gpui::Hsla::from(rgb(color)).opacity(self.clear));
            }
        }
    }
}

struct Petal<'a> {
    form: &'a Form,
    settled: &'a Form,
    seat: usize,
    middle: Pos,
    size: f32,
    open: f32,
    long: f32,
    lit: f32,
    fold: f32,
    empty: bool,
}

impl Petal<'_> {
    fn turn(&self) -> f32 {
        1.4 * (self.open - 1.)
    }

    fn shape(&self, rim: f32) -> Vec<Pos> {
        let edge = self.form.petal(self.seat, self.long, self.turn(), rim);
        edge.into_iter()
            .map(|at| self.middle + at * self.size)
            .collect()
    }
}

pub(super) struct Line {
    pub text: String,
    pub at: Pos,
    pub size: f32,
    pub wide: f32,
    pub high: f32,
    pub side: bool,
}

fn wide(text: &str, size: f32, window: &Window) -> f32 {
    let run = gpui::TextRun {
        len: text.len(),
        font: gpui::font(fonts::TITLE).bold(),
        color: gpui::black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let system = window.text_system();
    f32::from(system.layout_line(text, px(size), &[run], None).width)
}

pub(super) struct Label {
    pub seat: usize,
    pub picture: Pos,
    pub scale: f32,
    pub lines: Vec<Line>,
    pub clipped: bool,
    pub ink: u32,
    pub clear: f32,
}

pub(super) struct Middle {
    pub caption: layout::Caption,
    pub at: Pos,
    pub emblem: Pos,
    pub scale: f32,
    pub clear: f32,
    pub word: f32,
}

pub(super) struct Drawn {
    pub shade: Sheet,
    pub petals: Sheet,
    pub middle: Sheet,
    pub fade: f32,
    pub labels: Vec<Label>,
    pub heart: Option<Middle>,
}

impl Drawn {
    fn heart(&mut self, heart: &Heart, bloom: &Bloom, window: &Window) {
        let (open, lit) = (bloom.open[HUB].at, bloom.lit[HUB].at.max(0.));
        if open <= 0. {
            return;
        }
        let (at, fold) = (bloom.at(), bloom.folded(HUB));
        let grown = (0.55 + 0.45 * open) * (1. + 0.06 * lit) * bloom.size();
        if heart.bud() {
            self.middle.round(INK, at, HEART * grown);
            self.middle.picture(Art::Bud, at, grown, open, INK);
        } else {
            let inside = (HEART - RIM * open.min(1.)) * grown;
            self.middle.hoop(INK, at, (inside, HEART * grown));
            self.middle.round(CREAM, at, inside + 0.5);
        }
        let up = if heart.word.is_empty() { 0. } else { 9. };
        let emblem = at - pos(0., up * (1. - fold) * bloom.size());
        let scale = (0.46 + 0.14 * fold) * grown;
        if let Emblem::Art(art) = &heart.emblem {
            self.middle.picture(*art, emblem, scale, 0., CREAM);
        }
        let clear = (2. * open - 1.).clamp(0., 1.) * self.fade;
        let room = |y: f32| 2. * ((HEART - RIM - 1.).powi(2) - y * y).max(0.).sqrt();
        let caption = layout::caption(
            &heart.word,
            [SMALL_WORD, SIDE_WORD],
            [room(26.), room(20.5), room(32.)],
            |text, size| wide(text, size, window),
        );
        self.heart = Some(Middle {
            caption,
            at,
            emblem,
            scale,
            clear,
            word: clear * (1. - 3. * fold).max(0.),
        });
    }

    fn petal(&mut self, choice: &Choice, petal: Petal, window: &Window) {
        let Petal {
            seat,
            middle,
            size,
            open,
            lit,
            fold,
            ..
        } = petal;
        let color = choice.color;
        let clear = (2. * open - 1.).clamp(0., 1.);
        let worded = !choice.text.is_empty();
        let most = if choice.side.is_some() {
            2
        } else {
            petal.settled.lines()
        };
        let (rows, mut clipped) = choice.rows(most);
        let count = rows.len() + usize::from(choice.side.is_some());
        let up = match count {
            _ if !worded => 0.,
            1 => 13.,
            _ => 9. + 7. * count as f32,
        };
        let long = clipped
            || choice
                .text
                .split_whitespace()
                .any(|word| word.chars().count() > 9);
        let size_of = if long { SMALL_WORD } else { WORD };
        let first = 29. - up;
        let half = |text: &str| wide(text, size_of, window) / 2.;
        let picture = match (choice.photo(), &choice.icon) {
            (Some(_), _) => (PHOTO.height, PHOTO.width),
            (None, Some(_)) => (ICON, ICON),
            _ => (ART, ART),
        };
        let mut blocks = vec![Block {
            y: -up,
            high: picture.0 / 2.,
            wide: picture.1 / 2.,
        }];
        if worded {
            blocks.extend(rows.iter().zip(0..).map(|(text, n)| Block {
                y: first + ROW * (n as f32 + 0.5),
                high: ROW * 0.36,
                wide: half(text),
            }));
        }
        let beside = choice.side.as_deref().map(|text| {
            let block = Block {
                y: first + ROW * rows.len() as f32 + SIDE_ROW / 2.,
                high: SIDE_ROW * 0.36,
                wide: (wide(text, SIDE_WORD, window) / 2.).min(SIDE_LIMIT),
            };
            (text, block)
        });
        blocks.extend(beside.map(|(_, block)| block));
        let fit = petal.settled.fit(seat, &blocks);
        let (at, scale) = {
            let shape = petal.shape(0.);
            let shade = shape.iter().map(|at| *at + pos(0., DROP + 4. * lit) * size);
            self.shade.add(0, shade.collect());
            if color == CREAM {
                self.shade.add(0, petal.shape(LOW / 2.));
            }
            if choice.chosen {
                self.petals.add(CREAM, petal.shape(2. * RIM));
                self.petals.add(INK, petal.shape(RIM));
            }
            if petal.form.slim[seat] {
                self.petals.add(INK, petal.shape(RIM / 2.));
            }
            self.petals.add(color, shape);
            let rest = petal.form.words[seat];
            let far = 20. + (rest.magnitude() as f32 * (1. + 0.06 * lit) - 20.) * open;
            let at =
                middle + toward(way_of(rest) + petal.turn(), far * size) + fit.shift * open * size;
            let clear = clear * (1. - 2. * fold).max(0.);
            (at, 0.52 * fit.scale * (1. + 0.12 * lit) * clear)
        };
        let picture = at - pos(0., up * fit.scale * size);
        if !choice.pictured() && !petal.empty && scale > 0. {
            self.petals.picture(choice.art, picture, scale, lit, color);
        }
        let line = |text: String, y: f32, (points, high): (f32, f32), side| Line {
            wide: wide(&text, points * fit.scale, window),
            at: at + pos(0., y * fit.scale + 3. * lit),
            size: points * fit.scale,
            high: high * fit.scale,
            text,
            side,
        };
        let words = rows.into_iter().zip(&blocks[1..]);
        let words = words.map(|(text, block)| line(text, block.y, (size_of, ROW), false));
        let beside = beside.map(|(text, block)| {
            let room = petal.settled.beside(seat, &fit, &block);
            let points = SIDE_WORD * fit.scale;
            let text = if wide(text, points, window) > room {
                clipped = true;
                layout::ellipsize(text, px(room), |text| px(wide(text, points, window)))
            } else {
                text.to_owned()
            };
            line(text, block.y, (SIDE_WORD, SIDE_ROW), true)
        });
        self.labels.push(Label {
            seat,
            picture,
            scale: fit.scale,
            lines: words.filter(|_| worded).chain(beside).collect(),
            clipped,
            ink: ink(color),
            clear: clear * (1. - 3. * fold).max(0.),
        });
    }
}
