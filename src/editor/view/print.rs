use super::{surface::Pen, *};
use crate::editor::{
    mesh::{Cut, Group, Mesh, Picture, Shapes},
    surface::Drawing,
};
use gpui::{
    AnyElement, App, AvailableSpace, BoxShadow, ContentMask, Corners, Display, Element, ElementId,
    GlobalElementId, Hsla, InspectorElementId, Interactivity, LayoutId, Length, LineLayout,
    ObjectFit, PaintQuad, Refineable, RenderImage, ShapedLine, SharedString, Style,
    StyleRefinement, TextAlign, TextOverflow, TextStyleRefinement, TransformationMatrix,
    Visibility, WhiteSpace, WrapBoundary, WrappedLine,
};
use std::{
    cell::{Cell, OnceCell, RefCell},
    sync::Arc,
};

pub(super) type Div = Part<gpui::Div>;
type Paint = Rc<dyn Fn(Bounds<Pixels>, f32, &mut Window)>;

thread_local! {
    static PRINTING: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn printing() -> bool {
    PRINTING.get()
}

pub(super) struct Part<E> {
    element: E,
    ink: Option<Ink>,
}

enum Ink {
    Parts { parts: Vec<AnyElement>, glows: bool },
    Paint(Paint, f32),
    Scene(Arc<Drawing>),
    Image(Arc<RenderImage>),
    Symbol(&'static str),
}

fn part<E>(element: E, ink: impl FnOnce() -> Ink) -> Part<E> {
    Part {
        element,
        ink: printing().then(ink),
    }
}

#[track_caller]
pub(super) fn div() -> Div {
    part(gpui::div(), || Ink::Parts {
        parts: vec![],
        glows: false,
    })
}

pub(super) fn drawing(
    scale: f32,
    paint: impl Fn(Bounds<Pixels>, f32, &mut Window) + 'static,
) -> Part<gpui::Canvas<()>> {
    let paint: Paint = Rc::new(paint);
    let ink = paint.clone();
    let element = canvas(
        |_, _, _| (),
        move |bounds, _, window, _| paint(bounds, scale, window),
    );
    part(element, || Ink::Paint(ink, scale))
}

pub(super) fn scene(scene: &Arc<Drawing>) -> Part<gpui::Canvas<()>> {
    let ink = scene.clone();
    let scene = scene.clone();
    let element = canvas(
        |_, _, _| (),
        move |bounds, _, window, cx| scene.paint(bounds, window, cx),
    );
    part(element, || Ink::Scene(ink))
}

pub(super) fn image(image: &Arc<RenderImage>) -> Part<gpui::Img> {
    part(gpui::img(image.clone()), || Ink::Image(image.clone()))
}

pub(super) fn symbol(file: &'static str, size: Pixels, color: u32) -> Part<gpui::Svg> {
    part(gpui::svg().path(file), || Ink::Symbol(file))
        .size(size)
        .flex_none()
        .text_color(rgb(color))
}

impl Part<gpui::Svg> {
    pub(super) fn with_transformation(self, transformation: gpui::Transformation) -> Self {
        Self {
            element: self.element.with_transformation(transformation),
            ink: None,
        }
    }
}

impl Div {
    pub(super) fn id(self, id: impl Into<ElementId>) -> Part<gpui::Stateful<gpui::Div>> {
        Part {
            element: self.element.id(id),
            ink: self.ink,
        }
    }

    pub(super) fn glows(mut self) -> Self {
        if let Some(Ink::Parts { glows, .. }) = &mut self.ink {
            *glows = true;
        }
        self
    }
}

impl<E: Styled> Styled for Part<E> {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}

impl<E: InteractiveElement> InteractiveElement for Part<E> {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.element.interactivity()
    }
}

impl<E: StatefulInteractiveElement> StatefulInteractiveElement for Part<E> {}

impl<E: ParentElement> ParentElement for Part<E> {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        match &mut self.ink {
            Some(Ink::Parts { parts, .. }) => parts.extend(elements),
            _ => self.element.extend(elements),
        }
    }

    fn child(mut self, child: impl IntoElement) -> Self {
        self.extend([child.into_any_element()]);
        self
    }
}

impl<E: Styled + IntoElement + 'static> IntoElement for Part<E> {
    type Element = AnyElement;

    fn into_element(mut self) -> AnyElement {
        match self.ink {
            None => self.element.into_any_element(),
            Some(ink) => Inked {
                style: std::mem::take(self.element.style()),
                ink,
            }
            .into_any(),
        }
    }

    fn into_any_element(self) -> AnyElement {
        self.into_element()
    }
}

struct Inked {
    style: StyleRefinement,
    ink: Ink,
}

impl IntoElement for Inked {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for Inked {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (window.request_layout(Style::default(), None, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }
}

#[derive(Default)]
struct Page {
    lines: Vec<WrappedLine>,
    height: Pixels,
    align: TextAlign,
    color: Hsla,
    wrap: Option<Pixels>,
    size: Option<gpui::Size<Pixels>>,
}

fn write(text: SharedString, window: &mut Window) -> Option<(LayoutId, Rc<RefCell<Page>>)> {
    let style = window.text_style();
    let mut runs = vec![style.to_run(text.len())];
    if style.background_color.is_some()
        || style.underline.is_some()
        || style.strikethrough.is_some()
    {
        return None;
    }
    let font_size = style.font_size.to_pixels(window.rem_size());
    let height = style
        .line_height
        .to_pixels(font_size.into(), window.rem_size());
    let page = Rc::new(RefCell::new(Page {
        height,
        align: style.text_align,
        color: style.color,
        ..Page::default()
    }));
    let written = page.clone();
    let id = window.request_measured_layout(Style::default(), move |known, room, window, cx| {
        let room = known.width.or(match room.width {
            AvailableSpace::Definite(width) => Some(width),
            _ => None,
        });
        let wrap = room.filter(|_| style.white_space == WhiteSpace::Normal);
        let mut page = page.borrow_mut();
        if let Some(size) = page.size
            && (wrap.is_none() || wrap == page.wrap)
        {
            return size;
        }
        let text = match (&style.text_overflow, room) {
            (Some(TextOverflow::Truncate(end)), Some(room)) => {
                let room = style.line_clamp.map_or(room, |lines| room * lines);
                let mut wrapper = cx.text_system().line_wrapper(style.font(), font_size);
                wrapper.truncate_line(text.clone(), room, end, &mut runs)
            }
            _ => text.clone(),
        };
        let lines = window
            .text_system()
            .shape_text(text, font_size, &runs, wrap, style.line_clamp);
        page.lines = lines.map(|lines| lines.into_vec()).unwrap_or_default();
        page.wrap = wrap;
        let mut size = gpui::Size::<Pixels>::default();
        for line in &page.lines {
            let line = line.size(height);
            size.height += line.height;
            size.width = size.width.max(line.width).ceil();
        }
        page.size = Some(size);
        size
    });
    Some((id, written))
}

struct Laid {
    id: LayoutId,
    style: Style,
    matter: Matter,
}

enum Matter {
    Parts { parts: Vec<Laid>, glows: bool },
    Text(Rc<RefCell<Page>>),
    Paint(Paint, f32),
    Scene(Arc<Drawing>, TextStyleRefinement),
    Image(Arc<RenderImage>),
    Symbol(&'static str),
}

fn lay(
    element: &mut AnyElement,
    around: &TextStyleRefinement,
    window: &mut Window,
    cx: &mut App,
) -> Option<Laid> {
    let text = (element.downcast_mut::<SharedString>().cloned())
        .or_else(|| Some((*element.downcast_mut::<&'static str>()?).into()));
    if let Some(text) = text {
        let (id, page) = write(text, window)?;
        return Some(Laid {
            id,
            style: Style::default(),
            matter: Matter::Text(page),
        });
    }
    let Inked { style: own, ink } = element.downcast_mut::<Inked>()?;
    let mut style = Style::default();
    style.refine(own);
    let mut text = around.clone();
    text.refine(&style.text);
    let mut ids = vec![];
    let matter = match ink {
        Ink::Parts { parts, glows } => {
            window.with_text_style(Some(style.text.clone()), |window| {
                let parts: Option<Vec<_>> = parts
                    .iter_mut()
                    .map(|part| lay(part, &text, window, cx))
                    .collect();
                let (parts, glows) = (parts?, *glows);
                ids.extend(parts.iter().map(|part| part.id));
                Some(Matter::Parts { parts, glows })
            })?
        }
        Ink::Paint(paint, scale) => Matter::Paint(paint.clone(), *scale),
        Ink::Scene(scene) => Matter::Scene(scene.clone(), text),
        Ink::Image(image) => {
            if style.size.width == Length::Auto || style.size.height == Length::Auto {
                return None;
            }
            let size = image.size(0);
            style.aspect_ratio = Some(size.width.0 as f32 / size.height.0 as f32);
            Matter::Image(image.clone())
        }
        Ink::Symbol(file) => Matter::Symbol(file),
    };
    let id = window.request_layout(style.clone(), ids, cx);
    Some(Laid { id, style, matter })
}

struct Mark {
    bounds: Bounds<Pixels>,
    clip: Option<Bounds<Pixels>>,
    stamp: Stamp,
}

enum Stamp {
    Shadow(Corners<Pixels>, BoxShadow),
    Plate { quad: Box<PaintQuad>, glows: bool },
    Text(Line),
    Paint(Paint, f32),
    Shapes(Group, OnceCell<Picture>),
    Image(Arc<RenderImage>, Corners<Pixels>),
    Symbol(&'static str, Hsla),
}

struct Line {
    glyphs: Vec<(Pos, gpui::FontId, gpui::ShapedGlyph)>,
    size: Pixels,
    color: Hsla,
}

impl Line {
    fn new(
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
            glyphs,
            size: line.font_size,
            color,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Pose {
    pub shift: Pos,
    pub scale: f32,
    pub text: f32,
    pub glow: f32,
}

impl Pose {
    pub(super) const STILL: Self = Self {
        shift: point(px(0.), px(0.)),
        scale: 1.,
        text: 1.,
        glow: 1.,
    };
}

impl Mark {
    fn footing(&self) -> Bounds<Pixels> {
        let bounds = match &self.stamp {
            Stamp::Shadow(_, shadow) => (self.bounds + shadow.offset).dilate(shadow.spread_radius),
            _ => self.bounds,
        };
        self.clip.map_or(bounds, |clip| bounds.intersect(&clip))
    }

    fn reach(&self) -> Bounds<Pixels> {
        let Stamp::Shadow(_, shadow) = &self.stamp else {
            return self.footing();
        };
        let bounds = (self.bounds + shadow.offset).dilate(shadow.spread_radius);
        let bounds = bounds.dilate(shadow.blur_radius * 3.);
        self.clip.map_or(bounds, |clip| bounds.intersect(&clip))
    }

    fn kinds(&self) -> [u8; 2] {
        match &self.stamp {
            Stamp::Shadow(..) => [0, 0],
            Stamp::Plate { .. } => [1, 1],
            Stamp::Paint(..) => [0, 1],
            Stamp::Shapes(..) => [2, 5],
            Stamp::Symbol(..) => [4, 4],
            Stamp::Text(_) => [4, 5],
            Stamp::Image(..) => [5, 5],
        }
    }

    fn hides(&self, next: &Self) -> bool {
        let ([_, last], [first, _]) = (self.kinds(), next.kinds());
        last > first || last == first && last >= 4
    }

    fn paint(&self, corner: Pos, pose: Pose, window: &mut Window, cx: &mut App) {
        let corner = corner + pose.shift;
        let place = |at: Pos| corner + at * pose.scale;
        let bounds = |bounds: Bounds<Pixels>| {
            Bounds::new(place(bounds.origin), bounds.size.map(|v| v * pose.scale))
        };
        let mask = self.clip.map(|clip| ContentMask {
            bounds: bounds(clip),
        });
        let bounds = bounds(self.bounds);
        let scaled = |v: Pixels| v * pose.scale;
        window.with_content_mask(mask, |window| match &self.stamp {
            Stamp::Shadow(corners, shadow) => {
                let shadow = BoxShadow {
                    color: shadow.color,
                    offset: shadow.offset * pose.scale,
                    blur_radius: scaled(shadow.blur_radius),
                    spread_radius: scaled(shadow.spread_radius),
                };
                window.paint_shadows(bounds, corners.map(|v| scaled(*v)), &[shadow]);
            }
            Stamp::Plate { quad, glows } => {
                let glow = if *glows { pose.glow } else { 1. };
                window.paint_quad(PaintQuad {
                    bounds,
                    corner_radii: quad.corner_radii.map(|v| scaled(*v)),
                    background: quad.background.opacity(glow),
                    border_widths: quad.border_widths.map(|v| scaled(*v)),
                    border_color: quad.border_color.opacity(glow),
                    border_style: quad.border_style,
                });
            }
            Stamp::Text(line) => {
                let size = line.size * pose.text;
                for (at, font, glyph) in &line.glyphs {
                    let _ = if glyph.is_emoji {
                        window.paint_emoji(place(*at), *font, glyph.id, size)
                    } else {
                        window.paint_glyph(place(*at), *font, glyph.id, size, line.color)
                    };
                }
            }
            Stamp::Paint(paint, scale) => paint(bounds, scale * pose.scale, window),
            Stamp::Shapes(group, picture) => match picture.get() {
                Some(picture) if pose.scale == 1. => picture.paint(corner, window),
                _ => group.paint(corner, pose.scale, window),
            },
            Stamp::Image(image, corners) => {
                let corners = corners.map(|v| scaled(*v));
                let _ = window.paint_image(bounds, corners, image.clone(), 0, false);
            }
            Stamp::Symbol(file, color) => {
                let whole = TransformationMatrix::default();
                let _ = window.paint_svg(bounds, (*file).into(), whole, *color, cx);
            }
        });
    }
}

struct Sheet {
    corner: Pos,
    marks: Vec<Mark>,
}

impl Sheet {
    fn add(
        &mut self,
        part: Laid,
        clip: Option<Bounds<Pixels>>,
        opacity: f32,
        window: &mut Window,
    ) -> Option<()> {
        let Laid { id, style, matter } = part;
        if style.visibility == Visibility::Hidden || style.display == Display::None {
            return Some(());
        }
        let bounds = window.layout_bounds(id) - self.corner;
        let opacity = opacity * style.opacity.unwrap_or(1.);
        let glows = matches!(matter, Matter::Parts { glows: true, .. });
        let [below, above] = plates(&style, bounds, opacity, glows, window.rem_size());
        let within = |inner: Option<Bounds<Pixels>>| match (clip, inner) {
            (Some(clip), Some(inner)) => Some(clip.intersect(&inner)),
            (clip, inner) => inner.or(clip),
        };
        let plate = |(inner, stamp)| Mark {
            bounds,
            clip: within(inner),
            stamp,
        };
        self.marks.extend(below.into_iter().map(plate));
        let mask = style.overflow_mask(bounds, window.rem_size());
        let clip = within(mask.map(|mask| mask.bounds));
        let mut stamp = |bounds, stamp| {
            self.marks.push(Mark {
                bounds,
                clip,
                stamp,
            });
        };
        match matter {
            Matter::Parts { parts, .. } => {
                for part in parts {
                    self.add(part, clip, opacity, window)?;
                }
            }
            Matter::Text(page) => {
                let page = page.take();
                let color = page.color.opacity(opacity);
                let mut room = bounds;
                for line in &page.lines {
                    let whole = &line.unwrapped_layout;
                    let wraps = &line.wrap_boundaries;
                    let text = Line::new(whole, wraps, room, page.height, page.align, color);
                    let height = line.size(page.height).height;
                    let extent = size(whole.width.max(room.size.width), height);
                    stamp(Bounds::new(room.origin, extent), Stamp::Text(text));
                    room.origin.y += height;
                }
            }
            Matter::Paint(paint, scale) if opacity == 1. => {
                stamp(bounds, Stamp::Paint(paint, scale));
            }
            Matter::Scene(scene, text) => {
                window.with_text_style(Some(text), |window| {
                    let mut pen = Etching {
                        marks: &mut self.marks,
                        corner: bounds.origin,
                        clip,
                        opacity,
                        grouped: false,
                        window,
                    };
                    scene.compose(bounds, &mut pen);
                });
            }
            Matter::Image(image) if opacity == 1. => {
                let bounds = ObjectFit::Contain.get_bounds(bounds, image.size(0));
                let corners = style
                    .corner_radii
                    .to_pixels(window.rem_size())
                    .clamp_radii_for_quad_size(bounds.size);
                stamp(bounds, Stamp::Image(image, corners));
            }
            Matter::Symbol(file) => {
                if let Some(color) = style.text.color {
                    stamp(bounds, Stamp::Symbol(file, color.opacity(opacity)));
                }
            }
            Matter::Paint(..) | Matter::Image(_) => return None,
        }
        self.marks.extend(above.into_iter().map(plate));
        Some(())
    }
}

fn plates(
    style: &Style,
    bounds: Bounds<Pixels>,
    opacity: f32,
    glows: bool,
    rem: Pixels,
) -> [Vec<(Option<Bounds<Pixels>>, Stamp)>; 2] {
    let corners = style
        .corner_radii
        .to_pixels(rem)
        .clamp_radii_for_quad_size(bounds.size);
    let shadows = style.box_shadow.iter().map(|shadow| {
        let shadow = BoxShadow {
            color: shadow.color.opacity(opacity),
            ..shadow.clone()
        };
        (None, Stamp::Shadow(corners, shadow))
    });
    let mut below: Vec<_> = shadows.collect();
    let plate = |quad: PaintQuad| Stamp::Plate {
        quad: Box::new(PaintQuad {
            corner_radii: corners,
            border_style: style.border_style,
            ..quad
        }),
        glows,
    };
    let background = style.background.as_ref().and_then(gpui::Fill::color);
    if let Some(background) = background.filter(|color| !color.is_transparent()) {
        below.push((None, plate(fill(bounds, background.opacity(opacity)))));
    }
    let widths = style.border_widths.to_pixels(rem);
    let mut above = vec![];
    if let Some(color) = style.border_color
        && !color.is_transparent()
        && widths.any(|width| *width != px(0.))
    {
        let widest = widths.max();
        let end = widest.max(corners.max());
        let (left, right) = (bounds.left(), bounds.right());
        let (top, bottom) = (bounds.top() + end, bounds.bottom() - end);
        for side in [
            [bounds.origin, point(right, top)],
            [point(right - widest, top), point(right, bottom)],
            [point(left, bottom), bounds.bottom_right()],
            [point(left, top), point(left + widest, bottom)],
        ] {
            let quad = fill(bounds, color.opacity(0.))
                .border_widths(widths)
                .border_color(color.opacity(opacity));
            let [from, to] = side;
            above.push((Some(Bounds::from_corners(from, to)), plate(quad)));
        }
    }
    [below, above]
}

struct Etching<'a> {
    marks: &'a mut Vec<Mark>,
    corner: Pos,
    clip: Option<Bounds<Pixels>>,
    opacity: f32,
    grouped: bool,
    window: &'a mut Window,
}

impl Etching<'_> {
    fn stamp(&mut self, bounds: Bounds<Pixels>, stamp: Stamp) {
        self.grouped = matches!(stamp, Stamp::Shapes(..));
        self.marks.push(Mark {
            bounds,
            clip: self.clip,
            stamp,
        });
    }
}

impl<'a> Pen<'a> for Etching<'_> {
    fn window(&mut self) -> &mut Window {
        self.window
    }

    fn shadow(&mut self, bounds: Bounds<Pixels>, radius: Pixels, mut shadow: BoxShadow) {
        shadow.color = shadow.color.opacity(self.opacity);
        self.stamp(bounds, Stamp::Shadow(radius.into(), shadow));
    }

    fn quad(&mut self, mut quad: PaintQuad) {
        quad.background = quad.background.opacity(self.opacity);
        quad.border_color = quad.border_color.opacity(self.opacity);
        let quad = Box::new(quad);
        self.stamp(quad.bounds, Stamp::Plate { quad, glows: false });
    }

    fn path(&mut self, shapes: &'a Shapes, cut: Cut, color: Hsla, make: impl FnOnce() -> Mesh) {
        if !self.grouped {
            let group = Group::new(self.corner, self.window.scale_factor());
            let empty = Bounds::new(self.corner, gpui::Size::default());
            self.stamp(empty, Stamp::Shapes(group, OnceCell::new()));
        }
        let Some(Mark {
            bounds,
            stamp: Stamp::Shapes(group, _),
            ..
        }) = self.marks.last_mut()
        else {
            return;
        };
        group.push(
            shapes.get(cut, Instant::now(), make),
            color.opacity(self.opacity),
        );
        *bounds = group.bounds();
    }

    fn line(&mut self, line: ShapedLine, at: Pos, color: Hsla) {
        let height = line.ascent + line.descent;
        let room = Bounds::new(at, size(line.width, height));
        let color = color.opacity(self.opacity);
        let line = Line::new(&line, &[], room, height, TextAlign::Left, color);
        self.stamp(room, Stamp::Text(line));
    }
}

fn layers(marks: Vec<Mark>) -> Vec<Vec<Mark>> {
    let mut sorted: Vec<(usize, Mark)> = vec![];
    for mark in marks {
        let footing = mark.footing();
        let below = sorted.iter();
        let below = below.filter(|(_, below)| below.footing().intersects(&footing));
        let place = below.map(|(place, _)| place + 1).max();
        sorted.push((place.unwrap_or(0), mark));
    }
    sorted.sort_by_key(|(place, mark)| (*place, mark.kinds()[0]));
    let mut layers: Vec<Vec<Mark>> = vec![];
    for (_, mark) in sorted {
        let reach = mark.reach();
        let above = |lower: &Mark| lower.reach().intersects(&reach);
        let layer = (layers.iter().enumerate().rev())
            .filter_map(|(i, layer)| {
                let mut below = layer.iter().filter(|lower| above(lower)).peekable();
                below.peek()?;
                Some(i + usize::from(below.any(|lower| lower.hides(&mark))))
            })
            .max()
            .unwrap_or(0);
        if layer == layers.len() {
            layers.push(vec![]);
        }
        layers[layer].push(mark);
    }
    layers
}

pub(super) struct Print {
    bounds: Bounds<Pixels>,
    layers: Vec<Vec<Mark>>,
}

impl Print {
    pub(super) fn new(
        room: gpui::Size<Pixels>,
        window: &mut Window,
        cx: &mut App,
        make: impl FnOnce(&mut App) -> Option<Div>,
    ) -> Option<Self> {
        PRINTING.set(true);
        let mut whole = div()
            .w(room.width)
            .h(room.height)
            .children(make(cx))
            .into_any_element();
        PRINTING.set(false);
        let whole = lay(&mut whole, &TextStyleRefinement::default(), window, cx)?;
        window.compute_layout(whole.id, room.map(AvailableSpace::Definite), cx);
        let mut sheet = Sheet {
            corner: window.layout_bounds(whole.id).origin,
            marks: vec![],
        };
        sheet.add(whole, None, 1., window)?;
        let bounds = sheet.marks.iter().map(Mark::footing);
        Some(Self {
            bounds: bounds.reduce(|a, b| a.union(&b)).unwrap_or_default(),
            layers: layers(sheet.marks),
        })
    }

    pub(super) fn show(self: &Rc<Self>, pose: Pose) -> gpui::Canvas<()> {
        let print = self.clone();
        canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| print.paint(bounds.origin, pose, window, cx),
        )
        .size_full()
    }

    fn paint(&self, corner: Pos, pose: Pose, window: &mut Window, cx: &mut App) {
        let bounds = Bounds::new(
            corner + pose.shift + self.bounds.origin * pose.scale,
            self.bounds.size.map(|v| v * pose.scale),
        );
        if !bounds.intersects(&window.content_mask().bounds) {
            return;
        }
        for layer in &self.layers {
            window.paint_layer(bounds, |window| {
                for mark in layer {
                    mark.paint(corner, pose, window, cx);
                }
            });
        }
    }

    fn shapes(&self) -> impl Iterator<Item = (&Group, &OnceCell<Picture>)> {
        self.layers
            .iter()
            .flatten()
            .filter_map(|mark| match &mark.stamp {
                Stamp::Shapes(group, picture) => Some((group, picture)),
                _ => None,
            })
    }

    pub(super) fn paths(&self) -> Vec<Group> {
        self.shapes().map(|(group, _)| group.clone()).collect()
    }

    pub(super) fn develop(&self, pictures: Vec<Option<Picture>>) {
        for ((_, place), picture) in self.shapes().zip(pictures) {
            if let Some(picture) = picture {
                let _ = place.set(picture);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mark(bounds: Bounds<Pixels>, stamp: Stamp) -> Mark {
        Mark {
            bounds,
            clip: None,
            stamp,
        }
    }

    fn plate(bounds: Bounds<Pixels>) -> Mark {
        let quad = Box::new(fill(bounds, gpui::red()));
        mark(bounds, Stamp::Plate { quad, glows: false })
    }

    fn square(x: f32, y: f32, side: f32) -> Bounds<Pixels> {
        Bounds::new(pos(x, y), size(px(side), px(side)))
    }

    fn painted(layers: &[Vec<Mark>]) -> Vec<&Mark> {
        let mut painted = vec![];
        for layer in layers {
            let mut layer: Vec<_> = layer.iter().collect();
            layer.sort_by_key(|mark| mark.kinds()[0]);
            painted.extend(layer);
        }
        painted
    }

    #[test]
    fn layers_keep_the_order_of_all_marks_that_touch() {
        let mut seed = 7_u32;
        let mut next = |end: u32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) % end
        };
        for _ in 0..200 {
            let mut marks = vec![];
            for i in 0..24 {
                let (x, y) = (next(60) as f32, next(60) as f32);
                let bounds = Bounds::new(pos(x, y), size(px(10. + i as f32), px(12.)));
                let shadow = BoxShadow {
                    color: gpui::black(),
                    offset: pos(0., 1.),
                    blur_radius: px(2.),
                    spread_radius: px(0.),
                };
                marks.push(match next(4) {
                    0 => mark(bounds, Stamp::Shadow(Corners::default(), shadow)),
                    1 => mark(bounds, Stamp::Symbol("", gpui::red())),
                    2 => mark(bounds, Stamp::Paint(Rc::new(|_, _, _| ()), 1.)),
                    _ => plate(bounds),
                });
            }
            let footings: Vec<_> = marks.iter().map(Mark::footing).collect();
            let reaches: Vec<_> = marks.iter().map(Mark::reach).collect();
            let mut places: Vec<usize> = vec![];
            for (i, footing) in footings.iter().enumerate() {
                let below = (0..i).filter(|old| footings[*old].intersects(footing));
                places.push(below.map(|old| places[old] + 1).max().unwrap_or(0));
            }
            let mut alone: Vec<usize> = (0..marks.len()).collect();
            alone.sort_by_key(|i| (places[*i], marks[*i].kinds()[0]));
            let layers = layers(marks);
            let order: Vec<usize> = (painted(&layers).iter())
                .map(|mark| f32::from(mark.bounds.size.width) as usize - 10)
                .collect();
            assert_eq!(order.len(), alone.len());
            let when = |i: usize| order.iter().position(|other| *other == i);
            for (n, below) in alone.iter().enumerate() {
                for above in &alone[n + 1..] {
                    if reaches[*below].intersects(&reaches[*above]) {
                        assert!(when(*below) < when(*above), "{below} {above}");
                    }
                }
            }
        }
    }

    #[test]
    fn marks_that_do_not_touch_share_a_layer() {
        let row = (0..20).flat_map(|i| {
            let x = 20. * i as f32;
            [plate(square(x, 0., 16.)), plate(square(x + 4., 4., 8.))]
        });
        let layers = layers(row.collect());
        assert_eq!(layers.len(), 1);
        assert_eq!(layers[0].len(), 40);
        let symbol = |x| mark(square(x, 0., 16.), Stamp::Symbol("", gpui::red()));
        let count = |marks| super::layers(marks).len();
        assert_eq!(count(vec![symbol(0.), symbol(20.)]), 1);
        assert_eq!(count(vec![symbol(0.), symbol(8.)]), 2);
        assert_eq!(count(vec![symbol(0.), plate(square(8., 0., 16.))]), 2);
    }

    #[test]
    fn a_shadow_falls_on_the_mark_beside_it() {
        let shadow = |blur| {
            let shadow = BoxShadow {
                color: gpui::black(),
                offset: Pos::default(),
                blur_radius: px(blur),
                spread_radius: px(0.),
            };
            let stamp = Stamp::Shadow(Corners::default(), shadow);
            mark(square(12., 0., 10.), stamp)
        };
        let count = |blur| {
            let marks = vec![plate(square(0., 0., 10.)), shadow(0.), shadow(blur)];
            super::layers(marks).len()
        };
        assert_eq!(count(0.5), 1);
        assert_eq!(count(1.), 2);
    }

    #[test]
    fn a_border_fades_into_its_own_color() {
        let bounds = square(0., 0., 40.);
        let white = gpui::white().opacity(0.5);
        let mut frame = gpui::div().border_2().border_color(white).rounded(px(6.));
        let mut style = Style::default();
        style.refine(frame.style());
        let [below, above] = plates(&style, bounds, 0.5, false, px(16.));
        assert!(below.is_empty());
        assert_eq!(above.len(), 4);
        let mut area = 0.;
        for (clip, stamp) in above {
            let clip = clip.unwrap();
            area += f32::from(clip.size.width) * f32::from(clip.size.height);
            let Stamp::Plate { quad, .. } = stamp else {
                panic!("a border is a quad");
            };
            assert_eq!(quad.bounds, bounds);
            assert_eq!(quad.border_color, white.opacity(0.5));
            assert_eq!(quad.background, gpui::white().opacity(0.).into());
        }
        assert_eq!(area, 40. * 40. - 36. * 28.);
    }

    #[test]
    fn only_a_print_takes_a_card_apart() {
        assert!(div().child("live").ink.is_none());
        PRINTING.set(true);
        let mut part = div().glows().child("text").child(div()).id("body");
        PRINTING.set(false);
        assert!(part.element.interactivity().element_id.is_some());
        let Some(Ink::Parts { parts, glows }) = &mut part.ink else {
            panic!("it must know its parts");
        };
        assert!(*glows);
        assert!(parts[0].downcast_mut::<&'static str>().is_some());
        assert!(parts[1].downcast_mut::<Inked>().is_some());
    }
}
