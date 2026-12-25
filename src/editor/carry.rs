use super::{
    motion::Slide,
    placement::{Spot, free_position, window},
    *,
};
use std::time::Instant;

const FIRM: f64 = 4.;

pub(super) struct Carry {
    anchor: Pos,
    grip: String,
    starts: HashMap<String, Pos>,
    pub moved: bool,
}

impl Carry {
    pub fn grip(&self) -> &String {
        &self.grip
    }

    pub fn cards(&self) -> impl Iterator<Item = &String> {
        self.starts.keys()
    }

    pub fn shift(&mut self, by: Pos) {
        self.anchor -= by;
        self.starts.values_mut().for_each(|start| *start -= by);
    }

    pub fn holds(&self, id: &str) -> bool {
        self.starts.contains_key(id)
    }
}

pub(super) struct Flight {
    at: Pos,
    from: Pos,
    glide: Option<Slide>,
    height: Slide,
}

impl Flight {
    fn hold(&mut self, at: Pos, now: Instant) {
        self.at = at;
        self.glide = None;
        self.height.go(1., motion::span(motion::QUICK), now);
    }

    fn fall(&mut self, home: Pos, now: Instant) -> bool {
        let span = motion::span(motion::TRAVEL);
        let glide = *self.glide.get_or_insert_with(|| {
            self.from = self.at;
            Slide::new(0., 1., span, now)
        });
        self.height.go(0., span, now);
        self.at = self.from + (home - self.from) * glide.at(now);
        glide.moving(now)
    }
}

fn landing(cards: &[Spot], others: &[Spot], way: Pos) -> Pos {
    let aim = snap_to_grid(way);
    if aim == Pos::default() {
        return aim;
    }
    let fixed: Vec<_> = others.iter().map(|card| card.room_beside(cards)).collect();
    let cards: Vec<_> = cards.iter().map(|card| card.footprint).collect();
    free_position(&cards, &fixed, aim)
}

impl Editor {
    pub(super) fn seen_at(&self, id: &str) -> Option<Pos> {
        let flight = self.afloat.get(id).map(|flight| flight.at);
        flight.or_else(|| self.positions.get(id).copied())
    }

    pub(super) fn floats(&self, id: &str) -> bool {
        self.afloat.contains_key(id)
    }

    pub(super) fn height_of(&self, id: &str, now: Instant) -> f32 {
        let flight = self.afloat.get(id);
        flight.map_or(0., |flight| flight.height.at(now))
    }

    pub(super) fn aloft(&self) -> bool {
        matches!(&self.drag, Some(Drag::Move(carry)) if carry.moved)
    }

    pub(super) const fn carries(&self) -> bool {
        matches!(self.drag, Some(Drag::Move(_)))
    }

    pub(super) fn take_hold(&mut self, grip: String, anchor: Pos) {
        let starts = self.selected.iter();
        let starts = starts.filter_map(|id| Some((id.clone(), self.seen_at(id)?)));
        let starts: HashMap<_, _> = starts.collect();
        if !self.afloat.is_empty() {
            let caught = self.afloat.iter_mut();
            for (_, flight) in caught.filter(|(id, _)| starts.contains_key(*id)) {
                flight.glide = None;
            }
        }
        self.drag = Some(Drag::Move(Carry {
            anchor,
            grip,
            starts,
            moved: false,
        }));
    }

    pub(super) fn put_in_hand(&mut self, cards: &HashSet<String>, corner: Pos, grip: Pos) {
        let anchor = self.camera.unproject(self.pointer);
        let way = anchor - grip - corner;
        let starts = cards.iter();
        let starts = starts.filter_map(|id| Some((id.clone(), *self.positions.get(id)? + way)));
        let Some(first) = cards.iter().next().cloned() else {
            return;
        };
        self.drag = Some(Drag::Move(Carry {
            anchor,
            grip: first,
            starts: starts.collect(),
            moved: true,
        }));
        self.carry();
    }

    pub(super) fn carry(&mut self) {
        let pointer = self.camera.unproject(self.pointer);
        let Some(Drag::Move(carry)) = &mut self.drag else {
            return;
        };
        let press = self.camera.project(carry.anchor);
        carry.moved |= (self.pointer - press).magnitude() >= FIRM;
        if !carry.moved {
            return;
        }
        let way = pointer - carry.anchor;
        let still = |(id, start): (&String, &Pos)| {
            let flight = self.afloat.get(id);
            flight.is_some_and(|flight| flight.glide.is_none() && flight.at == *start + way)
        };
        if carry.starts.iter().all(still) {
            return;
        }
        let now = Instant::now();
        for (id, start) in &carry.starts {
            let flight = self.afloat.entry(id.clone()).or_insert_with(|| Flight {
                at: *start,
                from: *start,
                glide: None,
                height: Slide::rest(0.),
            });
            flight.hold(*start + way, now);
        }
    }

    pub(super) fn fly(&mut self, now: Instant) -> bool {
        self.carry();
        if self.afloat.is_empty() {
            return false;
        }
        let held = |id: &String| matches!(&self.drag, Some(Drag::Move(carry)) if carry.holds(id));
        if self.afloat.keys().all(held) {
            let mut flights = self.afloat.values();
            return flights.any(|flight| flight.height.moving(now));
        }
        self.afloat.retain(|id, flight| {
            if matches!(&self.drag, Some(Drag::Move(carry)) if carry.holds(id)) {
                return true;
            }
            let home = self.positions.get(id);
            home.is_some_and(|home| flight.fall(*home, now))
        });
        true
    }

    pub(super) fn land(&mut self, carry: &Carry) {
        let new = self.hand.take().is_some();
        let spot = |id: &String| Some(Spot::of(self.layouts.get(id)?, *self.positions.get(id)?));
        let cards: Vec<_> = carry.starts.keys().filter_map(spot).collect();
        let gripped = self.seen_at(&carry.grip);
        let (Some(at), Some(home)) = (gripped, self.positions.get(&carry.grip)) else {
            return;
        };
        if !carry.moved {
            return;
        }
        let others = self.others(self.open_group(), |id| carry.holds(id));
        let way = landing(&cards, &others, at - *home);
        if way == Pos::default() {
            return;
        }
        if !new {
            self.record_step("move");
        }
        for id in carry.starts.keys() {
            if let Some(at) = self.positions.get_mut(id) {
                *at += way;
            }
        }
        let (Some(layout), Some(at), Some(view)) = (
            self.layouts.get(&carry.grip),
            self.positions.get(&carry.grip),
            self.viewport.size(),
        ) else {
            return;
        };
        let (card, seen) = (layout.bounds + *at, self.destination());
        if !seen.unproject_bounds(window(view)).intersects(&card) {
            self.reveal(card, view);
        }
    }

    pub(super) fn held_block(&self) -> Option<(Bounds<Pixels>, Pos)> {
        let Some(Drag::Move(carry)) = &self.drag else {
            return None;
        };
        let cards = self.groupable();
        let spots = cards.iter().filter_map(|id| {
            let at = *carry.starts.get(id)?;
            Some(Spot::of(self.layouts.get(id)?, at).footprint)
        });
        Some((spots.reduce(|a, b| a.union(&b))?, carry.anchor))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spot(x: f32, y: f32, width: f32, height: f32) -> Spot {
        let face = Bounds::new(pos(x, y), size(px(width), px(height)));
        let footprint = Bounds::new(
            face.origin - pos(10., 0.),
            face.size + size(px(20.), px(0.)),
        );
        Spot { face, footprint }
    }

    #[test]
    fn a_card_dropped_on_another_settles_in_the_nearest_free_place() {
        let card = spot(0., 0., 220., 132.);
        let other = spot(440., 0., 220., 132.);
        assert_eq!(landing(&[card], &[other], pos(300., 9.)), pos(176., 0.));
        assert_eq!(landing(&[card], &[other], pos(437., 90.)), pos(440., 154.));
        assert_eq!(landing(&[card], &[other], pos(437., 400.)), pos(440., 396.));
    }

    #[test]
    fn cards_that_lie_close_stay_close() {
        let card = spot(-40., -100., 344., 132.);
        let other = spot(314., -100., 322., 328.);
        assert_eq!(landing(&[card], &[other], pos(6., -8.)), Pos::default());
        assert_eq!(landing(&[card], &[other], pos(0., 25.)), pos(0., 22.));
        assert_eq!(landing(&[card], &[other], pos(40., 25.)), pos(0., 22.));
    }

    #[test]
    fn a_selection_settles_as_one_and_takes_a_card_into_its_gap() {
        let cards = [spot(0., 0., 220., 132.), spot(660., 0., 220., 132.)];
        let between = spot(330., 660., 220., 132.);
        let way = pos(0., 660.);
        assert_eq!(landing(&cards, &[between], way), way);
        let under = spot(0., 660., 220., 132.);
        assert_eq!(landing(&cards, &[under], pos(0., 638.)), pos(0., 506.));
    }
}
