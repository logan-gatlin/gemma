use super::{view::Pen, *};
use lyon_geom::{LineSegment, Vector};
use std::{cell::RefCell, rc::Rc};

#[derive(Clone)]
pub(super) struct PortLayout {
    pub width: f32,
    pub inputs: Vec<Option<f32>>,
    pub outputs: Vec<Option<f32>>,
    feet: [Vec<f32>; 2],
}

const FOOT_EDGE: f32 = BODY_MARGIN - layout::GAP;

impl PortLayout {
    pub fn new(width: f32, feet: [Vec<f32>; 2]) -> Self {
        Self {
            width,
            inputs: vec![None; feet[0].len()],
            outputs: vec![None; feet[1].len()],
            feet,
        }
    }

    pub fn foot(&self, input: bool, index: usize) -> f32 {
        self.feet[usize::from(!input)][index]
    }

    fn row(&self, input: bool, index: usize) -> f32 {
        PORT_RADIUS + self.foot(input, index)
    }

    pub fn fill(&mut self, input: bool, ports: &[usize], mut top: f32) -> f32 {
        for &index in ports {
            let side = if input {
                &mut self.inputs
            } else {
                &mut self.outputs
            };
            side[index] = Some(top + PORT_RADIUS);
            top += self.row(input, index);
        }
        top
    }

    fn stack(&self, input: bool, shown: &[usize]) -> Vec<f32> {
        let mut at = 0.;
        let mut stack = vec![];
        for &index in shown {
            stack.push(at);
            at += self.row(input, index);
        }
        let middle = stack.last().map_or(0., |last| last * 0.5);
        stack.iter().map(|y| y - middle).collect()
    }

    pub fn finish(&mut self, mut height: f32) -> f32 {
        let first = HEADER + PORT_RADIUS;
        let placed = self.inputs.iter().any(Option::is_some);
        for input in [placed, !placed] {
            let side = if input { &self.inputs } else { &self.outputs };
            let feet = &self.feet[usize::from(!input)];
            let mut taken: Vec<(f32, f32)> = vec![];
            let mut slots = vec![Some(BODY_TOP); side.len()];
            let mut left = vec![];
            for index in 0..side.len() {
                let (y, foot) = (side[index], feet[index]);
                let fits = y.filter(|y| {
                    taken.iter().all(|&(other, below)| {
                        let apart = if other < *y { below } else { foot };
                        (y - other).abs() >= apart + PORT_RADIUS - 0.01
                    })
                });
                slots[index] = fits;
                match fits {
                    Some(y) => taken.push((y, foot)),
                    None => left.push(index),
                }
            }
            taken.sort_by(|a, b| a.0.total_cmp(&b.0));
            let stack = self.stack(input, &left);
            let top = stack.first().map_or(0., |top| first - top);
            let middle = (height * 0.5).max(top);
            for (index, offset) in left.into_iter().zip(stack) {
                let foot = feet[index];
                let wish = side[index].unwrap_or(middle + offset);
                let starts = taken.iter().map(|(y, below)| y + below + PORT_RADIUS);
                let ends = taken.iter().map(|(y, _)| y - PORT_RADIUS - foot);
                let (j, y) = std::iter::once(first)
                    .chain(starts)
                    .zip(ends.chain([f32::MAX]))
                    .enumerate()
                    .filter(|(_, (low, high))| low <= high)
                    .map(|(j, (low, high))| (j, wish.clamp(low, high)))
                    .min_by(|(_, a), (_, b)| (a - wish).abs().total_cmp(&(b - wish).abs()))
                    .expect("room below the last port");
                slots[index] = Some(y);
                taken.insert(j, (y, foot));
            }
            if let Some((y, foot)) = taken.last() {
                height = height.max(y + foot + FOOT_EDGE);
            }
            *if input {
                &mut self.inputs
            } else {
                &mut self.outputs
            } = slots;
        }
        height
    }

    pub fn offset(&self, input: bool, index: usize) -> Pos {
        let side = if input { &self.inputs } else { &self.outputs };
        pos(
            if input {
                PORT_INSET
            } else {
                self.width - PORT_INSET
            },
            side[index].expect("finished port layout"),
        )
    }
}

const NEAR: f32 = 15.;
const FAR: f32 = 30.;
const WIDE: f32 = 50.;
const ROUNDING: f32 = 36.;
const ROUNDEST: f32 = 100.;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Lane {
    y: Pixels,
    share: f32,
}

impl Lane {
    const LOFT: f32 = 28.;
    const CLOSE: f32 = 10.;
    const TURN: f32 = 160.;

    fn between(source: Pos, target: Pos, a: Bounds<Pixels>, b: Bounds<Pixels>) -> Option<Self> {
        let back = f32::from(source.x - target.x) + cable::BEZEL_EDGE + cable::TAIL;
        let share = cable::ease((back - Self::CLOSE) / Self::TURN);
        let (top, bottom) = (a.top().max(b.top()), a.bottom().min(b.bottom()));
        let beside = (bottom - top) / (a.size.height.min(b.size.height) * 0.5);
        let (middle, above) = ((top + bottom) * 0.5, a.top().min(b.top()) - px(Self::LOFT));
        (share > 0.).then(|| Self {
            y: middle + (above - middle) * cable::ease(beside),
            share,
        })
    }

    fn scaled(self, scale: f32) -> Self {
        Self {
            y: self.y * scale,
            ..self
        }
    }

    fn shared(self, share: f32) -> Option<Self> {
        let share = self.share * share;
        (share > 0.).then_some(Self { share, ..self })
    }
}

fn rounded(
    corners: &[lyon_geom::Point<f32>],
    reach: [f32; 2],
    scale: f32,
) -> Vec<lyon_geom::Point<f32>> {
    let mut length = 0.;
    let mut legs = vec![];
    for ends in corners.windows(2) {
        let leg = LineSegment {
            from: ends[0],
            to: ends[1],
        };
        let long = leg.length();
        if long > 0. {
            legs.push((length, long, leg));
            length += long;
        }
    }
    let [first, last] = reach.map(|reach| reach.min(length * 0.25));
    let most = first.max(last);
    let half = |along: f32| {
        let reach = first + (last - first) * cable::ease(along / length);
        let edge = along.min(length - along).min(2. * reach);
        edge - edge * edge / (4. * reach)
    };
    let at = |along: f32| {
        let half = half(along);
        let mut sum = Vector::zero();
        for (start, long, leg) in &legs {
            let (from, to) = (along - half - start, along + half - start);
            let (from, to) = (from.max(0.), to.min(*long));
            if from < to {
                sum += leg.sample((from + to) * 0.5 / long).to_vector() * (to - from);
            }
        }
        (sum / (2. * half)).to_point()
    };
    let step = (3.5 * scale).min(5. * scale.sqrt());
    let (mut points, mut along) = (vec![corners[0]], 0.);
    for (corner, ..) in &legs[1..] {
        if corner - most > along {
            along = corner - most;
            points.push(at(along));
        }
        while along < corner + most && along + 1.5 * step < length {
            along += step * (half(along) / (ROUNDING * scale)).max(1.).sqrt();
            points.push(at(along));
        }
    }
    points.extend(corners.last());
    points.dedup();
    points
}

#[derive(Clone, Copy)]
struct Rib(Vector<f32>, Vector<f32>);

impl Rib {
    fn out(self, by: f32) -> Vector<f32> {
        self.0 + self.1 * by
    }
}

#[derive(Clone, PartialEq)]
pub(super) struct WirePath {
    points: Vec<lyon_geom::Point<f32>>,
    pub outlet: f32,
    pub plug: f32,
    scale: f32,
    pub paint_scale: f32,
}

impl WirePath {
    pub fn new(from: Pos, to: Pos, lane: Option<Lane>, scale: f32) -> Self {
        Self::routed(from, to, lane, scale, 0., 0.)
    }

    fn routed(from: Pos, to: Pos, lane: Option<Lane>, scale: f32, outlet: f32, plug: f32) -> Self {
        let level = from.y == to.y && outlet == 0. && plug == 0.;
        let points = if level && lane.is_none() {
            vec![from.into(), to.into()]
        } else {
            let (dx, dy) = (f32::from(to.x - from.x), f32::from(to.y - from.y));
            let near = (0.15 * dx.abs().max(dy.abs())).min(NEAR * scale);
            let Lane { y, share } = lane.unwrap_or_default();
            let turn = |end: Pos, away: Pos| {
                let high = f32::from(y - end.y);
                let room = (high.abs() / (2. * WIDE * scale)).min(1.);
                let reach = (0.5 * high.abs() * share).clamp(ROUNDING * scale, ROUNDEST * scale);
                let knee = end + away * (near + (FAR * scale * room - near) * share);
                let out = |x: f32, down: f32| {
                    let bulge = pos(f32::from(away.x).signum() * x * room, high * down);
                    knee + (end + bulge - knee) * share
                };
                let (side, lane) = (out(WIDE * scale, 0.5), out(0.25 * reach, 1.));
                let bend = [(end + knee) * 0.5, knee + (side - knee) * 0.3];
                ([bend[0], bend[1], side, lane], reach)
            };
            let ([a, b, c, d], first) = turn(from, cable::axis(outlet));
            let ([i, h, g, f], last) = turn(to, cable::axis(plug) * -1.);
            let corners = [from, a, b, c, d, f, g, h, i, to].map(lyon_geom::Point::from);
            rounded(&corners, [first, last], scale)
        };
        Self {
            points,
            scale,
            paint_scale: scale,
            outlet,
            plug,
        }
    }

    fn to_head(source: Pos, head: cable::Head, lane: Option<Lane>, scale: f32) -> Self {
        let lane = lane.and_then(|lane| lane.shared(head.alignment));
        let angle = cable::tilt((head.shoulder - source) / scale);
        let (outlet, approach) = lane.map_or((angle, angle), |Lane { y, share }| {
            let toward = |dy| angle + (cable::tilt(point(px(0.), dy / scale)) - angle) * share;
            (toward(y - source.y), toward(head.shoulder.y - y))
        });
        let plug = head.angle + approach * head.alignment;
        let along = cable::axis(outlet);
        let root = source + along * (cable::BEZEL_EDGE * scale);
        let tail = head.shoulder - cable::axis(plug) * (cable::TAIL * scale);
        let sweep = plug - outlet;
        if head.guided || sweep.abs() < 0.001 || lane.is_some() {
            return Self::routed(root, tail, lane, scale, outlet, plug);
        }
        let delta = tail - root;
        let (sin, cos) = plug.sin_cos();
        let radius = (f32::from(delta.x) * sin - f32::from(delta.y) * cos) / (1. - sweep.cos());
        let steps = (sweep.abs() * 14.).ceil().max(2.) as usize;
        let mut points = Vec::with_capacity(steps + 2);
        let across = point(-along.y, along.x);
        for i in 0..=steps {
            let t = sweep * i as f32 / steps as f32;
            points.push((root + (along * t.sin() + across * (1. - t.cos())) * radius).into());
        }
        points.push(tail.into());
        points.dedup();
        Self {
            points,
            scale,
            paint_scale: scale,
            outlet,
            plug,
        }
    }

    fn from_input(
        source: Pos,
        mut head: cable::Head,
        lane: Option<Lane>,
        scale: f32,
        remaining: f32,
    ) -> Self {
        head.shoulder *= -1.;
        let mut path = Self::to_head(source * -1., head, lane.map(|lane| lane.scaled(-1.)), scale);
        path.reel(remaining);
        path.points.reverse();
        for p in &mut path.points {
            *p = lyon_geom::point(-p.x, -p.y);
        }
        std::mem::swap(&mut path.outlet, &mut path.plug);
        path
    }

    pub fn output_head(&self) -> cable::Head {
        let tail = Pos::from(self.points[0]);
        cable::Head {
            shoulder: tail - cable::axis(self.outlet) * (cable::BEZEL_EDGE * self.scale),
            angle: self.outlet + std::f32::consts::PI,
            guided: false,
            alignment: 0.,
        }
    }

    pub fn head(&self) -> cable::Head {
        let tail = Pos::from(*self.points.last().unwrap());
        cable::Head {
            shoulder: tail + cable::axis(self.plug) * (cable::TAIL * self.scale),
            angle: self.plug,
            guided: false,
            alignment: 0.,
        }
    }

    pub fn reel(&mut self, remaining: f32) {
        if remaining >= 1. || self.points.len() < 2 {
            return;
        }
        let travel = self.length() - cable::DRAWN_LENGTH;
        let bend = cable::ease(remaining * (travel / cable::TAIL).max(1.));
        let mut distance = (cable::DRAWN_LENGTH + travel * remaining) * self.scale;
        let mut start = self.points[0];
        let source = Pos::from(start) - cable::axis(self.outlet) * (cable::BEZEL_EDGE * self.scale);
        self.outlet *= bend;
        self.points[0] =
            (source + cable::axis(self.outlet) * (cable::BEZEL_EDGE * self.scale)).into();
        let mut previous = lyon_geom::vector(1., 0.);
        let mut angle = 0.;
        for i in 1..self.points.len() {
            let delta = self.points[i] - start;
            start = self.points[i];
            let len = delta.length();
            angle += previous.cross(delta).atan2(previous.dot(delta)) * bend;
            previous = delta;
            let axis = pos(angle.cos(), angle.sin());
            let done = distance <= len || i == self.points.len() - 1;
            let end = Pos::from(self.points[i - 1]) + axis * if done { distance } else { len };
            self.points[i] = end.into();
            if done {
                self.points.truncate(i + 1);
                self.plug = angle;
                return;
            }
            distance -= len;
        }
    }

    pub fn raised(mut self, lift: f32) -> Self {
        self.paint_scale = self.scale * cable::magnification(lift);
        self
    }

    pub fn paint(&self, look: Look, origin: Pos, pen: &mut Pen) {
        const RUBBER: [u32; 5] = [0x1b222c, 0x343c47, 0x566270, 0x707d8b, 0x94a1ae];
        const MISFIT: [u32; 5] = [0x2c1312, 0x5c211c, 0x99362b, 0xd34f3e, 0xff8f7a];
        if self.points.len() < 2 {
            return;
        }
        let spine = self.spine();
        let mut coat = |offset: f32, width: f32, color: u32, opacity: f32| {
            let mut ink = gpui::rgb(color);
            ink.a = opacity;
            let marked = look.selected || look.hovered || look.misfit;
            if !look.live && !marked {
                let gray = (ink.r + ink.g + ink.b) * 0.28;
                ink.r = gray;
                ink.g = gray;
                ink.b = gray;
            }
            let mut edges = [0.5, -0.5].map(|side| {
                let out = (offset + width * side) * self.paint_scale;
                let edge = spine.iter().map(|rib| rib.out(out).to_point());
                edge.map(|at| origin + Pos::from(at)).collect::<Vec<_>>()
            });
            edges[1].reverse();
            pen.ribbon(edges, ink);
        };
        let rubber = if look.misfit { MISFIT } else { RUBBER };
        let r = cable::RADIUS;
        coat(1.7, 2. * r + 0.6, 0x000000, 0.32);
        if look.selected || look.hovered {
            let color = if look.selected { 0xffca69 } else { 0xa6d7fa };
            coat(
                0.,
                2. * r + 2.5 / self.paint_scale.sqrt(),
                color,
                if look.selected { 1. } else { 0.67 },
            );
        }
        let strands: &[f32] = if look.strands { &[1., 0., -1.] } else { &[0.] };
        let thin = if look.strands { cable::STRAND } else { r };
        for place in strands {
            let at = place * 2. * (r - thin);
            coat(at, 2. * thin, rubber[0], 1.);
            coat(at - thin * 0.12, thin * 1.72, rubber[1], 1.);
            coat(at - thin * 0.25, thin * 1.36, rubber[2], 1.);
            coat(at - thin * 0.42, thin * 0.9, rubber[3], 1.);
            coat(at - thin * 0.53, thin * 0.42, rubber[4], 1.);
        }
    }

    fn spine(&self) -> Vec<Rib> {
        const ERROR: f32 = 0.01;
        let last = self.points.len() - 1;
        let at = |i: usize| self.points[i].to_vector();
        let rib = |i: usize| {
            let (before, after) = (at(i) - at(i.max(1) - 1), at((i + 1).min(last)) - at(i));
            let along = before * after.square_length() + after * before.square_length();
            let along = along.try_normalize().or((before + after).try_normalize());
            let along = along.unwrap_or(before.normalize());
            Rib(at(i), lyon_geom::vector(-along.y, along.x))
        };
        let line: Vec<_> = (0..=last).map(rib).collect();
        let bend = |from: usize, to: usize| {
            let (a, b) = (line[from], line[to]);
            let (chord, sides) = (b.0 - a.0, a.1 + b.1);
            let reach = chord.dot(b.1) / b.1.cross(a.1);
            let straight = Rib((a.0 + b.0) * 0.5, sides * 0.5);
            let curved = Rib(
                a.0 + lyon_geom::vector(a.1.y, -a.1.x) * reach,
                sides / (1. + a.1.dot(b.1)),
            );
            [straight, curved].into_iter().find(|control| {
                let between = (1..4).map(|i| line[from + (to - from) * i / 4]);
                [-1., 1.].into_iter().all(|side| {
                    let out = cable::RADIUS * self.paint_scale * side;
                    let control = control.out(out);
                    let (a, b) = (a.out(out) - control, b.out(out) - control);
                    let (area, chord) = (a.cross(b), b - a);
                    between.clone().all(|p| {
                        let p = p.out(out) - control;
                        let (s, t) = (p.cross(b) / area, a.cross(p) / area);
                        let rest = 1. - s - t;
                        let slope = b * (rest + 2. * t) - a * (rest + 2. * s);
                        (p - a).cross(chord).abs().max(area.abs()) <= ERROR * chord.length()
                            || (rest * rest - 4. * s * t).abs() * area.abs()
                                <= ERROR * 2. * slope.length()
                    })
                })
            })
        };
        let long = |i: &usize| {
            let far = |i: usize| (at(i + 1) - at(i)).length();
            (*i == 0 || far(*i) > 2. * far(i - 1)) && (i + 1 == last || far(*i) > 2. * far(i + 1))
        };
        let mut spine = vec![line[0]];
        let mut from = 0;
        while from < last {
            let (mut to, mut step, mut control) = (from, 1, None);
            let end = (from..last).find(long).unwrap_or(last).max(from + 1);
            while step > 0 {
                let further = (to + step <= end).then(|| bend(from, to + step));
                if let Some(further) = further.flatten() {
                    control = Some(further);
                    to += step;
                    step *= 2;
                } else {
                    step /= 2;
                }
            }
            let to = to.max(from + 1);
            spine.push(control.unwrap_or(line[to]));
            spine.push(line[to]);
            from = to;
        }
        spine
    }

    fn segments(&self, mut visit: impl FnMut(&LineSegment<f32>)) {
        for pair in self.points.windows(2) {
            visit(&LineSegment {
                from: pair[0],
                to: pair[1],
            });
        }
    }

    pub fn length(&self) -> f32 {
        let mut length = 0.;
        self.segments(|line| length += line.length());
        length / self.scale
    }

    fn trail(&self, covers: &[Rc<Self>]) -> Trail {
        let own = self.bounds();
        let mut hidden = vec![];
        let mut over = vec![];
        for cover in covers {
            let (radius, area) = (cover.shade(), cover.area());
            over.clear();
            cover.segments(|line| {
                let area = line.bounding_box().inflate(radius, radius);
                if area.intersects(&own) {
                    over.push((*line, area));
                }
            });
            let mut start = 0.;
            self.segments(|line| {
                let (length, extent) = (line.length(), line.bounding_box());
                if area.intersects(&extent) {
                    let near = over.iter().filter(|(_, area)| area.intersects(&extent));
                    let parts = near.filter_map(|(over, _)| covered(line, over, radius));
                    hidden.extend(parts.map(|(from, to)| (start + from, start + to)));
                }
                start += length;
            });
        }
        hidden.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut points, mut length) = (vec![], 0.);
        for (n, at) in self.points.iter().enumerate() {
            length += (*at - self.points[n.max(1) - 1]).length();
            points.push((length / self.scale, Pos::from(*at)));
        }
        let mut shown = vec![];
        let mut clear = 0.;
        for (from, to) in hidden.into_iter().chain([(length, length)]) {
            if from > clear {
                shown.push((clear / self.scale, from / self.scale));
            }
            clear = to.max(clear);
        }
        Trail {
            points,
            shown,
            scale: self.scale,
            width: self.light_width(),
        }
    }

    fn area(&self) -> lyon_geom::Box2D<f32> {
        self.bounds().inflate(self.shade(), self.shade())
    }

    fn shade(&self) -> f32 {
        (cable::RADIUS + 0.3) * self.paint_scale
    }

    fn light_width(&self) -> f32 {
        (3.3 * self.scale).max(1.5)
    }

    fn bounds(&self) -> lyon_geom::Box2D<f32> {
        lyon_geom::Box2D::from_points(self.points.iter().copied())
    }

    pub fn visible_in(&self, viewport: Bounds<Pixels>) -> bool {
        let bounds = self.bounds();
        Bounds::from_corners(bounds.min.into(), bounds.max.into())
            .dilate(px(7. * self.scale + 3.))
            .intersects(&viewport)
    }

    pub fn crosses(&self, area: Bounds<Pixels>) -> bool {
        let thick = px(cable::RADIUS * self.scale);
        let area = area.dilate(thick);
        let mut crosses = false;
        self.segments(|line| {
            let steps = (line.length() / f32::from(area.size.height)).ceil().max(1.);
            let hits = |i| area.contains(&line.sample(i as f32 / steps).into());
            crosses = crosses || (0..=steps as u32).any(hits);
        });
        crosses
    }

    fn hit_distance(&self, pointer: Pos, radius: f32) -> Option<f32> {
        let bounds = self.bounds();
        if !bounds.inflate(radius, radius).contains(pointer.into()) {
            return None;
        }
        let mut min = f32::INFINITY;
        let mut measure = |line: &LineSegment<f32>| {
            min = min.min(line.distance_to_point(pointer.into()));
        };
        self.segments(&mut measure);
        (min <= radius).then_some(min)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Look {
    pub live: bool,
    pub misfit: bool,
    pub selected: bool,
    pub hovered: bool,
    pub strands: bool,
}

impl Look {
    pub const LIVE: Self = Self {
        live: true,
        misfit: false,
        selected: false,
        hovered: false,
        strands: false,
    };
}

fn covered(line: &LineSegment<f32>, over: &LineSegment<f32>, radius: f32) -> Option<(f32, f32)> {
    let within = |start: f32, slope: f32, low: f32, high: f32| {
        if slope == 0. {
            return (low <= start && start <= high).then_some((f32::MIN, f32::MAX));
        }
        let (a, b) = ((low - start) / slope, (high - start) / slope);
        Some((a.min(b), a.max(b)))
    };
    let length = line.length();
    let (along, axis) = (line.to_vector() / length, over.to_vector() / over.length());
    let away = line.from - over.from;
    let beside = within(away.dot(axis), along.dot(axis), 0., over.length())
        .zip(within(away.cross(axis), along.cross(axis), -radius, radius))
        .map(|(a, b)| (a.0.max(b.0), a.1.min(b.1)))
        .filter(|(from, to)| from <= to);
    let around = |end: lyon_geom::Point<f32>| {
        let away = line.from - end;
        let middle = -away.dot(along);
        let reach = radius * radius - away.cross(along).powi(2);
        (reach >= 0.).then(|| (middle - reach.sqrt(), middle + reach.sqrt()))
    };
    let parts = [beside, around(over.from), around(over.to)];
    let (from, to) = parts
        .into_iter()
        .flatten()
        .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))?;
    let (from, to) = (from.max(0.), to.min(length));
    (from <= to).then_some((from, to))
}

pub(super) struct Trail {
    points: Vec<(f32, Pos)>,
    shown: Vec<(f32, f32)>,
    scale: f32,
    width: f32,
}

impl Trail {
    const NONE: Self = Self {
        points: vec![],
        shown: vec![],
        scale: 1.,
        width: 0.,
    };

    fn at(&self, distance: f32) -> Pos {
        let next = self.points.partition_point(|point| point.0 <= distance);
        let next = next.clamp(1, self.points.len() - 1);
        let ((start, from), (end, to)) = (self.points[next - 1], self.points[next]);
        from + (to - from) * ((distance - start) / (end - start))
    }
}

type Piece = (
    Bounds<gpui::DevicePixels>,
    gpui::TransformationMatrix,
    gpui::Hsla,
);

#[derive(Clone, Copy, PartialEq)]
struct Route {
    from: Pos,
    shoulder: Pos,
    lane: Option<Lane>,
    lift: f32,
    scale: f32,
}

#[derive(Default)]
pub(super) struct Routes(RefCell<HashMap<Endpoint, (Route, Rc<WirePath>)>>);

impl Routes {
    fn path(&self, to: &Endpoint, route: Route, make: impl FnOnce() -> WirePath) -> Rc<WirePath> {
        let mut known = self.0.borrow_mut();
        match known.get(to) {
            Some((old, path)) if *old == route => path.clone(),
            _ => {
                let path = Rc::new(make());
                known.insert(to.clone(), (route, path.clone()));
                path
            }
        }
    }

    pub fn forget(&self, wires: usize) {
        let mut known = self.0.borrow_mut();
        if known.len() > 2 * wires {
            known.clear();
        }
    }
}

#[derive(Default)]
pub(super) struct Lights {
    routes: Vec<(Rc<WirePath>, bool)>,
    trails: Vec<(Vec<Rc<WirePath>>, Rc<Trail>)>,
}

impl Lights {
    pub fn update<'a>(
        &mut self,
        routes: impl ExactSizeIterator<Item = (&'a Rc<WirePath>, bool)> + Clone,
    ) {
        let known = self.routes.len() == routes.len();
        let mut pairs = self.routes.iter().zip(routes.clone());
        if known && pairs.all(|((path, lit), new)| Rc::ptr_eq(path, new.0) && *lit == new.1) {
            return;
        }
        let old = std::mem::take(&mut self.routes).into_iter();
        let old = old.zip(std::mem::take(&mut self.trails));
        let mut old: HashMap<_, _> = old
            .filter(|((_, lit), _)| *lit)
            .map(|((path, _), trail)| (Rc::as_ptr(&path), (path, trail)))
            .collect();
        let covers = routes.clone().map(|(path, _)| (path, path.area()));
        let covers: Vec<_> = covers.collect();
        for (above, (path, lit)) in (1..).zip(routes) {
            let mut over = vec![];
            if lit {
                let own = path.bounds();
                let near = covers[above..].iter();
                let near = near.filter(|(_, area)| area.intersects(&own));
                over.extend(near.map(|(cover, _)| Rc::clone(cover)));
            }
            let kept = old.remove(&Rc::as_ptr(path)).filter(|(_, (before, _))| {
                before.len() == over.len()
                    && before.iter().zip(&over).all(|(a, b)| Rc::ptr_eq(a, b))
            });
            let trail = kept.map_or_else(
                || Rc::new(if lit { path.trail(&over) } else { Trail::NONE }),
                |(_, (_, trail))| trail,
            );
            self.trails.push((over, trail));
            self.routes.push((path.clone(), lit));
        }
    }

    pub fn along(&self, wire: usize) -> Rc<Trail> {
        self.trails[wire].1.clone()
    }
}

#[derive(Clone, Copy)]
pub(super) struct Flow {
    phase: f32,
}

impl Flow {
    const PERIOD: f32 = 252.;
    const SPEED: f64 = 72.;

    pub fn new(source: &Endpoint, seconds: f64) -> Self {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut hash = DefaultHasher::new();
        source.hash(&mut hash);
        let offset = hash.finish() % Self::PERIOD as u64;
        let phase = (seconds * Self::SPEED + offset as f64).rem_euclid(Self::PERIOD as f64);
        Self {
            phase: phase as f32,
        }
    }

    const TAIL: f32 = 98.;
    const NOSE: f32 = 34.;
    const INK: f32 = 0.55;
    const MASK: [i32; 2] = [256, 16];

    pub fn paint(lights: &[(Self, Rc<Trail>)], origin: Pos, window: &mut Window) {
        let [length, width] = Self::MASK.map(gpui::DevicePixels);
        let density = window.scale_factor();
        let mut pieces = vec![];
        for (flow, trail) in lights {
            flow.pieces(trail, origin, density, &mut pieces);
        }
        let painted = window.paint_mask("light".into(), size(length, width), Self::mask, pieces);
        debug_assert!(painted.is_ok());
    }

    fn pieces(self, trail: &Trail, origin: Pos, density: f32, pieces: &mut Vec<Piece>) {
        let Some((_, end)) = trail.shown.last().filter(|_| trail.points.len() > 1) else {
            return;
        };
        let [length, width] = Self::MASK.map(|side| side as f32);
        let reach = (7. / trail.scale.sqrt()).min(Self::NOSE / 3.);
        let grain = 2. * reach / length;
        let (along, across) = (grain * trail.scale * density, trail.width * density / width);
        let steps = -(Self::TAIL / reach) as i32..=(Self::NOSE / reach) as i32;
        let lights = steps.map(|n| {
            let place = n as f32 * reach;
            let mut tint: gpui::Hsla = gpui::rgb(0xc4dcf9).into();
            tint.a = Self::shape(place) * Self::INK;
            (place, tint)
        });
        let lights: Vec<_> = lights.collect();
        for turn in -1.. {
            let middle = self.phase + turn as f32 * Self::PERIOD;
            if middle - Self::TAIL > *end {
                break;
            }
            for (place, tint) in &lights {
                let place = middle + place;
                let (from, to) = (place - reach, place + reach);
                let shown = trail.shown.iter().skip_while(|part| part.1 <= from);
                let mut shown = shown.take_while(|part| part.0 < to).peekable();
                if shown.peek().is_none() {
                    continue;
                }
                let [before, at, after] = [-0.5, 0., 0.5].map(|by| trail.at(place + by * reach));
                let at = (origin + (before + after + at * 2.) * 0.25) * density;
                let way = after - before;
                let way = way / way.magnitude() as f32;
                let [x, y] = [way.x, way.y].map(f32::from);
                let pose = gpui::TransformationMatrix {
                    rotation_scale: [[x * along, -y * across], [y * along, x * across]],
                    translation: [
                        f32::from(at.x) - x * along * length * 0.5 + y * across * width * 0.5,
                        f32::from(at.y) - y * along * length * 0.5 - x * across * width * 0.5,
                    ],
                };
                for (start, end) in shown {
                    let [start, end] = [start, end]
                        .map(|at| ((at - from) / grain).round().clamp(1., length - 1.) as i32);
                    if start < end {
                        let part = Bounds::from_corners(
                            point(start, 1).map(gpui::DevicePixels),
                            point(end, Self::MASK[1] - 1).map(gpui::DevicePixels),
                        );
                        pieces.push((part, pose, *tint));
                    }
                }
            }
        }
    }

    fn mask() -> Vec<u8> {
        let [length, width] = Self::MASK;
        let texel = |n: i32, side: i32| (n as f32 + 0.5) / side as f32 * 2. - 1.;
        let tube = |out: f32| (1. - out * out).max(0.).sqrt();
        let soft = |out: f32| {
            let near = (-8..=8).map(|n| tube(out * 1.35 + n as f32 * 0.35 / 8.));
            near.sum::<f32>() / 17.
        };
        let row = |across: f32| {
            (0..length).map(move |x| {
                let along = (texel(x, length) * std::f32::consts::FRAC_PI_2).cos();
                let light = 1. - (1. - Self::INK).powf(along * along * across);
                let gamma = if cfg!(target_os = "macos") { 1. } else { 1.45 };
                ((light / Self::INK).powf(gamma) * 255.).round() as u8
            })
        };
        (0..width)
            .flat_map(|y| row(soft(texel(y, width))))
            .collect()
    }

    fn shape(place: f32) -> f32 {
        let extent = if place < 0. { Self::TAIL } else { Self::NOSE };
        let t = (1. - place.abs() / extent).max(0.);
        t * t * (3. - 2. * t)
    }
}

impl Editor {
    pub(super) fn wire_lane(&self, from: &Endpoint, to: &Endpoint) -> Option<Lane> {
        let source = self.try_socket_point(from, false)?;
        let target = self.try_socket_point(to, true)?;
        let bounds = |id: &str| self.layouts[id].bounds + self.positions[id];
        Lane::between(source, target, bounds(&from.node), bounds(&to.node))
    }

    pub(super) fn held_lane(&self, start: &Endpoint, end: &Endpoint, input: bool) -> Option<Lane> {
        if input {
            self.wire_lane(end, start)
        } else {
            self.wire_lane(start, end)
        }
    }

    pub(super) fn input_lead(
        &self,
        source: Pos,
        head: cable::Head,
        lane: Option<Lane>,
        remaining: f32,
    ) -> WirePath {
        let (view, scale) = (self.camera.home(), self.camera.scale());
        let lane = lane.map(|lane| lane.scaled(scale));
        let (source, head) = (view.project(source), head.project(view));
        WirePath::from_input(source, head, lane, scale, remaining)
    }

    pub(super) fn lead(&self, source: Pos, head: cable::Head, lane: Option<Lane>) -> WirePath {
        let (view, scale) = (self.camera.home(), self.camera.scale());
        let lane = lane.map(|lane| lane.scaled(scale));
        WirePath::to_head(view.project(source), head.project(view), lane, scale)
    }

    pub(super) fn wire_path(&self, wire: &Connection) -> Rc<WirePath> {
        let joint = self.cables.joint(&wire.to);
        let route = Route {
            from: self.outlet_point(&wire.from).expect("connected output"),
            shoulder: self.socket_point(&wire.to, true) + pos(joint.shoulder, 0.),
            lane: self.wire_lane(&wire.from, &wire.to),
            lift: joint.lift,
            scale: self.camera.scale(),
        };
        self.canvas.routes().path(&wire.to, route, || {
            let head = cable::Head::straight(route.shoulder);
            self.lead(route.from, head, route.lane).raised(route.lift)
        })
    }

    pub(super) fn wire_at(&self, pointer: Pos) -> Option<&gemma::Connection> {
        let radius = 4. + cable::RADIUS * self.camera.scale();
        let at = self.camera.unproject(pointer);
        let pointer = pointer - self.camera.pan;
        let connections = &self.worker.snapshot.graph.connections;
        self.plan()
            .cables
            .iter()
            .rev()
            .filter(|cable| cable.reach.dilate(Plan::MARGIN).contains(&at))
            .map(|cable| &connections[cable.wire])
            .filter(|wire| !self.lifted(wire))
            .filter_map(|wire| {
                self.wire_path(wire)
                    .hit_distance(pointer, radius)
                    .map(|d| (d, wire))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, wire)| wire)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lane(y: f32) -> Option<Lane> {
        Some(Lane {
            y: px(y),
            share: 1.,
        })
    }

    fn check_tangents(path: &WirePath, source: Pos, shoulder: Pos) {
        let points = &path.points;
        let n = points.len();
        let guards = [
            (
                points[0] - lyon_geom::Point::from(source),
                points[1] - points[0],
                path.outlet,
            ),
            (
                lyon_geom::Point::from(shoulder) - points[n - 1],
                points[n - 1] - points[n - 2],
                path.plug,
            ),
        ];
        for (guard, jacket, angle) in guards {
            assert!((guard.length() / path.scale - cable::TAIL).abs() < 0.001);
            let direction = lyon_geom::vector(angle.cos(), angle.sin());
            assert!(guard.normalize().dot(direction) > 0.99999);
            assert!(
                jacket.normalize().dot(direction) > 0.995,
                "{guard:?} {jacket:?}"
            );
        }
    }

    #[test]
    fn seated_guards_follow_both_slopes_and_the_local_return_bends() {
        let source = pos(0., 0.);
        for (x, y, lane, out_sign, in_sign) in [
            (280., 0., None, 0., 0.),
            (280., 68., None, 1., 1.),
            (280., -68., None, -1., -1.),
            (80., 325., None, 1., 1.),
            (-210., 0., lane(-90.), -1., 1.),
            (-210., 215., lane(95.), 1., 1.),
        ] {
            let head = cable::Head::straight(pos(x, y));
            let path = WirePath::to_head(source, head, lane, 1.);
            check_tangents(&path, source, head.shoulder);
            let lane = point(px(0.), lane.map_or(px(0.), |lane| lane.y));
            let ends = Bounds::from_corners(
                source.min(&head.shoulder).min(&lane),
                source.max(&head.shoulder).max(&lane),
            );
            let around = ends.dilate(Plan::MARGIN * 0.5);
            assert!(path.points.iter().all(|at| around.contains(&(*at).into())));
            for (angle, sign) in [(path.outlet, out_sign), (path.plug, in_sign)] {
                if sign == 0. {
                    assert_eq!(angle, 0.);
                } else {
                    assert!(angle * sign > 0.1);
                }
            }
        }
    }

    #[test]
    fn a_short_way_back_goes_round_without_a_kink() {
        for x in [-60., 0., 20., 40.] {
            let head = cable::Head::straight(pos(x, 0.));
            let path = WirePath::to_head(pos(0., 0.), head, lane(-90.), 1.);
            for ends in path.points.windows(3) {
                let (before, after) = (ends[1] - ends[0], ends[2] - ends[1]);
                assert!(before.dot(after) > 0., "{x}: {ends:?}");
            }
        }
    }

    fn strung(card: Pos) -> WirePath {
        let (from, to) = (pos(264.5, 90.), card + pos(35.5, 70.));
        let a = Bounds::new(pos(0., 0.), size(px(300.), px(260.)));
        let b = Bounds::new(card, size(px(300.), px(220.)));
        WirePath::to_head(
            from,
            cable::Head::straight(to),
            Lane::between(from, to, a, b),
            1.,
        )
    }

    #[test]
    fn a_cable_between_cards_that_touch_stays_between_its_ports() {
        for x in 296..=330 {
            for y in [-120., -30., 20., 130.] {
                let (path, port) = (strung(pos(x as f32, y)).bounds(), y + 70.);
                assert!(path.min.y >= port.min(90.) - 20., "{x} {y}: {path:?}");
                assert!(path.max.y <= port.max(90.) + 20., "{x} {y}: {path:?}");
            }
        }
    }

    #[test]
    fn a_cable_follows_a_card_past_the_other_without_a_jump() {
        let ways = [
            (pos(420., -10.), pos(-520., -10.)),
            (pos(420., 150.), pos(-520., 150.)),
            (pos(420., 275.), pos(-520., 275.)),
            (pos(-330., 420.), pos(-330., -420.)),
            (pos(-60., 420.), pos(-60., -420.)),
            (pos(306., 420.), pos(306., -420.)),
            (pos(420., 300.), pos(-420., -260.)),
        ];
        for (start, end) in ways {
            let mut before = strung(start);
            for step in 1..=160 {
                let at = start + (end - start) * (step as f32 / 160.);
                let path = strung(at);
                let far = |a: &WirePath, b: &WirePath| {
                    let reach = |at: &lyon_geom::Point<f32>| a.hit_distance((*at).into(), 26.);
                    b.points.iter().step_by(3).any(|at| reach(at).is_none())
                };
                assert!(!far(&before, &path) && !far(&path, &before), "{at:?}");
                before = path;
            }
        }
    }

    #[test]
    fn depth_keeps_both_caps_on_their_socket_axes() {
        for scale in [0.25, 1., 4.] {
            let output = pos(40., 100.) * scale;
            let input = pos(335., 210.) * scale;
            for route in [
                WirePath::to_head(output, cable::Head::straight(input), None, scale),
                WirePath::from_input(input, cable::Head::straight(output), None, scale, 1.),
            ] {
                let mut path = route;
                for lift in [1., 0.75, 0.5, 0.25, 0.] {
                    path = path.raised(lift);
                    for (head, center) in [(path.head(), input), (path.output_head(), output)] {
                        let error = head.shoulder - center;
                        assert!(error.x.abs().max(error.y.abs()) < px(0.001));
                    }
                    assert_eq!(path.paint_scale > scale, lift > 0.);
                }
            }
        }
    }

    #[test]
    fn pulling_from_an_input_tracks_the_pointer_and_seats_on_the_same_route() {
        for scale in [0.25, 1., 4.] {
            let input = pos(335., 210.);
            for (output, lane) in [
                (pos(40., 100.), None),
                (pos(72., 374.), None),
                (pos(510., 318.), lane(90. * scale)),
            ] {
                let loose = cable::Head::pull_from(input, output, 1., true);
                let path = WirePath::from_input(
                    input * scale,
                    loose.project(Camera {
                        log_zoom: scale.log2(),
                        ..Camera::default()
                    }),
                    None,
                    scale,
                    1.,
                );
                let error = path.output_head().shoulder - output * scale;
                assert!(error.x.abs().max(error.y.abs()) < px(0.001));
                let seated = WirePath::to_head(
                    output * scale,
                    cable::Head::straight(input * scale),
                    lane,
                    scale,
                );
                for step in 0..=100 {
                    let path = WirePath::from_input(
                        input * scale,
                        cable::Head::straight(output * scale),
                        lane,
                        scale,
                        step as f32 / 100.,
                    );
                    let tip = path.output_head().shoulder;
                    check_tangents(&path, tip, input * scale);
                    if step == 100 {
                        assert!((seated.length() - path.length()).abs() < 0.01);
                        assert!((seated.outlet - path.outlet).abs() < 0.001);
                        assert!((seated.plug - path.plug).abs() < 0.001);
                    }
                    if step == 0 {
                        assert!((tip.y - input.y * scale).abs() < px(0.001));
                        assert!(tip.x < input.x * scale);
                    }
                }
            }
        }
    }

    #[test]
    fn jacket_bends_at_the_bezel_and_returns_on_axis() {
        let source = pos(70., 40.);
        let drawn = cable::Head::pulled(source, source, 0.);
        for scale in [0.25, 1., 4.] {
            let camera = Camera {
                log_zoom: f32::log2(scale),
                ..Camera::default()
            };
            for (head, lane) in [
                (cable::Head::straight(source + pos(225., 160.)), None),
                (
                    cable::Head::straight(source - pos(150., 90.)),
                    lane(-120. * scale),
                ),
                (
                    cable::Head::pulled(source, source + pos(130., -180.), 1.),
                    None,
                ),
                (
                    cable::Head::pulled(source, source - pos(180., 5.), 1.),
                    None,
                ),
            ] {
                let lead =
                    || WirePath::to_head(camera.project(source), head.project(camera), lane, scale);
                let path = lead();
                let base = camera.project(source);
                let start = Pos::from(path.points[0]);
                let shoulder = camera.project(head.shoulder);
                let toward = lane.map_or(shoulder.y, |lane| lane.y) - base.y;
                assert!(f32::from(start.y - base.y).signum() == f32::from(toward).signum());
                assert!(start.x - base.x >= px(PORT_INSET * scale - 0.001));
                check_tangents(&path, base, shoulder);
                for step in 0..=100 {
                    let remaining = step as f32 / 100.;
                    let mut path = lead();
                    path.reel(remaining);
                    let plug = path.head();
                    check_tangents(&path, base, plug.shoulder);
                    if step == 100 {
                        let error = plug.shoulder - shoulder;
                        assert!(error.x.abs().max(error.y.abs()) < px(0.001));
                    }
                    if step == 0 {
                        let error = plug.shoulder - camera.project(drawn.shoulder);
                        assert!(error.x.abs().max(error.y.abs()) < px(0.001));
                        assert_eq!(plug.angle, 0.);
                    }
                }
            }
        }
    }

    #[test]
    fn aligning_cable_stays_on_the_boot_tangent_without_looping() {
        for i in -60..=60 {
            let head = cable::Head {
                shoulder: pos(300., 120.),
                angle: (i as f32).to_radians(),
                guided: true,
                alignment: 0.,
            };
            let path = WirePath::to_head(Pos::default(), head, None, 1.);
            let end = *path.points.last().unwrap();
            assert_eq!(Pos::from(end), head.shoulder - head.axis() * cable::TAIL);
            let dir = (end - path.points[path.points.len() - 2]).normalize();
            assert!((dir.y.atan2(dir.x) - head.angle).abs() < 0.025);
            assert!(path.length() < 350.);
        }
    }

    #[test]
    fn each_side_centers_its_own_stack() {
        let mut ports = PortLayout::new(FALLBACK_WIDTH, [vec![28.; 3], vec![28.; 1]]);
        ports.finish(200.);
        assert_eq!(ports.offset(true, 0), pos(PORT_INSET, 58.));
        assert_eq!(ports.offset(true, 1), pos(PORT_INSET, 100.));
        assert_eq!(ports.offset(true, 2), pos(PORT_INSET, 142.));
        assert_eq!(
            ports.offset(false, 0),
            pos(FALLBACK_WIDTH - PORT_INSET, 100.)
        );
    }

    #[test]
    fn displaced_jacks_clear_the_lower_lip_even_in_a_dense_fold() {
        let mut ports = PortLayout::new(FALLBACK_WIDTH, [vec![28.; 4], vec![28.; 0]]);
        let height = 150.;
        ports.inputs.fill(Some(height - BODY_MARGIN));
        let height = ports.finish(height);
        let mut centers = ports.inputs.into_iter().flatten().collect::<Vec<_>>();
        centers.sort_by(f32::total_cmp);
        assert_eq!(centers.len(), 4);
        assert!(centers[0] - cable::LIP >= HEADER);
        assert!(centers[3] + cable::LIP <= height - 4.);
        assert!(
            centers
                .windows(2)
                .all(|pair| pair[1] - pair[0] >= 2. * PORT_RADIUS)
        );
    }

    #[test]
    fn both_sides_can_share_a_row_but_adjacent_hit_targets_do_not_overlap() {
        let mut ports = PortLayout::new(FALLBACK_WIDTH, [vec![28.; 3], vec![28.; 1]]);
        ports.inputs[0] = Some(85.);
        ports.inputs[1] = Some(85.);
        ports.outputs[0] = Some(85.);
        ports.finish(200.);
        assert_eq!(ports.offset(true, 0), pos(PORT_INSET, 85.));
        assert_eq!(
            ports.offset(false, 0),
            pos(FALLBACK_WIDTH - PORT_INSET, 85.)
        );
        for i in 0..3 {
            for j in 0..i {
                let gap = (ports.offset(true, i).y - ports.offset(true, j).y).abs();
                assert!(gap >= px(2. * PORT_RADIUS));
            }
        }
    }

    #[test]
    fn short_links_do_not_double_back_or_pick_an_arrow_off_the_stroke() {
        for scale in [0.25, 1., 4.] {
            for length in [24., 220.] {
                let path = WirePath::new(pos(0., 0.), pos(length, 0.) * scale, None, scale);
                assert!((path.length() - length).abs() < 0.01);
                assert!(
                    path.hit_distance(pos(length / 2., 4.) * scale, scale)
                        .is_none()
                );
            }
        }
    }

    #[test]
    fn light_follows_the_wire_at_constant_speed_through_bends_and_return_lanes() {
        for scale in [0.25, 1., 4.] {
            let a = pos(0., 0.);
            let b = pos(344., 118.) * scale;
            for path in [
                WirePath::new(a, b, None, scale),
                WirePath::new(b, a, lane(55. * scale), scale),
            ] {
                let trail = path.trail(&[]);
                assert_eq!(trail.shown, [(0., path.length())]);
                for i in 0..path.length() as i32 {
                    let (from, to) = (trail.at(i as f32), trail.at(i as f32 + 1.));
                    assert!(path.hit_distance(to, 0.01 * scale).is_some());
                    let moved = ((to - from) / scale).magnitude() as f32;
                    assert!((0.9..1.01).contains(&moved));
                }
            }
        }
    }

    #[test]
    fn a_light_goes_under_every_cable_that_lies_above() {
        let under = WirePath::new(pos(0., 0.), pos(400., 90.), None, 1.);
        let over = [
            WirePath::new(pos(90., 160.), pos(260., -40.), None, 1.),
            WirePath::new(pos(300., 60.), pos(150., 80.), lane(20.), 1.).raised(1.),
        ];
        let over = over.map(Rc::new);
        let trail = under.trail(&over);
        for i in 0..under.length() as i32 {
            let at = i as f32;
            let distance = |path: &WirePath| path.hit_distance(trail.at(at), 1000.).unwrap();
            let clear = over.iter().map(|path| distance(path) - path.shade());
            let clear = clear.fold(f32::INFINITY, f32::min);
            let shown = trail
                .shown
                .iter()
                .any(|part| (part.0..part.1).contains(&at));
            assert!(clear.abs() < 0.03 || shown == (clear > 0.));
        }
        assert!(trail.shown.len() > 1);
    }

    #[test]
    fn wire_picking_follows_the_curves_and_the_return_segment() {
        let forward = WirePath::new(pos(0., 0.), pos(200., 100.), None, 1.);
        assert!(forward.hit_distance(pos(100., 50.), 0.3).is_some());
        assert!(forward.hit_distance(pos(100., 0.), 10.).is_none());
        assert!(forward.hit_distance(pos(-200., 0.), 10.).is_none());
        let backward = WirePath::new(pos(300., 100.), pos(20., 200.), lane(20.), 1.);
        assert!(backward.hit_distance(pos(329.8, 60.), 0.3).is_some());
        assert!(backward.hit_distance(pos(150., 20.), 0.3).is_some());
        assert!(backward.hit_distance(pos(-20.1, 110.), 0.3).is_some());
        assert!(backward.hit_distance(pos(150., 150.), 10.).is_none());
    }
}
