use super::*;
use lyon_geom::{Box2D, Vector};
use rayon::prelude::*;

const BATCH: usize = 8;
const ERROR: f32 = 0.02;

type Spans = Vec<(f32, f32)>;

type Piece = (
    Bounds<gpui::DevicePixels>,
    gpui::TransformationMatrix,
    gpui::Hsla,
);

pub(in crate::editor) struct Trace {
    lines: Vec<(LineSegment<f32>, f32)>,
    levels: Vec<Vec<Box2D<f32>>>,
    whole: Box2D<f32>,
    shade: f32,
    gaps: Spans,
    points: Arc<[(f32, Pos)]>,
}

impl Trace {
    pub fn new(path: &WirePath) -> Self {
        let path = path.grown(1.);
        let mut length = 0.;
        let mut points = vec![];
        path.segments(|line| {
            points.push((length, Pos::from(line.from)));
            length += line.length();
        });
        points.extend(path.points.last().map(|at| (length, Pos::from(*at))));
        let lines = straightened(&points);
        let around = |boxes: &mut dyn Iterator<Item = Box2D<f32>>| {
            boxes.reduce(|a, b| a.union(&b)).unwrap_or_default()
        };
        let batches = lines.chunks(BATCH).map(|lines| {
            let mut boxes = lines.iter().map(|(line, _)| line.bounding_box());
            around(&mut boxes)
        });
        let mut levels = vec![batches.collect::<Vec<_>>()];
        while let Some(below) = levels.last().filter(|below| below.len() > 1) {
            let pairs = below.chunks(2);
            let level = pairs
                .map(|pair| around(&mut pair.iter().copied()))
                .collect();
            levels.push(level);
        }
        Self {
            levels,
            whole: path.bounds(),
            shade: (cable::RADIUS + 0.3) * path.paint_scale,
            gaps: path.gaps().collect(),
            points: points.into(),
            lines,
        }
    }

    fn hidden(&self, cover: &Self, by: Vector<f32>) -> Spans {
        let mut hidden = vec![];
        let tops = [self, cover].map(|trace| (trace.levels.len() - 1, 0));
        self.pass_under(cover, by, tops, &mut hidden);
        hidden
    }

    fn pass_under(
        &self,
        cover: &Self,
        by: Vector<f32>,
        [own, over]: [(usize, usize); 2],
        hidden: &mut Spans,
    ) {
        let part = |trace: &Self, (level, at): (usize, usize)| {
            let part = trace.levels[level].get(at);
            part.copied()
        };
        let wide = |area: Box2D<f32>| area.translate(by).inflate(cover.shade, cover.shade);
        let (Some(whole), Some(above)) = (part(self, own), part(cover, over)) else {
            return;
        };
        if !wide(above).intersects(&whole) {
            return;
        }
        let halves = |(level, at): (usize, usize)| [(level - 1, 2 * at), (level - 1, 2 * at + 1)];
        if own.0 > 0 && own.0 >= over.0 {
            let halves = halves(own).map(|own| [own, over]);
            for parts in halves {
                self.pass_under(cover, by, parts, hidden);
            }
            return;
        }
        if over.0 > 0 {
            let halves = halves(over).map(|over| [own, over]);
            for parts in halves {
                self.pass_under(cover, by, parts, hidden);
            }
            return;
        }
        let lines = |trace: &Self, batch: usize| {
            let from = batch * BATCH;
            from..trace.lines.len().min(from + BATCH)
        };
        for (over, _) in &cover.lines[lines(cover, over.1)] {
            let area = wide(over.bounding_box());
            let over = LineSegment {
                from: over.from + by,
                to: over.to + by,
            };
            for (line, start) in &self.lines[lines(self, own.1)] {
                if area.intersects(&line.bounding_box())
                    && let Some((from, to)) = covered(line, &over, cover.shade)
                {
                    hidden.push((start + from, start + to));
                }
            }
        }
    }

    pub fn trail(&self, covers: &[Cover]) -> Trail {
        let hidden = covers
            .iter()
            .filter_map(|cover| cover.hidden.as_deref())
            .flatten();
        let mut hidden: Vec<_> = self.gaps.iter().chain(hidden).copied().collect();
        hidden.sort_by(|a, b| a.0.total_cmp(&b.0));
        let length = self.points.last().map_or(0., |last| last.0);
        let mut shown = vec![];
        let mut clear = 0.;
        for (from, to) in hidden.into_iter().chain([(length, length)]) {
            if from > clear + ERROR {
                shown.push((clear, from));
            }
            clear = to.max(clear);
        }
        Trail {
            points: self.points.clone(),
            shown,
        }
    }
}

pub(super) struct Trail {
    points: Arc<[(f32, Pos)]>,
    pub shown: Spans,
}

impl Trail {
    pub fn walk(&self) -> impl FnMut(f32) -> Pos {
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

pub(super) struct Cover {
    trace: Arc<Trace>,
    by: Pos,
    hidden: Option<Arc<Spans>>,
}

struct Lit {
    covers: Vec<Cover>,
    trail: Arc<Trail>,
}

struct Known {
    trace: Arc<Trace>,
    start: Pos,
    lit: Option<Lit>,
}

#[derive(Default)]
pub(in crate::editor) struct Lights {
    known: Vec<Known>,
}

impl Lights {
    pub fn clear(&mut self) {
        self.known.clear();
    }

    pub fn update<'a>(
        &mut self,
        courses: impl ExactSizeIterator<Item = (&'a Course, bool)> + Clone,
    ) {
        let known = self.known.len() == courses.len();
        let mut pairs = self.known.iter().zip(courses.clone());
        let same = |(old, (course, lit)): (&Known, (&Course, bool))| {
            Arc::ptr_eq(&old.trace, course.trace())
                && old.start == course.start
                && old.lit.is_some() == lit
        };
        if known && pairs.all(same) {
            return;
        }
        let old = std::mem::take(&mut self.known);
        let old: HashMap<_, _> = old
            .iter()
            .filter_map(|known| Some((Arc::as_ptr(&known.trace) as usize, known.lit.as_ref()?)))
            .collect();
        let places: Vec<_> = courses
            .map(|(course, lit)| {
                let start = lyon_geom::Point::from(course.start).to_vector();
                let trace = course.trace();
                let area = trace.whole.translate(start);
                (trace, course.start, lit, area)
            })
            .collect();
        let covers = |i: usize| {
            let own = places[i].3;
            places[i + 1..].iter().filter(move |(cover, _, _, area)| {
                area.inflate(cover.shade, cover.shade).intersects(&own)
            })
        };
        let light = |i: usize| {
            let (trace, start, lit, _) = places[i];
            let lit = lit.then(|| {
                let previous = old.get(&(Arc::as_ptr(trace) as usize)).copied();
                let over = covers(i).map(|(cover, at, ..)| (*cover, near(*at - start)));
                Self::lit(trace, over, previous)
            });
            Known {
                trace: trace.clone(),
                start,
                lit,
            }
        };
        let all = 0..places.len();
        let lit = all.clone().filter(|&i| places[i].2);
        let possible = lit.clone().map(|i| places.len() - i - 1).sum::<usize>();
        let dense = possible >= 1024 && lit.flat_map(covers).nth(1023).is_some();
        self.known = if !dense {
            all.map(light).collect()
        } else {
            all.into_par_iter()
                .with_min_len(places.len() / 8)
                .map(light)
                .collect()
        };
    }

    fn lit<'a>(
        trace: &Trace,
        over: impl Iterator<Item = (&'a Arc<Trace>, Pos)>,
        old: Option<&Lit>,
    ) -> Lit {
        let mut rest = old.map_or(&[][..], |old| &old.covers);
        let mut index = None;
        let covers = over.map(|(cover, by)| {
            let same = |old: &Cover| Arc::ptr_eq(&old.trace, cover);
            let previous =
                if let Some((first, tail)) = rest.split_first().filter(|(first, _)| same(first)) {
                    rest = tail;
                    Some(first)
                } else if rest.len() <= 32 {
                    rest.iter().find(|old| same(old))
                } else {
                    let index = index.get_or_insert_with(|| {
                        rest.iter()
                            .map(|old| (Arc::as_ptr(&old.trace), old))
                            .collect::<HashMap<_, _>>()
                    });
                    index.get(&Arc::as_ptr(cover)).copied()
                };
            let hidden = if let Some(old) = previous.filter(|old| old.by == by) {
                old.hidden.clone()
            } else {
                let hidden = trace.hidden(cover, lyon_geom::Point::from(by).to_vector());
                (!hidden.is_empty()).then(|| Arc::new(hidden))
            };
            Cover {
                trace: cover.clone(),
                by,
                hidden,
            }
        });
        let covers: Vec<_> = covers.collect();
        fn parts(covers: &[Cover]) -> impl Iterator<Item = *const Spans> {
            covers
                .iter()
                .filter_map(|cover| cover.hidden.as_ref().map(Arc::as_ptr))
        }
        let trail = old.filter(|old| parts(&old.covers).eq(parts(&covers)));
        let trail = trail.map_or_else(|| Arc::new(trace.trail(&covers)), |old| old.trail.clone());
        Lit { covers, trail }
    }

    #[cfg(test)]
    pub(super) fn trail(&self, wire: usize) -> Arc<Trail> {
        self.known[wire].lit.as_ref().unwrap().trail.clone()
    }

    pub fn along(&self, wire: usize, course: &Course, flow: Flow) -> Option<Light> {
        Some(Light {
            flow,
            trail: self.known[wire].lit.as_ref()?.trail.clone(),
            corner: course.corner(),
            scale: course.scale,
            width: (3.3 * course.scale).max(1.5),
            fade: 1.,
        })
    }
}

pub(in crate::editor) struct Light {
    flow: Flow,
    trail: Arc<Trail>,
    corner: Pos,
    scale: f32,
    width: f32,
    pub fade: f32,
}

impl Light {
    pub fn posed(self, by: Camera) -> Self {
        Self {
            corner: by.project(self.corner),
            scale: self.scale * by.scale(),
            width: self.width * by.scale(),
            ..self
        }
    }

    fn pieces(&self, origin: Pos, room: Bounds<Pixels>, density: f32, pieces: &mut Vec<Piece>) {
        let Self { trail, scale, .. } = self;
        let Some((_, end)) = trail.shown.last().filter(|_| trail.points.len() > 1) else {
            return;
        };
        let [length, width] = Flow::MASK.map(|side| side as f32);
        let reach = (7. / scale.sqrt()).min(Flow::NOSE / 3.);
        let grain = 2. * reach / length;
        let room = room.dilate(px(reach * scale + self.width));
        let (along, across) = (grain * scale * density, self.width * density / width);
        let steps = -(Flow::TAIL / reach) as i32..=(Flow::NOSE / reach) as i32;
        let lights = steps.map(|n| {
            let place = n as f32 * reach;
            let mut tint: gpui::Hsla = gpui::rgb(0xc4dcf9).into();
            tint.a = Flow::shape(place) * Flow::INK;
            (place, tint)
        });
        let lights: Vec<_> = lights.filter(|(_, tint)| tint.a > 0.).collect();
        let mut walk = trail.walk();
        let mut spans = trail.shown.as_slice();
        for turn in -1.. {
            let middle = self.flow.phase + turn as f32 * Flow::PERIOD;
            if middle - Flow::TAIL > *end {
                break;
            }
            for (place, tint) in &lights {
                let place = middle + place;
                let (from, to) = (place - reach, place + reach);
                while spans.first().is_some_and(|part| part.1 <= from) {
                    spans = &spans[1..];
                }
                let Some(first) = spans.first() else {
                    return;
                };
                if first.0 >= to {
                    continue;
                }
                let [before, at, after] = [-0.5, 0., 0.5].map(|by| walk(place + by * reach));
                let at = origin + self.corner + (before + after + at * 2.) * (0.25 * scale);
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
                for (start, end) in spans.iter().take_while(|part| part.0 < to) {
                    let [start, end] = [start, end]
                        .map(|at| ((at - from) / grain).round().clamp(1., length - 1.) as i32);
                    if start < end {
                        let part = Bounds::from_corners(
                            point(start, 1).map(gpui::DevicePixels),
                            point(end, Flow::MASK[1] - 1).map(gpui::DevicePixels),
                        );
                        pieces.push((part, pose, *tint));
                    }
                }
            }
        }
    }
}

fn straightened(points: &[(f32, Pos)]) -> Vec<(LineSegment<f32>, f32)> {
    let chord = |from: usize, to: usize| LineSegment {
        from: points[from].1.into(),
        to: points[to].1.into(),
    };
    let straight = |from: usize, to: usize| {
        let line = chord(from, to);
        let (way, most) = (line.to_vector(), ERROR * line.length());
        let mut between = points[from + 1..to].iter();
        between.all(|(_, at)| way.cross(lyon_geom::Point::from(*at) - line.from).abs() <= most)
    };
    let (mut lines, mut from) = (vec![], 0);
    while from + 1 < points.len() {
        let most = points.len().min(from + 1 + BATCH);
        let further = (from + 2..most).take_while(|to| straight(from, *to));
        let to = further.last().unwrap_or(from + 1);
        lines.push((chord(from, to), points[from].0));
        from = to;
    }
    lines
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

#[derive(Clone, Copy)]
pub(in crate::editor) struct Flow {
    phase: f32,
}

impl Flow {
    const PERIOD: f32 = 252.;
    const SPEED: f64 = 72.;

    pub fn new(source: &Endpoint) -> Self {
        let mut hash = DefaultHasher::new();
        source.hash(&mut hash);
        Self {
            phase: (hash.finish() % Self::PERIOD as u64) as f32,
        }
    }

    pub fn at(self, seconds: f64) -> Self {
        let phase = seconds * Self::SPEED + f64::from(self.phase);
        Self {
            phase: phase.rem_euclid(f64::from(Self::PERIOD)) as f32,
        }
    }

    const TAIL: f32 = 98.;
    const NOSE: f32 = 34.;
    const INK: f32 = 0.55;
    const MASK: [i32; 2] = [256, 16];

    pub fn paint(lights: &[Light], origin: Pos, window: &mut Window) {
        let [length, width] = Self::MASK.map(gpui::DevicePixels);
        let (density, room) = (window.scale_factor(), window.content_mask().bounds);
        let mut pieces = vec![];
        for light in lights {
            light.pieces(origin, room, density, &mut pieces);
        }
        let painted = window.paint_mask("light".into(), size(length, width), Self::mask, pieces);
        debug_assert!(painted.is_ok());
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
