use super::{
    marks::{Pen, Pose, Sheet},
    *,
};
use crate::editor::surface::Drawing;
use cable::{Head, Joint, Port};
use cards::Wire;
use instruments::ramp;
use std::sync::Arc;

#[derive(Clone, PartialEq)]
pub(super) struct Mount {
    port: Port,
    angle: Option<f32>,
    branches: Vec<f32>,
    legs: Vec<(Rc<WirePath>, Look)>,
}

impl From<Port> for Mount {
    fn from(port: Port) -> Self {
        Self {
            port,
            angle: None,
            branches: vec![],
            legs: vec![],
        }
    }
}

impl Mount {
    pub fn open(&self) -> bool {
        matches!(self.port, Port::Open)
    }

    fn joined(joint: Joint, angle: f32) -> Self {
        Self {
            port: Port::Joined(joint),
            angle: Some(angle),
            branches: vec![],
            legs: vec![],
        }
    }
}

#[derive(Default, PartialEq)]
pub(super) struct Ports(Vec<(bool, String, Mount)>);

impl Ports {
    const SMALL: usize = 48;

    pub fn get(&self, input: bool, name: &str) -> Option<Mount> {
        let port = if self.0.len() <= Self::SMALL {
            self.0
                .iter()
                .find(|(side, port, _)| *side == input && port == name)?
        } else {
            let at = self
                .0
                .binary_search_by(|(side, port, _)| (*side, port.as_str()).cmp(&(input, name)))
                .ok()?;
            &self.0[at]
        };
        Some(port.2.clone())
    }
}

pub(super) struct Connections<'a> {
    cables: &'a cable::Cables,
    mounts: HashMap<(bool, &'a str, &'a str), Mount>,
}

impl<'a> Connections<'a> {
    pub fn new(cables: &'a cable::Cables) -> Self {
        Self {
            cables,
            mounts: HashMap::new(),
        }
    }

    fn extend(&mut self, from: &'a Endpoint, input: bool, shoulder: f32) {
        let mount = self
            .mounts
            .entry((input, &from.node, &from.port))
            .or_insert_with(|| Port::Open.into());
        mount.port = Port::extending(Joint::LOCKED, shoulder, 0., Some(&mount.port));
    }

    fn picking_up(&mut self, from: &'a Endpoint, input: bool) -> bool {
        let key = (input, from.node.as_str(), from.port.as_str());
        let current = self.mounts.get(&key).map(|m| &m.port);
        let Some(port) = self.cables.pickup_port(from, input, current) else {
            return false;
        };
        self.mounts.entry(key).or_insert_with(|| port.into()).port = port;
        true
    }

    pub fn by_card(self) -> HashMap<String, Ports> {
        let mut cards: HashMap<String, Ports> = HashMap::new();
        for ((input, node, port), mount) in self.mounts {
            let ports = cards.entry(node.into()).or_default();
            ports.0.push((input, port.into(), mount));
        }
        for ports in cards
            .values_mut()
            .filter(|ports| ports.0.len() > Ports::SMALL)
        {
            ports
                .0
                .sort_unstable_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
        }
        cards
    }

    pub fn outlet(&mut self, from: &'a Endpoint, angle: f32) {
        self.mounts
            .entry((false, &from.node, &from.port))
            .and_modify(|mount| mount.branches.push(angle))
            .or_insert_with(|| Mount {
                angle: Some(angle),
                ..Port::outlet(self.cables.outlet_joint(from)).into()
            });
    }

    pub fn join(&mut self, to: &'a Endpoint, joint: Joint, angle: f32) {
        self.mounts
            .insert((true, &to.node, &to.port), Mount::joined(joint, angle));
    }

    pub fn lay(&mut self, end: &'a Endpoint, input: bool, leg: Option<&Rc<WirePath>>, look: Look) {
        if let Some(leg) = leg
            && let Some(mount) = self.mounts.get_mut(&(input, &end.node, &end.port))
        {
            mount.legs.push((leg.clone(), look));
        }
    }

    pub fn fit(&mut self, wire: &'a Wire) {
        let [from, to] = &*wire.ends;
        let wires::Course { first, legs, .. } = &wire.course;
        self.outlet(from, first.outlet);
        self.lay(from, false, legs[0].as_ref(), wire.look);
        self.join(to, self.cables.joint(to), first.plug);
        self.lay(to, true, legs[1].as_ref(), wire.look);
    }

    pub fn mount(&mut self, end: &'a Endpoint, input: bool) -> Option<Mount> {
        self.mounts.remove(&(input, &end.node, &end.port))
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Ring {
    color: Option<u32>,
    lit: bool,
    shut: f32,
}

impl Ring {
    pub fn input(role: gemma::Role, lit: bool) -> Self {
        Self {
            color: cable::collar(Some(role)),
            lit,
            shut: 0.,
        }
    }

    pub fn output(lit: bool) -> Self {
        Self {
            color: cable::collar(None),
            lit,
            shut: 0.,
        }
    }

    pub fn shuttered(self, shut: f32) -> Self {
        Self { shut, ..self }
    }

    pub fn color(self) -> Option<u32> {
        self.color
    }

    pub fn add(lit: bool) -> Self {
        Self {
            color: None,
            lit,
            shut: 0.,
        }
    }
}

fn thread_tag(center: Pos, way: Way, scale: f32, mount: &Mount, pen: &mut Pen) {
    let offset = |d| center + way.out(d) * scale;
    let mut strand = |start: Pos, end: Pos| {
        let tip = end - start;
        let length = tip.magnitude() as f32;
        if length < 0.01 {
            return;
        }
        let side = point(-tip.y, tip.x) * (cable::RADIUS * scale / length);
        pen.polygon(
            [start - side, start + side, end + side, end - side],
            ramp(0x76808a, 0x152436),
        );
    };
    match mount.port {
        Port::Open => {}
        Port::Joined(joint) => {
            let shoulder = offset(joint.shoulder);
            let angle = mount.angle.unwrap_or(way.back().angle());
            strand(
                shoulder,
                shoulder - cable::axis(angle) * (cable::BODY * scale),
            );
        }
        Port::Feed {
            joint,
            shoulder,
            connected,
            ..
        } => {
            let start = offset(joint.shoulder);
            if shoulder > 0. {
                strand(start, offset(joint.shoulder + shoulder));
            }
            let root = mount.angle.filter(|_| connected);
            for angle in root.into_iter().chain(mount.branches.iter().copied()) {
                strand(start, start + cable::axis(angle) * (cable::BODY * scale));
            }
        }
    }
}

pub(super) fn strung(cables: &[[(Berth, bool); 2]], by: Pos, pen: &mut Pen) {
    let ends = cables
        .iter()
        .map(|ends| (ends.map(|(end, tag)| (end.moved(by), tag)), None));
    string_with(ends, Look::LIVE, pen);
}

pub(super) fn string_with(
    cables: impl Iterator<Item = ([(Berth, bool); 2], Option<Lane>)>,
    look: Look,
    pen: &mut Pen,
) {
    let cables: Vec<_> = cables
        .map(|([from, to], lane)| {
            let head = cable::Head::seated(to.0);
            (from, to, WirePath::to_head(from.0, head, lane, 1., 1.))
        })
        .collect();
    for (.., path) in &cables {
        path.paint(look, Pos::default(), pen);
    }
    for (from, to, path) in cables {
        let outlet = Mount {
            angle: Some(path.outlet),
            ..Port::OUTLET.into()
        };
        for ((end, tag), mount) in [
            (from, outlet),
            (to, Mount::joined(Joint::LOCKED, path.plug)),
        ] {
            if tag {
                thread_tag(end.at, end.way, 1., &mount, pen);
                continue;
            }
            let fitting = Fitting {
                center: end.at,
                scale: 1.,
            };
            fitting.paint(&mount, end, Ring::default(), pen);
        }
    }
}

struct Fitting {
    center: Pos,
    scale: f32,
}

impl Fitting {
    fn at(&self, offset: Pos) -> Pos {
        self.center + offset * self.scale
    }

    fn draw(&self, part: cable::Part, pen: &mut Pen) {
        let round = |radius: f32| {
            let r = px(radius * self.scale);
            let bounds = Bounds::new(self.center - point(r, r), size(r * 2., r * 2.));
            (bounds, r)
        };
        match part {
            cable::Part::Shadow {
                radius,
                depth,
                blur,
                color,
            } => {
                let (bounds, r) = round(radius);
                let shadow = gpui::BoxShadow {
                    color: rgba(color).into(),
                    offset: pos(0., depth * self.scale),
                    blur_radius: px(blur * self.scale),
                    spread_radius: px(0.),
                    inset: false,
                };
                pen.shadow(bounds, r, shadow);
            }
            cable::Part::Disk {
                radius,
                ramp: [from, to],
            } => {
                let (bounds, r) = round(radius);
                let paint = match from == to {
                    true => rgb(from).into(),
                    false => ramp(from, to),
                };
                pen.quad(fill(bounds, paint).corner_radii(r));
            }
            cable::Part::Sleeve {
                edge,
                ramp: [from, to],
            } => pen.polygon(edge.iter().map(|at| self.at(*at)), ramp(from, to)),
            cable::Part::Lines { ends, width, color } => {
                let ends = ends.iter().map(|ends| ends.map(|at| self.at(at)));
                pen.lines(ends, width * self.scale, rgb(color));
            }
        }
    }

    fn boot(&self, direction: Pos, length: f32, pen: &mut Pen) {
        cable::boot(direction, length, &mut |part| self.draw(part, pen));
    }

    fn cap(&self, angle: f32, turn: f32, pen: &mut Pen) {
        cable::cap(angle, turn, &mut |part| self.draw(part, pen));
    }

    fn loose(&self, head: Head, turn: f32, pen: &mut Pen) {
        self.boot(head.axis() * -1., cable::BODY, pen);
        self.cap(head.angle + std::f32::consts::PI, turn, pen);
    }

    fn paint(&self, mount: &Mount, seat: Berth, ring: Ring, pen: &mut Pen) {
        let way = seat.way;
        let &Mount {
            port,
            angle,
            ref branches,
            ..
        } = mount;
        let Ring { color, lit, shut } = ring;
        if !seat.bare {
            cable::ring(color, lit, &mut |part| self.draw(part, pen));
            cable::socket(&mut |part| self.draw(part, pen));
        }
        if shut > 0. {
            cable::shutter(shut, &mut |part| self.draw(part, pen));
        }
        let offset = |x, lift| Self {
            center: self.at(way.out(x)),
            scale: self.scale * cable::magnification(lift),
        };
        match port {
            Port::Open => {}
            Port::Joined(joint) => {
                let plug = offset(joint.shoulder, joint.lift);
                let angle = angle.unwrap_or(way.back().angle());
                plug.boot(cable::axis(angle) * -1., cable::BODY, pen);
                plug.cap(angle + std::f32::consts::PI, joint.turn, pen);
            }
            Port::Feed {
                joint,
                shoulder: x,
                tip_lift,
                connected,
            } => {
                let angle = angle.unwrap_or(way.angle());
                let outlet = offset(joint.shoulder, joint.lift);
                for branch in branches {
                    outlet.boot(cable::axis(*branch), cable::BODY, pen);
                }
                if connected {
                    outlet.boot(cable::axis(angle), cable::BODY, pen);
                }
                if x > 0. {
                    let length = (x * 0.5 + 2.).min(cable::BODY);
                    let plug = offset(joint.shoulder + x, tip_lift);
                    if x > cable::BEZEL_EDGE + cable::TAIL {
                        let mut ends = [cable::BEZEL_EDGE, x - cable::TAIL];
                        if way == Way::Left {
                            ends.reverse();
                        }
                        let [a, b] = ends.map(|along| way.out(along) * self.scale);
                        WirePath::straight(a, b, self.scale).raised(tip_lift).paint(
                            Look::LIVE,
                            outlet.center,
                            pen,
                        );
                    }
                    outlet.boot(way.out(1.), length, pen);
                    plug.boot(way.out(-1.), length, pen);
                    plug.cap(way.back().angle(), 0., pen);
                }
                outlet.cap(angle, joint.turn, pen);
            }
        }
    }
}

#[derive(Clone, PartialEq)]
pub(super) enum Face {
    Port,
    Cap(Arc<Drawing>),
    Spare(Option<u32>),
    Tag {
        inside: bool,
        spare: bool,
        closed: bool,
    },
}

#[derive(Clone, PartialEq)]
pub(super) struct Jack {
    pub dim: f32,
    pub mount: Mount,
    pub seat: Berth,
    pub ring: Ring,
    pub face: Face,
}

impl Jack {
    pub fn legs(&self) -> &[(Rc<WirePath>, Look)] {
        &self.mount.legs
    }

    pub fn bare(&self) -> Self {
        Self {
            mount: Port::Open.into(),
            ..self.clone()
        }
    }

    pub fn shut(&self) -> bool {
        matches!(self.face, Face::Cap(_) | Face::Tag { closed: true, .. })
    }

    pub fn draw(&self, scale: f32) -> Div {
        let seat = Berth {
            at: self.seat.at * scale,
            ..self.seat
        };
        if let Face::Tag {
            inside,
            spare,
            closed,
        } = self.face
        {
            let (mount, ring) = (self.mount.clone(), self.ring);
            let room = seat.way.span(mount.port.span(), PORT_RADIUS);
            return cards::place(div(), group::scaled(room, scale) + seat.at)
                .cursor(CursorStyle::OpenHand)
                .child(
                    drawing(scale, move |bounds, scale, pen| {
                        let center = bounds.origin - room.origin * scale;
                        envelope::tag(
                            center,
                            if inside { seat.way.back() } else { seat.way },
                            scale,
                            ring.color,
                            ring.lit,
                            spare || closed,
                            pen,
                        );
                        if !spare && !closed && ring.shut > 0. {
                            envelope::shutter(center, scale, ring.shut, pen);
                        }
                        thread_tag(center, seat.way, scale, &mount, pen);
                    })
                    .size_full(),
                );
        }
        let port =
            port(self.mount.clone(), seat, scale, self.ring).opacity(Look::opacity(self.dim));
        match &self.face {
            Face::Port | Face::Tag { .. } => port.cursor(CursorStyle::OpenHand),
            Face::Cap(cap) => port.child(scene(cap).absolute().inset_0().size_full()),
            Face::Spare(tint) => port.children(tint.map(|tint| {
                let plus = symbol("ghost-plus.svg", px(21. * scale), tint);
                row().absolute().inset_0().justify_center().child(plus)
            })),
        }
    }
}

fn port(mount: Mount, seat: Berth, scale: f32, ring: Ring) -> Div {
    let port = mount.port;
    let room = seat.way.span(port.span(), PORT_RADIUS);
    cards::place(div(), group::scaled(room, scale) + seat.at)
        .when(matches!(port, Port::Joined(_) | Port::Feed { .. }), |s| {
            s.cursor(CursorStyle::OpenHand)
        })
        .child(
            drawing(scale, move |bounds, scale, pen| {
                Fitting {
                    center: bounds.origin - room.origin * scale,
                    scale,
                }
                .paint(&mount, seat, ring, pen)
            })
            .size_full(),
        )
}

enum Tip {
    Seated,
    Input,
    Output(f32),
}

#[derive(Default)]
pub(super) struct Moving {
    loose: Vec<(WirePath, Tip)>,
    withdrawing: Vec<(Berth, Mount, bool)>,
}

impl Editor {
    pub(super) fn moving<'a>(
        &'a self,
        ports: &mut Connections<'a>,
        aim: Option<&'a Socket>,
    ) -> Moving {
        let mut moving = Moving::default();
        let now = self.cables.now;
        let key = |input, e: &'a Endpoint| (input, e.node.as_str(), e.port.as_str());
        let returning = self.cables.returning.iter();
        for release in returning.filter(|release| self.here(&release.from.node)) {
            let Some(root) = self.anchor(&release.from, release.input).or_else(|| {
                let card = self.seen_at(&release.from.node)?;
                Some(release.retired_outlet?.moved(card))
            }) else {
                continue;
            };
            if let Some(shoulder) = release.dock(now) {
                if release.retired_outlet.is_some() {
                    let dock = Port::extending(Joint::LOCKED, shoulder, 0., None);
                    moving.withdrawing.push((
                        root.project(self.camera),
                        dock.into(),
                        self.paper_tag(&release.from.node),
                    ));
                } else {
                    ports.extend(&release.from, release.input, shoulder);
                }
                continue;
            }
            let remaining = release.remaining(now);
            let lift = if release.was_held { remaining } else { 0. };
            if release.input {
                let path = self.input_lead(root, release.head, release.lane, remaining);
                ports.join(&release.from, self.cables.joint(&release.from), path.plug);
                moving.loose.push((path.raised(lift), Tip::Output(0.)));
                continue;
            }
            let (path, loose) = if let Some((unplug, joint)) = release.withdrawing(now)
                && let Some(position) = self.seen_at(&unplug.target.node)
            {
                let to = &unplug.target;
                let socket = self
                    .port_seat(to, true)
                    .unwrap_or(unplug.local.moved(position));
                let head = Head::seated(socket.out(joint.shoulder));
                let path = self.lead(root, head, release.lane, 1.);
                let mount = Mount::joined(joint, path.plug);
                if unplug.reserve || ports.mounts.contains_key(&key(true, to)) {
                    moving.withdrawing.push((
                        socket.project(self.camera),
                        mount,
                        self.paper_tag(&to.node),
                    ));
                } else {
                    ports.mounts.insert(key(true, to), mount);
                }
                (path.raised(joint.lift), Tip::Seated)
            } else {
                let path = self.lead(root, release.head, release.lane, remaining);
                (path.raised(lift), Tip::Input)
            };
            if release.retired_outlet.is_some() {
                moving.withdrawing.push((
                    root.project(self.camera),
                    Mount {
                        angle: Some(path.outlet),
                        ..Port::OUTLET.into()
                    },
                    self.paper_tag(&release.from.node),
                ));
            } else {
                ports.outlet(&release.from, path.outlet);
            }
            moving.loose.push((path, loose));
        }
        let connections = self.worker.snapshot.graph.connections.iter();
        for wire in connections.filter(|wire| self.here(&wire.to.node)) {
            let Some(transfer) = self.transfer(wire) else {
                continue;
            };
            let (head, withdrawing) = match transfer {
                cable::Transfer::AtOutput(head, joint) => {
                    let input = self.anchor(&wire.to, true).expect("connected input");
                    let lane = self.wire_lane(&wire.from, &wire.to);
                    let path = self.input_lead(input, head, lane, 1.);
                    ports.join(&wire.to, self.cables.joint(&wire.to), path.plug);
                    moving
                        .loose
                        .push((path.raised(joint.lift), Tip::Output(joint.turn)));
                    continue;
                }
                cable::Transfer::Withdrawing(socket, joint, tag) => (
                    Head::seated(socket.out(joint.shoulder)),
                    Some((socket, joint, tag)),
                ),
                cable::Transfer::Loose(head) => (head, None),
            };
            if ports.picking_up(&wire.from, false) {
                continue;
            }
            let root = self.anchor(&wire.from, false).expect("connected output");
            let lane = self.wire_lane(&wire.from, &wire.to);
            let path = self
                .lead(root, head, lane, 1.)
                .raised(withdrawing.map_or(1., |(_, joint, _)| joint.lift));
            ports.outlet(&wire.from, path.outlet);
            let loose = if let Some((socket, joint, tag)) = withdrawing {
                moving.withdrawing.push((
                    socket.project(self.camera),
                    Mount::joined(joint, path.plug),
                    tag,
                ));
                Tip::Seated
            } else {
                Tip::Input
            };
            moving.loose.push((path, loose));
        }
        let active = self
            .wire_source
            .as_ref()
            .map(|source| (source, aim.map(|p| &p.endpoint)));
        let pending = self
            .worker
            .pending_connections()
            .map(|(source, to)| (source, Some(to)));
        for (wire, to) in pending.chain(active) {
            let from = wire.anchor();
            let input = wire.from_input();
            if !self.here(&from.node) {
                continue;
            }
            let Some(source) = self.anchor(from, input) else {
                continue;
            };
            if let Some(original) = wire.original()
                && self.wire_source.as_ref() == Some(wire)
                && let Some(joint) = self.cables.lifting()
            {
                let socket = self.socket_seat(&original.to, true);
                let head = Head::seated(socket.out(joint.shoulder));
                let lane = self.wire_lane(from, &original.to);
                let path = self.lead(source, head, lane, 1.);
                ports.outlet(from, path.outlet);
                ports.join(&original.to, joint, path.plug);
                moving.loose.push((path.raised(joint.lift), Tip::Seated));
                continue;
            }
            if let Some(to) = to {
                if self.socket_point(to, !input).is_none() {
                    continue;
                }
                if !input {
                    ports
                        .mounts
                        .entry(key(true, to))
                        .or_insert_with(|| Port::Open.into());
                }
            }
            if wire.original().is_none() && ports.picking_up(from, input) {
                continue;
            }
            let Some(head) = self.held_head(wire, to) else {
                continue;
            };
            let lane = to.and_then(|to| self.held_lane(from, to, input));
            if input {
                let path = self.input_lead(source, head, lane, 1.);
                ports.join(from, self.cables.joint(from), path.plug);
                moving.loose.push((path.raised(1.), Tip::Output(0.)));
            } else {
                let path = self.lead(source, head, lane, 1.);
                ports.outlet(from, path.outlet);
                moving.loose.push((path.raised(1.), Tip::Input));
            }
        }
        moving
    }

    pub(super) fn held_layer(&self, moving: Moving) -> impl IntoElement {
        let Camera { pan, .. } = self.camera;
        let scale = self.camera.scale();
        div()
            .absolute()
            .size_full()
            .children(moving.withdrawing.into_iter().map(|(seat, mount, tag)| {
                if !tag {
                    return port(mount, seat, scale, Ring::default());
                }
                div().absolute().size_full().child(
                    drawing(scale, move |bounds, scale, pen| {
                        thread_tag(bounds.origin + seat.at, seat.way, scale, &mount, pen);
                    })
                    .size_full(),
                )
            }))
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, cx| {
                        let sheet = Sheet::drawn(window, |pen| {
                            for (path, _) in &moving.loose {
                                path.paint(Look::LIVE, Pos::default(), pen);
                            }
                            for (path, tip) in moving.loose {
                                let (head, turn) = match tip {
                                    Tip::Seated => continue,
                                    Tip::Input => (path.head(), 0.),
                                    Tip::Output(turn) => (path.output_head(), turn),
                                };
                                Fitting {
                                    center: head.shoulder,
                                    scale: path.paint_scale,
                                }
                                .loose(head, turn, pen);
                            }
                        });
                        sheet.paint_once(bounds.origin + pan, Pose::STILL, window, cx);
                    },
                )
                .size_full(),
            )
    }
}
