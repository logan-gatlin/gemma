use super::{
    Capture, Sample,
    devices::{ends, input, plans},
    fit::Fit,
    kernel::{Kernel, REACH, WIDEST},
    output::{QUICK, RATE},
    tempo::Tempo,
};
use cpal::{
    Device, ErrorKind, FromSample, Sample as _, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, StreamTrait},
};
use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{
            AtomicBool, AtomicU32, AtomicU64,
            Ordering::{Acquire, Relaxed, Release},
        },
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};

const BLOCK: usize = 128;
const FADE: u32 = 240;
const HELD: usize = 1 << 19;
const FASTEST: usize = 5;
const KEPT: usize = 2 * WIDEST;
const ROOM: usize = KEPT + FASTEST * BLOCK;
const MARGIN: usize = 2 * BLOCK;
const WATCH: f32 = 0.5;
const SETTLE: f64 = 2.;
const BEND: f64 = 0.004;
const SINK: f32 = 0.97;
const AGAIN: Duration = Duration::from_secs(2);
const LOOK: Duration = Duration::from_millis(50);

pub struct Source {
    frames: Box<[AtomicU64]>,
    end: AtomicU64,
    floor: AtomicU64,
    first: AtomicU64,
    active: AtomicU32,
    status: AtomicU32,
    epoch: AtomicU32,
    rate: AtomicU32,
    burst: AtomicU32,
    turns: AtomicU32,
    wider: AtomicU32,
    fault: AtomicBool,
    lost: AtomicBool,
}

pub struct Mic {
    _open: Sender<()>,
}

pub struct Ear {
    source: Arc<Source>,
    read: u64,
    epoch: u32,
    held: Box<[Sample; ROOM]>,
    part: f64,
    drift: f64,
    bend: f64,
    margin: usize,
    least: usize,
    watched: usize,
    level: u32,
    most: usize,
    target: Option<(f64, f64)>,
    tail: Sample,
    last: Sample,
    awake: bool,
}

pub fn open(device: &str) -> (Mic, Ear) {
    let (source, ear) = pair();
    let (tx, rx) = mpsc::channel();
    let device = device.to_owned();
    let _ = thread::Builder::new()
        .name("gemma-mic".into())
        .spawn(move || attend(&device, &source, &rx));
    (Mic { _open: tx }, ear)
}

pub fn pair() -> (Arc<Source>, Ear) {
    let source = Arc::new(Source {
        frames: (0..HELD).map(|_| AtomicU64::new(0)).collect(),
        end: AtomicU64::new(0),
        floor: AtomicU64::new(0),
        first: AtomicU64::new(0),
        active: AtomicU32::new(0),
        status: AtomicU32::new(0),
        epoch: AtomicU32::new(0),
        rate: AtomicU32::new(0),
        burst: AtomicU32::new(0),
        turns: AtomicU32::new(0),
        wider: AtomicU32::new(0),
        fault: AtomicBool::new(false),
        lost: AtomicBool::new(false),
    });
    let ear = Ear {
        source: source.clone(),
        read: 0,
        epoch: 0,
        held: Box::new([[0.; 2]; ROOM]),
        part: 0.,
        drift: 0.,
        bend: 0.,
        margin: MARGIN,
        least: usize::MAX,
        watched: 0,
        level: 0,
        most: 0,
        target: None,
        tail: [0.; 2],
        last: [0.; 2],
        awake: false,
    };
    (source, ear)
}

pub struct Feed {
    source: Arc<Source>,
}

impl Source {
    pub fn feed(self: &Arc<Self>) -> Feed {
        Feed {
            source: self.clone(),
        }
    }
}

impl Feed {
    pub fn hear(&mut self, rate: u32, sound: impl ExactSizeIterator<Item = Sample>) {
        let source = &self.source;
        let epoch = source.epoch.load(Acquire);
        let begin = source.end.load(Relaxed);
        let end = begin + sound.len() as u64;
        if source.active.load(Relaxed) != epoch {
            source.first.store(begin, Release);
            source.active.store(epoch, Release);
        }
        source.rate.store(rate, Relaxed);
        source.burst.fetch_max(sound.len() as u32, Relaxed);
        source.floor.store(end.saturating_sub(HELD as u64), Release);
        for (frame, sample) in (begin..end).zip(sound) {
            let [l, r] = sample.map(|s| if s.is_finite() { s.to_bits() } else { 0 });
            source.frames[frame as usize % HELD]
                .store(u64::from(l) | (u64::from(r) << 32), Release);
        }
        source.end.store(end, Release);
        source.turns.fetch_add(1, Relaxed);
    }
}

fn attend(name: &str, source: &Arc<Source>, end: &Receiver<()>) {
    let mut block = QUICK;
    loop {
        source.lost.store(false, Relaxed);
        source.wider.store(0, Relaxed);
        source.burst.store(0, Relaxed);
        source.epoch.fetch_add(1, Relaxed);
        let actual = input(name);
        let id = actual.as_ref().and_then(|device| device.id().ok());
        let stream = actual.and_then(|device| record(&device, block, source));
        source
            .status
            .store(if stream.is_some() { 1 } else { 2 }, Relaxed);
        let mut turns = source.turns.load(Relaxed);
        let mut checked = Instant::now();
        loop {
            match end.recv_timeout(LOOK) {
                Err(RecvTimeoutError::Timeout) => {}
                _ => return,
            }
            let wider = source.wider.load(Relaxed);
            if wider > block {
                block = wider;
                break;
            }
            if source.lost.load(Relaxed) {
                source.status.store(2, Relaxed);
                if end.recv_timeout(Duration::from_millis(400)) != Err(RecvTimeoutError::Timeout) {
                    return;
                }
                break;
            }
            if checked.elapsed() < AGAIN {
                continue;
            }
            checked = Instant::now();
            let deaf = std::mem::replace(&mut turns, source.turns.load(Relaxed)) == turns;
            if deaf || id.is_some() && input(name).and_then(|device| device.id().ok()) != id {
                source.status.store(2, Relaxed);
                break;
            }
        }
    }
}

fn record(device: &Device, block: u32, source: &Arc<Source>) -> Option<Stream> {
    plans(device.default_input_config(), block)
        .into_iter()
        .find_map(|(format, config)| {
            let stream = match format {
                SampleFormat::I16 => build::<i16>(device, config, source),
                SampleFormat::I32 => build::<i32>(device, config, source),
                SampleFormat::U16 => build::<u16>(device, config, source),
                _ => build::<f32>(device, config, source),
            };
            stream.ok()
        })
}

fn build<T: SizedSample>(
    device: &Device,
    config: StreamConfig,
    source: &Arc<Source>,
) -> Result<Stream, cpal::Error>
where
    f32: FromSample<T>,
{
    let (channels, rate) = (usize::from(config.channels), config.sample_rate);
    let (sound, faults) = (source.clone(), source.clone());
    let mut fit = Fit::default();
    let mut feed = source.feed();
    let hear = move |data: &[T], _: &cpal::InputCallbackInfo| {
        let start = Instant::now();
        let frames = data.chunks_exact(channels).map(|frame| {
            let left = f32::from_sample(frame[0]);
            [
                left,
                frame.get(1).map_or(left, |right| f32::from_sample(*right)),
            ]
        });
        feed.hear(rate, frames);
        let lost = sound.fault.swap(false, Relaxed);
        let wider = fit.wider(start, data.len() / channels, rate, lost);
        sound.wider.store(wider, Relaxed);
    };
    let fail = move |error: cpal::Error| {
        if error.kind() == ErrorKind::Xrun {
            faults.fault.store(true, Relaxed);
        }
        if ends(&error) {
            faults.lost.store(true, Relaxed);
        }
    };
    let stream = device.build_input_stream(config, hear, fail, None)?;
    stream.play()?;
    Ok(stream)
}

impl Ear {
    fn slots(&self) -> usize {
        self.source.end.load(Acquire).saturating_sub(self.read) as usize
    }

    fn sync(&mut self) -> u64 {
        let epoch = self.source.active.load(Acquire);
        let floor = self.source.floor.load(Acquire);
        let changed = epoch != self.epoch;
        if changed {
            self.epoch = epoch;
            self.read = self.source.first.load(Acquire);
        }
        let lost = floor.saturating_sub(self.read);
        if changed || lost > 0 {
            self.read += lost;
            self.awake = false;
            self.tail = [0.; 2];
            self.last = [0.; 2];
            self.part = 0.;
            self.drift = 0.;
            self.bend = 0.;
            self.margin = MARGIN;
            self.watched = 0;
            self.least = usize::MAX;
            self.most = 0;
        }
        lost
    }

    fn skip_to(&mut self, left: usize) {
        self.read += self.slots().saturating_sub(left + KEPT) as u64;
        self.begin();
    }

    fn begin(&mut self) {
        self.take(0, KEPT);
        self.tail = self.last;
        self.level = 0;
        self.target = None;
    }

    fn take(&mut self, place: usize, count: usize) {
        for sample in &mut self.held[place..place + count] {
            let pair = self.source.frames[self.read as usize % HELD].load(Acquire);
            *sample = [
                f32::from_bits(pair as u32),
                f32::from_bits((pair >> 32) as u32),
            ];
            self.read += 1;
        }
    }

    fn steer(&mut self, frames: usize, rate: f32, coming: f64) {
        let left = self.slots();
        self.least = self.least.min(left);
        self.most = self.most.max(left);
        self.watched += frames;
        if self.watched < (WATCH * rate) as usize {
            return;
        }
        let low = self.most as f64;
        let high = self.least as f64 + f64::from(self.source.burst.load(Relaxed)) + 2.;
        let (a, b) = *self.target.get_or_insert((low, high.max(low)));
        let spare = (low - b).max(0.) + (high - a).min(0.);
        let off = spare / coming / SETTLE;
        self.drift = (self.drift + off * f64::from(WATCH) / (4. * SETTLE)).clamp(-BEND, BEND);
        self.bend = (self.drift + off).clamp(-BEND, BEND);
        (self.least, self.most, self.watched) = (usize::MAX, 0, 0);
    }

    fn render_ready(&mut self, kernel: &Kernel, rate: f32, out: &mut [Sample]) {
        let coming = f64::from(self.source.rate.load(Relaxed));
        let start = 2 * self.source.burst.load(Relaxed) as usize + self.margin;
        if !self.awake && coming > 0. && self.slots() >= start + KEPT {
            self.awake = true;
            (self.least, self.watched) = (usize::MAX, 0);
            self.skip_to(start);
        }
        let mut done = 0;
        if self.awake {
            for part in out.chunks_mut(BLOCK) {
                let n = self.read(kernel, coming / f64::from(rate), part);
                done += n;
                if n < part.len() {
                    break;
                }
            }
        }
        if done == out.len() {
            self.steer(out.len(), rate, coming);
        } else if std::mem::take(&mut self.awake) {
            self.tail = self.last;
            self.part = 0.;
            self.margin = (2 * self.margin).min(start);
        }
        for sample in &mut out[done..] {
            self.tail = self.tail.map(|s| s * SINK);
            *sample = self.tail;
        }
        self.last = out.last().copied().unwrap_or_default();
    }

    fn read(&mut self, kernel: &Kernel, ratio: f64, out: &mut [Sample]) -> usize {
        let step = (ratio * (1. + self.bend)).min(FASTEST as f64 - 0.5);
        let reach = Kernel::reach(step);
        let end = self.part + step * out.len() as f64;
        let given = (end as usize).min(self.slots());
        self.take(KEPT, given);
        let mut done = 0;
        for (i, sample) in out.iter_mut().enumerate() {
            let place = self.part + step * (i + 1) as f64;
            let whole = place as usize;
            if whole > given {
                break;
            }
            let end = KEPT - WIDEST + whole + reach;
            let around = &self.held[end - 2 * reach..end];
            let part = place - whole as f64;
            let read = if step == 1. && part == 0. {
                around[reach - 1]
            } else if reach == REACH {
                kernel.read(around, part)
            } else {
                kernel.read_fast(around, part)
            };
            self.level = (self.level + 1).min(FADE);
            let level = self.level as f32 / FADE as f32;
            self.tail = self.tail.map(|s| s * SINK);
            *sample = std::array::from_fn(|c| read[c] * level + self.tail[c]);
            self.last = *sample;
            done += 1;
        }
        self.part = end - given as f64;
        self.held.copy_within(given..given + KEPT, 0);
        done
    }
}

pub struct Input {
    _mic: Mic,
    ear: Ear,
    tempo: Tempo,
    speed: f64,
    #[cfg(test)]
    status: u32,
    epoch: u32,
    lost: u64,
    fraction: f64,
    anchor: Option<Instant>,
    count: usize,
}

impl Input {
    pub fn open(name: &str) -> Self {
        let (mic, ear) = open(name);
        Self::new(mic, ear)
    }

    fn new(mic: Mic, ear: Ear) -> Self {
        Self {
            _mic: mic,
            ear,
            tempo: Tempo::default(),
            speed: 1.,
            #[cfg(test)]
            status: 0,
            epoch: 0,
            lost: 0,
            fraction: 0.,
            anchor: None,
            count: 0,
        }
    }

    #[cfg(test)]
    pub fn changed(&mut self) -> Option<bool> {
        let status = self.ear.source.status.load(Relaxed);
        (status != 0 && status != std::mem::replace(&mut self.status, status))
            .then_some(status == 1)
    }

    pub fn drain(&mut self, now: Instant, speed: f64) -> Option<Vec<Sample>> {
        let ear = &mut self.ear;
        if ear.source.status.load(Acquire) != 1 {
            return None;
        }
        let part = ear.part;
        let lost = ear.sync();
        if ear.epoch != ear.source.epoch.load(Acquire) {
            return None;
        }
        let rate = f64::from(ear.source.rate.load(Acquire));
        let new_source = self.epoch != ear.epoch;
        if new_source || lost != 0 {
            let history = if self.anchor.take().is_some() && !new_source {
                KEPT as f64 - part
            } else {
                0.
            };
            self.count = 0;
            if new_source {
                self.lost = 0;
                self.fraction = 0.;
            } else {
                self.lost += self.tempo.pending(1. / self.speed) as u64;
            }
            self.tempo = Tempo::default();
            self.epoch = ear.epoch;
            if lost > 0 {
                let gap = (lost as f64 + history) * speed * f64::from(RATE) / rate + self.fraction;
                self.fraction = gap - gap.round();
                self.lost += gap.round() as u64;
                gemma_shared::profiler::count("sound: overflow frames", lost);
            }
        }
        if !ear.awake {
            let burst = ear.source.burst.load(Relaxed) as usize;
            let ready = ear.slots();
            let resume = self.anchor.is_some();
            let reserve = 2 * burst + ear.margin + if resume { 0 } else { KEPT };
            if ready < reserve || rate == 0. {
                return None;
            }
            let initial = Duration::from_secs_f64((ready - reserve) as f64 / rate);
            self.anchor = now.checked_sub(initial);
            self.count = 0;
            ear.awake = true;
            if resume {
                ear.level = 0;
                ear.target = None;
            } else {
                ear.begin();
            }
        }
        let elapsed = now.duration_since(self.anchor?).as_secs_f64();
        let given = (elapsed * f64::from(RATE)).round() as usize;
        let frames = given.saturating_sub(self.count);
        self.count = given;
        let first = ear.read;
        let frames = frames.min((HELD as f64 * f64::from(RATE) / rate).ceil() as usize);
        let mut samples = vec![[0.; 2]; frames];
        let kernel = Kernel::shared();
        if frames != 0 {
            ear.render_ready(kernel, RATE as f32, &mut samples);
        }
        if ear.source.active.load(Acquire) != self.epoch || ear.source.floor.load(Acquire) > first {
            ear.read = first;
            ear.part = part;
            return None;
        }
        let mut out = Vec::new();
        if self.speed != speed {
            std::mem::take(&mut self.tempo).process(&[], 1. / self.speed, true, &mut out);
            self.speed = speed;
        }
        if speed == 1. && out.is_empty() {
            return Some(samples);
        }
        self.tempo.process(&samples, 1. / speed, false, &mut out);
        Some(out)
    }
}

#[derive(Default)]
struct Buffer {
    frames: VecDeque<Sample>,
    epoch: u32,
    generation: u64,
    lost: u64,
    ready: bool,
}

impl Buffer {
    fn push(&mut self, epoch: u32, samples: Vec<Sample>, lost: u64) {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        const LIMIT: usize = 1 << 20;
        if self.epoch != epoch {
            self.frames.clear();
            self.lost = 0;
            self.epoch = epoch;
            self.generation = NEXT.fetch_add(1, Relaxed);
        }
        if lost > 0 {
            self.lost += lost + self.frames.len() as u64;
            self.frames.clear();
        }
        let excess = (self.frames.len() + samples.len()).saturating_sub(LIMIT);
        if excess > 0 {
            self.lost += excess as u64;
            gemma_shared::profiler::count("sound: overflow frames", excess as u64);
            self.frames.drain(..excess.min(self.frames.len()));
        }
        let from = samples.len().saturating_sub(LIMIT);
        self.frames.extend(&samples[from..]);
        self.ready = true;
    }
}

pub struct Subscription {
    _end: Sender<()>,
    speed: Arc<AtomicU64>,
    source: Arc<Source>,
    buffer: Arc<Mutex<Buffer>>,
    status: u32,
}

impl Subscription {
    pub fn open(name: &str, pace: f64) -> Self {
        let mut input = Input::open(name);
        let speed = Arc::new(AtomicU64::new(pace.to_bits()));
        let buffer = Arc::<Mutex<Buffer>>::default();
        let source = input.ear.source.clone();
        let (tx, rx) = mpsc::channel();
        let state = Self {
            _end: tx,
            speed: speed.clone(),
            source,
            buffer: buffer.clone(),
            status: 0,
        };
        let _ = thread::Builder::new()
            .name("gemma-capture".into())
            .spawn(move || {
                while rx.recv_timeout(Duration::from_millis(5)) == Err(RecvTimeoutError::Timeout) {
                    let pace = f64::from_bits(speed.load(Relaxed));
                    if let Some(samples) = input.drain(Instant::now(), pace) {
                        buffer.lock().unwrap_or_else(PoisonError::into_inner).push(
                            input.epoch,
                            samples,
                            std::mem::take(&mut input.lost),
                        );
                    }
                }
            });
        state
    }

    pub fn speed(&self, speed: f64) {
        self.speed.store(speed.to_bits(), Relaxed);
    }

    pub fn changed(&mut self) -> Option<bool> {
        let status = self.source.status.load(Acquire);
        (status != 0 && status != std::mem::replace(&mut self.status, status))
            .then_some(status == 1)
    }

    pub fn drain(&self, name: &str) -> Option<Capture> {
        let mut state = self.buffer.lock().unwrap_or_else(PoisonError::into_inner);
        if !state.ready
            || self.source.status.load(Acquire) != 1
            || self.source.epoch.load(Acquire) != state.epoch
        {
            return None;
        }
        let samples = std::mem::take(&mut state.frames);
        let generation = state.generation;
        let lost = std::mem::take(&mut state.lost);
        drop(state);
        Some(Capture {
            device: name.to_owned(),
            generation,
            lost,
            samples: samples.into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_keeps_the_newest_contiguous_frames_in_this_generation() {
        let (source, ear) = pair();
        let mut feed = source.feed();
        let mut input = Input::new(
            Mic {
                _open: mpsc::channel().0,
            },
            ear,
        );
        let now = Instant::now();
        source.status.store(1, Relaxed);
        source.epoch.store(1, Relaxed);
        for _ in 0..=HELD / 256 {
            feed.hear(RATE, [[-0.5; 2]; 256].into_iter());
        }
        let mut buffer = Buffer::default();
        let samples = input.drain(now, 1.).unwrap();
        assert_eq!(samples.len(), HELD - 512 - MARGIN - KEPT);
        buffer.push(input.epoch, samples, input.lost);
        assert_eq!(buffer.lost, 256);
        let generation = buffer.generation;
        source.epoch.store(2, Relaxed);
        for _ in 0..16 {
            feed.hear(RATE, [[0.5; 2]; 256].into_iter());
        }
        let samples = input.drain(now, 1.).unwrap();
        buffer.push(input.epoch, samples, input.lost);
        assert_ne!(buffer.generation, generation);
        assert_eq!(buffer.lost, 0);
        assert_eq!(buffer.frames.len(), 4096 - 512 - MARGIN - KEPT);
        assert!(buffer.frames.iter().all(|s| s[0] >= 0.));
        let n = buffer.frames.len();
        buffer.push(input.epoch, vec![[1.; 2]; 1 << 20], 0);
        assert_eq!(buffer.lost, n as u64);
        assert!(buffer.frames.iter().all(|s| *s == [1.; 2]));
    }

    #[test]
    fn a_long_tick_drains_the_backlog_before_measuring_drift() {
        let (source, ear) = pair();
        let mut feed = source.feed();
        let mut input = Input::new(
            Mic {
                _open: mpsc::channel().0,
            },
            ear,
        );
        let now = Instant::now();
        source.status.store(1, Relaxed);
        for turn in 0..3 {
            for _ in 0..1500 {
                feed.hear(96000, [[0.25; 2]; 256].into_iter());
            }
            let out = input
                .drain(now + Duration::from_secs(turn * 4), 1.)
                .unwrap();
            assert_eq!(
                out.len(),
                if turn == 0 {
                    192000 - (512 + MARGIN + KEPT) / 2
                } else {
                    192000
                }
            );
            assert!(out[240..].iter().all(|s| (s[0] - 0.25).abs() < 0.00001));
        }
    }

    #[test]
    fn the_capture_clock_keeps_the_note_and_forgets_a_lost_source() {
        let (source, ear) = pair();
        let mut feed = source.feed();
        let mut input = Input::new(
            Mic {
                _open: mpsc::channel().0,
            },
            ear,
        );
        let now = Instant::now();
        assert_eq!(input.changed(), None);
        source.epoch.store(1, Relaxed);
        source.status.store(1, Relaxed);
        assert_eq!(input.changed(), Some(true));
        assert_eq!(input.changed(), None);
        let mut out = vec![];
        for i in 0..500 {
            feed.hear(
                RATE,
                (i * 400..i * 400 + 400).map(|n| [n as f32, -(n as f32)]),
            );
            if let Some(samples) = input.drain(now + Duration::from_secs_f64(i as f64 / 120.), 1.) {
                out.extend(samples);
            }
        }
        assert!(out.len() > 190_000);
        assert!(
            out[400..]
                .windows(2)
                .all(|w| w[1][0] - w[0][0] == 1. && w[0][0] == -w[0][1])
        );
        source.status.store(2, Relaxed);
        assert_eq!(input.changed(), Some(false));
        source.epoch.store(2, Relaxed);
        source.status.store(1, Relaxed);
        assert_eq!(input.changed(), Some(true));
        assert!(input.drain(now + Duration::from_secs(5), 1.).is_none());
    }
}
