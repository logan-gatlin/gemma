use super::Pos;
use gpui::{Background, Bounds, Hsla, Path, Pixels, RenderImage, Window, point, px};
use lyon_tessellation::{
    BuffersBuilder, FillOptions, FillRule, FillTessellator, FillVertex, LineCap, LineJoin,
    StrokeOptions, StrokeTessellator, StrokeVertex, VertexBuffers,
    math::Point,
    path::{Path as Outline, PathEvent},
};
use std::{
    cell::Cell,
    cmp::Ordering as Side,
    sync::{
        Arc, Mutex, OnceLock, Weak,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

pub struct Mesh {
    triangles: Vec<[Pos; 3]>,
    bounds: Bounds<Pixels>,
    cloud: Option<Cloud>,
}

struct Cloud {
    outline: Outline,
    contours: usize,
    rule: FillRule,
    cut: OnceLock<Vec<[Pos; 3]>>,
}

const CROWD: usize = 256;

enum Style {
    Fill(FillRule),
    Stroke(StrokeOptions),
}

impl Mesh {
    pub fn new(triangles: Vec<[Pos; 3]>) -> Self {
        let mut corners = triangles.iter().flatten().copied();
        let first = corners.next().unwrap_or_default();
        let (min, max) = corners.fold((first, first), |(min, max), p| {
            (
                point(min.x.min(p.x), min.y.min(p.y)),
                point(max.x.max(p.x), max.y.max(p.y)),
            )
        });
        Self {
            triangles,
            bounds: Bounds::from_corners(min, max),
            cloud: None,
        }
    }

    fn cloud(outline: &Outline, rule: FillRule) -> Option<Self> {
        let begins = |event: &PathEvent| matches!(event, PathEvent::Begin { .. });
        let contours = outline.iter().filter(begins).count();
        if contours < CROWD {
            return None;
        }
        let (mut start, mut fans) = (Point::zero(), vec![]);
        for event in outline {
            match event {
                PathEvent::Begin { at } => start = at,
                PathEvent::Line { from, to } if from != start => {
                    fans.push([start, from, to].map(Pos::from));
                }
                PathEvent::Line { .. } | PathEvent::End { .. } => {}
                _ => return None,
            }
        }
        let cloud = Cloud {
            outline: outline.clone(),
            contours,
            rule,
            cut: OnceLock::new(),
        };
        Some(Self {
            cloud: Some(cloud),
            ..Self::new(fans)
        })
    }

    fn cut(outline: &Outline, style: Style) -> Self {
        let mut buffers: VertexBuffers<Point, u16> = VertexBuffers::new();
        let result = match style {
            Style::Stroke(options) => StrokeTessellator::new().tessellate_path(
                outline,
                &options,
                &mut BuffersBuilder::new(&mut buffers, |v: StrokeVertex| v.position()),
            ),
            Style::Fill(rule) => FillTessellator::new().tessellate_path(
                outline,
                &FillOptions::default().with_fill_rule(rule),
                &mut BuffersBuilder::new(&mut buffers, |v: FillVertex| v.position()),
            ),
        };
        if result.is_err() {
            return Self::new(vec![]);
        }
        let corner = |i: u16| buffers.vertices[usize::from(i)].into();
        let triangles = buffers.indices.as_chunks::<3>().0;
        Self::new(triangles.iter().map(|t| t.map(corner)).collect())
    }

    pub fn fill(outline: &Outline, nonzero: bool) -> Self {
        if let Some(corners) = convex(outline) {
            return Self::convex(&corners);
        }
        let rule = if nonzero {
            FillRule::NonZero
        } else {
            FillRule::EvenOdd
        };
        Self::cloud(outline, rule).unwrap_or_else(|| Self::cut(outline, Style::Fill(rule)))
    }

    pub fn stroke(outline: &Outline, width: f32, round: bool) -> Self {
        let mut options = StrokeOptions::default().with_line_width(width);
        if round {
            options = options
                .with_line_cap(LineCap::Round)
                .with_line_join(LineJoin::Round);
        }
        Self::cut(outline, Style::Stroke(options))
    }

    pub fn polyline(points: impl IntoIterator<Item = Pos>, width: f32) -> Self {
        Self::polylines([points], width)
    }

    pub fn polylines(
        lines: impl IntoIterator<Item = impl IntoIterator<Item = Pos>>,
        width: f32,
    ) -> Self {
        let mut outline = Outline::svg_builder();
        for points in lines {
            for (i, p) in points.into_iter().enumerate() {
                if i == 0 {
                    outline.move_to(p.into());
                } else {
                    outline.line_to(p.into());
                }
            }
        }
        Self::stroke(&outline.build(), width, false)
    }

    pub fn line(a: Pos, b: Pos, width: f32) -> Self {
        let along = b - a;
        let length = along.magnitude() as f32;
        if length <= 0. {
            return Self::new(vec![]);
        }
        let side = point(-along.y, along.x) * (width * 0.5 / length);
        Self::convex(&[a + side, b + side, b - side, a - side])
    }

    pub fn convex(corners: &[Pos]) -> Self {
        let fan = corners.windows(2).skip(1);
        Self::new(fan.map(|pair| [corners[0], pair[0], pair[1]]).collect())
    }

    pub fn paint(&self, origin: Pos, color: impl Into<Background>, window: &mut Window) {
        self.paint_at(origin, 1., color, window);
    }

    fn paint_at(&self, origin: Pos, scale: f32, color: impl Into<Background>, window: &mut Window) {
        let place = |p: Pos| p * scale + origin;
        let bounds =
            Bounds::from_corners(place(self.bounds.origin), place(self.bounds.bottom_right()));
        if !bounds.intersects(&window.content_mask().bounds) {
            return;
        }
        let triangles = match &self.cloud {
            Some(Cloud {
                outline, rule, cut, ..
            }) => cut.get_or_init(|| Self::cut(outline, Style::Fill(*rule)).triangles),
            None => &self.triangles,
        };
        let Some([first, ..]) = triangles.first() else {
            return;
        };
        let mut path = Path::new(place(*first));
        let solid = point(0., 1.);
        for [a, b, c] in triangles {
            path.push_triangle((place(*a), place(*b), place(*c)), (solid, solid, solid));
        }
        window.paint_path(path, color);
    }
}

fn convex(outline: &Outline) -> Option<Vec<Pos>> {
    const FLAT: f32 = 0.05;
    let mut corners: Vec<Point> = vec![];
    for event in outline {
        match event {
            PathEvent::Begin { at } if corners.is_empty() => corners.push(at),
            PathEvent::Line { to, .. } => corners.push(to),
            PathEvent::End { .. } => {}
            _ => return None,
        }
    }
    let (mut left, mut right, mut changes) = (true, true, 0);
    for i in 0..corners.len() {
        let [a, b, c] = [i, i + 1, i + 2].map(|i| corners[i % corners.len()]);
        let height = (b - a).cross(c - b) / (c - a).length();
        left &= height > FLAT;
        right &= height < -FLAT;
        let up = |a: Point, b: Point| (b.y, b.x) > (a.y, a.x);
        changes += usize::from(up(a, b) != up(b, c));
    }
    ((left || right) && changes == 2).then(|| corners.into_iter().map(Pos::from).collect())
}

#[derive(Default)]
pub struct Shapes(Mutex<Vec<(Cut, Arc<Shape>)>>);

#[derive(Clone, Copy, PartialEq)]
pub struct Cut {
    pub width: f32,
    pub height: f32,
    pub stroke: bool,
}

pub struct Shape {
    mesh: Mesh,
    since: Instant,
    used: Mutex<Instant>,
    stills: Mutex<Vec<Still>>,
}

impl Shape {
    fn release(&self) {
        if !std::mem::take(&mut *self.stills.lock().unwrap()).is_empty() {
            EVICTED.store(true, Ordering::Relaxed);
        }
    }
}

impl Shapes {
    const KEPT: usize = 4;

    pub fn get(&self, cut: Cut, now: Instant, make: impl FnOnce() -> Mesh) -> Arc<Shape> {
        let mut shapes = self.0.lock().unwrap();
        if let Some((_, shape)) = shapes.iter().find(|(old, _)| *old == cut) {
            *shape.used.lock().unwrap() = now;
            return shape.clone();
        }
        if shapes.len() == Self::KEPT {
            shapes.remove(0).1.release();
        }
        let shape = Arc::new(Shape {
            mesh: make(),
            since: now,
            used: Mutex::new(now),
            stills: Mutex::default(),
        });
        shapes.push((cut, shape.clone()));
        shape
    }

    fn release_unused(&self, now: Instant) {
        for (_, shape) in &*self.0.lock().unwrap() {
            if now - *shape.used.lock().unwrap() > STILL * 10 {
                shape.release();
            }
        }
    }
}

pub struct Brush<'a> {
    origin: Pos,
    now: Instant,
    run: Vec<Stroke<'a>>,
}

struct Stroke<'a> {
    shapes: &'a Shapes,
    shape: Arc<Shape>,
    color: Hsla,
    still: bool,
}

impl<'a> Brush<'a> {
    const WORTH: f32 = 256.;

    pub fn new(origin: Pos) -> Self {
        Self {
            origin,
            now: Instant::now(),
            run: vec![],
        }
    }

    pub fn paint(
        &mut self,
        shapes: &'a Shapes,
        cut: Cut,
        color: Hsla,
        make: impl FnOnce() -> Mesh,
    ) {
        let shape = shapes.get(cut, self.now, make);
        let still = self.now - shape.since >= STILL || AT_REST.load(Ordering::Relaxed);
        self.run.push(Stroke {
            shapes,
            shape,
            color,
            still,
        });
    }

    pub fn lift(&mut self, window: &mut Window) {
        let run = std::mem::take(&mut self.run);
        if Self::crowded(&run, window.scale_factor()) && self.paint_picture(&run, window) {
            return;
        }
        for group in run.chunk_by(|a, b| a.still && b.still) {
            if group[0].still && self.paint_picture(group, window) {
                continue;
            }
            for Stroke { shape, color, .. } in group {
                shape.mesh.paint(self.origin, *color, window);
            }
            if !group[0].still {
                RESTLESS.set(true);
            }
        }
    }

    fn crowded(run: &[Stroke], scale: f32) -> bool {
        let area = |Stroke { shape, .. }: &Stroke| {
            let size = shape.mesh.bounds.size;
            f32::from(size.width) * f32::from(size.height) * scale * scale
        };
        let contours = |Stroke { shape, .. }: &Stroke| {
            let cloud = shape.mesh.cloud.as_ref();
            cloud.map_or(1, |cloud| cloud.contours)
        };
        let size: usize = run.iter().map(contours).sum();
        size >= CROWD && run.iter().map(area).sum::<f32>() <= size as f32 * Self::WORTH
    }

    fn paint_picture(&self, group: &[Stroke], window: &mut Window) -> bool {
        let first = &group[0].shape;
        let mask = window.content_mask().bounds;
        let on_show = |mesh: &Mesh| (mesh.bounds + self.origin).intersects(&mask);
        if !group.iter().any(|stroke| on_show(&stroke.shape.mesh)) {
            return true;
        }
        let spot = Spot::new(self.origin, window.scale_factor());
        let mut stills = first.stills.lock().unwrap();
        let shows = |still: &Still| {
            let members = still.members.iter().map(Weak::as_ptr);
            still.at == spot.at && members.eq(group.iter().map(|s| Arc::as_ptr(&s.shape)))
        };
        if !stills.iter().any(shows) {
            if stills.is_empty() {
                drop(stills);
                for stroke in group {
                    stroke.shapes.release_unused(self.now);
                }
                stills = first.stills.lock().unwrap();
            }
            stills.retain(Still::alive);
            if stills.len() < Still::VARIANTS {
                let shapes = group.iter().map(|s| (&s.shape, s.color));
                stills.extend(Still::new(spot.at, shapes));
            }
        }
        let still = stills.iter().find(|still| shows(still));
        still.inspect(|still| still.paint(spot, window)).is_some()
    }
}

#[derive(Clone)]
pub struct Group {
    origin: Pos,
    spot: Spot,
    shapes: Vec<(Arc<Shape>, Hsla)>,
}

impl Group {
    pub fn new(origin: Pos, scale: f32) -> Self {
        Self {
            origin,
            spot: Spot::new(origin, scale),
            shapes: vec![],
        }
    }

    pub fn push(&mut self, shape: Arc<Shape>, color: Hsla) {
        self.shapes.push((shape, color));
    }

    pub fn bounds(&self) -> Bounds<Pixels> {
        let bounds = self.shapes.iter().map(|(shape, _)| shape.mesh.bounds);
        bounds.reduce(|a, b| a.union(&b)).unwrap_or_default() + self.origin
    }

    pub fn paint(&self, corner: Pos, scale: f32, window: &mut Window) {
        for (shape, color) in &self.shapes {
            let origin = corner + self.origin * scale;
            shape.mesh.paint_at(origin, scale, *color, window);
        }
    }

    pub fn picture(&self) -> Option<Picture> {
        let shapes = self.shapes.iter().map(|(shape, color)| (shape, *color));
        let still = Still::new(self.spot.at, shapes)?;
        Some(Picture(still, self.spot.pixel))
    }
}

pub struct Picture(Still, [i64; 2]);

impl Picture {
    pub fn paint(&self, corner: Pos, window: &mut Window) {
        let Self(still, pixel) = self;
        let whole = |v: Pixels| (f32::from(v) * still.at.scale).round() as i64;
        let pixel = [pixel[0] + whole(corner.x), pixel[1] + whole(corner.y)];
        still.paint(
            Spot {
                pixel,
                at: still.at,
            },
            window,
        );
    }
}

pub const STILL: Duration = Duration::from_millis(400);

static AT_REST: AtomicBool = AtomicBool::new(false);

pub fn hold_still() {
    AT_REST.store(true, Ordering::Relaxed);
}

thread_local! {
    static RESTLESS: Cell<bool> = const { Cell::new(false) };
}

pub fn take_restless() -> bool {
    RESTLESS.take()
}

static DISCARDED: Mutex<Vec<Arc<RenderImage>>> = Mutex::new(vec![]);
static EVICTED: AtomicBool = AtomicBool::new(false);

pub fn take_discarded() -> (Vec<Arc<RenderImage>>, bool) {
    let images = std::mem::take(&mut *DISCARDED.lock().unwrap());
    (images, EVICTED.swap(false, Ordering::Relaxed))
}

#[derive(Clone, Copy)]
struct Spot {
    pixel: [i64; 2],
    at: Grain,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Grain {
    scale: f32,
    shift: [i64; 2],
}

impl Spot {
    fn new(origin: Pos, scale: f32) -> Self {
        const STEP: i64 = FINE / 32;
        let fine = [origin.x, origin.y]
            .map(|v| (f64::from(v) * f64::from(scale) * 32.).round() as i64 * STEP);
        Self {
            pixel: fine.map(|v| v.div_euclid(FINE)),
            at: Grain {
                scale,
                shift: fine.map(|v| v.rem_euclid(FINE)),
            },
        }
    }
}

const FINE: i64 = 256;
const SAMPLES: [[i64; 2]; 4] = [[96, 32], [224, 96], [32, 160], [160, 224]];

struct Still {
    members: Vec<Weak<Shape>>,
    at: Grain,
    corner: [i64; 2],
    image: Arc<RenderImage>,
}

static USED: AtomicUsize = AtomicUsize::new(0);

impl Still {
    const VARIANTS: usize = 8;
    const LONGEST: i64 = 2048;
    const BUDGET: usize = 32 << 20;

    fn new<'a>(
        at: Grain,
        shapes: impl Iterator<Item = (&'a Arc<Shape>, Hsla)> + Clone,
    ) -> Option<Self> {
        let members = shapes.clone().map(|(shape, _)| Arc::downgrade(shape));
        let members = members.collect();
        let shapes = shapes.map(|(shape, color)| (&shape.mesh, color));
        let place = |p: Pos| {
            let along = |v: Pixels, shift: i64| {
                (f64::from(v) * f64::from(at.scale) * FINE as f64).round() as i64 + shift
            };
            [along(p.x, at.shift[0]), along(p.y, at.shift[1])]
        };
        let bounds = shapes
            .clone()
            .filter(|(mesh, _)| !mesh.triangles.is_empty())
            .map(|(mesh, _)| mesh.bounds)
            .reduce(|a, b| a.union(&b))?;
        let min = place(bounds.origin).map(|v| v.div_euclid(FINE));
        let max = place(bounds.bottom_right()).map(|v| v.div_euclid(FINE) + 1);
        let [width, height] = [max[0] - min[0], max[1] - min[1]];
        if width.max(height) > Self::LONGEST {
            return None;
        }
        let area = (width * height) as usize;
        if USED.load(Ordering::Relaxed) + area > Self::BUDGET {
            return None;
        }
        let mut picture = vec![[0_f32; 4]; area];
        let mut clear = vec![];
        for (mesh, color) in shapes {
            let ink = gpui::Rgba::from(color);
            let [near, far] = [mesh.bounds.origin, mesh.bounds.bottom_right()].map(place);
            let center = |v: i64| (v + FINE / 2 - 1).div_euclid(FINE);
            let left = (center(near[0]) - min[0]).max(0);
            let top = (center(near[1]) - min[1]).max(0);
            let columns = (center(far[0]) - min[0]).min(width) - left;
            let rows = (center(far[1]) - min[1]).min(height) - top;
            if columns <= 0 || rows <= 0 {
                continue;
            }
            clear.clear();
            clear.resize((columns * rows) as usize, [1_f32; 4]);
            let corners = mesh.triangles.iter().map(|triangle| {
                triangle.map(|p| {
                    let [x, y] = place(p);
                    [x - (min[0] + left) * FINE, y - (min[1] + top) * FINE]
                })
            });
            if let Some(cloud) = &mesh.cloud {
                let mut winding = vec![[0_i32; 4]; clear.len()];
                for corners in corners {
                    let turn = turn(corners).signum() as i32;
                    cover(corners, columns, rows, |pixel, sample| {
                        winding[pixel][sample] += turn;
                    });
                }
                for (clear, winding) in clear.iter_mut().zip(winding) {
                    *clear = winding.map(|n| match cloud.rule {
                        FillRule::NonZero if n != 0 => 1. - ink.a,
                        FillRule::EvenOdd if n % 2 != 0 => 1. - ink.a,
                        _ => 1.,
                    });
                }
            } else {
                for corners in corners {
                    cover(corners, columns, rows, |pixel, sample| {
                        clear[pixel][sample] *= 1. - ink.a;
                    });
                }
            }
            for (row, clear) in clear.chunks_exact(columns as usize).enumerate() {
                let start = ((top + row as i64) * width + left) as usize;
                for (old, clear) in picture[start..].iter_mut().zip(clear) {
                    let alpha = 1. - clear.iter().sum::<f32>() / 4.;
                    if alpha > 0. {
                        let ink = [ink.r, ink.g, ink.b, 1.].map(|v| v * alpha);
                        for (old, new) in old.iter_mut().zip(ink) {
                            *old = new + *old * (1. - alpha);
                        }
                    }
                }
            }
        }
        let bytes = picture.into_iter().flat_map(|[r, g, b, a]| {
            let byte = |v: f32| (v * 255.).round() as u8;
            let color = |v: f32| if a > 0. { byte(v / a) } else { 0 };
            [color(b), color(g), color(r), byte(a)]
        });
        let pixels = image::RgbaImage::from_raw(width as u32, height as u32, bytes.collect())?;
        USED.fetch_add(area, Ordering::Relaxed);
        Some(Self {
            members,
            at,
            corner: min,
            image: Arc::new(RenderImage::new(vec![image::Frame::new(pixels)])),
        })
    }

    fn alive(&self) -> bool {
        self.members.iter().all(|shape| shape.strong_count() > 0)
    }

    fn paint(&self, spot: Spot, window: &mut Window) {
        let along = |v: f64| px((v / f64::from(self.at.scale)) as f32);
        let corner = |i: usize| along((spot.pixel[i] + self.corner[i]) as f64 + 0.25);
        let extent = self.image.size(0);
        let extent = extent.map(|n| along(f64::from(n.0) - 0.5));
        let bounds = Bounds::new(point(corner(0), corner(1)), extent);
        let _ = window.paint_image(bounds, Default::default(), self.image.clone(), 0, false);
    }
}

impl Drop for Still {
    fn drop(&mut self) {
        let size = self.image.size(0);
        let area = size.width.0 as usize * size.height.0 as usize;
        USED.fetch_sub(area, Ordering::Relaxed);
        DISCARDED.lock().unwrap().push(self.image.clone());
    }
}

fn turn([a, b, c]: [[i64; 2]; 3]) -> i64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

const NARROW: i64 = 12;

fn cover(
    mut triangle: [[i64; 2]; 3],
    width: i64,
    height: i64,
    mut visit: impl FnMut(usize, usize),
) {
    match turn(triangle).cmp(&0) {
        Side::Less => triangle.swap(1, 2),
        Side::Equal => return,
        Side::Greater => {}
    }
    let [a, b, c] = triangle;
    let rows = triangle.map(|p| p[1].div_euclid(FINE));
    let first = rows.into_iter().min().unwrap().max(0);
    let last = rows.into_iter().max().unwrap().min(height - 1);
    let columns = triangle.map(|p| p[0].div_euclid(FINE));
    let left = columns.into_iter().min().unwrap().max(0);
    let right = columns.into_iter().max().unwrap().min(width - 1);
    if right - left < NARROW {
        let (x, y) = (left * FINE, first * FINE);
        let [p, q, r] = [(a, b), (b, c), (c, a)].map(|(a, b)| {
            let owned = b[1] < a[1] || b[1] == a[1] && b[0] > a[0];
            let (across, down) = (a[1] - b[1], b[0] - a[0]);
            let rest = across * (x - a[0]) + down * (y - a[1]) - i64::from(!owned);
            let rest = SAMPLES.map(|[sx, sy]| rest + across * sx + down * sy);
            (rest, across * FINE, down * FINE)
        });
        for i in 0..SAMPLES.len() {
            let (mut p0, mut q0, mut r0) = (p.0[i], q.0[i], r.0[i]);
            for row in first..=last {
                let (mut p1, mut q1, mut r1) = (p0, q0, r0);
                for column in left..=right {
                    if p1 | q1 | r1 >= 0 {
                        visit((row * width + column) as usize, i);
                    }
                    (p1, q1, r1) = (p1 + p.1, q1 + q.1, r1 + r.1);
                }
                (p0, q0, r0) = (p0 + p.2, q0 + q.2, r0 + r.2);
            }
        }
        return;
    }
    for row in first..=last {
        for (i, [sx, sy]) in SAMPLES.into_iter().enumerate() {
            let y = row * FINE + sy;
            let (mut left, mut right) = (0, width - 1);
            for (a, b) in [(a, b), (b, c), (c, a)] {
                let owned = b[1] < a[1] || b[1] == a[1] && b[0] > a[0];
                let slope = (a[1] - b[1]) * FINE;
                let rest =
                    (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (sx - a[0]) - i64::from(!owned);
                match slope.cmp(&0) {
                    Side::Greater => left = left.max(-rest.div_euclid(slope)),
                    Side::Less => right = right.min(rest.div_euclid(-slope)),
                    Side::Equal if rest < 0 => right = -1,
                    Side::Equal => {}
                }
            }
            for column in left..=right {
                visit((row * width + column) as usize, i);
            }
        }
    }
}

impl PartialEq for Shapes {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::pos;

    fn area(mesh: &Mesh) -> f32 {
        let cross = |[a, b, c]: &[Pos; 3]| {
            let (u, v) = (*b - *a, *c - *a);
            (f32::from(u.x) * f32::from(v.y) - f32::from(u.y) * f32::from(v.x)).abs() / 2.
        };
        mesh.triangles.iter().map(cross).sum()
    }

    #[test]
    fn plain_shapes_cover_the_same_area_as_their_tessellation() {
        let (a, b) = (pos(3., 4.), pos(9., 12.));
        let line = Mesh::line(a, b, 1.5);
        let cut = Mesh::polyline([a, b], 1.5);
        assert!((area(&line) - 15.).abs() < 1e-3);
        assert!((area(&line) - area(&cut)).abs() < 1e-3);
        for (l, r) in [
            (line.bounds.origin, cut.bounds.origin),
            (line.bounds.bottom_right(), cut.bounds.bottom_right()),
        ] {
            assert!((l - r).magnitude() < 1e-3, "{l:?} {r:?}");
        }
        let corners = [
            pos(0., 0.),
            pos(4., 0.),
            pos(6., 3.),
            pos(4., 6.),
            pos(0., 6.),
        ];
        assert_eq!(area(&Mesh::convex(&corners)), 30.);
        assert!(Mesh::line(a, a, 2.).triangles.is_empty());
    }

    #[test]
    fn a_nonzero_fill_has_no_holes_where_an_outline_covers_itself() {
        let mut outline = Outline::builder();
        for x in [0., 2.] {
            outline.begin(Point::new(x, 0.));
            for (x, y) in [(x + 4., 0.), (x + 4., 4.), (x, 4.)] {
                outline.line_to(Point::new(x, y));
            }
            outline.close();
        }
        let outline = outline.build();
        assert!((area(&Mesh::fill(&outline, true)) - 24.).abs() < 1e-3);
        assert!((area(&Mesh::fill(&outline, false)) - 16.).abs() < 1e-3);
    }

    #[test]
    fn a_command_keeps_one_shape_for_each_size_on_show() {
        let shapes = Shapes::default();
        let cut = |width: usize| Cut {
            width: width as f32,
            height: 1.,
            stroke: false,
        };
        let make = || Mesh::line(pos(0., 0.), pos(1., 0.), 1.);
        let now = Instant::now();
        let first = shapes.get(cut(0), now, make);
        for width in 1..Shapes::KEPT {
            shapes.get(cut(width), now, make);
        }
        assert!(Arc::ptr_eq(
            &first,
            &shapes.get(cut(0), now, || unreachable!())
        ));
        shapes.get(cut(9), now, make);
        assert_eq!(shapes.0.lock().unwrap().len(), Shapes::KEPT);
        assert!(!Arc::ptr_eq(&first, &shapes.get(cut(0), now, make)));
    }

    #[test]
    fn shared_edges_belong_to_one_triangle() {
        for size in [1, 8] {
            let middle = [3 * size * FINE + 96, 3 * size * FINE + 32];
            let rim = [[0, 0], [1536, 32], [1700, 1500], [800, 1792], [96, 900]];
            let rim = rim.map(|p| p.map(|v| v * size));
            let side = 7 * size;
            let mut hits = vec![[0; 4]; (side * side) as usize];
            for i in 0..5 {
                let slice = [middle, rim[i], rim[(i + 1) % 5]];
                cover(slice, side, side, |pixel, sample| hits[pixel][sample] += 1);
            }
            assert_eq!(hits[(3 * size * side + 3 * size) as usize], [1; 4]);
            assert!(hits.iter().flatten().all(|n| *n <= 1));
            let samples = hits.iter().flatten().sum::<i64>() as f64;
            let doubled: i64 = (0..5)
                .map(|i| (rim[i], rim[(i + 1) % 5]))
                .map(|(a, b)| a[0] * b[1] - a[1] * b[0])
                .sum();
            let pixels = doubled as f64 / 2. / (FINE * FINE) as f64;
            let slack = 0.5 * size as f64;
            assert!((samples / 4. - pixels).abs() < slack, "{samples} {pixels}");
        }
    }

    #[test]
    fn a_picture_of_a_cloud_is_the_same_without_cutting_it() {
        let mut outline = Outline::svg_builder();
        for i in 0..CROWD {
            let (x, y) = (
                (i % 40) as f32 * 1.3,
                (i / 40) as f32 * 1.7 + (i % 3) as f32,
            );
            let mut corners = [(x, y), (x + 2., y), (x + 2., y + 2.), (x, y + 2.)];
            if i % 7 == 0 {
                corners.reverse();
            }
            outline.move_to(corners[0].into());
            for corner in &corners[1..] {
                outline.line_to((*corner).into());
            }
            outline.close();
        }
        let outline = outline.build();
        for (nonzero, rule) in [(true, FillRule::NonZero), (false, FillRule::EvenOdd)] {
            let pixels = |mesh: Mesh| {
                let shapes = Shapes::default();
                let cut = Cut {
                    width: 1.,
                    height: 1.,
                    stroke: false,
                };
                let shape = shapes.get(cut, Instant::now(), || mesh);
                let at = Spot::new(pos(0.3, 0.2), 1.25).at;
                let color = gpui::red().opacity(0.5);
                let still = Still::new(at, std::iter::once((&shape, color))).unwrap();
                still.image.as_bytes(0).unwrap().to_vec()
            };
            let cloud = Mesh::fill(&outline, nonzero);
            assert!(cloud.cloud.is_some());
            assert!(pixels(cloud) == pixels(Mesh::cut(&outline, Style::Fill(rule))));
        }
    }

    #[test]
    fn only_a_crowd_of_small_shapes_becomes_a_picture_at_once() {
        let shapes = Shapes::default();
        let run = |count: usize, side: f32| -> Vec<Stroke> {
            let cut = Cut {
                width: side,
                height: side,
                stroke: false,
            };
            let square =
                || Mesh::convex(&[(0., 0.), (side, 0.), (side, side)].map(|p| pos(p.0, p.1)));
            let shape = shapes.get(cut, Instant::now(), square);
            let stroke = || Stroke {
                shapes: &shapes,
                shape: shape.clone(),
                color: gpui::red(),
                still: false,
            };
            std::iter::repeat_with(stroke).take(count).collect()
        };
        assert!(Brush::crowded(&run(CROWD, 8.), 1.));
        assert!(!Brush::crowded(&run(CROWD - 1, 8.), 1.));
        assert!(!Brush::crowded(&run(CROWD, 40.), 1.));
        assert!(!Brush::crowded(&run(CROWD, 8.), 4.));
    }

    #[test]
    fn a_picture_has_the_edges_that_the_gpu_would_draw() {
        let square = || Mesh::convex(&[pos(1., 1.), pos(3., 1.), pos(3., 2.), pos(1., 2.)]);
        let shapes = Shapes::default();
        let cut = Cut {
            width: 1.,
            height: 1.,
            stroke: false,
        };
        let square = shapes.get(cut, Instant::now(), square);
        let red = gpui::red();
        let still = |x: f32, colors: &[Hsla]| {
            let spot = Spot::new(pos(x, 5.), 2.);
            let shapes = colors.iter().map(|color| (&square, *color));
            (spot, Still::new(spot.at, shapes).unwrap())
        };
        let pixels = |still: &Still| -> Vec<[u8; 4]> {
            let bytes = still.image.as_bytes(0).unwrap();
            bytes.as_chunks::<4>().0.to_vec()
        };
        let alpha = |still: &Still| -> Vec<u8> { pixels(still).iter().map(|p| p[3]).collect() };
        let (spot, whole) = still(20., &[red]);
        assert_eq!((spot.pixel, whole.corner), ([40, 10], [2, 2]));
        assert_eq!(pixels(&whole)[0], [0, 0, 255, 255]);
        let row = [255, 255, 255, 255, 0];
        assert_eq!(alpha(&whole), [row, row, [0; 5]].concat());
        assert_eq!(Spot::new(pos(19.999_998, 5.), 2.).pixel, [40, 10]);
        let (_, half) = still(20.25, &[red.opacity(0.5)]);
        let row = [64, 128, 128, 128, 0];
        assert_eq!(alpha(&half), [row, row, [0; 5]].concat());
        let (_, late) = still(20.4, &[red]);
        assert_eq!(alpha(&late)[..5], [0, 255, 255, 255, 191]);
        let (_, stack) = still(20.25, &[red, gpui::blue()]);
        assert_eq!(pixels(&stack)[0], [170, 0, 85, 191]);
        assert!(stack.alive());
        drop((square, shapes));
        assert!(!stack.alive());
    }

    #[test]
    fn a_print_shows_the_picture_of_a_live_card_wherever_it_lies() {
        let shapes = Shapes::default();
        let cut = Cut {
            width: 3.,
            height: 2.,
            stroke: false,
        };
        let line = || Mesh::line(pos(0.3, 0.2), pos(2.6, 1.7), 0.8);
        let line = shapes.get(cut, Instant::now(), line);
        for scale in [1., 1.25, 2.] {
            let origin = pos(7.37, 4.81);
            let mut group = Group::new(origin, scale);
            group.push(line.clone(), gpui::red());
            let Picture(print, pixel) = group.picture().unwrap();
            for corner in [[0, 0], [31, 9], [4_000, -3_001]] {
                let place = pos(corner[0] as f32 / scale, corner[1] as f32 / scale);
                let live = Spot::new(place + origin, scale);
                let shapes = std::iter::once((&line, gpui::red()));
                let still = Still::new(live.at, shapes).unwrap();
                assert_eq!(live.at, print.at);
                assert_eq!(live.pixel, [pixel[0] + corner[0], pixel[1] + corner[1]]);
                assert_eq!(still.corner, print.corner);
                assert_eq!(still.image.as_bytes(0), print.image.as_bytes(0));
            }
        }
    }
}
