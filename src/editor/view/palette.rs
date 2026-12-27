pub(super) use super::colors::*;
use gpui::{linear_color_stop, linear_gradient, rgba};
use std::f32::consts::PI;

pub(super) const GROUND: u32 = 0x12335a;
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

pub(super) const HEART: f32 = 47.;
const HAIR: f32 = 1.6;
const ROOT: f32 = 24.;

#[derive(Clone, Copy)]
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

const FEW: [Cut; 2] = [
    cut(154., 99., [88., 40., 40.]),
    cut(160., 97., [112., 28.5, 28.5]),
];

const CUTS: [Cut; 5] = [
    cut(146., 95., [88., 38., 64.]),
    cut(150., 97., [98., 32., 56.]),
    cut(154., 101., [106., 28., 50.]),
    cut(162., 108., [114., 26., 43.]),
    cut(170., 115., [122., 24., 37.]),
];

pub(super) fn share(petals: f32) -> f32 {
    PI / petals.max(2.)
}

fn lobed(petals: f32) -> f32 {
    (4. - petals).clamp(0., 1.)
}

pub(super) fn petal(petals: f32, rim: f32) -> Vec<[f32; 2]> {
    const LOBE: usize = 12;
    let half = share(petals);
    let whole = || Cut::among(&CUTS, petals - 4.).lobe(half, [HAIR; 2], 3 * LOBE + 1);
    let three = || {
        let cut = Cut::among(&FEW, petals - 2.);
        let hairs = [[HAIR, 0.], [0., 0.], [0., HAIR]];
        let lobes = hairs.into_iter().zip([2., 0., -2.]);
        let lobes = lobes.flat_map(|(hairs, turn)| {
            let (sin, cos) = (turn * half / 3.).sin_cos();
            let lobe = cut.lobe(half / 3., hairs, LOBE).into_iter();
            lobe.map(move |[x, y]| [x * cos - y * sin, x * sin + y * cos])
        });
        lobes.collect::<Vec<_>>()
    };
    let edge = match lobed(petals) {
        0. => whole(),
        1. => three(),
        part => {
            let both = whole().into_iter().zip(three());
            both.map(|(a, b)| [0, 1].map(|i| a[i] + (b[i] - a[i]) * part))
                .collect()
        }
    };
    let root = side(half, HAIR, ROOT);
    let ends = [root, [root[0], -root[1]]];
    let edge: Vec<_> = [ends[0]].into_iter().chain(edge).chain([ends[1]]).collect();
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

fn side(half: f32, hair: f32, far: f32) -> [f32; 2] {
    let (sin, cos) = half.sin_cos();
    [far * cos + hair * sin, far * sin - hair * cos]
}

impl Cut {
    pub fn of(petals: f32) -> Self {
        let few = Self::among(&FEW, petals - 2.);
        few.toward(&Self::among(&CUTS, petals - 4.), 1. - lobed(petals))
    }

    fn among(cuts: &[Self], at: f32) -> Self {
        let at = at.clamp(0., (cuts.len() - 1) as f32);
        cuts[at.floor() as usize].toward(&cuts[at.ceil() as usize], at.fract())
    }

    fn toward(&self, next: &Self, at: f32) -> Self {
        let part = |from: f32, to: f32| from + (to - from) * at;
        Self {
            tip: part(self.tip, next.tip),
            word: part(self.word, next.word),
            side: part(self.side, next.side),
            bend: part(self.bend, next.bend),
            broad: part(self.broad, next.broad),
        }
    }

    fn lobe(&self, share: f32, hairs: [f32; 2], steps: usize) -> Vec<[f32; 2]> {
        let half = |hair: f32| -> Vec<[f32; 2]> {
            let from = side(share, hair, self.side);
            let over = side(share, hair, self.side + self.bend);
            let curve = (0..=steps).map(|n| {
                let t = n as f32 / steps as f32;
                let u = 1. - t;
                [0, 1].map(|i| {
                    let end = [self.tip, 0.][i];
                    let high = [self.tip, self.broad][i];
                    u * u * (u * from[i] + 3. * t * over[i]) + t * t * (3. * u * high + t * end)
                })
            });
            curve.collect()
        };
        let back = half(hairs[1]).into_iter().rev().skip(1);
        let there = half(hairs[0]).into_iter();
        there.chain(back.map(|[x, y]| [x, -y])).collect()
    }
}
