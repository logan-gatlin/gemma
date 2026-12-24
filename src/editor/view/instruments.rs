use super::{marks::Pen, *};
pub(super) use gemma::ui_metrics::{CONTROL_RADIUS, DETAIL_RADIUS, INK, IVORY, LEGEND, MINT};
use gemma::{Housing, ui_metrics::AMBER};
use gpui::{Background, BoxShadow};

pub(super) fn ramp(from: u32, to: u32) -> Background {
    linear_gradient(
        180.,
        linear_color_stop(rgb(from), 0.),
        linear_color_stop(rgb(to), 1.),
    )
}

pub(super) fn shadow(scale: f32, depth: f32, blur: f32, color: u32) -> BoxShadow {
    BoxShadow {
        color: rgba(color).into(),
        offset: pos(0., depth * scale),
        blur_radius: px(blur * scale),
        spread_radius: px(0.),
        inset: false,
    }
}

const CASE_RADIUS: f32 = 16.;

pub(super) fn shape(el: Div, inset: f32, scale: f32) -> Div {
    el.rounded(px((CASE_RADIUS - inset) * scale))
}

fn plates(housing: Housing, scale: f32) -> [Div; 3] {
    let u = |n| px(n * scale);
    let rail = side_rail(housing);
    let layer = |inset, bottom| {
        shape(
            div().absolute().inset(u(inset)).bottom(u(bottom)),
            inset,
            scale,
        )
    };
    [
        layer(0., 2.).bg(if rail > 0. {
            ramp(0x656c70, 0x262b30)
        } else {
            ramp(0xffffff, 0x767d80)
        }),
        layer(1., 3.5)
            .left(u(rail + 1.))
            .right(u(rail + 1.))
            .border(u(0.75))
            .border_color(rgba(0x22283060))
            .bg(ramp(0xf8f9f6, 0x9ca2a4)),
        layer(FACE_INSET, 6.)
            .left(u(rail + FACE_INSET))
            .right(u(rail + FACE_INSET))
            .border(u(0.8))
            .border_color(rgba(0xffffff74))
            .bg(ramp(0xe9eae7, 0xc1c6c7)),
    ]
}

const CASE: u32 = 0x1e2225;

fn cast(scale: f32) -> Vec<BoxShadow> {
    vec![
        shadow(scale, 3., 4., 0x0000009c),
        shadow(scale, 9., 15., 0x00000070),
    ]
}

pub(super) fn pile(card: Div, scale: f32) -> Div {
    let sheet = |depth: f32, grow: f32, blur: f32, color: u32| BoxShadow {
        color: rgba(color).into(),
        offset: pos(4.5 * depth * scale, 5. * depth * scale),
        blur_radius: px(blur * scale),
        spread_radius: px(grow * scale),
        inset: false,
    };
    shape(card, 0., scale).shadow(vec![
        sheet(2.8, 0., 14., 0x00000080),
        sheet(2., 0., 0.5, 0x171b1eff),
        sheet(2., -1., 0.5, 0x929a9cff),
        sheet(1., 1.5, 4., 0x00000070),
        sheet(1., 0., 0.5, 0x171b1eff),
        sheet(1., -1., 0.5, 0xaeb5b6ff),
        sheet(0.2, 1., 3., 0x00000090),
    ])
}

pub(super) fn chassis(housing: Housing, scale: f32) -> Div {
    shape(column(), 0., scale)
        .bg(rgb(CASE))
        .shadow(cast(scale))
        .children(plates(housing, scale))
}

pub(super) fn header(
    icon: impl IntoElement,
    title: impl IntoElement,
    layout: &CardLayout,
    scale: f32,
) -> Div {
    let u = |n| px(n * scale);
    let [left, right] = [true, false].map(|input| layout.hub(input) - PORT_RADIUS);
    let gap = port_inset(Housing::Panel) - PORT_RADIUS - (RAIL - BARE_RAIL) * 0.5;
    let room = f32::from(layout.inner(true)) - left - 2. * PORT_RADIUS;
    row()
        .h(layout.header.size.height * scale)
        .flex_none()
        .pt(u(9.))
        .pl(u(left))
        .pr(u(right))
        .gap(u(gap))
        .cursor(CursorStyle::OpenHand)
        .child(
            row()
                .w(u(2. * PORT_RADIUS))
                .mr(u(room - gap))
                .flex_none()
                .justify_center()
                .child(
                    row()
                        .size(u(23.))
                        .rounded(u(CONTROL_RADIUS))
                        .bg(ramp(0x161c1f, 0x3a4246))
                        .shadow(vec![shadow(scale, 1., 0.5, 0xffffffd0)])
                        .justify_center()
                        .child(icon),
                ),
        )
        .child(title)
}

pub(super) fn title(text: &str, scale: f32) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .truncate()
        .font_family(fonts::TITLE)
        .font_weight(FontWeight::BOLD)
        .text_size(px(16. * scale))
        .text_color(rgb(INK))
        .child(single_line(text).into_owned())
}

fn engrave(pen: &mut Pen, center: Pos, height: Pixels, scale: f32) {
    let width = px(1.5 * scale);
    let pixel = px(1. / pen.window.scale_factor());
    let left = (width / pixel).min(1.);
    let width = width.max(pixel);
    let groove = Bounds::centered_at(center, size(width, height));
    for (depth, color) in [(scale, 0xffffffcf), (0., 0x999f9fff)] {
        let color = gpui::Hsla::from(rgba(color)).opacity(left);
        pen.quad(fill(groove + pos(0., depth), color).corner_radii(width * 0.5));
    }
}

pub(super) fn grooves(scale: f32, inset: f32, lines: [f32; 2]) -> Part<gpui::Canvas<()>> {
    drawing(scale, move |bounds, scale, pen| {
        let dpi = pen.window.scale_factor();
        let [left, right] = lines
            .map(|line| px(PORT_RADIUS * scale + ((line - inset) * scale * dpi).round() / dpi));
        for x in [bounds.left() + left, bounds.right() - right] {
            engrave(pen, point(x, bounds.center().y), bounds.size.height, scale);
        }
    })
    .absolute()
    .top(px((HEADER + 5.) * scale))
    .bottom(px(15. * scale))
    .left(px((inset - PORT_RADIUS) * scale))
    .right(px((inset - PORT_RADIUS) * scale))
}

pub(super) fn grip(scale: f32) -> Div {
    let extent = |scale: f32| (px(PORT_RADIUS * scale), px(11. * scale));
    let (half_width, height) = extent(scale);
    div().w(half_width * 2.).h(height).flex_none().child(
        drawing(scale, move |bounds, scale, pen| {
            let (half_width, height) = extent(scale);
            let axis = point(bounds.left() + half_width, bounds.center().y);
            let dpi = pen.window.scale_factor();
            let pitch = (3.5 * scale * dpi).round() / dpi;
            for i in -2..=2 {
                engrave(pen, axis + pos(i as f32 * pitch, 0.), height, scale);
            }
        })
        .size_full(),
    )
}

pub(super) fn busy_lamp(scale: f32) -> Div {
    let u = |n| px(n * scale);
    let ring = |size| row().size(u(size)).rounded_full().justify_center();
    let lens = ring(10.5)
        .bg(ramp(0xffdfb9, AMBER))
        .shadow(vec![shadow(scale, 0., 9., AMBER << 8 | 0x8c)])
        .child(
            div()
                .size(u(2.8))
                .mb(u(4.2))
                .mr(u(2.8))
                .rounded_full()
                .bg(rgba(0xffffffce)),
        );
    row()
        .w(u(2. * PORT_RADIUS))
        .flex_none()
        .justify_center()
        .child(
            ring(15.)
                .bg(ramp(0x5f6567, 0xf4f5f3))
                .child(ring(13.2).bg(rgb(0x12191b)).child(lens)),
        )
}

pub(super) fn ring(share: f32, scale: f32) -> Div {
    let u = |n| px(n * scale);
    let (width, height) = (2. * PORT_RADIUS, 20.);
    let dial = drawing(scale, move |bounds, scale, pen| {
        let middle = bounds.center();
        let disc = |radius: f32, color: Background| {
            let corner = middle - pos(radius, radius) * scale;
            let bounds = Bounds::new(
                corner,
                size(px(2. * radius * scale), px(2. * radius * scale)),
            );
            fill(bounds, color).corner_radii(px(radius * scale))
        };
        pen.quad(disc(10., ramp(0x5f6567, 0xf4f5f3)));
        pen.quad(disc(8.9, rgb(0x12191b).into()));
        let steps = (share * 60.).ceil() as usize;
        let edge = |radius: f32| {
            let at = move |step: usize| {
                let turn = (step as f32 / 60.).min(share) * std::f32::consts::TAU;
                middle + pos(turn.sin(), -turn.cos()) * (radius * scale)
            };
            (0..=steps).map(at).collect()
        };
        if steps > 0 {
            pen.ribbon([edge(7.8), edge(5.2)], rgb(AMBER));
        }
        let half = 2.2 * scale;
        let corner = middle - pos(half, half);
        pen.quad(fill(
            Bounds::new(corner, size(px(2. * half), px(2. * half))),
            rgb(IVORY),
        ));
    });
    div()
        .w(u(width))
        .h(u(height))
        .flex_none()
        .child(dial.size_full())
}

pub(super) fn readout(scale: f32) -> Div {
    let u = |n| px(n * scale);
    row()
        .min_w_0()
        .h(u(28.))
        .rounded(u(CONTROL_RADIUS))
        .bg(ramp(0x101a1e, 0x243537))
        .text_color(rgb(MINT))
        .border(u(1.))
        .border_color(rgb(0x101718))
        .font_weight(FontWeight::SEMIBOLD)
        .shadow(vec![shadow(scale, 1., 0.7, 0xffffffb0)])
}

pub(super) fn blank(name: Option<String>, scale: f32) -> Div {
    let u = |n| px(n * scale);
    row()
        .size_full()
        .justify_center()
        .rounded(u(CONTROL_RADIUS))
        .bg(rgb(0xc4cccb))
        .border(u(1.))
        .border_color(rgb(0xadb6b6))
        .text_color(rgb(0x6c777b))
        .child(match name {
            Some(name) => div().child(name),
            None => div().w(u(10.)).h(u(1.4)).bg(rgb(0x8f9998)),
        })
}

pub(super) fn counter(item: usize, count: usize, scale: f32) -> Div {
    let u = |n| px(n * scale);
    let digits = count.to_string().len();
    readout(scale)
        .h(u(17.))
        .px(u(5.))
        .flex_none()
        .text_size(u(11.))
        .child(format!("{item:>digits$}/{count}"))
}

pub(super) fn pager(forward: bool, able: bool, scale: f32) -> Div {
    let u = |n| px(n * scale);
    key(scale)
        .size(u(17.))
        .flex_none()
        .pb(u(2.))
        .text_size(u(15.))
        .font_weight(FontWeight::BOLD)
        .text_color(rgba(if able { 0x20282cff } else { 0x20282c50 }))
        .cursor(CursorStyle::PointingHand)
        .child(if forward { "›" } else { "‹" })
}

fn key(scale: f32) -> Div {
    let u = |n| px(n * scale);
    let bottom = u32::from(rgb(IVORY).blend(rgba(0x14191e3b))) >> 8;
    row()
        .rounded(u(CONTROL_RADIUS))
        .justify_center()
        .bg(ramp(IVORY, bottom))
        .border(u(1.))
        .border_color(rgba(0xffffff72))
        .shadow(vec![
            shadow(scale, 1.7, 0.2, 0x82898aff),
            shadow(scale, 2.4, 1.6, 0x00000092),
        ])
        .hover(move |s| s.bg(ramp(0xffffff, IVORY)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gemma::ui_metrics::DISPLAY_RADIUS;
    use serde_json::Value;

    #[tokio::test]
    async fn display_rims_match_the_native_controls_and_a_bank_has_one_frame() {
        let mut engine =
            gemma::Engine::for_editor(include_str!("../../prelude.js"), catalog::BUDGET).unwrap();
        engine
            .register(
                "corners",
                r#"
            export default {
              config: {mode: "a"},
              display: () => [
                instruments.screen(68, () => {}),
                instruments.bank("mode", ["a", "b", "c", "d", "e", "f"]),
              ],
            }"#,
            )
            .await
            .unwrap();
        let mut live = engine.live(&Default::default()).unwrap();
        let (_, display) = live.template("corners").unwrap();
        assert!(display["error"].is_null(), "{display}");
        let widgets = &display["widgets"];
        let number = |v: &Value| v.as_f64().unwrap() as f32;
        let panel = &widgets[0]["root"]["canvas"];
        for layer in panel["commands"].as_array().unwrap() {
            for axis in ["x", "y"] {
                assert_eq!(
                    number(&layer[axis]) + number(&layer["radius"]),
                    DISPLAY_RADIUS
                );
            }
        }

        let stops = widgets[1]["root"]["children"].as_array().unwrap();
        assert_eq!(stops.len(), 6);
        let print = |stop: &Value| {
            let parts = stop["children"].as_array().unwrap();
            parts.iter().find(|part| part["text"].is_string()).unwrap()["style"].clone()
        };
        assert!(stops.iter().all(|stop| print(stop) == print(&stops[0])));
        let frames: Vec<_> = stops
            .iter()
            .flat_map(|stop| stop["children"].as_array().unwrap())
            .filter(|part| part["children"].is_array())
            .collect();
        assert_eq!(frames.len(), 1);
        let left = &frames[0]["style"]["inset"]["left"];
        let left = left.as_str().and_then(|left| left.strip_suffix('%'));
        assert_eq!(left.unwrap().parse(), Ok(-500_f32));
    }
}
