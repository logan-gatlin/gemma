use gpui::{Hsla, RenderImage, Rgba};
use resvg::tiny_skia::{
    BlendMode, Color, FillRule, FilterQuality, GradientStop, LineCap, LineJoin, LinearGradient,
    Mask, Paint, Path, PathBuilder, Pixmap, PixmapPaint, Point, PremultipliedColorU8, Rect, Shader,
    SpreadMode, Stroke, Transform,
};
use std::{borrow::Cow, sync::LazyLock};

const LEGIBLE: f32 = 5.5;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Area {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn inset(self, by: f32) -> Self {
        Self::new(self.x + by, self.y + by, self.w - 2. * by, self.h - 2. * by)
    }

    pub fn right(self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(self) -> f32 {
        self.y + self.h
    }

    pub fn moved(self, x: f32, y: f32) -> Self {
        Self::new(self.x + x, self.y + y, self.w, self.h)
    }

    pub fn union(self, other: Self) -> Self {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        let (right, bottom) = (
            self.right().max(other.right()),
            self.bottom().max(other.bottom()),
        );
        Self::new(x, y, right - x, bottom - y)
    }

    pub fn meet(self, other: Self) -> Self {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        let (right, bottom) = (
            self.right().min(other.right()),
            self.bottom().min(other.bottom()),
        );
        Self::new(x, y, (right - x).max(0.), (bottom - y).max(0.))
    }

    pub fn holds(self, other: Self) -> bool {
        other.x >= self.x - 0.01
            && other.y >= self.y - 0.01
            && other.right() <= self.right() + 0.01
            && other.bottom() <= self.bottom() + 0.01
    }

    pub fn is_empty(self) -> bool {
        self.w <= 0. || self.h <= 0.
    }
}

#[derive(Clone, Copy)]
pub enum Fill {
    Flat(Rgba),
    Ramp(Rgba, Rgba, f32),
}

impl From<u32> for Fill {
    fn from(color: u32) -> Self {
        Self::Flat(gpui::rgb(color))
    }
}

impl From<Rgba> for Fill {
    fn from(color: Rgba) -> Self {
        Self::Flat(color)
    }
}

impl From<Hsla> for Fill {
    fn from(color: Hsla) -> Self {
        Self::Flat(color.into())
    }
}

pub fn ramp(from: u32, to: u32) -> Fill {
    Fill::Ramp(gpui::rgb(from), gpui::rgb(to), 180.)
}

impl Fill {
    pub fn fade(self, opacity: f32) -> Self {
        let fade = |mut color: Rgba| {
            color.a *= opacity;
            color
        };
        match self {
            Self::Flat(color) => Self::Flat(fade(color)),
            Self::Ramp(from, to, angle) => Self::Ramp(fade(from), fade(to), angle),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Side {
    Left,
    Middle,
    Right,
}

#[derive(Clone, Copy)]
pub struct Type {
    pub size: f32,
    pub weight: f32,
    pub color: Rgba,
    pub side: Side,
}

impl Type {
    pub fn new(size: f32, weight: f32, color: u32) -> Self {
        Self {
            size,
            weight,
            color: gpui::rgb(color),
            side: Side::Left,
        }
    }

    pub fn side(self, side: Side) -> Self {
        Self { side, ..self }
    }
}

fn color(rgba: Rgba) -> Color {
    let part = |v: f32| if v.is_finite() { v.clamp(0., 1.) } else { 0. };
    Color::from_rgba(part(rgba.r), part(rgba.g), part(rgba.b), part(rgba.a)).unwrap()
}

fn face(weight: f32) -> &'static ttf_parser::Face<'static> {
    static FACES: LazyLock<Vec<ttf_parser::Face<'static>>> = LazyLock::new(|| {
        let files = crate::fonts::all().into_iter().skip(1);
        files
            .filter_map(|file| match file {
                Cow::Borrowed(bytes) => ttf_parser::Face::parse(bytes, 0).ok(),
                Cow::Owned(_) => None,
            })
            .collect()
    });
    let index = if weight >= 600. {
        2
    } else if weight >= 500. {
        1
    } else {
        0
    };
    &FACES[index]
}

const LONGEST: usize = 400;

pub fn width(text: &str, size: f32, weight: f32) -> f32 {
    let face = face(weight);
    let units = text.chars().take(LONGEST).map(|c| {
        let glyph = face.glyph_index(c).unwrap_or_default();
        f32::from(face.glyph_hor_advance(glyph).unwrap_or_default())
    });
    units.sum::<f32>() * size / f32::from(face.units_per_em())
}

struct Outline<'a> {
    path: &'a mut PathBuilder,
    scale: f32,
    x: f32,
    y: f32,
}

impl Outline<'_> {
    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        (self.x + x * self.scale, self.y - y * self.scale)
    }
}

impl ttf_parser::OutlineBuilder for Outline<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.at(x, y);
        self.path.move_to(x, y);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.at(x, y);
        self.path.line_to(x, y);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let ((x1, y1), (x, y)) = (self.at(x1, y1), self.at(x, y));
        self.path.quad_to(x1, y1, x, y);
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let ((x1, y1), (x2, y2), (x, y)) = (self.at(x1, y1), self.at(x2, y2), self.at(x, y));
        self.path.cubic_to(x1, y1, x2, y2, x, y);
    }

    fn close(&mut self) {
        self.path.close();
    }
}

fn rounded(area: Area, radii: [f32; 4]) -> Option<Path> {
    const ARC: f32 = 0.447_715;
    if area.is_empty() {
        return None;
    }
    let most = area.w.min(area.h) / 2.;
    let [a, b, c, d] = radii.map(|r| r.clamp(0., most));
    let (left, top, right, bottom) = (area.x, area.y, area.right(), area.bottom());
    if a + b + c + d <= 0.01 {
        return Some(PathBuilder::from_rect(Rect::from_ltrb(
            left, top, right, bottom,
        )?));
    }
    let mut p = PathBuilder::new();
    p.move_to(left + a, top);
    p.line_to(right - b, top);
    p.cubic_to(right - b * ARC, top, right, top + b * ARC, right, top + b);
    p.line_to(right, bottom - c);
    let (x, y) = (right - c * ARC, bottom - c * ARC);
    p.cubic_to(right, y, x, bottom, right - c, bottom);
    p.line_to(left + d, bottom);
    let y = bottom - d * ARC;
    p.cubic_to(left + d * ARC, bottom, left, y, left, bottom - d);
    p.line_to(left, top + a);
    p.cubic_to(left, top + a * ARC, left + a * ARC, top, left + a, top);
    p.close();
    p.finish()
}

pub struct Ink {
    pub map: Pixmap,
    pub scale: f32,
    pub origin: (f32, f32),
    pub bare: bool,
    clip: Option<Area>,
    mask: Option<(Area, Mask)>,
}

impl Ink {
    pub fn new(width: u32, height: u32, scale: f32, origin: (f32, f32)) -> Option<Self> {
        Some(Self {
            map: Pixmap::new(width, height)?,
            scale,
            origin,
            bare: false,
            clip: None,
            mask: None,
        })
    }

    pub fn wash(&mut self, fill: u32) {
        self.map.fill(color(gpui::rgb(fill)));
    }

    pub fn clear(&mut self) {
        self.map.fill(Color::TRANSPARENT);
    }

    pub fn view(&self) -> Area {
        let at = |v: f32, origin: f32| (v - origin) / self.scale;
        let (w, h) = (self.map.width() as f32, self.map.height() as f32);
        let (x, y) = (at(0., self.origin.0), at(0., self.origin.1));
        Area::new(x, y, w / self.scale, h / self.scale)
    }

    pub fn within(&mut self, area: Area) -> Option<Area> {
        let area = self.clip.map_or(area, |clip| clip.meet(area));
        self.clip.replace(area)
    }

    pub fn clip(&mut self, clip: Option<Area>) {
        self.clip = clip;
    }

    fn turn(&self) -> Transform {
        let (x, y) = self.origin;
        Transform::from_row(self.scale, 0., 0., self.scale, x, y)
    }

    fn cut(&mut self, area: Area) -> Option<bool> {
        if area.meet(self.view()).is_empty() {
            return None;
        }
        let Some(clip) = self.clip else {
            return Some(false);
        };
        if clip.holds(area) {
            return Some(false);
        }
        if clip.meet(area).is_empty() {
            return None;
        }
        if self.mask.as_ref().is_none_or(|(old, _)| *old != clip) {
            let mut mask = match self.mask.take() {
                Some((_, mut mask)) => {
                    mask.data_mut().fill(0);
                    mask
                }
                None => Mask::new(self.map.width(), self.map.height())?,
            };
            let rect = Rect::from_xywh(clip.x, clip.y, clip.w, clip.h)?;
            let path = PathBuilder::from_rect(rect);
            mask.fill_path(&path, FillRule::Winding, true, self.turn());
            self.mask = Some((clip, mask));
        }
        Some(true)
    }

    fn paint(fill: Fill, area: Area) -> Paint<'static> {
        let shader = match fill {
            Fill::Flat(flat) => Shader::SolidColor(color(flat)),
            Fill::Ramp(from, to, angle) => {
                let (sin, cos) = angle.to_radians().sin_cos();
                let half = (area.w * sin).abs() + (area.h * cos).abs();
                let (dx, dy) = (sin * half / 2., -cos * half / 2.);
                let (x, y) = (area.x + area.w / 2., area.y + area.h / 2.);
                LinearGradient::new(
                    Point::from_xy(x - dx, y - dy),
                    Point::from_xy(x + dx, y + dy),
                    vec![
                        GradientStop::new(0., color(from)),
                        GradientStop::new(1., color(to)),
                    ],
                    SpreadMode::Pad,
                    Transform::identity(),
                )
                .unwrap_or(Shader::SolidColor(color(from)))
            }
        };
        Paint {
            shader,
            anti_alias: true,
            ..Paint::default()
        }
    }

    pub fn path(&mut self, path: &Path, fill: impl Into<Fill>, nonzero: bool) {
        let b = path.bounds();
        let area = Area::new(b.left(), b.top(), b.width(), b.height());
        let Some(cut) = self.cut(area.inset(-0.5)) else {
            return;
        };
        let rule = if nonzero {
            FillRule::Winding
        } else {
            FillRule::EvenOdd
        };
        let paint = Self::paint(fill.into(), area);
        let turn = self.turn();
        let mask = self.mask.as_ref().filter(|_| cut).map(|(_, mask)| mask);
        self.map.fill_path(path, &paint, rule, turn, mask);
    }

    pub fn line(&mut self, path: &Path, fill: impl Into<Fill>, width: f32, round: bool) {
        let b = path.bounds();
        let area = Area::new(b.left(), b.top(), b.width(), b.height());
        let Some(cut) = self.cut(area.inset(-width)) else {
            return;
        };
        let stroke = Stroke {
            width,
            line_cap: if round { LineCap::Round } else { LineCap::Butt },
            line_join: if round {
                LineJoin::Round
            } else {
                LineJoin::Miter
            },
            ..Stroke::default()
        };
        let paint = Self::paint(fill.into(), area);
        let turn = self.turn();
        let mask = self.mask.as_ref().filter(|_| cut).map(|(_, mask)| mask);
        self.map.stroke_path(path, &paint, &stroke, turn, mask);
    }

    pub fn rect(&mut self, area: Area, radius: f32, fill: impl Into<Fill>) {
        self.plate(area, [radius; 4], fill);
    }

    pub fn plate(&mut self, area: Area, radii: [f32; 4], fill: impl Into<Fill>) {
        if let Some(path) = rounded(area, radii) {
            self.path(&path, fill, true);
        }
    }

    pub fn frame(&mut self, area: Area, radius: f32, width: f32, fill: impl Into<Fill>) {
        if let Some(path) = rounded(area.inset(width / 2.), [radius - width / 2.; 4]) {
            self.line(&path, fill, width, false);
        }
    }

    pub fn disk(&mut self, x: f32, y: f32, radius: f32, fill: impl Into<Fill>) {
        let area = Area::new(x - radius, y - radius, 2. * radius, 2. * radius);
        self.rect(area, radius, fill);
    }

    pub fn shadow(&mut self, area: Area, radius: f32, blur: f32, shade: Rgba) {
        if blur * self.scale < 0.7 {
            return self.rect(area, radius, shade);
        }
        let steps = (blur * self.scale / 2.).ceil().clamp(2., 6.) as usize;
        let alpha = 1. - (1. - shade.a).max(0.001).powf(1. / steps as f32);
        for step in 0..steps {
            let out = blur * (0.75 - 1.5 * (step as f32 + 0.5) / steps as f32);
            let ring = area.inset(-out);
            self.rect(ring, (radius + out).max(0.), Rgba { a: alpha, ..shade });
        }
    }

    pub fn text(&mut self, text: &str, x: f32, baseline: f32, room: f32, style: Type) {
        if style.size * self.scale < LEGIBLE || room <= 0. {
            return;
        }
        let face = face(style.weight);
        let scale = style.size / f32::from(face.units_per_em());
        let advance = |c| {
            let glyph = face.glyph_index(c).unwrap_or_default();
            let units = face.glyph_hor_advance(glyph).unwrap_or_default();
            (glyph, f32::from(units) * scale)
        };
        let mut glyphs: Vec<_> = text.chars().take(LONGEST).map(advance).collect();
        let mut whole: f32 = glyphs.iter().map(|(_, width)| width).sum();
        if whole > room + 0.5 {
            let dots = advance('…');
            while whole + dots.1 > room
                && let Some((_, width)) = glyphs.pop()
            {
                whole -= width;
            }
            if glyphs.is_empty() {
                return;
            }
            glyphs.push(dots);
            whole += dots.1;
        }
        let mut x = match style.side {
            Side::Left => x,
            Side::Middle => x - whole / 2.,
            Side::Right => x - whole,
        };
        let mut path = PathBuilder::new();
        for (glyph, width) in glyphs {
            if glyph.0 == 0 {
                x += width;
                continue;
            }
            let mut outline = Outline {
                path: &mut path,
                scale,
                x,
                y: baseline,
            };
            face.outline_glyph(glyph, &mut outline);
            x += width;
        }
        if let Some(path) = path.finish() {
            self.path(&path, style.color, true);
        }
    }

    pub fn label(&mut self, text: &str, area: Area, style: Type) {
        let x = match style.side {
            Side::Left => area.x,
            Side::Middle => area.x + area.w / 2.,
            Side::Right => area.right(),
        };
        let baseline = area.y + area.h / 2. + style.size * 0.36;
        self.text(text, x, baseline, area.w, style);
    }

    pub fn image(&mut self, image: &RenderImage, area: Area, opacity: f32) {
        let size = image.size(0);
        let (w, h) = (size.width.0 as u32, size.height.0 as u32);
        let Some(bytes) = image.as_bytes(0) else {
            return;
        };
        let Some(cut) = self.cut(area) else { return };
        let fit = (area.w / w as f32).min(area.h / h as f32);
        let mut step = 1;
        while fit * self.scale * (step * 2) as f32 <= 1. && w.min(h) / (step * 2) > 0 {
            step *= 2;
        }
        let (columns, rows) = (w / step, h / step);
        let Some(mut map) = Pixmap::new(columns, rows) else {
            return;
        };
        for (i, pixel) in map.pixels_mut().iter_mut().enumerate() {
            let (x, y) = (i as u32 % columns * step, i as u32 / columns * step);
            let mut sum = [0u32; 4];
            for y in y..y + step {
                let start = (4 * (y * w + x)) as usize;
                for p in bytes[start..start + 4 * step as usize].as_chunks::<4>().0 {
                    let alpha = u32::from(p[3]);
                    for (sum, c) in sum.iter_mut().zip([p[2], p[1], p[0]]) {
                        *sum += u32::from(c) * alpha / 255;
                    }
                    sum[3] += alpha;
                }
            }
            let [r, g, b, a] = sum.map(|v| (v / (step * step)) as u8);
            *pixel = PremultipliedColorU8::from_rgba(r.min(a), g.min(a), b.min(a), a)
                .unwrap_or(PremultipliedColorU8::TRANSPARENT);
        }
        let fit = fit * step as f32;
        let x = area.x + (area.w - columns as f32 * fit) / 2.;
        let y = area.y + (area.h - rows as f32 * fit) / 2.;
        let turn = self.turn().pre_translate(x, y).pre_scale(fit, fit);
        let paint = PixmapPaint {
            opacity,
            blend_mode: BlendMode::SourceOver,
            quality: if fit * self.scale > 1.2 {
                FilterQuality::Bicubic
            } else {
                FilterQuality::Bilinear
            },
        };
        let mask = self.mask.as_ref().filter(|_| cut).map(|(_, mask)| mask);
        self.map.draw_pixmap(0, 0, map.as_ref(), &paint, turn, mask);
    }
}

impl Ink {
    pub fn wheel(&mut self, x: f32, y: f32, radius: f32) {
        let half = (radius * self.scale).ceil().clamp(1., 1024.);
        let side = 2 * half as u32;
        let area = Area::new(x - radius, y - radius, 2. * radius, 2. * radius);
        let (Some(cut), Some(mut map)) = (self.cut(area), Pixmap::new(side, side)) else {
            return;
        };
        for (i, pixel) in map.pixels_mut().iter_mut().enumerate() {
            let at = |v: u32| (f64::from(v) + 0.5 - f64::from(half)) / f64::from(half);
            let (x, y) = (at(i as u32 % side), at(i as u32 / side));
            let edge = ((1. - x.hypot(y)) * f64::from(half) + 0.5).clamp(0., 1.);
            let hue = crate::editor::controls::Hsv::at(x, y, 1.).rgb();
            let [r, g, b] = hue.map(|v| (v * edge * 255.).round() as u8);
            let alpha = (edge * 255.).round() as u8;
            *pixel =
                PremultipliedColorU8::from_rgba(r.min(alpha), g.min(alpha), b.min(alpha), alpha)
                    .unwrap_or(PremultipliedColorU8::TRANSPARENT);
        }
        let turn = self.turn().pre_translate(area.x, area.y);
        let fit = radius / half;
        let mask = self.mask.as_ref().filter(|_| cut).map(|(_, mask)| mask);
        let paint = PixmapPaint {
            quality: FilterQuality::Bilinear,
            ..PixmapPaint::default()
        };
        self.map
            .draw_pixmap(0, 0, map.as_ref(), &paint, turn.pre_scale(fit, fit), mask);
    }
}
