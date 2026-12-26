use super::{
    marks::{Fit, Line, Pen, Pose, Sheet, Stamp, Tape},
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
    cell::{Cell, RefCell},
    sync::Arc,
    time::{Duration, Instant},
};

pub(super) type Div = Part<gpui::Div>;
type Paint = Rc<dyn Fn(Bounds<Pixels>, f32, &mut Pen)>;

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
    Parts(Vec<AnyElement>, bool),
    Paint(Paint, f32),
    Fitted(Fit),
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
            sheet.paint(bounds.origin, Pose::STILL, window, cx);
        },
    );
    part(element, || Ink::Paint(ink, scale))
}

pub(super) fn fitted(
    scale: f32,
    draw: impl Fn(Bounds<Pixels>, f32, f32) -> Vec<PaintQuad> + 'static,
) -> Part<gpui::Canvas<()>> {
    let fit: Fit = Rc::new(move |bounds, growth, pixels| draw(bounds, scale * growth, pixels));
    let ink = fit.clone();
    let element = canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            for quad in fit(bounds, 1., window.scale_factor()) {
                window.paint_quad(quad);
            }
        },
    );
    part(element, || Ink::Fitted(ink))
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
            sheet.paint(bounds.origin, Pose::STILL, window, cx);
        },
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
    Parts(Vec<Laid>, bool),
    Text(TextLayout, TextAlign, Hsla),
    Paint(Paint, f32),
    Fitted(Fit),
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
            Matter::Paint(paint, scale) => {
                paint(
                    bounds,
                    scale,
                    &mut self.sheet.pen(clip, legend, opacity, window),
                );
            }
            Matter::Fitted(fit) => stamp(bounds, Stamp::Fitted(fit, opacity)),
            Matter::Scene(scene, text) => {
                window.with_text_style(Some(text), |window| {
                    scene.draw(bounds, &mut self.sheet.pen(clip, legend, opacity, window));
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
            Matter::Image(_) => return None,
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
        Stamp::Plate(Box::new(PaintQuad {
            corner_radii: corners,
            border_style: style.border_style,
            ..quad
        }))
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

#[derive(Clone, PartialEq)]
struct Setting {
    pixels: f32,
    rem: Pixels,
    text: gpui::TextStyle,
}

impl Setting {
    fn of(window: &Window) -> Self {
        Self {
            pixels: window.scale_factor(),
            rem: window.rem_size(),
            text: window.text_style(),
        }
    }
}

struct Kept<K> {
    key: K,
    setting: Setting,
    print: Option<Rc<Print>>,
}

pub(super) struct Keep<K>(Option<Kept<K>>);

impl<K> Default for Keep<K> {
    fn default() -> Self {
        Self(None)
    }
}

impl<K: PartialEq> Keep<K> {
    pub(super) fn get(
        &mut self,
        key: K,
        window: &mut Window,
        make: impl FnOnce(&K, &mut Window) -> Option<Print>,
    ) -> Option<Rc<Print>> {
        let setting = Setting::of(window);
        if let Some(kept) = &self.0
            && kept.key == key
            && kept.setting == setting
        {
            return kept.print.clone();
        }
        let print = make(&key, window).map(Rc::new);
        self.0 = Some(Kept {
            key,
            setting,
            print: print.clone(),
        });
        print
    }

    pub(super) fn print(&self) -> Option<&Rc<Print>> {
        self.0.as_ref()?.print.as_ref()
    }

    pub(super) fn clear(&mut self) {
        self.0 = None;
    }

    #[cfg(test)]
    pub(super) fn holding(key: K, print: Print) -> Self {
        Self(Some(Kept {
            key,
            setting: Setting {
                pixels: 1.,
                rem: px(16.),
                text: gpui::TextStyle::default(),
            },
            print: Some(Rc::new(print)),
        }))
    }
}

pub(super) struct Print {
    bounds: Bounds<Pixels>,
    sheet: Sheet,
    tape: RefCell<Option<(Tape, Pos, Pose)>>,
    turns: Cell<(Pose, u8)>,
    cost: Cell<[Duration; 2]>,
}

impl Print {
    const STAY: u8 = 3;
    const REST: u8 = 8;

    pub(super) fn new(
        room: gpui::Size<Pixels>,
        window: &mut Window,
        cx: &mut App,
        make: impl FnOnce(&mut App) -> Option<Div>,
    ) -> Option<Self> {
        let start = Instant::now();
        let sheet = window.with_free_size(|window| Self::draw(room, window, cx, make))?;
        let print = Self::of(sheet);
        print.cost.set([start.elapsed(), Duration::ZERO]);
        Some(print)
    }

    fn draw(
        room: gpui::Size<Pixels>,
        window: &mut Window,
        cx: &mut App,
        make: impl FnOnce(&mut App) -> Option<Div>,
    ) -> Option<Sheet> {
        PRINTING.set(true);
        let mut whole = div()
            .w(room.width)
            .h(room.height)
            .children(make(cx))
            .into_any_element();
        PRINTING.set(false);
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
            bounds: sheet.reach(),
            sheet,
            tape: RefCell::default(),
            turns: Cell::new((Pose::STILL, 0)),
            cost: Cell::default(),
        }
    }

    fn rests(&self, pose: Pose) -> bool {
        self.turns.get() == (pose, Self::REST)
    }

    pub(super) fn cost(&self) -> Duration {
        self.cost.get().iter().sum()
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
        let (last, turns) = self.turns.get();
        let turns = if last == pose { turns + 1 } else { 0 };
        self.turns.set((pose, turns.min(Self::REST)));
        let bounds = Bounds::new(
            corner + self.bounds.origin * pose.scale,
            self.bounds.size.map(|v| v * pose.scale),
        );
        if bounds.intersects(&window.content_mask().bounds) {
            window.with_free_size(|window| {
                if turns < Self::STAY || !self.play(corner, bounds, pose, window, cx) {
                    self.sheet.paint(corner, pose, window, cx);
                }
            });
        }
    }

    fn play(
        &self,
        corner: Pos,
        bounds: Bounds<Pixels>,
        pose: Pose,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let pixels = window.scale_factor();
        let whole = |v: Pixels| {
            let v = f32::from(v) * pixels;
            (v - v.round()).abs() < 1e-3
        };
        if !whole(corner.x) || !whole(corner.y) {
            return false;
        }
        let mut kept = self.tape.borrow_mut();
        let old = kept.take().filter(|(.., made)| *made == pose);
        let (tape, place, _) = kept.insert(old.unwrap_or_else(|| {
            let start = Instant::now();
            let outside = bounds.origin.map(|v| f32::from(-v) * pixels);
            let place = corner + outside.map(|v| px(v.ceil().max(0.) / pixels));
            let tape = self.sheet.record(place, pose, window, cx);
            self.cost.set([self.cost.get()[0], start.elapsed()]);
            (tape, place, pose)
        }));
        if !(self.sheet).play(tape, corner - *place, corner, pose, window, cx) {
            *kept = None;
        }
        true
    }
}

pub(super) type Placed = (Rc<Print>, Pos, Pose);

struct Pile {
    prints: Vec<Placed>,
    tape: Option<gpui::Recording>,
    seen: bool,
}

#[derive(Default)]
pub(super) struct Piles(Vec<Pile>);

impl Piles {
    const LEAST: usize = 8;

    pub(super) fn turn(&mut self) {
        self.0.retain_mut(|pile| std::mem::take(&mut pile.seen));
    }

    pub(super) fn paint(&mut self, prints: &[Placed], window: &mut Window, cx: &mut App) {
        let rests = |(print, _, pose): &Placed| print.rests(*pose);
        for run in prints.chunk_by(|a, b| rests(a) && rests(b)) {
            if run.len() < Self::LEAST || !self.play(run, window, cx) {
                Self::lay(run, window, cx);
            }
        }
    }

    fn lay(run: &[Placed], window: &mut Window, cx: &mut App) {
        for (print, corner, pose) in run {
            print.paint(*corner, *pose, window, cx);
        }
    }

    fn play(&mut self, run: &[Placed], window: &mut Window, cx: &mut App) -> bool {
        let pixels = window.scale_factor();
        let moved = |(old, new): (&Placed, &Placed)| {
            (new.1 - old.1).map(|v| (f32::from(v) * pixels).round() as i32)
        };
        let same = |pile: &&mut Pile| {
            let mut pairs = pile.prints.iter().zip(run);
            let by = pairs.clone().next().map(moved);
            pile.prints.len() == run.len()
                && pairs.all(|(old, new)| {
                    Rc::ptr_eq(&old.0, &new.0) && old.2 == new.2 && Some(moved((old, new))) == by
                })
        };
        let Some(pile) = self.0.iter_mut().find(same) else {
            self.0.push(Pile {
                prints: run.to_vec(),
                tape: None,
                seen: true,
            });
            return false;
        };
        pile.seen = true;
        let tape = (pile.tape)
            .get_or_insert_with(|| window.record(|window| Self::lay(&pile.prints, window, cx)));
        let played = window.paint_recording(tape, run[0].1 - pile.prints[0].1);
        if !played {
            pile.tape = None;
        }
        played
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
        let Some(Stamp::Plate(quad)) = above else {
            panic!("a border is a quad");
        };
        assert_eq!(quad.border_color, white.opacity(0.5));
        assert_eq!(quad.background, gpui::white().opacity(0.).into());
    }

    #[test]
    fn only_a_print_takes_a_card_apart() {
        assert!(div().child("live").ink.is_none());
        PRINTING.set(true);
        let mut part = div().legend().child("text").child(div()).id("body");
        PRINTING.set(false);
        assert!(part.element.interactivity().element_id.is_some());
        let Some(Ink::Parts(parts, legend)) = &mut part.ink else {
            panic!("it must know its parts");
        };
        assert!(*legend);
        assert!(parts[0].downcast_mut::<&'static str>().is_some());
        assert!(parts[1].downcast_mut::<Inked>().is_some());
    }
}
