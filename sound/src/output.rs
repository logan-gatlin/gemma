use super::{
    Block, RATE, Sample,
    audio::Client,
    devices::{Roster, ends, output, plans},
    fit::Fit,
    queue::{Clock, Queue, Sink},
};
use cpal::{
    Device, DeviceId, ErrorKind, FromSample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, StreamTrait},
};
use gemma_shared::profiler;
use std::{
    collections::BTreeMap,
    fs::File,
    sync::{
        Arc, LazyLock,
        atomic::{
            AtomicBool, AtomicI64, AtomicU32, AtomicU64,
            Ordering::{Acquire, Relaxed, Release},
        },
        mpsc::{self, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};

const CALM: u32 = 1024;
pub const QUICK: u32 = 256;
const TEND: Duration = Duration::from_millis(40);
const RETRY: Duration = Duration::from_millis(400);
const SETTLED: u32 = 4;
const DEAF: Duration = Duration::from_secs(2);
const REST: Duration = Duration::from_secs(15);
const ENDING: Duration = Duration::from_millis(300);

type Error = cpal::Error;
const BLOCK: usize = 128;

enum Order {
    Sound(Arc<Client>, Block),
    Stop(u64),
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

pub fn send(client: Arc<Client>, block: Block) {
    let _ = HOUSE.send(Order::Sound(client, block));
}

pub fn stop(id: u64) {
    let _ = HOUSE.send(Order::Stop(id));
}

pub fn click(sound: Arc<[Sample]>) {
    let _ = HOUSE.send(Order::Click(sound));
}

pub fn end() {
    let (tx, rx) = mpsc::channel();
    if HOUSE.send(Order::End(tx)).is_ok() {
        let _ = rx.recv_timeout(ENDING);
    }
}

struct Pulse {
    base: Instant,
    origin: AtomicI64,
    alive: AtomicI64,
    turns: AtomicU32,
    submitted: AtomicU64,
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
            submitted: AtomicU64::new(0),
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

    fn note(&self, at: Instant, frame: u64, rate: u32) -> bool {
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
        self.submitted.store(frame, Release);
        if self.turns.load(Relaxed) < SETTLED {
            self.turns.fetch_add(1, Relaxed);
        }
        late > 50_000_000 + i64::from(self.asked.load(Relaxed)) * 1_000_000_000 / i64::from(rate)
    }

    fn is_settled(&self) -> bool {
        self.turns.load(Relaxed) >= SETTLED
    }

    fn frame(&self, at: Instant, rate: u32) -> f64 {
        let origin = self.origin.load(Relaxed);
        let origin = if origin == i64::MAX { 0 } else { origin };
        (self.nanos(at) - origin) as f64 * 1e-9 * f64::from(rate)
    }

    fn is_deaf(&self) -> bool {
        let quiet = self.nanos(Instant::now()) - self.alive.load(Relaxed);
        self.lost.load(Relaxed) || quiet > DEAF.as_nanos() as i64
    }
}

#[cfg(target_os = "linux")]
fn hurries() -> bool {
    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    unsafe { libc::getrlimit(libc::RLIMIT_RTPRIO, &raw mut limit) == 0 && limit.rlim_cur >= 40 }
}

#[cfg(not(target_os = "linux"))]
fn hurries() -> bool {
    true
}

struct Speaker {
    sink: Sink,
    pulse: Arc<Pulse>,
    fit: Fit,
    channels: usize,
    rate: u32,
}

impl Speaker {
    fn fill<T: SizedSample + FromSample<f32>>(&mut self, at: Instant, out: &mut [T]) {
        let (channels, frames) = (self.channels, out.len() / self.channels);
        let mut from = self.pulse.submitted.load(Relaxed);
        let end = from + frames as u64;
        self.pulse.asked.fetch_max(frames as u32, Relaxed);
        let reset = self.pulse.note(at, end, self.rate);
        self.sink.observe(frames, if reset { end } else { 0 });
        let mut block = [[0.; 2]; BLOCK];
        for part in out.chunks_mut(BLOCK * channels) {
            let block = &mut block[..part.len() / channels];
            block.fill([0.; 2]);
            self.sink.mix(from, block);
            from += block.len() as u64;
            for (frame, [left, right]) in part.chunks_exact_mut(channels).zip(block) {
                let sides = if channels == 1 {
                    [0.5 * (*left + *right), 0.]
                } else {
                    [*left, *right]
                };
                for (i, sample) in frame.iter_mut().enumerate() {
                    let value = sides
                        .get(i)
                        .filter(|v| v.is_finite())
                        .map_or(0., |s| s.clamp(-1., 1.));
                    *sample = T::from_sample(value);
                }
            }
        }
        self.pulse.filled(at);
        let lost = self.pulse.fault.swap(false, Relaxed);
        let wider = self.fit.wider(at, frames, self.rate, lost);
        self.pulse.wider.store(wider, Relaxed);
    }
}

fn build<T: SizedSample + FromSample<f32>>(
    device: &Device,
    config: StreamConfig,
    sink: Sink,
    pulse: &Arc<Pulse>,
) -> Result<Stream, Error> {
    let mut speaker = Speaker {
        sink,
        pulse: pulse.clone(),
        fit: Fit::default(),
        channels: usize::from(config.channels),
        rate: config.sample_rate,
    };
    let faults = pulse.clone();
    let play = move |out: &mut [T], _: &cpal::OutputCallbackInfo| {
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

struct Pending {
    client: Arc<Client>,
    block: Block,
}

impl Drop for Pending {
    fn drop(&mut self) {
        self.client.received(&self.block);
    }
}

impl Pending {
    fn expires(&self) -> Instant {
        self.block.end
            + self.block.period
            + Duration::from_secs_f64(
                super::queue::RESERVE + super::tempo::delay(self.block.speed) / f64::from(RATE),
            )
    }
    fn place(&self, queue: &mut Queue, pulse: &Pulse, rate: u32) {
        let client = &self.client;
        if client.stopped.load(Relaxed) {
            return;
        }
        let clock = Clock {
            submitted: pulse.submitted.load(Acquire),
            start: pulse.frame(self.block.start, rate),
            burst: pulse.asked.load(Relaxed),
        };
        queue
            .clients
            .entry(client.id)
            .or_insert_with(|| client.clone());
        let Block {
            device,
            group,
            samples,
            ..
        } = &self.block;
        if !queue.send(client.id, &client.stopped, &self.block, clock) {
            client.lost(device, group, samples.len() as u64);
        }
    }
}

#[derive(Default)]
struct Waiting {
    pending: Vec<Pending>,
    ready: bool,
    expires: Option<Instant>,
}

impl Waiting {
    fn place(&mut self, queue: &mut Queue, pulse: &Pulse, rate: u32, next: Option<Pending>) {
        if !self.ready {
            let now = next
                .as_ref()
                .map_or_else(Instant::now, |p| p.block.end.max(Instant::now()));
            let submitted = pulse.submitted.load(Acquire);
            let due = self.expires.is_some_and(|deadline| now >= deadline);
            let first = submitted == u64::from(pulse.asked.load(Relaxed));
            if submitted < u64::from(rate / if first || due { 500 } else { 100 }) {
                if due {
                    self.expires = None;
                    self.pending.retain(|p| {
                        let expires = p.expires();
                        if expires <= now {
                            p.block.spent(&p.client);
                            return false;
                        }
                        self.expires = Some(self.expires.map_or(expires, |at| at.min(expires)));
                        true
                    });
                }
                if let Some(next) = next {
                    let expires = next.expires();
                    self.expires = Some(self.expires.map_or(expires, |at| at.min(expires)));
                    self.pending.push(next);
                }
                return;
            }
            self.ready = true;
        }
        for pending in self.pending.drain(..).chain(next) {
            pending.place(queue, pulse, rate);
        }
    }
}

struct Stage {
    waiting: Waiting,
    id: Option<DeviceId>,
    queue: Queue,
    pulse: Arc<Pulse>,
    rate: u32,
    block: u32,
    used: Instant,
    stream: Stream,
}

impl Stage {
    fn open(name: &str, device: Device, block: Option<u32>) -> Option<Self> {
        let quick = name.is_empty() || !cfg!(target_os = "linux");
        let usual = || if quick && hurries() { QUICK } else { CALM };
        let block = block.unwrap_or_else(usual);
        plans(device.default_output_config(), block)
            .into_iter()
            .find_map(|(format, config)| {
                let rate = config.sample_rate;
                let (queue, sink) = Queue::new(rate);
                let pulse = Arc::new(Pulse::new());
                let stream = match format {
                    SampleFormat::I16 => build::<i16>(&device, config, sink, &pulse),
                    SampleFormat::I32 => build::<i32>(&device, config, sink, &pulse),
                    SampleFormat::U16 => build::<u16>(&device, config, sink, &pulse),
                    _ => build::<f32>(&device, config, sink, &pulse),
                };
                Some(Self {
                    id: device.id().ok(),
                    waiting: Waiting::default(),
                    queue,
                    pulse,
                    rate,
                    block,
                    used: Instant::now(),
                    stream: stream.ok()?,
                })
            })
    }

    fn hush(&mut self) -> Duration {
        let frames = 3 * self.pulse.asked.load(Relaxed) + self.rate / 500;
        Duration::from_secs_f64(f64::from(frames) / f64::from(self.rate))
    }
}

struct Listener {
    client: Arc<Client>,
    status: Option<bool>,
}

impl Listener {
    fn tell(&mut self, device: &str, ok: bool) {
        if self.status != Some(ok) {
            self.client.tell(device, ok);
            self.status = Some(ok);
        }
    }
}

struct House {
    listeners: BTreeMap<(u64, String), Listener>,
    stages: BTreeMap<String, Stage>,
    aliases: BTreeMap<String, String>,
    retry: BTreeMap<String, Instant>,
    blocks: BTreeMap<String, u32>,
    roster: Option<Roster>,
    playing: Option<File>,
}

impl House {
    fn new() -> Self {
        Self {
            listeners: BTreeMap::new(),
            stages: BTreeMap::new(),
            aliases: BTreeMap::new(),
            retry: BTreeMap::new(),
            blocks: BTreeMap::new(),
            roster: None,
            playing: None,
        }
    }

    fn run(mut self, orders: &mpsc::Receiver<Order>) {
        #[cfg(target_os = "linux")]
        unsafe {
            libc::prctl(libc::PR_SET_THP_DISABLE, 1_usize, 0_usize, 0_usize, 0_usize);
        }
        let mut more = false;
        loop {
            let order = if self.stages.is_empty() && self.listeners.is_empty() {
                orders.recv().map_err(|_| RecvTimeoutError::Disconnected)
            } else {
                let busy = self
                    .stages
                    .values()
                    .any(|stage| stage.queue.pending() || !stage.waiting.pending.is_empty());
                orders.recv_timeout(if more {
                    Duration::ZERO
                } else if busy {
                    Duration::from_millis(2)
                } else {
                    TEND
                })
            };
            match order {
                Ok(order) => self.take(order),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            more = self.tend();
            if self.listeners.is_empty() {
                self.playing = None;
            } else if self.playing.is_none() {
                self.playing = gemma_shared::perform();
            }
        }
    }

    fn route<'a>(&'a self, name: &'a str) -> &'a str {
        self.aliases.get(name).map_or(name, String::as_str)
    }

    fn raise(&mut self, device: &str) {
        let now = Instant::now();
        if self.stages.contains_key(self.route(device))
            || self.retry.get(device).is_some_and(|at| now < *at)
        {
            return;
        }
        let block = self.blocks.get(device).copied();
        let actual = output(device);
        if let Some(id) = actual.as_ref().and_then(|d| d.id().ok())
            && let Some((name, _)) = self
                .stages
                .iter()
                .find(|(_, stage)| stage.id.as_ref() == Some(&id))
        {
            self.aliases.insert(device.to_owned(), name.clone());
            self.retry.remove(device);
            return;
        }
        let Some(stage) = actual.and_then(|d| Stage::open(device, d, block)) else {
            let wait = if device.is_empty() { RETRY } else { 10 * RETRY };
            self.retry.insert(device.to_owned(), now + wait);
            return;
        };
        self.roster.get_or_insert_default();
        self.retry.remove(device);
        self.stages.insert(device.to_owned(), stage);
    }

    fn lower(&mut self, device: &str) {
        if let Some(mut stage) = self.stages.remove(device) {
            drop(stage.stream);
            stage.queue.disconnect();
            for p in stage.waiting.pending {
                p.block.spent(&p.client);
            }
        }
        for ((_, name), listener) in &mut self.listeners {
            if name == device || self.aliases.get(name).is_some_and(|key| key == device) {
                self.retry.insert(name.clone(), Instant::now() + RETRY);
                listener.tell(name, false);
            }
        }
        self.aliases.retain(|_, key| key != device);
    }

    fn take(&mut self, order: Order) {
        match order {
            Order::Sound(client, block) => {
                let pending = Pending {
                    client: client.clone(),
                    block,
                };
                if client.stopped.load(Relaxed) {
                    return;
                }
                let device = pending.block.device.clone();
                let name = &device;
                self.raise(name);
                let listener = self
                    .listeners
                    .entry((client.id, name.clone()))
                    .or_insert_with(|| Listener {
                        client: client.clone(),
                        status: None,
                    });
                let destination = self.aliases.get(name).unwrap_or(name);
                let stage = self.stages.get_mut(destination);
                let ready = stage.is_some();
                if let Some(stage) = stage {
                    stage.used = Instant::now();
                    stage
                        .waiting
                        .place(&mut stage.queue, &stage.pulse, stage.rate, Some(pending));
                } else {
                    pending.block.spent(&client);
                    self.retry
                        .entry(name.clone())
                        .or_insert_with(|| Instant::now() + RETRY);
                }
                listener.tell(name, ready);
            }
            Order::Stop(id) => {
                self.listeners.retain(|(owner, _), _| id != *owner);
                for stage in self.stages.values_mut() {
                    stage
                        .waiting
                        .pending
                        .retain(|pending| pending.client.id != id);
                    stage.queue.stop(id);
                }
            }
            Order::End(done) => {
                for listener in self.listeners.values() {
                    listener.client.stopped.store(true, Relaxed);
                }
                self.listeners.clear();
                let rests = self.stages.values_mut().map(Stage::hush);
                thread::sleep(rests.max().unwrap_or_default().min(ENDING));
                self.stages.clear();
                self.aliases.clear();
                self.roster = None;
                let _ = done.send(());
            }
            Order::Click(sound) => {
                self.raise("");
                let destination = self.aliases.get("").map_or("", String::as_str);
                if let Some(stage) = self.stages.get_mut(destination) {
                    stage.used = Instant::now();
                    stage.queue.click(&sound);
                }
            }
        }
    }

    fn tend(&mut self) -> bool {
        let now = Instant::now();
        let pending: Vec<_> = self
            .listeners
            .iter()
            .filter(|((_, name), listener)| {
                listener.status == Some(false) && self.retry.get(name).is_some_and(|at| now >= *at)
            })
            .map(|((_, name), _)| name.clone())
            .collect();
        for name in pending {
            self.raise(&name);
            if self.stages.contains_key(self.route(&name)) {
                self.retry.remove(&name);
                for ((_, device), listener) in &mut self.listeners {
                    if device == &name {
                        listener.tell(device, true);
                    }
                }
            }
        }
        let mut gone = vec![];
        for (device, stage) in &mut self.stages {
            stage
                .waiting
                .place(&mut stage.queue, &stage.pulse, stage.rate, None);
            stage.pulse.report();
            let wider = stage.pulse.wider.load(Relaxed);
            let narrow = wider > stage.block;
            if narrow {
                self.blocks.insert(device.clone(), wider);
            }
            let deaf = stage.pulse.is_deaf() || narrow;
            let roster = self.roster.as_ref();
            let changed = roster.is_some_and(|roster| {
                roster.changed(device, stage.id.as_ref())
                    || self.aliases.iter().any(|(name, place)| {
                        place == device && roster.changed(name, stage.id.as_ref())
                    })
            });
            if deaf || changed {
                self.retry.insert(device.clone(), Instant::now() + RETRY);
                gone.push(device.clone());
            } else if stage.used.elapsed() > REST {
                self.listeners.retain(|(_, name), _| {
                    name != device && self.aliases.get(name) != Some(device)
                });
                gone.push(device.clone());
            }
        }
        for device in gone {
            self.lower(&device);
        }
        if self.stages.is_empty() {
            self.roster = None;
        }
        Queue::serve(
            Instant::now(),
            self.stages
                .values_mut()
                .map(|s| (&mut s.queue, s.pulse.submitted.load(Acquire))),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cable_clicks_share_the_clock_and_limit_only_after_mixing() {
        let pulse = Arc::new(Pulse::new());
        let (mut queue, sink) = Queue::new(RATE);
        let mut speaker = Speaker {
            sink,
            pulse: pulse.clone(),
            fit: Fit::default(),
            channels: 2,
            rate: RATE,
        };
        for _ in 0..8 {
            queue.click(&[[0.25, -0.25]; 256]);
        }
        let start = Instant::now();
        let stopped = Arc::default();
        let block = Block {
            device: String::new(),
            group: String::new(),
            start,
            end: start + Duration::from_millis(10),
            period: Duration::ZERO,
            speed: 1.,
            samples: vec![[-1.5, 1.5]; 480],
        };
        assert!(queue.send(
            1,
            &stopped,
            &block,
            Clock {
                start: -640.,
                submitted: 0,
                burst: 128
            }
        ));
        let mut samples = [0.; 960];
        crate::tests::allocations::forbid(|| speaker.fill(start, &mut samples));
        assert!(
            samples[..512]
                .as_chunks::<2>()
                .0
                .iter()
                .all(|s| *s == [0.5, -0.5])
        );
        assert!(
            samples[512..]
                .as_chunks::<2>()
                .0
                .iter()
                .all(|s| *s == [-1., 1.])
        );
        assert_eq!(pulse.frame(start, RATE).round() as usize, 480);
        queue.click(&[[0.5; 2]; 16]);
        crate::tests::allocations::forbid(|| {
            speaker.fill(start + Duration::from_millis(10), &mut samples)
        });
    }
}
