use super::{
    Sample,
    kernel::{Kernel, REACH, WIDEST},
};

const BIN: usize = 96;
const LOOK: usize = BIN * 28;

struct Attack {
    at: usize,
    samples: Vec<Sample>,
}

fn hop(speed: f64) -> usize {
    if speed > 1. { 1152 } else { 576 }
}

#[derive(Default)]
pub struct Tempo {
    samples: Vec<Sample>,
    prepared: usize,
    levels: [f32; 2],
    attacks: Vec<Attack>,
    base: usize,
    given: usize,
    made: usize,
    tail: Vec<Sample>,
}

fn search(speed: f64) -> usize {
    if speed > 1. { 512 } else { 576 }
}

fn span(speed: f64) -> usize {
    ((speed.ceil() as usize + 1) * hop(speed) + search(speed))
        .max(((speed - 1.) * LOOK as f64).ceil() as usize)
}

pub fn delay(speed: f64) -> f64 {
    if speed == 1. {
        0.
    } else {
        (span(speed) + LOOK + BIN) as f64 / speed
    }
}

fn energy([l, r]: Sample) -> f32 {
    l * l + r * r
}

fn best(tail: &[Sample], input: &[Sample], target: usize, radius: usize) -> usize {
    let low = target.saturating_sub(radius);
    let high = target + radius;
    let power = tail.iter().copied().map(energy).sum::<f32>();
    if power < 1e-14 {
        return target;
    }
    let score = |at: usize, stride: usize| {
        let mut dot = 0.;
        let mut norm = 0.;
        for i in (0..tail.len()).step_by(stride) {
            let a = tail[i];
            let b = input[at + i];
            dot += a[0] * b[0] + a[1] * b[1];
            norm += energy(b);
        }
        let distance = at.abs_diff(target) as f32 / radius as f32;
        dot / (1e-30 + norm * power / stride as f32).sqrt() - 0.008 * distance * distance
    };
    let mut center = target;
    for (range, step) in [(radius, 16), (16, 4), (4, 1)] {
        let mut best = f32::NEG_INFINITY;
        for at in (low.max(center.saturating_sub(range))..=high.min(center + range)).step_by(step) {
            let value = score(at, step.max(3));
            if value > best {
                best = value;
                center = at;
            }
        }
    }
    center
}

fn peak(input: &[Sample]) -> f32 {
    input.iter().copied().map(energy).fold(0., f32::max)
}

fn attack(input: &[Sample], floor: f32, ending: bool) -> Option<(usize, usize)> {
    let mut top = peak(&input[..BIN.min(input.len())]);
    if top <= 2. * floor {
        return None;
    }
    let mut until = input.len();
    let mut closed = ending;
    for (i, chunk) in input.chunks(BIN).enumerate().skip(1) {
        let level = peak(chunk);
        if level <= (1.5 * floor).max(0.001 * top) {
            until = i * BIN;
            closed = true;
            break;
        }
        top = top.max(level);
    }
    if !closed || top <= 6. * floor || (until > 2 * BIN && top <= 64. * floor) {
        return None;
    }
    let above = |s: &Sample| energy(*s) > (1.5 * floor).max(top * 0.0001);
    let span = &input[..until];
    Some((
        span.iter().position(above)?,
        span.iter().rposition(above)? + 1,
    ))
}

impl Tempo {
    pub fn pending(&self, speed: f64) -> usize {
        ((self.given as f64 / speed).round() as usize).saturating_sub(self.made)
    }

    fn prepare(&mut self, speed: f64, end: bool) {
        while self.prepared < self.given && (end || self.prepared + LOOK <= self.given) {
            let first = self.prepared - self.base;
            let n = (self.given - self.prepared).min(LOOK);
            let floor = self.levels[0].max(self.levels[1]);
            let window = &self.samples[first..first + n];
            if let Some((lo, hi)) = attack(window, floor, end && n < LOOK)
                && !(self.prepared == 0 && lo < BIN && hi + BIN >= self.given)
            {
                let at = ((self.prepared + lo) as f64 / speed).round() as usize;
                let length = hi - lo;
                let width = (length as f64 / speed).round().max(1.) as usize;
                let from = first + lo;
                let a = if from == 0 {
                    [0.; 2]
                } else {
                    self.samples[from - 1]
                };
                let b = self.samples.get(from + length).copied().unwrap_or(a);
                let mut sound = Vec::with_capacity(length);
                for (i, frame) in self.samples[from..from + length].iter_mut().enumerate() {
                    let t = (i + 1) as f32 / (length + 1) as f32;
                    let value = *frame;
                    *frame = std::array::from_fn(|c| a[c] + (b[c] - a[c]) * t);
                    sound.push(std::array::from_fn(|c| value[c] - frame[c]));
                }
                let right = ((self.prepared + hi) as f64 / speed).round() as usize;
                let at = if length == 1 || self.prepared + lo == 0 {
                    at
                } else if speed > 1. || end && self.prepared + hi == self.given {
                    right.saturating_sub(length)
                } else {
                    at + (width - length) / 2
                };
                self.attacks.push(Attack { at, samples: sound });
                self.prepared += hi;
            } else {
                self.levels = [self.levels[1], peak(&window[..BIN.min(n)])];
                self.prepared += BIN.min(n);
            }
        }
    }

    pub fn process(&mut self, input: &[Sample], speed: f64, end: bool, out: &mut Vec<Sample>) {
        self.render(input, speed, end, false, out);
    }

    pub fn finish(&mut self, speed: f64, out: &mut Vec<Sample>) -> bool {
        self.render(&[], speed, true, true, out);
        self.pending(speed) == 0
    }

    fn render(
        &mut self,
        input: &[Sample],
        speed: f64,
        end: bool,
        single: bool,
        out: &mut Vec<Sample>,
    ) {
        if speed == 1. {
            out.extend_from_slice(input);
            return;
        }
        self.samples.extend_from_slice(input);
        self.given += input.len();
        self.prepare(speed, end);
        let limit = (self.given as f64 / speed).round() as usize;
        let mut until = if end { limit } else { usize::MAX };
        for hit in self
            .attacks
            .iter_mut()
            .rev()
            .take_while(|hit| hit.at >= self.made)
        {
            hit.at = hit
                .at
                .min(until.saturating_sub(hit.samples.len()))
                .max(self.made);
            until = hit.at;
        }
        let radius = search(speed);
        let hop = hop(speed);
        let layers = speed.ceil() as usize;
        let mut grain = vec![];
        while self.made < limit {
            let center = (self.made as f64 * speed).round() as usize - self.base;
            let need = center + span(speed);
            if need > self.prepared - self.base {
                if !end {
                    break;
                }
                let last = self.samples[self.given - self.base - 1];
                self.samples.resize(need, last);
            }
            let take = hop.min(limit - self.made);
            let start = out.len();
            let final_hop = self.made + take == limit && layers > 1;
            grain.clear();
            for layer in 0..layers {
                let offset = (layer as f64 * hop as f64 * speed / layers as f64).round() as usize;
                let target =
                    (center + offset).min((self.given - self.base).saturating_sub(2 * hop));
                let reference = if self.tail.is_empty() && layer != 0 {
                    &grain[..hop]
                } else {
                    &self.tail
                };
                let at = if final_hop {
                    let available = self.given - self.base;
                    available.saturating_sub(
                        take + ((layers - 1 - layer) as f64 * take as f64 * (speed - 1.)
                            / (layers - 1) as f64)
                            .round() as usize,
                    )
                } else if reference.is_empty() {
                    target
                } else {
                    best(reference, &self.samples, target, radius)
                };
                let at = if end
                    && layers > 1
                    && !final_hop
                    && layer + 1 == layers
                    && limit - self.made < hop + radius
                {
                    at.max(center + (speed as usize - 1) * hop)
                } else {
                    at
                };
                let window = &self.samples[at..at + 2 * hop];
                if layer == 0 {
                    grain.extend_from_slice(window);
                } else {
                    for (frame, sample) in grain.iter_mut().zip(window) {
                        for c in 0..2 {
                            frame[c] += (sample[c] - frame[c]) / (layer + 1) as f32;
                        }
                    }
                }
            }
            let head = &grain[..take];
            if self.tail.is_empty() {
                out.extend_from_slice(head);
            } else {
                for (i, (a, b)) in self.tail.iter().zip(head).enumerate() {
                    let t = (i + 1) as f32 / hop as f32;
                    let t = t * t * (3. - 2. * t);
                    out.push(std::array::from_fn(|c| a[c] + (b[c] - a[c]) * t));
                }
            }
            let edge = 256.min(self.given / 2).min(limit / 2);
            if self.made < edge || end && self.made + take > limit - edge {
                for (i, frame) in out[start..].iter_mut().enumerate() {
                    let at = self.made + i;
                    let (original, distance) = if at < edge {
                        (self.samples[at], at)
                    } else if at >= limit - edge {
                        (
                            self.samples[self.given - self.base - (limit - at)],
                            limit - at - 1,
                        )
                    } else {
                        continue;
                    };
                    let t = distance as f32 / edge as f32;
                    *frame = std::array::from_fn(|c| original[c] + (frame[c] - original[c]) * t);
                }
            }
            self.tail.clear();
            self.tail.extend_from_slice(&grain[hop..]);
            let finish = self.made + take;
            for event in &self.attacks {
                let from = event.at.max(self.made);
                let until = (event.at + event.samples.len()).min(finish);
                for i in from..until {
                    let frame = &mut out[start + i - self.made];
                    let hit = event.samples[i - event.at];
                    frame[0] += hit[0];
                    frame[1] += hit[1];
                }
            }
            self.attacks
                .retain(|hit| hit.at + hit.samples.len() > finish);
            self.made = finish;
            if single {
                break;
            }
        }
        let next = (self.made as f64 * speed).round() as usize;
        let used = next
            .saturating_sub(radius + self.base + 2 * hop)
            .min(self.samples.len());
        self.samples.drain(..used);
        self.base += used;
    }
}

#[derive(Default)]
pub struct Rate {
    history: Vec<Sample>,
    position: f64,
}

impl Rate {
    pub fn process(
        &mut self,
        input: &[Sample],
        step: f64,
        end: bool,
        mut send: impl FnMut(Sample),
    ) {
        if input.is_empty() && self.history.is_empty() {
            return;
        }
        if step == 1. && self.position == 0. {
            input.iter().copied().for_each(send);
            let keep = input.len().min(2 * WIDEST);
            let discard = (self.history.len() + keep).saturating_sub(2 * WIDEST);
            self.history.drain(..discard);
            self.history.extend_from_slice(&input[input.len() - keep..]);
            return;
        }
        let reach = Kernel::reach(step);
        let kernel = Kernel::shared();
        let output = (reach != REACH).then(|| kernel.output(reach));
        let mut place = self.position + self.history.len() as f64;
        if place < (reach - 1) as f64 {
            let first = self
                .history
                .first()
                .or(input.first())
                .copied()
                .unwrap_or_default();
            self.history.splice(..0, [first; WIDEST]);
            place += WIDEST as f64;
        }
        self.history.extend_from_slice(input);
        let limit = self.history.len();
        if end {
            self.history.resize(limit + reach, self.history[limit - 1]);
        }
        let start = place;
        let mut made = 0;
        while place < limit as f64 - 1e-8 && place as usize + reach < self.history.len() {
            let at = place as usize + 1;
            let taps = &self.history[at - reach..at + reach];
            let part = place.fract();
            send(match &output {
                Some(read) => read(taps, part),
                None => kernel.read(taps, part),
            });
            made += 1;
            place = start + made as f64 * step;
        }
        self.position = place - limit as f64;
        self.history.truncate(limit);
        self.history.drain(..limit.saturating_sub(2 * WIDEST));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    #[test]
    fn one_quiet_track_ends_with_one_short_note() {
        let mut input: Vec<_> = (0..14400)
            .map(|i| {
                let v = 0.01 * (TAU * 180. * i as f64 / 48000.).sin() as f32;
                [v, -v]
            })
            .collect();
        for (i, s) in input[13440..].iter_mut().enumerate() {
            let value = (TAU * 440. * i as f64 / 48000.).sin() as f32;
            s[0] += value;
            s[1] -= value;
        }
        for speed in [0.25, 0.5, 2., 4.] {
            let mut stream = Tempo::default();
            let mut output = vec![];
            for part in input.chunks(400) {
                stream.process(part, speed, false, &mut output);
            }
            stream.process(&[], speed, true, &mut output);
            let high: Vec<_> = output
                .iter()
                .enumerate()
                .filter(|(_, s)| s[0].abs() > 0.5)
                .map(|(i, _)| i)
                .collect();
            assert!(high.len() > 550);
            assert!(high.windows(2).all(|w| w[1] - w[0] < 64));
            assert!(high.last().unwrap() - high[0] <= 960);
        }
    }

    #[test]
    fn sparse_attacks_land_once_on_the_new_clock() {
        let mut input = vec![[0.; 2]; 48_000];
        for at in (2000..47_000).step_by(9011) {
            input[at] = [1., -1.];
        }
        for speed in [0.25, 0.5, 2., 4.] {
            let mut output = vec![];
            let mut stream = Tempo::default();
            for part in input.chunks(479) {
                stream.process(part, speed, false, &mut output);
            }
            stream.process(&[], speed, true, &mut output);
            let found: Vec<_> = output
                .iter()
                .enumerate()
                .filter(|(_, s)| **s != [0.; 2])
                .map(|(i, _)| i)
                .collect();
            let wanted: Vec<_> = (2000..47_000)
                .step_by(9011)
                .map(|i| (i as f64 / speed).round() as usize)
                .collect();
            assert_eq!(found, wanted);
        }
    }

    #[test]
    fn the_project_speed_changes_the_duration_but_not_the_note() {
        for hz in [55., 421., 3750.] {
            let input: Vec<_> = (0..48_000)
                .map(|i| {
                    let s = (TAU * hz * i as f64 / 48000.).sin() as f32;
                    [s, -s]
                })
                .collect();
            for speed in [0.25, 0.5, 1., 2., 4.] {
                let mut stream = Tempo::default();
                let mut output = vec![];
                for part in input.chunks(367) {
                    stream.process(part, speed, false, &mut output);
                }
                stream.process(&[], speed, true, &mut output);
                assert_eq!(output.len(), (48000. / speed) as usize);
                assert!(output.iter().all(|s| s[0] == -s[1]));
                let middle = &output[1200..output.len() - 1200];
                let crossings: Vec<_> = middle
                    .windows(2)
                    .enumerate()
                    .filter(|(_, w)| w[0][0] <= 0. && w[1][0] > 0.)
                    .map(|(at, _)| at)
                    .collect();
                let pitch = 48000. * (crossings.len() - 1) as f64
                    / (crossings.last().unwrap() - crossings[0]) as f64;
                assert!((pitch - hz).abs() < 0.5, "{hz} at {speed}: {pitch}");
            }
        }
    }
}
