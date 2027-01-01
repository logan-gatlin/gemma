use super::{
    palette::{CHALK, GLOW},
    *,
};
use gpui::RenderImage;
use std::sync::{Arc, LazyLock};

const SHADOW: u32 = 0x05101f66;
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
    rgb(palette::blend(GLOW, 0xbdf4ff, far(scale))).into()
}

pub(super) fn lit() -> gpui::Hsla {
    gpui::Hsla::from(rgb(CHALK)).opacity(0.14)
}

fn hash(x: u32, y: u32) -> f32 {
    let mut h = x.wrapping_mul(0x9e37_79b1) ^ y.wrapping_mul(0x85eb_ca77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    (h ^ (h >> 15)) as f32 / u32::MAX as f32
}

fn noise([x, y]: [f32; 2], cells: [u32; 2], seed: u32) -> f32 {
    let (x, y) = (x * cells[0] as f32, y * cells[1] as f32);
    let (right, down) = (motion::ease(x.fract()), motion::ease(y.fract()));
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
    flecks: Arc<RenderImage>,
}

static PAPER: LazyLock<Paper> = LazyLock::new(|| Paper {
    wash: tile(WASH, |at, _| {
        let blot = cloud(at, [7, 7], 0);
        let stroke = cloud(at, [4, 61], 40);
        let light = 0.2 + 0.55 * blot + 0.25 * stroke;
        let [r, g, b] = [0, 1, 2].map(|i| DEEP[i] + (PALE[i] - DEEP[i]) * light);
        [r, g, b, 255.]
    }),
    flecks: tile(GRAIN, |at, [x, y]| {
        let grit = hash(x, y) + 0.65 * noise(at, [184, 231], 47) - 0.825;
        let [r, g, b] = if grit < 0. {
            [65., 36., 13.]
        } else {
            [255., 253., 229.]
        };
        let fade = (at[1].min(1. - at[1]) * 8.).clamp(0., 1.);
        [r, g, b, 32. * grit.abs() * fade]
    }),
    grain: tile(GRAIN, |at, [x, y]| {
        let fiber = noise(at, [230, 230], 90);
        [230., 241., 251., 255. * (0.022 * hash(x, y) + 0.02 * fiber)]
    }),
});

pub(super) fn fibers(room: Bounds<Pixels>, pen: &mut Pen) {
    pen.image(room, PAPER.flecks.clone());
}

pub(in crate::editor) fn prepare() {
    std::thread::spawn(|| LazyLock::force(&PAPER));
}

fn lay(
    image: &Arc<RenderImage>,
    texels: gpui::Size<u32>,
    side: f32,
    pan: Pos,
    opacity: f32,
    bounds: Bounds<Pixels>,
    window: &mut Window,
) {
    if opacity <= 0. {
        return;
    }
    let start = |pan: Pixels| px(f32::from(pan).rem_euclid(side) - side);
    let corner = pan.map(start);
    let rim = size(
        px(side / texels.width as f32),
        px(side / texels.height as f32),
    );
    let paint = |window: &mut Window| {
        let mut y = corner.y;
        while y < bounds.size.height {
            let mut x = corner.x;
            while x < bounds.size.width {
                let ends = [point(x, y), point(x + px(side), y + px(side))];
                let [from, to] = ends.map(|at| bounds.origin + cards::whole(at, window));
                let part = Bounds::from_corners(from, to);
                let whole = Bounds::from_corners(
                    from - point(rim.width, rim.height),
                    to + point(rim.width, rim.height),
                );
                let _ =
                    window.paint_image(part, whole, Default::default(), image.clone(), 0, false);
                x += px(side);
            }
            y += px(side);
        }
    };
    window.with_element_opacity(Some(opacity), |window| window.paint_layer(paint));
}

pub(super) fn hair(window: &Window) -> Pixels {
    px(1. / window.scale_factor()).max(px(0.5))
}

fn rise(from: f32, to: f32, at: f32) -> f32 {
    motion::ease((at - from) / (to - from))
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
        .map(|k| rgb(CHALK).opacity(strength(spaces[k], k == 0)))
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

fn blank(pan: Pos, scale: f32, bounds: Bounds<Pixels>, window: &mut Window) {
    let octave = scale.log2().floor();
    let part = scale.log2() - octave;
    let zoom = part.exp2();
    let turned = rise(0.3, 0.7, part);
    let Paper { wash, grain, .. } = &*PAPER;
    let first = f32::from(turned < 1.);
    for (image, texels, side, under) in [
        (wash, WASH, 2048. * zoom, first),
        (grain, GRAIN, 512. * zoom, 1. - turned),
    ] {
        lay(image, texels, side, pan, under, bounds, window);
        lay(image, texels, side * 0.5, pan, turned, bounds, window);
    }
}

pub(super) fn paint(pan: Pos, scale: f32, bounds: Bounds<Pixels>, window: &mut Window) {
    blank(pan, scale, bounds, window);
    window.paint_layer(|window| rule(pan, scale, bounds, window));
}

fn painted(paint: impl FnOnce(Bounds<Pixels>, &mut Window) + 'static) -> Div {
    let paper = canvas(|_, _, _| (), |bounds, (), window, _| paint(bounds, window));
    div().absolute().size_full().child(paper.size_full())
}

pub(super) fn sheet(pan: Pos, scale: f32) -> Div {
    painted(move |bounds, window| paint(pan, scale, bounds, window))
}

pub(super) fn scrap() -> Div {
    div()
        .absolute()
        .size_full()
        .overflow_hidden()
        .child(painted(|bounds, window| {
            let (pan, scale) = (pos(GRID * 0.5, GRID * 0.5), 0.75);
            blank(pan, scale, bounds, window);
            window.paint_quad(fill(bounds, rgba(SHADOW)));
            window.paint_layer(|window| rule(pan, scale, bounds, window));
        }))
}
