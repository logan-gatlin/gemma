use super::{
    palette::{CREAM, CREASE, FADED, FIELD_EDGE, FOCUS, INK, IVORY, ORANGE, ROYAL, SHADE, blend},
    *,
};
use gpui::{App, BoxShadow, Entity, EntityId, Focusable, Global, SharedString};
use gpui_component::{
    Theme, ThemeMode,
    input::{Input, InputEvent, InputState},
};
use std::collections::VecDeque;

impl Editor {
    pub fn dress(cx: &mut App) {
        Theme::change(ThemeMode::Dark, None, cx);
        Theme::update(cx, |theme| {
            theme.font_family = fonts::TEXT.into();
            theme.mono_font_family = fonts::CODE.into();
            theme.caret = rgb(ROYAL).into();
            theme.selection = gpui::Hsla::from(rgb(ROYAL)).opacity(0.3);
        });
    }
}

pub(super) fn row() -> Div {
    div().flex().items_center()
}

pub(super) fn column() -> Div {
    div().flex().flex_col()
}

pub(super) fn one_line(text: Div) -> Div {
    text.min_w_0().truncate()
}

pub(super) fn bold(text: impl Into<String>, size: f32) -> Div {
    div()
        .font_family(fonts::TITLE)
        .font_weight(FontWeight::BOLD)
        .text_size(px(size))
        .child(text.into())
}

pub(super) fn headline(text: impl Into<String>) -> Div {
    heading(text, Text::SECTION.size).line_height(px(Text::SECTION.line))
}

pub(super) const HEADING: f32 = 14.;
pub(super) const SAYING: f32 = 13.;
pub(super) const WORD: f32 = 12.;
pub(super) const SMALL_WORD: f32 = 11.;
pub(super) const SIDE_WORD: f32 = 10.5;
pub(super) const RIM: f32 = 4.;
pub(super) const LOW: f32 = 4.;
pub(super) const DROP: f32 = 8.;
pub(super) const DROP_DARK: f32 = 0.35;
pub(super) const TOP: f32 = 56.;
pub(super) const PRESS: f32 = 28.;
pub(super) const FIELD: f32 = 36.;
pub(super) const CORNER: f32 = 8.;

pub(super) const TIGHT: f32 = 4.;
pub(super) const SMALL_GAP: f32 = 6.;
pub(super) const SPACE: f32 = 8.;
pub(super) const FORM_GAP: f32 = 10.;
pub(super) const PAD: f32 = 12.;
pub(super) const INSET: f32 = 16.;
pub(super) const SECTION: f32 = 24.;
pub(super) const PAGE_MARGIN: f32 = 40.;
pub(super) const ENTRY_HEIGHT: f32 = 34.;
pub(super) const PANEL_WIDTH: f32 = 320.;

#[derive(Clone, Copy)]
pub(super) struct Text {
    pub size: f32,
    pub line: f32,
}

pub(super) const fn text(size: f32, line: f32) -> Text {
    Text { size, line }
}

impl Text {
    pub const TITLE: Self = text(28., 48.);
    pub const LARGE_TITLE: Self = text(36., 56.);
    pub const SECTION: Self = text(18., 26.);
    pub const LARGE_SECTION: Self = text(22., 32.);
    pub const INTRO: Self = text(HEADING, 28.);
    pub const LARGE_INTRO: Self = text(16., 32.);
    pub const NAME: Self = text(HEADING, 20.);
    pub const LARGE_NAME: Self = text(15., 21.);
    pub const CAPTION: Self = text(SAYING, 19.);
    pub const BODY: Self = text(15., 22.);
    pub const LEAD: Self = text(17., 25.);
    pub const LARGE_LEAD: Self = text(19., 28.);
}

pub(super) const CONTROL_RADIUS: f32 = 7.;
pub(super) const BAND_RADIUS: f32 = 12.;
pub(super) const SHEET_RADIUS: f32 = 3.;

pub(super) fn heading(text: impl Into<String>, size: f32) -> Div {
    div()
        .font_family(fonts::SLAB)
        .font_weight(fonts::NAME)
        .text_size(px(size))
        .child(text.into())
}

pub(super) fn outline(radius: f32, color: u32) -> Div {
    div()
        .absolute()
        .inset_0()
        .rounded(px(radius))
        .border_1()
        .border_color(rgb(color))
}

pub(super) fn focus_ring(radius: f32, focus: Option<gpui::FocusHandle>) -> gpui::Canvas<()> {
    let ring = canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            if focus.as_ref().is_none_or(|focus| focus.is_focused(window)) {
                window.paint_quad(
                    gpui::outline(bounds, rgb(FOCUS), gpui::BorderStyle::Solid)
                        .corner_radii(px(radius + TIGHT))
                        .border_widths(px(2.)),
                );
            }
        },
    );
    ring.absolute().inset(px(-TIGHT))
}

pub(super) fn entry_frame(input: &Entity<InputState>, live: bool, cx: &App) -> Div {
    row()
        .relative()
        .min_w_0()
        .h(px(FIELD))
        .px(px(PAD))
        .gap(px(SPACE))
        .rounded(px(CONTROL_RADIUS))
        .bg(rgb(IVORY))
        .child(outline(CONTROL_RADIUS, FIELD_EDGE))
        .font_family(fonts::TITLE)
        .text_size(px(HEADING))
        .text_color(rgb(INK))
        .when(live, |s| {
            s.child(focus_ring(CONTROL_RADIUS, Some(input.focus_handle(cx))))
        })
}

fn action_shape() -> Div {
    row()
        .relative()
        .justify_center()
        .flex_none()
        .h(px(FIELD))
        .px(px(INSET))
        .gap(px(SPACE))
        .rounded(px(CONTROL_RADIUS))
}

pub(super) fn action(face: u32) -> Div {
    active(action_shape(), face)
}

fn active(button: Div, face: u32) -> Div {
    button
        .bg(rgb(face))
        .hover(move |s| s.bg(rgb(blend(face, INK, 0.1))))
        .text_color(rgb(INK))
        .cursor_pointer()
}

pub(super) fn plus(color: u32) -> Div {
    let bar = || div().absolute().rounded_full().bg(rgb(color));
    div()
        .relative()
        .flex_none()
        .size(px(14.))
        .child(bar().left_0().right_0().top(px(5.75)).h(px(2.5)))
        .child(bar().top_0().bottom_0().left(px(5.75)).w(px(2.5)))
}

pub(super) fn said(text: impl Into<String>) -> Div {
    div()
        .text_size(px(SAYING))
        .text_color(rgb(FADED))
        .child(text.into())
}

fn dark() -> gpui::Hsla {
    gpui::Hsla::from(rgb(INK)).opacity(DROP_DARK)
}

pub(super) fn cast(depth: f32) -> Vec<BoxShadow> {
    vec![BoxShadow::new(px(0.), px(depth), dark())]
}

fn compact(text: impl Into<String>) -> Div {
    action_shape()
        .h(px(PRESS))
        .px(px(PAD))
        .child(bold(text, SAYING))
}

pub(super) fn action_button<T: 'static>(
    text: impl Into<String>,
    face: u32,
    cx: &Context<T>,
    press: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> Div {
    action(face)
        .child(bold(text, HEADING))
        .on_mouse_down(MouseButton::Left, pressed(cx, press))
}

pub(super) fn button<T: 'static>(
    text: impl Into<String>,
    face: u32,
    cx: &Context<T>,
    press: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> Div {
    active(compact(text), face).on_mouse_down(MouseButton::Left, pressed(cx, press))
}

pub(super) fn careful_button<T: 'static>(
    text: impl Into<String>,
    face: u32,
    cx: &Context<T>,
    press: impl Fn(&mut T, &MouseDownEvent, &mut Window, &mut Context<T>) + 'static,
) -> Div {
    let pressed = cx.listener(move |this, e, window, cx| {
        cx.stop_propagation();
        press(this, e, window, cx);
        cx.notify();
    });
    active(compact(text), face).on_mouse_down(MouseButton::Left, pressed)
}

pub(super) fn quiet_button<T: 'static>(
    text: impl Into<String>,
    cx: &Context<T>,
    press: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> Div {
    compact(text)
        .hover(|s| s.bg(rgb(CREASE)))
        .cursor_pointer()
        .on_mouse_down(MouseButton::Left, pressed(cx, press))
}

pub(super) fn switch<T: 'static>(
    text: impl Into<String>,
    on: bool,
    cx: &Context<T>,
    press: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> Div {
    let switch = quiet_button(text, cx, press);
    switch.when(on, |s| {
        s.bg(rgb(INK))
            .text_color(rgb(CREAM))
            .hover(|s| s.bg(rgb(SHADE)))
    })
}

pub(super) fn dead_button(text: impl Into<String>) -> Div {
    compact(text).cursor_default().text_color(rgb(FADED))
}

pub(super) fn dot(color: u32) -> Div {
    div().flex_none().size(px(9.)).rounded_full().bg(rgb(color))
}

pub(super) fn cross<T: 'static>(
    ink: u32,
    cx: &Context<T>,
    press: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> Div {
    round("close.svg", 9., ink, cx, press)
}

pub(super) fn icon_button<T: 'static>(
    name: &'static str,
    size: f32,
    ink: u32,
    cx: &Context<T>,
    press: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> Div {
    round(name, size, ink, cx, press).size(px(PRESS))
}

fn round<T: 'static>(
    name: &'static str,
    size: f32,
    ink: u32,
    cx: &Context<T>,
    press: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> Div {
    row()
        .flex_none()
        .justify_center()
        .size(px(22.))
        .rounded(px(CONTROL_RADIUS))
        .hover(move |s| s.bg(gpui::Hsla::from(rgb(ink)).opacity(0.18)))
        .cursor_pointer()
        .child(symbol(name, px(size), ink))
        .on_mouse_down(MouseButton::Left, pressed(cx, press))
}

fn pressed<T: 'static>(
    cx: &Context<T>,
    press: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> impl Fn(&MouseDownEvent, &mut Window, &mut gpui::App) + 'static {
    cx.listener(move |this, _, window, cx| {
        cx.stop_propagation();
        press(this, window, cx);
        cx.notify();
    })
}

pub(super) fn buttons() -> Div {
    row().flex_wrap().mt(px(SPACE)).gap(px(FORM_GAP))
}

pub(super) fn line_input(window: &mut Window, cx: &mut Context<InputState>) -> InputState {
    InputState::new(window, cx).context_menu(false)
}

#[derive(Default)]
struct Probed(VecDeque<EntityId>);

impl Global for Probed {}

pub(super) fn probe<R>(
    line: &Entity<InputState>,
    cx: &mut App,
    work: impl FnOnce(&mut App) -> R,
) -> R {
    let done = work(cx);
    let lines = &mut cx.default_global::<Probed>().0;
    lines.push_back(line.entity_id());
    cx.defer(|cx| _ = cx.default_global::<Probed>().0.pop_front());
    done
}

fn probed(line: &Entity<InputState>, cx: &App) -> bool {
    let probed = cx.try_global::<Probed>();
    probed.is_some_and(|probed| probed.0.contains(&line.entity_id()))
}

pub(in crate::editor) fn on_change<T: 'static>(
    line: &Entity<InputState>,
    window: &Window,
    cx: &mut Context<T>,
    act: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) {
    cx.subscribe_in(line, window, move |this, line, event, window, cx| {
        if matches!(event, InputEvent::Change) && !probed(line, cx) {
            act(this, window, cx);
        }
    })
    .detach();
}

pub(super) fn written_line(input: &Entity<InputState>, look: impl FnOnce(Input) -> Input) -> Div {
    let asked = input.clone();
    let line = look(Input::new(input).appearance(false));
    div()
        .child(line)
        .on_mouse_down(MouseButton::Right, move |e, window, cx| {
            cx.stop_propagation();
            let ask = AskWriting::new(asked.clone(), e.position, cx);
            window.dispatch_action(Box::new(ask), cx);
        })
}

pub(super) fn entry_text(
    input: &Entity<InputState>,
    hint: impl Into<String>,
    live: bool,
    cx: &App,
) -> Div {
    let text = input.read(cx).value();
    let hint = text.is_empty().then(|| {
        row()
            .absolute()
            .inset_0()
            .text_color(rgb(FADED))
            .child(one_line(div()).child(hint.into()))
    });
    let line = if live {
        let look = |line: Input| {
            line.pl_0()
                .pr_0()
                .text_size(px(HEADING))
                .text_color(rgb(INK))
        };
        written_line(input, look)
    } else {
        one_line(div()).child(text)
    };
    line.relative().flex_1().min_w_0().children(hint)
}

pub(super) fn field(input: &Entity<InputState>, hint: &'static str, live: bool, cx: &App) -> Div {
    entry_frame(input, live, cx)
        .flex_1()
        .child(entry_text(input, hint, live, cx))
}

pub(super) fn search<T: 'static>(
    input: &Entity<InputState>,
    hint: &'static str,
    live: bool,
    clear: fn(&mut T, &mut Window, &mut Context<T>),
    cx: &Context<T>,
) -> Div {
    let clears = live && !input.read(cx).value().is_empty();
    entry_frame(input, live, cx)
        .flex_1()
        .child(symbol("search.svg", px(15.), FADED))
        .child(entry_text(input, hint, live, cx))
        .children(clears.then(|| cross(INK, cx, clear).mr(px(-6.))))
}

pub(super) fn top_row(cx: &App) -> Div {
    row()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(px(BAR + TOP))
        .pt(px(tabs::head(cx)))
        .gap(px(SPACE))
        .bg(rgb(CREAM))
        .text_color(rgb(INK))
        .shadow(cast(LOW))
        .occlude()
}

pub(super) fn rim() -> Vec<BoxShadow> {
    vec![
        BoxShadow::new(px(0.), px(0.), rgb(FIELD_EDGE).into()).spread_radius(px(1.)),
        BoxShadow::new(px(0.), px(6.), gpui::Hsla::from(rgb(INK)).opacity(0.12))
            .blur_radius(px(12.)),
    ]
}

pub(super) fn paper_panel(panel: Div) -> Div {
    panel
        .rounded(px(SHEET_RADIUS))
        .bg(rgb(CREAM))
        .shadow(rim())
        .font_family(fonts::TITLE)
        .text_color(rgb(INK))
        .text_size(px(HEADING))
}

pub(super) fn slip() -> Div {
    paper_panel(column()).occlude()
}

pub(super) fn wide_slip(width: f32) -> Div {
    slip().w(px(width)).gap(px(FORM_GAP)).p(px(INSET))
}

pub(super) fn beside(at: Pos) -> gpui::Anchored {
    let target = Bounds::centered_at(at, size(px(0.), px(FIELD)));
    gpui::anchored()
        .anchor(gpui::Anchor::TopCenter)
        .attach(target, gpui::Anchor::BottomCenter)
        .offset(pos(0., SPACE))
        .snap_to_window_with_margin(px(SPACE))
}

pub(super) fn by_card(
    card: Bounds<Pixels>,
    view: gpui::Size<Pixels>,
    width: Pixels,
) -> gpui::Anchored {
    let room = card.left().max(view.width - card.right());
    let anchor = gpui::anchored().snap_to_window_with_margin(px(SPACE));
    if room >= width + px(16.) {
        anchor
            .attach(card, gpui::Anchor::TopRight)
            .offset(pos(SPACE, 0.))
    } else {
        anchor
            .anchor(gpui::Anchor::TopCenter)
            .attach(card, gpui::Anchor::BottomCenter)
            .offset(pos(0., SPACE))
    }
}

pub(super) fn notice(title: impl Into<String>, reason: impl Into<String>, close: Div) -> Div {
    let text = column()
        .id("notice")
        .min_h_0()
        .overflow_y_scroll()
        .gap(px(FORM_GAP))
        .pr(px(PRESS))
        .child(headline(title).flex_none())
        .child(said(reason).flex_none());
    wide_slip(308.)
        .relative()
        .max_h(px(SLIP_HEIGHT))
        .child(text)
        .child(close.absolute().top(px(INSET)).right(px(FORM_GAP)))
}

pub(super) fn warning(text: impl Into<String>) -> Div {
    row()
        .gap(px(FORM_GAP))
        .child(dot(ORANGE))
        .child(div().min_w_0().child(text.into()))
}

pub(super) const QUESTION: f32 = 396.;
pub(super) const SLIP_HEIGHT: f32 = 268.;

pub(super) fn question(
    head: impl Into<String>,
    notes: impl IntoIterator<Item = String>,
    answers: impl IntoIterator<Item = Div>,
) -> Div {
    let message = column()
        .id("question")
        .min_h_0()
        .overflow_y_scroll()
        .gap(px(FORM_GAP))
        .child(headline(head).flex_none())
        .children(notes.into_iter().map(|note| said(note).flex_none()));
    wide_slip(QUESTION)
        .max_h(px(SLIP_HEIGHT))
        .child(message)
        .child(buttons().flex_none().children(answers))
}

pub(super) fn answered(key: &str, at: &mut usize, count: usize) -> Option<usize> {
    match key {
        "escape" => return Some(0),
        "enter" | "return" | "space" => return Some(*at),
        "up" | "left" => *at = (*at + count - 1) % count,
        "down" | "right" => *at = (*at + 1) % count,
        _ => {}
    }
    None
}

pub(super) fn answer(button: Div, marked: bool) -> Div {
    button.when(marked, |s| s.child(focus_ring(CONTROL_RADIUS, None)))
}

pub(super) const SOON: Duration = Duration::from_millis(250);
const LATER: Duration = Duration::from_secs(1);

struct Tip(SharedString);

impl Render for Tip {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let width = (window.viewport_size().width - px(60.)).clamp(px(64.), px(300.));
        let tip = tip().m_3().max_w(width);
        div().child(tip.child(self.0.clone()))
    }
}

pub(super) fn tip_of(text: String, cx: &mut gpui::App) -> gpui::AnyView {
    cx.new(|_| Tip(text.into())).into()
}

pub(super) fn hints_after(usual: Duration) -> Option<Duration> {
    match settings::tooltips() {
        Tooltips::Fast => Some(usual),
        Tooltips::Slow => Some(LATER),
        Tooltips::Off => None,
    }
}

pub(super) fn tipped(area: Div, id: String, text: &str) -> impl IntoElement + use<> {
    tipped_after(SOON, area, id, text)
}

pub(super) fn tipped_after(
    wait: Duration,
    area: Div,
    id: String,
    text: &str,
) -> impl IntoElement + use<> {
    let text = SharedString::from(text.to_owned());
    area.id(SharedString::from(id))
        .on_hover(|inside, window, _| {
            if !inside {
                window.refresh();
            }
        })
        .when_some(hints_after(wait), |area, wait| {
            area.tooltip_show_delay(wait)
                .tooltip(move |_, cx| cx.new(|_| Tip(text.clone())).into())
        })
}

pub(super) fn complaint(why: &str) -> Div {
    let sign = dot(palette::RED).size(px(7.)).mt(px(5.));
    let why = div().min_w_0().child(why.to_owned());
    row().items_start().gap(px(7.)).child(sign).child(why)
}

pub(super) fn tip() -> Div {
    paper_panel(div())
        .px(px(PAD))
        .py(px(SPACE))
        .bg(rgb(IVORY))
        .text_size(px(SAYING))
}

pub(super) fn aside(text: impl Into<String>) -> Div {
    div().text_color(rgb(FADED)).child(text.into())
}
