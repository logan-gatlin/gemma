use super::{
    Beat, Id, Sample, Voice,
    clip::{APRON, CHUNK, Opened, Recording},
    mic::{self, Mic},
    mixer::{self, Change, Clip, Echo, Edge, FADE, HELD, Kind, Line, Ramp, sides},
    room::Room,
    warm,
};
use rtrb::Consumer;
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap, HashSet},
    path::{Path, PathBuf},
    rc::Rc,
    sync::{Arc, mpsc},
    thread,
};

const FASTEST: f64 = 8.;
const AHEAD: f64 = 1.5;
pub(super) const TAP: usize = 1 << 15;
const NOWHERE: u32 = u32::MAX;
const HUGE: f64 = 1e9;

#[derive(Clone, Copy, Debug)]
pub struct Span {
    pub from: f64,
    pub to: f64,
    pub at: u64,
    pub end: u64,
    pub soft: bool,
}

enum File {
    Opening(mpsc::Receiver<Opened>),
    Open(Opened),
}

#[derive(Default)]
pub struct Files {
    known: HashMap<PathBuf, (u32, File)>,
    pub patient: bool,
}

impl Files {
    pub fn tidy(&mut self) {
        self.known.retain(|_, (_, file)| match file {
            File::Open(Ok(recording)) => Arc::strong_count(recording) > 1,
            _ => true,
        });
    }

    fn get(&mut self, path: &Path, turn: u32) -> Option<&Opened> {
        if self.known.get(path).is_none_or(|(known, _)| *known != turn) {
            let file = if self.patient {
                File::Open(Recording::open(path))
            } else {
                let (tx, rx) = mpsc::channel();
                let path = path.to_owned();
                let _ = thread::Builder::new()
                    .name("gemma-clip".into())
                    .spawn(move || {
                        let _ = tx.send(Recording::open(&path));
                    });
                File::Opening(rx)
            };
            self.known.insert(path.to_owned(), (turn, file));
        }
        let (_, file) = self.known.get_mut(path)?;
        if let File::Opening(rx) = file {
            *file = match rx.try_recv() {
                Ok(opened) => File::Open(opened),
                Err(mpsc::TryRecvError::Empty) => return None,
                Err(error) => File::Open(Err(error.to_string())),
            };
        }
        match file {
            File::Open(opened) => Some(opened),
            File::Opening(_) => None,
        }
    }
}

#[derive(Default)]
pub struct Book {
    pub voices: BTreeMap<Id, (Voice, Vec<Option<f64>>)>,
    pub heard: BTreeMap<String, Vec<Id>>,
    pub tapped: Vec<Id>,
}

#[derive(Default)]
pub struct Part {
    pub heard: Vec<Id>,
    pub tapped: Vec<Id>,
}

impl Book {
    pub fn note(&mut self, beat: &Beat) {
        if beat.afresh {
            *self = Self::default();
        }
        for (id, voice, numbers) in &beat.set {
            self.voices.insert(*id, (voice.clone(), numbers.clone()));
        }
        for &(id, which, value) in &beat.turn {
            let numbers = self.voices.get_mut(&id).map(|(_, numbers)| numbers);
            if let Some(number) = numbers.and_then(|numbers| numbers.get_mut(which)) {
                *number = value;
            }
        }
        for id in &beat.drop {
            self.voices.remove(id);
        }
        if let Some(heard) = &beat.heard {
            self.heard.clone_from(heard);
        }
        if let Some(tapped) = &beat.tapped {
            self.tapped.clone_from(tapped);
        }
    }

    pub fn part(&self) -> Part {
        Part {
            heard: self.heard.values().flatten().copied().collect(),
            tapped: self.tapped.clone(),
        }
    }

    pub fn is_blank(&self) -> bool {
        self.voices.is_empty()
    }

    pub fn anew(&self, time: f64) -> Beat {
        Beat {
            afresh: true,
            heard: Some(self.heard.clone()),
            tapped: Some(self.tapped.clone()),
            ..self.whole(time)
        }
    }

    pub fn whole(&self, time: f64) -> Beat {
        Beat {
            time,
            set: self
                .voices
                .iter()
                .map(|(id, (voice, numbers))| (*id, voice.clone(), numbers.clone()))
                .collect(),
            ..Beat::default()
        }
    }
}

#[derive(Clone, Copy)]
struct Link {
    from: u32,
    goal: f32,
    ends: Option<u64>,
}

struct Reel {
    recording: Arc<Recording>,
    held: [Option<(u32, u64)>; HELD],
    last: Option<f64>,
    speed: Option<f64>,
    line: Option<Line>,
    leapt: bool,
    round: bool,
}

struct Seat {
    slot: u32,
    voice: Voice,
    numbers: Vec<Option<f64>>,
}

#[derive(Default)]
struct Place {
    links: Vec<Link>,
    reel: Option<Reel>,
    mic: Option<Mic>,
    ends: Option<u64>,
}

pub struct Desk {
    rate: f64,
    files: Rc<RefCell<Files>>,
    seats: BTreeMap<Id, Seat>,
    places: Vec<Option<Place>>,
    room: usize,
    outs: Vec<Id>,
    heard: Vec<Link>,
    tapped: HashMap<Id, u32>,
    turn: u64,
    awake: bool,
}

fn tame(number: Option<f64>) -> f64 {
    let number = number.filter(|n| n.is_finite()).unwrap_or(0.);
    number.clamp(-HUGE, HUGE)
}

fn seconds(numbers: &[Option<f64>], which: usize) -> f64 {
    tame(numbers.get(which).copied().flatten())
}

fn snap(value: f64, grain: f64) -> f64 {
    let near = (value * grain).round() / grain;
    if (value - near).abs() < 1e-7 {
        near
    } else {
        value
    }
}

fn relink(
    links: &mut Vec<Link>,
    wanted: &[(u32, f32)],
    end: u64,
    fresh: &HashSet<u32>,
) -> Vec<Edge> {
    let mut open: Vec<_> = wanted.iter().map(|w| Some(*w)).collect();
    let mut edges = Vec::with_capacity(links.len() + wanted.len());
    let mut kept = Vec::with_capacity(links.len() + wanted.len());
    for (was, link) in links.iter().enumerate() {
        let same = open
            .iter_mut()
            .find(|w| w.is_some_and(|(from, _)| from == link.from));
        let link = match same.and_then(Option::take) {
            Some((from, goal)) => Link {
                from,
                goal,
                ends: None,
            },
            None => Link {
                goal: 0.,
                ends: Some(link.ends.unwrap_or(end)),
                ..*link
            },
        };
        if link.ends.is_some_and(|ends| ends < end) {
            continue;
        }
        kept.push(link);
        edges.push(Edge {
            from: link.from,
            gain: Ramp::default(),
            goal: link.goal,
            was: Some(was as u32),
        });
    }
    for (from, goal) in open.into_iter().flatten() {
        kept.push(Link {
            from,
            goal,
            ends: None,
        });
        edges.push(Edge {
            from,
            gain: Ramp::at(if fresh.contains(&from) { goal } else { 0. }),
            goal,
            was: None,
        });
    }
    *links = kept;
    edges
}

impl Reel {
    fn new(recording: Arc<Recording>) -> Self {
        Self {
            recording,
            held: [None; HELD],
            last: None,
            speed: None,
            line: None,
            leapt: false,
            round: false,
        }
    }

    fn follow(&mut self, position: Option<f64>, span: Span, rate: f64) -> Option<Option<Line>> {
        let source = f64::from(self.recording.rate);
        let Some(place) = position.map(|p| snap(p * source, 1.)) else {
            self.speed = None;
            self.leapt = false;
            self.line = None;
            return self.last.take().map(|_| None);
        };
        let before = self.last.replace(place)?;
        let length = span.to - span.from;
        if length <= 0. {
            return None;
        }
        let mut step = place - before;
        let whole = self.recording.frames as f64;
        if let Some(speed) = self.speed.filter(|speed| *speed != 0.) {
            let near = 0.002 * source;
            let around = step + whole.copysign(speed);
            let expected = speed * length;
            if (step - expected).abs() > near && (around - expected).abs() < near {
                step = around;
                self.round = true;
            }
        }
        let speed = snap(step / length, (1 << 20) as f64);
        let line = if speed.abs() <= FASTEST * source / rate {
            self.speed = Some(speed);
            self.leapt = false;
            Line {
                at: span.to,
                position: place,
                speed,
                round: self.round,
            }
        } else {
            self.speed = None;
            self.round = false;
            if !std::mem::replace(&mut self.leapt, true) {
                return None;
            }
            Line {
                at: span.from,
                position: before,
                speed: 0.,
                round: false,
            }
        };
        let steady = self.line.is_some_and(|old| {
            old.speed == line.speed
                && old.round == line.round
                && (old.place(line.at) - line.position).abs() < 1e-5
        });
        if steady {
            return None;
        }
        self.line = Some(line);
        Some(Some(line))
    }

    fn wanted(&self, now: f64, rate: f64) -> Vec<u32> {
        let last = i64::from(self.recording.last());
        let mut wanted = Vec::with_capacity(HELD);
        let mut want = |place: f64, round: bool| {
            let mut index = (place / CHUNK as f64).floor() as i64;
            if round {
                index = (place.rem_euclid(self.recording.frames as f64) / CHUNK as f64) as i64;
            }
            if (0..=last).contains(&index)
                && !wanted.contains(&(index as u32))
                && wanted.len() < HELD - 2
            {
                wanted.push(index as u32);
            }
        };
        if let Some(place) = self.last {
            want(place, false);
        }
        if let Some(line) = &self.line {
            let place = line.place(now);
            let step = CHUNK as f64 / 2.;
            let length = (line.speed.abs() * AHEAD * rate).max(APRON as f64);
            want(place, line.round);
            want(place - (APRON as f64).copysign(line.speed), line.round);
            for i in 1..=(length / step).ceil().min(12.) as i32 {
                let ahead = (f64::from(i) * step).min(length);
                want(place + ahead.copysign(line.speed), line.round);
            }
            if line.round {
                want(0., false);
            }
        }
        wanted
    }

    fn supply(
        &mut self,
        slot: u32,
        now: f64,
        rate: f64,
        patient: bool,
        turn: u64,
        out: &mut Change,
    ) {
        let wanted = self.wanted(now, rate);
        for index in &wanted {
            if let Some((_, used)) = self.held.iter_mut().flatten().find(|(i, _)| i == index) {
                *used = turn;
                continue;
            }
            let chunk = if patient {
                self.recording.read(*index)
            } else if let Some(chunk) = self.recording.ready(*index) {
                chunk
            } else {
                self.recording.ask(*index);
                continue;
            };
            let free = self
                .held
                .iter()
                .enumerate()
                .filter(|(_, held)| held.is_none_or(|(i, _)| !wanted.contains(&i)))
                .min_by_key(|(_, held)| held.map_or(0, |(_, used)| used + 1))
                .map(|(place, _)| place);
            if let Some(place) = free {
                self.held[place] = Some((*index, turn));
                out.chunks.push((slot, place as u8, Some(chunk.hold())));
            }
        }
    }
}

impl Desk {
    pub fn new(rate: u32, files: Rc<RefCell<Files>>) -> Self {
        Self {
            rate: f64::from(rate),
            files,
            seats: BTreeMap::new(),
            places: vec![],
            room: 0,
            outs: vec![],
            heard: vec![],
            tapped: HashMap::new(),
            turn: 0,
            awake: false,
        }
    }

    fn sit(&mut self) -> u32 {
        let free = self.places.iter().position(Option::is_none);
        let slot = free.unwrap_or_else(|| {
            self.places.push(None);
            self.places.len() - 1
        });
        self.places[slot] = Some(Place::default());
        slot as u32
    }

    fn make(&mut self, slot: u32, voice: &Voice, numbers: &[Option<f64>]) -> Option<Kind> {
        let number = |which| seconds(numbers, which) as f32;
        Some(match voice {
            Voice::Clip { file, turn } => {
                let mut files = self.files.borrow_mut();
                let recording = files.get(file, *turn)?.as_ref().ok()?.clone();
                let clip = Clip::new(f64::from(recording.rate), recording.frames as i64);
                let place = self.places[slot as usize].as_mut()?;
                place.reel = Some(Reel::new(recording));
                Kind::Clip(Box::new(clip))
            }
            Voice::Tone { tone } => Kind::tone(*tone, number(0)),
            Voice::Noise {} => Kind::noise(slot),
            Voice::Input { device } => {
                if !self.awake {
                    return None;
                }
                let (mic, ear) = mic::open(device);
                self.places[slot as usize].as_mut()?.mic = Some(mic);
                Kind::Input(Box::new(ear))
            }
            Voice::Mix { .. } => Kind::Mix,
            Voice::Product { .. } => Kind::Product,
            Voice::Filter { pass, .. } => Kind::filter(*pass, number(0), number(1)),
            Voice::Echo { longest, .. } => Kind::Echo {
                echo: Echo::new(
                    (longest.clamp(0.01, 64.) * self.rate) as usize,
                    (seconds(numbers, 0) * self.rate) as f32,
                ),
                feedback: Ramp::at(number(1)),
            },
            Voice::Room { .. } => {
                let room = Room::new(self.rate as f32, number(0), number(1));
                Kind::Room(Box::new(room))
            }
            Voice::Pan { .. } => Kind::Pan(sides(number(0)).map(|side| side.map(Ramp::at))),
        })
    }

    pub fn beat(&mut self, beat: &Beat, part: Part, span: Span, change: &mut Change) {
        self.turn += 1;
        (change.at, change.end, change.soft) = (span.at, span.end, span.soft);
        let gone = span.end + u64::from(FADE);
        let mut fresh = HashSet::new();
        if beat.afresh {
            for seat in std::mem::take(&mut self.seats).into_values() {
                self.leave(seat.slot, gone);
            }
            self.outs.clear();
        }
        let mut moved =
            beat.afresh || part.heard != self.outs || !beat.drop.is_empty() || !beat.set.is_empty();
        self.outs = part.heard;
        for id in &beat.drop {
            if let Some(seat) = self.seats.remove(id) {
                self.leave(seat.slot, gone);
            }
        }
        for (id, voice, numbers) in &beat.set {
            let renewed = self
                .seats
                .get(id)
                .is_none_or(|seat| voice.renews(&seat.voice));
            if renewed {
                let slot = self.sit();
                fresh.insert(slot);
                let seat = Seat {
                    slot,
                    voice: voice.clone(),
                    numbers: numbers.clone(),
                };
                if let Some(old) = self.seats.insert(*id, seat) {
                    self.leave(old.slot, gone);
                }
                let kind = self.make(slot, voice, numbers).unwrap_or(Kind::Mix);
                change
                    .voices
                    .push((slot, Some(mixer::Voice::new(kind, vec![]))));
            } else if let Some(seat) = self.seats.get_mut(id) {
                seat.voice = voice.clone();
                for (which, value) in numbers.iter().enumerate() {
                    if seat.numbers.get(which) != Some(value) {
                        turn(seat, which, *value, self.rate, change);
                    }
                }
                seat.numbers.clone_from(numbers);
            }
        }
        for &(id, which, value) in &beat.turn {
            if let Some(seat) = self.seats.get_mut(&id)
                && let Some(number) = seat.numbers.get_mut(which)
            {
                *number = value;
                turn(seat, which, value, self.rate, change);
                if let Voice::Mix { .. } = seat.voice {
                    self.gain(id, which, value, change);
                }
            }
        }
        moved |= self.open(change, &mut fresh);
        let dead = self.bury(span.at, change);
        if moved || dead {
            self.wire(span, &fresh, change);
        }
        self.tapped.retain(|id, _| part.tapped.contains(id));
        for id in part.tapped {
            self.tapped.entry(id).or_insert(NOWHERE);
        }
        let mut reels = vec![];
        for seat in self.seats.values() {
            if let Voice::Clip { .. } = seat.voice {
                reels.push((seat.slot, seat.numbers.first().copied().flatten()));
            }
        }
        for (slot, position) in reels {
            let reel = self.places[slot as usize]
                .as_mut()
                .and_then(|p| p.reel.as_mut());
            if let Some(line) = reel.and_then(|reel| reel.follow(position, span, self.rate)) {
                change.lines.push((slot, line));
            }
        }
        self.supply(span.at as f64, change);
    }

    pub fn wake(&mut self, awake: bool) {
        self.awake = awake;
        if !awake {
            for place in self.places.iter_mut().flatten() {
                place.mic = None;
            }
        }
    }

    fn leave(&mut self, slot: u32, ends: u64) {
        if let Some(place) = &mut self.places[slot as usize] {
            (place.mic, place.ends) = (None, Some(ends));
        }
    }

    fn gain(&mut self, id: Id, which: usize, value: Option<f64>, change: &mut Change) {
        let Some(seat) = self.seats.get(&id) else {
            return;
        };
        let from = seat
            .voice
            .from()
            .get(which)
            .and_then(|id| self.seats.get(id));
        let (Some(from), slot) = (from.map(|seat| seat.slot), seat.slot) else {
            return;
        };
        let twin = seat.voice.from()[..which]
            .iter()
            .filter(|id| Some(*id) == seat.voice.from().get(which))
            .count();
        let goal = tame(value) as f32;
        let links = self.places[slot as usize]
            .iter_mut()
            .flat_map(|p| &mut p.links);
        let mut same = links
            .enumerate()
            .filter(|(_, link)| link.from == from && link.ends.is_none());
        if let Some((edge, link)) = same.nth(twin) {
            link.goal = goal;
            change.gains.push((slot, edge as u32, goal));
        }
    }

    fn open(&mut self, change: &mut Change, fresh: &mut HashSet<u32>) -> bool {
        let mut waiting = vec![];
        for (id, seat) in &self.seats {
            let place = self.places[seat.slot as usize].as_ref();
            if place.is_none_or(|place| place.reel.is_some() || place.mic.is_some()) {
                continue;
            }
            let ready = match &seat.voice {
                Voice::Clip { file, turn } => {
                    matches!(self.files.borrow_mut().get(file, *turn), Some(Ok(_)))
                }
                Voice::Input { .. } => self.awake,
                _ => false,
            };
            if ready {
                waiting.push((*id, seat.voice.clone()));
            }
        }
        for (id, voice) in &waiting {
            let slot = self.seats[id].slot;
            if let Some(kind) = self.make(slot, voice, &[]) {
                fresh.insert(slot);
                change
                    .voices
                    .push((slot, Some(mixer::Voice::new(kind, vec![]))));
                self.tapped.entry(*id).and_modify(|at| *at = NOWHERE);
            }
        }
        !waiting.is_empty()
    }

    fn bury(&mut self, now: u64, change: &mut Change) -> bool {
        let mut dead = false;
        for (slot, place) in self.places.iter_mut().enumerate() {
            if place
                .as_ref()
                .is_some_and(|p| p.ends.is_some_and(|ends| ends <= now))
            {
                *place = None;
                change.voices.push((slot as u32, None));
                dead = true;
            }
        }
        dead
    }

    fn wire(&mut self, span: Span, fresh: &HashSet<u32>, change: &mut Change) {
        if self.places.len() > self.room {
            self.room = self.places.len().next_power_of_two().max(16);
            change.room = Some((0..self.room).map(|_| None).collect());
        }
        let end = span.end + u64::from(FADE);
        let none = HashSet::new();
        let mut wires = vec![];
        for seat in self.seats.values() {
            let wanted: Vec<_> = seat
                .voice
                .from()
                .iter()
                .enumerate()
                .filter_map(|(i, id)| {
                    let gain = match seat.voice {
                        Voice::Mix { .. } => seconds(&seat.numbers, i) as f32,
                        _ => 1.,
                    };
                    Some((self.seats.get(id)?.slot, gain))
                })
                .collect();
            wires.push((
                seat.slot,
                wanted,
                matches!(seat.voice, Voice::Product { .. }),
            ));
        }
        for (slot, wanted, product) in wires {
            let Some(place) = &mut self.places[slot as usize] else {
                continue;
            };
            let same = place.links.len() == wanted.len()
                && place.links.iter().zip(&wanted).all(|(link, (from, goal))| {
                    link.ends.is_none() && link.from == *from && link.goal == *goal
                });
            if same && !fresh.contains(&slot) {
                continue;
            }
            let fades = if product && !fresh.contains(&slot) {
                &none
            } else {
                fresh
            };
            let edges = relink(&mut place.links, &wanted, end, fades);
            change.edges.push((slot, edges));
        }
        let outs = self.outs.iter();
        let heard: Vec<_> = outs
            .filter_map(|id| Some((self.seats.get(id)?.slot, 1.)))
            .collect();
        change.heard = Some(relink(&mut self.heard, &heard, end, fresh));
        change.order = Some(self.order());
    }

    fn order(&self) -> Vec<u32> {
        let mut order = Vec::with_capacity(self.places.len());
        let mut seen = vec![false; self.places.len()];
        let tapped = self
            .tapped
            .keys()
            .filter_map(|id| Some(self.seats.get(id)?.slot));
        let roots = self.heard.iter().map(|link| link.from).chain(tapped);
        let mut stack: Vec<(u32, bool)> = roots.map(|slot| (slot, false)).collect();
        while let Some((slot, done)) = stack.pop() {
            if done {
                order.push(slot);
                continue;
            }
            let Some(place) = self.places.get(slot as usize).and_then(Option::as_ref) else {
                continue;
            };
            if std::mem::replace(&mut seen[slot as usize], true) {
                continue;
            }
            stack.push((slot, true));
            stack.extend(place.links.iter().map(|link| (link.from, false)));
        }
        order
    }

    pub fn listen(&mut self, change: &mut Change) -> Vec<(Id, Option<Consumer<Sample>>)> {
        let mut taps = vec![];
        for (id, at) in &mut self.tapped {
            let slot = self.seats.get(id).map_or(NOWHERE, |seat| seat.slot);
            if *at == slot {
                continue;
            }
            *at = slot;
            if slot == NOWHERE {
                taps.push((*id, None));
                continue;
            }
            let (tx, rx) = warm::ring(TAP);
            change.taps.push((slot, Some(tx)));
            taps.push((*id, Some(rx)));
        }
        if !taps.is_empty() {
            change.order = Some(self.order());
        }
        taps
    }

    pub fn supply(&mut self, now: f64, change: &mut Change) {
        let patient = self.files.borrow().patient;
        for (slot, place) in self.places.iter_mut().enumerate() {
            if let Some(Place {
                reel: Some(reel),
                ends: None,
                ..
            }) = place
            {
                reel.supply(slot as u32, now, self.rate, patient, self.turn, change);
            }
        }
    }
}

fn turn(seat: &Seat, which: usize, value: Option<f64>, rate: f64, change: &mut Change) {
    let value = tame(value);
    let value = match (&seat.voice, which) {
        (
            Voice::Clip { .. }
            | Voice::Noise {}
            | Voice::Input { .. }
            | Voice::Mix { .. }
            | Voice::Product { .. },
            _,
        ) => return,
        (Voice::Echo { .. }, 0) => value * rate,
        _ => value,
    };
    change.turns.push((seat.slot, which as u8, value as f32));
}
