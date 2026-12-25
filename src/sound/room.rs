use super::{
    Sample,
    mixer::{FADE, Ramp, settle},
    warm::{self, Grip},
};

const LINES: usize = 16;
const STEP: usize = 16;
const SMALLEST: f32 = 1.;
const LARGEST: f32 = 80.;
const SPEED: f32 = 343.;
const NEAR: f32 = 0.5;
const FAR: f32 = 1.7;
const DULL: f32 = 0.3;
const LEVEL: f32 = 0.5;
const MOVE: f32 = 0.06;

type Row = [f32; STEP];

pub struct Room {
    rate: f32,
    lines: Box<[f32]>,
    _grip: Grip,
    lap: usize,
    at: usize,
    size: Ramp,
    decay: Ramp,
    delays: [usize; LINES],
    next: [usize; LINES],
    goals: [usize; LINES],
    moved: Ramp,
    walls: Walls,
    held: [f32; LINES],
}

#[derive(Clone, Copy)]
struct Walls {
    gains: [f32; LINES],
    poles: [f32; LINES],
    level: f32,
}

impl Walls {
    fn new(delay: impl Fn(usize) -> f32, decay: f32) -> Self {
        let (mut gains, mut poles) = ([0.; LINES], [0.; LINES]);
        let mut kept = 0.;
        for i in 0..LINES {
            let low = 10_f32.powf(-3. * delay(i) / decay);
            let high = low.powf(1. / DULL);
            poles[i] = (low - high) / (low + high);
            gains[i] = low * (1. - poles[i]);
            kept += gains[i] * gains[i] / (1. - poles[i] * poles[i]) / LINES as f32;
        }
        let level = LEVEL / 4. * (1. - kept).max(0.).sqrt();
        Self {
            gains,
            poles,
            level,
        }
    }
}

fn reach(size: f32, rate: f32) -> [usize; LINES] {
    let path = size.clamp(SMALLEST, LARGEST) * 2. / 3.;
    std::array::from_fn(|i| {
        let far = NEAR * (FAR / NEAR).powf(i as f32 / (LINES - 1) as f32);
        ((path * far / SPEED * rate).round() as usize).max(STEP)
    })
}

fn lap(delays: &[usize; LINES]) -> usize {
    delays[LINES - 1] + STEP + FADE as usize
}

fn lasting(decay: f32, rate: f32) -> f32 {
    decay.clamp(0.05, 60.) * rate
}

fn mix(lines: &mut [Row; LINES]) {
    let mut half = LINES / 2;
    while half > 0 {
        for pair in lines.chunks_exact_mut(2 * half) {
            let (a, b) = pair.split_at_mut(half);
            for (a, b) in a.iter_mut().zip(b) {
                for (a, b) in a.iter_mut().zip(b) {
                    (*a, *b) = (*a + *b, *a - *b);
                }
            }
        }
        half /= 2;
    }
}

impl Room {
    pub fn new(rate: f32, size: f32, decay: f32) -> Self {
        let delays = reach(size, rate);
        let lap = lap(&delays);
        let lines = warm::line(LINES * self::lap(&reach(LARGEST, rate)));
        Self {
            rate,
            _grip: Grip::new(&lines[..LINES * lap]),
            lines,
            lap,
            at: 0,
            size: Ramp::at(size),
            decay: Ramp::at(decay),
            delays,
            next: delays,
            goals: delays,
            moved: Ramp::at(1.),
            walls: Walls::new(|i| delays[i] as f32, lasting(decay, rate)),
            held: [0.; LINES],
        }
    }

    pub fn turn(&mut self, which: u8, value: f32, length: u32) {
        match which {
            0 => self.size.go(value, length),
            _ => self.decay.go(value, length),
        }
    }

    pub fn render(&mut self, out: &mut [Sample]) {
        for out in out.chunks_mut(STEP) {
            let count = out.len();
            if self.size.skip(count as u32) {
                self.goals = reach(self.size.value(), self.rate);
            }
            if self.delays == self.next && self.next != self.goals {
                self.next = self.goals;
                self.grow(lap(&self.next));
                self.moved = Ramp::at(0.);
                self.moved.go(1., (MOVE * self.rate) as u32);
            }
            let (old, before) = (self.walls, self.moved.value());
            let moving = self.moved.skip(count as u32);
            let now = self.moved.value();
            if self.decay.skip(count as u32) || moving {
                let between = |i: usize| {
                    let (from, to) = (self.delays[i] as f32, self.next[i] as f32);
                    from + (to - from) * now
                };
                self.walls = Walls::new(between, lasting(self.decay.value(), self.rate));
            }
            let step = |from: f32, to: f32| (to - from) / count as f32;
            let mut heard = [[0.; STEP]; LINES];
            for (i, row) in heard.iter_mut().enumerate() {
                self.read(i, self.delays[i], &mut row[..count]);
                if moving {
                    let mut far = [0.; STEP];
                    self.read(i, self.next[i], &mut far[..count]);
                    let (mut part, more) = (before, step(before, now));
                    for (value, far) in row.iter_mut().zip(far) {
                        part += more;
                        *value += (far - *value) * part * part * (3. - 2. * part);
                    }
                }
                let (mut gain, mut pole) = (old.gains[i], old.poles[i]);
                let harder = step(gain, self.walls.gains[i]);
                let duller = step(pole, self.walls.poles[i]);
                for value in &mut row[..count] {
                    (gain, pole) = (gain + harder, pole + duller);
                    self.held[i] = settle(gain * *value + pole * self.held[i]);
                    *value = self.held[i];
                }
            }
            if now == 1. {
                self.delays = self.next;
            }
            let mut wet = [[0.; STEP]; 2];
            for (i, row) in heard.iter().enumerate() {
                for (side, bit) in [2, 4].into_iter().enumerate() {
                    let sign = if i & bit == 0 { 1. } else { -1. };
                    for (wet, value) in wet[side].iter_mut().zip(row) {
                        *wet += sign * value;
                    }
                }
            }
            mix(&mut heard);
            for (i, row) in heard.iter_mut().enumerate() {
                let sign = if i & 8 == 0 { 1. } else { -1. };
                let mut level = sign * old.level;
                let louder = sign * step(old.level, self.walls.level);
                for (value, dry) in row.iter_mut().zip(out.iter()) {
                    level += louder;
                    *value = 0.25 * *value + level * dry[i & 1];
                }
                self.write(i, &row[..count]);
            }
            self.at = (self.at + count) % self.lap;
            for (k, sample) in out.iter_mut().enumerate() {
                *sample = [sample[0] + wet[0][k], sample[1] + wet[1][k]];
            }
        }
    }

    fn grow(&mut self, wanted: usize) {
        let old = self.lap;
        if wanted <= old {
            return;
        }
        let lap = wanted.max(old + old / 2).min(self.lines.len() / LINES);
        for i in (0..LINES).rev() {
            self.lines.copy_within(i * old..(i + 1) * old, i * lap);
            let line = &mut self.lines[i * lap..][..lap];
            line[..old].rotate_left(self.at);
            line[old..].fill(0.);
            for (k, value) in (0..FADE).zip(line) {
                *value *= k as f32 / FADE as f32;
            }
        }
        (self.lap, self.at) = (lap, old);
    }

    fn read(&self, i: usize, delay: usize, row: &mut [f32]) {
        let line = &self.lines[i * self.lap..][..self.lap];
        let from = if self.at < delay {
            self.at + self.lap - delay
        } else {
            self.at - delay
        };
        let first = row.len().min(self.lap - from);
        let (row, rest) = row.split_at_mut(first);
        row.copy_from_slice(&line[from..][..first]);
        rest.copy_from_slice(&line[..rest.len()]);
    }

    fn write(&mut self, i: usize, row: &[f32]) {
        let line = &mut self.lines[i * self.lap..][..self.lap];
        let first = row.len().min(self.lap - self.at);
        line[self.at..][..first].copy_from_slice(&row[..first]);
        line[..row.len() - first].copy_from_slice(&row[first..]);
    }
}
