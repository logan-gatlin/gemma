use crate::settings;
use gemma::sound::{self, Sample};
use std::sync::{Arc, LazyLock};

#[derive(Clone, Copy)]
pub(super) enum Click {
    Seat,
    Release,
}

fn decoded(wav: &'static [u8]) -> Arc<[Sample]> {
    sound::decode(wav).expect("embedded cable sound must be a valid WAV")
}

impl Click {
    fn sound(self) -> &'static Arc<[Sample]> {
        static SEAT: LazyLock<Arc<[Sample]>> =
            LazyLock::new(|| decoded(include_bytes!("../../../assets/cables/seat.wav")));
        static RELEASE: LazyLock<Arc<[Sample]>> =
            LazyLock::new(|| decoded(include_bytes!("../../../assets/cables/release.wav")));
        match self {
            Self::Seat => &SEAT,
            Self::Release => &RELEASE,
        }
    }

    pub fn play(self) {
        let volume = settings::cable_click_volume() / 100.;
        if volume > 0. && !cfg!(test) {
            let sound = self.sound().iter();
            let sound = sound.map(|sample| sample.map(|n| n * volume as f32));
            sound::click(sound.collect());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicks_are_distinct_bounded_and_decay_to_silence() {
        let [seat, release] = [Click::Seat, Click::Release].map(Click::sound);
        assert_ne!(seat, release);
        for wave in [seat, release] {
            let peak = |s: &[Sample]| s.iter().fold(0_f32, |m, n| m.max(n[0].abs()));
            assert!(wave.iter().flatten().all(|n| n.is_finite()));
            assert!((0.1..0.8).contains(&peak(wave)));
            assert!(peak(&wave[wave.len() - 96..]) < 0.002);
        }
    }
}
