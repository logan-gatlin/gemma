use super::{
    Sample,
    warm::{self, Grip},
};
use std::{f64::consts::PI, sync::LazyLock};

pub const REACH: usize = 16;
pub const WIDEST: usize = 4 * REACH;
const PHASES: usize = 512;
const TAPS: usize = 2 * REACH;
const CUT: f64 = 0.94;

pub struct Kernel {
    rows: Vec<[f32; TAPS]>,
    curve: Vec<f32>,
    _grips: [Grip; 2],
}

fn bessel(x: f64) -> f64 {
    let (mut sum, mut term) = (1., 1.);
    for k in 1..40 {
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
    sinc * bessel(9. * (1. - edge * edge).sqrt()) / bessel(9.)
}

impl Kernel {
    pub fn shared() -> &'static Self {
        static KERNEL: LazyLock<Kernel> = LazyLock::new(|| {
            let rows: Vec<_> = (0..=PHASES)
                .map(|phase| {
                    let part = phase as f64 / PHASES as f64;
                    let row: [f64; TAPS] =
                        std::array::from_fn(|i| weight(i as f64 - (REACH - 1) as f64 - part));
                    let sum: f64 = row.iter().sum();
                    row.map(|w| (w / sum) as f32)
                })
                .collect();
            let curve: Vec<_> = (0..=REACH * PHASES + 1)
                .map(|i| weight(i as f64 / PHASES as f64) as f32)
                .collect();
            Kernel {
                _grips: [Grip::new(&rows), Grip::new(&curve)],
                rows,
                curve,
            }
        });
        &KERNEL
    }

    pub fn wake(&self) {
        warm::wake(&self.rows);
        warm::wake(&self.curve);
    }

    pub fn reach(speed: f64) -> usize {
        if speed.abs() <= 1.000_001 {
            REACH
        } else {
            ((REACH as f64 * speed.abs()).ceil() as usize).min(WIDEST)
        }
    }

    pub fn read(&self, around: &[Sample], part: f64) -> Sample {
        let place = part * PHASES as f64;
        let row = (place as usize).min(PHASES - 1);
        let blend = (place - row as f64) as f32;
        let (a, b) = (&self.rows[row], &self.rows[row + 1]);
        let around: &[Sample; TAPS] = around.try_into().unwrap_or(&[[0.; 2]; TAPS]);
        let mut sum = [[0_f32; 2]; 4];
        for i in 0..TAPS {
            let w = a[i] + blend * (b[i] - a[i]);
            sum[i % 4][0] += w * around[i][0];
            sum[i % 4][1] += w * around[i][1];
        }
        std::array::from_fn(|c| sum[0][c] + sum[1][c] + sum[2][c] + sum[3][c])
    }

    pub fn read_fast(&self, around: &[Sample], part: f64) -> Sample {
        let reach = around.len() / 2;
        let scale = REACH as f64 / reach as f64 * PHASES as f64;
        let mut sum = [0_f32; 2];
        let mut total = 0.;
        for (i, sample) in around.iter().enumerate() {
            let place = (i as f64 - (reach - 1) as f64 - part).abs() * scale;
            let at = (place as usize).min(self.curve.len() - 2);
            let blend = (place - at as f64) as f32;
            let w = self.curve[at] + blend * (self.curve[at + 1] - self.curve[at]);
            sum[0] += w * sample[0];
            sum[1] += w * sample[1];
            total += w;
        }
        sum.map(|s| s / total)
    }
}
