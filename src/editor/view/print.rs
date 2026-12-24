use super::{
    surface::{Pen, Shape},
    *,
};
use crate::editor::surface::Drawing;
use gpui::{
    AnyElement, App, AvailableSpace, BoxShadow, ContentMask, Corners, Display, Element, ElementId,
    GlobalElementId, Hsla, InspectorElementId, Interactivity, LayoutId, Length, LineLayout,
    ObjectFit, PaintQuad, Refineable, RenderImage, ShapedLine, SharedString, Style,
    StyleRefinement, StyledText, TextAlign, TextLayout, TextStyleRefinement, TransformationMatrix,
    Visibility, WrapBoundary,
};
use std::{cell::Cell, sync::Arc};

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

fn write(
    text: SharedString,
    window: &mut Window,
    cx: &mut App,
) -> Option<(LayoutId, TextLayout, TextAlign, Hsla)> {
    let style = window.text_style();
    if style.background_color.is_some()
        || style.underline.is_some()
        || style.strikethrough.is_some()
    {
        return None;
    }
    let mut text = StyledText::new(text);
    let (id, _) = text.request_layout(None, None, window, cx);
    Some((id, text.layout().clone(), style.text_align, style.color))
}

struct Laid {
    id: LayoutId,
    style: Style,
    matter: Matter,
}

enum Matter {
    Parts { parts: Vec<Laid>, glows: bool },
    Text(TextLayout, TextAlign, Hsla),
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
        let (id, layout, align, color) = write(text, window, cx)?;
        return Some(Laid {
            id,
            style: Style::default(),
            matter: Matter::Text(layout, align, color),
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
    Shape(Shape),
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
    fn reach(&self) -> Bounds<Pixels> {
        let bounds = match &self.stamp {
            Stamp::Shadow(_, shadow) => {
                (self.bounds + shadow.offset).dilate(shadow.spread_radius + shadow.blur_radius * 3.)
            }
            _ => self.bounds,
        };
        self.clip.map_or(bounds, |clip| bounds.intersect(&clip))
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
                    inset: shadow.inset,
                };
                window.paint_drop_shadows(bounds, corners.map(|v| scaled(*v)), &[shadow]);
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
            Stamp::Shape(shape) => shape.paint(bounds.origin, pose.scale, window),
            Stamp::Image(image, corners) => {
                let corners = corners.map(|v| scaled(*v));
                let _ = window.paint_image(bounds, bounds, corners, image.clone(), 0, false);
            }
            Stamp::Symbol(file, color) => {
                let whole = TransformationMatrix::default();
                let _ = window.paint_svg(bounds, (*file).into(), None, whole, *color, cx);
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
        let (below, above) = plates(&style, bounds, opacity, glows, window.rem_size());
        let plate = |stamp| Mark {
            bounds,
            clip,
            stamp,
        };
        self.marks.extend(below.into_iter().map(plate));
        let mask = style.overflow_mask(bounds, window.rem_size());
        let clip = match (clip, mask.map(|mask| mask.bounds)) {
            (Some(clip), Some(mask)) => Some(clip.intersect(&mask)),
            (clip, mask) => mask.or(clip),
        };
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
            Matter::Text(layout, align, color) => {
                let color = color.opacity(opacity);
                let height = layout.line_height();
                let mut room = bounds;
                for line in layout.line_layouts() {
                    let whole = &line.unwrapped_layout;
                    let text = Line::new(whole, &line.wrap_boundaries, room, height, align, color);
                    let extent = size(whole.width.max(room.size.width), line.size(height).height);
                    stamp(Bounds::new(room.origin, extent), Stamp::Text(text));
                    room.origin.y += extent.height;
                }
            }
            Matter::Paint(paint, scale) if opacity == 1. => {
                stamp(bounds, Stamp::Paint(paint, scale));
            }
            Matter::Scene(scene, text) => {
                window.with_text_style(Some(text), |window| {
                    let mut pen = Etching {
                        marks: &mut self.marks,
                        clip,
                        opacity,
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
) -> (Vec<Stamp>, Option<Stamp>) {
    let corners = style
        .corner_radii
        .to_pixels(rem)
        .clamp_radii_for_quad_size(bounds.size);
    let shadows = style.box_shadow.iter().map(|shadow| {
        let shadow = BoxShadow {
            color: shadow.color.opacity(opacity),
            ..shadow.clone()
        };
        Stamp::Shadow(corners, shadow)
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
        below.push(plate(fill(bounds, background.opacity(opacity))));
    }
    let widths = style.border_widths.to_pixels(rem);
    let color = style.border_color.filter(|color| !color.is_transparent());
    let above = color
        .filter(|_| widths.any(|width| *width != px(0.)))
        .map(|color| {
            let quad = fill(bounds, color.opacity(0.));
            plate(
                quad.border_widths(widths)
                    .border_color(color.opacity(opacity)),
            )
        });
    (below, above)
}

struct Etching<'a> {
    marks: &'a mut Vec<Mark>,
    clip: Option<Bounds<Pixels>>,
    opacity: f32,
    window: &'a mut Window,
}

impl Etching<'_> {
    fn stamp(&mut self, bounds: Bounds<Pixels>, stamp: Stamp) {
        self.marks.push(Mark {
            bounds,
            clip: self.clip,
            stamp,
        });
    }
}

impl Pen for Etching<'_> {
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

    fn shape(&mut self, bounds: Bounds<Pixels>, mut shape: Shape) {
        shape.color = shape.color.opacity(self.opacity);
        self.stamp(bounds, Stamp::Shape(shape));
    }

    fn line(&mut self, line: ShapedLine, at: Pos, color: Hsla) {
        let height = line.ascent + line.descent;
        let room = Bounds::new(at, size(line.width, height));
        let color = color.opacity(self.opacity);
        let line = Line::new(&line, &[], room, height, TextAlign::Left, color);
        self.stamp(room, Stamp::Text(line));
    }
}

pub(super) struct Print {
    bounds: Bounds<Pixels>,
    marks: Vec<Mark>,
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
        let bounds = sheet.marks.iter().map(Mark::reach);
        Some(Self {
            bounds: bounds.reduce(|a, b| a.union(&b)).unwrap_or_default(),
            marks: sheet.marks,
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
        for mark in &self.marks {
            mark.paint(corner, pose, window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_border_fades_into_its_own_color() {
        let bounds = Bounds::new(Pos::default(), size(px(40.), px(40.)));
        let white = gpui::white().opacity(0.5);
        let mut frame = gpui::div().border_2().border_color(white).rounded(px(6.));
        let mut style = Style::default();
        style.refine(frame.style());
        let (below, above) = plates(&style, bounds, 0.5, false, px(16.));
        assert!(below.is_empty());
        let Some(Stamp::Plate { quad, .. }) = above else {
            panic!("a border is a quad");
        };
        assert_eq!(quad.border_color, white.opacity(0.5));
        assert_eq!(quad.background, gpui::white().opacity(0.).into());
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
