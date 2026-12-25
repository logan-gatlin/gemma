use super::{
    art::Sheet,
    menu::Choice,
    palette::{CREAM, DROP, INK, RIM, SHADE, ink, quiet},
    *,
};
use crate::editor::motion::{self, Spring};

pub(super) const HUB: usize = 4;
pub(super) const MIDDLE: f32 = 47.;
pub(super) const TIP: f32 = 176.;

const AROUND: [usize; 8] = [5, 8, 7, 6, 3, 0, 1, 2];
const LATE: f32 = 0.014;
const LINGER: f32 = 0.07;
const ROOT: f32 = 38.;
const LABEL: f32 = 118.;
const HALF: f32 = 50.;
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

pub(super) fn toward(middle: Pos, seat: usize, far: f32, turn: f32) -> Pos {
    let (sin, cos) = (place(seat) * std::f32::consts::FRAC_PI_4 + turn).sin_cos();
    middle + pos(cos * far, sin * far)
}

pub(super) fn aim(way: Pos, hub: f32, far: f32) -> Option<usize> {
    let far_out = way.magnitude() as f32;
    if far_out < hub {
        return Some(HUB);
    }
    let (x, y) = (f32::from(way.x), f32::from(way.y));
    let place = (y.atan2(x) / std::f32::consts::FRAC_PI_4).round() as i32;
    (far_out < far).then(|| AROUND[place.rem_euclid(8) as usize])
}

pub(super) fn extent(nine: &Nine) -> Bounds<Pixels> {
    let whole =
        |middle: Pos, half: f32| Bounds::centered_at(middle, size(px(2. * half), px(2. * half)));
    let seats = (0..9).filter(|seat| *seat != HUB && nine[*seat].is_some());
    let petals = seats.map(|seat| whole(toward(pos(0., 0.), seat, TIP - HALF, 0.), HALF));
    petals.fold(whole(pos(0., 0.), MIDDLE), |a, b| a.union(&b))
}

#[derive(Clone, Copy)]
pub(super) enum Pose {
    Open(Option<usize>),
    Folded { over: bool, picked: usize },
    Gone,
}

pub(super) struct Bloom {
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
        toward(self.at(), seat, LABEL, 0.)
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
        self.open[seat].at * (1. - short * self.folded(seat))
    }

    pub fn stem(&self, seat: usize, next: &Self) -> Stem {
        let reach = ROOT + (reach(self.long(seat), 0.) - ROOT) * self.size();
        let tip = toward(self.at(), seat, reach - 6., 0.);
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
        let mut seats: Vec<_> = (0..9).filter(|seat| nine[*seat].is_some()).collect();
        seats.sort_by_key(|seat| (*seat == HUB, self.lit[*seat].at > 0.5));
        for seat in seats {
            let choice = nine[seat].as_ref().expect("a petal");
            let open = self.open[seat].at;
            if open > 0. {
                drawn.petal(
                    choice,
                    Petal {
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

struct Petal {
    seat: usize,
    middle: Pos,
    size: f32,
    open: f32,
    long: f32,
    lit: f32,
    fold: f32,
    empty: bool,
}

impl Petal {
    fn shape(&self, rim: f32) -> Vec<Pos> {
        let edge = petal(self.seat, self.open, self.long, self.lit, rim);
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

fn reach(long: f32, lit: f32) -> f32 {
    60. + (TIP - 60. + 14. * lit) * long
}

pub(super) fn petal(seat: usize, open: f32, long: f32, lit: f32, rim: f32) -> Vec<Pos> {
    const STEPS: usize = 20;
    let reach = reach(long, lit) + rim;
    let broad = (0.385 + 0.03 * lit).tan();
    let edge = |n: usize| {
        let (sin, cos) = (std::f32::consts::FRAC_PI_2 * n as f32 / STEPS as f32).sin_cos();
        let far = ROOT + (reach - ROOT) * (0.6 + 0.4 * sin);
        (far, (broad * far.min(reach * 0.72) + rim) * cos)
    };
    let turn = (open - 1.) * 1.4;
    let root = (ROOT, broad * ROOT + rim);
    let along = (0..=STEPS).map(|n| (edge(n), 1.));
    let back = (0..STEPS).rev().map(|n| (edge(n), -1.));
    let points = [(root, 1.)].into_iter().chain(along).chain(back);
    let points = points.chain([(root, -1.)]).map(|((far, half), side)| {
        let half = half * side;
        let turn = turn + half.atan2(far);
        toward(Pos::default(), seat, far.hypot(half), turn)
    });
    points.collect()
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
            self.petals.round(INK, middle, MIDDLE * grown);
            self.petals.round(color, middle, (MIDDLE - rim) * grown);
            if pale {
                self.petals
                    .round(SHADE, middle, (MIDDLE - rim - 2.5) * grown);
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
                self.petals.add(SHADE, petal.shape(-2.5));
            }
            let far = 20. + (LABEL - 20. + 10. * lit) * open;
            let at = toward(middle, seat, far * size, (open - 1.) * 1.4);
            let clear = clear * (1. - 2. * fold).max(0.);
            (at, 0.52 * (1. + 0.12 * lit) * clear)
        };
        let sided = choice.side.is_some() || choice.wraps();
        let up = match (worded, sided) {
            (false, _) => 0.,
            (_, true) if !hub => 18.,
            _ => 8. * (1. - fold),
        };
        let picture = at - pos(0., up * size);
        if choice.photo().is_none() && !petal.empty && scale > 0. {
            let pale = pale.then_some(color);
            self.petals.picture(choice.art, picture, scale, lit, pale);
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
