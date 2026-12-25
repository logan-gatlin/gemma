use super::{
    art::Art,
    flower::{Bloom, HUB, MIDDLE, Nine, Pose, Stem, TIP, toward},
    menu::{Choices, Page},
    *,
};
use std::f32::consts::PI;

const BUD: f32 = 34.;
const STALK: f32 = 78.;
const NEAR: f32 = 62.;
const BENDS: [f32; 13] = [
    0., 0.35, -0.35, 0.7, -0.7, 1.05, -1.05, 1.5, -1.5, 2., -2., 2.6, -2.6,
];

pub(super) struct Level {
    pub page: Page,
    pub turn: usize,
    pub seat: usize,
    pub heart: Option<(Art, u32)>,
    pub home: Pos,
    pub bloom: Bloom,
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
        }
    }
}

fn between(from: Pos, to: Pos) -> f32 {
    (to - from).magnitude() as f32
}

fn perches(nine: &Nine, center: Pos, seats: &[usize], room: Bounds<Pixels>) -> Vec<Pos> {
    let origin = Pos::default();
    let spread = |way: f32| {
        let seats = (0..9).filter(|seat| *seat != HUB && nine[*seat].is_some());
        let near = seats.into_iter().any(|seat| {
            let petal = toward(origin, seat, 1., 0.);
            let petal = f32::from(petal.y).atan2(f32::from(petal.x));
            let apart = (petal - way).rem_euclid(2. * PI);
            apart.min(2. * PI - apart) < 0.6
        });
        if near { TIP } else { MIDDLE }
    };
    let mut perches: Vec<Pos> = vec![];
    for seat in seats.iter().rev() {
        let before = perches.last().copied();
        let root = before.unwrap_or(center);
        let back = toward(origin, *seat, -1., 0.);
        let back = f32::from(back.y).atan2(f32::from(back.x));
        let at = |bend: &f32| {
            let way = back + bend;
            let far = if before.is_some() { 24. } else { spread(way) };
            root + pos(way.cos(), way.sin()) * (far + STALK)
        };
        let fits = |at: &Pos| {
            let way = *at - center;
            let way = f32::from(way.y).atan2(f32::from(way.x));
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
        (self.moved, self.tap, self.rest) = (false, false, None);
        self.since = Instant::now();
    }

    pub fn lead(&mut self, seat: usize, heart: (Art, u32), (page, turn): (Page, usize), at: Pos) {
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
        };
        self.now.home = self.center;
        self.stem.push(std::mem::replace(&mut self.now, next));
        self.restart(at, at);
    }

    pub fn go_back(&mut self, level: usize, at: Option<Pos>, pointer: Pos) {
        while self.stem.len() > level {
            let below = self.stem.pop().expect("a level");
            let left = std::mem::replace(&mut self.now, below);
            self.gone.push((self.stem.len() + 1, left));
        }
        self.restart(at.unwrap_or(self.now.home), pointer);
    }

    fn seats(&self) -> Vec<usize> {
        let levels = self.stem.iter().skip(1).chain([&self.now]);
        let seats = levels.map(|level| level.seat);
        seats.take(self.stem.len()).collect()
    }

    pub fn level_at(&self, at: Pos) -> Option<usize> {
        let near = |level: &Level| between(level.bloom.at(), at) < BUD;
        self.stem.iter().position(near)
    }

    pub fn grow(&mut self, nine: &Nine, room: Bounds<Pixels>, lit: Option<usize>) -> bool {
        let now = Instant::now();
        let over = self.level_at(self.pointer).filter(|_| self.moved);
        let seats = self.seats();
        let perches = perches(nine, self.center, &seats, room);
        let mut moving =
            self.now
                .bloom
                .step(now, self.center, Pose::Open(lit.filter(|_| over.is_none())));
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
            moving |= gone[n].1.bloom.step(now, to, Pose::Gone);
        }
        gone.retain(|(_, level)| !level.bloom.gone());
        self.gone = gone;
        moving || !self.gone.is_empty()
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
    };

    #[test]
    fn earlier_flowers_stay_clear_of_the_new_one_and_in_the_window() {
        let nine = |count| {
            let choices = (0..count).map(|_| Choice::new(Item::More, ""));
            nine::arrange(choices.collect(), 0, None)
        };
        let room = Bounds::from_corners(pos(40., 80.), pos(1140., 660.));
        let full = nine(8);
        for center in [pos(600., 380.), pos(200., 230.), pos(980., 500.)] {
            for seat in [0, 1, 2, 3, 5, 6, 7, 8] {
                let places = perches(&full, center, &[seat, 6], room);
                assert_eq!(places.len(), 2);
                assert!(between(places[0], places[1]) > NEAR);
                for place in places {
                    assert!(room.contains(&place));
                    assert!(between(center, place) > TIP + BUD);
                }
            }
        }
        let straight = perches(&full, pos(600., 380.), &[5], room);
        assert!(between(straight[0], pos(346., 380.)) < 0.1);
        let close = perches(&nine(1), pos(600., 380.), &[5], room);
        assert!(close[0].x > straight[0].x);
    }
}
