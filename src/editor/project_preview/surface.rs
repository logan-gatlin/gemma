use super::ink::{self, Area, Fill, Ink, Side, Type};
use crate::editor::{
    display::Display,
    layout::KeyRows,
    surface::{self, Align, Anchor, Command, Drawing, Primitive},
};
use gemma::Values;
use gpui::{
    AbsoluteLength, DefiniteLength, GridTemplateMinSize, Hsla, Length, Refineable, RenderImage,
    Rgba, Style, TextStyleRefinement, WhiteSpace,
};
use resvg::tiny_skia::{Path, PathBuilder};
use serde_json::Value;
use std::sync::Arc;
use svgtypes::SimplePathSegment as Segment;
use taffy::{AvailableSpace, NodeId, TaffyTree, prelude as css};

#[derive(Clone, Copy)]
pub struct Reading<'a> {
    pub display: &'a Display,
    pub config: &'a Values,
    pub live: bool,
}

pub fn written(value: &Value) -> Option<String> {
    match value {
        Value::Null => None,
        Value::String(text) => {
            let line = text.lines().next().unwrap_or_default();
            Some(line.chars().take(200).collect())
        }
        Value::Bool(on) => Some(if *on { "On" } else { "Off" }.into()),
        Value::Number(number) => number.as_f64().map(number_text),
        Value::Array(items) => {
            let items: Vec<_> = items.iter().take(4).filter_map(written).collect();
            (!items.is_empty()).then(|| items.join(", "))
        }
        Value::Object(_) => None,
    }
}

pub fn number_text(n: f64) -> String {
    if n != 0. && (n.abs() >= 1e6 || n.abs() < 1e-3) {
        return format!("{n:.2e}");
    }
    let text = format!("{n:.3}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

impl Reading<'_> {
    pub fn text(&self, source: &crate::editor::display::Source) -> Option<String> {
        use crate::editor::display::Source;
        if !self.live {
            return match source {
                Source::Config(key) => self.config.get(key).and_then(written),
                _ => None,
            };
        }
        let id = source.id();
        let numeric = self.display.numeric.get(&id);
        let reading = numeric.or_else(|| self.display.readouts.get(&id));
        reading.filter(|text| *text != "null").cloned()
    }
}

#[derive(Clone)]
struct Words {
    size: f32,
    weight: f32,
    color: Rgba,
    align: gpui::TextAlign,
    line: DefiniteLength,
    wraps: bool,
}

fn pixels(length: AbsoluteLength) -> f32 {
    length.to_pixels(gpui::px(16.)).into()
}

impl Words {
    fn new() -> Self {
        Self {
            size: 13.,
            weight: 400.,
            color: gpui::rgb(0x292e32),
            align: gpui::TextAlign::Left,
            line: gpui::phi(),
            wraps: true,
        }
    }

    fn refine(&mut self, style: &TextStyleRefinement) {
        if let Some(size) = style.font_size {
            self.size = pixels(size);
        }
        if let Some(weight) = style.font_weight {
            self.weight = weight.0;
        }
        if let Some(color) = style.color {
            self.color = color.into();
        }
        if let Some(align) = style.text_align {
            self.align = align;
        }
        if let Some(line) = style.line_height {
            self.line = line;
        }
        if let Some(space) = style.white_space {
            self.wraps = space == WhiteSpace::Normal;
        }
    }

    fn height(&self) -> f32 {
        match self.line {
            DefiniteLength::Absolute(length) => pixels(length),
            DefiniteLength::Fraction(share) => share * self.size,
        }
    }

    fn lines(&self, text: &str, room: Option<f32>) -> Vec<String> {
        let mut lines = vec![];
        for line in text.lines().take(24) {
            let room = room.filter(|_| self.wraps);
            if room.is_none_or(|room| ink::width(line, self.size, self.weight) <= room + 0.5) {
                lines.push(line.to_owned());
                continue;
            }
            let mut now = String::new();
            for word in line.split_inclusive(' ').take(200) {
                let longer = format!("{now}{word}");
                let wide = ink::width(longer.trim_end(), self.size, self.weight);
                if !now.is_empty() && wide > room.unwrap() + 0.5 {
                    lines.push(std::mem::replace(&mut now, word.to_owned()));
                } else {
                    now = longer;
                }
            }
            lines.push(now);
        }
        lines
    }
}

enum Matter<'a> {
    Box(Vec<Laid<'a>>),
    Text(String, Words),
    Image(&'a RenderImage),
    Scene(&'a Drawing, Words),
}

struct Laid<'a> {
    id: NodeId,
    style: Box<Style>,
    anchors: &'a [Anchor],
    matter: Matter<'a>,
}

fn length(value: AbsoluteLength) -> css::LengthPercentage {
    css::LengthPercentage::length(pixels(value))
}

fn definite(value: DefiniteLength) -> css::LengthPercentage {
    match value {
        DefiniteLength::Absolute(value) => length(value),
        DefiniteLength::Fraction(share) => css::LengthPercentage::percent(share),
    }
}

fn dimension(value: Length) -> css::Dimension {
    match value {
        Length::Auto => css::Dimension::auto(),
        Length::Definite(value) => definite(value).into(),
    }
}

fn flexible(value: Length) -> css::LengthPercentageAuto {
    match value {
        Length::Auto => css::LengthPercentageAuto::auto(),
        Length::Definite(value) => definite(value).into(),
    }
}

fn edges<T: Clone + std::fmt::Debug + Default + PartialEq, U>(
    edges: &gpui::Edges<T>,
    f: impl Fn(T) -> U,
) -> css::Rect<U> {
    css::Rect {
        left: f(edges.left.clone()),
        right: f(edges.right.clone()),
        top: f(edges.top.clone()),
        bottom: f(edges.bottom.clone()),
    }
}

fn extent<T>(size: &gpui::Size<Length>, f: impl Fn(Length) -> T) -> css::Size<T> {
    css::Size {
        width: f(size.width),
        height: f(size.height),
    }
}

fn boxed(style: &Style) -> css::Style {
    use css::{fr, minmax, repeat};
    let tracks = |grid: Option<gpui::GridTemplate>| {
        let track = |min_size| match min_size {
            GridTemplateMinSize::Zero => minmax(css::length(0_f32), fr(1_f32)),
            GridTemplateMinSize::MinContent => minmax(css::min_content(), fr(1_f32)),
            GridTemplateMinSize::MaxContent => minmax(css::length(0_f32), css::max_content()),
        };
        let repeated = |grid: gpui::GridTemplate| repeat(grid.repeat, vec![track(grid.min_size)]);
        grid.map(repeated).into_iter().collect()
    };
    let place = |range: &std::ops::Range<gpui::GridPlacement>| css::Line {
        start: range.start.into(),
        end: range.end.into(),
    };
    css::Style {
        display: style.display.into(),
        overflow: taffy::Point {
            x: style.overflow.x.into(),
            y: style.overflow.y.into(),
        },
        position: style.position.into(),
        inset: edges(&style.inset, flexible),
        size: extent(&style.size, dimension),
        min_size: extent(&style.min_size, flexible),
        max_size: extent(&style.max_size, flexible),
        aspect_ratio: style.aspect_ratio,
        margin: edges(&style.margin, flexible),
        padding: edges(&style.padding, definite),
        border: edges(&style.border_widths, length),
        align_items: style.align_items.map(Into::into).unwrap_or_default(),
        align_self: style.align_self.map(Into::into),
        align_content: style.align_content.map(Into::into).unwrap_or_default(),
        justify_content: style.justify_content.map(Into::into).unwrap_or_default(),
        gap: css::Size {
            width: definite(style.gap.width),
            height: definite(style.gap.height),
        },
        flex_direction: style.flex_direction.into(),
        flex_wrap: style.flex_wrap.into(),
        flex_basis: dimension(style.flex_basis),
        flex_grow: style.flex_grow,
        flex_shrink: style.flex_shrink,
        grid_template_rows: tracks(style.grid_rows),
        grid_template_columns: tracks(style.grid_cols),
        grid_row: style
            .grid_location
            .as_ref()
            .map(|at| place(&at.row))
            .unwrap_or_default(),
        grid_column: style
            .grid_location
            .as_ref()
            .map(|at| place(&at.column))
            .unwrap_or_default(),
        ..css::Style::default()
    }
}

#[derive(Clone, Copy)]
pub struct Glass {
    pub area: Area,
}

pub struct Tree<'a> {
    nodes: TaffyTree<(String, Words)>,
    root: Laid<'a>,
    size: (f32, f32),
}

struct Builder<'a> {
    nodes: TaffyTree<(String, Words)>,
    reading: Reading<'a>,
}

fn full() -> css::Size<css::Dimension> {
    css::Size {
        width: css::Dimension::percent(1.),
        height: css::Dimension::percent(1.),
    }
}

impl<'a> Builder<'a> {
    fn leaf(&mut self, style: css::Style, matter: Matter<'a>) -> Option<Laid<'a>> {
        Some(Laid {
            id: self.nodes.new_leaf(style).ok()?,
            style: Box::default(),
            anchors: &[],
            matter,
        })
    }

    fn words(&mut self, text: String, words: &Words) -> Option<Laid<'a>> {
        let context = (text.clone(), words.clone());
        let id = self
            .nodes
            .new_leaf_with_context(css::Style::default(), context);
        Some(Laid {
            id: id.ok()?,
            style: Box::default(),
            anchors: &[],
            matter: Matter::Text(text, words.clone()),
        })
    }

    fn element(&mut self, part: &'a Primitive, root: bool, around: &Words) -> Option<Laid<'a>> {
        let mut own = (*part.style.0).clone();
        if root {
            own.size.width.get_or_insert(gpui::relative(1.).into());
            own.size.height.get_or_insert(gpui::relative(1.).into());
        }
        let mut style = Style::default();
        style.refine(&own);
        let mut words = around.clone();
        words.refine(&style.text);
        let mut parts = vec![];
        if let Some(text) = &part.text {
            parts.push(self.words(text.clone(), &words)?);
        }
        if let Some(source) = &part.source {
            let text = self.reading.text(source).unwrap_or_else(|| "—".into());
            parts.push(self.words(text, &words)?);
        }
        if let Some(image) = &part.image {
            let style = css::Style {
                size: full(),
                ..css::Style::default()
            };
            parts.push(self.leaf(style, Matter::Image(&image.texture))?);
        }
        if let Some(canvas) = &part.canvas {
            let zero = css::LengthPercentageAuto::length(0.);
            let style = css::Style {
                position: css::Position::Absolute,
                size: full(),
                inset: css::Rect {
                    left: zero,
                    right: zero,
                    top: zero,
                    bottom: zero,
                },
                ..css::Style::default()
            };
            parts.push(self.leaf(style, Matter::Scene(canvas, words.clone()))?);
        }
        for child in &part.children {
            parts.push(self.element(child, false, &words)?);
        }
        let ids: Vec<_> = parts.iter().map(|part| part.id).collect();
        Some(Laid {
            id: self.nodes.new_with_children(boxed(&style), &ids).ok()?,
            style: Box::new(style),
            anchors: &part.anchors,
            matter: Matter::Box(parts),
        })
    }

    fn group(&mut self, style: css::Style, parts: Vec<Laid<'a>>) -> Option<Laid<'a>> {
        let ids: Vec<_> = parts.iter().map(|part| part.id).collect();
        Some(Laid {
            id: self.nodes.new_with_children(style, &ids).ok()?,
            style: Box::default(),
            anchors: &[],
            matter: Matter::Box(parts),
        })
    }
}

impl<'a> Tree<'a> {
    pub fn new(
        root: &'a Primitive,
        keys: Option<&KeyRows>,
        (w, h): (f32, f32),
        reading: Reading<'a>,
    ) -> Option<Self> {
        let mut builder = Builder {
            nodes: TaffyTree::new(),
            reading,
        };
        builder.nodes.enable_rounding();
        let words = Words::new();
        let gap = |keys: &KeyRows, down| {
            let gap = css::LengthPercentage::length(keys.gap.into());
            let none = css::LengthPercentage::length(0.);
            css::Size {
                width: if down { none } else { gap },
                height: if down { gap } else { none },
            }
        };
        let mut parts = vec![];
        for (keys, bed) in keys.iter().flat_map(|keys| keys.beds().map(|b| (*keys, b))) {
            let mut rows = vec![];
            for row in root.children.get(bed.keys.clone())?.chunks(bed.columns) {
                let row: Option<Vec<_>> = row
                    .iter()
                    .map(|key| builder.element(key, false, &words))
                    .collect();
                let style = css::Style {
                    size: css::Size {
                        width: css::Dimension::percent(1.),
                        height: css::Dimension::auto(),
                    },
                    flex_grow: 1.,
                    flex_basis: css::Dimension::length(0.),
                    gap: gap(keys, false),
                    align_items: css::AlignItems::CENTER,
                    ..css::Style::default()
                };
                rows.push(builder.group(style, row?)?);
            }
            let mut style = Style::default();
            style.refine(&root.style.0);
            let place = css::Style {
                size: css::Size {
                    width: css::Dimension::length(bed.width.into()),
                    height: css::Dimension::length(bed.height.into()),
                },
                flex_shrink: 0.,
                flex_direction: css::FlexDirection::Column,
                ..boxed(&style)
            };
            let mut bed = builder.group(place, rows)?;
            bed.style = Box::new(style);
            parts.push(bed);
        }
        let mut slot = css::Style {
            flex_direction: css::FlexDirection::Column,
            size: css::Size {
                width: css::Dimension::length(w),
                height: css::Dimension::length(h),
            },
            ..css::Style::default()
        };
        match keys {
            Some(keys) => slot.gap = gap(keys, true),
            None => parts.push(builder.element(root, true, &words)?),
        }
        let root = builder.group(slot, parts)?;
        let mut nodes = builder.nodes;
        let room = css::Size {
            width: AvailableSpace::Definite(w),
            height: AvailableSpace::Definite(h),
        };
        let measure = |inputs, _, words: Option<&mut (String, Words)>, style: &css::Style| {
            let size = |known: css::Size<Option<f32>>, room: css::Size<AvailableSpace>| {
                let Some((text, words)) = words else {
                    return css::Size::ZERO;
                };
                let room = known.width.or(match room.width {
                    AvailableSpace::Definite(width) => Some(width),
                    _ => None,
                });
                let lines = words.lines(text, room);
                let width = |line: &String| ink::width(line.trim_end(), words.size, words.weight);
                css::Size {
                    width: lines.iter().map(width).fold(0., f32::max).ceil(),
                    height: words.height() * lines.len().max(1) as f32,
                }
            };
            taffy::compute_leaf_layout(inputs, style, |_, _| 0., size)
        };
        nodes
            .compute_layout_with_measure(root.id, room, measure)
            .ok()?;
        Some(Self {
            nodes,
            root,
            size: (w, h),
        })
    }

    fn place(&self, part: &Laid, x: f32, y: f32) -> Area {
        let layout = self.nodes.layout(part.id).copied().unwrap_or_default();
        let (at, size) = (layout.location, layout.size);
        Area::new(x + at.x, y + at.y, size.width, size.height)
    }

    pub fn anchors(&self) -> Vec<(Anchor, f32)> {
        fn visit(tree: &Tree, part: &Laid, x: f32, y: f32, out: &mut Vec<(Anchor, f32)>) {
            let area = tree.place(part, x, y);
            for anchor in part.anchors {
                out.push((anchor.clone(), area.y + area.h * anchor.at.unwrap_or(0.5)));
            }
            if let Matter::Box(parts) = &part.matter {
                for part in parts {
                    visit(tree, part, area.x, area.y, out);
                }
            }
        }
        let mut out = vec![];
        visit(self, &self.root, 0., 0., &mut out);
        out
    }

    pub fn paint(&self, ink: &mut Ink, x: f32, y: f32, opacity: f32) {
        let before = ink.within(Area::new(x, y, self.size.0, self.size.1));
        self.part(&self.root, ink, x, y, opacity);
        ink.clip(before);
    }

    pub fn glasses(&self) -> Vec<Glass> {
        fn visit(tree: &Tree, part: &Laid, x: f32, y: f32, out: &mut Vec<Glass>) {
            let area = tree.place(part, x, y);
            match &part.matter {
                Matter::Box(parts) => {
                    for part in parts {
                        visit(tree, part, area.x, area.y, out);
                    }
                }
                Matter::Image(image) => {
                    let size = image.size(0);
                    let (w, h) = (size.width.0 as f32, size.height.0 as f32);
                    let fit = (area.w / w).min(area.h / h);
                    let (w, h) = (w * fit, h * fit);
                    let (x, y) = (area.x + (area.w - w) / 2., area.y + (area.h - h) / 2.);
                    out.push(Glass {
                        area: Area::new(x, y, w, h),
                    });
                }
                Matter::Scene(scene, _) => {
                    let (sx, sy) = (area.w / scene.width, area.h / scene.height);
                    out.extend(scene.commands.iter().filter_map(|command| {
                        match &**command {
                            Command::Rect {
                                x,
                                y,
                                width,
                                height,
                                fill: Some(surface::Fill::Solid(fill)),
                                ..
                            } if same(*fill, PAPER) => Some(Glass {
                                area: Area::new(x * sx, y * sy, width * sx, height * sy)
                                    .moved(area.x, area.y),
                            }),
                            _ => None,
                        }
                    }));
                }
                Matter::Text(..) => {}
            }
        }
        let mut out = vec![];
        visit(self, &self.root, 0., 0., &mut out);
        out
    }

    fn part(&self, part: &Laid, ink: &mut Ink, x: f32, y: f32, opacity: f32) {
        let style = &part.style;
        if style.visibility == gpui::Visibility::Hidden || style.display == gpui::Display::None {
            return;
        }
        let area = self.place(part, x, y);
        let opacity = opacity * style.opacity.unwrap_or(1.);
        let radii = &style.corner_radii;
        let radii = [
            radii.top_left,
            radii.top_right,
            radii.bottom_right,
            radii.bottom_left,
        ]
        .map(pixels);
        for shadow in &style.box_shadow {
            let mut shade = Rgba::from(shadow.color);
            shade.a *= opacity;
            let spread = f32::from(shadow.spread_radius);
            let (x, y) = (f32::from(shadow.offset.x), f32::from(shadow.offset.y));
            let blur = f32::from(shadow.blur_radius);
            ink.shadow(area.moved(x, y).inset(-spread), radii[0], blur, shade);
        }
        if let Some(color) = style.background.as_ref().and_then(solid) {
            ink.plate(area, radii, Fill::from(color).fade(opacity));
        }
        let hides = style.overflow.x != gpui::Overflow::Visible
            || style.overflow.y != gpui::Overflow::Visible;
        let before = hides.then(|| ink.within(area));
        match &part.matter {
            Matter::Box(parts) => {
                for part in parts {
                    self.part(part, ink, area.x, area.y, opacity);
                }
            }
            Matter::Text(text, words) => {
                let height = words.height();
                for (i, line) in words.lines(text, Some(area.w)).iter().enumerate() {
                    let mut color = words.color;
                    color.a *= opacity;
                    let side = match words.align {
                        gpui::TextAlign::Left => Side::Left,
                        gpui::TextAlign::Center => Side::Middle,
                        gpui::TextAlign::Right => Side::Right,
                    };
                    let style = Type {
                        size: words.size,
                        weight: words.weight,
                        color,
                        side,
                    };
                    let row = Area::new(area.x, area.y + i as f32 * height, area.w, height);
                    ink.label(line.trim_end(), row, style);
                }
            }
            Matter::Image(image) => ink.image(image, area, opacity),
            Matter::Scene(scene, words) => scene_in(ink, scene, area, words, opacity),
        }
        if let Some(before) = before {
            ink.clip(before);
        }
        if let Some(color) = style.border_color {
            border(ink, area, radii[0], style, Fill::from(color).fade(opacity));
        }
    }
}

fn border(ink: &mut Ink, area: Area, radius: f32, style: &Style, fill: Fill) {
    let widths = &style.border_widths;
    let [top, right, bottom, left] =
        [widths.top, widths.right, widths.bottom, widths.left].map(pixels);
    if top == right && right == bottom && bottom == left {
        if top > 0. {
            ink.frame(area, radius, top, fill);
        }
        return;
    }
    for side in [
        Area::new(area.x, area.y, area.w, top),
        Area::new(area.right() - right, area.y, right, area.h),
        Area::new(area.x, area.bottom() - bottom, area.w, bottom),
        Area::new(area.x, area.y, left, area.h),
    ] {
        ink.rect(side, 0., fill);
    }
}

fn solid(fill: &gpui::Fill) -> Option<Hsla> {
    let mut data = serde_json::to_value(fill.color()?).ok()?;
    let color: Hsla = serde_json::from_value(data.get_mut("solid")?.take()).ok()?;
    (color.a > 0.).then_some(color)
}

const PAPER: u32 = 0xe9ebeb;
const SQUARES: u32 = 0x969fa2;

fn same(fill: Hsla, color: u32) -> bool {
    let (a, b) = (Rgba::from(fill), gpui::rgb(color));
    let near = |a: f32, b: f32| (a - b).abs() < 1. / 255.;
    near(a.r, b.r) && near(a.g, b.g) && near(a.b, b.b) && a.a == 1.
}

fn trace(d: &[Segment], area: Area, sx: f32, sy: f32) -> Option<Path> {
    let x = |v: f64| area.x + v as f32 * sx;
    let y = |v: f64| area.y + v as f32 * sy;
    let mut path = PathBuilder::with_capacity(d.len(), 2 * d.len());
    for part in d {
        match *part {
            Segment::MoveTo { x: a, y: b } => path.move_to(x(a), y(b)),
            Segment::LineTo { x: a, y: b } => path.line_to(x(a), y(b)),
            Segment::CurveTo {
                x1,
                y1,
                x2,
                y2,
                x: a,
                y: b,
            } => path.cubic_to(x(x1), y(y1), x(x2), y(y2), x(a), y(b)),
            Segment::Quadratic { x1, y1, x: a, y: b } => path.quad_to(x(x1), y(y1), x(a), y(b)),
            Segment::ClosePath => path.close(),
        }
    }
    path.finish()
}

pub fn drawing(ink: &mut Ink, scene: &Arc<Drawing>, area: Area, opacity: f32) {
    scene_in(ink, scene, area, &Words::new(), opacity);
}

fn scene_in(ink: &mut Ink, scene: &Drawing, area: Area, words: &Words, opacity: f32) {
    let (sx, sy) = (area.w / scene.width, area.h / scene.height);
    let fit = sx.min(sy);
    if fit <= 0. {
        return;
    }
    for command in &scene.commands {
        match &**command {
            Command::Rect {
                x,
                y,
                width,
                height,
                radius,
                fill,
                shadow,
                stroke,
                stroke_width,
            } => {
                let rect = Area::new(area.x + x * sx, area.y + y * sy, width * sx, height * sy);
                let radius = radius * fit;
                if let Some(shadow) = shadow {
                    let mut shade = Rgba::from(shadow.color);
                    shade.a *= opacity;
                    let place = rect.moved(shadow.x * sx, shadow.y * sy);
                    ink.shadow(place, radius, shadow.blur * fit, shade);
                }
                if ink.bare
                    && let Some(surface::Fill::Solid(color)) = fill
                {
                    if same(*color, PAPER) {
                        ink.clear();
                        continue;
                    }
                    if same(*color, SQUARES) {
                        continue;
                    }
                }
                let fill = match fill {
                    None => None,
                    Some(surface::Fill::Solid(color)) => Some(Fill::from(*color)),
                    Some(surface::Fill::Linear { from, to, angle }) => {
                        Some(Fill::Ramp((*from).into(), (*to).into(), *angle))
                    }
                };
                if let Some(fill) = fill {
                    ink.rect(rect, radius, fill.fade(opacity));
                }
                if let Some(color) = stroke {
                    let width = stroke_width * fit;
                    ink.frame(rect, radius, width, Fill::from(*color).fade(opacity));
                }
            }
            Command::Path {
                d,
                fill,
                stroke,
                stroke_width,
                round,
                nonzero,
                ..
            } => {
                let Some(path) = trace(d, area, sx, sy) else {
                    continue;
                };
                if let Some(color) = fill.filter(|c| !ink.bare || !same(*c, SQUARES)) {
                    ink.path(&path, Fill::from(color).fade(opacity), *nonzero);
                }
                if let Some(color) = stroke {
                    let color = Fill::from(*color).fade(opacity);
                    ink.line(&path, color, stroke_width * fit, *round);
                }
            }
            Command::Text {
                x,
                y,
                text,
                color,
                size,
                max_width,
                bold,
                align,
            } => {
                let mut color = color.map_or(words.color, Rgba::from);
                color.a *= opacity;
                let style = Type {
                    size: size.unwrap_or(13.) * fit,
                    weight: if *bold { 700. } else { words.weight },
                    color,
                    side: match align {
                        Align::Start => Side::Left,
                        Align::Middle => Side::Middle,
                        Align::End => Side::Right,
                    },
                };
                let room = max_width.map_or(f32::INFINITY, |width| width * sx);
                let (x, y) = (area.x + x * sx, area.y + y * sy);
                ink.text(&text.replace(['\n', '\r'], " "), x, y, room, style);
            }
        }
    }
}
