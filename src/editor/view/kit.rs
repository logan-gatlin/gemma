use super::*;
pub(super) use gemma::ui_metrics::{AMBER, MINT, RED};
use gpui::SharedString;
use gpui_component::input::{Input, InputState};

pub(super) const BG: u32 = 0x101216;
pub(super) const PANEL: u32 = 0x191c22;
pub(super) const LIT: u32 = 0x2d333e;
pub(super) const EDGE: u32 = 0x38404d;
pub(super) const DIM: u32 = 0x5d6675;
pub(super) const MUTED: u32 = 0xa1a9b9;
pub(super) const TEXT: u32 = 0xf1f4fa;
pub(super) const BLUE: u32 = 0x75baff;
pub(super) const VEIL: u32 = 0x06090ebd;

pub(super) fn row() -> Div {
    div().flex().items_center()
}

pub(super) fn column() -> Div {
    div().flex().flex_col()
}

pub(super) fn label(text: impl Into<String>) -> Div {
    div().font_weight(FontWeight::SEMIBOLD).child(text.into())
}

pub(super) fn muted(text: impl Into<String>) -> Div {
    div()
        .text_size(px(12.))
        .text_color(rgb(MUTED))
        .child(text.into())
}

pub(super) fn button<T: 'static>(
    text: impl Into<String>,
    main: bool,
    cx: &Context<T>,
    press: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> Div {
    let (face, lit, ink) = if main {
        (BLUE, 0x98ccff, BG)
    } else {
        (LIT, 0x404957, TEXT)
    };
    row()
        .flex_none()
        .justify_center()
        .h(px(28.))
        .px(px(10.))
        .rounded(px(6.))
        .bg(rgb(face))
        .hover(move |s| s.bg(rgb(lit)))
        .cursor_pointer()
        .text_color(rgb(ink))
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .child(text.into())
        .on_mouse_down(MouseButton::Left, pressed(cx, press))
}

pub(super) fn dot(color: u32) -> Div {
    div().flex_none().size(px(9.)).rounded_full().bg(rgb(color))
}

pub(super) fn cross<T: 'static>(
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
        .child(symbol("close.svg", px(9.), ink))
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
    row().mt(px(4.)).gap(px(7.)).justify_end()
}

pub(super) fn line_input(window: &mut Window, cx: &mut Context<InputState>) -> InputState {
    InputState::new(window, cx).context_menu(false)
}

pub(super) fn written_line(
    input: &gpui::Entity<InputState>,
    look: impl FnOnce(Input) -> Input,
) -> Div {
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

pub(super) fn field(input: &gpui::Entity<InputState>, apply: Div) -> Div {
    let input = written_line(input, |line| line.text_size(px(13.)));
    let input = input.min_w_0().flex_1().rounded(px(6.)).bg(rgb(BG));
    row().gap(px(6.)).child(input).child(apply)
}

pub(super) fn sheet() -> Div {
    column()
        .rounded(px(10.))
        .bg(rgb(PANEL))
        .border_1()
        .border_color(rgb(EDGE))
        .shadow_lg()
        .text_size(px(13.))
        .occlude()
}

pub(super) fn panel(width: f32) -> Div {
    sheet().w(px(width)).gap(px(8.)).p(px(12.))
}

pub(super) fn question(
    title: impl Into<String>,
    notes: impl IntoIterator<Item = String>,
    answers: impl IntoIterator<Item = Div>,
) -> Div {
    panel(340.)
        .child(label(title))
        .children(notes.into_iter().map(muted))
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

pub(super) fn answer(button: Div, marked: bool, loses: bool) -> Div {
    button
        .border_1()
        .border_color(rgb(if marked { BLUE } else { LIT }))
        .when(loses, |s| s.text_color(rgb(RED)))
}

pub(super) const SOON: Duration = Duration::from_millis(250);

struct Tip(SharedString);

impl Render for Tip {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let width = (window.viewport_size().width - px(60.)).clamp(px(64.), px(300.));
        let tip = tip().m_3().max_w(width).text_color(rgb(TEXT));
        div().child(tip.font_family(fonts::TEXT).child(self.0.clone()))
    }
}

pub(super) fn tipped(area: Div, id: String, text: &str) -> impl IntoElement + use<> {
    let text = SharedString::from(text.to_owned());
    area.id(SharedString::from(id))
        .on_hover(|inside, window, _| {
            if !inside {
                window.refresh();
            }
        })
        .tooltip_show_delay(SOON)
        .tooltip(move |_, cx| cx.new(|_| Tip(text.clone())).into())
}

pub(super) fn complaint(why: &str) -> Div {
    label(why.to_owned()).text_color(rgb(RED))
}

pub(super) fn tip() -> Div {
    div()
        .px(px(9.))
        .py(px(5.))
        .rounded(px(6.))
        .bg(rgb(PANEL))
        .border_1()
        .border_color(rgb(EDGE))
        .shadow_md()
        .text_size(px(12.))
}

pub(super) fn corner(cross: Div) -> Div {
    div().absolute().top(px(7.)).right(px(7.)).child(cross)
}
