use super::{
    cables::{Connections, Moving, Ports},
    cards::Wire,
    shift::{Plugs, Spun, Sway},
    *,
};
use crate::editor::{
    document::Misplaced,
    lists::Lists,
    plan::{Placed, Plan},
    surface::Drawing,
};
use gemma::{Interface, NodeGroup};
use std::{borrow::Cow, rc::Rc, sync::Arc};

#[derive(PartialEq)]
struct Facts<'a> {
    open: Option<Cow<'a, str>>,
    flowing: Arc<HashSet<Endpoint>>,
    floating: Vec<Cow<'a, str>>,
    selected: Cow<'a, HashSet<String>>,
    plugs: Cow<'a, [Socket]>,
    chosen: Option<Cow<'a, Connection>>,
    wire: Option<Cow<'a, Connection>>,
    port: Option<Cow<'a, Socket>>,
    blamed: Cow<'a, [String]>,
    hauled: Option<Cow<'a, str>>,
}

fn own<T: ToOwned + ?Sized>(held: Cow<'_, T>) -> Cow<'static, T> {
    Cow::Owned(held.into_owned())
}

impl Facts<'_> {
    fn agrees(&self, other: &Facts, id: &str) -> bool {
        let own = |plug: &&Socket| plug.endpoint.node == id;
        let port = |facts: &Facts| {
            facts
                .port
                .as_deref()
                .is_some_and(|port| port.endpoint.node == id)
        };
        self.selected.contains(id) == other.selected.contains(id)
            && (self.plugs.iter().filter(own)).eq(other.plugs.iter().filter(own))
            && (self.port == other.port || !port(self) && !port(other))
    }

    fn kept(self) -> Facts<'static> {
        Facts {
            open: self.open.map(own),
            flowing: self.flowing,
            floating: self.floating.into_iter().map(own).collect(),
            selected: own(self.selected),
            plugs: own(self.plugs),
            chosen: self.chosen.map(own),
            wire: self.wire.map(own),
            port: self.port.map(own),
            blamed: own(self.blamed),
            hauled: self.hauled.map(own),
        }
    }
}

struct Stand {
    id: String,
    spec: Arc<Interface>,
    ports: PortLayout,
}

fn mates(a: &Interface, b: &Interface) -> bool {
    a.groups == b.groups
        && a.roles == b.roles
        && a.unused == b.unused
        && a.stray == b.stray
        && a.gone == b.gone
        && a.inputs.iter().eq(&b.inputs)
        && a.outputs.iter().eq(&b.outputs)
}

#[derive(Default)]
struct Basis {
    connections: u64,
    groups: gemma::SharedList<NodeGroup>,
    misfits: Misplaced,
    lists: Lists,
    port_cap: Option<Arc<Drawing>>,
    cards: Vec<Stand>,
}

impl Basis {
    fn of(editor: &Editor, plan: &Plan) -> Self {
        let snapshot = &editor.worker.snapshot;
        let cards = plan.cards.iter().map(|card| {
            let id = &editor.order[card.card];
            Stand {
                id: id.clone(),
                spec: snapshot.interfaces[id].clone(),
                ports: editor.layouts[id].ports.clone(),
            }
        });
        Self {
            connections: editor.worker.connection_edits,
            groups: snapshot.graph.groups.clone(),
            misfits: snapshot.misfits.clone(),
            lists: snapshot.lists.clone(),
            port_cap: Some(snapshot.port_cap.clone()),
            cards: cards.collect(),
        }
    }

    fn turned(&self, editor: &Editor, plan: &Plan) -> Option<Turned> {
        let snapshot = &editor.worker.snapshot;
        let cap = self.port_cap.as_ref();
        let whole = self.connections == editor.worker.connection_edits
            && self.cards.len() == plan.cards.len()
            && self.groups == snapshot.graph.groups
            && cap.is_some_and(|cap| Arc::ptr_eq(cap, &snapshot.port_cap));
        if !whole {
            return None;
        }
        let mut looks = self.misfits != snapshot.misfits || self.lists != snapshot.lists;
        let cards = self.cards.iter().zip(&plan.cards).map(|(old, card)| {
            let id = &editor.order[card.card];
            let spec = snapshot.interfaces.get(id).filter(|_| old.id == *id)?;
            let mates = Arc::ptr_eq(spec, &old.spec) || mates(spec, &old.spec);
            let ports = &editor.layouts[id].ports;
            looks |= ports.dimmed != old.ports.dimmed;
            Some(!mates || *ports != old.ports)
        });
        Some(Turned {
            cards: cards.collect::<Option<_>>()?,
            looks,
        })
    }
}

struct Turned {
    cards: Vec<bool>,
    looks: bool,
}

impl Turned {
    fn all(plan: &Plan) -> Self {
        Self {
            cards: vec![true; plan.cards.len()],
            looks: true,
        }
    }

    fn any(&self) -> bool {
        self.looks || self.cards.contains(&true)
    }
}

#[derive(Default)]
pub(super) struct Laid {
    facts: Option<Facts<'static>>,
    edits: [u64; 3],
    basis: Basis,
    plan: Rc<Plan>,
    wires: Vec<Option<Rc<Wire>>>,
    seen: Option<Seen>,
}

impl Laid {
    fn turned(
        &self,
        facts: &Facts,
        edits: [u64; 3],
        editor: &Editor,
        plan: &Plan,
    ) -> Option<Turned> {
        let kept = self.facts.as_ref()?;
        let whole = kept.open == facts.open
            && kept.floating == facts.floating
            && kept.blamed == facts.blamed
            && kept.hauled == facts.hauled;
        if !whole {
            return None;
        }
        let mut turned = if self.edits == edits {
            Turned {
                cards: vec![false; plan.cards.len()],
                looks: false,
            }
        } else {
            self.basis.turned(editor, plan)?
        };
        turned.looks |=
            kept.flowing != facts.flowing || kept.chosen != facts.chosen || kept.wire != facts.wire;
        let marked =
            kept.selected != facts.selected || kept.plugs != facts.plugs || kept.port != facts.port;
        if marked {
            for (card, turned) in plan.cards.iter().zip(&mut turned.cards) {
                *turned |= !kept.agrees(facts, &editor.order[card.card]);
            }
        }
        Some(turned)
    }

    fn sees(&self, seen: &Seen) -> bool {
        self.facts.is_some() && self.seen.as_ref() == Some(seen)
    }
}

#[derive(PartialEq)]
struct Seen {
    cards: Vec<usize>,
    wires: Vec<usize>,
    doors: Vec<String>,
}

pub(super) struct Strung {
    pub wires: Vec<Rc<Wire>>,
    pub seen: Vec<usize>,
    pub mounts: Mounts,
    pub moving: Moving,
    pub loose: Vec<Div>,
}

pub(super) struct Mounts {
    ports: HashMap<String, Ports>,
    fresh: Option<Vec<bool>>,
    looks: bool,
}

impl Mounts {
    pub fn all(ports: HashMap<String, Ports>) -> Self {
        Self {
            ports,
            fresh: None,
            looks: true,
        }
    }

    pub fn calm(&self) -> bool {
        self.fresh.is_some()
    }

    pub fn unchanged(&self) -> bool {
        !self.looks
            && self
                .fresh
                .as_ref()
                .is_some_and(|fresh| !fresh.contains(&true))
    }

    pub fn fresh(&self, card: usize) -> bool {
        self.fresh.as_ref().is_none_or(|fresh| fresh[card])
    }

    pub fn take(&mut self, id: &str) -> Ports {
        self.ports.remove(id).unwrap_or_default()
    }
}

impl Editor {
    fn quiet(&self) -> bool {
        self.wire_source.is_none()
            && self.cables.rest()
            && self.worker.pending_connections().next().is_none()
            && self.shifts.rest()
            && self.glides.rest()
            && self.film.is_none()
            && self.in_flight().is_none()
            && !self.canvas.still
            && !matches!(self.drag, Some(Drag::Marquee { .. }))
    }

    fn edits(&self) -> [u64; 3] {
        let snapshot = &self.worker.snapshot;
        [self.layouts.edits(), self.order.edits(), snapshot.edits()]
    }

    fn wiring(&self) -> Facts<'_> {
        let mut floating: Vec<_> = self.afloat.keys().map(Cow::from).collect();
        floating.sort_unstable();
        Facts {
            open: self.open_group().map(Cow::from),
            flowing: self.worker.previews.flowing.clone(),
            floating,
            selected: Cow::Borrowed(&self.selected),
            plugs: Cow::from(&self.controls.plugs),
            chosen: self.selected_wire.as_ref().map(Cow::Borrowed),
            wire: self.hovered_wire.as_ref().map(Cow::Borrowed),
            port: self.hovered_port.as_ref().map(Cow::Borrowed),
            blamed: Cow::from(self.remark.as_ref().map_or(&[][..], Remark::cards)),
            hauled: self.haul.as_ref().and_then(Haul::card).map(Cow::from),
        }
    }

    pub(super) fn restring(
        &mut self,
        plan: &Rc<Plan>,
        viewport: Bounds<Pixels>,
        hidden: bool,
    ) -> Option<Strung> {
        let mut laid = std::mem::take(&mut self.canvas.laid);
        if hidden || !self.quiet() || plan.cables.iter().any(|cable| cable.cards.is_none()) {
            return None;
        }
        let facts = self.wiring();
        let edits = self.edits();
        let turned = laid.turned(&facts, edits, self, plan);
        let calm = turned.is_some();
        let turned = turned.unwrap_or_else(|| {
            laid = Laid::default();
            Turned::all(plan)
        });
        if turned.any() {
            laid.facts = Some(facts.kept());
            laid.seen = None;
            if !calm || laid.edits != edits {
                laid.basis = Basis::of(self, plan);
            }
        }
        laid.edits = edits;
        let near = self.camera.unproject_bounds(viewport).dilate(Plan::MARGIN);
        let cards = plan.cards.iter().zip(&turned.cards);
        let fresh = cards.map(|(card, turned)| {
            let known = || self.canvas.shows(&self.order[card.card]);
            *turned || card.extent.intersects(&near) && !known()
        });
        let mut fresh: Vec<_> = fresh.collect();
        let Laid {
            plan: before,
            wires: kept,
            ..
        } = &mut laid;
        let same = Rc::ptr_eq(before, plan);
        let stays = |card: usize| {
            let old = before.cards.get(card);
            let still = same || old.is_some_and(|old| old.extent == plan.cards[card].extent);
            still && !turned.cards[card]
        };
        let scale = self.camera.scale();
        let shown = Bounds::new(viewport.origin - self.camera.pan, viewport.size);
        let connections = &self.worker.snapshot.graph.connections;
        kept.resize(plan.cables.len(), None);
        let (mut wires, mut seen) = (vec![], vec![]);
        for (cable, kept) in plan.cables.iter().zip(&mut *kept) {
            let wire = &connections[cable.wire];
            let old = kept
                .take()
                .filter(|old| !turned.looks || old.look == self.look_of(wire));
            let stays = cable.cards.is_some_and(|ends| ends.into_iter().all(stays));
            if !cable.reach.intersects(&near) {
                *kept = old.filter(|_| stays);
                continue;
            }
            let same = |old: &&Rc<Wire>| stays && old.course.scale == scale;
            let wire = if let Some(wire) = old.as_ref().filter(same) {
                wire.clone()
            } else {
                let course = self.course(wire, cable.ends(self));
                let old = old.filter(|old| old.course.joins(&course));
                Rc::new(if let Some(old) = old {
                    Wire {
                        course,
                        ..(*old).clone()
                    }
                } else {
                    match cable.cards {
                        Some(ends) => ends.into_iter().for_each(|card| fresh[card] = true),
                        None => fresh.fill(true),
                    }
                    self.wire(wire, course, self.look_of(wire))
                })
            };
            wire.seen.set(wire.course.visible_in(shown));
            seen.extend(wire.seen.get().then_some(cable.wire));
            wires.push(wire.clone());
            *kept = Some(wire);
        }
        let mut mounts = Connections::new(&self.cables);
        for (cable, wire) in plan.cables.iter().zip(&*kept) {
            let touched = |ends: [usize; 2]| ends.into_iter().any(|card| fresh[card]);
            if let Some(wire) = wire.as_ref().filter(|_| cable.cards.is_none_or(touched)) {
                mounts.fit(wire);
            }
        }
        let ports = mounts.by_card();
        laid.plan = plan.clone();
        self.canvas.laid = laid;
        let fresh = calm.then_some(fresh);
        Some(Strung {
            wires,
            seen,
            mounts: Mounts {
                ports,
                fresh,
                looks: turned.looks,
            },
            moving: Moving::default(),
            loose: vec![],
        })
    }

    pub(super) fn string(
        &self,
        plan: &Plan,
        viewport: Bounds<Pixels>,
        hidden: bool,
        aim: Option<&Socket>,
    ) -> Strung {
        let (mut wires, mut seen) = (vec![], vec![]);
        let mut connections = Connections::new(&self.cables);
        let mut plugs = Plugs::new(&self.cables);
        let shifts = &self.shifts;
        let tethers = shifts.tethers();
        let snapshot = &self.worker.snapshot;
        let near = self.camera.unproject_bounds(viewport).dilate(Plan::MARGIN);
        let cables = plan.cables.iter().filter(|_| !hidden);
        for cable in cables {
            let wire = &snapshot.graph.connections[cable.wire];
            let moves = shifts.moves(wire);
            if !moves && !cable.reach.intersects(&near) {
                continue;
            }
            if self.lifted(wire) {
                continue;
            }
            let look = self.look_of(wire);
            let source = snapshot.routes.source(&wire.from);
            let mut spun = Spun {
                wire,
                look,
                role: self.card_data(&wire.to.node).role(&wire.to.port),
                flow: Flow::new(source.unwrap_or(&wire.from)),
                ends: None,
                loose: [None; 2],
                docks: [false; 2],
                sway: None,
                gathers: false,
            };
            let first = wires.len();
            let tied = tethers.get(&wire.to).into_iter().flatten();
            for tether in tied.filter(|tether| tether.real.from == wire.from) {
                let Some(ends) = self.tether_ends(tether) else {
                    continue;
                };
                let end = &tether.wire.to;
                let tethered = Spun {
                    wire: &tether.wire,
                    role: self.card_data(&end.node).role(&end.port),
                    ends: Some(ends),
                    gathers: true,
                    docks: tether.docks.each_ref().map(Option::is_some),
                    loose: [&tether.docks[0], &tether.docks[1]]
                        .map(|dock| dock.as_ref().map(|_| 1.)),
                    ..spun
                };
                wires.push(Rc::new(self.spin(
                    tethered,
                    viewport,
                    &mut connections,
                    &mut plugs,
                )));
            }
            if wires.len() == first {
                if let Some(gather) = shifts.gathering(wire) {
                    spun.ends = self.gathered_ends(gather, wire);
                    spun.sway = Some(self.gather_sway(gather));
                    spun.gathers = true;
                } else {
                    let fades = [&wire.from, &wire.to].map(|end| shifts.fade(&end.node));
                    let fade = fades[0].min(fades[1]);
                    let free = moves.then(|| self.free_ends(wire)).flatten();
                    spun.ends = free.or_else(|| Some(cable.ends(self)));
                    spun.gathers = moves;
                    spun.sway = Sway::faded(fade);
                    spun.loose = fades.map(|own| (own > fade).then_some(fade));
                    if cable.cards.is_none() {
                        for (loose, end) in spun.loose.iter_mut().zip([&wire.from, &wire.to]) {
                            if self.pose(&end.node).is_some_and(|pose| !pose.visible) {
                                *loose = Some(fade);
                            }
                        }
                    }
                }
                wires.push(Rc::new(self.spin(
                    spun,
                    viewport,
                    &mut connections,
                    &mut plugs,
                )));
            }
            if wires[first..].iter().any(|wire: &Rc<Wire>| wire.seen.get()) {
                seen.push(cable.wire);
            }
        }
        for strand in &shifts.strands {
            let wire = &strand.wire;
            let fades = [&wire.from, &wire.to].map(|end| shifts.fade(&end.node));
            let fade = fades[0].min(fades[1]);
            let spun = Spun {
                wire,
                look: strand.look,
                role: strand.role,
                flow: Flow::new(&wire.from),
                ends: Some(self.strand_ends(strand)),
                docks: [false; 2],
                loose: [&wire.from, &wire.to].map(|end| (!shifts.leaves(end)).then_some(fade)),
                sway: Sway::faded(fade),
                gathers: false,
            };
            wires.push(Rc::new(self.spin(
                spun,
                viewport,
                &mut connections,
                &mut plugs,
            )));
        }
        for gather in shifts.gathers.iter().filter(|gather| gather.inward) {
            let inside = snapshot.insides.get(&gather.group);
            for &wire in inside.iter().flat_map(|inside| &inside.wires) {
                let wire = &snapshot.graph.connections[wire];
                if !gather.holds(&wire.from.node) || !gather.holds(&wire.to.node) {
                    continue;
                }
                let source = snapshot.routes.source(&wire.from);
                let spun = Spun {
                    wire,
                    look: self.look_of(wire),
                    role: gemma::Role::default(),
                    flow: Flow::new(source.unwrap_or(&wire.from)),
                    ends: self.gathered_ends(gather, wire),
                    loose: [None; 2],
                    docks: [false; 2],
                    sway: Some(self.gather_sway(gather)),
                    gathers: true,
                };
                wires.push(Rc::new(self.spin(
                    spun,
                    viewport,
                    &mut connections,
                    &mut plugs,
                )));
            }
        }
        let moving = self.moving(&mut connections, aim);
        Strung {
            wires,
            seen,
            mounts: Mounts::all(connections.by_card()),
            moving,
            loose: self.loose_plugs(plugs),
        }
    }

    pub(super) fn seen_nodes(&mut self, shown: &[&Placed], wires: Vec<usize>) -> Arc<[String]> {
        let seen = Seen {
            cards: shown.iter().map(|card| card.card).collect(),
            wires,
            doors: self.moving_doors(shown),
        };
        if self.canvas.laid.sees(&seen) {
            return self.canvas.sampled();
        }
        let visible = self.nodes_shown(shown, &seen.wires, &seen.doors);
        self.canvas.laid.seen = Some(seen);
        visible.into()
    }

    pub(super) fn nodes_around(
        &mut self,
        seen: Arc<[String]>,
        view: Bounds<Pixels>,
    ) -> Arc<[String]> {
        let Some(depth) = self.turning_depth() else {
            return seen;
        };
        let around = self.outside(depth, |editor| {
            let plan = editor.plan();
            let world = editor.camera.unproject_bounds(view);
            let cards = plan.cards.iter();
            let cards: Vec<_> = cards
                .filter(|card| card.extent.intersects(&world))
                .collect();
            let cables = plan
                .cables
                .iter()
                .filter(|cable| cable.reach.intersects(&world));
            let wires: Vec<_> = cables.map(|cable| cable.wire).collect();
            editor.nodes_shown(&cards, &wires, &[])
        });
        self.canvas.laid.seen = None;
        let known: HashSet<_> = seen.iter().cloned().collect();
        let more = around.into_iter().filter(|id| !known.contains(id));
        seen.iter().cloned().chain(more).collect()
    }

    fn nodes_shown(&self, shown: &[&Placed], wires: &[usize], doors: &[String]) -> Vec<String> {
        let snapshot = &self.worker.snapshot;
        let named = shown.iter().map(|card| &self.order[card.card]);
        let nodes = named.clone().filter(|id| snapshot.node(id).is_some());
        let groups = named.filter_map(|id| snapshot.insides.get(id));
        let ends = groups.flat_map(|inside| &inside.ends);
        let mut visible: Vec<_> = nodes.chain(ends).chain(doors).cloned().collect();
        visible.sort_unstable();
        visible.dedup();
        let mut requested: HashSet<_> = visible.iter().cloned().collect();
        for wire in wires {
            let wire = &snapshot.graph.connections[*wire];
            if (self.film.is_some() || !requested.contains(&wire.to.node))
                && let Some(source) = snapshot.routes.source(&wire.from)
                && requested.insert(source.node.clone())
            {
                visible.push(source.node.clone());
            }
        }
        visible
    }
}
