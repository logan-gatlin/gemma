use super::{
    flower::{Bloom, Form, HUB, Pose, Stem, toward, way_of},
    menu::{Choices, Page},
    nine::{Heart, Nine},
    palette::HEART,
    *,
};
use std::f32::consts::PI;

const BUD: f32 = 34.;
const STALK: f32 = 78.;
const NEAR: f32 = 62.;
const BENDS: [f32; 13] = [
    0., 0.35, -0.35, 0.7, -0.7, 1.05, -1.05, 1.5, -1.5, 2., -2., 2.6, -2.6,
];

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Under {
    Earlier(usize),
    Seat(usize),
}

pub(super) struct Level {
    pub page: Page,
    pub turn: usize,
    pub seat: usize,
    pub heart: Option<Heart>,
    pub home: Pos,
    pub bloom: Bloom,
    pub seen: Nine,
}

impl Level {
    pub fn first(at: Pos, now: Instant) -> Self {
        Self {
            page: Page::First,
            turn: 0,
            seat: HUB,
            heart: None,
            home: at,
            bloom: Bloom::new(at, now),
            seen: Default::default(),
        }
    }

    pub fn fit(&mut self, nine: &Nine, mark: Option<usize>) {
        self.bloom.fit(nine, mark);
        let bloom = &self.bloom;
        self.seen.renew(nine, |seat| bloom.left(seat));
    }
}

fn between(from: Pos, to: Pos) -> f32 {
    (to - from).magnitude() as f32
}

fn perches(form: &Form, center: Pos, ways: &[f32], room: Bounds<Pixels>) -> Vec<Pos> {
    let spread = |way: f32| {
        let seat = form.toward(way);
        seat.map_or(HEART, |seat| form.cut(seat).tip)
    };
    let mut perches: Vec<Pos> = vec![];
    for way in ways.iter().rev() {
        let before = perches.last().copied();
        let root = before.unwrap_or(center);
        let back = way + PI;
        let at = |bend: &f32| {
            let way = back + bend;
            let far = if before.is_some() { 24. } else { spread(way) };
            root + toward(way, far + STALK)
        };
        let fits = |at: &Pos| {
            let way = way_of(*at - center);
            room.contains(at)
                && between(center, *at) > spread(way) + BUD
                && perches.iter().all(|other| between(*other, *at) > NEAR)
        };
        let places = BENDS.iter().map(at);
        let place = places.into_iter().find(fits);
        let place = place.unwrap_or_else(|| at(&0.).clamp(&room.origin, &room.bottom_right()));
        perches.push(place);
    }
    perches.reverse();
    perches
}

fn before(gone: &[(usize, Level)], level: usize) -> Option<&Bloom> {
    let before = gone.iter().find(|(at, _)| at + 1 == level);
    before.map(|(_, level)| &level.bloom)
}

impl Choices {
    fn restart(&mut self, at: Pos, from: Pos) {
        (self.wish, self.center, self.from) = (at, at, from);
        (self.moved, self.tap, self.rest) = (false, None, None);
        self.since = Instant::now();
    }

    pub fn lead(&mut self, seat: usize, heart: Heart, (page, turn): (Page, usize), at: Pos) {
        let now = Instant::now();
        let level = self.stem.len() + 1;
        let same = |(at, gone): &(usize, Level)| {
            *at == level && (gone.seat, gone.page, gone.turn) == (seat, page, turn)
        };
        let bloom = match self.gone.iter().position(same) {
            Some(found) => self.gone.remove(found).1.bloom.again(now),
            None => Bloom::new(self.now.bloom.spot(seat), now),
        };
        let next = Level {
            page,
            turn,
            seat,
            heart: Some(heart),
            home: at,
            bloom,
            seen: Default::default(),
        };
        self.now.home = self.center;
        self.stem.push(std::mem::replace(&mut self.now, next));
        self.restart(at, at);
    }

    pub fn go_back(&mut self, level: usize, at: Option<Pos>, pointer: Pos) {
        while self.stem.len() > level {
            let below = self.stem.pop().expect("a level");
            let mut left = std::mem::replace(&mut self.now, below);
            left.bloom = left.bloom.again(Instant::now());
            self.gone.push((self.stem.len() + 1, left));
        }
        self.restart(at.unwrap_or(self.now.home), pointer);
    }

    fn seats(&self) -> Vec<usize> {
        let levels = self.stem.iter().skip(1).chain([&self.now]);
        let seats = levels.map(|level| level.seat);
        seats.take(self.stem.len()).collect()
    }

    pub fn covers(&self, at: Pos) -> bool {
        let mut levels = self.stem.iter();
        self.now.bloom.touched(at).is_some()
            || levels.any(|level| between(level.bloom.at(), at) < BUD)
    }

    pub fn under(&self) -> Option<Under> {
        let near = |level: &Level| between(level.bloom.at(), self.pointer) < BUD;
        let earlier = self.stem.iter().position(near).filter(|_| self.moved);
        earlier.map(Under::Earlier).or(self.mark.map(Under::Seat))
    }

    pub fn grow(&mut self, room: Bounds<Pixels>) -> bool {
        let now = Instant::now();
        let (over, lit) = match self.under() {
            Some(Under::Earlier(level)) => (Some(level), None),
            Some(Under::Seat(HUB)) if self.stem.is_empty() => (None, None),
            Some(Under::Seat(seat)) => (None, Some(seat)),
            None => (None, None),
        };
        let seats = self.seats();
        let ways = self.stem.iter().zip(&seats);
        let ways: Vec<_> = ways
            .map(|(level, seat)| level.bloom.form.way(*seat))
            .collect();
        let perches = perches(&self.now.bloom.form, self.center, &ways, room);
        let mut moving = self.now.bloom.step(now, self.center, Pose::Open(lit));
        for (at, (level, perch)) in self.stem.iter_mut().zip(perches).enumerate() {
            let pose = Pose::Folded {
                over: over == Some(at),
                picked: seats[at],
            };
            moving |= level.bloom.step(now, perch, pose);
        }
        let mut gone = std::mem::take(&mut self.gone);
        for n in 0..gone.len() {
            let (level, seat) = (gone[n].0, gone[n].1.seat);
            let to = match (self.on(level - 1), before(&gone, level)) {
                (Some(bloom), _) => bloom.spot(seat),
                (_, Some(before)) => before.at(),
                _ => self.center,
            };
            moving |= gone[n].1.bloom.step(now, to, Pose::Gone(None));
        }
        gone.retain(|(_, level)| !level.bloom.gone());
        self.gone = gone;
        moving || !self.gone.is_empty()
    }

    pub fn levels(&self) -> impl Iterator<Item = &Level> {
        let gone = self.gone.iter().map(|(_, level)| level);
        self.stem.iter().chain([&self.now]).chain(gone)
    }

    pub fn levels_mut(&mut self) -> impl Iterator<Item = &mut Level> {
        let gone = self.gone.iter_mut().map(|(_, level)| level);
        self.stem.iter_mut().chain([&mut self.now]).chain(gone)
    }

    fn on(&self, level: usize) -> Option<&Bloom> {
        let levels = self.stem.iter().chain([&self.now]);
        levels.map(|level| &level.bloom).nth(level)
    }

    pub fn stems(&self) -> Vec<Stem> {
        let levels = self.stem.iter().chain([&self.now]);
        let next = self.stem.iter().skip(1).chain([&self.now]);
        let links = levels.zip(next.take(self.stem.len()));
        let links = links.map(|(level, next)| level.bloom.stem(next.seat, &next.bloom));
        let gone = self.gone.iter().filter_map(|(at, gone)| {
            let before = self.on(at - 1).or(before(&self.gone, *at))?;
            Some(before.stem(gone.seat, &gone.bloom))
        });
        links.chain(gone).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::view::{
        menu::{Choice, Item},
        nine,
        palette::Cut,
    };

    #[test]
    fn earlier_flowers_stay_clear_of_the_new_one_and_in_the_window() {
        let nine = |count| {
            let choices = (0..count).map(|_| Choice::new(Item::More, ""));
            Form::of(&nine::arrange(choices.collect(), 0, Heart::default()), None)
        };
        let room = Bounds::from_corners(pos(40., 80.), pos(1140., 660.));
        let full = nine(8);
        for center in [pos(600., 380.), pos(200., 230.), pos(980., 500.)] {
            for way in (0..8).map(|n| n as f32 * PI / 4.) {
                let places = perches(&full, center, &[way, 0.75 * PI], room);
                assert_eq!(places.len(), 2);
                assert!(between(places[0], places[1]) > NEAR);
                for place in places {
                    assert!(room.contains(&place));
                    assert!(between(center, place) > Cut::of(8.).tip + BUD);
                }
            }
        }
        let straight = perches(&full, pos(600., 380.), &[0.], room);
        assert!(between(straight[0], pos(352., 380.)) < 0.1);
        let close = perches(&nine(2), pos(600., 380.), &[0.], room);
        assert!(close[0].x > straight[0].x);
    }
}
