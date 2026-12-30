use super::*;
use lyon_geom::{LineSegment, Vector};

const NEAR: f32 = 15.;
const FAR: f32 = 30.;
const WIDE: f32 = 50.;
const LOOP: f32 = 40.;
const ROUNDING: f32 = 36.;
const ROUNDEST: f32 = 100.;
const DASH: f32 = 16.;
const GAP: f32 = 9.;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::editor) struct Lane {
    pub y: Pixels,
    pub share: f32,
}

impl Lane {
    const LOFT: f32 = 28.;
    const CLOSE: f32 = 10.;
    const TURN: f32 = 160.;

    pub fn between(from: Berth, to: Berth, a: Bounds<Pixels>, b: Bounds<Pixels>) -> Option<Self> {
        if to.way != from.way.back() {
            return None;
        }
        let ahead = |at| from.way.ahead(at);
        let [a, b] = [a, b].map(|card| {
            let (a, b) = (ahead(card.origin), ahead(card.bottom_right()));
            Bounds::from_corners(a.min(&b), a.max(&b))
        });
        let (source, target) = (ahead(from.at), ahead(to.at));
        let back = f32::from(source.x - target.x) + cable::BEZEL_EDGE + cable::TAIL;
        let share = motion::ease((back - Self::CLOSE) / Self::TURN);
        let (top, bottom) = (a.top().max(b.top()), a.bottom().min(b.bottom()));
        let beside = (bottom - top) / (a.size.height.min(b.size.height) * 0.5);
        let (middle, above) = ((top + bottom) * 0.5, a.top().min(b.top()) - px(Self::LOFT));
        (share > 0.).then(|| Self {
            y: middle + (above - middle) * motion::ease(beside),
            share,
        })
    }

    pub fn scaled(self, scale: f32) -> Self {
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
        let reach = first + (last - first) * motion::ease(along / length);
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
    let step = if finer(scale) {
        5. * scale.sqrt()
    } else {
        3.5 * scale
    };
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

pub(super) fn finer(scale: f32) -> bool {
    5. * scale.sqrt() < 3.5 * scale
}

#[derive(Clone, Copy)]
pub(in crate::editor) struct Rib(Vector<f32>, Vector<f32>);

impl Rib {
    fn out(self, by: f32) -> Vector<f32> {
        self.0 + self.1 * by
    }
}

#[derive(Clone, PartialEq)]
pub(in crate::editor) struct WirePath {
    pub points: Vec<lyon_geom::Point<f32>>,
    pub outlet: f32,
    pub plug: f32,
    pub scale: f32,
    pub paint_scale: f32,
    pub dashes: Option<Dashes>,
}

#[derive(Clone, Copy, PartialEq)]
pub(in crate::editor) struct Dashes {
    before: f32,
    whole: f32,
}

impl WirePath {
    pub fn straight(from: Pos, to: Pos, scale: f32) -> Self {
        Self {
            points: vec![from.into(), to.into()],
            scale,
            paint_scale: scale,
            outlet: 0.,
            plug: 0.,
            dashes: None,
        }
    }

    pub(super) fn routed(
        from: Pos,
        to: Pos,
        lane: Option<Lane>,
        scale: f32,
        [outlet, plug]: [f32; 2],
        bent: f32,
    ) -> Self {
        let level = from.y == to.y && outlet == 0. && plug == 0.;
        let points = if level && lane.is_none() {
            vec![from.into(), to.into()]
        } else {
            let (dx, dy) = (f32::from(to.x - from.x), f32::from(to.y - from.y));
            let near = (0.15 * dx.abs().max(dy.abs())).min(NEAR * scale);
            let Lane { y, share } = lane.unwrap_or_default();
            let turn = |end: Pos, away: Pos, far: Pos| {
                let chord = Vector::from(lyon_geom::Point::from(far - end).to_vector());
                let away_to = lyon_geom::vector(away.x.into(), away.y.into());
                let ahead = away_to.dot(chord) / chord.length().max(f32::EPSILON);
                let aside = bent * motion::ease((0.35 - ahead) / 0.7);
                let behind = bent * motion::ease((-0.6 - ahead) / 0.35);
                let near = near + (LOOP * scale - near).max(0.) * aside;
                let across = point(-away.y, away.x) * away_to.cross(chord).signum();
                let around = across * (WIDE * scale * behind);

                let high = f32::from(y - end.y);
                let room = (high.abs() / (2. * WIDE * scale)).min(1.);
                let reach = (0.5 * high.abs() * share).clamp(ROUNDING * scale, ROUNDEST * scale);
                let knee = end + away * (near + (FAR * scale * room - near) * share);
                let out = |x: f32, down: f32| {
                    let bulge = pos(f32::from(away.x).signum() * x * room, high * down);
                    knee + (end + bulge - knee) * share
                };
                let side = out(WIDE * scale, 0.5) + around;
                let lane = out(0.25 * reach, 1.) + around;
                let bend = [(end + knee) * 0.5, knee + (side - knee) * 0.3];
                ([bend[0], bend[1], side, lane], reach)
            };
            let ([a, b, c, d], first) = turn(from, cable::axis(outlet), to);
            let ([i, h, g, f], last) = turn(to, cable::axis(plug) * -1., from);
            let corners = [from, a, b, c, d, f, g, h, i, to].map(lyon_geom::Point::from);
            rounded(&corners, [first, last], scale)
        };
        Self {
            points,
            scale,
            paint_scale: scale,
            outlet,
            plug,
            dashes: None,
        }
    }

    pub fn to_head(
        source: Berth,
        mut head: cable::Head,
        lane: Option<Lane>,
        scale: f32,
        remaining: f32,
    ) -> Self {
        let Berth { at, way, .. } = source;
        head.shoulder = way.ahead(head.shoulder);
        head.angle -= way.angle();
        let mut path = Self::ahead(way.ahead(at), head, lane, scale);
        path.reel(remaining);
        if way != Way::Right {
            for at in &mut path.points {
                *at = way.place((*at).into()).into();
            }
            path.outlet += way.angle();
            path.plug += way.angle();
        }
        path
    }

    fn ahead(source: Pos, head: cable::Head, lane: Option<Lane>, scale: f32) -> Self {
        let lane = lane.and_then(|lane| lane.shared(head.alignment));
        let delta = (head.shoulder - source) / scale;
        let (sin, cos) = head.angle.sin_cos();
        let turned = point(delta.x * cos + delta.y * sin, delta.y * cos - delta.x * sin);
        let angle = cable::tilt(delta);
        let ends = (angle, cable::tilt(turned));
        let (outlet, approach) = lane.map_or(ends, |Lane { y, share }| {
            let toward = |dy| angle + (cable::tilt(point(px(0.), dy / scale)) - angle) * share;
            (toward(y - source.y), toward(head.shoulder.y - y))
        });
        let plug = head.angle + approach * head.alignment;
        let along = cable::axis(outlet);
        let root = source + along * (cable::BEZEL_EDGE * scale);
        let tail = head.shoulder - cable::axis(plug) * (cable::TAIL * scale);
        let sweep = plug - outlet;
        let seated = head.guided || head.alignment == 1.;
        if seated || sweep.abs() < 0.001 || lane.is_some() {
            let bent = (1. - cos).min(1.) * lane.map_or(1., |lane| 1. - lane.share);
            return Self::routed(root, tail, lane, scale, [outlet, plug], bent);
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
            dashes: None,
        }
    }

    pub fn from_input(
        source: Berth,
        head: cable::Head,
        lane: Option<Lane>,
        scale: f32,
        remaining: f32,
    ) -> Self {
        let lane = lane.map(|lane| lane.scaled(-1.));
        let mut path = Self::to_head(source, head, lane, scale, remaining);
        path.points.reverse();
        let back = |angle| angle - std::f32::consts::PI;
        (path.outlet, path.plug) = (back(path.plug), back(path.outlet));
        path
    }

    pub fn leg(&self, room: Bounds<Pixels>, input: bool) -> Option<Self> {
        let mut points = self.points.clone();
        if input {
            points.reverse();
        }
        let inside = |at: lyon_geom::Point<f32>| room.contains(&at.into());
        inside(points[0]).then_some(())?;
        if let Some(out) = points.iter().position(|at| !inside(*at)) {
            let line = LineSegment {
                from: points[out - 1],
                to: points[out],
            };
            let steps = 0..16;
            let edge = steps.fold((0., 1.), |(near, far): (f32, f32), _| {
                let middle = (near + far) * 0.5;
                if inside(line.sample(middle)) {
                    (middle, far)
                } else {
                    (near, middle)
                }
            });
            let beyond = 2. * cable::RADIUS * self.paint_scale / line.length();
            points.truncate(out);
            points.push(line.sample((edge.1 + beyond).min(1.)));
        }
        if input {
            points.reverse();
        }
        let corner = lyon_geom::Point::from(room.origin).to_vector();
        points.iter_mut().for_each(|at| *at -= corner);
        let leg = Self { points, ..*self };
        let dashes = self.dashes.map(|dashes| Dashes {
            before: if input {
                dashes.whole - leg.length()
            } else {
                0.
            },
            ..dashes
        });
        Some(Self { dashes, ..leg })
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

    fn reel(&mut self, remaining: f32) {
        if remaining >= 1. || self.points.len() < 2 {
            return;
        }
        let travel = self.length() - cable::DRAWN_LENGTH;
        let bend = motion::ease(remaining * (travel / cable::TAIL).max(1.));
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

    pub fn grown(&self, scale: f32) -> Self {
        let growth = scale / self.scale;
        Self {
            points: self.points.iter().map(|at| *at * growth).collect(),
            scale,
            paint_scale: self.paint_scale * growth,
            ..*self
        }
    }

    pub fn edges(&self, spine: &[Rib], coat: &Coat) -> [Vec<lyon_geom::Point<f32>>; 2] {
        let mut edges = [0.5, -0.5].map(|side| {
            let out = coat.offset + coat.width * side;
            let edge = spine.iter().map(|rib| rib.out(out).to_point());
            edge.collect::<Vec<_>>()
        });
        edges[1].reverse();
        edges
    }

    pub fn spine(&self) -> Vec<Rib> {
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
                    if a.dot(b) > out * out {
                        return false;
                    }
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
        let mut end = 0;
        while from < last {
            let (mut to, mut step, mut control) = (from, 1, None);
            if from == end {
                end = (from..last).find(long).unwrap_or(last).max(from + 1);
            }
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

    pub fn segments(&self, mut visit: impl FnMut(&LineSegment<f32>)) {
        for pair in self.points.windows(2) {
            visit(&LineSegment {
                from: pair[0],
                to: pair[1],
            });
        }
    }

    pub fn dashed(self) -> Self {
        let (before, whole) = (0., self.length());
        let dashes = Some(Dashes { before, whole });
        Self { dashes, ..self }
    }

    pub fn gaps(&self) -> impl Iterator<Item = (f32, f32)> {
        let (own, scale) = (self.length(), self.scale);
        let gaps = self
            .dashes
            .into_iter()
            .flat_map(|Dashes { before, whole }| {
                let count = ((whole - DASH) / (DASH + GAP)).round();
                let step = (whole - DASH) / count;
                (1..=count as u32).map(move |n| n as f32 * step - before)
            });
        let gaps = gaps.map(move |end| [end - GAP, end].map(|at| at.clamp(0., own) * scale));
        gaps.filter(|[from, to]| from < to).map(<[f32; 2]>::into)
    }

    pub fn strokes(&self) -> Vec<Self> {
        let (mut from, end) = (0., self.length() * self.scale);
        let gaps = self.gaps().chain([(end, end)]);
        let strokes = gaps.map(|(to, next)| self.part(std::mem::replace(&mut from, next), to));
        strokes.filter(|stroke| stroke.points.len() > 1).collect()
    }

    fn part(&self, from: f32, to: f32) -> Self {
        let (mut points, mut along) = (vec![], 0.);
        self.segments(|line| {
            let length = line.length();
            let [start, end] = [from, to].map(|at| (at - along) / length);
            along += length;
            if start < 1. && end > 0. {
                if points.is_empty() {
                    points.push(line.sample(start.max(0.)));
                }
                points.push(line.sample(end.min(1.)));
            }
        });
        Self { points, ..*self }
    }

    pub fn length(&self) -> f32 {
        let mut length = 0.;
        self.segments(|line| length += line.length());
        length / self.scale
    }
}

pub(in crate::editor) struct Coat {
    pub offset: f32,
    pub width: f32,
    pub color: u32,
    pub opacity: f32,
}

#[derive(Clone, Copy, PartialEq)]
pub(in crate::editor) struct Look {
    pub live: bool,
    pub dim: f32,
    pub misfit: bool,
    pub selected: bool,
    pub hovered: bool,
    pub strands: bool,
}

impl Look {
    pub const LIVE: Self = Self {
        live: true,
        dim: 0.,
        misfit: false,
        selected: false,
        hovered: false,
        strands: false,
    };

    pub fn opacity(dim: f32) -> f32 {
        1. - 0.82 * dim
    }

    pub fn coats(self, scale: f32) -> Vec<Coat> {
        const RUBBER: [u32; 5] = [0x1b222c, 0x343c47, 0x566270, 0x707d8b, 0x94a1ae];
        const MISFIT: [u32; 5] = [0x2c1312, 0x5c211c, 0x99362b, 0xd34f3e, 0xff8f7a];
        let marked = self.selected || self.hovered || self.misfit;
        let gray = |color: u32| {
            let [_, r, g, b] = color.to_be_bytes().map(f32::from);
            let gray = ((r + g + b) * 0.28).round() as u8;
            u32::from_be_bytes([0, gray, gray, gray])
        };
        let mut coats = vec![];
        let mut coat = |offset: f32, width: f32, color: u32, opacity: f32| {
            coats.push(Coat {
                offset: offset * scale,
                width: width * scale,
                color: if self.live || marked {
                    color
                } else {
                    gray(color)
                },
                opacity: opacity * Self::opacity(self.dim),
            });
        };
        let rubber = if self.misfit { MISFIT } else { RUBBER };
        let r = cable::RADIUS;
        coat(1.7, 2. * r + 0.6, 0x000000, 0.32);
        if self.selected || self.hovered {
            let color = if self.selected { 0xffca69 } else { 0xa6d7fa };
            let opacity = if self.selected { 1. } else { 0.67 };
            coat(0., 2. * r + 2.5 / scale.sqrt(), color, opacity);
        }
        let strands: &[f32] = if self.strands { &[1., 0., -1.] } else { &[0.] };
        let thin = if self.strands { cable::STRAND } else { r };
        for place in strands {
            let at = place * 2. * (r - thin);
            coat(at, 2. * thin, rubber[0], 1.);
            coat(at - thin * 0.12, thin * 1.72, rubber[1], 1.);
            coat(at - thin * 0.25, thin * 1.36, rubber[2], 1.);
            coat(at - thin * 0.42, thin * 0.9, rubber[3], 1.);
            coat(at - thin * 0.53, thin * 0.42, rubber[4], 1.);
        }
        coats
    }
}
