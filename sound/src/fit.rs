use std::time::{Duration, Instant};

const CLOSE: u32 = 400;
const ROW: u32 = 3;

#[derive(Default)]
pub struct Fit {
    last: Option<Instant>,
    behind: f64,
    since: u32,
    row: u32,
}

impl Fit {
    pub fn wider(&mut self, at: Instant, frames: usize, rate: u32, lost: bool) -> u32 {
        let count = |time: Duration| time.as_secs_f64() * f64::from(rate);
        let (length, spent) = (frames as f64, count(at.elapsed()));
        let last = self.last.replace(at).unwrap_or(at);
        let passed = count(at.saturating_duration_since(last));
        if lost || 2. * passed > length && self.behind > length {
            self.row = if self.since < CLOSE { self.row + 1 } else { 0 };
            (self.since, self.behind) = (0, 0.);
        }
        self.behind = (self.behind + passed - length).max(0.);
        let slow = 2. * spent > length;
        self.since = self.since.saturating_add(if slow { CLOSE } else { 1 });
        if self.row < ROW { 0 } else { 2 * frames as u32 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    struct Pretended {
        fit: Fit,
        now: Instant,
        block: u32,
        free: u32,
        tells: bool,
    }

    impl Pretended {
        fn new(now: Instant, block: u32, tells: bool) -> Self {
            Self {
                fit: Fit::default(),
                now,
                block,
                free: 0,
                tells,
            }
        }

        fn take(&mut self, frames: u32) -> bool {
            self.now += Duration::from_secs_f64(f64::from(frames) / f64::from(RATE));
            let lost = self.free + frames > 2 * self.block;
            let mut told = lost && self.tells;
            self.free = (self.free + frames).min(2 * self.block);
            while self.free >= self.block {
                self.free -= self.block;
                let told = std::mem::take(&mut told);
                let wider = self.fit.wider(self.now, self.block as usize, RATE, told);
                if wider > self.block {
                    *self = Self::new(self.now, wider, self.tells);
                }
            }
            lost
        }
    }

    #[test]
    fn a_stream_grows_until_it_holds_what_is_taken_at_once() {
        for tells in [false, true] {
            let mut stream = Pretended::new(Instant::now(), 256, tells);
            for (taken, block) in [
                (64, 256),
                (512, 256),
                (300, 512),
                (1024, 512),
                (557, 1024),
                (4096, 2048),
                (64, 2048),
            ] {
                for _ in 0..2000 {
                    stream.take(taken);
                }
                let lost = (0..2000).any(|_| stream.take(taken));
                assert_eq!((lost, stream.block), (false, block), "{taken}");
            }
        }
    }

    #[test]
    fn a_stream_stays_as_it_is_after_single_losses_and_slow_blocks() {
        for tells in [false, true] {
            let mut stream = Pretended::new(Instant::now(), 256, tells);
            for n in 0..5000 {
                stream.take(if n % 500 == 0 { 4096 } else { 256 });
            }
            let past = Instant::now().checked_sub(Duration::from_mins(1)).unwrap();
            let mut slow = Pretended::new(past, 256, tells);
            for _ in 0..1000 {
                slow.take(1024);
            }
            assert_eq!([stream.block, slow.block], [256; 2]);
        }
    }
}
