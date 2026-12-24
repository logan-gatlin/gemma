use super::*;
use lyon_geom::{CubicBezierSegment as Cubic, LineSegment};
use mesh::Mesh;
use std::rc::Rc;

#[derive(Clone)]
pub(super) struct PortLayout {
    width: f32,
    pub inset: f32,
    pub inputs: Vec<Option<f32>>,
    pub outputs: Vec<Option<f32>>,
}

impl PortLayout {
    pub fn new(width: f32, inputs: usize, outputs: usize) -> Self {
        Self {
            width,
            inset: port_inset(gemma::Housing::Panel),
            inputs: vec![None; inputs],
            outputs: vec![None; outputs],
        }
    }

    pub fn finish(&mut self, mut height: f32) -> f32 {
        let mut sides = [&mut self.inputs, &mut self.outputs];
        if sides[0].iter().all(Option::is_none) {
            sides.swap(0, 1);
        }
        for side in sides {
            let first = HEADER + PORT_RADIUS;
            let last = height - BODY_MARGIN;
            let gaps = side.len().saturating_sub(1) as f32;
            let pitch = ROW.min((last - first) / gaps.max(1.));
            let center = (height * 0.5).max(first + gaps * pitch * 0.5);
            let default_y = |index: usize, count: usize| {
                center + (index as f32 - (count as f32 - 1.) * 0.5) * pitch
            };
            let center_all = |slots: &mut [Option<f32>]| {
                let n = slots.len();
                for (i, slot) in slots.iter_mut().enumerate() {
                    *slot = Some(default_y(i, n));
                }
            };
            if side.iter().all(Option::is_none) {
                center_all(side);
                continue;
            }

            let loose = side.iter().any(Option::is_none);
            let spacing = 2. * PORT_RADIUS;
            let mut taken: Vec<f32> = Vec::new();
            let mut displaced = Vec::new();
            for (index, slot) in side.iter_mut().enumerate() {
                if let Some(y) = *slot {
                    let i = taken.partition_point(|&other| other < y);
                    if (i > 0 && y - taken[i - 1] < spacing)
                        || (i < taken.len() && taken[i] - y < spacing)
                    {
                        displaced.push((index, y));
                        *slot = None;
                    } else {
                        taken.insert(i, y);
                    }
                }
            }
            let count = side.len() - taken.len();
            let mut displaced = displaced.into_iter().peekable();
            let empty = side.iter_mut().enumerate().filter(|(_, v)| v.is_none());
            for (i, (index, slot)) in empty.enumerate() {
                let preferred = displaced
                    .next_if(|(j, _)| *j == index)
                    .map_or_else(|| default_y(i, count), |(_, y)| y);
                let starts = std::iter::once(first).chain(taken.iter().map(|y| y + spacing));
                let ends = taken.iter().map(|y| y - spacing).chain([last]);
                let nearest = starts
                    .zip(ends)
                    .enumerate()
                    .filter(|(_, (lo, hi))| lo <= hi)
                    .map(|(j, (lo, hi))| (j, preferred.clamp(lo, hi)))
                    .min_by(|(_, a), (_, b)| {
                        (a - preferred).abs().total_cmp(&(b - preferred).abs())
                    });
                let (j, y) = if let Some(space) = nearest {
                    space
                } else if loose {
                    let y = taken.last().unwrap() + spacing;
                    height = height.max(y + PORT_RADIUS + BODY_MARGIN);
                    (taken.len(), y)
                } else {
                    center_all(side);
                    break;
                };
                *slot = Some(y);
                taken.insert(j, y);
            }
        }
        height
    }

    pub fn offset(&self, input: bool, index: usize) -> Pos {
        let side = if input { &self.inputs } else { &self.outputs };
        pos(
            if input {
                self.inset
            } else {
                self.width - self.inset
            },
            side[index].expect("finished port layout"),
        )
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
    pub fn new(from: Pos, to: Pos, lane: Option<Pixels>, scale: f32) -> Self {
        Self::routed(from, to, lane, scale, 0., 0.)
    }

    fn routed(
        from: Pos,
        to: Pos,
        lane: Option<Pixels>,
        scale: f32,
        outlet: f32,
        plug: f32,
    ) -> Self {
        let start_axis = cable::axis(outlet);
        let end_axis = cable::axis(plug);
        let mut points = vec![from.into()];
        if let Some(y) = lane {
            let turn = pos(42., 0.) * scale;
            let middle = (from.x + to.x) * 0.5;
            let (a, b) = (point(from.x.max(middle), y), point(to.x.min(middle), y));
            for (start, end, arm, exit) in [
                (from, a, start_axis * (42. * scale), turn),
                (b, to, turn * -1., end_axis * (-42. * scale)),
            ] {
                if start != from {
                    points.push(start.into());
                }
                let bend = Cubic {
                    from: start.into(),
                    ctrl1: (start + arm).into(),
                    ctrl2: (end + exit).into(),
                    to: end.into(),
                };
                bend.for_each_flattened((0.06 * scale).min(0.12), &mut |line| points.push(line.to));
            }
        } else {
            let dx = f32::from(to.x - from.x);
            let dy = f32::from(to.y - from.y);
            if dx > 0. && (dy != 0. || outlet != 0. || plug != 0.) {
                let span = dx.max(dy.abs());
                let k = (0.18 * span).min(5.2 * cable::RADIUS * scale);
                let q = (-span / k).exp();
                let denominator = span * (1. + q) - 2. * k * (1. - q);
                let length = (6. * k).min(span * 0.5);
                let end_steps = if outlet == plug { 16 } else { 32 };
                let sample = |i: i32, n: i32| length * (i as f32 / n as f32).powi(2);
                for u in (1..=16)
                    .map(|i| sample(i, 16))
                    .chain((1..=end_steps).rev().map(|i| span - sample(i, end_steps)))
                {
                    let decay = ((u - span) / k).exp();
                    let t = (u * (1. + q) - k * (1. - (-u / k).exp() + decay - q)) / denominator;
                    let s = span - u;
                    let turn = (start_axis - end_axis) * (s * decay * (u / span).powi(2));
                    points
                        .push((from + (to - from) * t + start_axis * (u - span * t) + turn).into());
                }
            }
            points.push(to.into());
        }
        points.dedup();
        Self {
            points,
            scale,
            paint_scale: scale,
            outlet,
            plug,
        }
    }

    pub fn seated(source: Pos, target: Pos, lane: Option<Pixels>) -> Self {
        Self::to_head(source, cable::Head::straight(target), lane, 1.)
    }

    pub fn trace(&self) -> impl Iterator<Item = Pos> {
        self.points.iter().map(|&at| at.into())
    }

    fn to_head(source: Pos, head: cable::Head, lane: Option<Pixels>, scale: f32) -> Self {
        let (outlet, approach) = if let Some(y) = lane {
            let toward = |dy| cable::tilt(point(px(0.), dy / scale));
            (toward(y - source.y), toward(head.shoulder.y - y))
        } else {
            let angle = cable::tilt((head.shoulder - source) / scale);
            (angle, angle)
        };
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
        lane: Option<Pixels>,
        scale: f32,
        remaining: f32,
    ) -> Self {
        head.shoulder *= -1.;
        let mut path = Self::to_head(source * -1., head, lane.map(|y| -y), scale);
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

    fn coats(&self, look: Look) -> Vec<(Mesh, gpui::Rgba)> {
        if self.points.len() < 2 {
            return vec![];
        }
        let first = self.points[0];
        let line: Vec<_> = (0..self.points.len())
            .map(|i| {
                let d = self.points[(i + 1).min(self.points.len() - 1)]
                    - self.points[i.saturating_sub(1)];
                let unit = d.try_normalize().unwrap_or(lyon_geom::vector(1., 0.));
                let normal = pos(-unit.y, unit.x) * self.paint_scale;
                let at = self.points[i] - first;
                (pos(at.x, at.y), normal)
            })
            .collect();
        let r = cable::RADIUS;
        let coat = |offset: f32, width: f32, color: u32, opacity: f32| {
            let mut ink = gpui::rgb(color);
            ink.a = opacity;
            if !look.live && !look.selected && !look.hovered {
                let gray = (ink.r + ink.g + ink.b) * 0.28;
                ink.r = gray;
                ink.g = gray;
                ink.b = gray;
            }
            let points = line.iter().map(|(at, normal)| *at + *normal * offset);
            (Mesh::polyline(points, width * self.paint_scale), ink)
        };
        let mut coats = vec![coat(1.7, 2. * r + 0.6, 0x000000, 0.32)];
        if look.selected || look.hovered {
            let color = if look.selected { 0xffca69 } else { 0xa6d7fa };
            coats.push(coat(
                0.,
                2. * r + 2.5 / self.paint_scale.sqrt(),
                color,
                if look.selected { 1. } else { 0.67 },
            ));
        }
        let strands: &[f32] = if look.strands { &[1., 0., -1.] } else { &[0.] };
        let thin = if look.strands { cable::STRAND } else { r };
        for place in strands {
            let at = place * 2. * (r - thin);
            coats.extend([
                coat(at, 2. * thin, 0x1b222c, 1.),
                coat(at - thin * 0.12, thin * 1.72, 0x343c47, 1.),
                coat(at - thin * 0.25, thin * 1.36, 0x4b5561, 1.),
                coat(at - thin * 0.42, thin * 0.9, 0x5b6672, 1.),
                coat(at - thin * 0.53, thin * 0.42, 0x717d89, 1.),
            ]);
        }
        coats
    }

    pub fn paint(&self, origin: Pos, window: &mut Window) {
        Jacket::new(self.clone(), Look::LIVE).paint(origin + self.start(), window);
    }

    pub fn start(&self) -> Pos {
        self.points.first().copied().unwrap_or_default().into()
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

    fn samples(&self, spacing: f32, mut emit: impl FnMut(Pos, f32)) {
        let mut next = 0.;
        let mut distance = 0.;
        self.segments(|line| {
            let length = line.length();
            while next < distance + length {
                emit(
                    line.sample((next - distance) / length).into(),
                    next / self.scale,
                );
                next += spacing;
            }
            distance += length;
        });
    }

    pub fn light_width(&self) -> f32 {
        (2.2 * self.scale).max(1.)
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
    pub selected: bool,
    pub hovered: bool,
    pub strands: bool,
}

impl Look {
    const LIVE: Self = Self {
        live: true,
        selected: false,
        hovered: false,
        strands: false,
    };
}

pub(super) struct Jacket {
    path: WirePath,
    look: Look,
    coats: Vec<(Mesh, gpui::Rgba)>,
}

impl Jacket {
    pub fn new(path: WirePath, look: Look) -> Self {
        Self {
            coats: path.coats(look),
            path,
            look,
        }
    }

    pub fn fits(&self, path: &WirePath, look: Look) -> bool {
        let (old, new) = (&self.path.points, &path.points);
        self.look == look
            && self.path.paint_scale == path.paint_scale
            && old.len() == new.len()
            && old.iter().zip(new).all(|(a, b)| {
                let drift = (*a - old[0]) - (*b - new[0]);
                drift.x.abs() < 0.01 && drift.y.abs() < 0.01
            })
    }

    pub fn paint(&self, start: Pos, window: &mut Window) {
        for (mesh, ink) in &self.coats {
            mesh.paint(start, *ink, window);
        }
    }
}

#[derive(Default)]
pub(super) struct Lights {
    routes: Vec<(WirePath, bool)>,
    view: gpui::Size<Pixels>,
    points: Vec<Rc<Vec<(Pos, f32)>>>,
}

impl Lights {
    const CELL: f32 = 2.;

    pub fn update(&mut self, routes: Vec<(WirePath, bool)>, view: gpui::Size<Pixels>) {
        if self.view == view && self.routes == routes {
            return;
        }
        let columns = (f32::from(view.width) / Self::CELL).ceil().max(0.) as usize;
        let rows = (f32::from(view.height) / Self::CELL).ceil().max(0.) as usize;
        let cell = |x: f32, y: f32| {
            let (x, y) = (x / Self::CELL, y / Self::CELL);
            (x >= 0. && y >= 0. && x < columns as f32 && y < rows as f32)
                .then(|| y as usize * columns + x as usize)
        };
        let mut top = vec![0_u32; columns * rows];
        for (number, (path, _)) in (1..).zip(&routes) {
            let radius = (cable::RADIUS + 0.3) * path.paint_scale;
            let reach = (radius / Self::CELL).ceil() as i32;
            path.samples(Self::CELL, |at, _| {
                for (dx, dy) in (-reach..=reach).flat_map(|x| (-reach..=reach).map(move |y| (x, y)))
                {
                    let (dx, dy) = (dx as f32 * Self::CELL, dy as f32 * Self::CELL);
                    if dx.hypot(dy) <= radius
                        && let Some(i) = cell(f32::from(at.x) + dx, f32::from(at.y) + dy)
                    {
                        top[i] = number;
                    }
                }
            });
        }
        self.points = (1..)
            .zip(&routes)
            .map(|(number, (path, lit))| {
                let mut points = vec![];
                if *lit {
                    path.samples(path.light_width() * 0.38, |at, distance| {
                        let cell = cell(at.x.into(), at.y.into());
                        if cell.is_some_and(|i| top[i] <= number) {
                            points.push((at, distance));
                        }
                    });
                }
                Rc::new(points)
            })
            .collect();
        self.routes = routes;
        self.view = view;
    }

    pub fn along(&self, wire: usize) -> Rc<Vec<(Pos, f32)>> {
        self.points[wire].clone()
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

    pub fn paint(self, points: &[(Pos, f32)], width: f32, origin: Pos, window: &mut Window) {
        let diameter = px(width * 1.12);
        for (at, distance) in points {
            let strength = self.light(*distance);
            if strength > 0. {
                let bounds = Bounds::centered_at(origin + *at, size(diameter, diameter));
                let mut tint = gpui::rgb(0xc4dcf9);
                tint.a = strength * 0.16;
                window.paint_quad(gpui::fill(bounds, tint).corner_radii(diameter * 0.5));
            }
        }
    }

    pub fn light(self, distance: f32) -> f32 {
        let half = Self::PERIOD * 0.5;
        let delta = (distance - self.phase + half).rem_euclid(Self::PERIOD) - half;
        let extent = if delta < 0. { 98. } else { 34. };
        let t = (1. - delta.abs() / extent).max(0.);
        t * t * (3. - 2. * t)
    }
}

impl Editor {
    pub(super) fn wire_lane(&self, from: &Endpoint, to: &Endpoint) -> Option<Pixels> {
        let source = self.try_socket_point(from, false)?;
        let target = self.try_socket_point(to, true)?;
        if target.x - px(cable::TAIL) > source.x + px(cable::BEZEL_EDGE) {
            return None;
        }
        let bounds = |id: &str| self.layouts[id].bounds + self.positions[id];
        let (a, b) = (bounds(&from.node), bounds(&to.node));
        Some(if a.bottom() < b.top() || b.bottom() < a.top() {
            (a.bottom().min(b.bottom()) + a.top().max(b.top())) * 0.5
        } else {
            a.top().min(b.top()) - px(28.)
        })
    }

    pub(super) fn held_lane(
        &self,
        start: &Endpoint,
        end: &Endpoint,
        input: bool,
    ) -> Option<Pixels> {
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
        lane: Option<Pixels>,
        remaining: f32,
    ) -> WirePath {
        let y = lane.map(|y| y * self.camera.scale() + self.camera.pan.y);
        WirePath::from_input(
            self.camera.project(source),
            head.project(self.camera),
            y,
            self.camera.scale(),
            remaining,
        )
    }

    pub(super) fn lead(&self, source: Pos, head: cable::Head, lane: Option<Pixels>) -> WirePath {
        let from = self.camera.project(source);
        let y = lane.map(|y| y * self.camera.scale() + self.camera.pan.y);
        WirePath::to_head(from, head.project(self.camera), y, self.camera.scale())
    }

    pub(super) fn wire_path(&self, wire: &Connection) -> WirePath {
        let from = self.outlet_point(&wire.from).expect("connected output");
        let joint = self.cables.joint(&wire.to);
        let shoulder = self.socket_point(&wire.to, true) + pos(joint.shoulder, 0.);
        let lane = self.wire_lane(&wire.from, &wire.to);
        self.lead(from, cable::Head::straight(shoulder), lane)
            .raised(joint.lift)
    }

    pub(super) fn wire_at(&self, pointer: Pos) -> Option<&gemma::Connection> {
        let radius = 4. + cable::RADIUS * self.camera.scale();
        self.worker
            .snapshot
            .graph
            .connections
            .iter()
            .rev()
            .filter(|wire| self.here(&wire.to.node) && !self.lifted(wire))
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
            (-210., 0., Some(px(-90.)), -1., 1.),
            (-210., 215., Some(px(95.)), 1., 1.),
        ] {
            let head = cable::Head::straight(pos(x, y));
            let path = WirePath::to_head(source, head, lane, 1.);
            check_tangents(&path, source, head.shoulder);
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
            let path = WirePath::to_head(pos(0., 0.), head, Some(px(-90.)), 1.);
            for ends in path.points.windows(3) {
                let (before, after) = (ends[1] - ends[0], ends[2] - ends[1]);
                assert!(before.dot(after) > 0., "{x}: {ends:?}");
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
                (pos(510., 318.), Some(px(90. * scale))),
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
                    Some(px(-120. * scale)),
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
                let toward = lane.unwrap_or(shoulder.y) - base.y;
                assert!(f32::from(start.y - base.y).signum() == f32::from(toward).signum());
                assert!(start.x - base.x >= px(cable::MAX_PORT_INSET * scale - 0.001));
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
        let mut ports = PortLayout::new(FALLBACK_WIDTH, 3, 1);
        ports.finish(200.);
        assert_eq!(ports.offset(true, 0), pos(ports.inset, 54.));
        assert_eq!(ports.offset(true, 1), pos(ports.inset, 100.));
        assert_eq!(ports.offset(true, 2), pos(ports.inset, 146.));
        assert_eq!(
            ports.offset(false, 0),
            pos(FALLBACK_WIDTH - ports.inset, 100.)
        );
    }

    #[test]
    fn displaced_jacks_clear_the_lower_lip_even_in_a_dense_fold() {
        let mut ports = PortLayout::new(FALLBACK_WIDTH, 4, 0);
        let height = 150.;
        ports.inputs.fill(Some(height - BODY_MARGIN));
        ports.finish(height);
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
        let mut ports = PortLayout::new(FALLBACK_WIDTH, 3, 1);
        ports.inputs[0] = Some(85.);
        ports.inputs[1] = Some(85.);
        ports.outputs[0] = Some(85.);
        ports.finish(200.);
        assert_eq!(ports.offset(true, 0), pos(ports.inset, 85.));
        assert_eq!(
            ports.offset(false, 0),
            pos(FALLBACK_WIDTH - ports.inset, 85.)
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
                WirePath::new(b, a, Some(px(55. * scale)), scale),
            ] {
                let mut previous = None;
                path.samples(2. * scale, |at, distance| {
                    assert!(path.hit_distance(at, 0.01).is_some());
                    if let Some(last) = previous {
                        let delta: Pos = (at - last) / scale;
                        let step = f32::from(delta.x).hypot(f32::from(delta.y));
                        assert!((1.9..2.01).contains(&step));
                    }
                    previous = Some(at);
                    assert!(distance <= path.length());
                });
            }
        }
    }

    #[test]
    fn light_reaches_the_input_with_no_discontinuity_at_the_period_boundary() {
        let source = Endpoint {
            node: "color".into(),
            port: "rgb".into(),
        };
        for distance in [0., 24., 251.9, 252., 553.] {
            for i in 0..360 {
                let t = i as f64 / 60.;
                let start = Flow::new(&source, t).light(0.);
                let arrival = Flow::new(&source, t + distance as f64 / Flow::SPEED).light(distance);
                assert!((start - arrival).abs() < 0.001);
                let next = Flow::new(&source, t + 1. / 60.).light(distance);
                assert!((next - Flow::new(&source, t).light(distance)).abs() < 0.06);
            }
        }
    }

    #[test]
    fn wire_picking_follows_the_curves_and_the_return_segment() {
        let forward = WirePath::new(pos(0., 0.), pos(200., 100.), None, 1.);
        assert!(forward.hit_distance(pos(100., 50.), 0.3).is_some());
        assert!(forward.hit_distance(pos(100., 0.), 10.).is_none());
        assert!(forward.hit_distance(pos(-200., 0.), 10.).is_none());
        let backward = WirePath::new(pos(300., 100.), pos(20., 200.), Some(px(20.)), 1.);
        assert!(backward.hit_distance(pos(331.5, 60.), 0.3).is_some());
        assert!(backward.hit_distance(pos(150., 20.), 0.3).is_some());
        assert!(backward.hit_distance(pos(-11.5, 110.), 0.3).is_some());
        assert!(backward.hit_distance(pos(150., 150.), 10.).is_none());
    }
}
