use gpui::{CursorStyle, Div, MouseButton, ResizeEdge, Window, div, prelude::*, px};

const RIM: f32 = 5.;
const CORNER: f32 = 14.;

pub(in crate::editor) fn rims(window: &Window) -> Vec<Div> {
    if !window.is_bare() || window.is_maximized() || window.is_fullscreen() {
        return vec![];
    }
    let rim = |edge: ResizeEdge, cursor: CursorStyle| {
        div().absolute().occlude().cursor(cursor).on_mouse_down(
            MouseButton::Left,
            move |_, window, cx| {
                cx.stop_propagation();
                window.start_window_resize(edge);
            },
        )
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
