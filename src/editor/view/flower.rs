use super::{
    art::Sheet,
    menu::Choice,
    palette::{CREAM, Cut, DROP, HEART, INK, RIM, SHADE, ink, quiet, share},
    *,
};
use crate::editor::motion::{self, Spring};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

pub(super) const HUB: usize = 4;

const AROUND: [usize; 8] = [5, 8, 7, 6, 3, 0, 1, 2];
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

pub(super) type Nine = [Option<Choice>; 9];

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

pub(super) fn apart(a: f32, b: f32) -> f32 {
    ((a - b + PI).rem_euclid(TAU) - PI).abs()
}

#[derive(Clone, Default)]
pub(super) struct Form {
    pub seats: Vec<usize>,
    ways: [f32; 9],
    words: [Pos; 9],
}

impl Form {
    pub fn of(nine: &Nine) -> Self {
        Self::with(|seat| nine[seat].is_some())
    }

    pub fn lines(&self) -> usize {
        if self.seats.len() < 5 { 3 } else { 2 }
    }

    pub fn full() -> Self {
        Self::with(|_| true)
    }

    fn with(there: impl Fn(usize) -> bool) -> Self {
        let seats: Vec<_> = AROUND.into_iter().filter(|seat| there(*seat)).collect();
        let step = TAU / seats.len().max(1) as f32;
        let off = |start: f32| -> f32 {
            let ways = seats.iter().enumerate();
            let off = ways.map(|(n, seat)| {
                let way = start + n as f32 * step;
                apart(way, place(*seat) * FRAC_PI_4).powi(2)
            });
            off.sum()
        };
        let even = seats.len().is_multiple_of(2);
        let starts = (0..4 * seats.len())
            .filter(|n| even || n % 2 == 1)
            .map(|n| (n % 4) as f32 * FRAC_PI_2 - (n / 4) as f32 * step)
            .map(|start| (off(start), start));
        let best = starts.reduce(|a, b| if b.0 < a.0 - 0.01 { b } else { a });
        let start = best.map_or(0., |(_, start)| start);
        let mut form = Self {
            seats,
            ..Self::default()
        };
        for (n, seat) in form.seats.clone().into_iter().enumerate() {
            form.ways[seat] = start + n as f32 * step;
            form.words[seat] = form.middle(seat);
        }
        form
    }

    pub fn cut(&self) -> &'static Cut {
        Cut::of(self.seats.len())
    }

    pub fn way(&self, seat: usize) -> f32 {
        self.ways[seat]
    }

    pub fn petal(&self, seat: usize, long: f32, turn: f32, rim: f32) -> Vec<Pos> {
        let edge = self.cut().petal(self.seats.len(), rim).into_iter();
        let (sin, cos) = (self.ways[seat] + turn).sin_cos();
        edge.map(|[x, y]| pos(x * cos - y * sin, x * sin + y * cos) * long)
            .collect()
    }

    fn middle(&self, seat: usize) -> Pos {
        let edge = self.petal(seat, 1., 0., 0.);
        let at = toward(self.ways[seat], self.cut().word);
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
            let left = ends.iter().copied().fold(f32::INFINITY, f32::min);
            let right = ends.iter().copied().fold(f32::NEG_INFINITY, f32::max);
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
        let turned = way_of(way);
        let near = |seat: &usize| apart(self.ways[*seat], turned);
        let seats = self.seats.iter().copied().filter(|_| long < far);
        let seats = seats.filter(|seat| near(seat) < share(self.seats.len()) + 0.01);
        seats.min_by(|a, b| near(a).total_cmp(&near(b)))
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
    Gone,
}

pub(super) struct Bloom {
    pub form: Form,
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

    pub fn at(&self) -> Pos {
        pos(self.at[0].at * UNIT, self.at[1].at * UNIT)
    }

    pub fn spot(&self, seat: usize) -> Pos {
        if seat == HUB {
            return self.at();
        }
        self.at() + self.form.words[seat]
    }

    pub fn step(&mut self, now: Instant, to: Pos, pose: Pose) -> bool {
        let lit = |seat: usize| match pose {
            Pose::Open(lit) => f32::from(lit == Some(seat)),
            Pose::Folded { over, .. } => f32::from(over && seat == HUB),
            Pose::Gone => 0.,
        };
        let open = f32::from(!matches!(pose, Pose::Gone));
        let fold = match pose {
            Pose::Open(_) => 0.,
            Pose::Folded { .. } => 1.,
            Pose::Gone => self.fold.at,
        };
        let kept = |seat: usize, kept: f32| match pose {
            Pose::Folded { picked, .. } => f32::from(picked == seat),
            _ => kept,
        };
        if !motion::enabled() {
            self.at = far(to).map(Spring::rest);
            self.fold = Spring::rest(fold);
            self.open = [Spring::rest(open); 9];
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
        let opens = if open > 0. { OPENS } else { SHUTS };
        for seat in 0..9 {
            let due = open == 0. || self.open[seat].at > 0. || passed >= late(seat);
            rests &= due && self.open[seat].go(open, opens, gone);
            rests &= self.lit[seat].go(lit(seat), LIGHTS, gone);
            let kept = kept(seat, self.kept[seat].at);
            rests &= self.kept[seat].go(kept, OPENS, gone);
        }
        self.seen = (!rests).then_some(now);
        !rests
    }

    pub fn gone(&self) -> bool {
        self.open.iter().all(|open| open.at < 0.04)
    }

    pub fn close(&mut self, now: Instant) {
        (self.since, self.seen) = (now, Some(now));
    }

    pub fn wither(&mut self, now: Instant, chosen: Option<usize>) -> bool {
        let seen = self.seen.replace(now).unwrap_or(now);
        let gone = now.saturating_duration_since(seen).as_secs_f32();
        let passed = now.saturating_duration_since(self.since).as_secs_f32();
        for (seat, open) in self.open.iter_mut().enumerate() {
            if chosen != Some(seat) || passed > LINGER {
                open.at = (open.at.min(1.) - 8.5 * gone).max(0.);
            }
        }
        motion::enabled() && self.open.iter().any(|open| open.at > 0.)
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
        let bud = BUD / self.form.cut().tip;
        (bud + (1. - bud) * long) * (1. + 0.06 * self.lit[seat].at.max(0.))
    }

    pub fn stem(&self, seat: usize, next: &Self) -> Stem {
        let reach = self.form.cut().tip * self.long(seat) * self.size();
        let tip = self.at() + toward(self.form.way(seat), reach - 6.);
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
        };
        let mut seats: Vec<_> = (0..9)
            .filter_map(|seat| Some((seat, nine[seat].as_ref()?)))
            .collect();
        seats.sort_by_key(|(seat, choice)| (*seat == HUB, self.lit[*seat].at > 0.5, choice.chosen));
        for (seat, choice) in seats {
            let open = self.open[seat].at;
            if open > 0. {
                drawn.petal(
                    choice,
                    Petal {
                        form: &self.form,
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

pub(super) struct Drawn {
    pub shade: Sheet,
    pub petals: Sheet,
    pub labels: Vec<Label>,
}

impl Drawn {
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
        let pale = !choice.able;
        let color = if pale {
            quiet(choice.color)
        } else {
            choice.color
        };
        let clear = (2. * open - 1.).clamp(0., 1.);
        let hub = seat == HUB;
        let worded = !choice.text.is_empty();
        let (at, scale) = if hub {
            let least = if worded { 0.3 } else { 0.55 };
            let grown = (least + (1. - least) * open) * (1. + 0.1 * lit) * size;
            let rim = RIM * open.min(1.);
            self.petals.round(INK, middle, HEART * grown);
            self.petals.round(color, middle, (HEART - rim) * grown);
            if pale {
                self.petals
                    .round(SHADE, middle, (HEART - rim - 1.25) * grown);
            }
            let small = if worded { 0.5 + 0.1 * fold } else { 0.6 };
            (middle, small * grown)
        } else {
            let shape = petal.shape(0.);
            let shade = shape.iter().map(|at| *at + pos(0., DROP + 4. * lit) * size);
            self.shade.add(0, shade.collect());
            if choice.chosen {
                self.petals.add(CREAM, petal.shape(2. * RIM));
                self.petals.add(INK, petal.shape(RIM));
            }
            self.petals.add(color, shape);
            if pale {
                self.petals.add(SHADE, petal.shape(-1.25));
            }
            let rest = petal.form.words[seat];
            let far = 20. + (rest.magnitude() as f32 * (1. + 0.06 * lit) - 20.) * open;
            let at = middle + toward(way_of(rest) + petal.turn(), far * size);
            let clear = clear * (1. - 2. * fold).max(0.);
            (at, 0.52 * (1. + 0.12 * lit) * clear)
        };
        let sided = choice.side.is_some() || choice.wraps();
        let up = match (worded, sided) {
            (false, _) => 0.,
            (_, true) if !hub => 9. + 7. * choice.lines().len().clamp(2, petal.form.lines()) as f32,
            _ if !hub => 13.,
            _ => 8. * (1. - fold),
        };
        let picture = at - pos(0., up * size);
        if !choice.pictured() && !petal.empty && scale > 0. {
            self.petals
                .picture(choice.art, picture, scale, lit, (color, pale));
        }
        let below = if hub { 21. } else { 29. - up + 9. + 3. * lit };
        self.labels.push(Label {
            seat,
            picture,
            word: at + pos(0., below - 9.),
            ink: if pale { color } else { ink(choice.color) },
            clear: clear * (1. - 3. * fold).max(0.),
        });
    }
}
