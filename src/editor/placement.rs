use super::*;
use gpui::{Along, Axis};

const CARD_GAP: f32 = 20.;
const LEASH: f32 = 2. * GRID;
const STRAY: f32 = 10. * GRID;
const MARGIN: f32 = 16.;
const HAIR: f32 = 0.01;

pub(super) fn window(view: gpui::Size<Pixels>) -> Bounds<Pixels> {
    let end = point(view.width, view.height) - pos(MARGIN, MARGIN);
    Bounds::from_corners(pos(MARGIN, BAR + MARGIN), end)
}

#[derive(Clone, Copy)]
pub(super) struct Spot {
    pub face: Bounds<Pixels>,
    pub footprint: Bounds<Pixels>,
}

impl Spot {
    pub fn of(card: &CardLayout, at: Pos) -> Self {
        Self {
            face: card.bounds + at,
            footprint: card.footprint() + at,
        }
    }

    pub fn room(&self) -> Bounds<Pixels> {
        self.footprint.dilate(px(CARD_GAP))
    }

    pub fn room_beside(&self, cards: &[Self]) -> Bounds<Pixels> {
        let room = self.room();
        let (mut start, mut end) = (room.origin, room.bottom_right());
        for card in cards {
            if !card.footprint.intersects(&room) || card.face.intersects(&self.face) {
                continue;
            }
            let (low, high) = (card.footprint.origin, card.footprint.bottom_right());
            let before = self.face.origin - card.face.bottom_right();
            let after = card.face.origin - self.face.bottom_right();
            let apart = |axis| before.along(axis).max(after.along(axis));
            let axis = if apart(Axis::Horizontal) > apart(Axis::Vertical) {
                Axis::Horizontal
            } else {
                Axis::Vertical
            };
            if before.along(axis) > after.along(axis) {
                start = start.apply_along(axis, |v| v.max(high.along(axis) + px(HAIR)));
            } else {
                end = end.apply_along(axis, |v| v.min(low.along(axis) - px(HAIR)));
            }
        }
        Bounds::from_corners(start, end)
    }
}

impl std::ops::Add<Pos> for Spot {
    type Output = Self;

    fn add(self, way: Pos) -> Self {
        Self {
            face: self.face + way,
            footprint: self.footprint + way,
        }
    }
}

pub(super) fn place_in_view(
    camera: Camera,
    view: gpui::Size<Pixels>,
    footprint: Bounds<Pixels>,
    fixed: &[Bounds<Pixels>],
    aim: Pos,
) -> Option<Pos> {
    let window = window(view);
    let first = camera.unproject(window.origin) - footprint.origin;
    let last = camera.unproject(window.bottom_right()) - footprint.bottom_right();
    let first = first.map(|v| (v / GRID).ceil() * GRID);
    let last = last.map(|v| (v / GRID).floor() * GRID);
    if last.x < first.x || last.y < first.y {
        return None;
    }
    let whole = |at: Pos| at == at.clamp(&first, &last);
    let start = aim.clamp(&first, &last);
    let reach = (last.x - first.x).max(last.y - first.y);
    nearest(start, reach, |at| {
        whole(at) && fits(&[footprint], fixed, at)
    })
}

fn fits(cards: &[Bounds<Pixels>], fixed: &[Bounds<Pixels>], delta: Pos) -> bool {
    cards.iter().all(|card| {
        let moved = *card + delta;
        fixed.iter().all(|other| !other.intersects(&moved))
    })
}

fn nearest(target: Pos, reach: Pixels, suits: impl Fn(Pos) -> bool) -> Option<Pos> {
    let mut best: Option<(f64, Pos)> = None;
    for ring in 0.. {
        let r = ring as f32 * GRID;
        if px(r) > reach || best.is_some_and(|(far, _)| far <= f64::from(r)) {
            break;
        }
        for offset in 0..=ring {
            let d = offset as f32 * GRID;
            let far = f64::from(r).hypot(f64::from(d));
            if best.is_some_and(|(best, _)| best <= far) {
                break;
            }
            let found = [d, -d]
                .into_iter()
                .flat_map(|d| [pos(r, d), pos(-r, d), pos(d, r), pos(d, -r)])
                .find(|way| suits(target + *way));
            best = found.map(|way| (far, target + way)).or(best);
        }
    }
    best.map(|(_, at)| at)
}

pub(super) fn free_position(
    cards: &[Bounds<Pixels>],
    fixed: &[Bounds<Pixels>],
    target: Pos,
) -> Pos {
    nearest(target, Pixels::MAX, |at| fits(cards, fixed, at)).expect("an endless canvas")
}

fn slide(cards: &[Bounds<Pixels>], fixed: &[Bounds<Pixels>], target: Pos) -> Pos {
    if fits(cards, fixed, target) {
        return target;
    }
    let mut moved = Pos::default();
    for axis in [Axis::Horizontal, Axis::Vertical, Axis::Horizontal] {
        let mut travel = target.along(axis) - moved.along(axis);
        if travel == px(0.) {
            continue;
        }
        let cross = axis.invert();
        for card in cards {
            let card = *card + moved;
            for other in fixed {
                if card.bottom_right().along(cross) <= other.origin.along(cross)
                    || card.origin.along(cross) >= other.bottom_right().along(cross)
                {
                    continue;
                }
                let before = other.origin.along(axis) - card.bottom_right().along(axis);
                let after = other.bottom_right().along(axis) - card.origin.along(axis);
                if before >= px(0.) {
                    travel = travel.min((before / GRID).floor() * GRID);
                } else if after <= px(0.) {
                    travel = travel.max((after / GRID).ceil() * GRID);
                }
            }
        }
        moved = moved.apply_along(axis, |v| v + travel);
    }
    free_position(cards, fixed, moved)
}

pub(super) fn part(cards: &[Spot]) -> Vec<Pos> {
    let mut order: Vec<_> = (0..cards.len()).collect();
    let corner = |i: &usize| f32::from(cards[*i].face.origin.x + cards[*i].face.origin.y);
    order.sort_by(|a, b| corner(a).total_cmp(&corner(b)));
    let mut ways = vec![Pos::default(); cards.len()];
    let mut settled: Vec<Spot> = Vec::with_capacity(cards.len());
    for i in order {
        let mut way = Pos::default();
        let card = loop {
            let card = cards[i] + way;
            let Some(other) = settled.iter().find(|s| s.face.intersects(&card.face)) else {
                break card;
            };
            let right = other.footprint.right() - card.footprint.left();
            let down = other.footprint.bottom() - card.footprint.top();
            let clear = |v: Pixels| ((v + px(CARD_GAP)) / GRID).ceil() * GRID;
            if right < down {
                way.x += clear(right);
            } else {
                way.y += clear(down);
            }
        };
        ways[i] = way;
        settled.push(card);
    }
    ways
}

pub(super) struct GroupMove {
    pub anchor: Pos,
    pub origins: HashMap<String, Pos>,
}

impl GroupMove {
    pub fn apply(
        &self,
        pointer: Pos,
        positions: &mut HashMap<String, Pos>,
        footprint: impl Fn(&str) -> Bounds<Pixels>,
        fixed: &[Bounds<Pixels>],
    ) {
        let target = snap_to_grid(pointer - self.anchor);
        if target == Pos::default() {
            for (id, origin) in &self.origins {
                if let Some(at) = positions.get_mut(id) {
                    *at = *origin;
                }
            }
            return;
        }
        let mut cards = Vec::with_capacity(self.origins.len());
        let mut current = Pos::default();
        for (id, origin) in &self.origins {
            if let Some(&at) = positions.get(id) {
                current = at - *origin;
                cards.push(footprint(id) + at);
            }
        }
        let movement = slide(&cards, fixed, target - current);
        for id in self.origins.keys() {
            if let Some(at) = positions.get_mut(id) {
                *at += movement;
            }
        }
    }
}

impl Editor {
    pub(super) fn others(&self, canvas: Option<&str>, moving: impl Fn(&str) -> bool) -> Vec<Spot> {
        let routes = &self.worker.snapshot.routes;
        self.positions
            .iter()
            .filter(|(id, _)| routes.home(id) == canvas && !moving(id))
            .map(|(id, at)| Spot::of(&self.layouts[id], *at))
            .chain(self.arriving(canvas))
            .collect()
    }

    pub(super) fn part_cards(&mut self) -> bool {
        if !self.crowded || self.worker.awaits_faces() || self.drag.is_some() || self.film.is_some()
        {
            return false;
        }
        self.crowded = false;
        let routes = &self.worker.snapshot.routes;
        let mut canvases: HashMap<_, Vec<_>> = HashMap::new();
        for id in self.order.iter() {
            if let (Some(at), Some(layout)) = (self.positions.get(id), self.layouts.get(id)) {
                let cards = canvases.entry(routes.home(id)).or_default();
                cards.push((id.clone(), Spot::of(layout, *at)));
            }
        }
        let mut moves = vec![];
        for cards in canvases.into_values() {
            let spots: Vec<_> = cards.iter().map(|(_, spot)| *spot).collect();
            let ways = cards.into_iter().zip(part(&spots));
            moves.extend(ways.filter(|(_, way)| *way != Pos::default()));
        }
        for ((id, _), way) in &moves {
            let at = self.positions.get_mut(id).expect("a card on the canvas");
            if let Some(placed) = self.placed.get_mut(id).filter(|placed| *placed == at) {
                *placed += *way;
            }
            *at += *way;
        }
        !moves.is_empty()
    }

    pub(super) fn arriving(&self, canvas: Option<&str>) -> Vec<Spot> {
        let adds = self.worker.pending_adds(canvas);
        adds.filter_map(|(kind, saved, at)| {
            let layout = self.held_layout(kind, saved.map(|saved| &**saved), false)?;
            Some(Spot::of(layout, at))
        })
        .collect()
    }

    fn rest(&self, ids: &HashSet<&str>) -> Vec<Bounds<Pixels>> {
        let cards = self.others(self.open_group(), |id| ids.contains(id));
        cards.iter().map(Spot::room).collect()
    }

    fn footprint_of(&self, id: &str) -> Option<Bounds<Pixels>> {
        Some(self.layouts.get(id)?.footprint() + *self.positions.get(id)?)
    }

    fn onward<'a>(&'a self, first: &'a str, wall: Pixels) -> HashSet<&'a str> {
        let mut found = HashSet::from([first]);
        let mut open = vec![first];
        while let Some(id) = open.pop() {
            for wire in &self.worker.snapshot.graph.connections {
                let next = wire.to.node.as_str();
                let beyond = |face: Bounds<Pixels>| face.left() >= wall;
                if wire.from.node == id
                    && self.footprint_of(next).is_some_and(beyond)
                    && found.insert(next)
                {
                    open.push(next);
                }
            }
        }
        found
    }

    pub(super) fn gap(&self, footprint: Bounds<Pixels>, aim: Pos) -> Option<Pos> {
        let Some(WireSource::Insert(wire)) = &self.wire_source else {
            return None;
        };
        let before = self.footprint_of(&wire.from.node)?.right();
        let after = self.footprint_of(&wire.to.node)?.left();
        if after < before {
            return None;
        }
        let least = ((before + px(LEASH) - footprint.left()) / GRID).ceil() * GRID;
        let most = ((after - px(LEASH) - footprint.right()) / GRID).floor() * GRID;
        let aim = snap_to_grid(aim - footprint.center());
        let at = point(aim.x.min(most).max(least), aim.y);
        let fixed = self.rest(&self.onward(&wire.to.node, after));
        fits(&[footprint], &fixed, at).then_some(at)
    }

    pub(super) fn make_room(&mut self, id: &str, former: &[Connection]) {
        let graph = &self.worker.snapshot.graph;
        let into = |wire: &&Connection| wire.to.node == id;
        let out = |wire: &&Connection| wire.from.node == id;
        let Some(next) = graph.connections.iter().filter(out).find_map(|next| {
            let mut wires = graph.connections.iter().filter(into);
            let split = |wire: &Connection| {
                let mut old = former.iter();
                old.any(|old| old.from == wire.from && old.to == next.to)
            };
            wires.any(split).then(|| next.to.node.clone())
        }) else {
            return;
        };
        let (Some(new), Some(first)) = (self.footprint_of(id), self.footprint_of(&next)) else {
            return;
        };
        let short = new.right() + px(LEASH) - first.left();
        if short <= px(0.) || first.right() <= new.left() {
            return;
        }
        let way = point((short / GRID).ceil() * GRID, px(0.));
        let mut moving = self.onward(&next, first.left());
        moving.remove(id);
        loop {
            let moved: Vec<_> = (moving.iter())
                .filter_map(|id| Some(self.footprint_of(id)?.dilate(px(CARD_GAP)) + way))
                .collect();
            let canvas = self.open_group();
            let pushed = self.positions.keys().map(String::as_str).find(|other| {
                *other != id
                    && !moving.contains(other)
                    && self.worker.snapshot.routes.home(other) == canvas
                    && self.footprint_of(other).is_some_and(|card| {
                        card.left() >= first.left() && moved.iter().any(|m| m.intersects(&card))
                    })
            });
            let Some(pushed) = pushed else {
                break;
            };
            moving.insert(pushed);
        }
        let moving: Vec<_> = moving.into_iter().map(str::to_owned).collect();
        let seen = self.cards_seen();
        for id in &moving {
            if let Some(at) = self.positions.get_mut(id) {
                *at += way;
            }
        }
        if moving.iter().any(|id| seen.contains(id)) {
            self.keep_seeing(seen.iter().map(String::as_str).chain([id]));
        }
    }

    fn occupied(&self) -> Vec<Bounds<Pixels>> {
        let cards = self.others(self.open_group(), |_| false);
        cards.iter().map(Spot::room).collect()
    }

    pub(super) fn move_selection(&mut self) {
        let Some(Drag::Move(group)) = &self.drag else {
            return;
        };
        let origins = group.origins.iter();
        let cards = origins.filter_map(|(id, at)| Some(Spot::of(self.layouts.get(id)?, *at)));
        let cards: Vec<_> = cards.collect();
        let others = self.others(self.open_group(), |id| group.origins.contains_key(id));
        let fixed: Vec<_> = others.iter().map(|card| card.room_beside(&cards)).collect();
        group.apply(
            self.camera.unproject(self.pointer),
            &mut self.positions,
            |id| self.layouts[id].footprint(),
            &fixed,
        );
    }

    pub(super) fn aim(&self, aim: Option<Pos>, view: gpui::Size<Pixels>) -> Pos {
        self.camera.unproject(aim.unwrap_or(view.center()))
    }

    pub(super) fn aim_new(
        &self,
        kind: &str,
        saved: Option<&Saved>,
        aim: Option<Pos>,
        view: gpui::Size<Pixels>,
    ) -> Pos {
        match (self.laid, self.jack_of(kind, saved)) {
            (Some(laid), Some(jack)) => laid - jack + self.shape_of(kind, saved).1.center(),
            _ => self.aim(aim, view),
        }
    }

    pub(super) fn room_near(
        &self,
        footprint: Bounds<Pixels>,
        cards: &[Bounds<Pixels>],
        aim: Pos,
        view: Option<gpui::Size<Pixels>>,
    ) -> Pos {
        let aim = snap_to_grid(aim - footprint.center());
        let camera = self.destination();
        let free = free_position(&[footprint], cards, aim);
        let far = |at: Pos| f32::from(at.x - aim.x).hypot(f32::from(at.y - aim.y));
        view.and_then(|view| place_in_view(camera, view, footprint, cards, aim))
            .filter(|at| far(*at) <= far(free) + STRAY)
            .unwrap_or(free)
    }

    pub(super) fn initial_position(&self, kind: &str, aim: Pos, view: gpui::Size<Pixels>) -> Pos {
        let (_, footprint) = self.shape_of(kind, None);
        self.gap(footprint, aim)
            .unwrap_or_else(|| self.block_near(footprint, aim, view))
    }

    pub(super) fn block_near(
        &self,
        block: Bounds<Pixels>,
        aim: Pos,
        view: gpui::Size<Pixels>,
    ) -> Pos {
        self.room_near(block, &self.occupied(), aim, Some(view))
    }

    pub(super) fn shape_of(
        &self,
        kind: &str,
        saved: Option<&Saved>,
    ) -> (Bounds<Pixels>, Bounds<Pixels>) {
        let plain = Bounds::new(Pos::default(), size(px(FALLBACK_WIDTH), px(HEADER)));
        let card = self.held_layout(kind, saved, false);
        let card = card.or_else(|| self.library_layouts.get(kind));
        card.map_or((plain, plain), |card| (card.header, card.footprint()))
    }

    pub(super) fn drop_position(
        &self,
        kind: &str,
        saved: Option<&Saved>,
        initial: Pos,
        press: Pos,
    ) -> Pos {
        let (header, footprint) = self.shape_of(kind, saved);
        let delta = self.pointer - press;
        let target = if delta.x.abs().max(delta.y.abs()) <= px(4.) {
            initial
        } else {
            snap_to_grid(self.camera.unproject(self.pointer) - header.center())
        };
        let fixed = self.occupied();
        free_position(&[footprint], &fixed, target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
        Bounds::new(pos(x, y), size(px(width), px(height)))
    }

    #[test]
    fn cards_that_have_grown_push_only_what_they_hide() {
        let spot = |(x, y, width, height)| {
            let face = card(x, y, width, height);
            let footprint = Bounds::new(
                face.origin - pos(10., 0.),
                face.size + size(px(20.), px(0.)),
            );
            Spot { face, footprint }
        };
        let ways = |cards: &[(f32, f32, f32, f32)]| {
            let spots: Vec<_> = cards.iter().copied().map(spot).collect();
            let ways = part(&spots);
            let apart: Vec<_> = spots.iter().zip(&ways).map(|(s, way)| *s + *way).collect();
            for (i, a) in apart.iter().enumerate() {
                assert!(apart[..i].iter().all(|b| !a.face.intersects(&b.face)));
            }
            assert!(part(&apart).iter().all(|way| *way == Pos::default()));
            ways
        };
        let still = Pos::default();
        let close = [
            (0., 0., 302., 200.),
            (0., 205., 302., 200.),
            (310., 0., 90., 90.),
        ];
        assert_eq!(ways(&close), [still; 3]);
        let column = [
            (0., 600., 302., 148.),
            (0., 0., 342., 346.),
            (0., 264., 342., 346.),
        ];
        assert_eq!(ways(&column), [pos(0., 154.), still, pos(0., 110.)]);
        let row = [
            (0., 0., 344., 200.),
            (330., 0., 302., 200.),
            (650., 0., 302., 200.),
        ];
        assert_eq!(ways(&row), [still, pos(66., 0.), pos(88., 0.)]);
        let pile = [(0., 0., 302., 200.); 5];
        assert_eq!(ways(&pile)[0], still);
    }

    #[test]
    fn drags_cross_obstacles_as_soon_as_the_destination_is_clear() {
        let obstacle = card(0., 0., 244., 192.).dilate(px(CARD_GAP));
        for (start, near, far) in [
            (pos(-440., 44.), pos(-176., 44.), pos(264., 44.)),
            (pos(440., 44.), pos(264., 44.), pos(-176., 44.)),
            (pos(22., -440.), pos(22., -132.), pos(22., 220.)),
            (pos(22., 440.), pos(22., 220.), pos(22., -132.)),
        ] {
            let mut positions = HashMap::from([("a".into(), start)]);
            let group = GroupMove {
                anchor: start + pos(30., 12.),
                origins: positions.clone(),
            };
            let extent = |_: &str| card(0., 0., 152., 102.);
            for (target, expected) in [
                ((near + far) * 0.5, near),
                (far, far),
                (far + (near - start), far + (near - start)),
                (start, start),
            ] {
                group.apply(
                    group.anchor + (target - start),
                    &mut positions,
                    extent,
                    &[obstacle],
                );
                assert_eq!(positions["a"], expected);
                assert!(!obstacle.intersects(&(extent("a") + positions["a"])));
            }
        }
    }

    #[test]
    fn dragging_past_a_corner_finishes_before_release_at_any_zoom() {
        let fixed = [card(220., 0., 244., 192.).dilate(px(CARD_GAP))];
        for log_zoom in [-2., -0.5, 0., 2.] {
            let camera = Camera {
                pan: pos(67., -82.),
                log_zoom,
            };
            let mut positions = HashMap::from([("a".into(), Pos::default())]);
            let group = GroupMove {
                anchor: pos(32., 16.),
                origins: positions.clone(),
            };
            let extent = |_: &str| card(0., 0., 152., 102.);
            let pointer = |delta| camera.unproject(camera.project(group.anchor + delta));
            group.apply(pointer(pos(352., 22.)), &mut positions, extent, &fixed);
            assert_eq!(positions["a"], pos(44., 22.));
            for _ in 0..2 {
                group.apply(pointer(pos(352., 242.)), &mut positions, extent, &fixed);
                assert_eq!(positions["a"], pos(352., 242.));
            }
        }
    }

    #[test]
    fn a_group_slides_as_one_and_can_move_into_open_space_again() {
        let mut positions = HashMap::from([("a".into(), pos(0., 0.)), ("b".into(), pos(0., 220.))]);
        let group = GroupMove {
            anchor: pos(30., 12.),
            origins: positions.clone(),
        };
        let extent = |id: &str| {
            if id == "a" {
                card(0., 0., 152., 102.)
            } else {
                card(0., 0., 244., 180.)
            }
        };
        let fixed = [card(352., 264., 148., 172.).dilate(px(CARD_GAP))];
        for (target, expected) in [
            (pos(352., 0.), pos(88., 0.)),
            (pos(352., 44.), pos(88., 44.)),
            (pos(352., 44.), pos(88., 44.)),
            (pos(528., 44.), pos(528., 44.)),
            (pos(88., -176.), pos(88., -176.)),
            (pos(352., -176.), pos(352., -176.)),
        ] {
            group.apply(group.anchor + target, &mut positions, extent, &fixed);
            assert_eq!(positions["a"], expected);
            assert_eq!(positions["b"] - positions["a"], pos(0., 220.));
            for (id, at) in &positions {
                assert!(!fixed[0].intersects(&(extent(id) + *at)));
            }
        }
    }

    #[test]
    fn empty_space_between_selected_cards_is_not_a_solid_obstacle() {
        let moving = [card(0., 0., 152., 102.), card(0., 330., 152., 102.)];
        let fixed = [card(198., 154., 244., 130.).dilate(px(CARD_GAP))];
        assert_eq!(slide(&moving, &fixed, pos(242., 0.)), pos(242., 0.));
    }

    fn spot(x: f32, y: f32, width: f32, height: f32) -> Spot {
        Spot {
            face: card(x, y, width, height),
            footprint: card(x - 12., y, width + 24., height),
        }
    }

    fn drag(start: Spot, others: &[Spot], ways: &[(Pos, Pos)]) {
        let at = start.face.origin;
        let fixed: Vec<_> = others.iter().map(|o| o.room_beside(&[start])).collect();
        let mut positions = HashMap::from([("a".into(), at)]);
        let group = GroupMove {
            anchor: at + pos(30., 12.),
            origins: positions.clone(),
        };
        let footprint = |_: &str| start.footprint - at;
        for (way, expected) in ways {
            group.apply(group.anchor + *way, &mut positions, footprint, &fixed);
            assert_eq!(positions["a"] - at, *expected, "{way:?}");
        }
    }

    #[test]
    fn a_click_moves_no_card_however_close_the_others_are() {
        let start = spot(-40., -100., 344., 132.);
        for other in [
            spot(342., -100., 322., 328.),
            spot(314., -100., 322., 328.),
            spot(-40., 32., 300., 180.),
            spot(100., -40., 322., 328.),
        ] {
            assert!(start.footprint.intersects(&other.room()));
            let still = (Pos::default(), Pos::default());
            let shaken = (pos(3., -2.), Pos::default());
            drag(start, &[other], &[still, shaken]);
            drag(start, &[other], &[(pos(0., -660.), pos(0., -660.)), still]);
        }
    }

    #[test]
    fn a_close_card_moves_freely_but_comes_no_closer() {
        let start = spot(-40., -100., 344., 132.);
        for x in [342., 314.] {
            let other = spot(x, -100., 322., 328.);
            drag(
                start,
                &[other],
                &[
                    (pos(0., 22.), pos(0., 22.)),
                    (pos(-22., 0.), pos(-22., 0.)),
                    (pos(22., 0.), Pos::default()),
                    (pos(66., 44.), pos(0., 44.)),
                    (pos(66., -176.), pos(66., -176.)),
                ],
            );
            let (free, close) = (other.room(), other.room_beside(&[start]));
            assert_eq!(close.top(), free.top());
            assert_eq!(close.bottom_right(), free.bottom_right());
        }
    }

    #[test]
    fn a_card_that_covers_another_leaves_it_when_it_moves() {
        let start = spot(0., 0., 244., 192.);
        let other = spot(100., 60., 244., 192.);
        assert_eq!(other.room_beside(&[start]), other.room());
        let mut positions = HashMap::from([("a".into(), Pos::default())]);
        let group = GroupMove {
            anchor: Pos::default(),
            origins: positions.clone(),
        };
        let fixed = [other.room_beside(&[start])];
        group.apply(pos(22., 0.), &mut positions, |_| start.footprint, &fixed);
        assert!(!other.room().intersects(&(start.footprint + positions["a"])));
    }

    #[test]
    fn a_new_card_goes_next_to_the_pointer_and_stays_in_the_window() {
        let camera = Camera::default();
        let view = size(px(1180.), px(760.));
        let new = card(0., 0., 306., 246.);
        let place = |fixed: &[Bounds<Pixels>], x, y| {
            place_in_view(
                camera,
                view,
                new,
                fixed,
                snap_to_grid(pos(x, y) - new.center()),
            )
        };
        assert_eq!(place(&[], 600., 400.), Some(pos(440., 286.)));
        assert_eq!(place(&[], 1175., 755.), Some(pos(858., 484.)));
        assert_eq!(place(&[], 0., 0.), Some(pos(22., 66.)));
        let other = card(440., 220., 300., 300.).dilate(px(CARD_GAP));
        assert_eq!(place(&[other], 600., 200.), Some(pos(770., 88.)));
        let rows = [(200., 230.), (600., 230.)].map(|(x, y)| card(x, y, 300., 300.));
        assert_eq!(place(&rows, 900., 700.), None);
        let at = free_position(&[new], &rows, snap_to_grid(pos(900., 700.) - new.center()));
        assert_eq!(at, pos(748., 572.));
    }

    #[test]
    fn overlapping_drops_and_resized_cards_find_free_space() {
        let fixed = [
            card(0., 0., 244., 192.),
            card(0., 220., 244., 192.),
            card(-176., 44., 152., 102.),
        ]
        .map(|b| b.dilate(px(CARD_GAP)));
        let new = card(0., 0., 152., 102.);
        let target = pos(44., 110.);
        let at = free_position(&[new], &fixed, target);
        assert_eq!(at, snap_to_grid(at));
        assert!(fixed.iter().all(|other| !other.intersects(&(new + at))));
        assert_eq!(free_position(&[new], &fixed, at), at);
        let enlarged = card(220., 66., 244., 260.);
        let moved = enlarged + slide(&[enlarged], &fixed, pos(22., 0.));
        assert!(fixed.iter().all(|other| !other.intersects(&moved)));
    }
}
