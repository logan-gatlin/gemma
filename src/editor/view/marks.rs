use super::*;
use gpui::{
    App, Background, BoxShadow, ContentMask, Corners, CutPath, Edges, FillOptions, FillRule, Hsla,
    LineCap, LineJoin, LineLayout, PaintQuad, PathBuilder, PathCurve, PathStyle, PathTile,
    RenderImage, ShapedLine, Stack, StackPart, Stencil, StrokeOptions, TextAlign,
    TransformationMatrix, Within, WrapBoundary,
};
use std::{
    cell::{Cell, OnceCell, RefCell},
    collections::HashMap,
    hash::{DefaultHasher, Hash as _, Hasher as _},
    iter,
    ops::{Range, RangeInclusive},
    rc::Weak,
    sync::Arc,
};
use svgtypes::SimplePathSegment as Segment;

#[derive(Clone, Copy, PartialEq)]
pub(in crate::editor) struct Pose {
    pub scale: f32,
    pub legend: f32,
    pub finest: f32,
}

impl Pose {
    pub(in crate::editor) const STILL: Self = Self {
        scale: 1.,
        legend: 1.,
        finest: 0.,
    };

    fn cut(self) -> f32 {
        self.scale.max(self.finest)
    }
}

#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Kind {
    Shadow,
    Plate,
    Shape,
    Text,
    Sprite,
    Fitted,
}

impl Kind {
    fn covers(self, above: Self) -> bool {
        match above {
            Self::Sprite => self >= Self::Text,
            Self::Fitted => true,
            _ => self > above,
        }
    }
}

pub(in crate::editor) struct Mark {
    bounds: Bounds<Pixels>,
    clip: Option<Bounds<Pixels>>,
    reach: Bounds<Pixels>,
    legend: bool,
    stamp: Stamp,
}

pub(in crate::editor) type Fit = Rc<dyn Fn(Bounds<Pixels>, f32) -> PaintQuad>;

#[derive(Clone, Copy)]
pub(in crate::editor) struct Step {
    pub length: Pixels,
    pub count: f32,
}

impl Step {
    pub(in crate::editor) fn rounds(self, scale: f32, pixels: f32) -> Pixels {
        let length = f32::from(self.length) * scale * pixels;
        px(self.count * length.round() / pixels)
    }
}

pub(in crate::editor) enum Stamp {
    Shadow(Corners<Pixels>, BoxShadow),
    Plate(Box<PaintQuad>, Option<Step>),
    Fitted(Fit, f32),
    Text(Line),
    Shape(Rc<Shape>, Cuts),
    Image(Arc<RenderImage>, Corners<Pixels>, f32),
    Symbol(&'static str, Hsla),
}

impl Stamp {
    fn kind(&self) -> Kind {
        match self {
            Self::Shadow(..) => Kind::Shadow,
            Self::Plate(..) => Kind::Plate,
            Self::Shape(..) => Kind::Shape,
            Self::Text(_) => Kind::Text,
            Self::Image(..) | Self::Symbol(..) => Kind::Sprite,
            Self::Fitted(..) => Kind::Fitted,
        }
    }

    fn reach(&self, bounds: Bounds<Pixels>) -> Bounds<Pixels> {
        match self {
            Self::Shadow(_, shadow) => {
                (bounds + shadow.offset).dilate(shadow.spread_radius + shadow.blur_radius * 3.)
            }
            Self::Text(line) => bounds.dilate(line.size * 0.3),
            Self::Shape(_, cuts) => cuts.reach + bounds.origin,
            _ => bounds,
        }
    }
}

pub(super) struct Digits {
    pub text: gpui::SharedString,
    pub run: gpui::TextRun,
    pub layout: Arc<LineLayout>,
}

pub(in crate::editor) struct Line {
    pub(super) digits: Option<Box<Digits>>,
    glyphs: Vec<(Pos, gpui::FontId, gpui::ShapedGlyph)>,
    size: Pixels,
    color: Hsla,
}

impl Line {
    pub(in crate::editor) fn new(
        line: &LineLayout,
        wraps: &[WrapBoundary],
        bounds: Bounds<Pixels>,
        height: Pixels,
        align: TextAlign,
        color: Hsla,
    ) -> Self {
        let top = (height - line.ascent - line.descent) / 2.;
        let baseline = point(px(0.), top + line.ascent);
        let mut wraps = wraps.iter().peekable();
        let start = |from: Pixels, wrap: Option<&&WrapBoundary>| {
            let end = wrap.map_or(line.width, |wrap| {
                line.runs[wrap.run_ix].glyphs[wrap.glyph_ix].position.x
            });
            let left = bounds.origin.x;
            match align {
                TextAlign::Left => left,
                TextAlign::Center => (left * 2. + bounds.size.width - (end - from)) / 2.,
                TextAlign::Right => left + bounds.size.width - (end - from),
            }
        };
        let mut at = point(start(px(0.), wraps.peek()), bounds.origin.y);
        let mut last = px(0.);
        let mut glyphs = vec![];
        for (run_ix, run) in line.runs.iter().enumerate() {
            for (glyph_ix, glyph) in run.glyphs.iter().enumerate() {
                at.x += glyph.position.x - last;
                last = glyph.position.x;
                if wraps
                    .next_if(|wrap| (wrap.run_ix, wrap.glyph_ix) == (run_ix, glyph_ix))
                    .is_some()
                {
                    at.x = start(last, wraps.peek());
                    at.y += height;
                }
                glyphs.push((at + baseline, run.font_id, glyph.clone()));
            }
        }
        Self {
            digits: None,
            glyphs,
            size: line.font_size,
            color,
        }
    }

    pub(in crate::editor) fn tinted(
        mut self,
        from: usize,
        tints: &[(Range<usize>, Hsla)],
        opacity: f32,
    ) -> Vec<Self> {
        let mut all: Vec<_> = tints
            .iter()
            .map(|(at, tint)| Self {
                digits: None,
                glyphs: self
                    .glyphs
                    .extract_if(.., |glyph| at.contains(&(from + glyph.2.index)))
                    .collect(),
                size: self.size,
                color: *tint,
            })
            .collect();
        all.push(self);
        all.retain(|line| !line.glyphs.is_empty());
        for line in &mut all {
            line.color = line.color.opacity(opacity);
        }
        all
    }
}

#[derive(PartialEq)]
pub(in crate::editor) enum Outline {
    Drawn(Arc<[Segment]>, [f32; 2]),
    Polygon(Vec<Pos>),
    Ribbon([Vec<Pos>; 2]),
    Bars(Vec<[Pos; 4]>),
    Within(Box<Outline>, Arc<[Pos]>),
}

impl Outline {
    fn weight(&self) -> usize {
        match self {
            Self::Drawn(outline, _) => size_of_val(&**outline),
            Self::Polygon(points) => size_of_val(points.as_slice()),
            Self::Ribbon(edges) => edges.iter().map(|edge| size_of_val(edge.as_slice())).sum(),
            Self::Bars(bars) => size_of_val(bars.as_slice()),
            Self::Within(shape, rim) => size_of::<Self>() + shape.weight() + size_of_val(&**rim),
        }
    }

    fn corners(&self, add: &mut impl FnMut(Pos)) {
        match self {
            Self::Drawn(outline, [sx, sy]) => {
                let mut add = |x: f64, y: f64| add(pos(x as f32 * sx, y as f32 * sy));
                for part in &**outline {
                    match *part {
                        Segment::MoveTo { x, y } | Segment::LineTo { x, y } => add(x, y),
                        Segment::CurveTo {
                            x1,
                            y1,
                            x2,
                            y2,
                            x,
                            y,
                        } => {
                            add(x1, y1);
                            add(x2, y2);
                            add(x, y);
                        }
                        Segment::Quadratic { x1, y1, x, y } => {
                            add(x1, y1);
                            add(x, y);
                        }
                        Segment::ClosePath => {}
                    }
                }
            }
            Self::Polygon(points) => points.iter().copied().for_each(add),
            Self::Ribbon(edges) => edges.iter().flatten().copied().for_each(add),
            Self::Bars(bars) => bars.iter().flatten().copied().for_each(add),
            Self::Within(outline, _) => outline.corners(add),
        }
    }

    fn follow(&self, path: &mut PathBuilder, scale: f32) {
        match self {
            Self::Drawn(outline, stretch) => {
                let [sx, sy] = stretch.map(|v| v * scale);
                let p = |x: f64, y: f64| pos(x as f32 * sx, y as f32 * sy);
                for part in &**outline {
                    match *part {
                        Segment::MoveTo { x, y } => path.move_to(p(x, y)),
                        Segment::LineTo { x, y } => path.line_to(p(x, y)),
                        Segment::CurveTo {
                            x1,
                            y1,
                            x2,
                            y2,
                            x,
                            y,
                        } => path.cubic_bezier_to(p(x, y), p(x1, y1), p(x2, y2)),
                        Segment::Quadratic { x1, y1, x, y } => path.curve_to(p(x, y), p(x1, y1)),
                        Segment::ClosePath => path.close(),
                    }
                }
            }
            Self::Polygon(points) => {
                let points: Vec<_> = points.iter().map(|at| *at * scale).collect();
                path.add_polygon(&points, true);
            }
            Self::Ribbon(edges) => {
                let place = |at: Pos| at * scale;
                path.move_to(place(edges[0][0]));
                for edge in edges {
                    path.line_to(place(edge[0]));
                    for [control, end] in edge[1..].as_chunks().0 {
                        path.curve_to(place(*end), place(*control));
                    }
                }
                path.close();
            }
            Self::Bars(bars) => {
                for bar in bars {
                    path.add_polygon(&bar.map(|at| at * scale), true);
                }
            }
            Self::Within(outline, _) => outline.follow(path, scale),
        }
    }
}

pub(in crate::editor) struct Shape {
    pub outline: Outline,
    pub stroke: Option<StrokeOptions>,
    pub nonzero: bool,
    pub color: Background,
}

pub(in crate::editor) fn stroke(width: f32) -> StrokeOptions {
    StrokeOptions {
        line_width: width,
        ..Default::default()
    }
}

impl Shape {
    fn alike(&self, other: &Self) -> bool {
        (self.nonzero, self.stroke) == (other.nonzero, other.stroke)
            && self.outline == other.outline
    }

    fn reach(&self) -> Bounds<Pixels> {
        let (mut low, mut high) = (point(px(f32::MAX), px(f32::MAX)), pos(f32::MIN, f32::MIN));
        let mut add = |at: Pos| {
            low = low.min(&at);
            high = high.max(&at);
        };
        self.outline.corners(&mut add);
        if low.x > high.x {
            return Bounds::default();
        }
        let width = self.stroke.map_or(0., |stroke| 2. * stroke.line_width);
        Bounds::from_corners(low, high).dilate(px(width))
    }

    fn cut(&self, scale: f32, pixels: f32) -> Option<gpui::PreparedPath> {
        let style = match self.stroke {
            Some(stroke) => {
                let line_width = stroke.line_width * scale;
                let fine = line_width * pixels < 0.5;
                PathStyle::Stroke(match stroke.line_cap {
                    LineCap::Round if fine => StrokeOptions {
                        line_width,
                        line_cap: LineCap::Square,
                        line_join: LineJoin::Bevel,
                        ..Default::default()
                    },
                    _ => StrokeOptions {
                        line_width,
                        ..stroke
                    },
                })
            }
            None if self.nonzero => PathStyle::Fill(FillOptions {
                fill_rule: FillRule::NonZero,
            }),
            None => PathStyle::Fill(FillOptions::default()),
        };
        let mut path = PathBuilder::default().with_style(style);
        self.outline.follow(&mut path, scale);
        let path = path.build().ok()?;
        let path = match &self.outline {
            Outline::Within(_, rim) => {
                path.within(&rim.iter().map(|at| *at * scale).collect::<Vec<_>>())
            }
            _ => path,
        };
        Some(path.prepare(pixels))
    }
}

type Key = [u32; 4];

thread_local! {
    static MADE: RefCell<HashMap<Key, Vec<Weak<Made>>>> = RefCell::default();
}

struct Made {
    shape: Rc<Shape>,
    key: Key,
    pixels: f32,
    scale: f32,
    fits: RangeInclusive<f32>,
    cut: Option<CutPath>,
}

impl Made {
    fn find(shape: &Shape, key: Key, fits: impl Fn(&Self) -> bool) -> Option<Rc<Self>> {
        MADE.with_borrow(|made| {
            let mut made = made.get(&key)?.iter().filter_map(Weak::upgrade);
            made.find(|made| fits(made) && made.shape.alike(shape))
        })
    }

    fn keep(self) -> Rc<Self> {
        let (key, made) = (self.key, Rc::new(self));
        MADE.with_borrow_mut(|all| all.entry(key).or_default().push(Rc::downgrade(&made)));
        made
    }
}

impl Drop for Made {
    fn drop(&mut self) {
        let _ = MADE.try_with(|made| {
            let mut made = made.borrow_mut();
            if let Some(alike) = made.get_mut(&self.key) {
                alike.retain(|made| made.strong_count() > 0);
                if alike.is_empty() {
                    made.remove(&self.key);
                }
            }
        });
    }
}

pub(in crate::editor) struct Cuts {
    reach: Bounds<Pixels>,
    key: Key,
    shown: Cell<bool>,
    last: RefCell<Option<Rc<Made>>>,
    older: RefCell<Vec<Rc<Made>>>,
}

impl Cuts {
    const FITS: [f32; 2] = [CutPath::LEAST_GROWTH, 2.];
    const OLDER: usize = 2;

    fn of(shape: &Shape) -> Self {
        let reach = shape.reach();
        let (origin, size) = (reach.origin, reach.size);
        let key = [origin.x, origin.y, size.width, size.height];
        let key = key.map(|v| f32::from(v).to_bits());
        Self {
            reach,
            key,
            shown: Cell::new(false),
            last: RefCell::new(Made::find(shape, key, |_| true)),
            older: RefCell::default(),
        }
    }

    fn phase(&self) -> f32 {
        let mut hasher = DefaultHasher::new();
        self.key.hash(&mut hasher);
        hasher.finish() as u16 as f32 / 65536.
    }

    fn step(&self, scale: f32) -> f32 {
        let [least, most] = Self::FITS.map(f32::log2);
        let step = (most - least) * 0.9;
        let place = (scale.log2() - (least + most) / 2.) / step;
        (((place - self.phase()).round() + self.phase()) * step).exp2()
    }

    fn fits(&self) -> [f32; 2] {
        let last = self.last.borrow();
        last.as_ref().map_or([f32::MAX, f32::MIN], |made| {
            [*made.fits.start(), *made.fits.end()]
        })
    }

    fn fit(&self, shape: &Rc<Shape>, scale: f32, pixels: f32, fixed: bool) -> bool {
        let shown = self.shown.replace(true);
        let fits = |made: &Made| {
            made.pixels == pixels && (made.scale == scale || !fixed && made.fits.contains(&scale))
        };
        let mut last = self.last.borrow_mut();
        if last.as_deref().is_some_and(fits) {
            return false;
        }
        let mut older = self.older.borrow_mut();
        let known = older.iter().position(|made| fits(made));
        let known = known.map(|at| older.remove(at));
        let known = known.or_else(|| Made::find(shape, self.key, fits));
        let made = known.unwrap_or_else(|| {
            let (scale, part) = if shown && !fixed {
                (self.step(scale), 1.)
            } else {
                (scale, self.phase() * 0.5 + 0.5)
            };
            self.make(shape, scale, pixels, part, shape.cut(scale, pixels))
        });
        older.extend(last.replace(made));
        if older.len() > Self::OLDER {
            older.remove(0);
        }
        true
    }

    fn make(
        &self,
        shape: &Rc<Shape>,
        scale: f32,
        pixels: f32,
        part: f32,
        cut: Option<gpui::PreparedPath>,
    ) -> Rc<Made> {
        let [least, most] = Self::FITS.map(|growth| scale * growth.powf(part));
        Made {
            shape: shape.clone(),
            key: self.key,
            pixels,
            scale,
            fits: least..=most,
            cut: cut.map(Into::into),
        }
        .keep()
    }

    fn weight(&self) -> usize {
        let (last, older) = (self.last.borrow(), self.older.borrow());
        let cuts = older.iter().chain(last.as_ref());
        let cuts = cuts.filter_map(|made| made.cut.as_ref());
        let weights = cuts.map(|cut| {
            let [tiles, curves] = cut.tiles.counts();
            tiles * size_of::<PathTile>() + curves * size_of::<PathCurve>()
        });
        weights.sum()
    }
}

struct Place {
    whole: Pos,
    part: Pos,
    scale: f32,
    pixels: f32,
}

impl Place {
    fn new(corner: Pos, scale: f32, pixels: f32) -> Self {
        let corner = corner * pixels;
        let whole = corner.map(|v| v.floor());
        Self {
            whole,
            part: corner - whole,
            scale: scale * pixels,
            pixels,
        }
    }

    fn at(&self, at: Pos) -> Pos {
        ((at * self.scale + self.part).map(fine) + self.whole) * (1. / self.pixels)
    }

    fn bounds(&self, bounds: Bounds<Pixels>) -> Bounds<Pixels> {
        let extent = |v: Pixels| fine(v * self.scale) * (1. / self.pixels);
        Bounds::new(self.at(bounds.origin), bounds.size.map(extent))
    }
}

fn fine(v: Pixels) -> Pixels {
    px((f32::from(v) * FINE + 0.5).floor() / FINE)
}

impl Mark {
    fn paint(&self, corner: Pos, pose: Pose, window: &mut Window, cx: &mut App) {
        let left = if self.legend { pose.legend } else { 1. };
        if left == 0. {
            return;
        }
        let pixels = window.scale_factor();
        let place = Place::new(corner, pose.scale, pixels);
        let mask = self.clip.map(|clip| ContentMask {
            bounds: place.bounds(clip),
        });
        let bounds = place.bounds(self.bounds);
        let scaled = |v: Pixels| v * pose.scale;
        window.with_content_mask(mask, |window| match &self.stamp {
            Stamp::Shadow(corners, shadow) => {
                let shadow = BoxShadow {
                    color: shadow.color.opacity(left),
                    offset: shadow.offset * pose.scale,
                    blur_radius: scaled(shadow.blur_radius),
                    spread_radius: scaled(shadow.spread_radius),
                    inset: shadow.inset,
                };
                window.paint_drop_shadows(bounds, corners.map(|v| scaled(*v)), &[shadow]);
            }
            Stamp::Plate(quad, step) => {
                let mut quad = PaintQuad {
                    bounds,
                    corner_radii: quad.corner_radii.map(|v| scaled(*v)),
                    background: quad.background.opacity(left),
                    border_widths: quad.border_widths.map(|v| scaled(*v)),
                    border_color: quad.border_color.opacity(left),
                    border_style: quad.border_style,
                };
                let Some(step) = step else {
                    return plate(quad, window);
                };
                let start = self.bounds.origin - point(step.length * step.count, px(0.));
                quad.bounds.origin.x = place.at(start).x + step.rounds(pose.scale, pixels);
                window.paint_quad(quad);
            }
            Stamp::Fitted(fit, opacity) => {
                let mut quad = fit(bounds, pose.scale);
                quad.background = quad.background.opacity(opacity * left);
                quad.border_color = quad.border_color.opacity(opacity * left);
                window.paint_quad(quad);
            }
            Stamp::Text(line) => {
                let size = scaled(line.size);
                let color = line.color.opacity(left);
                for (at, font, glyph) in &line.glyphs {
                    let at = place.at(*at);
                    let _ = if glyph.is_emoji {
                        window.paint_emoji(at, *font, glyph.id, size)
                    } else {
                        window.paint_glyph(at, *font, glyph.id, size, color)
                    };
                }
            }
            Stamp::Shape(shape, cuts) => {
                cuts.fit(shape, pose.cut(), pixels, window.isolated());
                if let Some(made) = &*cuts.last.borrow()
                    && let Some(cut) = &made.cut
                {
                    let color = shape.color.opacity(left);
                    window.paint_cut_path(cut, bounds.origin, pose.scale / made.scale, color);
                }
            }
            Stamp::Image(image, corners, opacity) => {
                let corners = corners.map(|v| scaled(*v));
                window.with_element_opacity(Some(*opacity), |window| {
                    let _ = window.paint_image(bounds, bounds, corners, image.clone(), 0, false);
                });
            }
            Stamp::Symbol(file, color) => {
                let whole = TransformationMatrix::default();
                let _ =
                    window.paint_svg(bounds, (*file).into(), None, whole, color.opacity(left), cx);
            }
        });
    }
}

const SMALL: f32 = 64.;
const FINE: f32 = 1024.;

pub(super) fn plate(mut quad: PaintQuad, window: &mut Window) {
    let side = quad.bounds.size.width.max(quad.bounds.size.height);
    let small = side * window.scale_factor() <= px(SMALL);
    if small && quad.border_widths == Edges::default() && quad.corner_radii != Corners::default() {
        quad.border_widths = Edges::all(side);
        quad.border_color = gpui::black().opacity(f32::MIN_POSITIVE);
    }
    window.paint_quad(quad);
}

struct Layer {
    marks: Vec<Mark>,
    reach: Bounds<Pixels>,
    top: Kind,
}

impl Layer {
    fn paint(&self, corner: Pos, pose: Pose, window: &mut Window, cx: &mut App) {
        window.paint_layer(|window| {
            for mark in &self.marks {
                mark.paint(corner, pose, window, cx);
            }
        });
    }
}

pub(super) struct Cutout {
    stencil: Rc<Stencil>,
    shapes: Vec<[usize; 2]>,
    rest: Vec<[usize; 2]>,
    fitted: bool,
    fits: Cell<(f32, [f32; 2])>,
}

#[derive(Default)]
pub(in crate::editor) struct Sheet {
    layers: Vec<Layer>,
    cutout: OnceCell<Cutout>,
    pile: OnceCell<Rc<Stack>>,
}

impl Sheet {
    pub(super) fn shapes(&self) -> impl Iterator<Item = (Pos, &Shape)> {
        self.layers
            .iter()
            .flat_map(|l| &l.marks)
            .filter_map(|mark| match &mark.stamp {
                Stamp::Shape(shape, _) => Some((mark.bounds.origin, &**shape)),
                _ => None,
            })
    }

    pub(in crate::editor) fn drawn(window: &mut Window, draw: impl FnOnce(&mut Pen)) -> Self {
        let mut sheet = Self::default();
        draw(&mut sheet.pen(None, false, 1., window));
        sheet
    }

    pub(in crate::editor) fn pen<'a>(
        &'a mut self,
        clip: Option<Bounds<Pixels>>,
        legend: bool,
        opacity: f32,
        window: &'a mut Window,
    ) -> Pen<'a> {
        Pen {
            sheet: self,
            clip,
            legend,
            opacity,
            window,
        }
    }

    pub(in crate::editor) fn add(
        &mut self,
        bounds: Bounds<Pixels>,
        clip: Option<Bounds<Pixels>>,
        legend: bool,
        stamp: Stamp,
    ) {
        let reach = stamp.reach(bounds);
        let reach = clip.map_or(reach, |clip| reach.intersect(&clip));
        if reach.is_empty() {
            return;
        }
        let kind = stamp.kind();
        let place = self.layers.iter().enumerate().rev().find_map(|(i, layer)| {
            let covers = layer.top.covers(kind);
            if i == 0 && !covers {
                return Some(0);
            }
            if !layer.reach.intersects(&reach) {
                return None;
            }
            let mut under = layer
                .marks
                .iter()
                .filter(|mark| mark.reach.intersects(&reach));
            if covers && under.clone().any(|mark| mark.stamp.kind().covers(kind)) {
                return Some(i + 1);
            }
            under.next().map(|_| i)
        });
        let place = place.unwrap_or(0);
        if place == self.layers.len() {
            self.layers.push(Layer {
                marks: vec![],
                reach,
                top: kind,
            });
        }
        let layer = &mut self.layers[place];
        layer.reach = layer.reach.union(&reach);
        if kind > layer.top {
            layer.top = kind;
        }
        layer.marks.push(Mark {
            bounds,
            clip,
            reach,
            legend,
            stamp,
        });
    }

    pub(in crate::editor) fn weight(&self) -> usize {
        let marks = self.layers.iter().flat_map(|layer| &layer.marks);
        let weights = marks.map(|mark| {
            size_of::<Mark>()
                + match &mark.stamp {
                    Stamp::Shape(shape, cuts) => {
                        size_of::<Shape>() + shape.outline.weight() + cuts.weight()
                    }
                    Stamp::Plate(..) => size_of::<PaintQuad>(),
                    Stamp::Text(line) => {
                        size_of_val(line.glyphs.as_slice())
                            + line
                                .digits
                                .as_ref()
                                .map_or(0, |digits| size_of::<Digits>() + digits.text.len())
                    }
                    Stamp::Image(image, ..) => (0..image.frame_count())
                        .filter_map(|i| image.as_bytes(i))
                        .map(<[u8]>::len)
                        .sum(),
                    _ => 0,
                }
        });
        let cut = self.cutout.get().map_or(0, |cut| {
            let stencil = &cut.stencil;
            size_of::<Stencil>()
                + size_of_val(stencil.quads.as_slice())
                + size_of_val(stencil.shadows.as_slice())
                + size_of_val(stencil.letters.as_slice())
                + size_of_val(stencil.paths.borrow().as_slice())
                + size_of_val(stencil.layers.as_slice())
                + size_of_val(stencil.glyphs.as_slice())
                + size_of_val(cut.shapes.as_slice())
                + size_of_val(cut.rest.as_slice())
        });
        size_of_val(self.layers.as_slice()) + weights.sum::<usize>() + cut
    }

    pub(super) fn rewrite(&mut self, before: &str, after: &str, window: &Window) -> Option<()> {
        let mut numbers = self
            .layers
            .iter_mut()
            .flat_map(|layer| &mut layer.marks)
            .filter_map(|mark| {
                let Stamp::Text(line) = &mut mark.stamp else {
                    return None;
                };
                Some((&mut line.glyphs, line.digits.as_mut()?))
            });
        let (glyphs, digits) = numbers.next()?;
        if numbers.next().is_some() || digits.text.as_ref() != before {
            return None;
        }
        let after = gpui::SharedString::from(after.to_owned());
        let old = &digits.layout;
        let next = window.text_system().layout_line(
            after.clone(),
            old.font_size,
            std::slice::from_ref(&digits.run),
            None,
        );
        let [run] = next.runs.as_slice() else {
            return None;
        };
        if next.width != old.width
            || next.ascent != old.ascent
            || next.descent != old.descent
            || glyphs.len() != run.glyphs.len()
            || !glyphs
                .iter()
                .zip(run.glyphs.iter())
                .all(|((_, font, old), new)| {
                    *font == run.font_id && old.position == new.position && old.index == new.index
                })
        {
            return None;
        }
        for ((_, _, glyph), fresh) in glyphs.iter_mut().zip(run.glyphs.iter()) {
            glyph.clone_from(fresh);
        }
        digits.text = after;
        digits.layout = next;
        self.cutout.take();
        self.pile.take();
        Some(())
    }

    pub(in crate::editor) fn reach(&self) -> Bounds<Pixels> {
        let reach = self.layers.iter().map(|layer| layer.reach);
        reach.reduce(|a, b| a.union(&b)).unwrap_or_default()
    }

    pub(in crate::editor) fn paint_once(
        &self,
        corner: Pos,
        pose: Pose,
        window: &mut Window,
        cx: &mut App,
    ) {
        for layer in &self.layers {
            layer.paint(corner, pose, window, cx);
        }
    }

    pub(in crate::editor) fn paint(
        &self,
        corner: Pos,
        pose: Pose,
        window: &mut Window,
        cx: &mut App,
    ) {
        paint(
            iter::once(self),
            self.reach(),
            &self.pile,
            (corner, pose),
            window,
            cx,
        );
    }

    pub(super) fn prepare<'a>(sheets: impl Iterator<Item = (&'a Sheet, f32)>, pixels: f32) {
        use rayon::prelude::*;

        let mut jobs = vec![];
        let mut shapes = vec![];
        for (sheet, scale) in sheets {
            for mark in sheet.layers.iter().flat_map(|layer| &layer.marks) {
                if let Stamp::Shape(shape, cuts) = &mark.stamp
                    && cuts.last.borrow().is_none()
                {
                    jobs.push((&**shape, scale));
                    shapes.push((cuts, shape, scale));
                }
            }
        }
        if jobs.len() < 8 {
            return;
        }
        let batch = jobs.len() / 4;
        let prepared: Vec<_> = jobs
            .into_par_iter()
            .with_min_len(batch)
            .map(|(shape, scale)| shape.cut(scale, pixels))
            .collect();
        for ((cuts, shape, scale), cut) in shapes.into_iter().zip(prepared) {
            let made = cuts.make(shape, scale, pixels, cuts.phase() * 0.5 + 0.5, cut);
            cuts.last.replace(Some(made));
        }
    }

    pub(super) fn fit(&self, scale: f32, window: &mut Window) -> &Cutout {
        let cutout = self.cutout(window);
        let pixels = window.scale_factor();
        let (known, [least, most]) = cutout.fits.get();
        if known == pixels && !window.isolated() && (least..=most).contains(&scale) {
            return cutout;
        }
        let mut fits = [0., f32::MAX];
        for (path, [layer, mark]) in cutout.shapes.iter().enumerate() {
            let Stamp::Shape(shape, cuts) = &self.layers[*layer].marks[*mark].stamp else {
                continue;
            };
            if cuts.fit(shape, scale, pixels, window.isolated())
                && let Some(made) = &*cuts.last.borrow()
            {
                let cut = made.cut.clone();
                cutout.stencil.cut(path, cut, made.scale * pixels);
            }
            let [least, most] = cuts.fits();
            fits = [fits[0].max(least), fits[1].min(most)];
        }
        cutout.fits.set((pixels, fits));
        cutout
    }

    fn cutout(&self, window: &mut Window) -> &Cutout {
        self.cutout.get_or_init(|| {
            let mut stencil = Stencil::default();
            let [mut shapes, mut rest] = [vec![], vec![]];
            for (place, layer) in self.layers.iter().enumerate() {
                for (number, mark) in layer.marks.iter().enumerate() {
                    let within = Within {
                        clip: mark.clip,
                        fades: mark.legend,
                    };
                    match &mark.stamp {
                        Stamp::Shadow(corners, shadow) if !shadow.inset => {
                            stencil.shadow(within, mark.bounds, *corners, shadow);
                        }
                        Stamp::Plate(quad, step) => {
                            let step = step.map(|step| (step.length, step.count));
                            stencil.quad(within, quad, step);
                        }
                        Stamp::Text(line) if line.glyphs.iter().all(|glyph| !glyph.2.is_emoji) => {
                            for (at, font, glyph) in &line.glyphs {
                                let letter = (*font, glyph.id, line.size);
                                stencil.letter(within, *at, letter, line.color, window);
                            }
                        }
                        Stamp::Shape(shape, cuts) => {
                            let path = stencil.path(within, mark.bounds.origin, shape.color);
                            if let Some(made) = &*cuts.last.borrow() {
                                stencil.cut(path, made.cut.clone(), made.scale * made.pixels);
                            }
                            shapes.push([place, number]);
                        }
                        _ => rest.push([place, number]),
                    }
                }
                stencil.end_layer();
            }
            let marks = self.layers.iter().flat_map(|layer| &layer.marks);
            Cutout {
                stencil: Rc::new(stencil),
                shapes,
                rest,
                fitted: marks
                    .into_iter()
                    .any(|mark| mark.stamp.kind() == Kind::Fitted),
                fits: Cell::new((0., [f32::MAX, f32::MIN])),
            }
        })
    }
}

pub(super) fn paint<'a>(
    sheets: impl Iterator<Item = &'a Sheet> + Clone,
    reach: Bounds<Pixels>,
    pile: &OnceCell<Rc<Stack>>,
    (corner, pose): (Pos, Pose),
    window: &mut Window,
    cx: &mut App,
) {
    let end = corner + reach.bottom_right() * pose.scale;
    let seen = Bounds::from_corners(corner + reach.origin * pose.scale, end);
    if !seen.intersects(&window.content_mask().bounds) {
        return;
    }
    if !window.places_stencils() {
        for sheet in sheets {
            sheet.paint_once(corner, pose, window, cx);
        }
        return;
    }
    for sheet in sheets.clone() {
        sheet.fit(pose.cut(), window);
    }
    let pile = pile.get_or_init(|| {
        let parts = sheets.clone().map(|sheet| {
            let Cutout {
                stencil, fitted, ..
            } = sheet.cutout(window);
            StackPart {
                stencil: stencil.clone(),
                reach: sheet.reach(),
                depth: stencil.layers.len() as u32 + u32::from(*fitted),
            }
        });
        Rc::new(Stack::new(parts))
    });
    let Some(cut) = window.paint_stack(pile, reach, corner, pose.scale, pose.legend) else {
        return;
    };
    for (part, sheet) in sheets.enumerate() {
        let Cutout { stencil, rest, .. } = sheet.cutout(window);
        for [layer, mark] in rest {
            let mark = &sheet.layers[*layer].marks[*mark];
            let layer = match mark.stamp {
                Stamp::Fitted(..) => stencil.layers.len(),
                _ => *layer,
            };
            window.on_layer(cut.order(part) + layer as u32, |window| {
                mark.paint(corner, pose, window, cx);
            });
        }
    }
}

pub(in crate::editor) struct Pen<'a> {
    pub window: &'a mut Window,
    sheet: &'a mut Sheet,
    clip: Option<Bounds<Pixels>>,
    legend: bool,
    opacity: f32,
}

impl Pen<'_> {
    pub(in crate::editor) fn within(&mut self, room: Bounds<Pixels>, draw: impl FnOnce(&mut Self)) {
        let clip = self.clip.map_or(room, |clip| clip.intersect(&room));
        let before = self.clip.replace(clip);
        draw(self);
        self.clip = before;
    }

    pub(in crate::editor) fn shadow(
        &mut self,
        bounds: Bounds<Pixels>,
        corners: impl Into<Corners<Pixels>>,
        mut shadow: BoxShadow,
    ) {
        shadow.color = shadow.color.opacity(self.opacity);
        let stamp = Stamp::Shadow(corners.into(), shadow);
        self.sheet.add(bounds, self.clip, self.legend, stamp);
    }

    pub(in crate::editor) fn quad(&mut self, mut quad: PaintQuad) {
        quad.background = quad.background.opacity(self.opacity);
        quad.border_color = quad.border_color.opacity(self.opacity);
        let (bounds, quad) = (quad.bounds, Box::new(quad));
        self.sheet
            .add(bounds, self.clip, self.legend, Stamp::Plate(quad, None));
    }

    pub(in crate::editor) fn shape(&mut self, corner: Pos, mut shape: Shape) {
        shape.color = shape.color.opacity(self.opacity);
        let bounds = Bounds::new(corner, Default::default());
        let cuts = Cuts::of(&shape);
        let stamp = Stamp::Shape(Rc::new(shape), cuts);
        self.sheet.add(bounds, self.clip, self.legend, stamp);
    }

    pub(in crate::editor) fn polygon(
        &mut self,
        corners: impl IntoIterator<Item = Pos>,
        color: impl Into<Background>,
    ) {
        self.plain(Outline::Polygon(corners.into_iter().collect()), color);
    }

    pub(in crate::editor) fn ribbon(&mut self, edges: [Vec<Pos>; 2], color: impl Into<Background>) {
        self.plain(Outline::Ribbon(edges), color);
    }

    fn plain(&mut self, outline: Outline, color: impl Into<Background>) {
        let shape = Shape {
            outline,
            stroke: None,
            nonzero: true,
            color: color.into(),
        };
        self.shape(Pos::default(), shape);
    }

    pub(in crate::editor) fn lines(
        &mut self,
        lines: impl IntoIterator<Item = [Pos; 2]>,
        width: f32,
        color: impl Into<Background>,
    ) {
        let bar = |[from, to]: [Pos; 2]| {
            let along = to - from;
            let length = f32::from(along.x).hypot(f32::from(along.y));
            let side = point(-along.y, along.x) * (0.5 * width / length);
            (length > 0.).then(|| [from + side, to + side, to - side, from - side])
        };
        self.plain(
            Outline::Bars(lines.into_iter().filter_map(bar).collect()),
            color,
        );
    }

    pub(in crate::editor) fn text(&mut self, line: ShapedLine, at: Pos, color: Hsla) {
        let height = line.ascent + line.descent;
        let room = Bounds::new(at, size(line.width, height));
        let color = color.opacity(self.opacity);
        let line = Line::new(&line, &[], room, height, TextAlign::Left, color);
        self.sheet
            .add(room, self.clip, self.legend, Stamp::Text(line));
    }

    pub(in crate::editor) fn image(&mut self, bounds: Bounds<Pixels>, image: Arc<RenderImage>) {
        let stamp = Stamp::Image(image, Corners::default(), 1.);
        self.sheet.add(bounds, self.clip, self.legend, stamp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(length: f32) -> Rc<Shape> {
        let bar = [(0., 0.), (length, 0.), (length, 1.), (0., 1.)];
        Rc::new(Shape {
            outline: Outline::Bars(vec![bar.map(|(x, y)| pos(x, y))]),
            stroke: None,
            nonzero: true,
            color: rgb(0).into(),
        })
    }

    #[test]
    fn a_shape_that_is_zoomed_in_and_out_is_cut_at_most_twice_each_time() {
        let shapes = (0..20).map(|length| bar(length as f32));
        let cuts: Vec<_> = shapes.map(|shape| (Cuts::of(&shape), shape)).collect();
        let zoom = |(cuts, shape): &(Cuts, Rc<Shape>)| {
            let steps = (0..=40).chain((0..40).rev());
            let anew = steps.filter(|step| {
                let scale = 2.3_f32.powf(*step as f32 / 40.);
                let anew = cuts.fit(shape, scale, 1., false);
                let made = cuts.last.borrow().as_ref().map(|made| made.scale);
                assert!(made.is_some_and(|made| (0.75..=2.).contains(&(scale / made))));
                anew
            });
            anew.count()
        };
        cuts.iter().for_each(|cuts| _ = zoom(cuts));
        assert!(cuts.iter().all(|cuts| zoom(cuts) <= 2));
    }

    #[test]
    fn equal_shapes_share_a_cut_that_goes_with_the_last_of_them() {
        let known = || MADE.with_borrow(|made| made.values().map(Vec::len).sum::<usize>());
        let cut = |shape: &Rc<Shape>, scale| {
            let cuts = Cuts::of(shape);
            cuts.fit(shape, scale, 1., false);
            cuts
        };
        let first = cut(&bar(3.), 1.);
        let second = cut(&bar(3.), 1.1);
        assert_eq!(known(), 1);
        let third = cut(&bar(4.), 1.);
        let fourth = cut(&bar(3.), 4.);
        assert_eq!(known(), 3);
        drop((first, third));
        assert_eq!(known(), 2);
        assert!(second.fit(&bar(3.), 4., 1., false));
        assert_eq!(known(), 2);
        drop((second, fourth));
        assert_eq!(known(), 0);
    }

    #[test]
    fn a_mark_shares_a_layer_unless_what_lies_under_it_would_come_out_on_top() {
        let at = |x: f32| Bounds::new(pos(x, 0.), size(px(10.), px(10.)));
        let plate = |bounds| Stamp::Plate(Box::new(fill(bounds, rgb(0))), None);
        let symbol = || Stamp::Symbol("list.svg", Hsla::default());
        let shadow = || Stamp::Shadow(Default::default(), instruments::shadow(1., 0., 0., 0));
        let mut sheet = Sheet::default();
        for (x, stamp) in [
            (0., plate(at(0.))),
            (0., symbol()),
            (0., plate(at(0.))),
            (0., plate(at(0.))),
            (100., shadow()),
            (100., symbol()),
            (100., symbol()),
        ] {
            sheet.add(at(x), None, false, stamp);
        }
        sheet.add(at(0.), Some(at(100.)), false, symbol());
        let layers = sheet.layers.iter().map(|layer| {
            let marks = layer.marks.iter();
            let marks = marks.map(|mark| (mark.bounds.origin.x, mark.stamp.kind() as u8));
            marks.collect::<Vec<_>>()
        });
        let (left, right) = (px(0.), px(100.));
        assert_eq!(
            layers.collect::<Vec<_>>(),
            [
                vec![(left, 1), (left, 4), (right, 0), (right, 4)],
                vec![(left, 1), (left, 1), (right, 4)],
            ]
        );
    }
}
