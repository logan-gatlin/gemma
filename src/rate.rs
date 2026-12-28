use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrameRate(pub u32, pub u32);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Exposure {
    pub fps: FrameRate,
    pub shutter: u16,
}

impl Exposure {
    pub const ANGLES: [u16; 5] = [0, 90, 180, 270, 360];
    pub const LOOKS: u16 = 16;

    pub fn label(self) -> String {
        if self.shutter == 0 {
            "Off".into()
        } else {
            format!("{}°", self.shutter)
        }
    }
}

impl Default for FrameRate {
    fn default() -> Self {
        Self(60, 1)
    }
}

impl From<u32> for FrameRate {
    fn from(hz: u32) -> Self {
        Self(hz, 1)
    }
}

impl FrameRate {
    pub const CHOICES: [Self; 8] = [
        Self(24000, 1001),
        Self(24, 1),
        Self(25, 1),
        Self(30000, 1001),
        Self(30, 1),
        Self(50, 1),
        Self(60000, 1001),
        Self(60, 1),
    ];

    pub fn label(self) -> String {
        if self.1 == 1 {
            self.0.to_string()
        } else {
            format!("{:.3}", self.hz())
                .trim_end_matches('0')
                .to_string()
        }
    }

    pub fn hz(self) -> f64 {
        f64::from(self.0) / f64::from(self.1)
    }

    pub fn seconds(self, frame: u32) -> f64 {
        f64::from(frame) * f64::from(self.1) / f64::from(self.0)
    }

    pub fn before(self, end: Duration) -> u128 {
        let before = (2 * end.as_nanos()).saturating_sub(1);
        (before * u128::from(self.0)).div_ceil(2_000_000_000 * u128::from(self.1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_on_the_cut_belongs_to_the_next_film() {
        for rate in FrameRate::CHOICES {
            for frame in [1, 13, 86_313, 215_784] {
                let at = Duration::from_secs_f64(rate.seconds(frame));
                assert_eq!(rate.before(at), u128::from(frame));
                assert_eq!(
                    rate.before(at + Duration::from_nanos(1)),
                    u128::from(frame) + 1
                );
            }
        }
    }
}
