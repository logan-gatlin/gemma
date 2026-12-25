use super::{
    Pass, Sample, Tone,
    clip::{CHUNK, Held},
    kernel::{Kernel, WIDEST},
    mic::Ear,
    room::Room,
    warm,
};
use rtrb::{Consumer, Producer};
use std::{
    f32::consts::{PI, SQRT_2, TAU},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
};

pub const BLOCK: usize = 128;
pub const HELD: usize = 8;
pub const FADE: u32 = 240;
const SOFT: u32 = 10 * FADE;
const SHOTS: usize = 8;
const SLIP: f64 = 0.002;
const CALM: f32 = 0.25;
const FAINT: f32 = 1e-4;
pub const LOUDEST: f32 = 1e6;

type Slots = Vec<Option<Box<Voice>>>;

#[derive(Clone, Copy, Debug, Default)]
pub struct Ramp {
    value: f32,
    goal: f32,
    step: f32,
    left: u32,
}

impl Ramp {
    pub fn at(value: f32) -> Self {
        Self {
            value,
            goal: value,
            ..Self::default()
        }
    }

    pub fn go(&mut self, goal: f32, length: u32) {
        *self = if length == 0 || goal == self.value {
            Self::at(goal)
        } else {
            Self {
                goal,
                step: (goal - self.value) / length as f32,
                left: length,
                ..*self
            }
        };
    }

    pub fn next(&mut self) -> f32 {
        if self.left > 0 {
            self.left -= 1;
            self.value = if self.left == 0 {
                self.goal
            } else {
                self.value + self.step
            };
        }
        self.value
    }

    pub fn skip(&mut self, count: u32) -> bool {
        if self.left == 0 {
            return false;
        }
        let count = count.min(self.left);
        self.left -= count;
        self.value = if self.left == 0 {
            self.goal
        } else {
            self.value + self.step * count as f32
        };
        true
    }

    pub fn value(&self) -> f32 {
        self.value
    }

    fn silent(&self) -> bool {
        self.left == 0 && self.value == 0.
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Edge {
    pub from: u32,
    pub gain: Ramp,
    pub goal: f32,
    pub was: Option<u32>,
}

#[derive(Clone, Copy, Debug)]
pub struct Line {
    pub at: f64,
    pub position: f64,
    pub speed: f64,
    pub round: bool,
}

impl Line {
    pub fn place(&self, frame: f64) -> f64 {
        self.position + self.speed * (frame - self.at)
    }
}

#[derive(Clone, Copy)]
struct Head {
    line: Line,
    slip: f64,
    slipping: u32,
    length: u32,
    level: Ramp,
}

impl Head {
    fn place(&self, frame: u64) -> f64 {
        let slip = self.slip * f64::from(self.slipping) / f64::from(self.length.max(1));
        self.line.place(frame as f64) + slip
    }
}

pub struct Clip {
    pub rate: f64,
    pub frames: i64,
    pub chunks: [Option<Held>; HELD],
    head: Option<Head>,
    tail: Option<Head>,
}

impl Clip {
    pub fn new(rate: f64, frames: i64) -> Self {
        Self {
            rate,
            frames,
            chunks: Default::default(),
            head: None,
            tail: None,
        }
    }

    fn frame(&self, frame: i64, round: bool) -> Option<Sample> {
        let frame = match round {
            true => frame.rem_euclid(self.frames.max(1)),
            false if !(0..self.frames).contains(&frame) => return Some([0.; 2]),
            false => frame,
        };
        let index = (frame / CHUNK as i64) as u32;
        let chunk = self.chunks.iter().flatten().find(|c| c.index == index)?;
        Some(chunk.frame(frame))
    }

    fn read(&self, kernel: &Kernel, head: &Head, place: f64) -> Option<Sample> {
        let whole = (place + 0.5).floor();
        if (place - whole).abs() < 1e-4 {
            return self.frame(whole as i64, head.line.round);
        }
        let first = place.floor();
        let (first, part) = (first as i64, place - first);
        let reach = Kernel::reach(head.line.speed);
        let edge = reach as i64 + 1;
        let mut around = [[0.; 2]; 2 * WIDEST];
        let around = &mut around[..2 * reach];
        let inside = first > edge && first < self.frames - edge;
        if inside {
            let index = (first / CHUNK as i64) as u32;
            let chunk = self.chunks.iter().flatten().find(|c| c.index == index)?;
            around.copy_from_slice(chunk.around(first, reach));
        } else {
            for (i, sample) in around.iter_mut().enumerate() {
                *sample = self.frame(first + 1 - reach as i64 + i as i64, head.line.round)?;
            }
        }
        Some(if reach == super::kernel::REACH {
            kernel.read(around, part)
        } else {
            kernel.read_fast(around, part)
        })
    }

    fn play(&self, kernel: &Kernel, head: &mut Head, now: u64, out: &mut [Sample]) -> bool {
        for (i, sample) in out.iter_mut().enumerate() {
            let place = head.place(now + i as u64);
            head.slipping = head.slipping.saturating_sub(1);
            let level = head.level.next();
            if level == 0. && head.level.left == 0 {
                if head.level.goal == 0. {
                    return false;
                }
                continue;
            }
            match self.read(kernel, head, place) {
                Some(read) => {
                    sample[0] += read[0] * level;
                    sample[1] += read[1] * level;
                }
                None => {
                    head.level = Ramp::at(0.);
                    head.level.go(1., FADE);
                }
            }
        }
        true
    }

    fn follow(&mut self, line: Option<Line>, now: u64, length: u32, fade: Option<u32>) {
        let frozen = fade.is_none();
        let Some(line) = line else {
            self.leave(fade);
            return;
        };
        let sounding = line.speed != 0.;
        let place = line.place(now as f64);
        let start = place.abs() <= line.speed.abs() * 2.;
        if let Some(head) = &mut self.head {
            let mut gap = head.place(now) - place;
            if line.round {
                let whole = self.frames.max(1) as f64;
                gap -= (gap / whole).round() * whole;
            }
            if !frozen && gap.abs() < SLIP * self.rate {
                head.line = line;
                head.slip = if gap.abs() < 1e-3 { 0. } else { gap };
                (head.slipping, head.length) = (length, length);
                if (head.level.goal != 0.) != sounding {
                    let fade = if start && head.level.silent() {
                        0
                    } else {
                        FADE
                    };
                    head.level.go(f32::from(u8::from(sounding)), fade);
                }
                return;
            }
        }
        self.leave(fade);
        let mut level = Ramp::at(0.);
        if sounding {
            level.go(1., if start { 0 } else { fade.unwrap_or(FADE) });
        }
        self.head = Some(Head {
            line,
            slip: 0.,
            slipping: 0,
            length: 0,
            level,
        });
    }

    fn leave(&mut self, fade: Option<u32>) {
        if let (Some(mut head), Some(fade)) = (self.head.take(), fade)
            && head.level.value > 0.
        {
            head.level.go(0., fade);
            self.tail = Some(head);
        }
    }

    fn render(&mut self, kernel: &Kernel, now: u64, out: &mut [Sample]) {
        out.fill([0.; 2]);
        if let Some(mut tail) = self.tail.take()
            && self.play(kernel, &mut tail, now, out)
        {
            self.tail = Some(tail);
        }
        if let Some(mut head) = self.head.take() {
            self.play(kernel, &mut head, now, out);
            self.head = Some(head);
        }
    }
}

pub struct Echo {
    line: Box<[Sample]>,
    at: usize,
    taps: [(f64, f32); 2],
    blend: Ramp,
    time: Ramp,
}

impl Echo {
    pub fn new(room: usize, time: f32) -> Self {
        Self {
            line: warm::line(room.next_power_of_two()),
            at: 0,
            taps: [(f64::from(time), 1.); 2],
            blend: Ramp::at(1.),
            time: Ramp::at(time),
        }
    }

    fn turn(&mut self, time: f32, length: u32) {
        let now = self.time.value;
        if (time - now).abs() <= length as f32 * 0.5 {
            self.time.go(time, length);
        } else {
            self.taps[0].0 = f64::from(now);
            self.time = Ramp::at(time);
            self.blend = Ramp::at(0.);
            self.blend.go(1., length.max(FADE));
        }
    }

    fn past(&self, time: f32) -> Sample {
        let mask = self.line.len() - 1;
        let time = time.clamp(1., (mask - 2) as f32);
        let whole = time.floor();
        let t = time - whole;
        let read = |back: usize| self.line[(self.at.wrapping_sub(whole as usize + back)) & mask];
        if t == 0. {
            return read(0);
        }
        let after = if whole >= 2. {
            self.line[(self.at.wrapping_sub(whole as usize - 1)) & mask]
        } else {
            read(0)
        };
        let (a, b, c) = (read(0), read(1), read(2));
        std::array::from_fn(|i| {
            let slope = 0.5 * (b[i] - after[i]);
            let bend = after[i] - 2.5 * a[i] + 2. * b[i] - 0.5 * c[i];
            let twist = 0.5 * (c[i] - after[i]) + 1.5 * (a[i] - b[i]);
            ((twist * t + bend) * t + slope) * t + a[i]
        })
    }

    fn next(&mut self, dry: Sample, feedback: f32) -> Sample {
        let time = self.time.next();
        let blend = self.blend.next();
        let mut wet = self.past(time);
        if blend < 1. {
            let old = self.past(self.taps[0].0 as f32);
            wet = std::array::from_fn(|c| old[c] + (wet[c] - old[c]) * blend);
        }
        let mask = self.line.len() - 1;
        let both = std::array::from_fn(|c| settle(dry[c] + wet[c] * feedback));
        self.line[self.at & mask] = both;
        self.at = self.at.wrapping_add(1);
        both
    }
}

pub fn settle(value: f32) -> f32 {
    if value.abs() < 1e-15 { 0. } else { value }
}

fn bound(value: f32) -> f32 {
    value.clamp(-LOUDEST, LOUDEST)
}

pub enum Kind {
    Clip(Box<Clip>),
    Tone {
        tone: Tone,
        pitch: Ramp,
        phase: f64,
        birth: Ramp,
    },
    Noise {
        state: u32,
        birth: Ramp,
    },
    Input(Box<Ear>),
    Mix,
    Product,
    Filter {
        pass: Pass,
        pitch: Ramp,
        ring: Ramp,
        memory: [[f32; 2]; 2],
    },
    Echo {
        echo: Echo,
        feedback: Ramp,
    },
    Room(Box<Room>),
    Pan([[Ramp; 2]; 2]),
}

impl Kind {
    pub fn tone(tone: Tone, pitch: f32) -> Self {
        Self::Tone {
            tone,
            pitch: Ramp::at(pitch),
            phase: 0.,
            birth: birth(),
        }
    }

    pub fn noise(seed: u32) -> Self {
        Self::Noise {
            state: (seed + 1).wrapping_mul(0x9e37_79b9) | 1,
            birth: birth(),
        }
    }

    pub fn filter(pass: Pass, pitch: f32, ring: f32) -> Self {
        Self::Filter {
            pass,
            pitch: Ramp::at(pitch),
            ring: Ramp::at(ring),
            memory: [[0.; 2]; 2],
        }
    }
}

pub fn sides(position: f32) -> [[f32; 2]; 2] {
    let far = position.clamp(-1., 1.).abs();
    let turn = PI / 4. * (1. - far);
    let near = 1. - far * (1. - SQRT_2 / 2.);
    let across = SQRT_2 * turn.cos() - near;
    let rest = SQRT_2 * turn.sin();
    if position < 0. {
        [[near, across], [0., rest]]
    } else {
        [[rest, 0.], [across, near]]
    }
}

fn birth() -> Ramp {
    let mut birth = Ramp::at(0.);
    birth.go(CALM, FADE);
    birth
}

pub struct Voice {
    pub kind: Kind,
    pub edges: Vec<Edge>,
    pub tap: Option<Producer<Sample>>,
    out: [Sample; BLOCK],
}

fn corner(at: f64, step: f64) -> f64 {
    if at < step {
        let x = at / step;
        x + x - x * x - 1.
    } else if at > 1. - step {
        let x = (at - 1.) / step;
        x * x + x + x + 1.
    } else {
        0.
    }
}

fn wave(tone: Tone, phase: f64, step: f64) -> f32 {
    let half = (phase + 0.5).fract();
    (match tone {
        Tone::Sine => return (phase as f32 * TAU).sin(),
        Tone::Saw => 2. * half - 1. - corner(half, step),
        Tone::Square => {
            let side = if phase < 0.5 { 1. } else { -1. };
            side + corner(phase, step) - corner(half, step)
        }
        Tone::Triangle => 1. - 4. * ((phase + 0.25).fract() - 0.5).abs(),
    }) as f32
}

impl Voice {
    pub fn new(kind: Kind, edges: Vec<Edge>) -> Box<Self> {
        Box::new(Self {
            kind,
            edges,
            tap: None,
            out: [[0.; 2]; BLOCK],
        })
    }

    fn turn(&mut self, which: u8, value: f32, length: u32) {
        match (&mut self.kind, which) {
            (Kind::Tone { pitch, .. } | Kind::Filter { pitch, .. }, 0) => pitch.go(value, length),
            (Kind::Filter { ring, .. }, 1) => ring.go(value, length),
            (Kind::Echo { echo, .. }, 0) => echo.turn(value, length),
            (Kind::Echo { feedback, .. }, 1) => feedback.go(value, length),
            (Kind::Room(room), _) => room.turn(which, value, length),
            (Kind::Pan(shares), _) => {
                for (share, goal) in shares.iter_mut().flatten().zip(sides(value).concat()) {
                    share.go(goal, length);
                }
            }
            _ => {}
        }
    }

    fn render(&mut self, kernel: &Kernel, rate: f32, now: u64, frames: usize, slots: &Slots) {
        let out = &mut self.out[..frames];
        match &mut self.kind {
            Kind::Clip(clip) => clip.render(kernel, now, out),
            Kind::Input(ear) => ear.render(kernel, rate, out),
            Kind::Tone {
                tone,
                pitch,
                phase,
                birth,
            } => {
                for sample in out.iter_mut() {
                    let step = f64::from(pitch.next()).max(0.) / f64::from(rate);
                    let level = birth.next();
                    let value = if step < 0.5 {
                        wave(*tone, *phase, step) * level
                    } else {
                        0.
                    };
                    *sample = [value; 2];
                    *phase = (*phase + step).fract();
                }
            }
            Kind::Noise { state, birth } => {
                for sample in out.iter_mut() {
                    *state ^= *state << 13;
                    *state ^= *state >> 17;
                    *state ^= *state << 5;
                    *sample = [state.cast_signed() as f32 / 2_147_483_648. * birth.next(); 2];
                }
            }
            Kind::Product => {
                out.fill([1.; 2]);
                for edge in &mut self.edges {
                    let from = slots.get(edge.from as usize).and_then(Option::as_ref);
                    for (i, sample) in out.iter_mut().enumerate() {
                        let gain = edge.gain.next();
                        let value = from.map_or([0.; 2], |from| from.out[i]);
                        sample[0] = bound(sample[0] * (1. + gain * (value[0] - 1.)));
                        sample[1] = bound(sample[1] * (1. + gain * (value[1] - 1.)));
                    }
                }
                if self.edges.is_empty() {
                    out.fill([0.; 2]);
                }
            }
            _ => gather(&mut self.edges, slots, out),
        }
        match &mut self.kind {
            Kind::Filter {
                pass,
                pitch,
                ring,
                memory,
            } => {
                for sample in out.iter_mut() {
                    let hz = pitch.next().clamp(10., rate * 0.49);
                    let k = 1. / ring.next().max(0.05);
                    let g = (PI * hz / rate).tan();
                    let a = 1. / (1. + g * (g + k));
                    for (value, memory) in sample.iter_mut().zip(memory.iter_mut()) {
                        let v3 = *value - memory[1];
                        let v1 = a * memory[0] + g * a * v3;
                        let v2 = memory[1] + g * a * memory[0] + g * g * a * v3;
                        memory[0] = settle(2. * v1 - memory[0]);
                        memory[1] = settle(2. * v2 - memory[1]);
                        *value = match pass {
                            Pass::Low => v2,
                            Pass::High => *value - k * v1 - v2,
                            Pass::Band => k * v1,
                            Pass::Notch => *value - k * v1,
                        };
                    }
                }
            }
            Kind::Echo { echo, feedback } => {
                for sample in out.iter_mut() {
                    *sample = echo.next(*sample, feedback.next().clamp(0., 0.98));
                }
            }
            Kind::Room(room) => room.render(out),
            Kind::Pan(shares) => {
                for sample in out.iter_mut() {
                    let [left, right] = *sample;
                    *sample = std::array::from_fn(|side| {
                        shares[side][0].next() * left + shares[side][1].next() * right
                    });
                }
            }
            _ => {}
        }
        for sample in out.iter_mut() {
            *sample = sample.map(bound);
        }
        if let Some(tap) = &mut self.tap {
            for sample in out.iter() {
                if tap.push(*sample).is_err() {
                    break;
                }
            }
        }
    }
}

fn gather(edges: &mut [Edge], slots: &Slots, out: &mut [Sample]) {
    out.fill([0.; 2]);
    for edge in edges {
        let Some(from) = slots.get(edge.from as usize).and_then(Option::as_ref) else {
            continue;
        };
        if edge.gain.silent() {
            continue;
        }
        for (sample, value) in out.iter_mut().zip(&from.out) {
            let gain = edge.gain.next();
            sample[0] += gain * value[0];
            sample[1] += gain * value[1];
        }
    }
}

pub struct Shot {
    pub sound: Arc<[Sample]>,
    pub at: usize,
}

#[derive(Default)]
pub struct Change {
    pub at: u64,
    pub end: u64,
    pub soft: bool,
    pub room: Option<Slots>,
    pub voices: Vec<(u32, Option<Box<Voice>>)>,
    pub edges: Vec<(u32, Vec<Edge>)>,
    pub order: Option<Vec<u32>>,
    pub heard: Option<Vec<Edge>>,
    pub turns: Vec<(u32, u8, f32)>,
    pub gains: Vec<(u32, u32, f32)>,
    pub chunks: Vec<(u32, u8, Option<Held>)>,
    pub lines: Vec<(u32, Option<Line>)>,
    pub taps: Vec<(u32, Option<Producer<Sample>>)>,
    pub open: Option<bool>,
    pub shot: Option<(u8, Option<Shot>)>,
}

pub struct Mixer {
    rate: f32,
    now: u64,
    slots: Slots,
    order: Vec<u32>,
    heard: Vec<Edge>,
    gate: Ramp,
    shots: [Option<Shot>; SHOTS],
    changes: Consumer<Box<Change>>,
    spent: Producer<Box<Change>>,
    latest: (u64, u64),
    loud: Arc<AtomicU64>,
    kernel: &'static Kernel,
}

fn relink(old: &mut Vec<Edge>, new: &mut Vec<Edge>, length: u32) {
    for edge in new.iter_mut() {
        if let Some(before) = edge.was.and_then(|i| old.get(i as usize)) {
            edge.gain = before.gain;
        }
        edge.gain.go(edge.goal, length);
    }
    std::mem::swap(old, new);
}

impl Mixer {
    pub fn new(
        rate: u32,
        changes: Consumer<Box<Change>>,
        spent: Producer<Box<Change>>,
        loud: Arc<AtomicU64>,
    ) -> Self {
        Self {
            rate: rate as f32,
            now: 0,
            slots: vec![],
            order: vec![],
            heard: vec![],
            gate: Ramp::at(0.),
            shots: Default::default(),
            changes,
            spent,
            latest: (0, 0),
            loud,
            kernel: Kernel::shared(),
        }
    }

    pub fn now(&self) -> u64 {
        self.now
    }

    pub fn open(&mut self) {
        self.gate = Ramp::at(1.);
    }

    fn voice(&mut self, slot: u32) -> Option<&mut Voice> {
        self.slots.get_mut(slot as usize)?.as_deref_mut()
    }

    fn apply(&mut self, change: &mut Change) {
        let frozen = self.gate.silent();
        let length = if frozen {
            0
        } else {
            u32::try_from(change.end.saturating_sub(self.now))
                .unwrap_or(FADE)
                .max(BLOCK as u32)
        };
        if let Some(room) = &mut change.room {
            for (new, old) in room.iter_mut().zip(&mut self.slots) {
                std::mem::swap(new, old);
            }
            std::mem::swap(room, &mut self.slots);
        }
        for (slot, voice) in &mut change.voices {
            if let Some(place) = self.slots.get_mut(*slot as usize) {
                std::mem::swap(place, voice);
            }
        }
        for (slot, edges) in &mut change.edges {
            if let Some(voice) = self.voice(*slot) {
                relink(&mut voice.edges, edges, length);
            }
        }
        if let Some(order) = &mut change.order {
            std::mem::swap(order, &mut self.order);
        }
        if let Some(heard) = &mut change.heard {
            relink(&mut self.heard, heard, length);
        }
        for &(slot, which, value) in &change.turns {
            if let Some(voice) = self.voice(slot) {
                voice.turn(which, value, length);
            }
        }
        for &(slot, edge, value) in &change.gains {
            let edges = self.voice(slot).map(|voice| &mut voice.edges);
            if let Some(edge) = edges.and_then(|edges| edges.get_mut(edge as usize)) {
                edge.gain.go(value, length);
            }
        }
        for (slot, place, chunk) in &mut change.chunks {
            if let Some(Kind::Clip(clip)) = self.voice(*slot).map(|voice| &mut voice.kind) {
                std::mem::swap(&mut clip.chunks[*place as usize], chunk);
            }
        }
        let now = self.now;
        let fade = (!frozen).then_some(if change.soft { SOFT } else { FADE });
        for (slot, line) in &change.lines {
            if let Some(Kind::Clip(clip)) = self.voice(*slot).map(|voice| &mut voice.kind) {
                clip.follow(*line, now, length, fade);
            }
        }
        for (slot, tap) in &mut change.taps {
            if let Some(voice) = self.voice(*slot) {
                std::mem::swap(&mut voice.tap, tap);
            }
        }
        if let Some(open) = change.open {
            self.gate.go(f32::from(u8::from(open)), FADE);
        }
        if let Some((place, shot)) = &mut change.shot {
            std::mem::swap(&mut self.shots[*place as usize % SHOTS], shot);
        }
    }

    fn catch_up(&mut self, room: usize) -> usize {
        loop {
            let Ok(next) = self.changes.peek() else {
                return room;
            };
            let (planned, done) = self.latest;
            let apart = (next.at.saturating_sub(planned) / 2).min(BLOCK as u64);
            let at = next.at.max(done + apart);
            if at > self.now {
                return room.min((at - self.now) as usize);
            }
            if self.spent.is_full() {
                return room;
            }
            if let Ok(mut change) = self.changes.pop() {
                self.latest = (change.at, self.now);
                self.apply(&mut change);
                if let Err(rtrb::PushError::Full(change)) = self.spent.push(change) {
                    std::mem::forget(change);
                }
            }
        }
    }

    pub fn render(&mut self, mut out: &mut [Sample]) {
        while !out.is_empty() {
            let frames = self.catch_up(out.len().min(BLOCK));
            let (part, rest) = out.split_at_mut(frames);
            self.block(part);
            self.now += frames as u64;
            out = rest;
        }
    }

    fn block(&mut self, out: &mut [Sample]) {
        out.fill([0.; 2]);
        if !self.gate.silent() || self.gate.goal != 0. {
            for i in 0..self.order.len() {
                let slot = self.order[i] as usize;
                if let Some(mut voice) = self.slots.get_mut(slot).and_then(Option::take) {
                    voice.render(self.kernel, self.rate, self.now, out.len(), &self.slots);
                    self.slots[slot] = Some(voice);
                }
            }
            gather(&mut self.heard, &self.slots, out);
            for sample in out.iter_mut() {
                let gate = self.gate.next();
                *sample = sample.map(|s| s * gate);
            }
            if out.as_flattened().iter().any(|s| s.abs() > FAINT) {
                self.loud.store(self.now, Relaxed);
            }
        }
        for shot in self.shots.iter_mut().flatten() {
            let rest = shot.sound.get(shot.at..).unwrap_or(&[]);
            for (sample, click) in out.iter_mut().zip(rest) {
                sample[0] += click[0];
                sample[1] += click[1];
            }
            shot.at += out.len();
        }
    }
}
