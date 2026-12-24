use super::{
    Beat, Id, Sample,
    desk::{Book, Files},
    live::{Live, drain},
    mixer::Mixer,
};
use cpal::{
    BufferSize, Device, ErrorKind, FromSample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use rtrb::Consumer;
use std::{
    collections::HashMap,
    sync::{
        Arc, LazyLock, Mutex, PoisonError,
        atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, Ordering::Relaxed},
        mpsc::{self, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};

const RATE: u32 = 48_000;
const CALM: u32 = 1024;
const QUICK: u32 = 256;
const TEND: Duration = Duration::from_millis(40);
const RETRY: Duration = Duration::from_millis(400);
const SETTLED: u32 = 4;
const DEAF: Duration = Duration::from_secs(2);
const REST: Duration = Duration::from_secs(15);
const ENDING: Duration = Duration::from_millis(30);

type Error = cpal::Error;
type Taps = Arc<Mutex<Ears>>;

#[derive(Default)]
struct Ears {
    rate: u32,
    taps: HashMap<Id, Consumer<Sample>>,
}

enum Order {
    Enter(u64, Taps),
    Leave(u64),
    Play(u64, f64),
    Pause(u64),
    Beat(u64, Beat, Instant),
    Click(Arc<[Sample]>),
    End(Sender<()>),
}

static HOUSE: LazyLock<Sender<Order>> = LazyLock::new(|| {
    let (tx, rx) = mpsc::channel();
    let _ = thread::Builder::new()
        .name("gemma-sound".into())
        .spawn(move || House::default().run(&rx));
    tx
});

pub fn click(sound: Arc<[Sample]>) {
    let _ = HOUSE.send(Order::Click(sound));
}

pub fn end() {
    let (tx, rx) = mpsc::channel();
    if HOUSE.send(Order::End(tx)).is_ok() {
        let _ = rx.recv_timeout(2 * ENDING);
    }
}

pub struct Session {
    id: u64,
    entered: AtomicBool,
    taps: Taps,
}

impl Default for Session {
    fn default() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self {
            id: NEXT.fetch_add(1, Relaxed),
            entered: AtomicBool::new(false),
            taps: Taps::default(),
        }
    }
}

impl Session {
    pub fn play(&self, ticks_per_second: f64) {
        self.enter();
        let _ = HOUSE.send(Order::Play(self.id, ticks_per_second));
    }

    fn enter(&self) {
        if !self.entered.swap(true, Relaxed) {
            let _ = HOUSE.send(Order::Enter(self.id, self.taps.clone()));
        }
    }

    pub fn pause(&self) {
        self.enter();
        let _ = HOUSE.send(Order::Pause(self.id));
    }

    pub fn beat(&self, beat: Beat, due: Instant) {
        let _ = HOUSE.send(Order::Beat(self.id, beat, due));
    }

    pub fn rate(&self) -> u32 {
        let ears = self.taps.lock().unwrap_or_else(PoisonError::into_inner);
        ears.rate
    }

    pub fn heard(&self) -> Vec<(Id, Vec<Sample>)> {
        let mut ears = self.taps.lock().unwrap_or_else(PoisonError::into_inner);
        let taps = ears.taps.iter_mut();
        taps.map(|(id, tap)| (*id, drain(tap))).collect()
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = HOUSE.send(Order::Leave(self.id));
    }
}

struct Pulse {
    base: Instant,
    origin: AtomicI64,
    alive: AtomicI64,
    turns: AtomicU32,
    lost: AtomicBool,
}

impl Pulse {
    fn new() -> Self {
        Self {
            base: Instant::now(),
            origin: AtomicI64::new(i64::MAX),
            alive: AtomicI64::new(0),
            turns: AtomicU32::new(0),
            lost: AtomicBool::new(false),
        }
    }

    fn nanos(&self, at: Instant) -> i64 {
        let after = at.saturating_duration_since(self.base).as_nanos() as i64;
        let before = self.base.saturating_duration_since(at).as_nanos() as i64;
        after - before
    }

    fn note(&self, frame: u64, rate: u32) {
        let now = self.nanos(Instant::now());
        let origin = now - (frame as i128 * 1_000_000_000 / i128::from(rate)) as i64;
        let old = self.origin.load(Relaxed);
        let late = origin.saturating_sub(old);
        let next = if (0..30_000_000).contains(&late) {
            old + late / 256
        } else {
            origin
        };
        self.origin.store(next, Relaxed);
        self.alive.store(now, Relaxed);
        if self.turns.load(Relaxed) < SETTLED {
            self.turns.fetch_add(1, Relaxed);
        }
    }

    fn is_settled(&self) -> bool {
        self.turns.load(Relaxed) >= SETTLED
    }

    fn frame(&self, at: Instant, rate: u32) -> f64 {
        let origin = self.origin.load(Relaxed);
        if origin == i64::MAX {
            return 0.;
        }
        (self.nanos(at) - origin) as f64 * 1e-9 * f64::from(rate)
    }

    fn is_deaf(&self) -> bool {
        let quiet = self.nanos(Instant::now()) - self.alive.load(Relaxed);
        self.lost.load(Relaxed) || quiet > DEAF.as_nanos() as i64
    }
}

#[cfg(target_os = "linux")]
fn hurry() -> bool {
    let wish = libc::sched_param { sched_priority: 40 };
    let policy = libc::SCHED_FIFO | libc::SCHED_RESET_ON_FORK;
    unsafe { libc::sched_setscheduler(0, policy, &raw const wish) == 0 }
}

#[cfg(target_os = "linux")]
fn hurries() -> bool {
    thread::spawn(hurry).join().unwrap_or(false)
}

#[cfg(not(target_os = "linux"))]
fn hurry() -> bool {
    true
}

#[cfg(not(target_os = "linux"))]
fn hurries() -> bool {
    true
}

fn build<T: SizedSample + FromSample<f32>>(
    device: &Device,
    config: StreamConfig,
    mut mixer: Mixer,
    pulse: &Arc<Pulse>,
) -> Result<Stream, Error> {
    let (channels, rate) = (usize::from(config.channels), config.sample_rate);
    let (beats, faults) = (pulse.clone(), pulse.clone());
    let mut hurried = false;
    let play = move |out: &mut [T], _: &cpal::OutputCallbackInfo| {
        if !std::mem::replace(&mut hurried, true) {
            hurry();
        }
        beats.note(mixer.now(), rate);
        let mut block = [[0.; 2]; super::mixer::BLOCK];
        for part in out.chunks_mut(super::mixer::BLOCK * channels) {
            let block = &mut block[..part.len() / channels];
            mixer.render(block);
            for (frame, [left, right]) in part.chunks_exact_mut(channels).zip(block) {
                let sides = if channels == 1 {
                    [0.5 * (*left + *right), 0.]
                } else {
                    [*left, *right]
                };
                for (i, sample) in frame.iter_mut().enumerate() {
                    let value = sides.get(i).map_or(0., |s| s.clamp(-1., 1.));
                    *sample = T::from_sample(value);
                }
            }
        }
    };
    let fail = move |error: Error| {
        let benign = [
            ErrorKind::Xrun,
            ErrorKind::DeviceChanged,
            ErrorKind::RealtimeDenied,
        ];
        if !benign.contains(&error.kind()) {
            faults.lost.store(true, Relaxed);
        }
    };
    let stream = device.build_output_stream(config, play, fail, Some(DEAF))?;
    stream.play()?;
    Ok(stream)
}

struct Stage {
    live: Live,
    pulse: Arc<Pulse>,
    rate: u32,
    _stream: Stream,
}

impl Stage {
    fn open(files: Files) -> Result<Self, Files> {
        let block = if hurries() { QUICK } else { CALM };
        let Some(device) = cpal::default_host().default_output_device() else {
            return Err(files);
        };
        let mut plans = vec![(2, RATE, SampleFormat::F32, BufferSize::Fixed(block))];
        if let Ok(usual) = device.default_output_config() {
            let (channels, rate) = (usual.channels(), usual.sample_rate());
            let format = usual.sample_format();
            plans.push((channels, rate, format, BufferSize::Fixed(block)));
            plans.push((channels, rate, format, BufferSize::Default));
        }
        let mut files = files;
        for (channels, sample_rate, format, buffer_size) in plans {
            let config = StreamConfig {
                channels,
                sample_rate,
                buffer_size,
            };
            let (live, mixer) = Live::new(sample_rate, block, files);
            let pulse = Arc::new(Pulse::new());
            let stream = match format {
                SampleFormat::I16 => build::<i16>(&device, config, mixer, &pulse),
                SampleFormat::I32 => build::<i32>(&device, config, mixer, &pulse),
                SampleFormat::U16 => build::<u16>(&device, config, mixer, &pulse),
                _ => build::<f32>(&device, config, mixer, &pulse),
            };
            match stream {
                Ok(stream) => {
                    return Ok(Self {
                        live,
                        pulse,
                        rate: sample_rate,
                        _stream: stream,
                    });
                }
                Err(_) => files = live.files(),
            }
        }
        Err(files)
    }

    fn now(&self) -> f64 {
        self.pulse.frame(Instant::now(), self.rate)
    }
}

struct House {
    stage: Option<Stage>,
    files: Files,
    book: Book,
    session: u64,
    taps: Taps,
    tempo: Option<f64>,
    pace: f64,
    used: Instant,
    retry: Instant,
}

impl Default for House {
    fn default() -> Self {
        let now = Instant::now();
        Self {
            stage: None,
            files: Files::default(),
            book: Book::default(),
            session: 0,
            taps: Taps::default(),
            tempo: None,
            pace: 120.,
            used: now,
            retry: now,
        }
    }
}

impl House {
    fn run(mut self, orders: &mpsc::Receiver<Order>) {
        loop {
            let waiting = self.stage.is_some() || self.wants_stage();
            let order = if waiting {
                orders.recv_timeout(TEND)
            } else {
                orders.recv().map_err(|_| RecvTimeoutError::Disconnected)
            };
            match order {
                Ok(order) => self.take(order),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            self.tend();
        }
    }

    fn wants_stage(&self) -> bool {
        !self.book.heard.is_empty() && self.tempo.is_some()
    }

    fn raise(&mut self) {
        if self.stage.is_some() || Instant::now() < self.retry {
            return;
        }
        match Stage::open(std::mem::take(&mut self.files)) {
            Ok(mut stage) => {
                if let Some(pace) = self.tempo {
                    stage.live.play(pace);
                }
                self.stage = Some(stage);
            }
            Err(files) => {
                self.files = files;
                self.retry = Instant::now() + RETRY;
            }
        }
    }

    fn lower(&mut self) {
        if let Some(stage) = self.stage.take() {
            self.files = stage.live.files();
            self.taps
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .taps
                .clear();
        }
    }

    fn take(&mut self, order: Order) {
        match order {
            Order::Enter(session, taps) => {
                if session > self.session {
                    self.clear();
                    (self.session, self.taps) = (session, taps);
                }
            }
            Order::Leave(session) if session == self.session => {
                self.tempo = None;
                self.clear();
            }
            Order::Play(session, pace) if session == self.session => {
                (self.tempo, self.pace) = (Some(pace), pace);
                if let Some(stage) = &mut self.stage {
                    stage.live.play(pace);
                }
            }
            Order::Pause(session) if session == self.session => {
                self.tempo = None;
                if let Some(stage) = &mut self.stage {
                    let now = stage.now();
                    stage.live.pause(now);
                }
            }
            Order::Beat(session, beat, due) if session == self.session => {
                self.book.note(&beat);
                if self.wants_stage() {
                    self.raise();
                    self.used = Instant::now();
                }
                self.beat(&beat, due);
            }
            Order::End(done) => {
                self.tempo = None;
                if let Some(stage) = &mut self.stage {
                    let now = stage.now();
                    stage.live.pause(now);
                    thread::sleep(ENDING);
                    self.lower();
                }
                let _ = done.send(());
            }
            Order::Click(sound) => {
                self.raise();
                self.used = Instant::now();
                if let Some(stage) = &mut self.stage {
                    let now = stage.now();
                    stage.live.shoot(sound, now);
                }
            }
            _ => {}
        }
    }

    fn clear(&mut self) {
        let beat = Beat {
            afresh: true,
            ..Beat::default()
        };
        self.book.note(&beat);
        self.beat(&beat, Instant::now());
        self.files = Files::default();
    }

    fn beat(&mut self, beat: &Beat, due: Instant) {
        let Some(stage) = self.stage.as_mut().filter(|stage| stage.pulse.is_settled()) else {
            return;
        };
        let (due, now) = (stage.pulse.frame(due, stage.rate), stage.now());
        let fresh = stage.live.beat(beat, &self.book, due, now);
        if !fresh.is_empty() {
            let mut ears = self.taps.lock().unwrap_or_else(PoisonError::into_inner);
            ears.rate = stage.rate;
            for (id, tap) in fresh {
                match tap {
                    Some(tap) => ears.taps.insert(id, tap),
                    None => ears.taps.remove(&id),
                };
            }
        }
    }

    fn tend(&mut self) {
        let wants = self.wants_stage();
        if wants {
            self.used = Instant::now();
        }
        let Some(stage) = &mut self.stage else {
            if wants {
                self.raise();
            }
            return;
        };
        let now = stage.now();
        stage.live.tend(now);
        let deaf = stage.live.broken || stage.pulse.is_deaf();
        if deaf {
            self.retry = Instant::now();
        }
        if deaf || self.used.elapsed() > REST {
            self.lower();
        }
    }
}
