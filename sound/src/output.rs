use super::{
    Beat, Id, Sample,
    desk::{Book, Files, Part},
    devices::{Roster, ends, output, plans},
    fit::Fit,
    live::{Live, drain, rehearse},
    mixer::{BLOCK, FADE, Mixer},
    warm::Grip,
};
use cpal::{
    Device, ErrorKind, FromSample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, StreamTrait},
};
use gemma_shared::profiler;
use rtrb::Consumer;
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    fs::File,
    hint::black_box,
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
const ENDING: Duration = Duration::from_millis(300);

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
        let _ = rx.recv_timeout(ENDING);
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
    pub fn play(&self, speed: f64) {
        self.enter();
        let _ = HOUSE.send(Order::Play(self.id, speed));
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
    asked: AtomicU32,
    wider: AtomicU32,
    fault: AtomicBool,
    lost: AtomicBool,
    blocks: AtomicU64,
    spent: AtomicU64,
    longest: AtomicU64,
    missed: AtomicU64,
}

impl Pulse {
    fn new() -> Self {
        Self {
            base: Instant::now(),
            origin: AtomicI64::new(i64::MAX),
            alive: AtomicI64::new(0),
            turns: AtomicU32::new(0),
            asked: AtomicU32::new(0),
            wider: AtomicU32::new(0),
            fault: AtomicBool::new(false),
            lost: AtomicBool::new(false),
            blocks: AtomicU64::new(0),
            spent: AtomicU64::new(0),
            longest: AtomicU64::new(0),
            missed: AtomicU64::new(0),
        }
    }

    fn filled(&self, start: Instant) {
        let time = start.elapsed().as_nanos() as u64;
        self.blocks.fetch_add(1, Relaxed);
        self.spent.fetch_add(time, Relaxed);
        self.longest.fetch_max(time, Relaxed);
    }

    fn lose(&self) {
        self.fault.store(true, Relaxed);
        self.missed.fetch_add(1, Relaxed);
        if !self.is_settled() {
            self.turns.store(0, Relaxed);
        }
    }

    fn report(&self) {
        let [blocks, spent, longest, missed] =
            [&self.blocks, &self.spent, &self.longest, &self.missed].map(|n| n.swap(0, Relaxed));
        let (spent, longest) = (Duration::from_nanos(spent), Duration::from_nanos(longest));
        profiler::add("sound: block", blocks, spent, longest);
        profiler::count("sound: lost blocks", missed);
    }

    fn nanos(&self, at: Instant) -> i64 {
        let after = at.saturating_duration_since(self.base).as_nanos() as i64;
        let before = self.base.saturating_duration_since(at).as_nanos() as i64;
        after - before
    }

    fn note(&self, at: Instant, frame: u64, rate: u32) {
        let now = self.nanos(at);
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

pub fn enter() -> Grip {
    hurry();
    Grip::new(black_box(&[0_u8; 1 << 16]))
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

struct Speaker {
    mixer: Mixer,
    pulse: Arc<Pulse>,
    fit: Fit,
    channels: usize,
    rate: u32,
}

impl Speaker {
    fn fill<T: SizedSample + FromSample<f32>>(&mut self, at: Instant, out: &mut [T]) {
        let (channels, frames) = (self.channels, out.len() / self.channels);
        let end = self.mixer.now() + frames as u64;
        self.pulse.note(at, end, self.rate);
        let mut block = [[0.; 2]; BLOCK];
        for part in out.chunks_mut(BLOCK * channels) {
            let block = &mut block[..part.len() / channels];
            self.mixer.render(block);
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
        self.pulse.filled(at);
        self.pulse.asked.store(frames as u32, Relaxed);
        let lost = self.pulse.fault.swap(false, Relaxed);
        let wider = self.fit.wider(at, frames, self.rate, lost);
        self.pulse.wider.store(wider, Relaxed);
    }
}

fn build<T: SizedSample + FromSample<f32>>(
    device: &Device,
    config: StreamConfig,
    mixer: Mixer,
    pulse: &Arc<Pulse>,
) -> Result<Stream, Error> {
    let mut speaker = Speaker {
        mixer,
        pulse: pulse.clone(),
        fit: Fit::default(),
        channels: usize::from(config.channels),
        rate: config.sample_rate,
    };
    let faults = pulse.clone();
    let mut grip = None;
    let play = move |out: &mut [T], _: &cpal::OutputCallbackInfo| {
        grip.get_or_insert_with(enter);
        speaker.fill(Instant::now(), out);
    };
    let fail = move |error: Error| {
        if error.kind() == ErrorKind::Xrun {
            faults.lose();
        }
        if ends(&error) {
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
    block: u32,
    used: Instant,
    way: Way,
}

enum Way {
    Device(#[expect(dead_code)] Stream),
    Nowhere(#[expect(dead_code)] Sender<()>),
}

impl Stage {
    fn open(name: &str, block: Option<u32>, files: &Rc<RefCell<Files>>) -> Option<Self> {
        let quick = name.is_empty() || !cfg!(target_os = "linux");
        let usual = || if quick && hurries() { QUICK } else { CALM };
        let block = block.unwrap_or_else(usual);
        let device = output(name)?;
        rehearse();
        plans(device.default_output_config(), block)
            .into_iter()
            .find_map(|(format, config)| {
                let rate = config.sample_rate;
                let (live, mixer) = Live::new(rate, files.clone());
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
                    rate,
                    block,
                    used: Instant::now(),
                    way: Way::Device(stream.ok()?),
                })
            })
    }

    fn silent(files: &Rc<RefCell<Files>>) -> Self {
        let (live, mut mixer) = Live::new(RATE, files.clone());
        let pulse = Arc::new(Pulse::new());
        let (tx, end) = mpsc::channel();
        let (beats, start) = (pulse.clone(), Instant::now());
        let _ = thread::Builder::new()
            .name("gemma-silence".into())
            .spawn(move || {
                let mut block = [[0.; 2]; BLOCK];
                loop {
                    let due = Duration::from_secs_f64(mixer.now() as f64 / f64::from(RATE));
                    let wait = due.saturating_sub(start.elapsed());
                    if end.recv_timeout(wait) != Err(RecvTimeoutError::Timeout) {
                        return;
                    }
                    beats.note(Instant::now(), mixer.now() + BLOCK as u64, RATE);
                    mixer.render(&mut block);
                }
            });
        Self {
            live,
            pulse,
            rate: RATE,
            block: QUICK,
            used: Instant::now(),
            way: Way::Nowhere(tx),
        }
    }

    fn now(&self) -> f64 {
        self.pulse.frame(Instant::now(), self.rate)
    }

    fn hush(&mut self) -> Duration {
        self.live.pause();
        let frames = 3 * self.pulse.asked.load(Relaxed) + FADE;
        Duration::from_secs_f64(f64::from(frames) / f64::from(self.rate))
    }
}

struct House {
    stages: BTreeMap<String, Stage>,
    retry: BTreeMap<String, Instant>,
    blocks: BTreeMap<String, u32>,
    roster: Option<Roster>,
    files: Rc<RefCell<Files>>,
    book: Book,
    session: u64,
    taps: Taps,
    ears: String,
    tempo: Option<f64>,
    playing: Option<File>,
}

impl House {
    fn new() -> Self {
        Self {
            stages: BTreeMap::new(),
            retry: BTreeMap::new(),
            blocks: BTreeMap::new(),
            roster: None,
            files: Rc::default(),
            book: Book::default(),
            session: 0,
            taps: Taps::default(),
            ears: String::new(),
            tempo: None,
            playing: None,
        }
    }

    fn run(mut self, orders: &mpsc::Receiver<Order>) {
        #[cfg(target_os = "linux")]
        unsafe {
            libc::prctl(libc::PR_SET_THP_DISABLE, 1_usize, 0_usize, 0_usize, 0_usize);
        }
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
            if self.tempo.is_none() || self.book.heard.is_empty() {
                self.playing = None;
            } else if self.playing.is_none() {
                self.playing = gemma_shared::perform();
            }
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
        let block = self.blocks.get(device).copied();
        let stage = Stage::open(device, block, &self.files);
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
                for stage in self.stages.values_mut() {
                    stage.live.pause();
                }
            }
            Order::Beat(session, beat, due) if session == self.session => {
                self.book.note(&beat);
                self.gather();
                self.beat(&beat, due);
            }
            Order::End(done) => {
                self.tempo = None;
                let rests = self.stages.values_mut().map(Stage::hush);
                thread::sleep(rests.max().unwrap_or_default().min(ENDING));
                self.stages.clear();
                let _ = done.send(());
            }
            Order::Click(sound) => {
                self.raise("");
                if let Some(stage) = self.stages.get_mut("") {
                    stage.used = Instant::now();
                    stage.live.shoot(sound);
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
        self.files.borrow_mut().tidy();
        let mut gone = vec![];
        for (device, stage) in &mut self.stages {
            let now = stage.now();
            stage.live.tend(now);
            stage.pulse.report();
            let wider = stage.pulse.wider.load(Relaxed);
            let narrow = wider > stage.block;
            if narrow {
                self.blocks.insert(device.clone(), wider);
            }
            let deaf = stage.live.broken || stage.pulse.is_deaf() || narrow;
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

#[cfg(test)]
mod tests {
    use super::{
        super::{Tone, Voice},
        *,
    };

    fn played(sizes: &[usize]) -> Vec<f32> {
        let (mut live, mixer) = Live::new(RATE, Rc::default());
        let pulse = Arc::new(Pulse::new());
        let mut speaker = Speaker {
            mixer,
            pulse: pulse.clone(),
            fit: Fit::default(),
            channels: 2,
            rate: RATE,
        };
        let begun = Instant::now() + DEAF;
        let frame = |frame: usize| {
            let at = begun + Duration::from_secs_f64(frame as f64 / f64::from(RATE));
            (at, pulse.frame(at, RATE))
        };
        let room = 2 * sizes.iter().max().unwrap();
        let start = 4 * room;
        let mut book = Book::default();
        let mut sound = vec![];
        let mut ticks = 0..240;
        live.play(1.);
        for size in sizes.iter().cycle() {
            let end = sound.len() / 2 + size;
            let now = end.saturating_sub(room);
            while start + 400 * ticks.start + 90 <= now {
                let Some(tick) = ticks.next() else {
                    let first = sound.iter().position(|s| *s != 0.).unwrap();
                    let late = first / 2 - start - room;
                    assert!(late < 200, "{sizes:?}: {late}");
                    return sound.split_off(first);
                };
                let mut beat = Beat {
                    tick: tick as u64,
                    time: tick as f64 / 120.,
                    turn: vec![(1, 0, Some((tick % 7 + 1) as f64 / 8.))],
                    ..Beat::default()
                };
                if tick == 0 {
                    let tone = Voice::Tone { tone: Tone::Sine };
                    let mix = Voice::Mix { from: vec![0] };
                    beat.set = vec![(0, tone, vec![Some(440.)]), (1, mix, vec![Some(0.5)])];
                    beat.heard = Some([(String::new(), vec![1])].into());
                }
                book.note(&beat);
                let due = start + 400 * tick;
                let [due, now] = [due, due + 90].map(|at| frame(at).1);
                live.beat(&beat, &book, book.part(), due, now);
            }
            let old = sound.len();
            sound.resize(2 * end, 0.);
            speaker.fill(frame(now).0, &mut sound[old..]);
        }
        unreachable!()
    }

    #[test]
    fn a_device_hears_the_same_whatever_it_asks_for() {
        let usual = played(&[BLOCK]);
        assert!(usual.len() > 2 * 90_000);
        for sizes in [
            &[64][..],
            &[512],
            &[1024],
            &[4096],
            &[441],
            &[64, 4096, 512, 7, 1024, 1024],
        ] {
            let sound = played(sizes);
            let odd = usual.iter().zip(&sound).position(|(a, b)| a != b);
            assert_eq!(odd.filter(|at| *at < 2 * 90_000), None, "{sizes:?}");
        }
    }
}
