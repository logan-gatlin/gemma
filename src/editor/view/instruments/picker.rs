use super::*;
use crate::editor::controls::{Hsv, packed};
use std::{
    fmt::Write,
    sync::{Arc, LazyLock},
};

pub(crate) const RIM: f32 = 16.;
const DIAMETER: f32 = 156.;
pub(crate) const WHEEL: f32 = DIAMETER + RIM * 2.;
pub(crate) const END: f32 = 12.;
pub(crate) const GAP: f32 = 9.;
pub(crate) const REGISTER: f32 = 82.;
pub(crate) const CHANNEL_HEIGHT: f32 = 34.;
const VALUE_WIDTH: f32 = 55.;
const SAMPLE_HEIGHT: f32 = 36.;

pub(crate) const WIDTH: f32 = WHEEL + GAP + VALUE_WIDTH;
pub(crate) const HEIGHT: f32 = WHEEL + GAP + SAMPLE_HEIGHT;
pub(crate) const SAMPLE_Y: f32 = WHEEL + GAP + SAMPLE_HEIGHT / 2.;

pub(crate) fn on_dial(offset: Pos, scale: f32) -> bool {
    f32::from(offset.x).hypot(f32::from(offset.y)) <= WHEEL * scale * 0.5
}

fn value_scale(high: u32, scale: f32) -> Div {
    let u = move |n| px(n * scale);
    let r = u(CONTROL_RADIUS - 2.);
    let mut clear = rgb(high);
    clear.a = 0.;
    div()
        .relative()
        .bg(rgb(0))
        .rounded(r)
        .child(div().absolute().inset_0().rounded(r).bg(linear_gradient(
            0.,
            linear_color_stop(clear, 0.),
            linear_color_stop(rgb(high), 1.),
        )))
}

pub(crate) fn color_wheel() -> Arc<gpui::RenderImage> {
    static FACE: LazyLock<Arc<gpui::RenderImage>> = LazyLock::new(|| {
        let half = WHEEL / 2.;
        let radius = DIAMETER / 2.;
        let mut svg = format!(
            r##"<svg viewBox="-{half} -{half} {WHEEL} {WHEEL}">
          <defs>
            <clipPath id="rim"><circle r="{radius}"/></clipPath>
            <radialGradient id="saturation">
              <stop stop-color="#fff"/>
              <stop offset="1" stop-color="#fff" stop-opacity="0"/>
            </radialGradient>
            <linearGradient id="wall" x2="0%" y2="100%">
              <stop stop-color="#020608" stop-opacity=".8"/>
              <stop offset=".54" stop-color="#0c1419" stop-opacity=".28"/>
              <stop offset="1" stop-color="#fff" stop-opacity=".38"/>
            </linearGradient>
          </defs><g clip-path="url(#rim)">"##
        );
        let step = std::f64::consts::TAU / 360.;
        for i in 0..360 {
            let a = i as f64 * step;
            let color = packed(Hsv::at(a.cos(), a.sin(), 1.).rgb());
            let (y1, x1) = (a - step * 0.5).sin_cos();
            let (y2, x2) = (a + step * 2.).sin_cos();
            write!(svg, r##"<path fill="#{color:06x}" d="M0 0L{x1:.6} {y1:.6}L{x2:.6} {y2:.6}Z" transform="scale({half})"/>"##).unwrap();
        }
        write!(svg, r#"</g><circle r="{radius}" fill="url(#saturation)"/>"#).unwrap();
        write!(
            svg,
            r##"<g clip-path="url(#rim)" fill="none">
          <circle r="{radius}" stroke="url(#wall)" stroke-width="5.4" opacity=".4"/>
          <circle r="{radius}" stroke="url(#wall)" stroke-width="3.8" opacity=".66"/>
          <circle r="{radius}" stroke="url(#wall)" stroke-width="2"/>
          <path d="M-.855 -.467A.974 .974 0 0 1 .109 -.968" transform="scale({radius})"
            stroke="#fff" stroke-opacity=".72" stroke-width=".016" stroke-linecap="round"/>
        </g>"##
        )
        .unwrap();
        for i in 0..24 {
            let (ink, length) = if i % 4 == 0 {
                ("#d9deda", 6)
            } else {
                ("#868e8f", 3)
            };
            let start = radius + 6.;
            let angle = 15 * i;
            write!(svg, r#"<path d="M{start} 0h{length}" stroke="{ink}" stroke-width="1.3" transform="rotate({angle})"/>"#).unwrap();
        }
        svg.push_str("</svg>");
        let side = WHEEL as u32 * 3;
        crate::icons::render(&svg, 0, side, side).expect("valid picker wheel")
    });
    FACE.clone()
}

pub(crate) fn wheel(hsv: Hsv, scale: f32) -> Div {
    let u = move |n| px(n * scale);
    let layer = |n| div().absolute().inset(u(n)).rounded_full();
    let (x, y) = hsv.marker();
    let sight = div()
        .absolute()
        .size(u(19.))
        .left(u((WHEEL - 19. + x * DIAMETER) * 0.5))
        .top(u((WHEEL - 19. + y * DIAMETER) * 0.5))
        .rounded_full()
        .bg(rgb(0x15191b))
        .shadow(vec![
            shadow(scale, 2.6, 2.4, 0x030507d9),
            shadow(scale, 1., 0.8, 0x0000009c),
        ])
        .child(layer(1.).bg(ramp(0xffffff, 0x83898a)))
        .child(layer(3.).bg(ramp(0x111717, 0x545e5d)))
        .child(layer(4.5).bg(rgb(packed(hsv.rgb()))));
    div()
        .relative()
        .size(u(WHEEL))
        .cursor(CursorStyle::Crosshair)
        .rounded_full()
        .bg(ramp(0x43474a, 0xffffff))
        .shadow(vec![shadow(scale, 2., 2., 0x00000070)])
        .child(layer(1.).bg(rgb(0x101314)))
        .child(layer(2.).bg(ramp(0x676f72, 0x292c2d)))
        .child(layer(3.5).bg(ramp(0x3f4548, 0x202426)))
        .child(layer(RIM - 5.).bg(ramp(0x080b0b, 0x757d81)))
        .child(layer(RIM - 1.).bg(rgb(0x0b1012)))
        .child(layer(0.).child(image(&color_wheel()).size_full()))
        .child(sight)
}

fn marks(axis: Axis, scale: f32) -> impl Iterator<Item = Div> {
    let u = move |n| px(n * scale);
    (0..=10).map(move |i| {
        let major = i % 5 == 0;
        let length = u(if major { 6. } else { 3. });
        let at = gpui::relative(i as f32 / 10.);
        let tick = div().absolute().bg(rgb(if major { INK } else { 0x656d6f }));
        match axis {
            Axis::Horizontal => tick.left(at).ml(u(-0.5)).bottom(u(23.)).w(u(1.)).h(length),
            Axis::Vertical => tick.top(at).mt(u(-0.5)).left(u(25.)).h(u(1.)).w(length),
        }
    })
}

pub(crate) fn value(hsv: Hsv, scale: f32) -> Div {
    let u = move |n| px(n * scale);
    let top = packed(Hsv { value: 1., ..hsv }.rgb());
    let travel = |x, width| {
        div()
            .absolute()
            .left(u(x))
            .w(u(width))
            .top(u(RIM))
            .bottom(u(RIM))
    };
    div()
        .relative()
        .h(u(WHEEL))
        .w(u(VALUE_WIDTH))
        .cursor(CursorStyle::ResizeUpDown)
        .child(
            travel(35., 16.)
                .top(u(RIM - 2.))
                .bottom(u(RIM - 2.))
                .rounded(u(CONTROL_RADIUS))
                .bg(ramp(0x0c1013, 0x3e4648))
                .shadow(vec![shadow(scale, 1., 0.4, 0xffffffcc)])
                .child(value_scale(top, scale).absolute().inset(u(2.))),
        )
        .child(
            travel(0., 32.)
                .child(
                    div()
                        .absolute()
                        .left(u(13.))
                        .w(u(6.))
                        .h_full()
                        .rounded_full()
                        .bg(ramp(0x0b1011, 0x353c3e))
                        .shadow(vec![shadow(scale, 1., 0.5, 0xffffffdc)]),
                )
                .children(marks(Axis::Vertical, scale))
                .child(slider_cap(Axis::Vertical, scale, 1. - hsv.value, IVORY).left(u(1.))),
        )
}

pub(crate) fn fader(n: f64, i: usize, scale: f32) -> Div {
    let u = move |n| px(n * scale);
    let tint = [0xec705c, 0x59b682, 0x6ca8ea][i];
    div()
        .relative()
        .flex_1()
        .h(u(CHANNEL_HEIGHT))
        .cursor(CursorStyle::ResizeLeftRight)
        .child(
            div()
                .absolute()
                .inset_0()
                .left(u(END))
                .right(u(END))
                .children(marks(Axis::Horizontal, scale))
                .child(
                    div()
                        .absolute()
                        .top(u(CHANNEL_HEIGHT * 0.5 - 4.))
                        .h(u(8.))
                        .w_full()
                        .rounded_full()
                        .bg(ramp(0x090e11, 0x3d4446))
                        .shadow(vec![shadow(scale, 1., 0.5, 0xffffffdc)])
                        .child(
                            div()
                                .absolute()
                                .top(u(2.))
                                .left(u(1.))
                                .h(u(4.))
                                .rounded_full()
                                .bg(rgb(tint))
                                .w(gpui::relative(n as f32)),
                        ),
                )
                .child(
                    slider_cap(Axis::Horizontal, 0.8 * scale, n, IVORY)
                        .top(u(CHANNEL_HEIGHT * 0.5 - 12.)),
                ),
        )
}

fn checkerboard(tint: gpui::Rgba, scale: f32) -> impl IntoElement {
    drawing(scale, move |bounds, scale, window| {
        let dark = rgb(0x969fa2).blend(tint);
        let cell = size(bounds.size.width / 20., bounds.size.height / 4.);
        for y in 0..4 {
            for x in (y % 2..20).step_by(2) {
                let origin = bounds.origin + point(cell.width * x as f32, cell.height * y as f32);
                let mut corners = gpui::Corners::default();
                let radius = px((CONTROL_RADIUS - 1.) * scale);
                match (x, y) {
                    (0, 0) => corners.top_left = radius,
                    (19, 3) => corners.bottom_right = radius,
                    _ => {}
                }
                window.paint_quad(fill(Bounds::new(origin, cell), dark).corner_radii(corners));
            }
        }
    })
    .size_full()
}

pub(crate) fn sample(
    color: u32,
    opacity: Option<f64>,
    alpha_control: bool,
    input: Div,
    scale: f32,
) -> Div {
    let u = move |n| px(n * scale);
    let padding = 3.;
    let register = if alpha_control { 106. } else { REGISTER - 3. };
    let mut tint = rgb(color);
    tint.a = opacity.unwrap_or(1.) as f32;
    row()
        .h(u(SAMPLE_HEIGHT))
        .flex_none()
        .p(u(padding))
        .gap(u(3.))
        .rounded(u(CONTROL_RADIUS + padding))
        .bg(ramp(0x101516, 0x393f41))
        .shadow(vec![shadow(scale, 1., 0.5, 0xffffffdc)])
        .child(
            div()
                .relative()
                .flex_1()
                .h_full()
                .rounded(u(CONTROL_RADIUS))
                .bg(rgb(0xe9ebeb).blend(tint))
                .border(u(1.))
                .border_color(rgb(0x080e10))
                .when(tint.a < 1., |swatch| {
                    swatch.child(checkerboard(tint, scale))
                })
                .child(
                    div()
                        .absolute()
                        .inset(u(1.))
                        .h(u(6.))
                        .rounded(u(CONTROL_RADIUS - 1.))
                        .bg(linear_gradient(
                            180.,
                            linear_color_stop(rgba(0xffffff4d), 0.),
                            linear_color_stop(rgba(0xffffff00), 1.),
                        )),
                )
                .child(
                    div()
                        .absolute()
                        .left(u(2.))
                        .right(u(2.))
                        .bottom(u(2.))
                        .h(u(1.))
                        .bg(rgba(0xffffff75)),
                ),
        )
        .child(
            row().h_full().w(u(register)).child(
                input
                    .h_full()
                    .text_size(u(14.))
                    .when(alpha_control, |input| input.font_family("monospace")),
            ),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wheel_accepts_the_sight_and_bezel_but_leaves_the_plate_alone() {
        for scale in [0.35, 1., 2.] {
            assert!(on_dial(Pos::default(), scale));
            for angle in 0..360 {
                let (y, x) = (angle as f32).to_radians().sin_cos();
                assert!(on_dial(pos(x, y) * (DIAMETER / 2. + 9.5) * scale, scale));
                assert!(!on_dial(pos(x, y) * (WHEEL / 2. + 1.) * scale, scale));
            }
        }
    }

    #[test]
    fn wheel_matches_the_sample_under_the_sight() {
        let face = color_wheel();
        let bytes = face.as_bytes(0).unwrap();
        let side = face.size(0).width.0 as usize;
        let center = side as f64 / 2.;
        let radius = center * f64::from(DIAMETER / WHEEL);
        for angle in 0..360 {
            let (y, x) = f64::from(angle).to_radians().sin_cos();
            for saturation in [0., 0.2, 0.5, 0.8, 0.96] {
                let col = (center + radius * saturation * x) as usize;
                let row = (center + radius * saturation * y) as usize;
                let at = 4 * (row * side + col);
                let norm = |i: usize| (i as f64 + 0.5 - center) / radius;
                let selected = Hsv::at(norm(col), norm(row), 1.);
                let [b, g, r, _] = packed(selected.rgb()).to_le_bytes();
                for (channel, expected) in [b, g, r, 255].into_iter().enumerate() {
                    let got = bytes[at + channel];
                    assert!(
                        got.abs_diff(expected) <= 6,
                        "at {angle}°, saturation {saturation}, channel {channel} got {got}, expected {expected}"
                    );
                }
            }
        }
    }
}
