use super::{
    motion::Glide,
    placement::{Spot, free_position, window},
    *,
};
use std::time::{Duration, Instant};

pub(super) const FIRM: f64 = 4.;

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

    pub fn offset(&self) -> Pos {
        self.anchor - self.starts[&self.grip]
    }

    pub fn cards(&self) -> impl Iterator<Item = &String> {
        self.starts.keys()
    }

    pub fn holds(&self, id: &str) -> bool {
        self.starts.contains_key(id)
    }
}

pub(super) struct Flight {
    pub at: Pos,
    from: Pos,
    way: Option<(Pos, Glide)>,
    height: Glide,
    pub scale: f32,
    pub lift: Option<Glide>,
    slot: bool,
}

impl Flight {
    pub fn from(at: Pos) -> Self {
        Self {
            at,
            from: at,
            way: None,
            height: Glide::rest(0.),
            scale: 1.,
            lift: None,
            slot: false,
        }
    }

    fn start(&self) -> Pos {
        self.way.map_or(self.at, |_| self.from)
    }

    fn wait(&mut self, time: Duration) {
        if let Some((_, glide)) = &mut self.way {
            glide.wait(time);
        }
        self.height.wait(time);
    }

    fn hold(&mut self, at: Pos, time: Instant) {
        self.at = at;
        self.way = None;
        self.scale = 1.;
        let span = if self.lift.is_some() {
            motion::span(70)
        } else {
            motion::QUICK
        };
        self.height.coast_to(1., span, time);
    }

    fn fall(&mut self, home: Pos, scale: f32, time: Instant) -> bool {
        let span = if self.slot {
            motion::span(160)
        } else {
            motion::TRAVEL
        };
        let glide = match self.way {
            Some((to, glide)) if self.slot || to == home => glide,
            _ => {
                let glide = Glide::coast(0., 1., span, time);
                (self.from, self.way) = (self.at, Some((home, glide)));
                glide
            }
        };
        self.height.coast_to(0., span, time);
        let t = if self.slot {
            slots::ease(glide.linear(time))
        } else {
            glide.at(time)
        };
        self.at = self.from + (home - self.from) * t;
        self.scale = 1. + (scale - 1.) * t;
        glide.moving(time)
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
        Some(self.pose(id)?.at)
    }

    pub(super) fn floats(&self, id: &str) -> bool {
        self.afloat.contains_key(id)
            || self
                .worker
                .snapshot
                .ancestors(id)
                .any(|host| self.afloat.contains_key(host))
    }

    pub(super) fn height_of(&self, id: &str) -> f32 {
        let flight = self.afloat.get(id);
        flight.map_or(0., |flight| {
            if flight.slot {
                slots::ease(flight.height.linear(self.pace.time))
            } else {
                flight.height.at(self.pace.time)
            }
        })
    }

    pub(super) fn aloft(&self) -> bool {
        matches!(&self.drag, Some(Drag::Move(carry)) if carry.moved)
    }

    pub(super) const fn carries(&self) -> bool {
        matches!(self.drag, Some(Drag::Move(_)))
    }

    pub(super) fn take_hold(&mut self, grip: String, anchor: Pos) {
        let starts = self
            .selected
            .iter()
            .filter(|id| **id == grip || !self.worker.snapshot.parents.contains_key(*id));
        let starts = starts.filter_map(|id| {
            let pose = self.pose(id)?;
            let corner = if !pose.visible {
                anchor - point(self.shown(id)?.bounds.size.width - px(35.5), px(20.5))
            } else {
                anchor - (anchor - pose.at) / pose.scale
            };
            Some((id.clone(), corner))
        });
        let starts: HashMap<_, _> = starts.collect();
        if !self.afloat.is_empty() {
            let caught = self.afloat.iter_mut();
            for (_, flight) in caught.filter(|(id, _)| starts.contains_key(*id)) {
                flight.way = None;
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
            flight.is_some_and(|flight| flight.way.is_none() && flight.at == *start + way)
        };
        if carry.starts.iter().all(still) {
            return;
        }
        let time = self.pace.time;
        for (id, start) in &carry.starts {
            let flight = self
                .afloat
                .entry(id.clone())
                .or_insert_with(|| Flight::from(*start));
            if !flight.slot && self.worker.snapshot.parents.contains_key(id) {
                flight.lift = Some(Glide::coast(1., 0., motion::span(60), time));
                flight.slot = true;
            }
            flight.hold(*start + way, time);
        }
        self.seek_slot();
    }

    pub(super) fn fly(&mut self) -> bool {
        self.carry();
        if self.afloat.is_empty() {
            return false;
        }
        let (time, step) = (self.pace.time, self.pace.step);
        let held = |id: &String| matches!(&self.drag, Some(Drag::Move(carry)) if carry.holds(id));
        let waits = |id: &String, flight: &Flight| {
            let start = self.shown(id).map(|card| card.bounds + flight.start());
            (flight.slot && self.worker.changing_slots())
                || self.grabbed(id)
                || start.is_some_and(|start| self.under_cable(id, start))
        };
        let (mut rises, mut waiting, mut falls) = (false, HashSet::new(), false);
        for (id, flight) in self.afloat.iter() {
            if held(id) {
                rises |= flight.height.moving(time);
            } else if waits(id, flight) {
                waiting.insert(id.clone());
            } else {
                falls = true;
            }
        }
        let flights = self.afloat.quietly().iter_mut();
        for (_, flight) in flights.filter(|(id, _)| waiting.contains(*id)) {
            flight.wait(step);
        }
        if !falls {
            return rises;
        }
        let homes: HashMap<_, _> = self
            .afloat
            .keys()
            .filter_map(|id| Some((id.clone(), self.stowed_pose(id)?)))
            .collect();
        self.afloat.retain(|id, flight| {
            if matches!(&self.drag, Some(Drag::Move(carry)) if carry.holds(id)) {
                return true;
            }
            if waiting.contains(id) {
                return true;
            }
            let Some(home) = homes.get(id) else {
                return false;
            };
            if flight.fall(home.at, home.scale, time) {
                return true;
            }
            if flight.slot && self.worker.snapshot.parents.contains_key(id) {
                self.clamps
                    .closing
                    .insert(id.clone(), Glide::coast(0., 1., motion::span(120), time));
            }
            false
        });
        true
    }

    pub(super) fn group_under(&self, carry: &Carry) -> Option<(&gemma::NodeGroup, bool)> {
        let card = carry.grip();
        if carry.starts.len() != 1 || self.is_end(card) {
            return None;
        }
        let snapshot = &self.worker.snapshot;
        let on = |id: &str| {
            id != card
                && !snapshot.parents.contains_key(id)
                && self.card_bounds(id).contains(&self.pointer)
        };
        let inside = self.open_group().and_then(|id| snapshot.graph.group(id));
        let leaving = inside.filter(|group| on(&group.inlet()) || on(&group.outlet()));
        Some(match leaving {
            Some(group) => (group, false),
            None => (
                snapshot
                    .graph
                    .group(self.group_cards().find(|id| on(id))?)?,
                true,
            ),
        })
    }

    fn through_group(&self, carry: &Carry) -> Option<Edit> {
        let (group, into) = self.group_under(carry)?;
        let card = carry.grip();
        let snapshot = &self.worker.snapshot;
        let (canvas, aim) = if into {
            (Some(group.id.as_str()), self.inside(group)?.center())
        } else {
            (
                snapshot.routes.home(&group.id),
                *self.positions.get(&group.id)?,
            )
        };
        let card_layout = self.layouts.get(card)?;
        let spot = Spot::of(card_layout, Pos::default());
        let others = self.others(canvas, |_| false);
        let fixed: Vec<_> = others
            .iter()
            .map(|other| other.room_beside(&[spot]))
            .collect();
        let at = free_position(
            &[spot.footprint],
            &fixed,
            snap_to_grid(aim - spot.face.center()),
        );
        Some(Edit::MoveCard {
            card: card.clone(),
            group: group.id.clone(),
            into,
            at,
        })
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
        let home = *home;
        if self.land_in_slot() {
            for id in carry.cards() {
                if let Some(flight) = self.afloat.get_mut(id) {
                    flight.slot = true;
                }
            }
            return;
        }
        if !new && let Some(edit) = self.through_group(carry) {
            self.worker.queue(edit);
            return;
        }
        if carry.starts.len() == 1 && self.lift_to_desk(&carry.grip, at) {
            return;
        }
        let others = self.others(self.open_group(), |id| carry.holds(id));
        let way = landing(&cards, &others, at - home);
        let places = carry
            .starts
            .keys()
            .filter_map(|id| self.positions.get(id).copied());
        let way = placement::within(places, way);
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

    #[test]
    fn a_pushed_card_turns_round_where_it_is_and_waits_without_losing_its_way() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut flight = Flight::from(Pos::default());
        assert!(flight.fall(pos(0., 80.), 1., at(0)));
        flight.fall(pos(0., 80.), 1., at(100));
        let half = flight.at;
        flight.wait(Duration::from_millis(500));
        flight.fall(pos(0., 80.), 1., at(600));
        assert!((flight.at - half).magnitude() < 0.01);
        flight.fall(Pos::default(), 1., at(600));
        assert!((flight.at - half).magnitude() < 0.01);
        assert!(!flight.fall(Pos::default(), 1., at(900)));
        assert_eq!(flight.at, Pos::default());
    }
}
