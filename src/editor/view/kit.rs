use super::{
    palette::{
        ASH, CORNER, CREAM, CREASE, DROP_DARK, FADED, FIELD, HEADING, INK, LOW, ORANGE, PRESS,
        ROYAL, SAYING, SHADE, SLIP, TOP, WORD, blend,
    },
    *,
};
use gpui::{App, BoxShadow, Entity, EntityId, Global, SharedString};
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
    bold(text, HEADING)
}

pub(super) fn said(text: impl Into<String>) -> Div {
    div()
        .text_size(px(SAYING))
        .text_color(rgb(FADED))
        .child(text.into())
}

const EDGE: u32 = 0x0b1d33a0;
const BELOW: u32 = 0x0b1d3360;

fn dark() -> gpui::Hsla {
    gpui::Hsla::from(rgb(INK)).opacity(DROP_DARK)
}

pub(super) fn cast(depth: f32) -> Vec<BoxShadow> {
    vec![BoxShadow::new(px(0.), px(depth), dark())]
}

pub(super) fn under_bar() -> Div {
    let line = |top: f32, high: f32, ink: u32| {
        let line = div().absolute().left_0().right_0().top(px(top)).h(px(high));
        line.bg(rgba(ink))
    };
    let strip = div().absolute().top(px(BAR)).left_0().right_0();
    let strip = strip.h(px(LOW + 1.));
    strip.child(line(0., 1., EDGE)).child(line(1., LOW, BELOW))
}

fn pill(text: impl Into<String>) -> Div {
    row()
        .relative()
        .flex_none()
        .justify_center()
        .h(px(PRESS))
        .px(px(14.))
        .rounded_full()
        .child(bold(text, WORD))
}

pub(super) fn button<T: 'static>(
    text: impl Into<String>,
    face: u32,
    cx: &Context<T>,
    press: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> Div {
    pill(text)
        .bg(rgb(face))
        .hover(move |s| s.bg(rgb(blend(face, INK, 0.1))))
        .cursor_pointer()
        .text_color(rgb(INK))
        .on_mouse_down(MouseButton::Left, pressed(cx, press))
}

pub(super) fn quiet_button<T: 'static>(
    text: impl Into<String>,
    cx: &Context<T>,
    press: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> Div {
    pill(text)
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
    pill(text).cursor_default().text_color(rgb(FADED))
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
        .size(px(20.))
        .rounded_full()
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
    row().mt(px(8.)).gap(px(8.))
}

pub(in crate::editor) fn line_input(
    window: &mut Window,
    cx: &mut Context<InputState>,
) -> InputState {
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

pub(in crate::editor) fn probed(line: &Entity<InputState>, cx: &App) -> bool {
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

fn well() -> Div {
    row()
        .flex_1()
        .min_w_0()
        .h(px(FIELD))
        .px(px(12.))
        .gap(px(8.))
        .rounded(px(CORNER))
        .bg(rgb(CREASE))
        .text_color(rgb(INK))
        .text_size(px(SAYING))
}

fn line(input: &Entity<InputState>, hint: &'static str, live: bool, cx: &App) -> Div {
    let text = input.read(cx).value();
    let hint = text.is_empty().then(|| {
        row()
            .absolute()
            .inset_0()
            .text_color(rgb(FADED))
            .child(one_line(div()).child(hint))
    });
    let line = if live {
        let look = |line: Input| {
            line.pl_0()
                .pr_0()
                .text_size(px(SAYING))
                .text_color(rgb(INK))
        };
        written_line(input, look)
    } else {
        one_line(div()).child(text)
    };
    line.relative().flex_1().min_w_0().children(hint)
}

pub(super) fn field(input: &Entity<InputState>, hint: &'static str, live: bool, cx: &App) -> Div {
    well().child(line(input, hint, live, cx))
}

pub(super) fn search<T: 'static>(
    input: &Entity<InputState>,
    hint: &'static str,
    live: bool,
    clear: fn(&mut T, &mut Window, &mut Context<T>),
    cx: &Context<T>,
) -> Div {
    let clears = live && !input.read(cx).value().is_empty();
    well()
        .child(symbol("search.svg", px(15.), FADED))
        .child(line(input, hint, live, cx))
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
        .gap(px(8.))
        .bg(rgb(CREAM))
        .text_color(rgb(INK))
        .shadow(cast(LOW))
        .occlude()
}

pub(super) fn rim() -> Vec<BoxShadow> {
    vec![BoxShadow::new(px(0.), px(1.5), dark()).spread_radius(px(LOW - 1.5))]
}

pub(super) fn slip() -> Div {
    column()
        .rounded(px(SLIP))
        .bg(rgb(CREAM))
        .shadow(rim())
        .text_color(rgb(INK))
        .text_size(px(SAYING))
        .occlude()
}

pub(super) fn wide_slip(width: f32) -> Div {
    slip().w(px(width)).gap(px(6.)).px(px(18.)).py(px(16.))
}

pub(super) fn notice(title: impl Into<String>, reason: impl Into<String>, close: Div) -> Div {
    let head = row()
        .items_start()
        .gap(px(8.))
        .child(headline(title).flex_1().min_w_0())
        .child(close.mr(px(-6.)));
    wide_slip(308.).child(head).child(said(reason))
}

pub(super) fn warning(text: impl Into<String>) -> Div {
    row()
        .gap(px(10.))
        .child(dot(ORANGE))
        .child(div().min_w_0().child(text.into()))
}

pub(super) const QUESTION: f32 = 396.;

pub(super) fn question(
    head: impl Into<String>,
    notes: impl IntoIterator<Item = String>,
    answers: impl IntoIterator<Item = Div>,
) -> Div {
    wide_slip(QUESTION)
        .child(headline(head))
        .children(notes.into_iter().map(said))
        .child(buttons().children(answers))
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
    let ring = div().absolute().inset(px(-4.)).rounded_full().border_2();
    button.when(marked, |s| s.child(ring.border_color(rgb(INK))))
}

pub(super) const SOON: Duration = Duration::from_millis(250);

struct Tip(SharedString);

impl Render for Tip {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let width = (window.viewport_size().width - px(60.)).clamp(px(64.), px(300.));
        let tip = tip().m_3().max_w(width);
        div().child(tip.font_family(fonts::TEXT).child(self.0.clone()))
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
        .tooltip_show_delay(wait)
        .tooltip(move |_, cx| cx.new(|_| Tip(text.clone())).into())
}

pub(super) fn complaint(why: &str) -> Div {
    let sign = dot(palette::RED).size(px(7.)).mt(px(5.));
    let why = div().min_w_0().child(why.to_owned());
    row().items_start().gap(px(7.)).child(sign).child(why)
}

pub(super) fn tip() -> Div {
    div()
        .px(px(10.))
        .py(px(5.))
        .rounded(px(CORNER))
        .bg(rgb(INK))
        .text_color(rgb(CREAM))
        .text_size(px(WORD))
}

pub(super) fn aside(text: impl Into<String>) -> Div {
    div().text_color(rgb(ASH)).child(text.into())
}
