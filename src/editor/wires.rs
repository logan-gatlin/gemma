use super::{gather::End, view::Pen, *};
use lyon_geom::LineSegment;
use std::{
    cell::{Cell, RefCell},
    hash::{DefaultHasher, Hash as _, Hasher as _},
    rc::Rc,
};

mod path;
pub(super) use path::{Lane, Look, WirePath};

const GRASP: f32 = 6.;

impl WirePath {
    pub fn paint(&self, look: Look, origin: Pos, pen: &mut Pen) {
        if self.points.len() < 2 {
            return;
        }
        for dash in self.strokes() {
            let spine = dash.spine();
            for coat in look.coats(self.paint_scale) {
                let mut ink = gpui::rgb(coat.color);
                ink.a = coat.opacity;
                let edges = dash.edges(&spine, &coat);
                let edges = edges.map(|edge| edge.into_iter().map(|at| origin + Pos::from(at)));
                pen.ribbon(edges.map(Iterator::collect), ink);
            }
        }
    }

    fn trail(&self, covers: &[Rc<Self>]) -> Trail {
        let own = self.bounds();
        let mut hidden: Vec<_> = self.gaps().collect();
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

    fn crosses(&self, area: Bounds<Pixels>) -> bool {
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
        let mut min = f32::INFINITY;
        let mut measure = |line: &LineSegment<f32>| {
            min = min.min(line.distance_to_point(pointer.into()));
        };
        self.segments(&mut measure);
        (min <= radius).then_some(min)
    }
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

    pub fn posed(&self, by: Camera) -> Self {
        let points = self.points.iter();
        Self {
            points: points.map(|(far, at)| (*far, by.project(*at))).collect(),
            shown: self.shown.clone(),
            scale: self.scale * by.scale(),
            width: self.width * by.scale(),
        }
    }

    fn walk(&self) -> impl FnMut(f32) -> Pos {
        let mut ahead = &self.points[..];
        move |distance| {
            while let [_, (end, _), _, ..] = ahead
                && *end <= distance
            {
                ahead = &ahead[1..];
            }
            let ((start, from), (end, to)) = (ahead[0], ahead[1]);
            from + (to - from) * ((distance - start) / (end - start))
        }
    }
}

type Piece = (
    Bounds<gpui::DevicePixels>,
    gpui::TransformationMatrix,
    gpui::Hsla,
);

#[derive(Clone, Copy, PartialEq)]
struct Route {
    from: Berth,
    to: Berth,
    lane: Option<Lane>,
    lift: f32,
    scale: f32,
    rooms: [Option<Bounds<Pixels>>; 2],
    late: bool,
}

impl Route {
    fn path(self, scale: f32) -> WirePath {
        let grown = |seat: Berth| Berth {
            at: seat.at * scale,
            ..seat
        };
        let head = cable::Head::seated(grown(self.to));
        let lane = self.lane.map(|lane| lane.scaled(scale));
        let path = WirePath::to_head(grown(self.from), head, lane, scale, 1.).raised(self.lift);
        if self.late { path.dashed() } else { path }
    }

    fn legs(self, path: &WirePath) -> [Option<Rc<WirePath>>; 2] {
        [false, true].map(|input| {
            let room = self.rooms[usize::from(input)]?;
            let room = Bounds::new(room.origin * path.scale, room.size.map(|n| n * path.scale));
            path.leg(room, input).map(Rc::new)
        })
    }
}

fn level(to: &Endpoint, scale: f32) -> f32 {
    let mut hasher = DefaultHasher::new();
    to.hash(&mut hasher);
    let share = hasher.finish() as u32 as f32 / u32::MAX as f32;
    ((scale.log2() + share).ceil() - share).exp2()
}

#[derive(Clone)]
pub(super) struct Course {
    pub print: Rc<RefCell<Option<view::Cable>>>,
    pub first: Rc<WirePath>,
    pub path: Rc<WirePath>,
    pub legs: [Option<Rc<WirePath>>; 2],
    reach: lyon_geom::Box2D<f32>,
}

impl Course {
    fn within(&self, far: f32) -> Bounds<Pixels> {
        let reach = self.reach.inflate(far, far);
        Bounds::from_corners(reach.min.into(), reach.max.into())
    }

    pub fn visible_in(&self, viewport: Bounds<Pixels>) -> bool {
        let far = 7. * self.path.scale + 3.;
        self.within(far).intersects(&viewport)
    }

    pub fn crosses(&self, area: Bounds<Pixels>) -> bool {
        let far = cable::RADIUS * self.path.scale + 1.;
        self.within(far).intersects(&area) && self.path.crosses(area)
    }

    fn hit_distance(&self, pointer: Pos, radius: f32) -> Option<f32> {
        let near = self.within(radius).contains(&pointer);
        near.then(|| self.path.hit_distance(pointer, radius))?
    }
}

#[derive(Default)]
pub(super) struct Routes {
    known: RefCell<HashMap<Endpoint, (Route, Course)>>,
    source: Cell<u64>,
}

impl Routes {
    fn course(&self, to: &Endpoint, route: Route) -> Course {
        let mut known = self.known.borrow_mut();
        let old = known.get(to);
        if let Some((old, course)) = old
            && *old == route
        {
            return course.clone();
        }
        let level = level(to, route.scale);
        let first = old.filter(|(old, course)| {
            let still = Route {
                scale: route.scale,
                ..*old
            };
            still == route && course.first.scale == level
        });
        let (first, legs, print) = first.map_or_else(
            || {
                let first = route.path(level);
                let legs = route.legs(&first);
                (Rc::new(first), legs, Rc::default())
            },
            |(_, old)| (old.first.clone(), old.legs.clone(), old.print.clone()),
        );
        let path = Rc::new(first.grown(route.scale));
        let reach = path.bounds();
        let course = Course {
            print,
            first,
            path,
            legs,
            reach,
        };
        known.insert(to.clone(), (route, course.clone()));
        course
    }

    pub fn retain(&self, worker: &worker::Worker) {
        if self.source.replace(worker.connection_edits) == worker.connection_edits {
            return;
        }
        let wires = &worker.snapshot.graph.connections;
        let ends: HashSet<_> = wires.iter().map(|wire| &wire.to).collect();
        self.known.borrow_mut().retain(|to, _| ends.contains(to));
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

    pub fn paint(lights: &[(Self, Rc<Trail>, f32)], origin: Pos, window: &mut Window) {
        let [length, width] = Self::MASK.map(gpui::DevicePixels);
        let (density, room) = (window.scale_factor(), window.content_mask().bounds);
        let mut pieces = vec![];
        for (flow, trail, _) in lights {
            flow.pieces(trail, origin, room, density, &mut pieces);
        }
        let painted = window.paint_mask("light".into(), size(length, width), Self::mask, pieces);
        debug_assert!(painted.is_ok());
    }

    fn pieces(
        self,
        trail: &Trail,
        origin: Pos,
        room: Bounds<Pixels>,
        density: f32,
        pieces: &mut Vec<Piece>,
    ) {
        let Some((_, end)) = trail.shown.last().filter(|_| trail.points.len() > 1) else {
            return;
        };
        let [length, width] = Self::MASK.map(|side| side as f32);
        let reach = (7. / trail.scale.sqrt()).min(Self::NOSE / 3.);
        let grain = 2. * reach / length;
        let room = room.dilate(px(reach * trail.scale + trail.width));
        let (along, across) = (grain * trail.scale * density, trail.width * density / width);
        let steps = -(Self::TAIL / reach) as i32..=(Self::NOSE / reach) as i32;
        let lights = steps.map(|n| {
            let place = n as f32 * reach;
            let mut tint: gpui::Hsla = gpui::rgb(0xc4dcf9).into();
            tint.a = Self::shape(place) * Self::INK;
            (place, tint)
        });
        let lights: Vec<_> = lights.filter(|(_, tint)| tint.a > 0.).collect();
        let mut walk = trail.walk();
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
                let [before, at, after] = [-0.5, 0., 0.5].map(|by| walk(place + by * reach));
                let at = origin + (before + after + at * 2.) * 0.25;
                if !room.contains(&at) {
                    continue;
                }
                let at = at * density;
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
        motion::ease(1. - place.abs() / extent)
    }
}

impl Editor {
    pub(super) fn wire_lane(&self, from: &Endpoint, to: &Endpoint) -> Option<Lane> {
        let (source, a) = self.port_on_card(from, false)?;
        let (target, b) = self.port_on_card(to, true)?;
        Lane::between(source, target, a, b)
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
        source: Berth,
        head: cable::Head,
        lane: Option<Lane>,
        remaining: f32,
    ) -> WirePath {
        let (view, scale) = (self.camera.home(), self.camera.scale());
        let lane = lane.map(|lane| lane.scaled(scale));
        let (source, head) = (source.project(view), head.project(view));
        WirePath::from_input(source, head, lane, scale, remaining)
    }

    pub(super) fn lead(
        &self,
        source: Berth,
        head: cable::Head,
        lane: Option<Lane>,
        remaining: f32,
    ) -> WirePath {
        let (view, scale) = (self.camera.home(), self.camera.scale());
        let lane = lane.map(|lane| lane.scaled(scale));
        let (source, head) = (source.project(view), head.project(view));
        WirePath::to_head(source, head, lane, scale, remaining)
    }

    pub(super) fn wire_ends(&self, wire: &Connection) -> [End; 2] {
        let from = self.port_on_card(&wire.from, false);
        let to = self.port_on_card(&wire.to, true);
        [from, to].map(|end| end.expect("connected port in current graph"))
    }

    pub(super) fn course(&self, wire: &Connection, ends: [End; 2]) -> Course {
        let joint = self.cables.joint(&wire.to);
        let [(from, a), (to, b)] = ends;
        let route = Route {
            from: from.out(self.cables.outlet_joint(&wire.from).shoulder),
            to: to.out(joint.shoulder),
            lane: Lane::between(from, to, a, b),
            lift: joint.lift,
            scale: self.camera.scale(),
            rooms: ends.map(|(Berth { at, way, .. }, room)| {
                let past = at + way.out(cable::BODY);
                room.contains(&past).then_some(room)
            }),
            late: wire.late,
        };
        self.canvas.routes().course(&wire.to, route)
    }

    pub(super) fn wire_spots(&self, wire: &Connection) -> Vec<Pos> {
        const APART: f32 = 12.;
        let plan = self.plan();
        let connections = &self.worker.snapshot.graph.connections;
        let mut cables = plan.cables.iter();
        let Some(cable) = cables.find(|cable| connections[cable.wire] == *wire) else {
            return vec![];
        };
        let course = self.course(wire, cable.ends(self));
        let mut spots = vec![];
        course.path.segments(|line| {
            let steps = (line.length() / APART).ceil().max(1.) as u32;
            let along = (0..steps).map(|step| line.sample((step as f32 + 0.5) / steps as f32));
            spots.extend(along.map(|at| self.camera.pan + Pos::from(at)));
        });
        let middle = spots.len() / 2;
        let mut spots: Vec<_> = spots.into_iter().enumerate().collect();
        spots.sort_by_key(|(at, _)| at.abs_diff(middle));
        spots.into_iter().map(|(_, at)| at).collect()
    }

    pub(super) fn wire_at(&self, pointer: Pos) -> Option<&gemma::Connection> {
        let scale = self.camera.scale();
        let radius = GRASP + cable::RADIUS * scale;
        let margin = Plan::MARGIN.max(px(radius / scale));
        let at = self.camera.unproject(pointer);
        let pointer = pointer - self.camera.pan;
        let connections = &self.worker.snapshot.graph.connections;
        self.plan()
            .cables
            .iter()
            .rev()
            .filter(|cable| cable.reach.dilate(margin).contains(&at))
            .map(|cable| (cable, &connections[cable.wire]))
            .filter(|(_, wire)| !self.lifted(wire))
            .filter_map(|(cable, wire)| {
                self.course(wire, cable.ends(self))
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

    fn leaves(at: Pos, way: Way) -> Berth {
        let bare = false;
        Berth { at, way, bare }
    }

    fn enters(at: Pos) -> cable::Head {
        cable::Head::seated(leaves(at, Way::Left))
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
            let head = enters(pos(x, y));
            let path = WirePath::to_head(leaves(source, Way::Right), head, lane, 1., 1.);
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
            let head = enters(pos(x, 0.));
            let path = WirePath::to_head(leaves(pos(0., 0.), Way::Right), head, lane(-90.), 1., 1.);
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
        let (from, to) = (leaves(from, Way::Right), leaves(to, Way::Left));
        let lane = Lane::between(from, to, a, b);
        WirePath::to_head(from, cable::Head::seated(to), lane, 1., 1.)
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
    fn a_cable_that_only_grows_keeps_its_first_path() {
        let routes = Routes::default();
        let to = Endpoint {
            node: String::new(),
            port: String::new(),
        };
        let course = |scale: f32, end: Pos| {
            let route = Route {
                from: leaves(pos(40., 100.), Way::Right),
                to: leaves(end, Way::Left),
                lane: None,
                lift: 0.,
                scale,
                rooms: [None; 2],
                late: false,
            };
            routes.course(&to, route)
        };
        let end = pos(335., 210.);
        let top = level(&to, 0.7);
        assert!((0.7..1.4).contains(&top));
        let first = course(top, end).first;
        for scale in [0.51 * top, 0.7 * top, top] {
            let Course {
                first: same, path, ..
            } = course(scale, end);
            assert!(Rc::ptr_eq(&first, &same));
            let reach = (path.head().shoulder - end * scale).map(|v| v.abs());
            assert!(path.scale == scale && reach.x.max(reach.y) < px(0.01));
        }
        assert!(!Rc::ptr_eq(&first, &course(1.01 * top, end).first));
        assert!(!Rc::ptr_eq(&first, &course(top, pos(336., 210.)).first));
    }

    #[test]
    fn depth_keeps_both_caps_on_their_socket_axes() {
        for scale in [0.25, 1., 4.] {
            let output = pos(40., 100.) * scale;
            let input = pos(335., 210.) * scale;
            for route in [
                WirePath::to_head(leaves(output, Way::Right), enters(input), None, scale, 1.),
                WirePath::from_input(
                    leaves(input, Way::Left),
                    cable::Head::seated(leaves(output, Way::Right)),
                    None,
                    scale,
                    1.,
                ),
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
                let loose = cable::Head::pulled(leaves(input, Way::Left), output, 1.);
                let path = WirePath::from_input(
                    leaves(input * scale, Way::Left),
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
                    leaves(output * scale, Way::Right),
                    enters(input * scale),
                    lane,
                    scale,
                    1.,
                );
                for step in 0..=100 {
                    let path = WirePath::from_input(
                        leaves(input * scale, Way::Left),
                        cable::Head::seated(leaves(output * scale, Way::Right)),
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
        let seat = leaves(source, Way::Right);
        let drawn = cable::Head::pulled(seat, source, 0.);
        for scale in [0.25, 1., 4.] {
            let camera = Camera {
                log_zoom: f32::log2(scale),
                ..Camera::default()
            };
            for (head, lane) in [
                (enters(source + pos(225., 160.)), None),
                (enters(source - pos(150., 90.)), lane(-120. * scale)),
                (
                    cable::Head::pulled(seat, source + pos(130., -180.), 1.),
                    None,
                ),
                (cable::Head::pulled(seat, source - pos(180., 5.), 1.), None),
            ] {
                let lead = |remaining| {
                    let (seat, head) = (seat.project(camera), head.project(camera));
                    WirePath::to_head(seat, head, lane, scale, remaining)
                };
                let path = lead(1.);
                let base = camera.project(source);
                let start = Pos::from(path.points[0]);
                let shoulder = camera.project(head.shoulder);
                let toward = lane.map_or(shoulder.y, |lane| lane.y) - base.y;
                assert!(f32::from(start.y - base.y).signum() == f32::from(toward).signum());
                assert!(start.x - base.x >= px(PORT_INSET * scale - 0.001));
                check_tangents(&path, base, shoulder);
                for step in 0..=100 {
                    let remaining = step as f32 / 100.;
                    let path = lead(remaining);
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
            let path = WirePath::to_head(leaves(Pos::default(), Way::Right), head, None, 1., 1.);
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
                let path = WirePath::straight(pos(0., 0.), pos(length, 0.) * scale, scale);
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
            for (from, to, lane) in [(a, b, None), (b, a, lane(55. * scale))] {
                let path = WirePath::to_head(leaves(from, Way::Right), enters(to), lane, scale, 1.);
                let trail = path.trail(&[]);
                assert_eq!(trail.shown, [(0., path.length())]);
                for i in 0..path.length() as i32 {
                    let (from, to) = (trail.walk()(i as f32), trail.walk()(i as f32 + 1.));
                    assert!(path.hit_distance(to, 0.01 * scale).is_some());
                    let moved = ((to - from) / scale).magnitude() as f32;
                    assert!((0.9..1.01).contains(&moved));
                }
            }
        }
    }

    #[test]
    fn a_light_goes_under_every_cable_that_lies_above() {
        let under = WirePath::routed(pos(0., 0.), pos(400., 90.), None, 1., [0.; 2], 0.);
        let over = [
            WirePath::routed(pos(90., 160.), pos(260., -40.), None, 1., [0.; 2], 0.),
            WirePath::routed(pos(300., 60.), pos(150., 80.), lane(20.), 1., [0.; 2], 0.).raised(1.),
        ];
        let over = over.map(Rc::new);
        let trail = under.trail(&over);
        for i in 0..under.length() as i32 {
            let at = i as f32;
            let distance = |path: &WirePath| path.hit_distance(trail.walk()(at), 1000.).unwrap();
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
        let forward = WirePath::routed(pos(0., 0.), pos(200., 100.), None, 1., [0.; 2], 0.);
        assert!(forward.hit_distance(pos(100., 50.), 0.3).is_some());
        assert!(forward.hit_distance(pos(100., 0.), 10.).is_none());
        assert!(forward.hit_distance(pos(-200., 0.), 10.).is_none());
        let backward =
            WirePath::routed(pos(300., 100.), pos(20., 200.), lane(20.), 1., [0.; 2], 0.);
        assert!(backward.hit_distance(pos(329.8, 60.), 0.3).is_some());
        assert!(backward.hit_distance(pos(150., 20.), 0.3).is_some());
        assert!(backward.hit_distance(pos(-20.1, 110.), 0.3).is_some());
        assert!(backward.hit_distance(pos(150., 150.), 10.).is_none());
    }
}
