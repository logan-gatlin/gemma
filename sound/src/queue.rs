use super::{
    Block, RATE, Sample,
    audio::Client,
    tempo::{self, Rate, Tempo},
};
use gemma_shared::profiler;
use rtrb::{Consumer, Producer, RingBuffer};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    sync::{
        Arc,
        atomic::{
            AtomicBool, AtomicU64,
            Ordering::{Acquire, Relaxed, Release},
        },
    },
    time::{Duration, Instant},
};

pub const RESERVE: f64 = 640. / RATE as f64;
const CONVERSION: f64 = 0.004;
const RING: usize = 1 << 15;
const MOST: usize = 128;
const BUDGET: usize = 1 << 22;
const SHOTS: usize = 8;
const RISE: u64 = 1 << 63;
const COUNTERS: [&str; 5] = [
    "sound: queued frames",
    "sound: spent frames",
    "sound: missing frames",
    "sound: recovered frames",
    "sound: overflow frames",
];

fn count(name: &str, device: &str, group: &str, n: u64) {
    if n != 0 && profiler::recording().is_some() {
        profiler::count(name, n);
        profiler::count(format!("{name} [{device}/{group}]"), n);
    }
}

fn lost(client: Option<&Client>, device: &str, group: &str, n: u64) {
    if n == 0 || client.is_some_and(|c| c.stopped.load(Relaxed)) {
        return;
    }
    count(COUNTERS[1], device, group, n);
    if let Some(client) = client {
        client.lost(device, group, n);
    }
}

impl Block {
    pub(crate) fn spent(&self, client: &Client) {
        lost(
            Some(client),
            &self.device,
            &self.group,
            self.samples.len() as u64,
        );
    }
}

pub struct Clock {
    pub start: f64,
    pub submitted: u64,
    pub burst: u32,
}

#[derive(Default)]
struct Frame {
    at: u64,
    sample: Sample,
}

type Counts = [AtomicU64; 5];

struct Span {
    from: f64,
    step: f64,
    frames: u64,
}

impl Span {
    fn left(&self, through: u64) -> u64 {
        self.frames
            .saturating_sub(((through as f64 - self.from) * self.step).round() as u64)
    }
}

struct Reader {
    through: Arc<AtomicU64>,
    generation: u64,
    input: Consumer<Frame>,
    counts: Arc<Counts>,
    stopped: Arc<AtomicBool>,
    end: u64,
    shift: u64,
    rising: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Cover {
    Empty,
    Rise,
    Sound,
}

impl Reader {
    fn mix(&mut self, from: u64, out: &mut [Sample], cover: &mut [Cover], fade: u64, free: u64) {
        let n = self.input.slots();
        let chunk = self.input.read_chunk(n).unwrap();
        let (mut frames, mut rest) = chunk.as_slices();
        let (mut missing, mut recovered) = (0, 0);
        let mut through = 0;
        for (i, (sample, mark)) in out.iter_mut().zip(cover).enumerate() {
            let Some(frame) = frames.first() else { break };
            let at = from + i as u64;
            let scheduled = frame.at & !RISE;
            if !self.rising && self.shift != 0 && scheduled + self.shift > self.end {
                self.shift = 0;
            }
            if !self.rising && (frame.at & RISE != 0 || scheduled + self.shift < at) {
                self.rising = true;
                let ready = at.max(if self.end == 0 { free } else { self.end + fade }) + fade;
                self.shift = ready.saturating_sub(scheduled).max(self.shift);
            }
            let due = scheduled + self.shift;
            if at < due {
                if self.rising && due - at <= fade {
                    recovered += 1;
                    if *mark != Cover::Sound {
                        let gain = (fade + 1 - (due - at)) as f32 / (fade + 1) as f32;
                        sample[0] += frame.sample[0] * gain;
                        sample[1] += frame.sample[1] * gain;
                        *mark = Cover::Rise;
                    }
                }
                continue;
            }
            if self.end != 0 && self.rising {
                missing += at - self.end;
            }
            if *mark == Cover::Rise {
                *sample = [0.; 2];
            }
            *mark = Cover::Sound;
            self.rising = false;
            self.end = at + 1;
            through = scheduled + 1;
            sample[0] += frame.sample[0];
            sample[1] += frame.sample[1];
            frames = &frames[1..];
            if frames.is_empty() {
                frames = std::mem::take(&mut rest);
            }
        }
        if through != 0 {
            self.through.store(through, Release);
        }
        let read = n - frames.len() - rest.len();
        chunk.commit(read);
        for (i, count) in [(2, missing), (3, recovered)] {
            if count > 0 {
                self.counts[i].fetch_add(count, Relaxed);
            }
        }
    }
}

struct Click {
    sound: Vec<Sample>,
    at: usize,
}

pub struct Sink {
    epoch: Arc<AtomicU64>,
    burst: Arc<AtomicU64>,
    tracks: Vec<Reader>,
    added: Consumer<Option<Reader>>,
    retired: Producer<Option<Reader>>,
    clicks: [Option<Click>; SHOTS],
    take: Consumer<Option<Click>>,
    back: Producer<Option<Click>>,
    next: usize,
    fade: u64,
    end: u64,
    last: Sample,
}

impl Sink {
    pub fn observe(&self, frames: usize, reset: u64) {
        self.burst.fetch_max(frames as u64, Relaxed);
        if reset != 0 {
            self.epoch.store(reset, Release);
        }
    }
    pub fn mix(&mut self, mut from: u64, out: &mut [Sample]) {
        if out.len() as u64 > self.burst.load(Relaxed) {
            self.observe(out.len(), 0);
        }
        let epoch = self.epoch.load(Relaxed);
        while self.tracks.len() < MOST {
            let Ok(Some(reader)) = self.added.pop() else {
                break;
            };
            self.tracks.push(reader);
        }
        let retired = self.tracks.extract_if(.., |r| {
            r.generation != epoch || r.input.is_abandoned() || r.stopped.load(Relaxed)
        });
        for reader in retired.take(self.retired.slots()) {
            let _ = self.retired.push(Some(reader));
        }
        for part in out.chunks_mut(512) {
            let mut cover = [Cover::Empty; 512];
            let free = if self.end == 0 {
                0
            } else {
                self.end + self.fade
            };
            for reader in &mut self.tracks {
                reader.mix(from, part, &mut cover[..part.len()], self.fade, free);
            }
            for (sample, mark) in part.iter_mut().zip(cover) {
                if mark != Cover::Empty {
                    self.last = *sample;
                    self.end = from + 1;
                } else if self.end != 0 && from < self.end + self.fade {
                    let gain = (self.end + self.fade - from) as f32 / (self.fade + 1) as f32;
                    *sample = self.last.map(|v| v * gain);
                }
                from += 1;
            }
        }
        while self.back.slots() > 0 {
            let Ok(sound) = self.take.pop() else { break };
            let old = std::mem::replace(&mut self.clicks[self.next], sound);
            let _ = self.back.push(old);
            self.next = (self.next + 1) % SHOTS;
        }
        for shot in self.clicks.iter_mut().flatten() {
            for (sample, click) in out.iter_mut().zip(&shot.sound[shot.at..]) {
                sample[0] += click[0];
                sample[1] += click[1];
                shot.at += 1;
            }
        }
    }
}

enum Work {
    Finish(f64, f64, i64),
    Play(Option<(i64, bool)>, f64, f64, Vec<Sample>),
}

struct Track {
    work: VecDeque<Work>,
    pending_input: usize,
    through: Arc<AtomicU64>,
    spans: VecDeque<Span>,
    output: Option<Producer<Frame>>,
    stopped: Arc<AtomicBool>,
    waiting: VecDeque<Frame>,
    capacity: usize,
    counts: Arc<Counts>,
    tempo: Tempo,
    convert: Rate,
    speed: f64,
    step: f64,
    due: f64,
    offset: f64,
    cursor: i64,
    rise: bool,
    drift: f64,
    phase: f64,
    settling: Instant,
    until: Instant,
    period: Duration,
    closed: bool,
    deadline: Instant,
}

impl Track {
    fn buffered(&self) -> usize {
        self.waiting.len() + self.output.as_ref().map_or(0, |out| RING - out.slots())
    }

    fn connect(
        &mut self,
        added: &mut Producer<Option<Reader>>,
        active: &mut usize,
        generation: u64,
    ) {
        if self.output.is_none() && *active < MOST && added.slots() > 0 {
            let (output, input) = RingBuffer::new(RING);
            let reader = Reader {
                through: self.through.clone(),
                input,
                counts: self.counts.clone(),
                stopped: self.stopped.clone(),
                generation,
                end: 0,
                shift: 0,
                rising: false,
            };
            let _ = added.push(Some(reader));
            self.output = Some(output);
            *active += 1;
        }
        if let Some(out) = &mut self.output {
            let n = self.waiting.len().min(out.slots());
            for frame in self.waiting.drain(..n) {
                let _ = out.push(frame);
            }
            if self.waiting.is_empty() && self.waiting.capacity() > RING {
                self.waiting = VecDeque::new();
            }
        }
    }

    fn feed(&mut self, input: &[Sample], speed: f64, step: f64, until: Option<i64>) {
        let mut work = vec![];
        let mut end = until.is_some();
        let sound = if speed == 1. {
            input
        } else {
            if let Some(limit) = until {
                end = self.tempo.finish(speed, &mut work);
                if !end {
                    self.work.push_front(Work::Finish(speed, step, limit));
                }
            } else {
                self.tempo.process(input, speed, false, &mut work);
            }
            &work
        };
        let start = self.cursor;
        self.convert.process(sound, step, end, |sample| {
            if until.is_some_and(|limit| self.cursor >= limit) {
                return;
            }
            let at = self.cursor as u64 | if self.rise { RISE } else { 0 };
            self.rise = false;
            let frame = Frame { at, sample };
            self.cursor += 1;
            if self.waiting.is_empty()
                && let Some(output) = &mut self.output
                && output.slots() > 0
            {
                let _ = output.push(frame);
            } else {
                self.waiting.push_back(frame);
            }
        });
        if self.cursor != start {
            self.counts[0].fetch_add((self.cursor - start) as u64, Relaxed);
        }
        if end {
            self.tempo = Tempo::default();
            self.convert = Rate::default();
        }
    }

    fn advance(&mut self) {
        match self.work.pop_front().unwrap() {
            Work::Finish(speed, step, limit) => self.feed(&[], speed, step, Some(limit)),
            Work::Play(at, speed, step, samples) => {
                self.pending_input -= samples.len();
                if let Some(at) = at {
                    (self.cursor, self.rise) = at;
                }
                self.feed(&samples, speed, step, None);
            }
        }
    }

    fn finish(&mut self, last: bool) {
        if self.pending() {
            let limit = if last {
                i64::MAX
            } else {
                self.due.round() as i64
            };
            self.work
                .push_back(Work::Finish(self.speed, self.step, limit));
        } else {
            self.convert = Rate::default();
            self.tempo = Tempo::default();
        }
        self.closed = true;
    }

    fn put(&mut self, block: &Block, skip: usize, clock: Clock, rate: u32, restart: bool) {
        let reserve = block.period.as_secs_f64()
            + RESERVE
            + tempo::delay(block.speed) / f64::from(RATE)
            + if rate == RATE { 0. } else { CONVERSION };
        let rate = f64::from(rate);
        let goal = clock.start + reserve * rate;
        let first = self.cursor == i64::MIN;
        let rest = block.start.saturating_duration_since(self.until).as_nanos() > 1;
        let mut start = None;
        let late = (if first || rest { goal } else { self.due }).round() < clock.submitted as f64;
        if first || self.closed || rest || restart || late {
            let rise = restart || late || self.closed && !rest;
            if !first && !self.closed {
                self.finish(false);
            }
            let gap = if rise { (rate / 500.) as i64 } else { 0 };
            let after = if first {
                0
            } else {
                self.due.round() as i64 + 2 * gap
            };
            self.due = goal.max(after.max(clock.submitted as i64 + gap) as f64);
            self.offset = self.due - self.due.round();
            start = Some((self.due.round() as i64, rise));
            self.phase = goal - self.due;
            self.drift = 0.;
            self.settling = block.start + Duration::from_millis(50);
            self.speed = block.speed;
            self.period = block.period;
        } else {
            if block.start < self.settling {
                self.phase = self.phase.max(goal - self.due);
            }
            self.drift += (goal - self.due - self.phase - self.drift) * 0.02;
        }
        let bend = if self.drift.abs() > rate * 0.001 {
            (self.drift / rate / 2.).clamp(-0.002, 0.002)
        } else {
            0.
        };
        self.step = f64::from(RATE) / rate / (1. + bend);
        self.until = block.end;
        self.deadline = block.end + Duration::from_secs_f64((reserve - self.phase / rate).max(0.));
        self.closed = false;
        let input = &block.samples[skip..];
        self.spans.push_back(Span {
            from: self.due - self.offset,
            step: self.speed * self.step,
            frames: input.len() as u64,
        });
        self.due += input.len() as f64 / self.speed / self.step;
        let chunk = if self.speed == 1. && self.step == 1. && self.work.is_empty() {
            input.len()
        } else {
            (1024. * self.speed) as usize
        };
        for (i, part) in input.chunks(chunk).enumerate() {
            if self.work.is_empty() && i == 0 {
                if let Some(at) = start.take() {
                    (self.cursor, self.rise) = at;
                }
                self.feed(part, self.speed, self.step, None);
            } else {
                self.pending_input += part.len();
                self.work.push_back(Work::Play(
                    start.take(),
                    self.speed,
                    self.step,
                    part.to_vec(),
                ));
            }
        }
    }

    fn pending(&self) -> bool {
        !self.work.is_empty() || !self.closed && self.cursor < self.due.round() as i64
    }

    fn next(&self) -> i64 {
        match self.work.front() {
            Some(Work::Play(Some((at, _)), ..)) => *at,
            _ => self.cursor,
        }
    }

    fn report(&self, device: &str, group: &str) {
        for (name, counter) in COUNTERS.iter().zip(self.counts.iter()) {
            count(name, device, group, counter.swap(0, Relaxed));
        }
    }
}

pub struct Queue {
    pub clients: BTreeMap<u64, Arc<Client>>,
    names: BTreeSet<String>,
    active: usize,
    serviced: Option<(u64, Instant)>,
    epoch: Arc<AtomicU64>,
    generation: u64,
    burst: Arc<AtomicU64>,
    rate: u32,
    tracks: BTreeMap<(u64, String, String), Track>,
    added: Producer<Option<Reader>>,
    retired: Consumer<Option<Reader>>,
    clicks: Producer<Option<Click>>,
    back: Consumer<Option<Click>>,
    held: usize,
}

impl Queue {
    pub fn new(rate: u32) -> (Self, Sink) {
        let (added, incoming) = RingBuffer::new(MOST);
        let (retire, retired) = RingBuffer::new(MOST);
        let (clicks, take) = RingBuffer::new(SHOTS);
        let (give, back) = RingBuffer::new(SHOTS);
        let epoch = Arc::<AtomicU64>::default();
        let burst = Arc::<AtomicU64>::default();
        let queue = Self {
            clients: BTreeMap::new(),
            names: BTreeSet::new(),
            epoch: epoch.clone(),
            generation: 0,
            burst: burst.clone(),
            active: 0,
            serviced: None,
            rate,
            tracks: BTreeMap::new(),
            added,
            retired,
            clicks,
            back,
            held: 0,
        };
        let sink = Sink {
            epoch,
            burst,
            tracks: Vec::with_capacity(MOST),
            added: incoming,
            retired: retire,
            clicks: Default::default(),
            take,
            back: give,
            next: 0,
            fade: u64::from((rate / 500).max(1)),
            last: [0.; 2],
            end: 0,
        };
        (queue, sink)
    }

    pub fn click(&mut self, input: &[Sample]) {
        while self.back.pop().is_ok() {}
        let mut sound = vec![];
        Rate::default().process(input, f64::from(RATE) / f64::from(self.rate), true, |s| {
            sound.push(s)
        });
        let _ = self.clicks.push(Some(Click { sound, at: 0 }));
    }

    pub fn send(
        &mut self,
        owner: u64,
        stopped: &Arc<AtomicBool>,
        block: &Block,
        mut clock: Clock,
    ) -> bool {
        self.sync();
        let rate = f64::from(self.rate);
        let step = f64::from(RATE) * block.speed / rate;
        let skip = if self.generation == 0 {
            0
        } else {
            (((self.generation as f64 - clock.start) * step).round() as usize)
                .min(block.samples.len())
        };
        if skip == block.samples.len() {
            lost(
                self.clients.get(&owner).map(AsRef::as_ref),
                &block.device,
                &block.group,
                skip as u64,
            );
            return true;
        }
        clock.start += skip as f64 / step;
        self.burst.fetch_max(u64::from(clock.burst), Relaxed);
        let key = (owner, block.device.clone(), block.group.clone());
        let incoming = block.samples.len() - skip;
        let existing = self.tracks.get(&key);
        let room = existing.map_or(0, |track| track.capacity);
        let buffered = existing.map_or(0, |track| {
            track.buffered() + track.pending_input + track.work.len() * 4
        });
        let size = RING.max(incoming + buffered);
        let new = existing.is_none();
        if new && (self.tracks.len() == MOST || size > BUDGET - self.held) {
            self.release(clock.submitted);
        }
        if size > BUDGET - self.held + room || new && self.tracks.len() == MOST {
            profiler::count(COUNTERS[4], block.samples.len() as u64);
            return false;
        }
        if skip > 0 {
            lost(
                self.clients.get(&owner).map(AsRef::as_ref),
                &block.device,
                &block.group,
                skip as u64,
            );
        }
        if new {
            self.names.insert(block.device.clone());
        }
        let restart = self
            .clients
            .get(&owner)
            .is_some_and(|client| client.begin(block));
        let track = self.tracks.entry(key).or_insert_with(|| Track {
            work: VecDeque::new(),
            pending_input: 0,
            through: Arc::default(),
            spans: VecDeque::new(),
            output: None,
            stopped: stopped.clone(),
            waiting: VecDeque::new(),
            capacity: 0,
            counts: Arc::default(),
            tempo: Tempo::default(),
            convert: Rate::default(),
            speed: block.speed,
            step: 1.,
            due: 0.,
            offset: 0.,
            cursor: i64::MIN,
            rise: false,
            drift: 0.,
            phase: 0.,
            settling: block.start,
            until: block.start,
            period: block.period,
            closed: false,
            deadline: block.end,
        });
        self.held = self.held - room + size;
        track.capacity = size;
        track.connect(&mut self.added, &mut self.active, self.generation);
        track.put(block, skip, clock, self.rate, restart);
        true
    }

    pub fn stop(&mut self, id: u64) {
        self.clients.remove(&id);
        self.tracks.retain(|(owner, device, group), track| {
            if *owner == id {
                self.held -= track.capacity;
                track.report(device, group);
            }
            *owner != id
        });
    }

    pub fn disconnect(&mut self) {
        for ((owner, device, group), track) in &self.tracks {
            if !track.stopped.load(Relaxed) {
                let through = track.through.load(Acquire);
                let n = track.spans.iter().map(|span| span.left(through)).sum();
                lost(self.clients.get(owner).map(AsRef::as_ref), device, group, n);
            }
            track.report(device, group);
        }
        for client in self.clients.values() {
            for name in &self.names {
                client.reset(name);
            }
        }
        self.tracks.clear();
        self.held = 0;
    }

    fn sync(&mut self) {
        let generation = self.epoch.load(Acquire);
        if generation != self.generation {
            self.generation = generation;
            self.disconnect();
        }
        while self.retired.pop().is_ok() {
            self.active -= 1;
        }
    }

    pub fn pending(&self) -> bool {
        self.tracks
            .values()
            .any(|track| track.output.is_none() || !track.waiting.is_empty() || track.pending())
    }

    #[cfg(test)]
    pub fn tend(&mut self, now: Instant, submitted: u64) {
        while Self::serve(now, [(&mut *self, submitted)]) {
            self.serviced = None;
        }
    }

    pub fn serve<'a>(now: Instant, queues: impl IntoIterator<Item = (&'a mut Self, u64)>) -> bool {
        let began = Instant::now();
        let mut ready = Vec::new();
        for (queue, submitted) in queues {
            queue.sync();
            if queue
                .serviced
                .is_some_and(|(at, time)| at == submitted && now < time)
            {
                continue;
            }
            queue.serviced = Some((submitted, now + Duration::from_micros(500)));
            while queue.back.pop().is_ok() {}
            queue.release(submitted);
            let horizon = (submitted + queue.burst.load(Relaxed)) as i64;
            let last = queue.tracks.values().map(|track| track.until).max();
            for track in queue.tracks.values_mut() {
                if track.output.is_none() || !track.waiting.is_empty() {
                    track.connect(&mut queue.added, &mut queue.active, queue.generation);
                }
                if !track.closed
                    && track.pending()
                    && now.saturating_duration_since(track.until).as_secs_f64()
                        >= track.period.as_secs_f64() + RESERVE
                {
                    track.finish(Some(track.until) == last);
                }
                if !track.work.is_empty() && track.waiting.is_empty() {
                    let horizon = if now >= track.deadline {
                        horizon.max(track.due.ceil() as i64)
                    } else {
                        horizon
                    };
                    ready.push((track, horizon, i64::from(queue.rate)));
                }
            }
        }
        while let Some((index, slack)) = ready
            .iter()
            .enumerate()
            .map(|(i, (t, horizon, rate))| (i, (t.next() - horizon) * 1_000_000 / rate))
            .min_by_key(|entry| entry.1)
        {
            if slack > 20000 {
                break;
            }
            let track = &mut *ready[index].0;
            track.advance();
            if track.work.is_empty() || !track.waiting.is_empty() {
                ready.swap_remove(index);
            }
            if began.elapsed() >= Duration::from_millis(1) {
                return true;
            }
        }
        false
    }

    fn release(&mut self, submitted: u64) {
        self.tracks.retain(|(_, device, group), track| {
            track.report(device, group);
            let through = track.through.load(Acquire);
            while track
                .spans
                .front()
                .is_some_and(|span| span.left(through) == 0)
            {
                track.spans.pop_front();
            }
            if track.cursor as u64 <= submitted && !track.pending() && track.buffered() == 0 {
                self.held -= track.capacity;
                return false;
            }
            true
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::allocations::forbid;

    fn block(base: Instant, group: &str, offset: usize, samples: Vec<Sample>) -> Block {
        let when = |n| base + Duration::from_secs_f64(n as f64 / f64::from(RATE));
        Block {
            device: String::new(),
            group: group.into(),
            start: when(offset),
            end: when(offset + samples.len()),
            speed: 1.,
            period: Duration::ZERO,
            samples,
        }
    }

    #[test]
    fn both_ears_follow_the_same_cursor_through_wraps_and_rate_changes() {
        let stop = Arc::default();
        let base = Instant::now();
        let input: Vec<_> = (0..192_000)
            .map(|i| [(i % 4096) as f32 / 4096., -(i as f32) / 200_000.])
            .collect();
        for rate in [44_100, 48_000, 96_000] {
            let (mut queue, mut sink) = Queue::new(rate);
            let ratio = f64::from(rate) / f64::from(RATE);
            let mut expected = vec![];
            Rate::default().process(&input, 1. / ratio, false, |s| expected.push(s));
            let mut sizes = [1, 367, 368, 400, 2400, 151].into_iter().cycle();
            let mut sent = 0;
            let mut read = 0;
            for n in [0, 1, 128, 256, 479, 1024].into_iter().cycle() {
                while sent < input.len() && sent as f64 * ratio < (read + n + 2048) as f64 {
                    let end = input.len().min(sent + sizes.next().unwrap());
                    let b = block(base, "", sent, input[sent..end].to_vec());
                    let clock = Clock {
                        start: (sent as f64 - 640.) * ratio
                            - if rate == RATE {
                                0.
                            } else {
                                CONVERSION * f64::from(rate)
                            },
                        submitted: read as u64,
                        burst: 1024,
                    };
                    assert!(queue.send(1, &stop, &b, clock));
                    sent = end;
                }
                queue.tend(
                    base + Duration::from_secs_f64(read as f64 / f64::from(rate)),
                    read as u64,
                );
                let mut out = vec![[0.; 2]; n.min(expected.len() - read)];
                forbid(|| sink.mix(read as u64, &mut out));
                for sample in out {
                    if rate == RATE {
                        assert_eq!(sample, input[read]);
                    }
                    for c in 0..2 {
                        assert!(
                            (sample[c] - expected[read][c]).abs() < 0.00001,
                            "{rate} {read}: {sample:?} {:?}",
                            expected[read]
                        );
                    }
                    read += 1;
                }
                if read == expected.len() {
                    break;
                }
            }
        }
    }

    #[test]
    fn a_speed_change_plays_all_of_both_blocks_on_one_cursor() {
        let (mut queue, mut sink) = Queue::new(RATE);
        queue.clients.insert(1, Arc::default());
        let stop = Arc::default();
        let start = Instant::now();
        let mut first = block(start, "speed", 0, vec![[0.5; 2]; 2400]);
        first.speed = 0.25;
        first.end = start + Duration::from_millis(200);
        let second = block(start, "speed", 9600, vec![[-0.5; 2]; 1200]);
        for (b, at) in [(&first, 0.), (&second, 9600.)] {
            let clock = Clock {
                start: at,
                submitted: 0,
                burst: 256,
            };
            assert!(queue.send(1, &stop, b, clock));
        }
        let join = (640. + tempo::delay(0.25)).round() as usize + 9600;
        let mut out = vec![[0.; 2]; join + 192 + 1200];
        for (i, part) in out.chunks_mut(256).enumerate() {
            let at = (i * 256) as u64;
            queue.tend(start + Duration::from_secs_f64(at as f64 / 48000.), at);
            forbid(|| sink.mix(at, part));
        }
        assert!(out[join - 9600..join].iter().all(|s| *s == [0.5; 2]));
        assert!(out[join + 192..].iter().all(|s| *s == [-0.5; 2]));
        assert_eq!(out.len(), join + 192 + 1200);
        assert_eq!(sink.tracks.len(), 1);
        assert_eq!(queue.held, 1 << 15);
    }

    #[test]
    fn a_longer_period_can_outgrow_the_ring_without_another_reader() {
        let (mut queue, mut sink) = Queue::new(RATE);
        queue.clients.insert(1, Arc::default());
        let start = Instant::now();
        let stop = Arc::default();
        let mut first = block(start, "one", 0, vec![[0.25; 2]; 400]);
        first.period = first.end.duration_since(start);
        let mut next = block(start, "one", 400, vec![[0.5; 2]; 48_000]);
        next.period = Duration::from_secs(1);
        for (b, at) in [(&first, 0.), (&next, 400.)] {
            assert!(queue.send(
                1,
                &stop,
                b,
                Clock {
                    start: at,
                    submitted: 0,
                    burst: 256
                }
            ));
        }
        let mut out = vec![[0.; 2]; 49040 + 48_000];
        for (i, part) in out.chunks_mut(256).enumerate() {
            let at = (i * 256) as u64;
            queue.tend(start + Duration::from_secs_f64(at as f64 / 48000.), at);
            forbid(|| sink.mix(at, part));
            assert_eq!(sink.tracks.len(), 1);
        }
        assert!(out[1040..1440].iter().all(|s| *s == [0.25; 2]));
        assert!(out[1536..49040 - 96].iter().all(|s| *s == [0.; 2]));
        assert!(out[49040..].iter().all(|s| *s == [0.5; 2]));
    }

    #[test]
    fn only_a_late_first_block_needs_time_for_a_ramp() {
        let base = Instant::now();
        let mut b = block(base, "", 0, vec![[0.25, -0.25]; 48_000]);
        b.period = Duration::from_secs(1);
        b.samples[0] = [0.5, -0.5];
        for (submitted, delay) in [(48_096, 544), (144_000, 96)] {
            let (mut queue, mut sink) = Queue::new(RATE);
            let clock = Clock {
                start: 0.,
                submitted,
                burst: 256,
            };
            assert!(queue.send(1, &Arc::default(), &b, clock));
            let mut out = vec![[0.; 2]; delay + b.samples.len()];
            for (i, part) in out.chunks_mut(256).enumerate() {
                let at = submitted + (i * 256) as u64;
                queue.tend(base + Duration::from_secs_f64(at as f64 / 48_000.), at);
                forbid(|| sink.mix(at, part));
            }
            assert_eq!(out[delay..], b.samples);
            if submitted == 48_096 {
                assert!(out[..delay].iter().all(|s| *s == [0.; 2]));
            } else {
                assert!(out[..=delay].windows(2).all(|w| w[0][0] < w[1][0]));
            }
        }
    }

    #[test]
    fn a_late_group_restarts_without_losing_its_first_samples() {
        let stop = Arc::default();
        let base = Instant::now();
        let (mut queue, mut sink) = Queue::new(RATE);
        let send = |q: &mut Queue, group, offset, n, value, submitted| {
            let b = block(base, group, offset, vec![value; n]);
            q.send(
                1,
                &stop,
                &b,
                Clock {
                    start: offset as f64 - 640.,
                    submitted,
                    burst: 128,
                },
            )
        };
        assert!(send(&mut queue, "right", 0, 6000, [0., 0.25], 0));
        assert!(send(&mut queue, "left", 0, 400, [0.5, 0.], 0));
        let mut out = vec![[0.; 2]; 3200];
        forbid(|| sink.mix(0, &mut out[..2800]));
        assert!(send(&mut queue, "left", 400, 2800, [0.75, 0.], 2800));
        forbid(|| sink.mix(2800, &mut out[2800..]));
        assert!(out.iter().all(|s| s[1] == 0.25));
        assert_eq!(out[399][0], 0.5);
        assert!(out[496..2800].iter().all(|s| s[0] == 0.));
        assert!(out[2800..2896].iter().all(|s| s[0] == 0.));
        assert_eq!(out[2896][0], 0.75);
        let counts = &queue.tracks.values().next().unwrap().counts;
        assert_eq!(
            counts.each_ref().map(|v| v.load(Relaxed)),
            [3200, 0, 2496, 96, 0]
        );
        stop.store(true, Relaxed);
        queue.stop(1);
        let mut quiet = [[0.; 2]; 256];
        forbid(|| sink.mix(3200, &mut quiet));
        assert!(quiet[96..].iter().flatten().all(|s| *s == 0.));
        queue.tend(base, 3456);
        assert_eq!(queue.held, 0);
    }
}
