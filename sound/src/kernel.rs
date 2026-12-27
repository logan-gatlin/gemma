use super::Sample;
use std::{f64::consts::PI, sync::OnceLock};

pub const REACH: usize = 16;
pub const WIDEST: usize = 4 * REACH;
const PHASES: usize = 512;
const CUT: f64 = 0.94;

fn bessel(x: f64) -> f64 {
    let (mut sum, mut term) = (1., 1.);
    for k in 1..24 {
        term *= (x / (2 * k) as f64).powi(2);
        sum += term;
    }
    sum
}

fn weight(x: f64) -> f64 {
    let edge = x / REACH as f64;
    if edge.abs() >= 1. {
        return 0.;
    }
    let sinc = if x == 0. {
        CUT
    } else {
        (PI * CUT * x).sin() / (PI * x)
    };
    sinc * bessel(9. * (1. - edge * edge).sqrt())
}

fn table(reach: usize) -> Vec<f32> {
    let scale = REACH as f64 / reach as f64;
    let rows = (0..=PHASES).flat_map(|phase| {
        let start = (reach - 1) as f64 + phase as f64 / PHASES as f64;
        let row: Vec<_> = (0..2 * reach)
            .map(|i| weight((i as f64 - start) * scale))
            .collect();
        let total: f64 = row.iter().sum();
        row.into_iter().map(move |w| (w / total) as f32)
    });
    rows.collect()
}

pub fn reach(speed: f64) -> usize {
    if speed.abs() <= 1.000_001 {
        REACH
    } else {
        ((REACH as f64 * speed.abs()).ceil() as usize).min(WIDEST)
    }
}

pub fn reader(reach: usize) -> impl Fn(&[Sample], f64) -> Sample {
    static TABLES: [OnceLock<Vec<f32>>; WIDEST + 1] = [const { OnceLock::new() }; WIDEST + 1];
    let rows = TABLES[reach].get_or_init(|| table(reach));
    let width = 2 * reach;
    move |around, part| {
        let place = part * PHASES as f64;
        let row = (place as usize).min(PHASES - 1);
        let blend = (place - row as f64) as f32;
        let (a, b) = rows[row * width..][..2 * width].split_at(width);
        let around = &around[..width];
        let mut sum = [[0_f32; 2]; 4];
        for i in 0..width {
            let w = a[i] + blend * (b[i] - a[i]);
            sum[i % 4][0] += w * around[i][0];
            sum[i % 4][1] += w * around[i][1];
        }
        std::array::from_fn(|c| sum[0][c] + sum[1][c] + sum[2][c] + sum[3][c])
    }
}
