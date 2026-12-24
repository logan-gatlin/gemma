use super::playback::Status;
use gemma::{LiveGraph, sound::Session};
use std::time::Instant;

#[derive(Default)]
pub(super) struct Speaker {
    session: Option<Session>,
    pace: Option<f64>,
}

impl Speaker {
    pub fn follow(&mut self, live: &mut LiveGraph, status: &Status, due: impl Fn(f64) -> Instant) {
        let beats = live.beats();
        if cfg!(test) || beats.is_empty() && self.session.is_none() {
            return;
        }
        let session = self.session.get_or_insert_default();
        let pace = f64::from(live.simulation_hz()) * status.rate;
        let pace = status.running.then_some(pace);
        if pace != self.pace {
            match pace {
                Some(pace) => session.play(pace),
                None => session.pause(),
            }
            self.pace = pace;
        }
        let hz = f64::from(live.simulation_hz());
        for beat in beats {
            let due = due(beat.tick as f64 / hz);
            session.beat(beat, due);
        }
        live.hear(session.rate(), session.heard());
    }

    pub fn rest(&mut self) {
        if let Some(session) = &self.session {
            session.pause();
        }
        self.pace = None;
    }
}
