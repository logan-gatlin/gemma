mod plug;
mod sound;
use super::motion::ease;
use super::plugs::Want;
use super::stash::Saved;
use super::*;
pub(super) use plug::*;
use sound::Click;
use std::{
    f32::consts::{PI, TAU},
    sync::mpsc,
    time::{Duration, Instant},
};

const GAP: f32 = 4.;
pub(super) const APPROACH: f32 = LIP + GAP;
const CLEAR: f32 = APPROACH + CAP;
const DRAWN: f32 = BEZEL_EDGE + DRAWN_LENGTH + TAIL;

const ALIGN: u64 = 90;
const DRAW: u64 = 50;
const INSERT: u64 = 45;
const TURN: u64 = 80;
const UNLOCK: u64 = 55;
const WITHDRAW: u64 = 45;
const RELEASE: u64 = UNLOCK + WITHDRAW;
const REEL: u64 = 150;
const TRANSFER: u64 = 90;
const SHUT: u64 = 110;

fn stage(age: Duration, before: u64, length: u64) -> f32 {
    let length = motion::span(length);
    if length.is_zero() {
        return 1.;
    }
    let passed = age.saturating_sub(motion::span(before));
    (passed.as_secs_f32() / length.as_secs_f32()).min(1.)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Joint {
    pub shoulder: f32,
    pub turn: f32,
    pub lift: f32,
}

impl Joint {
    pub const LOCKED: Self = Self {
        shoulder: 0.,
        turn: 1.,
        lift: 0.,
    };

    fn insert(age: Duration) -> Self {
        Self {
            shoulder: 0.,
            turn: ease(stage(age, INSERT, TURN)),
            lift: 1. - ease(stage(age, 0, INSERT)),
        }
    }

    fn pickup(age: Duration) -> Self {
        let joint = Self::insert(age);
        Self {
            shoulder: CLEAR * joint.lift,
            turn: joint.turn,
            lift: 0.,
        }
    }

    fn lift_off(self, age: Duration) -> Self {
        let travel = ease(stage(age, UNLOCK, WITHDRAW));
        Self {
            shoulder: self.shoulder * (1. - travel),
            turn: self.turn * (1. - ease(stage(age, 0, UNLOCK))),
            lift: self.lift + (1. - self.lift) * travel,
        }
    }

    fn release(self, age: Duration) -> Self {
        let travel = ease(stage(age, UNLOCK, WITHDRAW));
        Self {
            shoulder: self.shoulder + (CLEAR - self.shoulder) * travel,
            turn: self.turn * (1. - ease(stage(age, 0, UNLOCK))),
            lift: self.lift * (1. - travel),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Port {
    Feed {
        joint: Joint,
        shoulder: f32,
        tip_lift: f32,
        connected: bool,
    },
    Open,
    Joined(Joint),
}

impl Port {
    pub const OUTLET: Self = Self::outlet(Joint::LOCKED);

    pub const fn outlet(joint: Joint) -> Self {
        Self::Feed {
            joint,
            shoulder: 0.,
            tip_lift: 0.,
            connected: true,
        }
    }
    pub const LOCKED: Self = Self::Joined(Joint::LOCKED);

    pub fn new(input: bool, connected: bool) -> Self {
        match (input, connected) {
            (_, false) => Self::Open,
            (false, true) => Self::OUTLET,
            (true, true) => Self::LOCKED,
        }
    }

    pub fn extending(joint: Joint, shoulder: f32, tip_lift: f32, current: Option<&Self>) -> Self {
        let connected = matches!(
            current,
            Some(Self::Feed {
                connected: true,
                ..
            })
        );
        Self::Feed {
            joint,
            shoulder,
            tip_lift,
            connected,
        }
    }

    pub(super) fn hit_span(self, dropping: bool) -> (f32, f32) {
        let (near, far) = self.span();
        if dropping {
            (near.min(-3. * PORT_RADIUS), far.max(APPROACH))
        } else {
            (near, far)
        }
    }

    pub fn span(self) -> (f32, f32) {
        match self {
            Self::Feed {
                joint,
                shoulder,
                tip_lift,
                connected,
            } => {
                let reach = (joint.shoulder
                    + (shoulder + CAP * magnification(tip_lift)).max(if connected {
                        BODY
                    } else {
                        CAP
                    }))
                .max(PORT_RADIUS);
                (-PORT_RADIUS, reach)
            }
            Self::Open => (-PORT_RADIUS, PORT_RADIUS),
            Self::Joined(joint) => (-PORT_RADIUS, joint.shoulder + BODY),
        }
    }
}

impl Head {
    fn towards(self, end: Self, progress: f32) -> Self {
        if progress >= 1. {
            return end;
        }
        let t = ease(progress);
        let turn = (end.angle - self.angle + PI).rem_euclid(TAU) - PI;
        Self {
            shoulder: self.shoulder + (end.shoulder - self.shoulder) * t,
            angle: self.angle + turn * t,
            guided: true,
            alignment: self.alignment + (end.alignment - self.alignment) * t,
        }
    }

    pub fn project(self, camera: Camera) -> Self {
        Self {
            shoulder: camera.project(self.shoulder),
            ..self
        }
    }

    pub fn pulled(source: Berth, pointer: Pos, draw: f32) -> Self {
        let Berth { at, way, .. } = source;
        let head = Self::pulled_ahead(way.ahead(at), way.ahead(pointer), draw);
        Self {
            shoulder: way.place(head.shoulder),
            angle: head.angle + way.angle(),
            ..head
        }
    }

    fn pulled_ahead(source: Pos, pointer: Pos, draw: f32) -> Self {
        let rest = source + pos(DRAWN, 0.);
        let root = source + pos(BEZEL_EDGE, 0.);
        let arm = rest + (pointer - rest) * draw - root;
        let distance = f32::from(arm.x).hypot(f32::from(arm.y));
        let reach = DRAWN - BEZEL_EDGE;
        if distance <= reach {
            return Self::straight(source + pos(DRAWN, 0.), 0.);
        }
        let direction = f32::from(arm.y).atan2(f32::from(arm.x)) * ease((distance - reach) / 32.);
        let shoulder = root + axis(direction) * distance;
        let angle_out = tilt(shoulder - source);
        let along = axis(angle_out);
        let across = point(-along.y, along.x);
        let grip = shoulder - source - along * BEZEL_EDGE;
        let project =
            |v: Pos| f32::from(grip.x) * f32::from(v.x) + f32::from(grip.y) * f32::from(v.y);
        let (x, y) = (project(along), project(across));
        let bend = ((x.hypot(y) - TAIL) * 0.5).min(4.65 * RADIUS);
        let angle = if x >= bend {
            y.atan2(x - bend)
        } else {
            let cy = y.abs() - bend;
            let tangent = cy.atan2(x) + (bend / x.hypot(cy)).asin();
            tangent.rem_euclid(std::f32::consts::TAU).copysign(y)
        };
        Self {
            shoulder,
            angle: angle_out + angle,
            guided: false,
            alignment: 0.,
        }
    }
}

#[derive(Clone, Copy)]
struct Glide {
    start: Instant,
    from: Head,
}

impl Glide {
    fn end(self) -> Instant {
        self.start + motion::span(ALIGN)
    }

    fn sample(self, now: Instant, goal: Head) -> Head {
        self.from
            .towards(goal, stage(now.duration_since(self.start), 0, ALIGN))
    }
}

struct Trial {
    wire: WireSource,
    end: Socket,
    answer: Option<mpsc::Receiver<Option<String>>>,
    reason: Option<String>,
    since: Instant,
}

struct Shutter {
    socket: Socket,
    start: Instant,
    from: f32,
    shut: bool,
}

impl Shutter {
    fn end(&self) -> Instant {
        self.start + motion::span(SHUT)
    }

    fn shown(&self, now: Instant) -> f32 {
        let goal = if self.shut { 1. } else { 0. };
        let age = now.saturating_duration_since(self.start);
        self.from + (goal - self.from) * ease(stage(age, 0, SHUT))
    }
}

struct Guide {
    target: Option<(Socket, bool)>,
    shown: Head,
    glide: Option<Glide>,
}

impl Guide {
    fn aim(&mut self, now: Instant, target: Option<(Socket, bool)>, goal: Head) {
        if self.target != target {
            self.target = target;
            self.glide = Some(Glide {
                start: now,
                from: self.shown,
            });
        }
        self.glide = self.glide.filter(|g| now < g.end());
        self.shown = self.glide.map_or(goal, |g| g.sample(now, goal));
    }
}

enum Approach {
    Open,
    FromInput,
    Replace,
    Swap,
    Displaced(Endpoint, Joint),
    Return(Head),
}

struct Landing {
    start: Instant,
    approach: Approach,
    align: Option<Glide>,
    clicked: bool,
}

pub(super) enum Transfer {
    Withdrawing(Berth, Joint, bool),
    Loose(Head),
    AtOutput(Head, Joint),
}

pub(super) struct Unplug {
    pub target: Endpoint,
    pub local: Berth,
    pub reserve: bool,
    joint: Joint,
}

pub(super) struct Release {
    pub input: bool,
    pub from: Endpoint,
    pub head: Head,
    pub lane: Option<Lane>,
    pub unplug: Option<Unplug>,
    pub retired_outlet: Option<Berth>,
    pub was_held: bool,
    clear_at: Instant,
}

impl Release {
    pub fn withdrawing(&self, now: Instant) -> Option<(&Unplug, Joint)> {
        let unplug = self.unplug.as_ref()?;
        let left = self.clear_at.saturating_duration_since(now);
        let age = motion::span(RELEASE).saturating_sub(left);
        Some((unplug, unplug.joint.release(age)))
    }
    fn reel(&self, now: Instant) -> Duration {
        now.saturating_duration_since(self.clear_at)
    }
    pub fn remaining(&self, now: Instant) -> f32 {
        1. - ease(stage(self.reel(now), 0, REEL))
    }
    pub fn dock(&self, now: Instant) -> Option<f32> {
        let age = self.reel(now);
        (age >= motion::span(REEL)).then(|| DRAWN * (1. - ease(stage(age, REEL, DRAW))))
    }
}

#[derive(Clone, Copy)]
struct Pickup {
    draw_at: Instant,
    seating: bool,
    press: Pos,
    pull: f32,
}

impl Pickup {
    fn new(now: Instant, connected: bool, pointer: Pos) -> Self {
        let delay = if connected { 0 } else { INSERT + TURN };
        Self {
            draw_at: now + motion::span(delay),
            seating: !connected,
            press: pointer,
            pull: 0.,
        }
    }

    fn ready(self) -> Instant {
        self.draw_at + motion::span(DRAW)
    }

    fn track(&mut self, pointer: Pos, scale: f32, targeting: bool) -> bool {
        if self.pull >= DRAWN {
            return false;
        }
        let delta = (pointer - self.press) / scale;
        let distance = f32::from(delta.x).hypot(f32::from(delta.y));
        self.pull = if targeting {
            DRAWN
        } else {
            self.pull.max(distance)
        };
        self.pull >= DRAWN
    }

    fn joint(self, now: Instant) -> Joint {
        if self.seating && now < self.draw_at {
            let left = self.draw_at.duration_since(now);
            let age = motion::span(INSERT + TURN).saturating_sub(left);
            Joint::pickup(age)
        } else {
            Joint::LOCKED
        }
    }

    fn port(self, now: Instant, current: Option<&Port>) -> Option<Port> {
        if self.pull >= DRAWN || now >= self.ready() {
            return None;
        }
        let age = now.duration_since(self.draw_at);
        let shoulder = self.pull.max(DRAWN * ease(stage(age, 0, DRAW)));
        Some(Port::extending(
            self.joint(now),
            shoulder,
            ease(shoulder / DRAWN),
            current,
        ))
    }
}

pub(super) struct Cables {
    pub now: Instant,
    pickups: HashMap<Endpoint, Pickup>,
    input_pickups: HashMap<Endpoint, Pickup>,
    guide: Option<Guide>,
    trial: Option<Trial>,
    shutters: Vec<Shutter>,
    dropped: HashMap<Endpoint, Glide>,
    lifting: Option<(Instant, Joint)>,
    incoming: HashMap<Endpoint, Landing>,
    pub returning: Vec<Release>,
}

impl Default for Cables {
    fn default() -> Self {
        Self {
            now: Instant::now(),
            pickups: HashMap::new(),
            input_pickups: HashMap::new(),
            guide: None,
            trial: None,
            shutters: vec![],
            dropped: HashMap::new(),
            lifting: None,
            incoming: HashMap::new(),
            returning: vec![],
        }
    }
}

impl Cables {
    pub fn pick_up(&mut self, source: &WireSource, connections: &[Connection], pointer: Pos) {
        let now = Instant::now();
        if let WireSource::Move(wire) | WireSource::Insert(wire) = source {
            self.lifting = Some((now, self.joint(&wire.to)));
            self.incoming.remove(&wire.to);
            Click::Release.play();
        } else if let WireSource::EmptyInput(to) = source {
            self.input_pickups
                .insert(to.clone(), Pickup::new(now, false, pointer));
        } else {
            let from = source.anchor();
            let occupied = connections.iter().any(|wire| &wire.from == from)
                || self.returning.iter().any(|r| &r.from == from);
            self.pickups
                .entry(from.clone())
                .or_insert_with(|| Pickup::new(now, occupied, pointer));
        }
    }

    fn end_pickup(&mut self) {
        self.guide = None;
        self.lifting = None;
    }

    pub fn rest(&self) -> bool {
        let ends = [&self.pickups, &self.input_pickups];
        ends.iter().all(|ends| ends.is_empty())
            && self.shutters.is_empty()
            && self.incoming.is_empty()
            && self.returning.is_empty()
            && self.lifting().is_none()
    }

    pub fn refusal(&self) -> Option<(&Socket, &str, Instant)> {
        let trial = self.trial.as_ref()?;
        Some((&trial.end, trial.reason.as_deref()?, trial.since))
    }

    pub fn bars(&self, socket: &Socket) -> bool {
        self.refusal().is_some_and(|(end, _, _)| end == socket)
    }

    pub fn shut(&self, marked: impl Fn(&Socket) -> bool) -> f32 {
        let shutter = self.shutters.iter().find(|s| marked(&s.socket));
        shutter.map_or(0., |shutter| shutter.shown(self.now))
    }

    fn move_shutters(&mut self) -> bool {
        let now = self.now;
        let barred = self.refusal().map(|(end, _, _)| end.clone());
        for shutter in &mut self.shutters {
            let shut = barred.as_ref() == Some(&shutter.socket);
            if shut != shutter.shut {
                shutter.from = shutter.shown(now);
                (shutter.start, shutter.shut) = (now, shut);
            }
        }
        if let Some(socket) = barred
            && self.shutters.iter().all(|s| s.socket != socket)
        {
            self.shutters.push(Shutter {
                socket,
                start: now,
                from: 0.,
                shut: true,
            });
        }
        self.shutters.retain(|s| s.shut || now < s.end());
        self.shutters.iter().any(|s| now < s.end())
    }

    pub fn lifting(&self) -> Option<Joint> {
        let (start, joint) = self.lifting?;
        let age = self.now.duration_since(start);
        (age < motion::span(RELEASE)).then(|| joint.lift_off(age))
    }

    fn land(&mut self, to: Endpoint, now: Instant, approach: Approach, align: Option<Glide>) {
        let delay = match approach {
            Approach::Open | Approach::FromInput => 0,
            Approach::Replace => RELEASE,
            Approach::Swap | Approach::Displaced(..) => RELEASE + TRANSFER,
            Approach::Return(_) => TRANSFER,
        };
        self.incoming.insert(
            to,
            Landing {
                start: now + motion::span(delay),
                approach,
                align,
                clicked: false,
            },
        );
    }

    pub fn joint(&self, target: &Endpoint) -> Joint {
        if let Some(pickup) = self.input_pickups.get(target) {
            return pickup.joint(self.now);
        }
        self.incoming.get(target).map_or(Joint::LOCKED, |landing| {
            if matches!(landing.approach, Approach::FromInput) {
                return Joint::LOCKED;
            }
            Joint::insert(self.now.duration_since(landing.start))
        })
    }

    pub fn outlet_joint(&self, from: &Endpoint) -> Joint {
        self.pickups
            .get(from)
            .map_or(Joint::LOCKED, |pickup| pickup.joint(self.now))
    }

    fn pickups(&self, input: bool) -> &HashMap<Endpoint, Pickup> {
        if input {
            &self.input_pickups
        } else {
            &self.pickups
        }
    }

    fn pickups_mut(&mut self, input: bool) -> &mut HashMap<Endpoint, Pickup> {
        if input {
            &mut self.input_pickups
        } else {
            &mut self.pickups
        }
    }

    pub fn pickup_port(
        &self,
        from: &Endpoint,
        input: bool,
        current: Option<&Port>,
    ) -> Option<Port> {
        self.pickups(input).get(from)?.port(self.now, current)
    }

    pub fn reserve_rows(&self, node: &str, layout: &mut CardLayout) {
        let mut rows = self
            .returning
            .iter()
            .filter_map(|r| r.unplug.as_ref())
            .filter(|u| u.reserve && u.target.node == node && layout.doors.is_empty())
            .map(|u| u.local.at.y)
            .collect::<Vec<_>>();
        rows.sort_by(|a, b| f32::from(*a).total_cmp(&f32::from(*b)));
        for y in rows {
            layout.reserve_row(y);
        }
        for r in &self.returning {
            if r.from.node == node
                && let Some(seat) = r.retired_outlet
            {
                let bottom = seat.at.y + px(PORT_RADIUS);
                layout.bounds.size.height = layout.bounds.size.height.max(bottom);
            }
        }
    }

    pub fn advance(&mut self, now: Instant) -> (bool, bool) {
        let previous = self.now;
        self.now = now;
        let mut layout = false;
        let mut click = false;
        for pickups in [&mut self.pickups, &mut self.input_pickups] {
            pickups.retain(|_, pickup| {
                let seat = pickup.draw_at - motion::span(TURN);
                click |= pickup.seating && previous < seat && now >= seat;
                now.duration_since(pickup.draw_at) < motion::span(2 * DRAW)
            });
        }
        self.incoming.retain(|_, landing| {
            let age = now.duration_since(landing.start);
            if !landing.clicked && age >= motion::span(INSERT) {
                landing.clicked = true;
                click = true;
            }
            age < motion::span(INSERT + TURN)
        });
        if click {
            Click::Seat.play();
        }
        self.returning.retain_mut(|r| {
            if now >= r.clear_at
                && let Some(unplug) = r.unplug.take()
            {
                layout |= unplug.reserve;
            }
            let returning = r.reel(now) < motion::span(REEL + DRAW);
            layout |= !returning && r.retired_outlet.is_some();
            returning
        });
        (
            !self.pickups.is_empty()
                || !self.input_pickups.is_empty()
                || self.dropped.values().any(|g| now < g.end())
                || self.lifting().is_some()
                || !self.incoming.is_empty()
                || !self.returning.is_empty(),
            layout,
        )
    }
}

impl CardLayout {
    pub fn footprint(&self) -> Bounds<Pixels> {
        let sides = [(true, &self.ports.inputs), (false, &self.ports.outputs)];
        let ports = sides
            .into_iter()
            .flat_map(|(input, ports)| (0..ports.len()).map(move |i| (input, i)));
        let seats = ports.filter_map(|(input, i)| Some((input, self.ports.seat(input, i)?)));
        seats.fold(self.bounds, |bounds, (input, seat)| {
            let cable = Port::new(input, true).span();
            bounds.union(&(seat.way.span(cable, 0.) + seat.at))
        })
    }
}

impl Editor {
    pub(super) fn paper_tag(&self, id: &str) -> bool {
        matches!(
            self.place_of(id),
            Some(gemma::Place::Group(_) | gemma::Place::Inlet(_) | gemma::Place::Outlet(_))
        )
    }

    pub(super) fn rail_port(&self, end: &Endpoint, input: bool) -> Option<(Berth, Bounds<Pixels>)> {
        for host in self.worker.snapshot.ancestors(&end.node) {
            let case = self.pose(host)?;
            if !case.visible {
                continue;
            }
            let shell = self.shown(host)?;
            if let Some((_, seat)) = shell
                .hidden_ports
                .iter()
                .find(|(s, _)| s.input == input && s.endpoint == *end)
            {
                return Some((case.port(*seat), case.bounds(shell.bounds)));
            }
        }
        None
    }

    pub(super) fn port_on_card(
        &self,
        end: &Endpoint,
        input: bool,
    ) -> Option<(Berth, Bounds<Pixels>)> {
        let spec = self.worker.snapshot.interfaces.get(&end.node)?;
        let row = row_of(spec, &end.port, input)?;
        let layout = self.shown(&end.node)?;
        let pose = self.pose(&end.node)?;
        if !pose.visible
            && let Some(port) = self.rail_port(end, input)
        {
            return Some(port);
        }
        let seat = pose.port(layout.ports.seat(input, row)?);
        Some((seat, pose.bounds(layout.bounds)))
    }

    pub(super) fn port_seat(&self, end: &Endpoint, input: bool) -> Option<Berth> {
        self.port_on_card(end, input).map(|(seat, _)| seat)
    }

    pub(super) fn socket_seat(&self, end: &Endpoint, input: bool) -> Berth {
        self.port_seat(end, input)
            .expect("connected port in current graph")
    }

    pub(super) fn socket_point(&self, end: &Endpoint, input: bool) -> Option<Pos> {
        self.port_seat(end, input).map(|seat| seat.at)
    }

    pub(super) fn target_port(&self) -> Option<Socket> {
        let start = self.wire_source.as_ref().filter(|_| self.laid.is_none())?;
        let (_, other) = self.node_at(self.pointer)?;
        other.filter(|end| end.input != start.from_input() && !self.capped(end))
    }

    pub(super) fn mismatched(&self) -> Option<Socket> {
        let start = self.wire_source.as_ref().filter(|_| self.laid.is_none())?;
        let (_, end) = self.node_at(self.pointer)?;
        end.filter(|end| {
            end.input == start.from_input()
                && !self.grips(end)
                && !self.shut(end)
                && self.port_seat(&end.endpoint, end.input).is_some()
        })
    }

    pub(super) fn try_socket(&mut self, end: Option<&Socket>) -> bool {
        let trial = self.cables.trial.take();
        self.cables.trial = if let Some(wire) = &self.wire_source {
            end.map(|end| {
                let same = |trial: &Trial| trial.end == *end && trial.wire == *wire;
                trial.filter(same).unwrap_or_else(|| {
                    let reason = (end.input == wire.from_input()).then(|| {
                        if end.input {
                            "Connect to an output.".into()
                        } else {
                            "Connect to an input.".into()
                        }
                    });
                    let answer = reason
                        .is_none()
                        .then(|| self.worker.refusal(wire.clone(), end.endpoint.clone()));
                    Trial {
                        wire: wire.clone(),
                        end: end.clone(),
                        answer,
                        reason,
                        since: self.cables.now,
                    }
                })
            })
        } else {
            trial.filter(|trial| {
                let mut coming = self.worker.pending_connections();
                coming.any(|(wire, end)| *wire == trial.wire && *end == trial.end.endpoint)
            })
        };
        let mut waits = false;
        if let Some(trial) = &mut self.cables.trial
            && let Some(answer) = &trial.answer
        {
            match answer.try_recv() {
                Err(mpsc::TryRecvError::Empty) => waits = true,
                told => (trial.answer, trial.reason) = (None, told.ok().flatten()),
            }
        }
        self.cables.move_shutters() || waits
    }

    pub(super) fn transfer(&self, wire: &Connection) -> Option<Transfer> {
        let landing = self.cables.incoming.get(&wire.to)?;
        if matches!(landing.approach, Approach::FromInput) {
            let now = self.cables.now;
            let goal = Head::seated(self.port_seat(&wire.from, false)?);
            if let Some(glide) = landing.align.filter(|g| now < g.end()) {
                return Some(Transfer::AtOutput(
                    glide.sample(now, goal),
                    Joint::insert(Duration::ZERO),
                ));
            }
            let plug = Joint::insert(now.duration_since(landing.start));
            if plug.lift == 0.
                && self
                    .worker
                    .snapshot
                    .graph
                    .connections
                    .iter()
                    .any(|other| other.from == wire.from && other.to != wire.to)
            {
                return None;
            }
            return Some(Transfer::AtOutput(goal, plug));
        }
        if self.cables.now >= landing.start {
            return None;
        }
        let remaining = landing.start - self.cables.now;
        let age = motion::span(RELEASE + TRANSFER).saturating_sub(remaining);
        let goal = Head::seated(self.socket_seat(&wire.to, true));
        if let Some(glide) = landing.align.filter(|g| self.cables.now < g.end()) {
            return Some(Transfer::Loose(glide.sample(self.cables.now, goal)));
        }
        let head = match &landing.approach {
            Approach::Displaced(origin, joint) => {
                let tag = self.paper_tag(&origin.node);
                let origin = self.port_seat(origin, true)?;
                if remaining > motion::span(TRANSFER) {
                    return Some(Transfer::Withdrawing(origin, joint.lift_off(age), tag));
                }
                Head::seated(origin).towards(goal, stage(age, RELEASE, TRANSFER))
            }
            Approach::Return(head) => head.towards(goal, stage(age, RELEASE, TRANSFER)),
            _ => goal,
        };
        Some(Transfer::Loose(head))
    }

    pub(super) fn lifted(&self, wire: &Connection) -> bool {
        self.wire_source.as_ref().and_then(WireSource::original) == Some(wire)
            || self
                .worker
                .pending_connections()
                .any(|(source, _)| source.original() == Some(wire))
            || self.transfer(wire).is_some()
    }

    fn entrance(&self, target: &Endpoint, reverse: bool) -> Option<Head> {
        let end = Socket {
            endpoint: target.clone(),
            input: !reverse,
        };
        let seat = self.port_seat(target, end.input)?;
        let reach = if self.cables.bars(&end) { CLEAR } else { 0. };
        Some(Head::seated(seat.out(reach)))
    }

    pub(super) fn anchor(&self, end: &Endpoint, input: bool) -> Option<Berth> {
        let joint = if input {
            self.cables.joint(end)
        } else {
            self.cables.outlet_joint(end)
        };
        Some(self.port_seat(end, input)?.out(joint.shoulder))
    }

    fn free_head(&self, wire: &WireSource, source: Berth) -> Head {
        let pull = self
            .cables
            .pickups(wire.from_input())
            .get(wire.anchor())
            .filter(|pickup| pickup.pull == 0.)
            .map_or(1., |pickup| {
                ease(stage(
                    self.cables.now.duration_since(pickup.ready()),
                    0,
                    DRAW,
                ))
            });
        Head::pulled(source, self.loose_end(), pull)
    }

    fn loose_end(&self) -> Pos {
        match (self.laid, &self.drag) {
            (None, _) => self.camera.unproject(self.pointer),
            (
                Some(laid),
                Some(Drag::Create {
                    kind,
                    saved,
                    initial,
                    press,
                }),
            ) => {
                let saved = saved.as_deref();
                let at = self.drop_position(kind, saved, *initial, *press);
                self.jack_of(kind, saved).map_or(laid, |jack| at + jack)
            }
            (Some(laid), _) => laid,
        }
    }

    pub(super) fn jack_of(&self, kind: &str, saved: Option<&Saved>) -> Option<Pos> {
        self.laid?;
        let want = self.wanted()?;
        let input = !self.wire_source.as_ref()?.from_input();
        if let Some(cast) = saved.and_then(|saved| self.cast(saved)) {
            return cast.jack(&want, input);
        }
        let spec = &self.worker.library.get(kind)?.interface;
        let row = row_of(spec, want.seats(spec).first()?.1, input)?;
        let card = self.library_layouts.get(kind)?;
        Some(card.ports.seat(input, row)?.at)
    }

    pub(super) fn wanted(&self) -> Option<Want> {
        let wire = self.wire_source.as_ref()?;
        Want::of(wire, &self.worker.snapshot.interfaces)
    }

    pub(super) fn put_between(
        &mut self,
        kind: String,
        saved: Option<Arc<Saved>>,
        wire: WireSource,
        end: Endpoint,
        view: gpui::Size<Pixels>,
    ) {
        let input = wire.from_input();
        let ends = self
            .anchor(wire.anchor(), input)
            .map(|seat| seat.at)
            .zip(self.socket_point(&end, !input));
        let Some((from, to)) = ends else {
            return;
        };
        let at = self.block_position(saved.as_deref(), &kind, (from + to) * 0.5, view);
        self.reveal_new(&kind, saved.as_deref(), at, view);
        let back = wire.answer(end);
        let edit = self.adding(kind, saved, at);
        self.worker
            .queue(Edit::Plug(Box::new(edit), vec![wire, back]));
    }

    pub(super) fn swing_to(&mut self, to: Pos) {
        self.laid = Some(to);
        if let Some(guide) = &mut self.cables.guide {
            guide.glide = Some(Glide {
                start: self.cables.now,
                from: guide.shown,
            });
        }
    }

    pub(super) fn seat_cable(&mut self, seated: Option<&(WireSource, Option<Connection>)>) {
        let Some((wire, seat)) = seated else {
            return;
        };
        let busy = self.picker.is_some() || self.shows_choices();
        if self.laid.is_none() || busy || self.wire_source.as_ref() != Some(wire) {
            return;
        }
        let Some(seat) = seat else {
            return self.cancel_wire();
        };
        let now = Instant::now();
        let align = self.cables.guide.take().map(|guide| Glide {
            start: now,
            from: guide.shown,
        });
        let approach = if wire.from_input() {
            Approach::FromInput
        } else {
            Approach::Open
        };
        let start = align.map_or(now, Glide::end);
        self.cables.land(seat.to.clone(), start, approach, align);
        self.cables.end_pickup();
        self.wire_source = None;
        self.laid = None;
    }

    pub(super) fn guide_head(&mut self, target: Option<&Socket>) -> bool {
        let Some(wire) = &self.wire_source else {
            return false;
        };
        let Some(source) = self.anchor(wire.anchor(), wire.from_input()) else {
            return false;
        };
        if wire.original().is_none()
            && let Some(pickup) = self
                .cables
                .pickups_mut(wire.from_input())
                .get_mut(wire.anchor())
            && pickup.track(self.pointer, self.camera.scale(), target.is_some())
        {
            self.cables.guide = None;
        }
        if self.cables.guide.is_none() {
            let origin = wire.original().map(|w| &w.to);
            let shown = origin
                .and_then(|to| self.port_seat(to, true))
                .map(Head::seated)
                .unwrap_or_else(|| self.free_head(wire, source));
            self.cables.guide = Some(Guide {
                target: origin.map(|to| {
                    let (endpoint, input) = (to.clone(), true);
                    (Socket { endpoint, input }, false)
                }),
                shown,
                glide: None,
            });
        }
        if self.cables.lifting().is_some() {
            return false;
        }
        let goal = target
            .and_then(|end| self.entrance(&end.endpoint, !end.input))
            .unwrap_or_else(|| self.free_head(wire, source));
        let now = self.cables.now;
        let target = target.map(|end| (end.clone(), self.cables.bars(end)));
        let guide = self.cables.guide.as_mut().unwrap();
        guide.aim(now, target, goal);
        guide.glide.is_some()
    }

    pub(super) fn held_head(&self, wire: &WireSource, target: Option<&Endpoint>) -> Option<Head> {
        if self.wire_source.as_ref() == Some(wire) {
            return self.cables.guide.as_ref().map(|g| g.shown);
        }
        let to = target?;
        let goal = self.entrance(to, wire.from_input())?;
        Some(
            self.cables
                .dropped
                .get(wire.input_end(to))
                .map_or(goal, |g| g.sample(self.cables.now, goal)),
        )
    }

    pub(super) fn drop_head(&mut self, target: &Socket) {
        self.cables.lifting = None;
        self.guide_head(Some(target));
        if let Some(glide) = self.cables.guide.take().and_then(|g| g.glide) {
            let input = self
                .wire_source
                .as_ref()
                .unwrap()
                .input_end(&target.endpoint);
            self.cables.dropped.insert(input.clone(), glide);
        }
        self.cables.end_pickup();
    }

    fn return_loose(&mut self, from: Endpoint, input: bool, head: Head, target: Option<Endpoint>) {
        let Some(root) = self.port_seat(&from, input) else {
            return;
        };
        let pickup = self
            .cables
            .pickups(input)
            .get(&from)
            .copied()
            .filter(|p| p.pull < DRAWN);
        if pickup.is_some() {
            self.cables.pickups_mut(input).remove(&from);
        }
        if pickup.is_some_and(|p| self.cables.now < p.draw_at) {
            return;
        }
        let lane = target.and_then(|to| self.held_lane(&from, &to, input));
        let mut clear_at = Instant::now();
        if head.angle == root.way.angle() && head.shoulder == root.out(DRAWN).at {
            let drawn = motion::span(DRAW);
            let age = pickup.map_or(drawn, |p| {
                self.cables.now.duration_since(p.draw_at).min(drawn)
            });
            clear_at -= motion::span(REEL) + drawn - age;
        }
        self.cables.returning.push(Release {
            input,
            from,
            head,
            lane,
            unplug: None,
            retired_outlet: None,
            was_held: true,
            clear_at,
        });
    }

    pub(super) fn release_held(&mut self) {
        if let Some(start) = &self.wire_source
            && let Some(source) = self.anchor(start.anchor(), start.from_input())
        {
            let target = self.target_port().map(|s| s.endpoint);
            let head = self
                .cables
                .guide
                .as_ref()
                .map_or_else(|| self.free_head(start, source), |g| g.shown);
            match start {
                WireSource::Move(wire) | WireSource::Insert(wire) => {
                    let approach = if (target.as_ref() == Some(&wire.to)
                        && self
                            .cables
                            .guide
                            .as_ref()
                            .is_some_and(|g| g.glide.is_none()))
                        || self.cables.lifting().is_some()
                    {
                        Approach::Open
                    } else {
                        Approach::Return(head)
                    };
                    self.cables
                        .land(wire.to.clone(), Instant::now(), approach, None);
                }
                WireSource::Output(from) | WireSource::EmptyInput(from) => {
                    self.return_loose(from.clone(), start.from_input(), head, target)
                }
            }
        }
        self.cables.end_pickup();
    }

    pub(super) fn cable_edit(&mut self, next: &worker::Snapshot, accepted: bool) {
        if !self.worker.wiring() {
            return;
        }
        let moved = self
            .worker
            .connecting()
            .and_then(|(source, _)| source.original());
        let now = Instant::now();
        let destination = self
            .worker
            .connecting()
            .map(|(source, target)| source.input_end(target));
        let mut align = destination
            .and_then(|to| self.cables.dropped.remove(to))
            .filter(|g| now < g.end());
        if let Some((WireSource::EmptyInput(to), from)) = self.worker.connecting() {
            if accepted {
                self.cables.land(
                    to.clone(),
                    align.map_or(now, Glide::end),
                    Approach::FromInput,
                    align,
                );
            } else if let Some(goal) = self.entrance(from, true) {
                let head = align.map_or(goal, |g| g.sample(self.cables.now, goal));
                self.return_loose(to.clone(), true, head, Some(from.clone()));
            }
            return;
        }
        let preview = || {
            let goal = self.entrance(destination?, false)?;
            Some(align.map_or(goal, |g| g.sample(self.cables.now, goal)))
        };
        if let Some(wire) = moved
            && next.graph.connections.contains(wire)
        {
            let approach = preview().map_or(Approach::Open, Approach::Return);
            self.cables.land(wire.to.clone(), now, approach, None);
            return;
        }
        if !accepted {
            if let Some((WireSource::Output(from), to)) = self.worker.connecting()
                && let Some(head) = preview()
            {
                self.return_loose(from.clone(), false, head, Some(to.clone()));
            }
            return;
        }
        if let (Some(wire), Some(to)) = (moved, destination)
            && wire.to.node == to.node
            && !next.interfaces[&to.node].inputs.contains_key(&wire.to.port)
            && let Some(from) = preview()
        {
            align = Some(Glide { start: now, from });
        }
        let begin = align.map_or(now, Glide::end);
        let (routes, open) = (
            &self.worker.snapshot.routes,
            self.levels.groups().next_back(),
        );
        let on_show = |wire: &&Connection| routes.home(&wire.to.node) == open;
        let before = || {
            self.worker
                .snapshot
                .graph
                .connections
                .iter()
                .filter(on_show)
        };
        let after = next.graph.connections.iter().filter(on_show);
        let mut detached = false;
        let mut destinations: HashMap<_, _> = after.map(|w| (&w.to, &w.from)).collect();
        for wire in before() {
            if destinations.get(&wire.to).copied() == Some(&wire.from) {
                destinations.remove(&wire.to);
                continue;
            }
            let held = self.wire_source.as_ref().and_then(WireSource::original);
            if moved == Some(wire) || held == Some(wire) {
                continue;
            }
            let joint = self.cables.joint(&wire.to);
            let loose = match self.transfer(wire) {
                Some(Transfer::Loose(head)) => Some(head),
                _ => None,
            };
            self.cables.incoming.remove(&wire.to);
            if let Some(original) = moved
                && destinations.get(&original.to).copied() == Some(&wire.from)
            {
                destinations.remove(&original.to);
                self.cables.land(
                    original.to.clone(),
                    begin,
                    Approach::Displaced(wire.to.clone(), joint),
                    None,
                );
                continue;
            }
            let Some(source) = next.interfaces.get(&wire.from.node) else {
                continue;
            };
            let socket = self.socket_seat(&wire.to, true);
            let root = self.socket_seat(&wire.from, false);
            let within =
                |seat: Berth, node: &str| seat.moved(self.seen_at(node).unwrap_or_default() * -1.);
            let retired_outlet = (!source.outputs.contains_key(&wire.from.port))
                .then(|| within(root, &wire.from.node));
            detached |= loose.is_none();
            let spec = next.interfaces.get(&wire.to.node);
            let unplug = spec.filter(|_| loose.is_none()).map(|spec| Unplug {
                target: wire.to.clone(),
                local: within(socket, &wire.to.node),
                reserve: !spec.inputs.contains_key(&wire.to.port),
                joint,
            });
            let (shoulder, delay) = if unplug.is_some() {
                (CLEAR, RELEASE)
            } else {
                (joint.shoulder, 0)
            };
            let head = loose.unwrap_or(Head::seated(socket.out(shoulder)));
            let lane = self.wire_lane(&wire.from, &wire.to);
            self.cables.returning.push(Release {
                input: false,
                from: wire.from.clone(),
                head,
                lane,
                unplug,
                retired_outlet,
                was_held: loose.is_some(),
                clear_at: begin + motion::span(delay),
            });
        }
        if detached {
            Click::Release.play();
        }
        for (to, _) in destinations {
            let occupied = before().any(|w| &w.to == to);
            let approach = match (occupied, moved) {
                (false, _) => Approach::Open,
                (true, None) => Approach::Replace,
                (true, Some(_)) => Approach::Swap,
            };
            self.cables.land(to.clone(), begin, approach, align);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leaves(at: Pos) -> Berth {
        let way = Way::Right;
        let bare = false;
        Berth { at, way, bare }
    }

    #[test]
    fn empty_output_has_the_same_hole_and_hit_area_as_an_empty_input() {
        let output = Port::new(false, false);
        assert!(matches!(output, Port::Open));
        assert_eq!(output.span(), Port::new(true, false).span());
    }

    #[test]
    fn a_loose_end_can_land_past_the_socket_on_either_faceplate_edge() {
        for input in [true, false] {
            for attached in [true, false] {
                let port = Port::new(input, attached);
                let (near, far) = port.hit_span(true);
                let drop = near..=far;
                assert!(drop.contains(&-40.) && !drop.contains(&-50.));
                assert!(drop.contains(&16.));
                let (near, far) = port.hit_span(false);
                assert!(!(near..=far).contains(&-20.));
                assert!(drop.contains(&near) && drop.contains(&far));
            }
        }
    }

    #[test]
    fn stationary_click_seats_and_turns_before_the_cable_extends() {
        let now = Instant::now();
        let pickup = Pickup::new(now, false, Pos::default());
        let at = |ms| pickup.port(now + Duration::from_millis(ms), None);
        let mut last = Joint {
            shoulder: CLEAR,
            lift: 0.,
            turn: 0.,
        };
        for ms in 0..INSERT + TURN {
            let Some(Port::Feed {
                joint: plug,
                connected: false,
                shoulder: 0.,
                tip_lift: 0.,
            }) = at(ms)
            else {
                panic!("cable drawn before the output locked at {ms} ms");
            };
            assert!((0.0..=last.shoulder).contains(&plug.shoulder));
            assert!(plug.turn >= last.turn);
            assert!(plug.turn == 0. || plug.shoulder == 0.);
            last = plug;
        }
        assert!(last.turn > 0.999);
        let drawing = INSERT + TURN;
        assert!(matches!(at(drawing), Some(Port::Feed { shoulder: 0., .. })));
        assert!(
            matches!(at(drawing + DRAW / 2), Some(Port::Feed { shoulder, .. }) if shoulder > 0. && shoulder < DRAWN)
        );
        assert!(pickup.port(pickup.ready(), None).is_none());
    }

    #[test]
    fn dragging_frees_the_plug_while_the_outlet_is_still_seating() {
        let start = Instant::now();
        let press = pos(120., 260.);
        for scale in [0.25, 1., 4.] {
            for connected in [false, true] {
                let mut pickup = Pickup::new(start, connected, press);
                let pointer = press + pos(190., -125.) * scale;
                assert!(pickup.track(pointer, scale, false));
                for ms in [INSERT / 3, INSERT - 1, INSERT, INSERT + TURN, 400] {
                    let now = start + Duration::from_millis(ms);
                    assert!(pickup.port(now, None).is_none());
                    let joint = pickup.joint(now);
                    if !connected && ms < INSERT {
                        assert!(joint.shoulder > 0. && joint.turn == 0.);
                    }
                    let source = leaves(press / scale).out(joint.shoulder);
                    let head = Head::pulled(source, pointer / scale, 1.);
                    let error = head.shoulder * scale - pointer;
                    assert!(error.x.abs().max(error.y.abs()) < px(0.001));
                }
            }
        }
    }

    #[test]
    fn a_short_pull_extends_the_guards_without_waiting_for_the_lock() {
        let start = Instant::now();
        let mut pickup = Pickup::new(start, false, Pos::default());
        let now = start + Duration::from_millis(INSERT / 2);
        pickup.track(pos(40., 0.), 2., false);
        let Some(Port::Feed {
            joint, shoulder, ..
        }) = pickup.port(now, None)
        else {
            panic!()
        };
        assert!(joint.shoulder > 0.);
        assert_eq!(shoulder, 20.);
        assert!(pickup.track(pos(45., 0.), 2., true));
        assert!(pickup.port(now, None).is_none());
    }

    #[test]
    fn drawing_a_branch_keeps_the_first_plug_locked() {
        let now = Instant::now();
        let pickup = Pickup::new(now, true, Pos::default());
        for ms in 0..DRAW {
            let port = pickup.port(now + Duration::from_millis(ms), Some(&Port::OUTLET));
            assert!(matches!(
                port,
                Some(Port::Feed {
                    connected: true,
                    ..
                })
            ));
        }
        assert!(pickup.port(pickup.ready(), Some(&Port::OUTLET)).is_none());
    }

    #[test]
    fn plug_locks_only_when_concentric() {
        let hover = Joint::pickup(Duration::ZERO);
        assert_eq!(hover.shoulder - CAP - LIP, GAP);
        for i in 0..=100 {
            let t = i as f32 / 100.;
            let entering = Joint::insert(motion::span(INSERT + TURN).mul_f32(t));
            let leaving = Joint::LOCKED.release(motion::span(RELEASE).mul_f32(t));
            for joint in [entering, leaving] {
                assert!(joint.turn == 0. || joint.shoulder == 0.);
            }
        }
        let gone = Joint::LOCKED.release(motion::span(RELEASE));
        assert_eq!(gone.shoulder, CLEAR);
    }

    #[test]
    fn entering_retargeting_and_leaving_a_port_continue_from_the_visible_pose() {
        let now = Instant::now();
        let at = |fraction| now + motion::span(ALIGN).mul_f32(fraction);
        let socket = |port: &str| Socket {
            endpoint: Endpoint {
                node: "mix".into(),
                port: port.into(),
            },
            input: true,
        };
        let target = Some((socket("in0"), false));
        let other = Some((socket("in1"), false));
        let free = Head::pulled(leaves(Pos::default()), pos(302., 78.), 1.);
        let open = Head::straight(pos(330., 80.), 0.);
        let busy = Head::straight(pos(330., 126.), 0.);
        let mut guide = Guide {
            target: None,
            shown: free,
            glide: None,
        };
        let same_pose = |a: Head, b: Head| {
            assert_eq!(a.shoulder, b.shoulder);
            assert_eq!(a.angle, b.angle);
        };
        guide.aim(now, target.clone(), open);
        same_pose(guide.shown, free);
        guide.aim(at(0.4), target.clone(), open);
        let partial = guide.shown;
        assert!(partial.angle > 0. && partial.angle < free.angle);
        guide.aim(at(0.4), other.clone(), busy);
        same_pose(guide.shown, partial);
        for i in 1..=11 {
            guide.aim(at(0.4 + i as f32 / 10.), other.clone(), busy);
        }
        same_pose(guide.shown, busy);
        guide.aim(at(1.6), None, free);
        same_pose(guide.shown, busy);
        guide.aim(at(2.7), None, free);
        same_pose(guide.shown, free);
    }

    #[test]
    fn held_plug_seats_in_place_before_it_turns() {
        let held = magnification(1.);
        assert!(held > 1. && CAP * held < LIP);
        let mut previous = held;
        for ms in 0..=INSERT + TURN {
            let joint = Joint::insert(Duration::from_millis(ms));
            let size = magnification(joint.lift);
            assert_eq!(joint.shoulder, 0.);
            assert!((1.0..=previous).contains(&size));
            assert_eq!(size == 1., ms >= INSERT);
            assert!(joint.turn == 0. || size == 1.);
            if ms <= INSERT.min(WITHDRAW) {
                let lifting = Joint::LOCKED.lift_off(Duration::from_millis(RELEASE - ms));
                assert_eq!(lifting.shoulder, 0.);
                assert!((magnification(lifting.lift) - size).abs() < 0.0001);
            }
            previous = size;
        }
    }

    #[test]
    fn extended_contact_tracks_pointer_on_either_side_of_source() {
        let source = pos(77., 51.);
        for angle in -180..=180 {
            let a = (angle as f32).to_radians();
            let pointer = source + pos(a.cos(), a.sin()) * 240.;
            let head = Head::pulled(leaves(source), pointer, 1.);
            let error = head.shoulder - pointer;
            assert!(error.x.abs().max(error.y.abs()) < px(0.001));
        }
    }

    #[test]
    fn a_short_pull_keeps_both_edges_between_the_plugs() {
        let source = leaves(Pos::default());
        for y in 0..=6 {
            let head = Head::pulled(source, pos(92., y as f32), 1.);
            let bounds = Bounds::from_corners(source.at, head.shoulder).dilate(px(2. * RADIUS));
            let path = WirePath::to_head(source, head, None, 1., 1.).raised(1.);
            for stroke in path.strokes() {
                let spine = stroke.spine();
                for coat in wires::Look::LIVE.coats(path.paint_scale) {
                    for at in stroke.edges(&spine, &coat).into_iter().flatten() {
                        assert!(bounds.contains(&at.into()), "{at:?} at y={y}");
                    }
                }
            }
        }
    }

    #[test]
    fn returning_plug_docks_at_the_center_even_when_another_branch_remains() {
        let clear_at = Instant::now();
        let dock_at = clear_at + motion::span(REEL);
        for other in [None, Some(Port::OUTLET)] {
            let mut cables = Cables::default();
            cables.returning.push(Release {
                input: false,
                from: Endpoint {
                    node: "color".into(),
                    port: "color".into(),
                },
                head: Head::straight(pos(300., 100.), 0.),
                lane: None,
                unplug: None,
                retired_outlet: None,
                was_held: false,
                clear_at,
            });
            let mut previous = DRAWN;
            for ms in 0..=200 {
                let now = dock_at + Duration::from_millis(ms);
                let shoulder = cables.returning[0].dock(now).unwrap();
                let port = Port::extending(Joint::LOCKED, shoulder, 0., other.as_ref());
                if other.is_some() {
                    assert!(port.span().1 >= BODY, "the live cable must stay attached");
                }
                let (moving, _) = cables.advance(now);
                if !moving {
                    assert!(previous * 4. < 0.5);
                    assert_eq!(shoulder, 0.);
                    assert_eq!(port.span(), other.unwrap_or(Port::Open).span());
                    assert_eq!(ms, DRAW);
                    break;
                }
                let max_speed = 1.5 * DRAWN / DRAW as f32;
                assert!((0.0..=max_speed).contains(&(previous - shoulder)));
                previous = shoulder;
            }
            assert!(cables.returning.is_empty());
        }
    }
}
