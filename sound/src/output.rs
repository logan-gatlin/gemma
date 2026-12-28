use super::{
    Block, RATE, Sample,
    audio::Client,
    devices::{Roster, ends, output, output_plans},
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
    Retry(Arc<Client>, String),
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

pub fn retry(client: Arc<Client>, device: String) {
    let _ = HOUSE.send(Order::Retry(client, device));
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
        let width = (channels / 2).clamp(1, 32);
        let mut block = [[0.; 2]; BLOCK * 32];
        for part in out.chunks_mut(BLOCK * channels) {
            let n = part.len() / channels;
            let block = &mut block[..n * width];
            block.fill([0.; 2]);
            self.sink.mix(from, block, width);
            from += n as u64;
            for (frame, pairs) in part
                .chunks_exact_mut(channels)
                .zip(block.chunks_exact_mut(width))
            {
                if channels == 1 {
                    pairs[0][0] = 0.5 * (pairs[0][0] + pairs[0][1]);
                }
                for (i, sample) in frame.iter_mut().enumerate() {
                    let value = pairs
                        .as_flattened()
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
    mut speaker: Speaker,
) -> Result<Stream, Error> {
    let faults = speaker.pulse.clone();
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
    fn place(&self, queue: &mut Queue, clock: Clock) {
        let client = &self.client;
        if client.stopped.load(Relaxed) {
            return;
        }
        queue
            .clients
            .entry(client.id)
            .or_insert_with(|| client.clone());
        let Block { device, group, .. } = &self.block;
        if !queue.send(client.id, &client.stopped, &self.block, clock) {
            client.lost(device, group, self.block.frames() as u64);
        }
    }
}

#[derive(Default)]
struct Waiting {
    pending: Vec<Pending>,
    clock: Option<(Instant, Clock)>,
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
            let at = pending.block.start;
            let clock = match self.clock {
                Some((start, clock)) if start == at => clock,
                _ => Clock {
                    submitted: pulse.submitted.load(Acquire),
                    start: pulse.frame(at, rate),
                    burst: pulse.asked.load(Relaxed),
                },
            };
            self.clock = Some((at, clock));
            pending.place(queue, clock);
        }
    }
}

enum Playback {
    Native {
        _stream: Stream,
    },
    #[cfg(target_os = "linux")]
    Pulse {
        _stream: pulseaudio::PlaybackStream,
    },
}

#[cfg(target_os = "linux")]
mod pulse;

#[cfg(target_os = "linux")]
static DIRECT: std::sync::Mutex<BTreeMap<String, u16>> = std::sync::Mutex::new(BTreeMap::new());

#[cfg(target_os = "linux")]
pub fn in_use(endpoint: &str) -> Option<u16> {
    DIRECT.lock().ok()?.get(endpoint).copied()
}

impl Playback {
    fn start(
        device: &Device,
        format: SampleFormat,
        config: StreamConfig,
        speaker: Speaker,
        pinned: bool,
    ) -> Result<Self, Error> {
        #[cfg(target_os = "linux")]
        if (pinned || config.channels > 2)
            && let Ok(id) = device.id()
            && id.host() == cpal::HostId::PulseAudio
            && let cpal::BufferSize::Fixed(block) = config.buffer_size
        {
            return pulse::start(id.id(), speaker, block)
                .ok_or_else(|| ErrorKind::UnsupportedConfig.into());
        }
        #[cfg(not(target_os = "linux"))]
        let _ = pinned;
        let stream = match format {
            SampleFormat::I16 => build::<i16>(device, config, speaker),
            SampleFormat::I24 => build::<cpal::I24>(device, config, speaker),
            SampleFormat::I32 => build::<i32>(device, config, speaker),
            SampleFormat::U16 => build::<u16>(device, config, speaker),
            SampleFormat::F32 => build::<f32>(device, config, speaker),
            SampleFormat::F64 => build::<f64>(device, config, speaker),
            _ => return Err(ErrorKind::UnsupportedConfig.into()),
        };
        Ok(Self::Native { _stream: stream? })
    }
}

struct Stage {
    channels: u16,
    advertised: u16,
    waiting: Waiting,
    id: Option<DeviceId>,
    queue: Queue,
    pulse: Arc<Pulse>,
    rate: u32,
    block: u32,
    used: Instant,
    stream: Playback,
}

impl Stage {
    fn open(name: &str, device: Device, block: Option<u32>) -> Result<Self, String> {
        let quick = name.is_empty() || !cfg!(target_os = "linux");
        let usual = || if quick && hurries() { QUICK } else { CALM };
        let block = block.unwrap_or_else(usual);
        let id = device.id().ok();
        #[cfg(target_os = "linux")]
        let device = super::devices::playback(name, device);
        let plans = output_plans(&device, block).map_err(|e| e.to_string())?;
        let mut issue = "This sound output offered no usable sample rate".to_owned();
        if let Some((_, plan)) = plans.candidates.first() {
            issue = format!(
                "Could not open {} outputs at {} Hz",
                plan.channels, plan.sample_rate
            );
        }
        for (format, config) in plans.candidates {
            let rate = config.sample_rate;
            let channels = config.channels;
            let (queue, sink) = Queue::new(rate, channels);
            let pulse = Arc::new(Pulse::new());
            let speaker = Speaker {
                sink,
                pulse: pulse.clone(),
                fit: Fit::default(),
                channels: usize::from(channels),
                rate,
            };
            let stream =
                match Playback::start(&device, format, config, speaker, name.contains('\0')) {
                    Ok(stream) => stream,
                    Err(e)
                        if matches!(
                            e.kind(),
                            ErrorKind::DeviceBusy | ErrorKind::PermissionDenied
                        ) =>
                    {
                        return Err(e.to_string());
                    }
                    Err(_) => continue,
                };
            return Ok(Self {
                advertised: plans.channels,
                id,
                channels,
                waiting: Waiting::default(),
                queue,
                pulse,
                rate,
                block,
                used: Instant::now(),
                stream,
            });
        }
        Err(issue)
    }

    fn hush(&mut self) -> Duration {
        let frames = 3 * self.pulse.asked.load(Relaxed) + self.rate / 500;
        Duration::from_secs_f64(f64::from(frames) / f64::from(self.rate))
    }
}

struct Listener {
    client: Arc<Client>,
    used: Instant,
    status: Option<Result<u16, String>>,
}

impl Listener {
    fn tell(&mut self, device: &str, status: Result<u16, String>) {
        if self.status.as_ref() != Some(&status) {
            self.client.tell(device, status.clone());
            self.status = Some(status);
        }
    }
}

const MISSING: &str = "This sound output is unavailable";

struct House {
    listeners: BTreeMap<(u64, String), Listener>,
    stages: BTreeMap<String, Stage>,
    aliases: BTreeMap<String, (String, Instant)>,
    retry: BTreeMap<String, (Instant, String)>,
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

    fn raise(&mut self, device: &str) {
        let now = Instant::now();
        if self.aliases.contains_key(device)
            || self.retry.get(device).is_some_and(|(at, _)| now < *at)
        {
            return;
        }
        let actual = output(device);
        let key = actual
            .as_ref()
            .and_then(|d| d.id().ok())
            .map_or_else(|| format!("\0{device}"), |id| id.to_string());
        if !self.stages.contains_key(&key) {
            let block = self.blocks.get(&key).copied();
            let stage = match actual
                .ok_or_else(|| MISSING.to_owned())
                .and_then(|d| Stage::open(device, d, block))
            {
                Ok(stage) => stage,
                Err(issue) => {
                    let wait = if device.is_empty() { RETRY } else { 10 * RETRY };
                    self.retry.insert(device.to_owned(), (now + wait, issue));
                    return;
                }
            };
            self.roster.get_or_insert_default();
            self.stages.insert(key.clone(), stage);
        }
        self.retry.remove(device);
        #[cfg(target_os = "linux")]
        if let Some((_, endpoint)) = device.split_once('\0')
            && endpoint.starts_with("hw:CARD=")
            && let Ok(mut used) = DIRECT.lock()
        {
            used.insert(endpoint.to_owned(), self.stages[&key].channels);
        }
        self.aliases.insert(device.to_owned(), (key, now));
    }

    fn detach(&mut self, name: &str) {
        let Some((key, _)) = self.aliases.remove(name) else {
            return;
        };
        #[cfg(target_os = "linux")]
        if let Some((_, endpoint)) = name.split_once('\0')
            && let Ok(mut used) = DIRECT.lock()
        {
            used.remove(endpoint);
        }
        if self.aliases.values().any(|(other, _)| other == &key) {
            let stage = self.stages.get_mut(&key).unwrap();
            stage.queue.forget(name);
            stage.waiting.pending.retain(|p| p.block.device != name);
        } else if let Some(mut stage) = self.stages.remove(&key) {
            drop(stage.stream);
            stage.queue.disconnect();
            for p in stage.waiting.pending {
                p.block.spent(&p.client);
            }
        }
        for ((_, device), listener) in &mut self.listeners {
            if device == name {
                self.retry
                    .insert(name.to_owned(), (Instant::now() + RETRY, MISSING.into()));
                listener.tell(name, Err(MISSING.into()));
            }
        }
    }

    fn request(&mut self, client: &Arc<Client>, name: &str) -> Option<&mut Stage> {
        if client.stopped.load(Relaxed) {
            return None;
        }
        self.raise(name);
        let now = Instant::now();
        let listener = self
            .listeners
            .entry((client.id, name.to_owned()))
            .or_insert_with(|| Listener {
                client: client.clone(),
                used: now,
                status: None,
            });
        listener.used = now;
        if let Some((key, _)) = self.aliases.get(name) {
            let stage = self.stages.get_mut(key).unwrap();
            stage.used = now;
            listener.tell(name, Ok(stage.channels));
            Some(stage)
        } else {
            listener.tell(name, Err(self.retry[name].1.clone()));
            None
        }
    }

    fn take(&mut self, order: Order) {
        match order {
            Order::Retry(client, device) => {
                self.request(&client, &device);
            }
            Order::Sound(client, block) => {
                let pending = Pending { client, block };
                let device = &pending.block.device;
                if let Some(stage) = self.request(&pending.client, device) {
                    if stage.channels == 1 && device.contains('\0') {
                        return;
                    }
                    stage
                        .waiting
                        .place(&mut stage.queue, &stage.pulse, stage.rate, Some(pending));
                } else {
                    pending.block.spent(&pending.client);
                }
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
                #[cfg(target_os = "linux")]
                if let Ok(mut used) = DIRECT.lock() {
                    used.clear();
                }
                self.aliases.clear();
                self.retry.clear();
                self.roster = None;
                let _ = done.send(());
            }
            Order::Click(sound) => {
                self.raise("");
                if let Some(stage) = self
                    .aliases
                    .get("")
                    .and_then(|(key, _)| self.stages.get_mut(key))
                {
                    stage.used = Instant::now();
                    stage.queue.click(&sound);
                }
            }
        }
    }

    fn tend(&mut self) -> bool {
        let now = Instant::now();
        self.listeners
            .retain(|_, listener| now.duration_since(listener.used) <= REST);
        self.retry.retain(|_, (at, _)| *at > now);
        let mut gone = vec![];
        for (device, stage) in &mut self.stages {
            stage
                .waiting
                .place(&mut stage.queue, &stage.pulse, stage.rate, None);
            stage.pulse.report();
            let wider = stage.pulse.wider.load(Relaxed);
            let narrow = wider > stage.block && matches!(stage.stream, Playback::Native { .. });
            if narrow {
                self.blocks.insert(device.clone(), wider);
            }
            let deaf = stage.pulse.is_deaf() || narrow;
            let idle = stage.used.elapsed() > REST;
            for (name, (key, since)) in &self.aliases {
                if key == device
                    && (idle
                        || deaf
                        || self.roster.as_ref().is_some_and(|roster| {
                            roster.changed(name, stage.id.as_ref(), stage.advertised, *since)
                        }))
                {
                    gone.push(name.clone());
                }
            }
        }
        for name in gone {
            self.detach(&name);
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
    fn every_socket_keeps_its_sample_through_loops_wraps_and_reconnects() {
        let client = Arc::new(Client::new(1, false));
        let start = Instant::now();
        let at = |n: usize| start + Duration::from_secs_f64(n as f64 / f64::from(RATE));
        let level = |channel: usize| (channel + 1) as f32 / 64.;
        let cycle = 17_117;
        for (channels, pairs) in [(64, u32::MAX), (16, 0b1010_0100), (64, u32::MAX)] {
            let pulse = Arc::new(Pulse::new());
            let (mut queue, sink) = Queue::new(RATE, channels as u16);
            queue.clients.insert(client.id, client.clone());
            let mut speaker = Speaker {
                sink,
                pulse,
                fit: Fit::default(),
                channels,
                rate: RATE,
            };
            let mut sent = 0;
            let mut out = vec![f32::NAN; 257 * channels];
            for from in (0..cycle * 3).step_by(257) {
                while sent < from + 1500 {
                    let mut samples = vec![];
                    for pair in 0..channels / 2 {
                        if pairs & (1 << pair) == 0 {
                            continue;
                        }
                        for n in sent..sent + 731 {
                            samples.push(if n % cycle == 128 {
                                [level(2 * pair), level(2 * pair + 1)]
                            } else {
                                [0.; 2]
                            });
                        }
                    }
                    let block = Block {
                        pairs,
                        samples,
                        device: "desk".into(),
                        group: String::new(),
                        start: at(sent),
                        end: at(sent + 731),
                        period: Duration::ZERO,
                        speed: 1.,
                    };
                    assert!(queue.send(
                        client.id,
                        &client.stopped,
                        &block,
                        Clock {
                            start: sent as f64,
                            submitted: from as u64,
                            burst: 257,
                        }
                    ));
                    sent += 731;
                }
                queue.tend(at(from), from as u64);
                crate::tests::allocations::forbid(|| speaker.fill(at(from + 257), &mut out));
                for (i, frame) in out.chunks_exact(channels).enumerate() {
                    for (channel, sample) in frame.iter().enumerate() {
                        let plays =
                            (from + i) % cycle == 640 + 128 && pairs & (1 << (channel / 2)) != 0;
                        assert_eq!(
                            *sample,
                            if plays { level(channel) } else { 0. },
                            "sample {}, channel {}",
                            from + i,
                            channel + 1
                        );
                    }
                }
            }
            queue.disconnect();
        }
    }

    #[test]
    fn cable_clicks_share_the_clock_and_limit_only_after_mixing() {
        let pulse = Arc::new(Pulse::new());
        let (mut queue, sink) = Queue::new(RATE, 2);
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
            pairs: 1,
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
