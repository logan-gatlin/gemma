use super::{
    Beat, FILM, Id, Pass, Sample, Tone, Voice,
    desk::{Book, Desk, Files, Part, Span},
    kernel::Kernel,
    mixer::{Change, Mixer, Shot},
    warm::{self, Grip},
};
use rtrb::{Consumer, Producer};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
};

const CHANGES: usize = 1024;
const SPENT: usize = 256;
const FAR: f64 = 0.1;
const APART: f64 = 0.5;
const STILL: f64 = 0.01;
const LAG: f64 = 0.02;
const LOOSE: f64 = 0.005;
const TIGHT: f64 = 0.0005;
const SETTLE: f64 = 5.;
const BEND: f64 = 0.002;
const MARGIN: f64 = 0.003;
const HUSH: f64 = 1.;
const START: f64 = 5.;
const QUIET: f64 = 0.25;

pub struct Timing {
    rate: f64,
    samples: f64,
    lead: f64,
    glide: f64,
    last: Option<(f64, f64)>,
    begun: f64,
    error: f64,
    bend: f64,
    falling: Option<(f64, f64)>,
}

impl Timing {
    pub fn new(rate: f64, speed: f64) -> Self {
        let glide = rate / 120.;
        Self {
            rate,
            samples: rate / speed,
            lead: glide + MARGIN * rate,
            glide,
            last: None,
            begun: 0.,
            error: 0.,
            bend: 0.,
            falling: None,
        }
    }

    fn is_apart(&mut self, error: f64, goal: f64) -> bool {
        if error >= -FAR * self.rate {
            self.falling = None;
            return error > FAR * self.rate;
        }
        if error < -APART * self.rate {
            return true;
        }
        match self.falling {
            Some((was, since)) if (error - was).abs() < STILL * self.rate => {
                goal - since > APART * self.rate
            }
            _ => {
                self.falling = Some((error, goal));
                false
            }
        }
    }

    fn is_free(&self, error: f64, goal: f64, quiet: bool) -> bool {
        let least = if quiet {
            LOOSE
        } else if goal - self.begun < START * self.rate {
            LAG
        } else {
            return false;
        };
        let steady = (error - self.error).abs() < LOOSE * self.rate;
        steady && self.error.abs() > least * self.rate
    }

    pub fn place(&mut self, time: f64, due: f64, quiet: bool) -> Span {
        let goal = (due + self.lead).round();
        let (mut from, mut to) = match self.last {
            Some((last, end)) if time > last => {
                let length = (time - last) * self.samples * (1. - self.bend);
                (end, end + length)
            }
            _ => {
                self.begun = goal;
                (goal - self.glide, goal)
            }
        };
        let error = to - goal;
        let mut lag = 0.;
        let apart = self.is_apart(error, goal) || self.is_free(error, goal, quiet);
        if apart {
            (from, to) = (goal + from - to, goal);
            (self.error, self.bend, self.falling) = (0., 0., None);
        } else {
            lag = (-error - LAG * self.rate).max(0.);
            self.error += (error - self.error) * 0.02;
            let off = self.error.abs() / self.rate;
            if off > LOOSE || (self.bend != 0. && off > TIGHT) {
                self.bend = (self.error / self.rate / SETTLE).clamp(-BEND, BEND);
            } else {
                self.bend = 0.;
            }
        }
        self.last = Some((time, to));
        Span {
            from,
            to,
            at: (to + lag - self.glide).max(0.).round() as u64,
            end: (to + lag).max(0.).round() as u64,
            soft: apart,
        }
    }
}

type Taps = Vec<(Id, Option<Consumer<Sample>>)>;

pub struct Live {
    rate: f64,
    desk: Desk,
    timing: Timing,
    changes: Producer<Box<Change>>,
    spent: Consumer<Box<Change>>,
    _grips: [Option<Grip>; 2],
    heard: Arc<AtomicU64>,
    playing: bool,
    open: bool,
    begun: bool,
    pub broken: bool,
    beaten: f64,
    shots: u8,
}

impl Live {
    pub fn new(rate: u32, files: Rc<RefCell<Files>>) -> (Self, Mixer) {
        let (mut changes, incoming) = warm::ring(CHANGES);
        let (mut outgoing, spent) = warm::ring(SPENT);
        let grips = [warm::under(&mut changes), warm::under(&mut outgoing)];
        let heard = Arc::new(AtomicU64::new(0));
        let live = Self {
            rate: f64::from(rate),
            desk: Desk::new(rate, files),
            timing: Timing::new(f64::from(rate), 1.),
            changes,
            spent,
            _grips: grips,
            heard: heard.clone(),
            playing: false,
            open: false,
            begun: false,
            broken: false,
            beaten: 0.,
            shots: 0,
        };
        (live, Mixer::new(rate, incoming, outgoing, heard))
    }

    fn send(&mut self, change: Change) {
        while self.spent.pop().is_ok() {}
        self.broken |= self.changes.push(Box::new(change)).is_err();
    }

    pub fn play(&mut self, speed: f64) {
        self.timing = Timing::new(self.rate, speed);
        self.playing = true;
        self.desk.wake(true);
    }

    pub fn pause(&mut self) {
        self.playing = false;
        self.desk.wake(false);
        self.gate(false);
    }

    fn gate(&mut self, open: bool) {
        if self.open != open {
            self.open = open;
            self.send(Change {
                open: Some(open),
                ..Change::default()
            });
        }
    }

    pub fn beat(&mut self, beat: &Beat, book: &Book, part: Part, due: f64, now: f64) -> Taps {
        let span = if self.playing {
            if !self.open {
                self.timing.last = None;
            }
            let quiet = now - self.heard.load(Relaxed) as f64 > QUIET * self.rate;
            self.timing.place(beat.time, due, quiet)
        } else {
            let per = self.timing.glide;
            Span {
                from: now - per,
                to: now,
                at: now as u64,
                end: now as u64,
                soft: false,
            }
        };
        let mut change = Change::default();
        if std::mem::replace(&mut self.begun, true) {
            self.desk.beat(beat, part, span, &mut change);
        } else {
            let whole = book.whole(beat.time);
            self.desk.beat(&whole, part, span, &mut change);
        }
        self.beaten = now;
        if self.playing && !self.open {
            change.open = Some(true);
            self.open = true;
        }
        let taps = self.desk.listen(&mut change);
        self.send(change);
        taps
    }

    pub fn tend(&mut self, now: f64) {
        while self.spent.pop().is_ok() {}
        Kernel::shared().wake();
        if self.playing && now - self.beaten > HUSH * self.rate {
            self.gate(false);
        }
        let mut change = Change {
            at: now as u64,
            ..Change::default()
        };
        self.desk.supply(now, &mut change);
        if !change.chunks.is_empty() {
            self.send(change);
        }
    }

    pub fn shoot(&mut self, sound: Arc<[Sample]>) {
        self.shots = self.shots.wrapping_add(1);
        let shot = Shot { sound, at: 0 };
        self.send(Change {
            shot: Some((self.shots, Some(shot))),
            ..Change::default()
        });
    }
}

pub fn drain(tap: &mut Consumer<Sample>) -> Vec<Sample> {
    let ready = tap.read_chunk(tap.slots());
    ready
        .map(|chunk| chunk.into_iter().collect())
        .unwrap_or_default()
}

pub fn rehearse() {
    let voices = [
        (Voice::Tone { tone: Tone::Saw }, vec![220.]),
        (Voice::Noise {}, vec![]),
        (Voice::Mix { from: vec![0, 1] }, vec![1., 1.]),
        (
            Voice::Filter {
                pass: Pass::Low,
                from: [2],
            },
            vec![440., 1.],
        ),
        (
            Voice::Echo {
                longest: 0.1,
                from: [3],
            },
            vec![0.05, 0.5],
        ),
        (Voice::Room { from: [4] }, vec![8., 1.]),
        (Voice::Pan { from: [5] }, vec![0.5]),
        (Voice::Product { from: vec![6, 0] }, vec![]),
    ];
    let set = voices.into_iter().zip(0..);
    let beat = Beat {
        tick: 1,
        set: set
            .map(|((voice, numbers), id)| (id, voice, numbers.into_iter().map(Some).collect()))
            .collect(),
        heard: Some([(String::new(), vec![7])].into()),
        ..Beat::default()
    };
    Offline::new(FILM, 120).listen(&beat);
}

pub struct Offline {
    live: Live,
    mixer: Mixer,
    book: Book,
    per: f64,
    taps: BTreeMap<Id, Consumer<Sample>>,
    pub sound: Vec<Sample>,
}

impl Offline {
    pub fn new(rate: u32, ticks_per_second: u32) -> Self {
        let mut files = Files::default();
        files.patient = true;
        let (live, mut mixer) = Live::new(rate, Rc::new(RefCell::new(files)));
        mixer.open();
        Self {
            live,
            mixer,
            book: Book::default(),
            per: f64::from(rate) / f64::from(ticks_per_second),
            taps: BTreeMap::new(),
            sound: vec![],
        }
    }

    pub fn listen(&mut self, beat: &Beat) -> Vec<(Id, Vec<Sample>)> {
        let to = beat.tick as f64 * self.per;
        let from = to - self.per;
        let glide = self
            .per
            .clamp(0.004 * self.live.rate, 0.02 * self.live.rate);
        let span = Span {
            from,
            to,
            at: (to - glide).max(0.).round() as u64,
            end: to.round() as u64,
            soft: false,
        };
        let mut change = Change::default();
        self.book.note(beat);
        let part = self.book.part();
        self.live.desk.beat(beat, part, span, &mut change);
        let taps = self.live.desk.listen(&mut change);
        self.live.send(change);
        for (id, tap) in taps {
            match tap {
                Some(tap) => self.taps.insert(id, tap),
                None => self.taps.remove(&id),
            };
        }
        self.run(span.end)
    }

    pub fn run(&mut self, until: u64) -> Vec<(Id, Vec<Sample>)> {
        let frames = until.saturating_sub(self.mixer.now());
        let old = self.sound.len();
        self.sound.resize(old + frames as usize, [0.; 2]);
        let mut heard: Vec<_> = self.taps.keys().map(|&id| (id, Vec::new())).collect();
        for block in self.sound[old..].chunks_mut(super::desk::TAP) {
            self.mixer.render(block);
            for ((_, samples), tap) in heard.iter_mut().zip(self.taps.values_mut()) {
                if let Ok(ready) = tap.read_chunk(tap.slots()) {
                    samples.extend(ready);
                }
            }
        }
        heard
    }
}
