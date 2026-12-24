use super::{
    Beat, Id, Sample,
    desk::{Book, Files, Part},
    devices::{Roster, output},
    live::{Live, drain},
    mixer::Mixer,
};
use cpal::{
    BufferSize, Device, ErrorKind, FromSample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, StreamTrait},
};
use rtrb::Consumer;
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    rc::Rc,
    sync::{
        Arc, LazyLock, Mutex, PoisonError,
        atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, Ordering::Relaxed},
        mpsc::{self, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};

pub const RATE: u32 = 48_000;
const CALM: u32 = 1024;
pub const QUICK: u32 = 256;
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
        .spawn(move || House::new().run(&rx));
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
        self.enter();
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
pub fn hurry() -> bool {
    let wish = libc::sched_param { sched_priority: 40 };
    let policy = libc::SCHED_FIFO | libc::SCHED_RESET_ON_FORK;
    unsafe { libc::sched_setscheduler(0, policy, &raw const wish) == 0 }
}

#[cfg(target_os = "linux")]
fn hurries() -> bool {
    thread::spawn(hurry).join().unwrap_or(false)
}

#[cfg(not(target_os = "linux"))]
pub fn hurry() -> bool {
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
    used: Instant,
    way: Way,
}

enum Way {
    Device(#[expect(dead_code)] Stream),
    Nowhere(#[expect(dead_code)] Sender<()>),
}

impl Stage {
    fn open(name: &str, files: &Rc<RefCell<Files>>) -> Option<Self> {
        let quick = name.is_empty() || !cfg!(target_os = "linux");
        let block = if quick && hurries() { QUICK } else { CALM };
        let device = output(name)?;
        let mut plans = vec![(2, RATE, SampleFormat::F32, BufferSize::Fixed(block))];
        if let Ok(usual) = device.default_output_config() {
            let (channels, rate) = (usual.channels(), usual.sample_rate());
            let format = usual.sample_format();
            plans.push((channels, rate, format, BufferSize::Fixed(block)));
            plans.push((channels, rate, format, BufferSize::Default));
        }
        plans
            .into_iter()
            .find_map(|(channels, sample_rate, format, buffer_size)| {
                let config = StreamConfig {
                    channels,
                    sample_rate,
                    buffer_size,
                };
                let (live, mixer) = Live::new(sample_rate, block, files.clone());
                let pulse = Arc::new(Pulse::new());
                let stream = match format {
                    SampleFormat::I16 => build::<i16>(&device, config, mixer, &pulse),
                    SampleFormat::I32 => build::<i32>(&device, config, mixer, &pulse),
                    SampleFormat::U16 => build::<u16>(&device, config, mixer, &pulse),
                    _ => build::<f32>(&device, config, mixer, &pulse),
                };
                Some(Self {
                    live,
                    pulse,
                    rate: sample_rate,
                    used: Instant::now(),
                    way: Way::Device(stream.ok()?),
                })
            })
    }

    fn silent(files: &Rc<RefCell<Files>>) -> Self {
        let (live, mut mixer) = Live::new(RATE, QUICK, files.clone());
        let pulse = Arc::new(Pulse::new());
        let (tx, end) = mpsc::channel();
        let (beats, start) = (pulse.clone(), Instant::now());
        let _ = thread::Builder::new()
            .name("gemma-silence".into())
            .spawn(move || {
                let mut block = [[0.; 2]; QUICK as usize];
                loop {
                    let due = Duration::from_secs_f64(mixer.now() as f64 / f64::from(RATE));
                    let wait = due.saturating_sub(start.elapsed());
                    if end.recv_timeout(wait) != Err(RecvTimeoutError::Timeout) {
                        return;
                    }
                    beats.note(mixer.now(), RATE);
                    mixer.render(&mut block);
                }
            });
        Self {
            live,
            pulse,
            rate: RATE,
            used: Instant::now(),
            way: Way::Nowhere(tx),
        }
    }

    fn now(&self) -> f64 {
        self.pulse.frame(Instant::now(), self.rate)
    }

    fn pause(&mut self) {
        let now = self.now();
        self.live.pause(now);
    }
}

struct House {
    stages: BTreeMap<String, Stage>,
    retry: BTreeMap<String, Instant>,
    roster: Option<Roster>,
    files: Rc<RefCell<Files>>,
    book: Book,
    session: u64,
    taps: Taps,
    ears: String,
    tempo: Option<f64>,
}

impl House {
    fn new() -> Self {
        Self {
            stages: BTreeMap::new(),
            retry: BTreeMap::new(),
            roster: None,
            files: Rc::default(),
            book: Book::default(),
            session: 0,
            taps: Taps::default(),
            ears: String::new(),
            tempo: None,
        }
    }

    fn run(mut self, orders: &mpsc::Receiver<Order>) {
        loop {
            let order = if self.stages.is_empty() && !self.is_playing() {
                orders.recv().map_err(|_| RecvTimeoutError::Disconnected)
            } else {
                orders.recv_timeout(TEND)
            };
            match order {
                Ok(order) => self.take(order),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            self.tend();
        }
    }

    fn is_playing(&self) -> bool {
        self.tempo.is_some() && !(self.book.heard.is_empty() && self.book.tapped.is_empty())
    }

    fn place(&self, device: &str) -> Option<String> {
        if device.is_empty() || self.stages.contains_key(device) {
            return Some(device.to_owned());
        }
        let present = self.roster.as_ref()?.has(device)?;
        let failed = self.retry.contains_key(device);
        (!present || failed).then(String::new)
    }

    fn parts(&self) -> BTreeMap<String, Part> {
        let mut parts = BTreeMap::<String, Part>::new();
        for (device, heard) in &self.book.heard {
            if let Some(place) = self.place(device) {
                parts.entry(place).or_default().heard.extend(heard);
            }
        }
        if !self.book.tapped.is_empty() {
            let place = parts.keys().next().cloned().unwrap_or_default();
            parts.entry(place).or_default().tapped = self.book.tapped.clone();
        }
        parts
    }

    fn raise(&mut self, device: &str) {
        let now = Instant::now();
        let way = self.stages.get(device).map(|stage| &stage.way);
        let silent = matches!(way, Some(Way::Nowhere(_)));
        if way.is_some() && !silent || self.retry.get(device).is_some_and(|at| now < *at) {
            return;
        }
        let stage = Stage::open(device, &self.files);
        if stage.is_none() {
            let wait = if device.is_empty() { RETRY } else { 10 * RETRY };
            self.retry.insert(device.to_owned(), now + wait);
            if silent || !device.is_empty() {
                return;
            }
        }
        let opened = stage.is_some();
        let mut stage = stage.unwrap_or_else(|| Stage::silent(&self.files));
        if let Some(pace) = self.tempo {
            stage.live.play(pace);
        }
        if opened {
            self.retry.remove(device);
        }
        self.stages.insert(device.to_owned(), stage);
    }

    fn lower(&mut self, device: &str) {
        self.stages.remove(device);
        if self.ears == device {
            let mut ears = self.taps.lock().unwrap_or_else(PoisonError::into_inner);
            ears.taps.clear();
        }
    }

    fn gather(&mut self) {
        if !self.is_playing() {
            return;
        }
        let devices: Vec<_> = self.book.heard.keys().cloned().collect();
        for device in devices.iter().filter(|device| !device.is_empty()) {
            let roster = self.roster.get_or_insert_default();
            if roster.has(device) == Some(true) {
                self.raise(device);
            }
        }
        for place in self.parts().into_keys() {
            self.raise(&place);
            if let Some(stage) = self.stages.get_mut(&place) {
                stage.used = Instant::now();
            }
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
                self.tempo = Some(pace);
                for stage in self.stages.values_mut() {
                    stage.live.play(pace);
                }
            }
            Order::Pause(session) if session == self.session => {
                self.tempo = None;
                self.stages.values_mut().for_each(Stage::pause);
            }
            Order::Beat(session, beat, due) if session == self.session => {
                self.book.note(&beat);
                self.gather();
                self.beat(&beat, due);
            }
            Order::End(done) => {
                self.tempo = None;
                if !self.stages.is_empty() {
                    self.stages.values_mut().for_each(Stage::pause);
                    thread::sleep(ENDING);
                    self.stages.clear();
                }
                let _ = done.send(());
            }
            Order::Click(sound) => {
                self.raise("");
                if let Some(stage) = self.stages.get_mut("") {
                    stage.used = Instant::now();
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
        self.files.take();
        self.roster = None;
    }

    fn beat(&mut self, beat: &Beat, due: Instant) {
        let mut parts = self.parts();
        for (device, stage) in &mut self.stages {
            if !stage.pulse.is_settled() {
                continue;
            }
            let part = parts.remove(device).unwrap_or_default();
            let (due, now) = (stage.pulse.frame(due, stage.rate), stage.now());
            let fresh = stage.live.beat(beat, &self.book, part, due, now);
            if fresh.is_empty() {
                continue;
            }
            self.ears.clone_from(device);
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
        self.gather();
        let mut gone = vec![];
        for (device, stage) in &mut self.stages {
            let now = stage.now();
            stage.live.tend(now);
            let deaf = stage.live.broken || stage.pulse.is_deaf();
            let roster = self.roster.as_ref();
            let left = roster.and_then(|roster| roster.has(device)) == Some(false);
            if deaf || left && !device.is_empty() || stage.used.elapsed() > REST {
                gone.push(device.clone());
            }
        }
        for device in gone {
            self.lower(&device);
        }
    }
}
