use super::{
    shelves::{FOOT, Plate, Sign},
    *,
};
use crate::editor::layout::Typography;

pub(super) const REACH: f32 = 12.;
const BEHIND: f32 = 6.;
const LIP: f32 = 4.;
const SIGN: f32 = 24.;
const SIGN_TEXT: f32 = 15.;
const SIGN_SMALL: f32 = 12.5;
const ORIGIN_GAP: f32 = 7.;
const DESCRIPTION_GAP: f32 = 13.;
const ORIGIN_MOST: f32 = 240.;
const SIGN_PAD: f32 = 7.;
const SIGN_GAP: f32 = 8.;
const SCREW: f32 = 6.;
const SIGN_EDGE: f32 = SIGN_PAD + SCREW + SIGN_GAP;
const TICKET_TEXT: f32 = 13.;
const ORIGIN_TEXT: f32 = 12.;
const TICKET_PAD: f32 = 7.;
const TICKET_GAP: f32 = 6.;
const TICKET_MOST: f32 = 172.;
pub(super) const PAPER: u32 = 0xf7f3e4;
pub(super) const FACE: u32 = 0x24292c;
pub(super) const WALL: u32 = 0x1a1e20;
const LAMP: u32 = 0xeef4f4;
pub(super) const TICKET: (u32, u32) = (0xf0ebd9, 0xfffef8);
pub(super) const SLIP: (u32, u32) = (0xcfdfe4, 0xe6f2f5);

fn strip(top: f32, height: f32) -> Div {
    let strip = div().absolute().left_0().right_0();
    strip.top(px(top)).h(px(height))
}

fn wash(angle: f32, color: u32, alpha: f32) -> gpui::Background {
    let color = color << 8;
    fade(angle, color | (alpha * 255.).round() as u32, color)
}

pub(super) fn room(shelf: f32, height: f32) -> Bounds<Pixels> {
    Bounds::new(Pos::default(), size(px(shelf + 2. * REACH), px(height)))
}

pub(super) fn wall(bounds: Bounds<Pixels>) -> Div {
    let height = f32::from(bounds.size.height).max(0.);
    cards::place(div(), bounds)
        .overflow_hidden()
        .child(strip(0., 180.).bg(wash(180., LAMP, 0.18)))
        .child(strip(0., 44.).bg(wash(180., LAMP, 0.15)))
        .child(strip(0., 3.).bg(wash(180., 0, 0.7)))
        .child(strip(height - FOOT - BEHIND - 12., 12.).bg(wash(0., 0, 0.3)))
}

pub(super) fn sides(room: Bounds<Pixels>) -> Div {
    let side = || div().absolute().top_0().bottom_0();
    cards::place(div(), room)
        .child(side().left_0().w(px(11.)).bg(wash(90., 0, 0.45)))
        .child(side().right_0().w(px(11.)).bg(wash(270., 0, 0.45)))
        .child(side().left_0().w(px(1.)).bg(rgb(0x0b0d0e)))
        .child(side().right_0().w(px(1.)).bg(rgb(0x0b0d0e)))
}

pub(super) fn board(rail: Bounds<Pixels>) -> Div {
    let depth = FOOT + BEHIND;
    cards::place(div(), rail)
        .shadow(vec![instruments::shadow(1., 5., 9., 0x000000a8)])
        .bg(channel())
        .child(strip(-depth, depth).bg(instruments::ramp(0x333b3f, 0x76838a)))
        .child(strip(-depth, 1.).bg(rgb(0x14181a)))
}

fn channel() -> gpui::Background {
    instruments::ramp(0x0b0e0f, 0x171c1e)
}

pub(super) fn lips() -> Div {
    let lip = |light, from, to| {
        let lip = strip(0., LIP).bg(instruments::ramp(from, to));
        lip.child(strip(0., 1.).bg(rgb(light)))
    };
    div()
        .child(strip(LIP, 4.).bg(wash(180., 0, 0.4)))
        .child(lip(0xe3e8e8, 0xb9c1c3, 0x717b7f))
        .child(lip(0xb4bcbe, 0x8b9598, 0x475055).top_auto().bottom_0())
}

pub(super) fn post(bounds: Bounds<Pixels>) -> Div {
    let height = f32::from(bounds.size.height);
    let slots = ((height - 20.) / 22.).max(0.) as usize;
    let side = || div().absolute().top_0().bottom_0().w(px(1.));
    cards::place(div(), bounds)
        .shadow(vec![instruments::shadow(1., 2., 8., 0x000000b0)])
        .bg(fade(90., 0x87949aff, 0x5a666bff))
        .child(side().left_0().bg(rgb(0xb4bdc0)))
        .child(side().right_0().bg(rgb(0x2f373a)))
        .children((0..slots).map(|i| {
            strip(14. + 22. * i as f32, 10.)
                .left(px(3.5))
                .right(px(3.5))
                .rounded(px(1.5))
                .bg(rgb(0x1a2023))
        }))
        .child(strip(0., 26.).bg(wash(180., 0, 0.35)))
        .child(strip(height - 3., 3.).bg(wash(0., 0, 0.4)))
}

fn face(weight: FontWeight, cx: &App) -> gpui::Font {
    let family = if cfg!(target_os = "linux") {
        HEAVY.into()
    } else {
        cx.theme().font_family.clone()
    };
    gpui::Font {
        weight,
        ..gpui::font(family)
    }
}

fn origin(sign: &Sign, fonts: &Typography, cx: &App) -> Option<(String, f32)> {
    let width = |text: &str| -> f32 {
        let font = face(FontWeight::NORMAL, cx);
        fonts.line(text, SIGN_SMALL, font).into()
    };
    let text = shelves::brief(sign.origin()?, ORIGIN_MOST, width);
    let width = width(&text);
    Some((text, width))
}

pub(super) fn plate(sign: &Sign, fonts: &Typography, cx: &App) -> Plate {
    let name = fonts.line(&sign.name, SIGN_TEXT, face(FontWeight::BOLD, cx));
    let origin = origin(sign, fonts, cx).map_or(0., |(_, width)| ORIGIN_GAP + width);
    let least = f32::from(name) + origin + 2. * SIGN_EDGE;
    let font = face(FontWeight::NORMAL, cx);
    let description = f32::from(fonts.line(&sign.description, SIGN_SMALL, font));
    let gap = if description > 0. {
        DESCRIPTION_GAP
    } else {
        0.
    };
    Plate {
        least,
        full: least + gap + description,
    }
}

pub(super) fn sign(sign: &Sign, width: f32, fonts: &Typography, cx: &App) -> Div {
    let screw = || {
        row()
            .flex_none()
            .justify_center()
            .size(px(SCREW))
            .rounded_full()
            .bg(instruments::ramp(0xe0e5e5, 0x7f898c))
            .shadow(vec![instruments::shadow(1., 1., 1., 0x00000090)])
            .child(div().w(px(4.)).h(px(1.)).bg(rgb(0x3a4347)))
    };
    let small = |text: String, gap: f32, color: u32| {
        one_line(heavy(text))
            .font_weight(FontWeight::NORMAL)
            .pl(px(gap))
            .text_size(px(SIGN_SMALL))
            .text_color(rgb(color))
    };
    let room = width - 2. * SIGN_EDGE;
    let name = if sign.name == sign.package {
        shelves::brief(&sign.name, room, |text| {
            fonts
                .line(text, SIGN_TEXT, face(FontWeight::BOLD, cx))
                .into()
        })
    } else {
        sign.name.clone()
    };
    row().items_start().child(
        row()
            .relative()
            .w_full()
            .h(px(SIGN))
            .px(px(SIGN_PAD))
            .gap(px(SIGN_GAP))
            .rounded(px(3.))
            .bg(instruments::ramp(0x24454f, 0x18303a))
            .shadow(vec![
                instruments::shadow(1., 1., 0., 0x0a1114ff),
                instruments::shadow(1., 4., 6., 0x000000a0),
            ])
            .child(
                div()
                    .absolute()
                    .inset(px(2.))
                    .rounded(px(2.))
                    .border_1()
                    .border_color(rgba(0xf5f4ec70)),
            )
            .child(screw())
            .child(
                div().flex_1().min_w_0().overflow_hidden().child(
                    row()
                        .w(px(room))
                        .child(
                            one_line(heavy(name))
                                .text_size(px(SIGN_TEXT))
                                .text_color(rgb(instruments::IVORY)),
                        )
                        .children(origin(sign, fonts, cx).map(|(origin, _)| {
                            small(origin, ORIGIN_GAP, instruments::IVORY).flex_none()
                        }))
                        .child(div().flex_1().min_w_0().overflow_hidden().child(small(
                            sign.description.clone(),
                            DESCRIPTION_GAP,
                            0xb3c5c8,
                        ))),
                ),
            )
            .child(screw()),
    )
}

pub(super) fn foot(device: Bounds<Pixels>, lift: f32, there: bool) -> gpui::Canvas<()> {
    let paint = move |bounds: Bounds<Pixels>, window: &mut Window| {
        let device = device + bounds.origin;
        let base = |inset: f32, top: f32, bottom: f32| {
            Bounds::from_corners(
                point(device.left() + px(inset), device.bottom() + px(top)),
                point(device.right() - px(inset), device.bottom() + px(bottom)),
            )
        };
        if there {
            let mut shade = |bounds, blur: f32, alpha| {
                let shadow = gpui::BoxShadow {
                    color: gpui::black().opacity(alpha),
                    offset: Pos::default(),
                    blur_radius: px(blur),
                    spread_radius: px(0.),
                    inset: false,
                };
                window.paint_drop_shadows(bounds, px(2.).into(), &[shadow]);
            };
            shade(base(6., -2., 2.), 8. + 5. * lift, 0.5 - 0.15 * lift);
            shade(base(3., -2., 0.), 3. + 6. * lift, 0.9 - 0.45 * lift);
        }
        for x in [device.left() + px(13.), device.right() - px(24.)] {
            let pad = Bounds::new(point(x, device.bottom() - px(1.)), size(px(11.), px(3.)));
            window.paint_quad(fill(pad, rgb(0x0a0c0d)).corner_radii(px(1.)));
        }
    };
    let foot = canvas(
        |_, _, _| (),
        move |bounds, _, window, _| paint(bounds, window),
    );
    foot.absolute().inset_0()
}

pub(super) fn ticket_width(name: &str, origin: Option<&str>, fonts: &Typography, cx: &App) -> f32 {
    let origin = origin.map_or(0., |origin| {
        let font = gpui::font(cx.theme().font_family.clone());
        TICKET_GAP + f32::from(fonts.line(origin, ORIGIN_TEXT, font))
    });
    let name = fonts.line(name, TICKET_TEXT, face(FontWeight::MEDIUM, cx));
    let text = f32::from(name) + origin;
    (text + TICKET_PAD + CODE + 5.).min(TICKET_MOST)
}

pub(super) fn ticket(name: &str, origin: Option<&str>, lift: f32, paper: (u32, u32)) -> Div {
    row()
        .h(px(shelves::EDGE - 2.))
        .px(px(TICKET_PAD))
        .gap(px(TICKET_GAP))
        .bg(rgb(blend(paper.0, paper.1, lift)))
        .border_x_1()
        .border_color(gpui::black().opacity(0.18))
        .text_size(px(TICKET_TEXT))
        .text_color(rgb(instruments::INK))
        .child(one_line(heavy(name)).font_weight(FontWeight::MEDIUM))
        .children(origin.map(|origin| {
            let origin = muted(origin).text_color(rgb(FAINT));
            one_line(origin.text_size(px(ORIGIN_TEXT))).flex_1()
        }))
}

pub(super) fn holder() -> Div {
    column()
        .relative()
        .py(px(LIP))
        .bg(channel())
        .shadow(vec![instruments::shadow(1., 3., 6., 0x00000080)])
}

pub(super) fn more(strength: f32) -> Div {
    let shade = strip(0., 10.).left(px(4.)).right(px(4.));
    let shade = shade.top_auto().bottom(px(LIP));
    shade.bg(wash(0., 0x0b1013, 0.45 * strength))
}
