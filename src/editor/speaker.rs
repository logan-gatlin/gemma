use super::playback::Status;
use gemma::{
    LiveGraph,
    sound::{Book, Session},
};
use std::time::Instant;

#[derive(Default)]
pub(super) struct Speaker {
    session: Option<(u64, Session)>,
    book: Book,
    pace: Option<f64>,
}

impl Speaker {
    pub fn follow(
        &mut self,
        live: &mut LiveGraph,
        status: &Status,
        visit: Option<u64>,
        due: impl Fn(f64) -> Instant,
    ) {
        let mut beats = live.beats();
        for beat in &beats {
            self.book.note(beat);
        }
        let Some(visit) = visit else {
            return self.leave();
        };
        if self.session.as_ref().is_some_and(|(at, _)| *at != visit) {
            self.leave();
        }
        if cfg!(test) || self.book.is_blank() && self.session.is_none() {
            return;
        }
        if self.session.is_none() {
            beats = vec![self.book.anew(status.position)];
        }
        let (_, session) = self
            .session
            .get_or_insert_with(|| (visit, Session::default()));
        let pace = status.runs().then_some(status.rate);
        if pace != self.pace {
            match pace {
                Some(pace) => session.play(pace),
                None => session.pause(),
            }
            self.pace = pace;
        }
        for beat in beats {
            let due = due(beat.time);
            if pace.is_some() && gemma::profiler::recording().is_some() {
                gemma::profiler::record("sound: tick to queue", due.elapsed());
            }
            session.beat(beat, due);
        }
    }

    pub fn listen(&self, live: &mut LiveGraph) {
        if let Some((_, session)) = &self.session {
            live.hear(session.rate(), session.heard());
        }
    }

    pub fn rest(&mut self) {
        if let Some((_, session)) = &self.session {
            session.pause();
        }
        self.pace = None;
    }

    pub fn leave(&mut self) {
        self.session = None;
        self.pace = None;
    }
}
