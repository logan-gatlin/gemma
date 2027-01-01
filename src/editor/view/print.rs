use super::{
    marks::{Fit, Line, Pen, Pose, Sheet, Stamp, Step},
    *,
};
use crate::editor::surface::Drawing;
use gpui::{
    AnyElement, App, AvailableSpace, BoxShadow, Display, Element, ElementId, GlobalElementId, Hsla,
    InspectorElementId, Interactivity, LayoutId, Length, ObjectFit, PaintQuad, Refineable,
    RenderImage, SharedString, Style, StyleRefinement, StyledText, TextAlign, TextLayout,
    TextStyleRefinement, Visibility,
};
use std::{
    cell::{Cell, OnceCell},
    ops::Range,
    sync::Arc,
    time::{Duration, Instant},
};

pub(super) type Div = Part<gpui::Div>;
type Paint = Rc<dyn Fn(Bounds<Pixels>, f32, &mut Pen)>;
type Tints = Vec<(Range<usize>, Hsla)>;
type Steps = Rc<dyn Fn(Bounds<Pixels>) -> Vec<(PaintQuad, Step)>>;

thread_local! {
    static PRINTING: Cell<Option<f32>> = const { Cell::new(None) };
}

pub(super) fn printing() -> bool {
    PRINTING.get().is_some()
}

pub(super) fn scale(fallback: f32) -> f32 {
    PRINTING.get().unwrap_or(fallback)
}

pub(super) struct Part<E> {
    element: E,
    ink: Option<Ink>,
}

enum Ink {
    Parts(Vec<AnyElement>, bool),
    Paint(Paint, f32),
    Fitted(Fit),
    Stepped(Steps),
    Scene(Arc<Drawing>),
    Image(Arc<RenderImage>, &'static ObjectFit),
    Symbol(&'static str),
    Words(SharedString, Tints),
}

fn part<E>(element: E, ink: impl FnOnce() -> Ink) -> Part<E> {
    Part {
        element,
        ink: printing().then(ink),
    }
}

#[track_caller]
pub(super) fn div() -> Div {
    part(gpui::div(), || Ink::Parts(vec![], false))
}

pub(super) fn drawing(
    scale: f32,
    paint: impl Fn(Bounds<Pixels>, f32, &mut Pen) + 'static,
) -> Part<gpui::Canvas<()>> {
    let paint: Paint = Rc::new(paint);
    let ink = paint.clone();
    let element = canvas(
        |_, _, _| (),
        move |bounds, _, window, cx| {
            let room = Bounds::new(Pos::default(), bounds.size);
            let sheet = Sheet::drawn(window, |pen| paint(room, scale, pen));
            sheet.paint_once(bounds.origin, Pose::STILL, window, cx);
        },
    );
    part(element, || Ink::Paint(ink, scale))
}

pub(super) fn fitted(
    scale: f32,
    draw: impl Fn(Bounds<Pixels>, f32) -> PaintQuad + 'static,
) -> Part<gpui::Canvas<()>> {
    let fit: Fit = Rc::new(move |bounds, growth| draw(bounds, scale * growth));
    let ink = fit.clone();
    let element = canvas(
        |_, _, _| (),
        move |bounds, _, window, _| window.paint_quad(fit(bounds, 1.)),
    );
    part(element, || Ink::Fitted(ink))
}

pub(super) fn stepped(
    draw: impl Fn(Bounds<Pixels>) -> Vec<(PaintQuad, Step)> + 'static,
) -> Part<gpui::Canvas<()>> {
    let steps: Steps = Rc::new(draw);
    let ink = steps.clone();
    let element = canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            for (mut quad, step) in steps(bounds) {
                let whole = step.rounds(1., window.scale_factor());
                quad.bounds.origin.x += whole - step.length * step.count;
                window.paint_quad(quad);
            }
        },
    );
    part(element, || Ink::Stepped(ink))
}

pub(super) fn free(element: impl IntoElement) -> gpui::Canvas<AnyElement> {
    let mut element = element.into_any_element();
    canvas(
        move |bounds, window, cx| {
            let room = bounds.size.map(AvailableSpace::Definite);
            window.with_free_size(|window| {
                element.prepaint_as_root(bounds.origin, room, window, cx);
            });
            element
        },
        |_, mut element, window, cx| {
            window.with_free_size(|window| element.paint(window, cx));
        },
    )
}

pub(super) fn scene(scene: &Arc<Drawing>) -> Part<gpui::Canvas<()>> {
    let ink = scene.clone();
    let scene = scene.clone();
    let element = canvas(
        |_, _, _| (),
        move |bounds, _, window, cx| {
            let room = Bounds::new(Pos::default(), bounds.size);
            let sheet = Sheet::drawn(window, |pen| scene.draw(room, pen));
            sheet.paint_once(bounds.origin, Pose::STILL, window, cx);
        },
    );
    part(element, || Ink::Scene(ink))
}

pub(super) fn picture(image: &Arc<RenderImage>) -> Part<gpui::Img> {
    use gpui::StyledImage;
    part(gpui::img(image.clone()).object_fit(ObjectFit::Fill), || {
        Ink::Image(image.clone(), &ObjectFit::Fill)
    })
}

pub(super) fn image(image: &Arc<RenderImage>) -> Part<gpui::Img> {
    part(gpui::img(image.clone()), || {
        Ink::Image(image.clone(), &ObjectFit::Contain)
    })
}

pub(super) fn words(text: impl Into<SharedString>, tints: Tints) -> AnyElement {
    let text = text.into();
    if printing() {
        let ink = Ink::Words(text, tints);
        let style = StyleRefinement::default();
        return Inked { style, ink }.into_any();
    }
    tinted(text, &tints).into_any_element()
}

fn tinted(text: SharedString, tints: &Tints) -> StyledText {
    let marks = tints.iter().map(|(at, tint)| (at.clone(), (*tint).into()));
    StyledText::new(text).with_highlights(marks)
}

pub(super) fn symbol(file: &'static str, size: Pixels, color: u32) -> Part<gpui::Svg> {
    part(gpui::svg().path(file), || Ink::Symbol(file))
        .size(size)
        .flex_none()
        .text_color(rgb(color))
}

impl Div {
    pub(super) fn id(self, id: impl Into<ElementId>) -> Part<gpui::Stateful<gpui::Div>> {
        Part {
            element: self.element.id(id),
            ink: self.ink,
        }
    }

    pub(super) fn legend(mut self) -> Self {
        if let Some(Ink::Parts(_, legend)) = &mut self.ink {
            *legend = true;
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
            Some(Ink::Parts(parts, _)) => parts.extend(elements),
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

fn write(text: SharedString, tints: Tints, window: &mut Window, cx: &mut App) -> Option<Laid> {
    let style = window.text_style();
    if style.background_color.is_some()
        || style.underline.is_some()
        || style.strikethrough.is_some()
    {
        return None;
    }
    let digits = (tints.is_empty() && text.as_bytes().first().is_some_and(u8::is_ascii_digit))
        .then(|| (text.clone(), style.to_run(text.len())));
    let mut text = tinted(text, &tints);
    let (id, _) = text.request_layout(None, None, window, cx);
    let layout = text.layout().clone();
    Some(Laid {
        id,
        style: Style::default(),
        matter: Matter::Text(layout, style.text_align, style.color, tints, digits),
    })
}

struct Laid {
    id: LayoutId,
    style: Style,
    matter: Matter,
}

enum Matter {
    Parts(Vec<Laid>, bool),
    Text(
        TextLayout,
        TextAlign,
        Hsla,
        Tints,
        Option<(SharedString, gpui::TextRun)>,
    ),
    Paint(Paint, f32),
    Fitted(Fit),
    Stepped(Steps),
    Scene(Arc<Drawing>, TextStyleRefinement),
    Image(Arc<RenderImage>, &'static ObjectFit),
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
        return write(text, vec![], window, cx);
    }
    let Inked { style: own, ink } = element.downcast_mut::<Inked>()?;
    if let Ink::Words(text, tints) = ink {
        return write(text.clone(), std::mem::take(tints), window, cx);
    }
    let mut style = Style::default();
    style.refine(own);
    let mut text = around.clone();
    text.refine(&style.text);
    let mut ids = vec![];
    let matter = match ink {
        Ink::Parts(parts, legend) => {
            window.with_text_style(Some(style.text.clone()), |window| {
                let parts: Option<Vec<_>> = parts
                    .iter_mut()
                    .map(|part| lay(part, &text, window, cx))
                    .collect();
                let parts = parts?;
                ids.extend(parts.iter().map(|part| part.id));
                Some(Matter::Parts(parts, *legend))
            })?
        }
        Ink::Paint(paint, scale) => Matter::Paint(paint.clone(), *scale),
        Ink::Fitted(fit) => Matter::Fitted(fit.clone()),
        Ink::Stepped(steps) => Matter::Stepped(steps.clone()),
        Ink::Scene(scene) => Matter::Scene(scene.clone(), text),
        Ink::Image(image, fit) => {
            if style.size.width == Length::Auto || style.size.height == Length::Auto {
                return None;
            }
            let size = image.size(0);
            style.aspect_ratio = Some(size.width.0 as f32 / size.height.0 as f32);
            Matter::Image(image.clone(), fit)
        }
        Ink::Symbol(file) => Matter::Symbol(file),
        Ink::Words(..) => return None,
    };
    let id = window.request_layout(style.clone(), ids, cx);
    Some(Laid { id, style, matter })
}

struct Press {
    corner: Pos,
    sheet: Sheet,
}

impl Press {
    fn add(
        &mut self,
        part: Laid,
        clip: Option<Bounds<Pixels>>,
        legend: bool,
        opacity: f32,
        window: &mut Window,
    ) -> Option<()> {
        let Laid { id, style, matter } = part;
        if style.visibility == Visibility::Hidden || style.display == Display::None {
            return Some(());
        }
        let bounds = window.layout_bounds(id) - self.corner;
        let opacity = opacity * style.opacity.unwrap_or(1.);
        let legend = legend || matches!(matter, Matter::Parts(_, true));
        let (below, above) = plates(&style, bounds, opacity, window.rem_size());
        for stamp in below {
            self.sheet.add(bounds, clip, legend, stamp);
        }
        let around = clip;
        let mask = style.overflow_mask(bounds, window.rem_size());
        let clip = match (clip, mask.map(|mask| mask.bounds)) {
            (Some(clip), Some(mask)) => Some(clip.intersect(&mask)),
            (clip, mask) => mask.or(clip),
        };
        let mut stamp = |bounds, stamp| self.sheet.add(bounds, clip, legend, stamp);
        match matter {
            Matter::Parts(parts, _) => {
                for part in parts {
                    self.add(part, clip, legend, opacity, window)?;
                }
            }
            Matter::Text(layout, align, color, tints, digits) => {
                let height = layout.line_height();
                let mut room = bounds;
                let mut from = 0;
                for line in layout.line_layouts() {
                    let whole = &line.unwrapped_layout;
                    let extent = size(whole.width.max(room.size.width), line.size(height).height);
                    let mut text =
                        Line::new(whole, &line.wrap_boundaries, room, height, align, color);
                    if let Some((label, run)) = &digits
                        && whole.len == label.len()
                        && line.wrap_boundaries.is_empty()
                    {
                        text.digits = Some(Box::new(marks::Digits {
                            text: label.clone(),
                            run: run.clone(),
                            layout: whole.clone(),
                        }));
                    }
                    for text in text.tinted(from, &tints, opacity) {
                        stamp(Bounds::new(room.origin, extent), Stamp::Text(text));
                    }
                    room.origin.y += extent.height;
                    from += whole.len + 1;
                }
            }
            Matter::Paint(paint, scale) => {
                paint(
                    bounds,
                    scale,
                    &mut self.sheet.pen(clip, legend, opacity, window),
                );
            }
            Matter::Fitted(fit) => stamp(bounds, Stamp::Fitted(fit, opacity)),
            Matter::Stepped(steps) => {
                for (mut quad, step) in steps(bounds) {
                    quad.background = quad.background.opacity(opacity);
                    stamp(quad.bounds, Stamp::Plate(Box::new(quad), Some(step)));
                }
            }
            Matter::Scene(scene, text) => {
                window.with_text_style(Some(text), |window| {
                    scene.draw(bounds, &mut self.sheet.pen(clip, legend, opacity, window));
                });
            }
            Matter::Image(image, fit) => {
                let bounds = fit.get_bounds(bounds, image.size(0));
                let corners = style
                    .corner_radii
                    .to_pixels(window.rem_size())
                    .clamp_radii_for_quad_size(bounds.size);
                stamp(bounds, Stamp::Image(image, corners, opacity));
            }
            Matter::Symbol(file) => {
                if let Some(color) = style.text.color {
                    stamp(bounds, Stamp::Symbol(file, color.opacity(opacity)));
                }
            }
        }
        if let Some(stamp) = above {
            self.sheet.add(bounds, around, legend, stamp);
        }
        Some(())
    }
}

fn plates(
    style: &Style,
    bounds: Bounds<Pixels>,
    opacity: f32,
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
    let plate = |quad: PaintQuad| {
        let quad = PaintQuad {
            corner_radii: corners,
            border_style: style.border_style,
            ..quad
        };
        Stamp::Plate(Box::new(quad), None)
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

#[derive(Clone, Default, PartialEq)]
pub(super) struct Setting {
    pixels: f32,
    rem: Pixels,
    text: gpui::TextStyle,
}

impl Setting {
    pub(super) fn of(window: &Window) -> Self {
        Self {
            pixels: window.scale_factor(),
            rem: window.rem_size(),
            text: window.text_style(),
        }
    }
}

struct Kept<K> {
    key: K,
    setting: Rc<Setting>,
    print: Option<Rc<Print>>,
}

pub(super) struct Keep<K> {
    kept: Option<Kept<K>>,
    worn: Option<Rc<Print>>,
}

impl<K> Default for Keep<K> {
    fn default() -> Self {
        Self {
            kept: None,
            worn: None,
        }
    }
}

impl<K: PartialEq> Keep<K> {
    pub(super) fn get(
        &mut self,
        key: K,
        setting: &Rc<Setting>,
        window: &mut Window,
        make: impl FnOnce(&K, &mut Window) -> Option<Print>,
    ) -> Option<Rc<Print>> {
        if let Some(kept) = &mut self.kept
            && kept.key == key
            && (Rc::ptr_eq(&kept.setting, setting) || kept.setting == *setting)
        {
            kept.setting = setting.clone();
            return kept.print.clone();
        }
        let print = make(&key, window).map(Rc::new);
        self.kept = Some(Kept {
            key,
            setting: setting.clone(),
            print: print.clone(),
        });
        self.worn = None;
        print
    }

    pub(super) fn print(&self) -> Option<&Rc<Print>> {
        self.kept.as_ref()?.print.as_ref()
    }

    pub(super) fn rewrite(&mut self, before: &str, after: &str, window: &Window) -> Option<()> {
        let start = Instant::now();
        let print = Rc::get_mut(self.kept.as_mut()?.print.as_mut()?)?;
        print.sheet.rewrite(before, after, window)?;
        print.cost = start.elapsed();
        Some(())
    }

    pub(super) fn made_in(&self, setting: &Rc<Setting>) -> Option<&Rc<Print>> {
        let kept = self.kept.as_ref();
        kept.filter(|kept| Rc::ptr_eq(&kept.setting, setting))?
            .print
            .as_ref()
    }

    pub(super) fn park(&mut self) -> usize {
        self.worn = None;
        self.print().map_or(0, |print| print.weight())
    }

    pub(super) fn blank(&self) -> bool {
        self.kept.is_none()
    }

    pub(super) fn clear(&mut self) {
        self.worn = self.print().cloned().or(self.worn.take());
        self.kept = None;
    }

    #[cfg(test)]
    pub(super) fn holding(key: K, print: Print) -> Self {
        let kept = Some(Kept {
            key,
            setting: Rc::default(),
            print: Some(Rc::new(print)),
        });
        Self { kept, worn: None }
    }
}

pub(super) struct Print {
    pub(super) sheet: Sheet,
    cost: Duration,
}

impl Print {
    pub(super) fn new(
        room: gpui::Size<Pixels>,
        scale: f32,
        window: &mut Window,
        cx: &mut App,
        make: impl FnOnce(&mut App) -> Option<Div>,
    ) -> Option<Self> {
        let start = Instant::now();
        let sheet = window.with_free_size(|window| {
            let sheet = Self::draw(room, scale, window, cx, make)?;
            if window.places_stencils() {
                sheet.fit(scale, window);
            }
            Some(sheet)
        })?;
        Some(Self {
            cost: start.elapsed(),
            ..Self::of(sheet)
        })
    }

    fn draw(
        room: gpui::Size<Pixels>,
        scale: f32,
        window: &mut Window,
        cx: &mut App,
        make: impl FnOnce(&mut App) -> Option<Div>,
    ) -> Option<Sheet> {
        PRINTING.set(Some(scale));
        let mut whole = div()
            .w(room.width)
            .h(room.height)
            .children(make(cx))
            .into_any_element();
        PRINTING.set(None);
        let whole = lay(&mut whole, &TextStyleRefinement::default(), window, cx)?;
        window.compute_layout(whole.id, room.map(AvailableSpace::Definite), cx);
        let mut press = Press {
            corner: window.layout_bounds(whole.id).origin,
            sheet: Sheet::default(),
        };
        press.add(whole, None, false, 1., window)?;
        Some(press.sheet)
    }

    pub(super) fn of(sheet: Sheet) -> Self {
        Self {
            sheet,
            cost: Duration::ZERO,
        }
    }

    pub(super) fn cut(&self, scale: f32, window: &mut Window) {
        window.with_free_size(|window| {
            if window.places_stencils() {
                self.sheet.fit(scale, window);
            }
        });
    }

    pub(super) fn cost(&self) -> Duration {
        self.cost
    }

    pub(super) fn weight(&self) -> usize {
        size_of::<Self>() + self.sheet.weight()
    }

    pub(super) fn show(self: &Rc<Self>, pose: Pose) -> gpui::Canvas<()> {
        let print = self.clone();
        canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| print.paint(bounds.origin, pose, window, cx),
        )
        .size_full()
    }

    pub(super) fn paint(&self, corner: Pos, pose: Pose, window: &mut Window, cx: &mut App) {
        window.with_free_size(|window| self.sheet.paint(corner, pose, window, cx));
    }
}

pub(super) struct Pile {
    prints: Vec<Rc<Print>>,
    reach: Bounds<Pixels>,
    stack: OnceCell<Rc<gpui::Stack>>,
}

impl Pile {
    pub(super) fn new(prints: Vec<Rc<Print>>) -> Self {
        let reach = prints.iter().map(|print| print.sheet.reach());
        Self {
            reach: reach.reduce(|a, b| a.union(&b)).unwrap_or_default(),
            prints,
            stack: OnceCell::new(),
        }
    }

    pub(super) fn paint(&self, corner: Pos, pose: Pose, window: &mut Window, cx: &mut App) {
        let sheets = self.prints.iter().map(|print| &print.sheet);
        window.with_free_size(|window| {
            marks::paint(sheets, self.reach, &self.stack, (corner, pose), window, cx);
        });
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
        let (below, above) = plates(&style, bounds, 0.5, px(16.));
        assert!(below.is_empty());
        let Some(Stamp::Plate(quad, _)) = above else {
            panic!("a border is a quad");
        };
        assert_eq!(quad.border_color, white.opacity(0.5));
        assert_eq!(quad.background, gpui::white().opacity(0.).into());
    }

    #[test]
    fn only_a_print_takes_a_card_apart() {
        assert!(div().child("live").ink.is_none());
        PRINTING.set(Some(1.));
        let mut part = div().legend().child("text").child(div()).id("body");
        PRINTING.set(None);
        assert!(part.element.interactivity().element_id.is_some());
        let Some(Ink::Parts(parts, legend)) = &mut part.ink else {
            panic!("it must know its parts");
        };
        assert!(*legend);
        assert!(parts[0].downcast_mut::<&'static str>().is_some());
        assert!(parts[1].downcast_mut::<Inked>().is_some());
    }
}
