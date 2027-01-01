use super::*;
use gpui::{Along, Axis};

const CARD_GAP: f32 = 20.;
const LEASH: f32 = 2. * GRID;
const STRAY: f32 = 10. * GRID;
const MARGIN: f32 = 16.;
const HAIR: f32 = 0.01;

pub(super) fn within(points: impl Iterator<Item = Pos>, by: Pos) -> Pos {
    let limit = px(gemma::Sheet::REACH as f32);
    points.fold(by, |by, at| {
        let axis = |v: Pixels, d: Pixels| d.clamp(-limit - v, limit - v);
        point(axis(at.x, by.x), axis(at.y, by.y))
    })
}

pub(super) fn dragged(delta: Pos) -> bool {
    delta.x.abs().max(delta.y.abs()) > px(5.)
}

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

pub(super) enum Placement {
    Given,
    Read,
    Found,
    New,
    Grown(Bounds<Pixels>),
}

impl Placement {
    pub fn read(&self) -> bool {
        matches!(self, Self::Read | Self::Found)
    }
}

pub(super) struct Seated {
    spot: Spot,
    stood: Option<Bounds<Pixels>>,
}

impl Seated {
    fn of(card: &CardLayout, at: Pos, seat: Option<&Placement>) -> Self {
        let stood = match seat {
            None | Some(Placement::Given) => Some(card.bounds),
            Some(Placement::Grown(bounds)) => Some(*bounds),
            Some(Placement::Read | Placement::Found | Placement::New) => None,
        };
        Self {
            spot: Spot::of(card, at),
            stood: stood.map(|bounds| bounds + at),
        }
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
    let start = aim.clamp(&first, &last);
    let cells = |from: Pixels, to: Pixels| ((to - from) / px(GRID)).round() as i32;
    let limits = [
        [cells(start.x, first.x), cells(start.x, last.x)],
        [cells(start.y, first.y), cells(start.y, last.y)],
    ];
    nearest(&[footprint], fixed, start, limits)
}

fn fits(cards: &[Bounds<Pixels>], fixed: &[Bounds<Pixels>], delta: Pos) -> bool {
    cards.iter().all(|card| {
        let moved = *card + delta;
        fixed.iter().all(|other| !other.intersects(&moved))
    })
}

type Cells = [[i32; 2]; 2];

const ENDLESS: Cells = [[i32::MIN, i32::MAX]; 2];

fn blocked(card: Bounds<Pixels>, other: &Bounds<Pixels>) -> Cells {
    let hair = HAIR / GRID;
    let span = |before: Pixels, after: Pixels| {
        [
            (before / px(GRID) + hair).floor() as i32 + 1,
            (after / px(GRID) - hair).ceil() as i32 - 1,
        ]
    };
    [
        span(other.left() - card.right(), other.right() - card.left()),
        span(other.top() - card.bottom(), other.bottom() - card.top()),
    ]
}

fn nearest_within(reach: i32, blocks: &[Cells], limits: &Cells) -> Option<[i32; 2]> {
    let row = 2 * reach as usize + 2;
    let mut covers = vec![0_i32; row * row];
    let index = |x: i32, y: i32| (y + reach) as usize * row + (x + reach) as usize;
    for block in blocks {
        let [[left, right], [top, bottom]] =
            block.map(|[first, last]| [first.max(-reach), last.min(reach) + 1]);
        if left < right && top < bottom {
            covers[index(left, top)] += 1;
            covers[index(right, top)] -= 1;
            covers[index(left, bottom)] -= 1;
            covers[index(right, bottom)] += 1;
        }
    }
    let mut above = vec![0; row];
    let mut best = None;
    for y in -reach..=reach {
        let mut sum = 0;
        for x in -reach..=reach {
            sum += covers[index(x, y)];
            let covered = &mut above[(x + reach) as usize];
            *covered += sum;
            let allowed = |v: i32, [first, last]: [i32; 2]| first <= v && v <= last;
            if *covered == 0 && allowed(x, limits[0]) && allowed(y, limits[1]) {
                let far = (x * x + y * y, y.abs() > x.abs(), x < 0, y < 0);
                if best.is_none_or(|(least, _)| far < least) {
                    best = Some((far, [x, y]));
                }
            }
        }
    }
    best.map(|(_, cell)| cell)
}

fn nearest(
    cards: &[Bounds<Pixels>],
    fixed: &[Bounds<Pixels>],
    target: Pos,
    limits: Cells,
) -> Option<Pos> {
    let cards = cards.iter().map(|card| *card + target);
    let pairs = cards.flat_map(|card| fixed.iter().map(move |other| blocked(card, other)));
    let blocks: Vec<_> = pairs.collect();
    let whole = limits.as_flattened().iter().map(|edge| edge.unsigned_abs());
    let whole = whole.max().unwrap_or_default();
    let mut reach = 16;
    loop {
        let all = whole <= reach as u32;
        let best = nearest_within(reach, &blocks, &limits);
        if let Some([x, y]) = best.filter(|[x, y]| all || x * x + y * y <= reach * reach) {
            return Some(target + pos(x as f32 * GRID, y as f32 * GRID));
        }
        if all {
            return None;
        }
        reach *= 2;
    }
}

pub(super) fn free_position(
    cards: &[Bounds<Pixels>],
    fixed: &[Bounds<Pixels>],
    target: Pos,
) -> Pos {
    nearest(cards, fixed, target, ENDLESS).expect("an endless canvas")
}

fn tidy(cards: &[Spot], placed: usize) -> Vec<Pos> {
    let mut lying: Vec<Spot> = Vec::with_capacity(cards.len());
    let mut hidden = vec![];
    for (i, card) in cards.iter().enumerate() {
        if i >= placed || lying.iter().any(|other| other.face.intersects(&card.face)) {
            hidden.push(i);
        } else {
            lying.push(*card);
        }
    }
    let mut ways = vec![Pos::default(); cards.len()];
    for i in hidden {
        let rooms = lying.iter().map(|other| other.room_beside(&[cards[i]]));
        let rooms: Vec<_> = rooms.collect();
        ways[i] = free_position(&[cards[i].footprint], &rooms, Pos::default());
        lying.push(cards[i] + ways[i]);
    }
    ways
}

fn part(cards: &[Seated]) -> Vec<Pos> {
    let mut order: Vec<_> = (0..cards.len()).collect();
    let corner = |i: &usize| {
        let face = cards[*i].spot.face;
        f32::from(face.origin.x + face.origin.y)
    };
    order.sort_by(|a, b| corner(a).total_cmp(&corner(b)));
    let stood = |a: usize, b: usize| {
        let both = cards[a].stood.zip(cards[b].stood);
        both.is_some_and(|(a, b)| a.intersects(&b))
    };
    let mut ways = vec![Pos::default(); cards.len()];
    let mut settled: Vec<(usize, Spot)> = Vec::with_capacity(cards.len());
    for i in order {
        let mut way = Pos::default();
        let card = loop {
            let card = cards[i].spot + way;
            let mut others = settled.iter();
            let hides =
                |(j, other): &&(usize, Spot)| other.face.intersects(&card.face) && !stood(i, *j);
            let Some((_, other)) = others.find(hides) else {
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
        settled.push((i, card));
    }
    ways
}

impl Editor {
    pub(super) fn others(&self, canvas: Option<&str>, moving: impl Fn(&str) -> bool) -> Vec<Spot> {
        let routes = &self.worker.snapshot.routes;
        self.positions
            .iter()
            .filter(|(id, _)| {
                routes.home(id) == canvas
                    && !moving(id)
                    && !self.worker.snapshot.parents.contains_key(*id)
            })
            .map(|(id, at)| Spot::of(&self.layouts[id], *at))
            .chain(self.arriving(canvas))
            .collect()
    }

    pub(super) fn part_cards(&mut self) -> bool {
        if self.crowd.is_empty()
            || self.worker.changing_slots()
            || !self.worker.knows_cards()
            || self.layouts.keys().any(|id| self.measures(id))
            || !matches!(self.drag, None | Some(Drag::Wire { .. }))
            || self.film.is_some()
        {
            return false;
        }
        let crowd = std::mem::take(&mut self.crowd);
        let moves = self.partings(&self.positions, &crowd);
        let read = crowd.values().any(Placement::read);
        if read {
            let mut history = std::mem::take(&mut self.history);
            history.part(|places| self.partings(places, &crowd));
            self.history = history;
        }
        for (id, way) in &moves {
            let at = self.positions.get_mut(id).expect("a card on the canvas");
            if !read {
                let flight = self.afloat.entry(id.clone());
                flight.or_insert_with(|| Flight::from(*at));
            }
            *at += *way;
        }
        !moves.is_empty()
    }

    pub(super) fn measures(&self, id: &str) -> bool {
        let layout = self.layouts.get(id);
        layout.is_some_and(CardLayout::needs_measurement)
            && self.worker.previews.displays.contains_key(id)
    }

    fn partings(
        &self,
        places: &HashMap<String, Pos>,
        crowd: &HashMap<String, Placement>,
    ) -> Vec<(String, Pos)> {
        let routes = &self.worker.snapshot.routes;
        let mut canvases: HashMap<_, Vec<_>> = HashMap::new();
        for id in self.order.iter() {
            if self.worker.snapshot.parents.contains_key(id) {
                continue;
            }
            if let (Some(at), Some(layout)) = (places.get(id), self.layouts.get(id)) {
                let cards = canvases.entry(routes.home(id)).or_default();
                cards.push((id.clone(), Seated::of(layout, *at, crowd.get(id))));
            }
        }
        let mut moves = vec![];
        let found = |id: &String| matches!(crowd.get(id), Some(Placement::Found));
        let read = crowd.values().any(Placement::read);
        for mut cards in canvases.into_values() {
            cards.sort_by_key(|(id, _)| found(id));
            let placed = cards.partition_point(|(id, _)| !found(id));
            let (ids, cards): (Vec<_>, Vec<_>) = cards.into_iter().unzip();
            let ways = if read {
                let spots: Vec<_> = cards.iter().map(|card| card.spot).collect();
                tidy(&spots, placed)
            } else {
                part(&cards)
            };
            let ways = ids.into_iter().zip(ways);
            moves.extend(ways.filter(|(_, way)| *way != Pos::default()));
        }
        moves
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

    pub(super) fn footprint_of(&self, id: &str) -> Option<Bounds<Pixels>> {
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
            (Some(laid), Some(jack)) => laid - jack + self.block_of(kind, saved).center(),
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

    pub(super) fn block_beside(
        &self,
        block: Bounds<Pixels>,
        card: Bounds<Pixels>,
        side: hand::Beside,
    ) -> Pos {
        let room = px(4. * GRID);
        let middle = card.center() - block.center();
        let at = match side {
            hand::Beside::Left => point(card.left() - room - block.right(), middle.y),
            hand::Beside::Right => point(card.right() + room - block.left(), middle.y),
            hand::Beside::Above => point(middle.x, card.top() - room - block.bottom()),
            hand::Beside::Below => point(middle.x, card.bottom() + room - block.top()),
            hand::Beside::Near => middle,
        };
        free_position(&[block], &self.occupied(), snap_to_grid(at))
    }

    pub(super) fn shape_of(
        &self,
        kind: &str,
        saved: Option<&Saved>,
    ) -> (Bounds<Pixels>, Bounds<Pixels>) {
        self.held_shape(kind, saved, false)
    }

    fn held_shape(
        &self,
        kind: &str,
        saved: Option<&Saved>,
        alone: bool,
    ) -> (Bounds<Pixels>, Bounds<Pixels>) {
        let plain = Bounds::new(Pos::default(), size(px(FALLBACK_WIDTH), px(HEADER)));
        let card = self.held_layout(kind, saved, alone);
        let card = card.or_else(|| self.library_layouts.get(kind));
        card.map_or((plain, plain), |card| (card.header, card.footprint()))
    }

    pub(super) fn carried_position(
        &self,
        kind: &str,
        saved: Option<&Saved>,
        alone: bool,
    ) -> (Pos, Bounds<Pixels>) {
        let (header, footprint) = self.held_shape(kind, saved, alone);
        (
            self.camera.unproject(self.pointer) - header.center(),
            footprint,
        )
    }

    pub(super) fn drop_position(
        &self,
        kind: &str,
        saved: Option<&Saved>,
        initial: Pos,
        press: Pos,
    ) -> Pos {
        let (at, footprint) = self.carried_position(kind, saved, false);
        let target = if dragged(self.pointer - press) {
            snap_to_grid(at)
        } else {
            initial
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
        let new = |spot| Seated { spot, stood: None };
        let ways = |cards: &[(f32, f32, f32, f32)]| {
            let spots: Vec<_> = cards.iter().copied().map(spot).collect();
            let ways = part(&spots.iter().copied().map(new).collect::<Vec<_>>());
            let apart: Vec<_> = spots.iter().zip(&ways).map(|(s, way)| *s + *way).collect();
            for (i, a) in apart.iter().enumerate() {
                assert!(apart[..i].iter().all(|b| !a.face.intersects(&b.face)));
            }
            let again: Vec<_> = apart.into_iter().map(new).collect();
            assert!(part(&again).iter().all(|way| *way == Pos::default()));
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

        let seated = |face, stood| Seated {
            stood,
            ..new(spot(face))
        };
        let (one, two) = ((0., 0., 302., 200.), (22., 22., 302., 200.));
        let given = |face: (f32, f32, f32, f32)| {
            let (x, y, width, height) = face;
            seated(face, Some(card(x, y, width, height)))
        };
        assert_eq!(part(&[given(one), given(two)]), [still; 2]);
        let small = seated(one, Some(card(0., 0., 20., 20.)));
        assert_ne!(part(&[small, given(two)]), [still; 2]);
    }

    #[test]
    fn what_lies_on_an_earlier_card_of_the_file_goes_to_the_nearest_free_place() {
        let spot = |(x, y, width, height)| {
            let face = card(x, y, width, height);
            Spot {
                face,
                footprint: face,
            }
        };
        let cards = [
            (0., 0., 302., 200.),
            (22., 22., 302., 200.),
            (0., 205., 302., 200.),
            (310., 210., 90., 90.),
        ]
        .map(spot);
        let still = Pos::default();
        let ways = tidy(&cards, 4);
        assert_eq!(ways, [still, pos(0., -242.), still, still]);
        let moved = [cards[0], cards[1] + ways[1], cards[2], cards[3]];
        assert_eq!(tidy(&moved, 4), [still; 4]);
        let ways = tidy(&[cards[1], cards[0]], 1);
        assert_eq!(ways, [still, pos(0., -198.)]);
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
    }
}
