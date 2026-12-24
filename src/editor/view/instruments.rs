use super::*;
use crate::editor::layout::Seam;
use gemma::Housing;
use gpui::{AnyElement, Axis, Background, BoxShadow};

pub(super) mod picker;

pub(super) const INK: u32 = 0x292e32;
pub(super) const LEGEND: u32 = 0x424b50;
pub(super) const MINT: u32 = 0x78edcb;
const AMBER: u32 = 0xffb45c;
pub(super) const IVORY: u32 = 0xf5f4ec;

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
pub(super) const DISPLAY_RADIUS: f32 = 8.;
pub(super) const CONTROL_RADIUS: f32 = 4.;
pub(super) const DETAIL_RADIUS: f32 = 2.;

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

fn parts(height: Pixels, seams: &[Seam]) -> Vec<(Pixels, Pixels)> {
    let starts = std::iter::once(px(0.)).chain(seams.iter().map(|seam| seam.lip));
    let ends = seams.iter().map(|seam| seam.top).chain([height]);
    starts.zip(ends).collect()
}

const TRAY_INSET: f32 = 5.;

pub(super) fn case(housing: Housing, scale: f32, height: Pixels, seams: &[Seam]) -> Div {
    if seams.is_empty() {
        return chassis(housing, scale);
    }
    let u = |n| px(n * scale);
    let slice = |top: Pixels, bottom: Pixels| {
        div()
            .absolute()
            .left_0()
            .right_0()
            .top(top * scale)
            .h((bottom - top) * scale)
    };
    let parts = parts(height, seams);
    let last = parts.len() - 1;
    let mut case = column();
    for (i, &(top, bottom)) in parts.iter().enumerate() {
        case = case.child(
            slice(top, bottom)
                .when(i == 0, |s| s.rounded_t(u(CASE_RADIUS)))
                .when(i == last, |s| s.rounded_b(u(CASE_RADIUS)))
                .bg(rgb(CASE))
                .shadow(cast(scale)),
        );
    }
    for seam in seams.iter().filter(|seam| seam.lip > seam.top) {
        case = case.child(
            slice(seam.top - px(6.), seam.lip + px(6.))
                .left(u(TRAY_INSET))
                .right(u(TRAY_INSET))
                .bg(rgb(CASE))
                .child(tray(scale).absolute().inset_0().left(u(1.)).right(u(1.))),
        );
    }
    for &(top, bottom) in &parts {
        case = case.child(
            slice(top, bottom).overflow_hidden().child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .top(-top * scale)
                    .h(height * scale)
                    .children(plates(housing, scale)),
            ),
        );
    }
    for seam in seams {
        let gap = seam.lip - seam.top;
        case = case
            .child(slice(seam.top, seam.lip).children(edges(gap, TRAY_INSET, scale)))
            .child(notch(seam.top, gap, true, scale))
            .child(notch(seam.top, gap, false, scale));
    }
    case
}

fn tray(scale: f32) -> Div {
    let u = |n| px(n * scale);
    let guide = || {
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .w(u(3.))
            .bg(rgb(0x6f7a7e))
    };
    div()
        .bg(ramp(0xb3babb, 0xadb4b6))
        .child(
            guide()
                .left_0()
                .border_r(u(0.8))
                .border_color(rgba(0xffffff90)),
        )
        .child(
            guide()
                .right_0()
                .border_l(u(0.8))
                .border_color(rgba(0xffffff90)),
        )
}

fn edges(gap: Pixels, inset: f32, scale: f32) -> Vec<Div> {
    let u = |n| px(n * scale);
    let line = |top: f32, height: f32| div().absolute().left_0().right_0().top(u(top)).h(u(height));
    let lip = f32::from(gap);
    let mut edges = vec![];
    if lip > 0.5 {
        let fade = |from, to| {
            linear_gradient(
                180.,
                linear_color_stop(rgba(from), 0.),
                linear_color_stop(rgba(to), 1.),
            )
        };
        let inset = |el: Div| el.left(u(inset)).right(u(inset));
        edges.push(inset(line(0., lip.min(9.))).bg(fade(0x0b1013a8, 0x0b101300)));
        edges.push(inset(line(lip - lip.min(4.), lip.min(4.))).bg(fade(0x0b101300, 0x0b101350)));
        edges.push(line(-3., 2.2).bg(ramp(0x9da4a6, 0x646d71)));
    }
    edges.push(line(-0.8, 1.2).bg(rgb(CASE)));
    edges.push(line(lip - 0.4, 1.).bg(rgb(CASE)));
    edges.push(line(lip + 0.6, 1.2).bg(rgba(0xffffffd8)));
    edges
}

fn notch(top: Pixels, gap: Pixels, left: bool, scale: f32) -> Div {
    let u = |n| px(n * scale);
    let depth = if gap > px(0.5) { 0. } else { 3. };
    let notch = div()
        .absolute()
        .top((top - px(4.5)) * scale)
        .h(u(9.))
        .w(u(depth))
        .bg(rgb(0x101214));
    if left {
        notch.left_0().rounded_r(u(3.))
    } else {
        notch.right_0().rounded_l(u(3.))
    }
}

pub(super) fn recess(gap: Pixels, scale: f32) -> Div {
    div()
        .absolute()
        .left_0()
        .right_0()
        .top(px(-layout::SEAM * scale))
        .h(gap * scale)
        .when(gap > px(0.5), |s| s.bg(ramp(0xb3babb, 0xadb4b6)))
        .children(edges(gap, 0., scale))
}

pub(super) fn header(
    icon: impl IntoElement,
    title: impl IntoElement,
    height: Pixels,
    scale: f32,
    inset: f32,
) -> Div {
    let u = |n| px(n * scale);
    row()
        .h(height * scale)
        .flex_none()
        .pt(u(9.))
        .px(u(inset - PORT_RADIUS))
        .gap(u(INSET - inset - PORT_RADIUS))
        .cursor(CursorStyle::OpenHand)
        .child(
            row()
                .w(u(2. * PORT_RADIUS))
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
        .when(cfg!(target_os = "linux"), |s| s.font_family("Noto Sans"))
        .font_weight(FontWeight::BOLD)
        .text_size(px(16. * scale))
        .text_color(rgb(INK))
        .child(single_line(text).into_owned())
}

fn engrave(window: &mut Window, center: Pos, height: Pixels, scale: f32) {
    let width = px(1.5 * scale);
    let groove = Bounds::centered_at(center, size(width, height));
    let radius = width * 0.5;
    window.paint_drop_shadows(groove, radius.into(), &[shadow(scale, 1., 0.4, 0xffffffcf)]);
    window.paint_quad(fill(groove, rgb(0x999f9f)).corner_radii(radius));
}

pub(super) fn separators(
    scale: f32,
    inset: f32,
    lines: [Option<Pixels>; 2],
    height: Pixels,
    seams: &[Seam],
) -> Vec<AnyElement> {
    let parts = parts(height, seams);
    let last = parts.len() - 1;
    let solid = parts.iter().enumerate().map(|(i, &(top, bottom))| {
        let top = top + px(if i == 0 { HEADER + 5. } else { 6. });
        let bottom = bottom - px(if i == last { 15. } else { 6. });
        (top, bottom)
    });
    let trays = seams
        .iter()
        .map(|seam| (seam.top + px(11.), seam.lip - px(7.)));
    solid
        .chain(trays)
        .filter(|(top, bottom)| bottom > top)
        .map(|(top, bottom)| {
            grooves(scale, inset, lines)
                .top(top * scale)
                .h((bottom - top) * scale)
                .into_any_element()
        })
        .collect()
}

fn grooves(scale: f32, inset: f32, lines: [Option<Pixels>; 2]) -> Part<gpui::Canvas<()>> {
    drawing(scale, move |bounds, scale, window| {
        let dpi = window.scale_factor();
        let offset = |line: Pixels| {
            let gap = f32::from(line) - inset;
            px(PORT_RADIUS * scale + (gap * scale * dpi).round() / dpi)
        };
        let [left, right] = lines.map(|line| line.map(offset));
        let left = left.map(|at| bounds.left() + at);
        let right = right.map(|at| bounds.right() - at);
        for x in left.into_iter().chain(right) {
            engrave(
                window,
                point(x, bounds.center().y),
                bounds.size.height,
                scale,
            );
        }
    })
    .absolute()
    .left(px((inset - PORT_RADIUS) * scale))
    .right(px((inset - PORT_RADIUS) * scale))
}

pub(super) fn grip(scale: f32) -> Div {
    let extent = |scale: f32| (px(PORT_RADIUS * scale), px(11. * scale));
    let (half_width, height) = extent(scale);
    div().w(half_width * 2.).h(height).flex_none().child(
        drawing(scale, move |bounds, scale, window| {
            let (half_width, height) = extent(scale);
            let axis = point(bounds.left() + half_width, bounds.center().y);
            let dpi = window.scale_factor();
            let pitch = (3.5 * scale * dpi).round() / dpi;
            for i in -2..=2 {
                engrave(window, axis + pos(i as f32 * pitch, 0.), height, scale);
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

pub(super) const AXES: [u32; 4] = [0xa53527, 0x17623a, 0x19538e, 0x6a4091];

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
        .font_family("monospace")
        .text_size(u(11.))
        .child(format!("{item:digits$}/{count}"))
}

pub(super) fn pager(forward: bool, able: bool, scale: f32) -> Div {
    let u = |n| px(n * scale);
    key(scale, ButtonStyle::SECONDARY)
        .size(u(17.))
        .flex_none()
        .pb(u(2.))
        .text_size(u(15.))
        .font_weight(FontWeight::BOLD)
        .text_color(rgba(if able { 0x20282cff } else { 0x20282c50 }))
        .cursor(CursorStyle::PointingHand)
        .child(if forward { "›" } else { "‹" })
}

pub(super) fn key(scale: f32, style: ButtonStyle) -> Div {
    let u = |n| px(n * scale);
    let tinted = style.fill != ButtonStyle::SECONDARY.fill;
    let cap = if tinted { style.fill } else { IVORY };
    let bottom = u32::from(rgb(cap).blend(rgba(0x14191e3b))) >> 8;
    row()
        .rounded(u(CONTROL_RADIUS))
        .justify_center()
        .bg(ramp(cap, bottom))
        .border(u(1.))
        .border_color(rgba(0xffffff72))
        .shadow(vec![
            shadow(scale, 1.7, 0.2, 0x82898aff),
            shadow(scale, 2.4, 1.6, 0x00000092),
        ])
        .hover(move |s| s.bg(ramp(0xffffff, cap)))
}

pub(super) const FADER_END: f32 = 14.;

pub(super) fn fader(scale: f32, share: Option<f64>, color: Option<u32>) -> Div {
    let u = |n| px(n * scale);
    let mut bed = div()
        .absolute()
        .left(u(FADER_END))
        .right(u(FADER_END))
        .top(u(6.))
        .bottom(u(6.))
        .child(
            div()
                .absolute()
                .top(u(14.))
                .h(u(6.))
                .w_full()
                .rounded_full()
                .bg(ramp(0x090f11, 0x353c3e))
                .shadow(vec![shadow(scale, 1., 0.5, 0xffffffe0)]),
        );
    for i in 0..=10 {
        let major = i % 5 == 0;
        for y in [if major { 3. } else { 6. }, 24.] {
            bed = bed.child(
                div()
                    .absolute()
                    .left(gpui::relative(i as f32 / 10.))
                    .ml(u(-0.5))
                    .top(u(y))
                    .w(u(if major { 1.6 } else { 1. }))
                    .h(u(if major { 7. } else { 4. }))
                    .bg(rgb(if major { INK } else { 0x656d6f })),
            );
        }
    }
    if let Some(fraction) = share {
        bed = bed.child(
            slider_cap(Axis::Horizontal, scale, fraction, color.unwrap_or(IVORY)).top(u(2.)),
        );
    }
    row().flex_1().h(u(ROW)).relative().child(bed)
}

pub(super) fn slider_cap(axis: Axis, scale: f32, fraction: f64, color: u32) -> Div {
    let u = |n| px(n * scale);
    let at = gpui::relative(fraction as f32);
    let across = |start, length| match axis {
        Axis::Horizontal => div().absolute().left(u(start)).w(u(length)).h_full(),
        Axis::Vertical => div().absolute().top(u(start)).h(u(length)).w_full(),
    };
    let base = div().absolute();
    let grip_width = 7.;
    let radius = u(CONTROL_RADIUS.min(grip_width * 0.5));
    let mut cap = match axis {
        Axis::Horizontal => base.left(at).ml(u(-13.)).w(u(26.)).h(u(30.)),
        Axis::Vertical => base.top(at).mt(u(-13.)).w(u(30.)).h(u(26.)),
    }
    .rounded(radius)
    .bg(ramp(0x545b5d, 0x15191b))
    .shadow(vec![
        shadow(scale, 2., 0.5, 0x0b0e10ff),
        shadow(scale, 3.5, 3., 0x00000088),
    ]);
    for edge in [0., 26. - grip_width] {
        cap = cap.child(
            across(edge, grip_width)
                .rounded(radius)
                .border(u(0.8))
                .border_color(rgba(0x101216cc))
                .bg(ramp(0x82898c, 0x2d3234)),
        );
    }
    cap.child(across(11., 4.).bg(rgb(color)))
}

pub(super) fn pull_bar(name: String, held: bool, expanded: bool, scale: f32) -> Div {
    let u = |n| px(n * scale);
    let (body, over, ink, groove, light) = if held {
        ((0xdfe4e4, 0x8b969a), 0xdfe4e4, INK, 0x6b777bff, 0xffffff90)
    } else {
        (
            (0x5b666a, 0x1d2427),
            0x6d797e,
            IVORY,
            0x0b0f11d0,
            0xffffff38,
        )
    };
    let ribs = || {
        div().w(u(17.)).min_w_0().h(u(9.)).child(
            drawing(scale, move |bounds, scale, window| {
                if bounds.size.width < px(9. * scale) {
                    return;
                }
                for (y, color) in [0., 3.5, 7.]
                    .into_iter()
                    .flat_map(|y| [(y, groove), (y + 1.2, light)])
                {
                    let line = Bounds::new(
                        bounds.origin + pos(0., y * scale),
                        size(bounds.size.width, px(1.2 * scale)),
                    );
                    window.paint_quad(fill(line, rgba(color)));
                }
            })
            .size_full(),
        )
    };
    let bar = row()
        .min_w_0()
        .justify_center()
        .gap(u(layout::DRAWER_GAP))
        .h(u(21.))
        .px(u(layout::DRAWER_PAD))
        .rounded(u(CONTROL_RADIUS))
        .bg(ramp(body.0, body.1))
        .border(u(1.))
        .border_color(rgb(if held { 0x5d686b } else { 0x10171a }))
        .shadow(vec![shadow(scale, 1.6, 1.4, 0x0b101390)])
        .when(!held, |s| s.hover(move |s| s.bg(ramp(over, body.1))))
        .child(ribs())
        .child(
            label(name)
                .flex_none()
                .truncate()
                .text_color(rgb(ink))
                .text_size(u(layout::DRAWER_SIZE)),
        )
        .child(symbol(
            if expanded {
                "expanded.svg"
            } else {
                "collapsed.svg"
            },
            u(layout::DRAWER_ICON),
            ink,
        ))
        .child(ribs());
    row()
        .h(u(layout::CONTROL_HEIGHT))
        .justify_center()
        .child(bar)
}

#[cfg(test)]
mod tests {
    use super::*;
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
        assert_eq!(frames[0]["style"]["inset"]["left"], "-500%");
    }
}
