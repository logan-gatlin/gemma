use super::{
    art::{Art, Sheet},
    menu::Choice,
    nine::{Emblem, Heart, Nine, Stand},
    palette::{self, CREAM, Cut, DROP, HEART, INK, LOW, RIM, ink, share},
    *,
};
use crate::editor::motion::{self, Spring};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

pub(super) const HUB: usize = 4;
pub(super) const TOP: usize = 1;
const GUEST: f32 = 9.4;

pub(super) const AROUND: [usize; 8] = [5, 8, 7, 6, 3, 0, 1, 2];
const LATE: f32 = 0.014;
const LINGER: f32 = 0.07;
const BUD: f32 = 60.;
const ROWS: [(f32, f32); 4] = [(-30., 16.), (-6., 16.), (8., 34.), (28., 34.)];
const SMALL: f32 = 0.32;
const UNIT: f32 = 100.;
const MOVES: (f32, f32) = (420., 37.);
const SHUTS: (f32, f32) = (700., 53.);
const OPENS: (f32, f32) = (520., 32.);
const LIGHTS: (f32, f32) = (620., 33.);

fn place(seat: usize) -> f32 {
    let place = AROUND.iter().position(|at| *at == seat);
    place.unwrap_or_default() as f32
}

fn late(seat: usize) -> f32 {
    match seat {
        HUB => 0.,
        _ => LATE * ((place(seat) + 2.) % 8.),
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

fn turn(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

pub(super) fn apart(a: f32, b: f32) -> f32 {
    turn(a, b).abs()
}

#[derive(Clone, Default)]
pub(super) struct Form {
    pub seats: Vec<usize>,
    stands: [Stand; 9],
    counts: [f32; 9],
    ways: [f32; 9],
    words: [Pos; 9],
}

impl Form {
    pub fn of(nine: &Nine, held: Option<(usize, f32)>) -> Self {
        let holds = |seat| held.is_some_and(|(at, _)| at == seat);
        let stand = |seat| match nine.stands[seat] {
            Stand::Free if holds(seat) => Stand::Firm,
            stand => stand,
        };
        Self::with(stand, |seat| nine[seat].is_some() || holds(seat), held)
    }

    pub fn lines(&self) -> usize {
        if self.seats.len() < 5 { 3 } else { 2 }
    }

    pub fn full() -> Self {
        Self::with(|_| Stand::Firm, |_| true, None)
    }

    pub fn ring(there: impl Fn(usize) -> bool) -> Vec<usize> {
        AROUND.into_iter().filter(|seat| there(*seat)).collect()
    }

    fn with(
        stand: impl Fn(usize) -> Stand,
        there: impl Fn(usize) -> bool,
        held: Option<(usize, f32)>,
    ) -> Self {
        let taken = Self::ring(|seat| stand(seat) != Stand::Free);
        let firm = taken.iter().any(|seat| stand(*seat) == Stand::Firm);
        let firm = |seat: usize| !firm || stand(seat) == Stand::Firm;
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
            stands: std::array::from_fn(|seat| match firm(seat) {
                true => Stand::Firm,
                false => Stand::Between,
            }),
            ..Self::default()
        };
        let first = taken.iter().position(|seat| firm(*seat)).unwrap_or(0);
        let around: Vec<_> = taken[first..].iter().chain(&taken[..first]).collect();
        let around = around.chunk_by(|_, next| !firm(**next));
        for (n, part) in around.enumerate() {
            for (at, seat) in part.iter().enumerate() {
                let between = at as f32 / part.len() as f32;
                form.ways[**seat] = start + (n as f32 + between) * step;
            }
        }
        if let Some((held, way)) = held {
            let off = way - form.ways[held];
            form.ways = form.ways.map(|way| way + off);
        }
        form.counts = std::array::from_fn(|seat| {
            if form.seats.len() == 1 {
                return 4.;
            }
            let others = form.seats.iter().filter(|at| **at != seat && firm(**at));
            let near = others.map(|at| apart(form.ways[*at], form.ways[seat]));
            match firm(seat) {
                true => TAU / near.fold(PI, f32::min),
                false => GUEST,
            }
        });
        for seat in form.seats.clone() {
            form.words[seat] = form.middle(seat);
        }
        form
    }

    pub fn cut(&self, seat: usize) -> Cut {
        Cut::of(self.counts[seat])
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
        let (sin, cos) = (self.ways[seat] + turn).sin_cos();
        edge.map(|[x, y]| pos(x * cos - y * sin, x * sin + y * cos) * long)
            .collect()
    }

    fn middle(&self, seat: usize) -> Pos {
        let edge = self.petal(seat, 1., 0., 0.);
        let at = toward(self.ways[seat], self.cut(seat).word);
        if self.stands[seat] == Stand::Between {
            return toward(self.ways[seat], self.cut(seat).word + 9.);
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

    pub fn aim(&self, way: Pos, hub: f32, far: f32) -> Option<usize> {
        let long = way.magnitude() as f32;
        if long < hub {
            return Some(HUB);
        }
        self.toward(way_of(way)).filter(|_| long < far)
    }

    pub fn toward(&self, way: f32) -> Option<usize> {
        let seats = self.seats.iter().copied().map(|seat| {
            let near = apart(self.ways[seat], way) / (share(self.counts[seat]) + 0.01);
            (self.stands[seat] == Stand::Firm, near, seat)
        });
        let seats = seats.filter(|(_, near, _)| *near < 1.);
        let nearest = seats.min_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        nearest.map(|(.., seat)| seat)
    }

    pub fn extent(&self) -> Bounds<Pixels> {
        let heart = Bounds::centered_at(Pos::default(), size(px(2. * HEART), px(2. * HEART)));
        let petals = self.seats.iter();
        let petals = petals.flat_map(|seat| self.petal(*seat, 1., 0., 0.));
        petals.fold(heart, |whole, at| {
            Bounds::from_corners(whole.origin.min(&at), whole.bottom_right().max(&at))
        })
    }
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

    pub fn left(&self, seat: usize) -> bool {
        self.open[seat].at < 0.04
    }

    fn shape(&self) -> Form {
        let mut shown = Form {
            seats: self.form.seats.clone(),
            stands: self.form.stands,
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
        for (at, to) in self.at.iter_mut().zip(far(to)) {
            rests &= at.go(to, MOVES, gone);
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
            let open = match pose {
                Pose::Gone(chosen) => chosen == Some(seat) && passed < LINGER,
                _ => self.there[seat],
            };
            let due = !open || self.open[seat].at > 0. || passed >= late(seat);
            let speed = if open { OPENS } else { SHUTS };
            rests &= due && self.open[seat].go(f32::from(open), speed, gone);
            rests &= self.lit[seat].go(lit(seat), LIGHTS, gone);
            let kept = kept(seat, self.kept[seat].at);
            rests &= self.kept[seat].go(kept, OPENS, gone);
        }
        self.seen = (!rests).then_some(now);
        !rests
    }

    pub fn gone(&self) -> bool {
        (0..9).all(|seat| self.left(seat))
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
        let clear = self.open[HUB].at.min(next.open[HUB].at);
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

    pub fn draw(&self, nine: &Nine, empty: Option<usize>) -> Drawn {
        let mut drawn = Drawn {
            shade: Sheet::default(),
            petals: Sheet::default(),
            labels: vec![],
            heart: None,
            lines: self.form.lines(),
        };
        let seats = (0..9).filter_map(|seat| Some((seat, nine[seat].as_ref()?)));
        let mut seats: Vec<_> = seats.collect();
        let guest = |seat: usize| self.form.stands[seat] == Stand::Between;
        seats.sort_by_key(|(seat, choice)| (guest(*seat), self.lit[*seat].at > 0.5, choice.chosen));
        for (seat, choice) in seats {
            let open = self.open[seat].at;
            if open > 0. {
                drawn.petal(
                    choice,
                    Petal {
                        form: &self.shown,
                        seat,
                        middle: self.at(),
                        size: self.size(),
                        open,
                        long: self.long(seat),
                        lit: self.lit[seat].at.max(0.),
                        fold: self.folded(seat),
                        empty: empty == Some(seat),
                    },
                );
            }
        }
        drawn.heart(&nine.heart, self);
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

pub(super) struct Label {
    pub seat: usize,
    pub picture: Pos,
    pub word: Pos,
    pub ink: u32,
    pub clear: f32,
}

pub(super) struct Middle {
    pub at: Pos,
    pub emblem: Pos,
    pub scale: f32,
    pub clear: f32,
    pub word: f32,
}

pub(super) struct Drawn {
    pub shade: Sheet,
    pub petals: Sheet,
    pub labels: Vec<Label>,
    pub heart: Option<Middle>,
    pub lines: usize,
}

impl Drawn {
    fn heart(&mut self, heart: &Heart, bloom: &Bloom) {
        let (open, lit) = (bloom.open[HUB].at, bloom.lit[HUB].at.max(0.));
        if open <= 0. {
            return;
        }
        let (at, fold) = (bloom.at(), bloom.folded(HUB));
        let grown = (0.55 + 0.45 * open) * (1. + 0.06 * lit) * bloom.size();
        self.petals.round(INK, at, HEART * grown);
        if heart.bud() {
            self.petals.picture(Art::Bud, at, grown, open, INK);
        } else {
            let rim = RIM * open.min(1.);
            self.petals.round(CREAM, at, (HEART - rim) * grown);
        }
        let up = if heart.word.is_empty() { 0. } else { 9. };
        let emblem = at - pos(0., up * (1. - fold) * bloom.size());
        let scale = (0.46 + 0.14 * fold) * grown;
        if let Emblem::Art(art) = &heart.emblem {
            self.petals.picture(*art, emblem, scale, 0., CREAM);
        }
        let clear = (2. * open - 1.).clamp(0., 1.);
        self.heart = Some(Middle {
            at,
            emblem,
            scale,
            clear,
            word: clear * (1. - 3. * fold).max(0.),
        });
    }

    fn petal(&mut self, choice: &Choice, petal: Petal) {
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
            if petal.form.stands[seat] == Stand::Between {
                self.petals.add(INK, petal.shape(RIM / 2.));
            }
            self.petals.add(color, shape);
            let rest = petal.form.words[seat];
            let far = 20. + (rest.magnitude() as f32 * (1. + 0.06 * lit) - 20.) * open;
            let at = middle + toward(way_of(rest) + petal.turn(), far * size);
            let clear = clear * (1. - 2. * fold).max(0.);
            (at, 0.52 * (1. + 0.12 * lit) * clear)
        };
        let sided = choice.side.is_some() || choice.wraps();
        let up = match (worded, sided) {
            (false, _) => 0.,
            (_, true) => 9. + 7. * choice.lines().len().clamp(2, petal.form.lines()) as f32,
            _ => 13.,
        };
        let picture = at - pos(0., up * size);
        if !choice.pictured() && !petal.empty && scale > 0. {
            self.petals.picture(choice.art, picture, scale, lit, color);
        }
        let below = 29. - up + 9. + 3. * lit;
        self.labels.push(Label {
            seat,
            picture,
            word: at + pos(0., below - 9.),
            ink: ink(color),
            clear: clear * (1. - 3. * fold).max(0.),
        });
    }
}
