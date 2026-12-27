use super::{
    motion::{self, Clock, Glide},
    wires::Look,
    worker::Reply,
    *,
};
use std::time::Instant;

pub(super) type End = (Berth, Bounds<Pixels>);

#[derive(Clone)]
pub(super) struct Dock {
    group: String,
    socket: Endpoint,
    stood: Option<End>,
}

pub(super) struct Tether {
    pub wire: Connection,
    pub real: Connection,
    pub docks: [Option<Dock>; 2],
}

pub(super) struct Gather {
    pub group: String,
    pub inward: bool,
    pub seat: Bounds<Pixels>,
    pub plates: Option<view::Plates>,
    pub at: f32,
    window: Camera,
    way: Pos,
    cards: HashMap<String, [Pos; 2]>,
    share: Glide,
}

impl Gather {
    pub fn holds(&self, id: &str) -> bool {
        self.cards.contains_key(id)
    }

    pub fn cards(&self) -> impl Iterator<Item = &String> {
        self.cards.keys()
    }

    pub fn way(&self) -> Pos {
        self.way
    }

    pub fn view(&self) -> Camera {
        let end = self.window.scale();
        Camera {
            pan: (self.window.pan - self.way * end) * self.at,
            log_zoom: (1. + (end - 1.) * self.at).log2(),
        }
    }

    fn base(&self, id: &str, outer: Pos) -> Option<Pos> {
        let inner = self.cards.get(id)?[1] + self.way;
        Some(inner + (outer - inner) * (1. - self.at))
    }

    pub fn shows_cards(&self) -> f32 {
        1. - part(self.at, 0.6, 1.)
    }

    pub fn shows_plates(&self) -> f32 {
        part(self.at, 0.2, 0.5)
    }

    pub fn shows_group(&self) -> f32 {
        part(self.at, 0., 0.5)
    }

    fn hands_over(&self) -> f32 {
        let share = part(self.at, 0.6, 1.);
        share * share * (3. - 2. * share)
    }

    fn meet(&mut self, places: &HashMap<String, Pos>, first: impl Fn(&str) -> bool) -> bool {
        let known = self.cards.iter();
        let known = known.filter_map(|(id, [_, inner])| Some((id, *places.get(id)? - *inner)));
        let known: HashMap<_, _> = known.map(|(id, way)| (id.clone(), way)).collect();
        let mut plain = known.iter().filter(|(id, _)| first(id));
        let Some((_, way)) = plain.next().or(known.iter().next()) else {
            return false;
        };
        self.way = *way;
        for (id, [outer, inner]) in &mut self.cards {
            *outer = *inner + *known.get(id).unwrap_or(way);
        }
        true
    }
}

pub(super) struct Fade {
    pub leaves: Option<Bounds<Pixels>>,
    pub at: f32,
    share: Glide,
}

pub(super) struct Strand {
    pub wire: Connection,
    pub look: Look,
    pub role: gemma::Role,
    pub ends: [End; 2],
}

#[derive(Default)]
pub(super) struct Shifts {
    clock: Clock,
    pub gathers: Vec<Gather>,
    tethers: Vec<Tether>,
    pub fades: HashMap<String, Fade>,
    pub strands: Vec<Strand>,
    pub waits: bool,
    pub missed: bool,
}

impl Shifts {
    pub fn idle(&self) -> bool {
        self.gathers.is_empty() && self.fades.is_empty()
    }

    pub fn gathering(&self, wire: &Connection) -> Option<&Gather> {
        let mut all = self.gathers.iter().filter(|gather| !gather.inward);
        all.find(|gather| gather.holds(&wire.from.node) && gather.holds(&wire.to.node))
    }

    pub fn moves(&self, wire: &Connection) -> bool {
        self.holds(&wire.from.node) || self.holds(&wire.to.node)
    }

    pub fn holds(&self, id: &str) -> bool {
        let mut all = self.gathers.iter();
        all.any(|gather| gather.group == id || gather.holds(id))
    }

    pub fn fade(&self, id: &str) -> f32 {
        self.fades.get(id).map_or(1., |fade| fade.at)
    }

    pub fn leaves(&self, end: &Endpoint) -> bool {
        let fade = self.fades.get(&end.node);
        fade.is_some_and(|fade| fade.leaves.is_some())
    }

    pub fn plugged(&self) -> HashMap<&str, Vec<Pos>> {
        let mut plugged: HashMap<_, Vec<_>> = HashMap::new();
        for strand in &self.strands {
            let ends = [&strand.wire.from, &strand.wire.to];
            for (end, (berth, room)) in ends.into_iter().zip(strand.ends) {
                let seats = plugged.entry(end.node.as_str()).or_default();
                seats.push(berth.at - room.origin);
            }
        }
        plugged
    }

    pub fn tethers(&self) -> HashMap<&Endpoint, Vec<&Tether>> {
        let mut held: HashMap<_, Vec<_>> = HashMap::new();
        for tether in &self.tethers {
            held.entry(&tether.real.to).or_default().push(tether);
        }
        held
    }
}

pub(super) struct Before {
    open: Option<String>,
    camera: Camera,
    places: HashMap<String, Pos>,
    seats: HashMap<String, Bounds<Pixels>>,
    gathers: Vec<Gather>,
    tethers: Vec<Tether>,
    strands: Vec<Strand>,
}

fn part(at: f32, from: f32, to: f32) -> f32 {
    ((at - from) / (to - from)).clamp(0., 1.)
}

fn between(a: End, b: End, share: f32) -> End {
    let seat = if share < 0.5 { a.0 } else { b.0 };
    let at = a.0.at + (b.0.at - a.0.at) * share;
    (Berth { at, ..seat }, motion::between(a.1, b.1, share))
}

impl Editor {
    pub(super) fn before(&self, reply: &Reply) -> Option<Before> {
        let Reply::Edited(edited) = reply else {
            return None;
        };
        let (now, next) = (&self.worker.snapshot, &edited.snapshot);
        let nodes = |graph: &gemma::Graph| graph.nodes.len() + graph.groups.len();
        let known = |graph: &gemma::Graph| {
            let nodes = graph.nodes.iter().map(|node| &node.id);
            let mut ids = nodes.chain(graph.groups.iter().map(|group| &group.id));
            ids.all(|id| now.interfaces.contains_key(id))
        };
        let same = nodes(&now.graph) == nodes(&next.graph) && known(&next.graph);
        if edited.error.is_some()
            || edited.layout.is_some()
            || same && !self.worker.travels()
            || !motion::enabled()
            || self.film.is_some()
            || self.hidden
            || self.canvas.preparing()
            || self.viewport.size().is_none()
        {
            return None;
        }
        let cards: Vec<_> = self.canvas_cards().collect();
        let places = cards.iter().filter_map(|id| {
            let at = self.seen_at(id)?;
            Some(((*id).to_owned(), at))
        });
        let still = cards.iter().filter(|id| !self.shifts.holds(id));
        let seats = still.filter_map(|id| {
            let seat = self.layouts.get(*id)?.bounds + self.seen_at(id)?;
            Some(((*id).to_owned(), seat))
        });
        let gone = self.group_cards();
        let gone = gone.filter(|id| next.graph.group(id).is_none());
        let gathers: Vec<_> = gone.filter_map(|id| self.gather(id, false)).collect();
        let lost = |end: &Endpoint| {
            let split = gathers.iter().any(|gather| gather.group == end.node);
            !next.interfaces.contains_key(&end.node) && !split
        };
        let plan = self.plan();
        let wires = plan.cables.iter();
        let wires = wires.map(|cable| &now.graph.connections[cable.wire]);
        let reels = self.worker.wiring();
        let wires = wires.filter(|wire| lost(&wire.from) || lost(&wire.to) && !reels);
        let wires = wires.filter(|wire| !self.shifts.moves(wire));
        let strands = wires.filter_map(|wire| {
            Some(Strand {
                wire: wire.clone(),
                look: Look {
                    selected: false,
                    hovered: false,
                    ..self.look_of(wire)
                },
                role: self.card_data(&wire.to.node).role(&wire.to.port),
                ends: [
                    self.port_on_card(&wire.from, false)?,
                    self.port_on_card(&wire.to, true)?,
                ],
            })
        });
        Some(Before {
            open: self.open_group().map(str::to_owned),
            camera: self.camera,
            places: places.collect(),
            seats: seats.collect(),
            strands: strands.collect(),
            tethers: self.tethers_of(&gathers, false),
            gathers,
        })
    }

    pub(super) fn takes_live(&mut self, reply: &Reply) -> bool {
        let Reply::Edited(edited) = reply else {
            return false;
        };
        let next = &edited.snapshot.interfaces;
        let mut live = self.canvas.live();
        let takes = live.any(|id| !next.contains_key(id));
        drop(live);
        self.canvas.still = takes && motion::enabled() && edited.error.is_none();
        self.canvas.still
    }

    fn gather(&self, id: &str, inward: bool) -> Option<Gather> {
        let group = self.worker.snapshot.graph.group(id)?;
        let cards = group.members.iter();
        let cards = cards.filter_map(|id| Some((id.clone(), [*self.positions.get(id)?; 2])));
        Some(Gather {
            group: id.to_owned(),
            inward,
            seat: self.card_extent(id)?,
            plates: self.plates(group),
            at: if inward { 0. } else { 1. },
            window: self.window_of(group)?,
            way: Pos::default(),
            cards: cards.collect(),
            share: Glide::rest(if inward { 0. } else { 1. }),
        })
    }

    fn tethers_of(&self, gathers: &[Gather], inward: bool) -> Vec<Tether> {
        let snapshot = &self.worker.snapshot;
        let wires = &snapshot.graph.connections;
        let group = |id: &str| {
            let mut all = gathers.iter();
            let known = all.any(|gather| gather.group == id);
            known.then(|| snapshot.graph.group(id)).flatten()
        };
        let ends = |end: &Endpoint, input: bool| {
            let Some(group) = group(&end.node) else {
                return vec![(end.clone(), None, false)];
            };
            let (inlet, outlet) = (group.inlet(), group.outlet());
            let inner = snapshot.insides[&group.id].wires.iter();
            let inner = inner.map(|&wire| &wires[wire]).filter_map(|wire| {
                let (door, far) = match input {
                    true => (&wire.from, &wire.to),
                    false => (&wire.to, &wire.from),
                };
                let doors = if input {
                    [&inlet, &outlet]
                } else {
                    [&outlet, &inlet]
                };
                let leads = door.node == *doors[0] && door.port == end.port;
                let dock = Dock {
                    group: group.id.clone(),
                    socket: end.clone(),
                    stood: self.port_on_card(end, input),
                };
                (leads && far.node != *doors[1]).then(|| (far.clone(), Some(dock), wire.late))
            });
            inner.collect()
        };
        let mut tethers = vec![];
        let grouped = |end: &Endpoint| group(&end.node).is_some();
        for wire in wires.iter().filter(|w| grouped(&w.from) || grouped(&w.to)) {
            let goals = ends(&wire.to, true);
            for (from, out, late) in ends(&wire.from, false) {
                for (to, into, later) in &goals {
                    let through = Connection {
                        from: from.clone(),
                        to: to.clone(),
                        late: wire.late || late || *later,
                    };
                    tethers.push(Tether {
                        real: if inward { wire } else { &through }.clone(),
                        wire: through,
                        docks: [out.clone(), into.clone()],
                    });
                }
            }
        }
        tethers
    }

    pub(super) fn stance(&self, gather: &Gather, id: &str) -> Option<[Pos; 2]> {
        let outer = match gather.inward {
            true => gather.cards.get(id)?[0],
            false => self.seen_at(id)?,
        };
        Some([outer, gather.base(id, outer)?])
    }

    fn way_of(&self, gather: &Gather, id: &str) -> Option<Pos> {
        Some(self.stance(gather, id)?[1] - self.seen_at(id)?)
    }

    fn open_end(&self, gather: &Gather, end: &Endpoint, input: bool) -> Option<End> {
        let way = self.way_of(gather, &end.node)?;
        let (view, (berth, room)) = (gather.view(), self.port_on_card(end, input)?);
        let at = view.project(berth.at + way);
        let room = Bounds::new(
            view.project(room.origin + way),
            view.project_size(room.size),
        );
        Some((Berth { at, ..berth }, room))
    }

    fn free_end(&self, end: &Endpoint, input: bool) -> Option<End> {
        let mut gathers = self.shifts.gathers.iter();
        match gathers.find(|gather| !gather.inward && gather.holds(&end.node)) {
            Some(gather) => self.open_end(gather, end, input),
            None => self.port_on_card(end, input),
        }
    }

    pub(super) fn free_ends(&self, wire: &Connection) -> Option<[End; 2]> {
        Some([
            self.free_end(&wire.from, false)?,
            self.free_end(&wire.to, true)?,
        ])
    }

    pub(super) fn tether_ends(&self, tether: &Tether) -> Option<[End; 2]> {
        let end = |end: &Endpoint, input: bool| {
            let Some(dock) = &tether.docks[usize::from(input)] else {
                return self.free_end(end, input);
            };
            let mut gathers = self.shifts.gathers.iter();
            let gather = gathers.find(|gather| gather.group == dock.group)?;
            let live = self.port_on_card(&dock.socket, input);
            let shut = live.filter(|_| gather.inward).or(dock.stood)?;
            let open = self.open_end(gather, end, input)?;
            Some(between(open, shut, gather.hands_over()))
        };
        Some([end(&tether.wire.from, false)?, end(&tether.wire.to, true)?])
    }

    pub(super) fn gathered_ends(&self, gather: &Gather, wire: &Connection) -> Option<[End; 2]> {
        let end = |end: &Endpoint, input: bool| {
            let way = self.way_of(gather, &end.node)?;
            let (berth, room) = self.port_on_card(end, input)?;
            Some((berth.moved(way), room + way))
        };
        Some([end(&wire.from, false)?, end(&wire.to, true)?])
    }

    pub(super) fn strand_ends(&self, strand: &Strand) -> [End; 2] {
        let wire = &strand.wire;
        let ends = [(&wire.from, false), (&wire.to, true)];
        let live = ends.map(|(end, input)| {
            let here =
                self.worker.snapshot.interfaces.contains_key(&end.node) && self.here(&end.node);
            here.then(|| self.port_on_card(end, input)).flatten()
        });
        let [from, to] = live;
        [from.unwrap_or(strand.ends[0]), to.unwrap_or(strand.ends[1])]
    }

    pub(super) fn shift(&mut self, before: Before, added: Option<&str>) {
        if before.open.as_deref() != self.open_group() {
            self.give_way();
            self.follow(&before);
            return;
        }
        let held = |id: &str| matches!(&self.drag, Some(Drag::Move(carry)) if carry.holds(id));
        let node = |id: &str| self.worker.snapshot.node(id).is_some();
        let mut gathers = vec![];
        for id in self
            .group_cards()
            .filter(|id| !before.places.contains_key(*id))
        {
            let gather = self.gather(id, true);
            gathers.extend(
                gather.filter(|gather| gather.cards().any(|id| before.places.contains_key(id))),
            );
        }
        for gather in &mut gathers {
            gather.meet(&before.places, node);
        }
        let mut tethers = self.tethers_of(&gathers, true);
        tethers.extend(before.tethers);
        let here: HashMap<_, _> = self
            .canvas_cards()
            .filter_map(|id| Some((id.to_owned(), *self.positions.get(id)?)))
            .collect();
        for mut gather in before.gathers {
            if gather.meet(&here, node) {
                gathers.push(gather);
            }
        }
        let led = |id: &String| {
            let mut all = gathers.iter();
            all.any(|gather| gather.group == *id || gather.holds(id))
        };
        let new = here.keys().filter(|id| !before.places.contains_key(*id));
        let new = new.filter(|id| !led(id) && Some(id.as_str()) != added);
        let new = new.filter(|id| !held(id) && !self.floats(id));
        let mut fades: Vec<_> = new.map(|id| (id.clone(), None)).collect();
        let gone = before.seats.iter();
        let gone = gone.filter(|(id, _)| !led(id) && self.place_of(id).is_none());
        fades.extend(gone.map(|(id, seat)| (id.clone(), Some(*seat))));
        let moved = here.iter().filter_map(|(id, at)| {
            let old = *before.places.get(id)?;
            (old != *at && !held(id) && !self.floats(id)).then(|| (id.clone(), Flight::from(old)))
        });
        let moved: Vec<_> = moved.collect();
        if !moved.is_empty() {
            self.afloat.extend(moved);
        }
        if !self.afloat.is_empty() {
            self.afloat.retain(|id, _| here.contains_key(id));
        }
        self.set_off(gathers, tethers, fades, before.strands, &here);
    }

    fn set_off(
        &mut self,
        gathers: Vec<Gather>,
        tethers: Vec<Tether>,
        fades: Vec<(String, Option<Bounds<Pixels>>)>,
        strands: Vec<Strand>,
        here: &HashMap<String, Pos>,
    ) {
        let graph = &self.worker.snapshot.graph;
        let shifts = &mut self.shifts;
        let (now, span) = (shifts.clock.time, motion::TRAVEL as f32);
        let mut running = std::mem::take(&mut shifts.gathers);
        for mut gather in gathers {
            if let Some(old) = running.iter().find(|old| old.group == gather.group) {
                (gather.share, gather.at) = (old.share, old.at);
            }
            let goal = if gather.inward { 1. } else { 0. };
            gather.share.go(goal, span, 0., now);
            running.retain(|old| {
                let shares = old
                    .cards()
                    .any(|id| gather.holds(id) || *id == gather.group);
                old.group != gather.group && !gather.holds(&old.group) && !shares
            });
            shifts.gathers.push(gather);
        }
        running.retain(|old| match old.inward {
            true => here.contains_key(&old.group) && graph.group(&old.group).is_some(),
            false => old.cards().any(|id| here.contains_key(id)),
        });
        shifts.tethers.retain(|tether| {
            let mut docks = tether.docks.iter().flatten();
            docks.all(|dock| running.iter().any(|old| old.group == dock.group))
        });
        shifts.tethers.extend(tethers);
        shifts.gathers.extend(running);
        for (id, leaves) in fades {
            let (from, goal) = if leaves.is_some() { (1., 0.) } else { (0., 1.) };
            let fade = shifts.fades.entry(id).or_insert_with(|| Fade {
                leaves,
                at: from,
                share: Glide::rest(from),
            });
            fade.leaves = leaves;
            fade.share.go(goal, span, 0., now);
        }
        shifts
            .fades
            .retain(|id, fade| fade.leaves.is_none() == here.contains_key(id));
        shifts.strands.extend(strands);
    }

    fn follow(&mut self, before: &Before) {
        let mut here = self.canvas_cards();
        let way = here.find_map(|id| Some(*self.positions.get(id)? - *before.places.get(id)?));
        drop(here);
        let Some(way) = way else {
            return;
        };
        let mut from = before.camera;
        from.pan -= way * from.scale();
        let goal = self.destination();
        self.settle_view();
        self.dive(Some(from), goal);
    }

    pub(super) fn give_way(&mut self) {
        let shifts = &mut self.shifts;
        shifts.gathers.clear();
        shifts.tethers.clear();
        shifts.fades.clear();
        shifts.strands.clear();
    }

    pub(super) fn advance_shifts(&mut self, now: Instant) -> bool {
        self.shifts.waits = std::mem::take(&mut self.canvas.blank);
        self.shifts.missed = false;
        if self.shifts.idle() {
            self.shifts.tethers.clear();
            self.shifts.strands.clear();
            self.shifts.clock.stop();
            return false;
        }
        self.shifts.clock.tick(now, true);
        let time = self.shifts.clock.time;
        let graph = &self.worker.snapshot.graph;
        let live = self.shifts.gathers.iter().map(|gather| {
            let group = graph.group(&gather.group).filter(|_| gather.inward);
            group.and_then(|group| Some((self.window_of(group)?, self.card_extent(&group.id)?)))
        });
        let live: Vec<_> = live.collect();
        let shifts = &mut self.shifts;
        for (gather, live) in shifts.gathers.iter_mut().zip(live) {
            gather.at = gather.share.at(time);
            if let Some((window, seat)) = live {
                (gather.window, gather.seat) = (window, seat);
            }
        }
        let waits = shifts.waits;
        let goes = |share: &Glide| waits || share.moving(time);
        shifts.gathers.retain(|gather| goes(&gather.share));
        for fade in shifts.fades.values_mut() {
            fade.at = fade.share.at(time);
        }
        shifts.fades.retain(|_, fade| goes(&fade.share));
        let mut strands = std::mem::take(&mut shifts.strands);
        strands.retain(|Strand { wire, .. }| shifts.leaves(&wire.from) || shifts.leaves(&wire.to));
        shifts.strands = strands;
        !shifts.idle()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Pos, b: Pos) {
        assert!((a - b).magnitude() < 0.01, "{a:?} != {b:?}");
    }

    #[test]
    fn cards_that_gather_start_in_their_places_and_end_in_the_window_of_the_group() {
        let window = Camera {
            pan: pos(690., 330.),
            log_zoom: 0.2_f32.log2(),
        };
        let inner = [
            ("a", pos(-220., -286.)),
            ("b", pos(220., -198.)),
            ("g", pos(0., 88.)),
        ];
        let mut gather = Gather {
            group: "h".into(),
            inward: false,
            seat: Bounds::default(),
            plates: None,
            at: 0.,
            window,
            way: Pos::default(),
            cards: inner.map(|(id, at)| (id.to_owned(), [at; 2])).into(),
            share: Glide::rest(0.),
        };
        let way = pos(660., 286.);
        let mut outer: HashMap<_, _> = inner.map(|(id, at)| (id.to_owned(), at + way)).into();
        *outer.get_mut("g").unwrap() += pos(44., 0.);
        assert!(gather.meet(&outer, |id| id != "g"));
        for (id, inner) in inner {
            gather.at = 0.;
            close(
                gather.view().project(gather.base(id, outer[id]).unwrap()),
                outer[id],
            );
            gather.at = 1.;
            close(
                gather.view().project(gather.base(id, outer[id]).unwrap()),
                window.project(inner),
            );
        }
        assert!(!gather.meet(&HashMap::new(), |_| true));
    }
}
