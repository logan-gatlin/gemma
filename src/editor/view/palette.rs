use gpui::{linear_color_stop, linear_gradient, rgba};
use std::f32::consts::PI;

pub(super) const RED: u32 = 0xff5638;
pub(super) const ORANGE: u32 = 0xff932e;
pub(super) const YELLOW: u32 = 0xffc52e;
pub(super) const GREEN: u32 = 0x12a06b;
pub(super) const SKY: u32 = 0x8bd7f3;
pub(super) const ROYAL: u32 = 0x2b5cf0;
pub(super) const VIOLET: u32 = 0x8a5ff2;
pub(super) const PINK: u32 = 0xffb0c6;
pub(super) const CREAM: u32 = 0xf7edd8;
pub(super) const INK: u32 = 0x14161b;
pub(super) const SHADE: u32 = 0x20242c;
pub(super) const CREASE: u32 = 0xe4d5b8;
pub(super) const FADED: u32 = 0x5f5b52;
pub(super) const ASH: u32 = 0xb3a98f;
pub(super) const CHALK: u32 = 0xe6f1fb;
pub(super) const GLOW: u32 = 0x6fe3ff;
pub(super) const INSIDE: u32 = 0x0e2a4b;
pub(super) const DUSK: u32 = 0x0c2443;
pub(super) const CARDBOARD: u32 = 0xcdbd9d;
pub(super) const PATCH: u32 = 0x0b213d;
pub(super) const TILE: u32 = 0x1d4a7c;
pub(super) const SEAM: u32 = 0x2b5687;
pub(super) const HAZE: u32 = 0x86a5cb;
pub(super) const MIST: u32 = 0xb4cbe6;

pub(super) const HEADING: f32 = 14.;
pub(super) const SAYING: f32 = 13.;
pub(super) const WORD: f32 = 12.;
pub(super) const SMALL_WORD: f32 = 11.;
pub(super) const SIDE_WORD: f32 = 10.5;
pub(super) const RIM: f32 = 4.;
pub(super) const LOW: f32 = 4.;
pub(super) const DROP: f32 = 8.;
pub(super) const DROP_DARK: f32 = 0.35;
pub(super) const TOP: f32 = 56.;
pub(super) const PRESS: f32 = 28.;
pub(super) const FIELD: f32 = 36.;
pub(super) const CORNER: f32 = 8.;
pub(super) const SLIP: f32 = 14.;

pub(super) fn ink(color: u32) -> u32 {
    match color {
        RED | ROYAL | GREEN | VIOLET | INK | SHADE => CREAM,
        _ => INK,
    }
}

pub(super) fn blend(from: u32, to: u32, t: f32) -> u32 {
    let part = |shift: u32| {
        let at = |color: u32| (color >> shift & 0xff) as f32;
        ((at(from) + (at(to) - at(from)) * t).round() as u32) << shift
    };
    part(16) | part(8) | part(0)
}

pub(super) fn fade(angle: f32, from: u32, to: u32) -> gpui::Background {
    linear_gradient(
        angle,
        linear_color_stop(rgba(from), 0.),
        linear_color_stop(rgba(to), 1.),
    )
}

pub(super) fn tint(package: &str) -> Option<u32> {
    Some(match package.strip_prefix("@gemma/")? {
        "basics" => CREAM,
        "data" => SKY,
        "math" => YELLOW,
        "signals" => PINK,
        "motion" => VIOLET,
        "devices" => GREEN,
        "graphics" => ORANGE,
        "scene" => ROYAL,
        "sound" => RED,
        _ => return None,
    })
}

pub(super) fn quiet(color: u32) -> u32 {
    let light = if ink(color) == CREAM { 0.5 } else { 0. };
    blend(SHADE, blend(color, CREAM, light), 0.75)
}

pub(super) const HEART: f32 = 47.;
const HAIR: f32 = 1.6;
const ROOT: f32 = 24.;

pub(super) struct Cut {
    pub tip: f32,
    pub word: f32,
    side: f32,
    bend: f32,
    broad: f32,
}

const fn cut(tip: f32, word: f32, [side, bend, broad]: [f32; 3]) -> Cut {
    Cut {
        tip,
        word,
        side,
        bend,
        broad,
    }
}

const CUTS: [Cut; 7] = [
    cut(142., 92., [48., 42., 72.]),
    cut(144., 94., [70., 46., 72.]),
    cut(146., 95., [88., 38., 64.]),
    cut(150., 97., [98., 32., 56.]),
    cut(154., 101., [106., 28., 50.]),
    cut(162., 108., [114., 26., 43.]),
    cut(170., 115., [122., 24., 37.]),
];

pub(super) fn share(petals: usize) -> f32 {
    PI / petals.max(2) as f32
}

impl Cut {
    pub fn of(petals: usize) -> &'static Self {
        &CUTS[petals.clamp(2, 8) - 2]
    }

    pub fn petal(&self, petals: usize, rim: f32) -> Vec<[f32; 2]> {
        const STEPS: usize = 20;
        let (sin, cos) = share(petals).sin_cos();
        let side = |far: f32| [far * cos + HAIR * sin, far * sin - HAIR * cos];
        let (from, over) = (side(self.side), side(self.side + self.bend));
        let curve = (0..=STEPS).map(|n| {
            let t = n as f32 / STEPS as f32;
            let u = 1. - t;
            [0, 1].map(|i| {
                let end = [self.tip, 0.][i];
                let high = [self.tip, self.broad][i];
                u * u * (u * from[i] + 3. * t * over[i]) + t * t * (3. * u * high + t * end)
            })
        });
        let half: Vec<_> = [side(ROOT)].into_iter().chain(curve).collect();
        let back = half.iter().rev().skip(1).map(|[x, y]| [*x, -y]);
        let edge: Vec<_> = half.iter().copied().chain(back).collect();
        if rim == 0. {
            return edge;
        }
        let last = edge.len() - 1;
        let out = (0..=last).map(|n| {
            let (a, b) = (edge[n.saturating_sub(1)], edge[(n + 1).min(last)]);
            let (x, y) = (b[0] - a[0], b[1] - a[1]);
            let far = x.hypot(y).max(0.01);
            [edge[n][0] - rim * y / far, edge[n][1] + rim * x / far]
        });
        out.collect()
    }
}
