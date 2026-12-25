use super::{
    marks::{Pen, Pose, Sheet},
    *,
};
use crate::editor::surface::Drawing;
use cable::{Head, Joint, Port};
use instruments::ramp;
use std::sync::Arc;

#[derive(Clone, PartialEq)]
pub(super) struct Mount {
    port: Port,
    angle: f32,
    branches: Vec<f32>,
}

impl From<Port> for Mount {
    fn from(port: Port) -> Self {
        Self {
            port,
            angle: 0.,
            branches: vec![],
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
            angle,
            branches: vec![],
        }
    }
}

#[derive(Default, PartialEq)]
pub(super) struct Ports(HashMap<(bool, String), Mount>);

impl Ports {
    pub fn get(&self, input: bool, name: &str) -> Option<Mount> {
        self.0.get(&(input, name.to_owned())).cloned()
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
        mount.port = Port::extending(input, Joint::LOCKED, shoulder, 0., Some(&mount.port));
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
            ports.0.insert((input, port.into()), mount);
        }
        cards
    }

    pub fn outlet(&mut self, from: &'a Endpoint, angle: f32) {
        self.mounts
            .entry((false, &from.node, &from.port))
            .and_modify(|mount| mount.branches.push(angle))
            .or_insert_with(|| Mount {
                angle,
                ..Port::outlet(self.cables.outlet_joint(from)).into()
            });
    }

    pub fn join(&mut self, to: &'a Endpoint, joint: Joint, angle: f32) {
        self.mounts
            .insert((true, &to.node, &to.port), Mount::joined(joint, angle));
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Ring {
    color: Option<u32>,
    lit: bool,
}

impl Ring {
    pub fn input(role: gemma::Role, lit: bool) -> Self {
        let color = match role {
            gemma::Role::Required => Some(0xe0661a),
            gemma::Role::Override => Some(0x14958a),
            gemma::Role::Optional => None,
        };
        Self { color, lit }
    }

    pub fn output(lit: bool) -> Self {
        Self {
            color: Some(0x7a55cc),
            lit,
        }
    }

    pub fn color(self) -> Option<u32> {
        self.color
    }

    pub fn add(lit: bool) -> Self {
        Self { color: None, lit }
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

    fn disk(&self, radius: f32, background: impl Into<gpui::Background>, pen: &mut Pen) {
        let r = px(radius * self.scale);
        let bounds = Bounds::new(self.center - point(r, r), size(r * 2., r * 2.));
        pen.quad(fill(bounds, background).corner_radii(r));
    }

    fn shadow(&self, radius: f32, depth: f32, pen: &mut Pen) {
        let r = px(radius * self.scale);
        let bounds = Bounds::new(self.center - point(r, r), size(r * 2., r * 2.));
        let shadow = gpui::BoxShadow {
            color: rgba(0x03070b8f).into(),
            offset: pos(0., depth * self.scale),
            blur_radius: px(depth * 1.3 * self.scale),
            spread_radius: px(0.),
            inset: false,
        };
        pen.shadow(bounds, r, shadow);
    }

    fn lines(
        &self,
        ends: impl IntoIterator<Item = [Pos; 2]>,
        width: f32,
        color: u32,
        pen: &mut Pen,
    ) {
        let ends = ends.into_iter().map(|ends| ends.map(|at| self.at(at)));
        pen.lines(ends, width * self.scale, rgb(color));
    }

    fn socket(&self, pen: &mut Pen) {
        self.disk(cable::LIP, ramp(0x636a6e, 0x353b3f), pen);
        self.disk(11.4, ramp(0xedf0ee, 0x8e9698), pen);
        self.disk(9.1, ramp(0x676e72, 0xe7ebea), pen);
        self.disk(7.6, ramp(0x141a1e, 0x50595e), pen);
        self.disk(6.0, rgb(0x1b2327), pen);
    }

    fn ring(&self, ring: Ring, pen: &mut Pen) {
        let color = ring.color.unwrap_or(0x5f6a72);
        if ring.lit {
            self.disk(PORT_RADIUS + 1.75, rgb(color), pen);
        } else if ring.color.is_some() {
            self.disk(PORT_RADIUS + 0.5, rgb(color), pen);
        } else {
            self.shadow(cable::LIP, 1.35, pen);
        }
    }

    fn boot(&self, direction: Pos, length: f32, pen: &mut Pen) {
        if length <= 6. {
            return;
        }
        let normal = point(-direction.y, direction.x);
        let local = |along, across| direction * along + normal * across;
        let sleeve = [
            local(0., -8.),
            local(length - 2., -5.),
            local(length, -4.5),
            local(length, 4.5),
            local(length - 2., 5.),
            local(0., 8.),
        ];
        pen.polygon(sleeve.map(|p| self.at(p)), ramp(0x5b636a, 0x0d1217));
        let ridges = [13., 17., 21.].into_iter().filter(|x| x + 1. < length);
        let groove = |x| [local(x, -4.7), local(x, 4.7)];
        let glint = |x| [local(x + 1., -4.7), local(x + 1., 2.8)];
        self.lines(ridges.clone().map(groove), 1.3, 0x151a1f, pen);
        self.lines(ridges.map(glint), 0.7, 0x60676c, pen);
    }

    fn cap(&self, angle: f32, turn: f32, pen: &mut Pen) {
        self.shadow(cable::CAP, 3. - 1.5 * turn, pen);
        self.disk(cable::CAP, ramp(0x182434, 0x0a101b), pen);
        self.disk(9.4, ramp(0x8bbaf7, 0x285caa), pen);
        self.disk(7.6, ramp(0x7d8893, 0x1a2229), pen);
        let index = angle + 70_f32.to_radians() * (1. - turn);
        let radial = pos(index.cos(), index.sin());
        self.lines([[radial * 6.2, radial * 10.]], 2., 0xffffff, pen);
    }

    fn loose(&self, head: Head, turn: f32, pen: &mut Pen) {
        self.boot(head.axis() * -1., cable::BODY, pen);
        self.cap(head.angle + std::f32::consts::PI, turn, pen);
    }

    fn paint(&self, mount: &Mount, ring: Ring, pen: &mut Pen) {
        let &Mount {
            port,
            angle,
            ref branches,
        } = mount;
        self.ring(ring, pen);
        self.socket(pen);
        let offset = |x, lift| Self {
            center: self.at(pos(x, 0.)),
            scale: self.scale * cable::magnification(lift),
        };
        match port {
            Port::Open => {}
            Port::Joined(joint) => {
                let plug = offset(joint.shoulder, joint.lift);
                plug.boot(cable::axis(angle) * -1., cable::BODY, pen);
                plug.cap(angle + std::f32::consts::PI, joint.turn, pen);
            }
            Port::Feed {
                input,
                joint,
                shoulder: x,
                tip_lift,
                connected,
            } => {
                let sign = if input { -1. } else { 1. };
                let bearing = if input { std::f32::consts::PI } else { 0. };
                let outlet = offset(sign * joint.shoulder, joint.lift);
                for branch in branches {
                    outlet.boot(cable::axis(*branch), cable::BODY, pen);
                }
                if connected {
                    outlet.boot(cable::axis(angle), cable::BODY, pen);
                }
                if x > 0. {
                    let length = (x * 0.5 + 2.).min(cable::BODY);
                    let plug = offset(sign * (joint.shoulder + x), tip_lift);
                    if x > cable::BEZEL_EDGE + cable::TAIL {
                        let root = pos(sign * cable::BEZEL_EDGE, 0.) * self.scale;
                        let tail = pos(sign * (x - cable::TAIL), 0.) * self.scale;
                        let (a, b) = if input { (tail, root) } else { (root, tail) };
                        WirePath::new(a, b, None, self.scale)
                            .raised(tip_lift)
                            .paint(Look::LIVE, outlet.center, pen);
                    }
                    outlet.boot(pos(sign, 0.), length, pen);
                    plug.boot(pos(-sign, 0.), length, pen);
                    plug.cap(bearing + std::f32::consts::PI, 0., pen);
                }
                outlet.cap(bearing + angle, joint.turn, pen);
            }
        }
    }
}

#[derive(Clone, PartialEq)]
pub(super) enum Face {
    Port,
    Cap(Arc<Drawing>),
    Spare(Option<u32>),
}

#[derive(Clone, PartialEq)]
pub(super) struct Jack {
    pub mount: Mount,
    pub center: Pos,
    pub ring: Ring,
    pub face: Face,
}

impl Jack {
    pub fn draw(&self, scale: f32) -> Div {
        let port = port(self.mount.clone(), self.center * scale, scale, self.ring);
        match &self.face {
            Face::Port => port.cursor(CursorStyle::OpenHand),
            Face::Cap(cap) => port.child(scene(cap).absolute().inset_0().size_full()),
            Face::Spare(tint) => port.children(tint.map(|tint| {
                let plus = symbol("ghost-plus.svg", px(21. * scale), tint);
                row().absolute().inset_0().justify_center().child(plus)
            })),
        }
    }
}

fn port(mount: Mount, center: Pos, scale: f32, ring: Ring) -> Div {
    let port = mount.port;
    let (start, end) = port.span();
    let offset = pos(start, -PORT_RADIUS) * scale;
    div()
        .absolute()
        .left(center.x + offset.x)
        .top(center.y + offset.y)
        .w(px((end - start) * scale))
        .h(px(2. * PORT_RADIUS * scale))
        .when(matches!(port, Port::Joined(_) | Port::Feed { .. }), |s| {
            s.cursor(CursorStyle::OpenHand)
        })
        .child(
            drawing(scale, move |bounds, scale, pen| {
                Fitting {
                    center: bounds.origin - pos(start, -PORT_RADIUS) * scale,
                    scale,
                }
                .paint(&mount, ring, pen)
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
    withdrawing: Vec<(Pos, Mount)>,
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
            let Some(root) = self.anchor_point(&release.from, release.input).or_else(|| {
                Some(*self.positions.get(&release.from.node)? + release.retired_outlet?)
            }) else {
                continue;
            };
            if let Some(shoulder) = release.dock(now) {
                if release.retired_outlet.is_some() {
                    let dock = Port::extending(false, Joint::LOCKED, shoulder, 0., None);
                    moving
                        .withdrawing
                        .push((self.camera.project(root), dock.into()));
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
                && let Some(position) = self.positions.get(&unplug.target.node)
            {
                let to = &unplug.target;
                let socket = self
                    .try_socket_point(to, true)
                    .unwrap_or(*position + unplug.local);
                let head = Head::straight(socket + pos(joint.shoulder, 0.));
                let path = self.lead(root, head, release.lane);
                let mount = Mount::joined(joint, path.plug);
                if unplug.reserve || ports.mounts.contains_key(&key(true, to)) {
                    moving
                        .withdrawing
                        .push((self.camera.project(socket), mount));
                } else {
                    ports.mounts.insert(key(true, to), mount);
                }
                (path.raised(joint.lift), Tip::Seated)
            } else {
                let mut path = self.lead(root, release.head, release.lane);
                path.reel(remaining);
                (path.raised(lift), Tip::Input)
            };
            if release.retired_outlet.is_some() {
                moving.withdrawing.push((
                    self.camera.project(root),
                    Mount {
                        angle: path.outlet,
                        ..Port::OUTLET.into()
                    },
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
                    let input = self.anchor_point(&wire.to, true).expect("connected input");
                    let lane = self.wire_lane(&wire.from, &wire.to);
                    let path = self.input_lead(input, head, lane, 1.);
                    ports.join(&wire.to, self.cables.joint(&wire.to), path.plug);
                    moving
                        .loose
                        .push((path.raised(joint.lift), Tip::Output(joint.turn)));
                    continue;
                }
                cable::Transfer::Withdrawing(socket, joint) => (
                    Head::straight(socket + pos(joint.shoulder, 0.)),
                    Some((socket, joint)),
                ),
                cable::Transfer::Loose(head) => (head, None),
            };
            if ports.picking_up(&wire.from, false) {
                continue;
            }
            let root = self.outlet_point(&wire.from).expect("connected output");
            let lane = if head.angle == 0. {
                self.wire_lane(&wire.from, &wire.to)
            } else {
                None
            };
            let path = self
                .lead(root, head, lane)
                .raised(withdrawing.map_or(1., |(_, joint)| joint.lift));
            ports.outlet(&wire.from, path.outlet);
            let loose = if let Some((socket, joint)) = withdrawing {
                moving
                    .withdrawing
                    .push((self.camera.project(socket), Mount::joined(joint, path.plug)));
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
            let Some(source) = self.anchor_point(from, input) else {
                continue;
            };
            if let Some(original) = wire.original()
                && self.wire_source.as_ref() == Some(wire)
                && let Some(joint) = self.cables.lifting()
            {
                let socket = self.socket_point(&original.to, true);
                let head = Head::straight(socket + pos(joint.shoulder, 0.));
                let lane = self.wire_lane(from, &original.to);
                let path = self.lead(source, head, lane);
                ports.outlet(from, path.outlet);
                ports.join(&original.to, joint, path.plug);
                moving.loose.push((path.raised(joint.lift), Tip::Seated));
                continue;
            }
            if let Some(to) = to {
                if self.try_socket_point(to, !input).is_none() {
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
                let path = self.lead(source, head, lane);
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
            .children(
                moving
                    .withdrawing
                    .into_iter()
                    .map(|(at, state)| port(state, at, scale, Ring::default())),
            )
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
                        sheet.paint(bounds.origin + pan, Pose::STILL, window, cx);
                    },
                )
                .size_full(),
            )
    }
}
