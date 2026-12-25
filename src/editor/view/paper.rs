use super::*;
use gpui::RenderImage;
use std::sync::{Arc, LazyLock};

pub(super) const INK: u32 = 0xe6f1fb;
const CHOSEN: u32 = 0x6fe3ff;
pub(super) const INSIDE: u32 = 0x0e2a4b;
pub(super) const PATCH: u32 = 0x0b213d;
const DUSK: u32 = 0x05101f66;
const SHADE: u32 = 0x05101f;
const DEEP: [f32; 3] = [11., 40., 77.];
const PALE: [f32; 3] = [26., 74., 124.];
const WASH: gpui::Size<u32> = gpui::Size {
    width: 256,
    height: 1024,
};
const GRAIN: gpui::Size<u32> = gpui::Size {
    width: 512,
    height: 512,
};
const STEP: i64 = 5;

pub(super) fn far(scale: f32) -> f32 {
    1. - rise(0.25, 0.75, scale)
}

pub(super) fn chosen(scale: f32) -> gpui::Hsla {
    rgb(library::blend(CHOSEN, 0xbdf4ff, far(scale))).into()
}

pub(super) fn lit() -> gpui::Hsla {
    gpui::Hsla::from(rgb(INK)).opacity(0.14)
}

pub(super) fn line() -> gpui::Hsla {
    gpui::Hsla::from(rgb(INK)).opacity(0.3)
}

pub(super) fn patch(on: Div) -> Div {
    on.bg(rgb(PATCH)).border_color(line())
}

fn hash(x: u32, y: u32) -> f32 {
    let mut h = x.wrapping_mul(0x9e37_79b1) ^ y.wrapping_mul(0x85eb_ca77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    (h ^ (h >> 15)) as f32 / u32::MAX as f32
}

fn noise([x, y]: [f32; 2], cells: [u32; 2], seed: u32) -> f32 {
    let (x, y) = (x * cells[0] as f32, y * cells[1] as f32);
    let ease = |t: f32| t * t * (3. - 2. * t);
    let (right, down) = (ease(x.fract()), ease(y.fract()));
    let at = |i, j| {
        let (x, y) = ((x as u32 + i) % cells[0], (y as u32 + j) % cells[1]);
        hash(x + seed, y)
    };
    let across = |j| at(0, j) + (at(1, j) - at(0, j)) * right;
    across(0) + (across(1) - across(0)) * down
}

fn cloud(at: [f32; 2], cells: [u32; 2], seed: u32) -> f32 {
    let octave = |i: u32| noise(at, cells.map(|n| n << i), seed + 7919 * i) / (2 << i) as f32;
    (0..4).map(octave).sum()
}

fn tile(room: gpui::Size<u32>, color: impl Fn([f32; 2], [u32; 2]) -> [f32; 4]) -> Arc<RenderImage> {
    let pixels = image::RgbaImage::from_fn(room.width + 2, room.height + 2, |x, y| {
        let at = [
            (x + room.width - 1) % room.width,
            (y + room.height - 1) % room.height,
        ];
        let part = [
            (at[0] as f32 + 0.5) / room.width as f32,
            (at[1] as f32 + 0.5) / room.height as f32,
        ];
        let [r, g, b, a] = color(part, at).map(|v| v.round() as u8);
        image::Rgba([b, g, r, a])
    });
    Arc::new(RenderImage::new(vec![image::Frame::new(pixels)]))
}

struct Paper {
    wash: Arc<RenderImage>,
    grain: Arc<RenderImage>,
}

static PAPER: LazyLock<Paper> = LazyLock::new(|| Paper {
    wash: tile(WASH, |at, _| {
        let blot = cloud(at, [7, 7], 0);
        let stroke = cloud(at, [4, 61], 40);
        let light = 0.2 + 0.55 * blot + 0.25 * stroke;
        let [r, g, b] = [0, 1, 2].map(|i| DEEP[i] + (PALE[i] - DEEP[i]) * light);
        [r, g, b, 255.]
    }),
    grain: tile(GRAIN, |at, [x, y]| {
        let fiber = noise(at, [230, 230], 90);
        [230., 241., 251., 255. * (0.022 * hash(x, y) + 0.02 * fiber)]
    }),
});

pub(in crate::editor) fn prepare() {
    std::thread::spawn(|| LazyLock::force(&PAPER));
}

fn lay(
    image: Arc<RenderImage>,
    texels: gpui::Size<u32>,
    room: gpui::Size<Pixels>,
    pan: Pos,
    opacity: f32,
) -> Option<Div> {
    let paint = move |bounds: Bounds<Pixels>, (), window: &mut Window, _: &mut gpui::App| {
        let start = |pan: Pixels, side: Pixels| px(f32::from(pan).rem_euclid(side.into())) - side;
        let corner = point(start(pan.x, room.width), start(pan.y, room.height));
        let rim = size(
            room.width / texels.width as f32,
            room.height / texels.height as f32,
        );
        window.paint_layer(|window| {
            let mut y = corner.y;
            while y < bounds.size.height {
                let mut x = corner.x;
                while x < bounds.size.width {
                    let ends = [point(x, y), point(x + room.width, y + room.height)];
                    let [from, to] = ends.map(|at| bounds.origin + cards::whole(at, window));
                    let part = Bounds::from_corners(from, to);
                    let whole = Bounds::from_corners(
                        from - point(rim.width, rim.height),
                        to + point(rim.width, rim.height),
                    );
                    let round = Default::default();
                    let _ = window.paint_image(part, whole, round, image.clone(), 0, false);
                    x += room.width;
                }
                y += room.height;
            }
        });
    };
    (opacity > 0.).then(|| {
        div()
            .absolute()
            .size_full()
            .opacity(opacity)
            .child(canvas(|_, _, _| (), paint).size_full())
    })
}

pub(super) fn hair(window: &Window) -> Pixels {
    px(1. / window.scale_factor()).max(px(0.5))
}

fn rise(from: f32, to: f32, at: f32) -> f32 {
    let t = ((at - from) / (to - from)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn strength(space: f32, fine: bool) -> f32 {
    let strong = if fine { 0. } else { rise(20., 45., space) };
    rise(5., 9., space) * (0.09 + 0.13 * strong)
}

fn rule(pan: Pos, scale: f32, bounds: Bounds<Pixels>, window: &mut Window) {
    let spaces: Vec<_> = (0..10).map(|k| GRID * scale * 5_f32.powi(k)).collect();
    let first = spaces.iter().position(|space| *space > 5.);
    let Some(first) = first else {
        return;
    };
    let space = spaces[first];
    let inks: Vec<_> = (first..spaces.len())
        .map(|k| rgb(INK).opacity(strength(spaces[k], k == 0)))
        .collect();
    let thin = hair(window);
    let mut draw = |pan: Pixels, room: Pixels, lay: &dyn Fn(Pixels) -> Bounds<Pixels>| {
        let place = |i: i64| pan + px(i as f32 * space);
        let mut i = (-f32::from(pan) / space).ceil() as i64;
        while place(i) < room {
            let level = (0..inks.len() - 1).find(|k| i % STEP.pow(*k as u32 + 1) != 0);
            let ink = inks[level.unwrap_or(inks.len() - 1)];
            window.paint_quad(fill(lay(place(i)), ink));
            i += 1;
        }
    };
    let Bounds { origin, size: room } = bounds;
    draw(pan.x, room.width, &|x| {
        Bounds::new(origin + point(x, px(0.)), size(thin, room.height))
    });
    draw(pan.y, room.height, &|y| {
        Bounds::new(origin + point(px(0.), y), size(room.width, thin))
    });
}

fn blank(pan: Pos, scale: f32) -> Div {
    let octave = scale.log2().floor();
    let part = scale.log2() - octave;
    let zoom = part.exp2();
    let turned = rise(0.3, 0.7, part);
    let layers = |image: &Arc<RenderImage>, texels: gpui::Size<u32>, side: f32, under: f32| {
        let room = |zoom: f32| size(px(side * zoom), px(side * zoom));
        let first = lay(image.clone(), texels, room(zoom), pan, under);
        let next = lay(image.clone(), texels, room(zoom * 0.5), pan, turned);
        first.into_iter().chain(next)
    };
    let Paper { wash, grain } = &*PAPER;
    div()
        .absolute()
        .size_full()
        .children(layers(wash, WASH, 2048., f32::from(turned < 1.)))
        .children(layers(grain, GRAIN, 512., 1. - turned))
}

fn ruled(pan: Pos, scale: f32) -> Div {
    let lines = canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            window.paint_layer(|window| rule(pan, scale, bounds, window));
        },
    );
    div().absolute().size_full().child(lines.size_full())
}

pub(super) fn sheet(pan: Pos, scale: f32, inside: bool) -> Div {
    blank(pan, scale)
        .when(inside, |s| {
            s.child(div().absolute().size_full().bg(rgba(DUSK)))
        })
        .child(ruled(pan, scale))
}

pub(super) fn window_onto(ground: Div) -> impl IntoElement {
    canvas(
        move |bounds, window, cx| {
            let mut ground = ground.into_any_element();
            let mask = Some(gpui::ContentMask { bounds });
            window.with_content_mask(mask, |window| {
                let room = window.viewport_size().into();
                ground.prepaint_as_root(Pos::default(), room, window, cx);
            });
            ground
        },
        |bounds, mut ground, window, cx| {
            let mask = Some(gpui::ContentMask { bounds });
            window.with_content_mask(mask, |window| ground.paint(window, cx));
        },
    )
    .absolute()
    .inset_0()
    .size_full()
}

pub(super) fn plain() -> Div {
    blank(Pos::default(), 1.)
}

pub(super) fn scrap() -> Div {
    div().absolute().size_full().overflow_hidden().child(sheet(
        pos(GRID * 0.5, GRID * 0.5),
        0.75,
        false,
    ))
}

pub(super) fn lip(offset: f32) -> Div {
    let shade = ((offset / 24.).clamp(0., 1.) * 0x99 as f32) as u32;
    div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(px(18.))
        .bg(library::fade(180., SHADE << 8 | shade, SHADE << 8))
}
