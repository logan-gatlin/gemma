use super::playback::Status;
use gemma::{
    LiveGraph, profiler,
    sound::{Audio, Block},
};
use std::time::{Duration, Instant};

#[derive(Default)]
pub(super) struct Speaker {
    session: Option<(u64, Audio)>,
}

impl Speaker {
    pub fn follow(
        &mut self,
        live: &mut LiveGraph,
        status: &Status,
        visit: Option<u64>,
        due: impl Fn(f64) -> Instant,
    ) {
        let (blocks, inputs) = live.audio();
        let retry = live.retry_outputs();
        let Some(visit) = visit else {
            return self.leave();
        };
        if self.session.as_ref().is_some_and(|(at, _)| *at != visit) {
            self.leave();
        }
        if cfg!(test)
            || self.session.is_none() && inputs.is_empty() && blocks.is_empty() && retry.is_empty()
        {
            return;
        }
        if !status.runs() {
            return self.rest();
        }
        let (_, audio) = self
            .session
            .get_or_insert_with(|| (visit, Audio::default()));
        let speed = status.rate;
        audio.speed(speed);
        audio.inputs(inputs);
        for device in retry {
            audio.retry(device);
        }
        let period = Duration::from_secs_f64(1. / (f64::from(live.ticks()) * speed));
        for block in blocks {
            let end = due(block.end);
            if profiler::recording().is_some() {
                profiler::record("sound: tick to queue", end.elapsed());
            }
            audio.send(Block {
                pairs: block.pairs,
                device: block.device,
                group: block.group,
                start: due(block.start),
                end,
                period,
                speed,
                samples: block.samples,
            });
        }
    }

    pub fn listen(&mut self, live: &mut LiveGraph) {
        if let Some((_, audio)) = &mut self.session {
            live.capture(
                audio.devices(),
                audio.lost(),
                audio
                    .drain()
                    .into_iter()
                    .map(|part| (part.device, part.generation, part.lost, part.samples)),
            );
        }
    }

    pub fn rest(&mut self) {
        if let Some((_, audio)) = &mut self.session {
            audio.pause();
        }
    }

    pub fn leave(&mut self) {
        self.session = None;
    }
}
