use super::{
    Sample,
    devices::{ends, input, plans},
    fit::Fit,
    kernel::{Kernel, REACH, WIDEST},
    mixer::{BLOCK, FADE, Ramp},
    output::{QUICK, enter},
    warm,
};
use cpal::{
    Device, ErrorKind, FromSample, Sample as _, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, StreamTrait},
};
use rtrb::{Consumer, Producer};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};

const HELD: usize = 1 << 15;
const FASTEST: usize = 5;
const KEPT: usize = 2 * WIDEST;
const ROOM: usize = KEPT + FASTEST * BLOCK;
const MARGIN: usize = 2 * BLOCK;
const WATCH: f32 = 0.5;
const SETTLE: f64 = 2.;
const BEND: f64 = 0.004;
const STALE: f64 = 0.1;
const SINK: f32 = 0.97;
const AGAIN: Duration = Duration::from_secs(2);
const LOOK: Duration = Duration::from_millis(50);

pub struct Source {
    tx: Mutex<Producer<Sample>>,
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
    ring: Consumer<Sample>,
    held: Box<[Sample; ROOM]>,
    part: f64,
    drift: f64,
    bend: f64,
    margin: usize,
    least: usize,
    watched: usize,
    level: Ramp,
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
    let (tx, ring) = warm::ring(HELD);
    let source = Arc::new(Source {
        tx: Mutex::new(tx),
        rate: AtomicU32::new(0),
        burst: AtomicU32::new(0),
        turns: AtomicU32::new(0),
        wider: AtomicU32::new(0),
        fault: AtomicBool::new(false),
        lost: AtomicBool::new(false),
    });
    let ear = Ear {
        source: source.clone(),
        ring,
        held: Box::new([[0.; 2]; ROOM]),
        part: 0.,
        drift: 0.,
        bend: 0.,
        margin: MARGIN,
        least: usize::MAX,
        watched: 0,
        level: Ramp::at(0.),
        tail: [0.; 2],
        last: [0.; 2],
        awake: false,
    };
    (source, ear)
}

impl Source {
    pub fn hear(&self, rate: u32, sound: impl ExactSizeIterator<Item = Sample>) {
        self.rate.store(rate, Relaxed);
        self.burst.fetch_max(sound.len() as u32, Relaxed);
        self.turns.fetch_add(1, Relaxed);
        if let Ok(mut tx) = self.tx.try_lock() {
            for sample in sound {
                let sample = sample.map(|s| if s.is_finite() { s } else { 0. });
                if tx.push(sample).is_err() {
                    break;
                }
            }
        }
    }
}

fn attend(name: &str, source: &Arc<Source>, end: &Receiver<()>) {
    let mut block = QUICK;
    loop {
        let named = (!name.is_empty()).then(|| input(name)).flatten();
        let missing = !name.is_empty() && named.is_none();
        source.lost.store(false, Relaxed);
        source.wider.store(0, Relaxed);
        let _stream = named
            .or_else(|| input(""))
            .and_then(|device| record(&device, block, source));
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
            if checked.elapsed() < AGAIN {
                continue;
            }
            checked = Instant::now();
            let deaf = std::mem::replace(&mut turns, source.turns.load(Relaxed)) == turns;
            if deaf
                || source.lost.load(Relaxed)
                || missing && super::devices(true).iter().any(|known| known == name)
            {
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
    let mut grip = None;
    let hear = move |data: &[T], _: &cpal::InputCallbackInfo| {
        grip.get_or_insert_with(enter);
        let start = Instant::now();
        let frames = data.chunks_exact(channels).map(|frame| {
            let left = f32::from_sample(frame[0]);
            [
                left,
                frame.get(1).map_or(left, |right| f32::from_sample(*right)),
            ]
        });
        sound.hear(rate, frames);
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
    fn skip_to(&mut self, left: usize) {
        let spare = self.ring.slots().saturating_sub(left + KEPT);
        if let Ok(old) = self.ring.read_chunk(spare) {
            old.commit_all();
        }
        self.take(0, KEPT);
        self.tail = self.last;
        self.level = Ramp::at(0.);
        self.level.go(1., FADE);
    }

    fn take(&mut self, place: usize, count: usize) {
        if let Ok(news) = self.ring.read_chunk(count) {
            for (place, sample) in self.held[place..].iter_mut().zip(news) {
                *place = sample;
            }
        }
    }

    fn steer(&mut self, frames: usize, rate: f32, coming: f64) {
        self.least = self.least.min(self.ring.slots());
        self.watched += frames;
        if self.watched < (WATCH * rate) as usize {
            return;
        }
        let spare = self.least as f64 - self.margin as f64;
        if spare > STALE * coming {
            let burst = self.source.burst.load(Relaxed) as usize;
            self.skip_to(burst + self.margin);
        } else {
            let off = spare / coming / SETTLE;
            self.drift = (self.drift + off * f64::from(WATCH) / (4. * SETTLE)).clamp(-BEND, BEND);
            self.bend = (self.drift + off).clamp(-BEND, BEND);
        }
        (self.least, self.watched) = (usize::MAX, 0);
    }

    pub fn render(&mut self, kernel: &Kernel, rate: f32, out: &mut [Sample]) {
        let coming = f64::from(self.source.rate.load(Relaxed));
        let start = 2 * self.source.burst.load(Relaxed) as usize + self.margin;
        if !self.awake && coming > 0. && self.ring.slots() >= start + KEPT {
            self.awake = true;
            (self.least, self.watched) = (usize::MAX, 0);
            self.skip_to(start);
        }
        let done = if self.awake {
            self.read(kernel, coming / f64::from(rate), out)
        } else {
            0
        };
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
        let given = (end as usize).min(self.ring.slots());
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
            let read = if reach == REACH {
                kernel.read(around, part)
            } else {
                kernel.read_fast(around, part)
            };
            let level = self.level.next();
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
