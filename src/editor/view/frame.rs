use super::{
    kit::{bold, icon_button, one_line, row},
    palette::{CREAM, INK, PRESS, WORD},
    print,
};
use crate::editor::{BAR, Pos, finger::touchable, tabs::set_head};
use gpui::{
    AnyElement, App, Context, CursorStyle, Div, MouseButton, MouseMoveEvent, ResizeEdge, Window,
    WindowButton, canvas, div, prelude::*, px, rgb,
};
use std::mem::take;

const GRIP: f32 = 48.;
const RIM: f32 = 5.;
const CORNER: f32 = 14.;

fn rimmed(window: &Window) -> bool {
    window.is_bare() && !window.is_maximized() && !window.is_fullscreen()
}

pub(in crate::editor) fn on_rim(at: Pos, window: &Window) -> bool {
    let size = window.viewport_size();
    let near = |far: f32| [at.x < px(far), at.x >= size.width - px(far)];
    let foot = |far: f32| at.y >= size.height - px(far);
    let sides = near(RIM).into_iter().any(|near| near) || at.y < px(RIM) || foot(RIM);
    let corners = foot(CORNER) && near(CORNER).into_iter().any(|near| near);
    rimmed(window) && (sides || corners)
}

pub(in crate::editor) fn rims(window: &Window) -> Vec<Div> {
    if !rimmed(window) {
        return vec![];
    }
    let rim = |edge: ResizeEdge, cursor: CursorStyle| {
        let rim = div().absolute().occlude().cursor(cursor);
        rim.child(touchable())
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                cx.stop_propagation();
                window.start_window_resize(edge);
            })
    };
    let across = CursorStyle::ResizeLeftRight;
    let down = CursorStyle::ResizeUpDown;
    let falls = CursorStyle::ResizeUpLeftDownRight;
    let rises = CursorStyle::ResizeUpRightDownLeft;
    let corner = |edge, cursor| rim(edge, cursor).size(px(CORNER));
    vec![
        rim(ResizeEdge::Left, across)
            .left_0()
            .top_0()
            .bottom_0()
            .w(px(RIM)),
        rim(ResizeEdge::Right, across)
            .right_0()
            .top_0()
            .bottom_0()
            .w(px(RIM)),
        rim(ResizeEdge::Top, down)
            .left_0()
            .right_0()
            .top_0()
            .h(px(RIM)),
        rim(ResizeEdge::Bottom, down)
            .left_0()
            .right_0()
            .bottom_0()
            .h(px(RIM)),
        corner(ResizeEdge::BottomLeft, rises).left_0().bottom_0(),
        corner(ResizeEdge::BottomRight, falls).right_0().bottom_0(),
    ]
}

pub(in crate::editor) fn headed(bar: bool, cx: &mut App) {
    set_head(if bar { BAR } else { 0. }, cx);
}

pub(super) fn window_bar<T: 'static>(
    name: Option<String>,
    [before, after]: [Vec<AnyElement>; 2],
    close: fn(&mut T, &mut Window, &mut Context<T>),
    window: &mut Window,
    cx: &mut Context<T>,
) -> print::Div {
    row()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(px(BAR))
        .bg(rgb(CREAM))
        .text_color(rgb(INK))
        .occlude()
        .children(before)
        .child(grip(name, window, cx))
        .children(after)
        .children(window_keys(INK, window, cx, close))
}

pub(super) fn grip(
    name: Option<String>,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let name = name.map(|name| one_line(bold(name, WORD)).pl(px(14.)));
    let bar = row().relative().h_full().flex_1().min_w_0().children(name);
    if !window.is_bare() {
        return bar.into_any_element();
    }
    let held = window.use_keyed_state("grip", cx, |_, _| false);
    let moves = held.clone();
    let follow = canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                let held = phase.capture() && moves.update(cx, |held, _| take(held));
                if held && e.pressed_button == Some(MouseButton::Left) {
                    window.start_window_move();
                }
            });
        },
    );
    bar.min_w(px(GRIP))
        .child(follow.size_0())
        .child(touchable())
        .on_mouse_down(MouseButton::Left, move |e, window, cx| {
            let twice = e.click_count == 2;
            held.update(cx, |held, _| *held = !twice);
            if twice {
                window.zoom_window();
            }
        })
        .on_mouse_down(MouseButton::Right, |e, window, _| {
            window.show_window_menu(e.position);
        })
        .into_any_element()
}

fn sizes(window: &Window, cx: &App) -> [bool; 2] {
    let able = window.window_controls();
    let layout = cx.button_layout();
    let wanted = |button| {
        layout.is_none_or(|layout| {
            [layout.left, layout.right]
                .as_flattened()
                .contains(&Some(button))
        })
    };
    [
        able.minimize && wanted(WindowButton::Minimize),
        able.maximize && wanted(WindowButton::Maximize),
    ]
}

pub(super) fn keys_width(window: &Window, cx: &App) -> f32 {
    let more = sizes(window, cx).into_iter().filter(|shown| *shown).count() as f32;
    14. + PRESS + more * (PRESS + 2.)
}

pub(super) fn window_keys<T: 'static>(
    ink: u32,
    window: &Window,
    cx: &Context<T>,
    close: fn(&mut T, &mut Window, &mut Context<T>),
) -> Option<print::Div> {
    if !window.is_bare() {
        return None;
    }
    let [smaller, larger] = sizes(window, cx);
    let square = if window.is_maximized() {
        "restore.svg"
    } else {
        "enlarge.svg"
    };
    let smaller = smaller.then(|| {
        icon_button("minimize.svg", 11., ink, cx, |_: &mut T, window, _| {
            window.minimize_window();
        })
    });
    let larger = larger.then(|| {
        icon_button(square, 11., ink, cx, |_: &mut T, window, _| {
            window.zoom_window();
        })
    });
    let keys = row().flex_none().h_full().pl(px(8.)).pr(px(6.)).gap(px(2.));
    Some(keys.children(smaller).children(larger).child(icon_button(
        "close.svg",
        11.,
        ink,
        cx,
        close,
    )))
}
