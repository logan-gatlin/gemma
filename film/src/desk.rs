use crate::{
    ase::Sprite,
    reader::{END, Facts, Part, Reader},
};
use gemma_shared::{Watched, calm, system, work};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    fs::File,
    io::{self, Write as _},
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, RecvTimeoutError},
    thread,
    time::{Duration, Instant},
};

const ROOM: usize = 192 << 20;
const AHEAD: usize = 8;
const FEWEST: usize = 8;
const MOST: usize = 48;
const GLIMPSE: Duration = Duration::from_millis(80);
const CHECK: Duration = Duration::from_secs(1);

#[derive(Deserialize)]
struct Letter {
    #[serde(flatten)]
    order: Order,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Order {
    Open(PathBuf),
    Want(Wish),
    Close(()),
}

#[derive(Deserialize)]
struct Wish {
    at: f64,
    back: bool,
    still: bool,
    free: Vec<usize>,
}

fn say(news: &Value) {
    let _ = writeln!(io::stdout(), "{news}");
}

enum Reel {
    Film(Box<Reader>),
    Sprite(Sprite),
}

struct Desk {
    reader: Reel,
    facts: Facts,
    ring: File,
    held: Vec<Option<(f64, f64)>>,
    wish: Option<(f64, bool)>,
    still: bool,
    run: Option<(f64, f64)>,
    bytes: Vec<u8>,
    shown: Instant,
    missing: bool,
}

impl Desk {
    fn open(path: &Path, ring: File) -> Result<Self, String> {
        if !crate::reader::sequence(path) {
            film_length::readable(path)?;
        }
        let (reader, facts, size, first) = if let Some(opened) = Sprite::open(path) {
            let sprite = opened?;
            let facts = Facts {
                unrated: false,
                width: sprite.width as i32,
                height: sprite.height as i32,
                aspect: 1.,
                turn: 0,
                seconds: sprite.seconds(),
                rate: sprite.rate(),
                alpha: true,
                full: true,
                matrix: "gbr".into(),
                primaries: "bt709".into(),
                curve: "iec61966-2-1".into(),
                siting: [0., 0.5],
            };
            let size = Part::rgba(&facts).1;
            (Reel::Sprite(sprite), facts, size, None)
        } else {
            let (reader, first) = Reader::open(path)?;
            let (facts, size) = (reader.facts.clone(), reader.size);
            (Reel::Film(Box::new(reader)), facts, size, first)
        };
        let slots = (ROOM / size.max(1)).clamp(FEWEST, MOST);
        let mut desk = Self {
            reader,
            facts,
            ring,
            held: vec![None; slots],
            wish: None,
            still: true,
            run: None,
            bytes: vec![],
            shown: Instant::now(),
            missing: false,
        };
        say(&json!({ "facts": desk.facts, "size": size, "slots": slots }));
        match &mut desk.reader {
            Reel::Film(reader) => {
                if let Some(first) = first {
                    let at = reader.begins;
                    let parts = reader.write(&first, &mut desk.bytes)?;
                    desk.show(parts, (at, at))?;
                }
                if let Reel::Film(reader) = &mut desk.reader {
                    reader.call_card();
                }
            }
            Reel::Sprite(_) => desk.sprite(0.)?,
        }
        Ok(desk)
    }

    fn sprite(&mut self, time: f64) -> Result<(), String> {
        let Reel::Sprite(sprite) = &self.reader else {
            unreachable!()
        };
        let (n, from, to) = sprite.at(time);
        let (parts, size) = Part::rgba(&self.facts);
        self.bytes = sprite.draw(n)?;
        self.bytes.resize(size, 0);
        self.show(parts, (from, to))
    }

    fn show(&mut self, parts: Vec<Part>, span: (f64, f64)) -> Result<(), String> {
        let slot = self.held.iter().position(Option::is_none).unwrap();
        let place = (slot * self.bytes.len()) as u64;
        system::write_at(&self.ring, &self.bytes, place)
            .map_err(|e| format!("No room for the pictures of this film: {e}"))?;
        self.held[slot] = Some(span);
        self.shown = Instant::now();
        self.missing &= self.wish.is_some_and(|(at, _)| self.covering(at).is_none());
        say(&json!({ "slot": slot, "from": span.0, "to": span.1, "parts": parts }));
        Ok(())
    }

    fn take(&mut self, wish: Wish) {
        for slot in wish.free {
            if let Some(held) = self.held.get_mut(slot) {
                *held = None;
            }
        }
        self.wish = Some((wish.at, wish.back));
        self.still = wish.still;
        let missing = self.covering(wish.at).is_none();
        if missing && !self.missing {
            self.shown = Instant::now();
        }
        self.missing = missing;
    }

    fn covering(&self, at: f64) -> Option<(f64, f64)> {
        let mut held = self.held.iter().flatten();
        held.find(|(from, to)| *from <= at && at < *to).copied()
    }

    fn goal(&mut self) -> Option<(f64, f64)> {
        let (mut at, back) = self.wish?;
        let slots = self.held.len();
        if self.held.iter().all(Option::is_some) {
            return None;
        }
        let most = if self.still {
            2
        } else if back {
            slots / 4
        } else {
            AHEAD.min(slots / 2)
        };
        let (mut count, mut around) = (0, false);
        while let Some((from, to)) = self.covering(at) {
            count += 1;
            let (edge, next, other) = if back {
                (from == -END, from.next_down(), END / 2.)
            } else {
                (to == END, to, 0.)
            };
            if count >= most || edge && around {
                self.run = None;
                return None;
            }
            around |= edge;
            at = if edge { other } else { next };
        }
        if !back {
            self.run = None;
            return Some((at, at));
        }
        if self.run.is_none_or(|(from, to)| at < from || at > to) {
            let facts = &self.facts;
            let length = (slots / 2) as f64 / facts.rate;
            self.run = Some(((at.min(facts.seconds) - length).max(0.).min(at), at));
        }
        self.run
    }

    fn step(&mut self) -> Result<bool, String> {
        let Some((mut from, to)) = self.goal() else {
            return Ok(false);
        };
        while let Some((_, ends)) = self.covering(from) {
            from = ends;
        }
        let Reel::Film(reader) = &mut self.reader else {
            self.sprite(from)?;
            return Ok(true);
        };
        if !reader.leads_to(from) {
            reader.seek(from)?;
        }
        let Some((starts, ends, picture)) = reader.next() else {
            return Ok(true);
        };
        let wanted = ends > from && starts <= to && !self.held.contains(&Some((starts, ends)));
        let glimpse = ends <= from
            && self.shown.elapsed() >= GLIMPSE
            && self.wish.is_some_and(|(at, _)| self.covering(at).is_none());
        if !wanted && !glimpse {
            return Ok(true);
        }
        let result = match &mut self.reader {
            Reel::Film(reader) => match reader.write(&picture, &mut self.bytes) {
                Err(_) if reader.leave_card() => return Ok(true),
                result => result?,
            },
            _ => unreachable!(),
        };
        self.show(result, (starts, ends))?;
        Ok(true)
    }
}

fn run(ring: File, orders: &Receiver<Order>) {
    let Ok(Order::Open(path)) = calm(|| orders.recv()) else {
        return;
    };
    let (mut file, mut checked) = (Watched::new(&path), Instant::now());
    let mut desk = Desk::open(&path, ring)
        .inspect_err(|error| say(&json!({ "error": error })))
        .ok();
    let mut busy = false;
    loop {
        let mut wait = if busy { Duration::ZERO } else { CHECK };
        loop {
            match calm(|| orders.recv_timeout(wait)) {
                Ok(Order::Want(wish)) => {
                    if let Some(desk) = &mut desk {
                        desk.take(wish);
                    }
                }
                Ok(_) | Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => break,
            }
            wait = Duration::ZERO;
        }
        if checked.elapsed() >= CHECK {
            checked = Instant::now();
            if file.changed(&path) {
                return say(&json!({ "changed": true }));
            }
        }
        let step = desk.as_mut().map_or(Ok(false), Desk::step);
        busy = step == Ok(true);
        if let Err(error) = step {
            say(&json!({ "error": error }));
            desk = None;
        }
    }
}

pub fn serve(ring: &Path) {
    system::step_back(5);
    unsafe { ffmpeg_sys_next::av_log_set_level(ffmpeg_sys_next::AV_LOG_QUIET) };
    let ring = gemma_shared::open(ring).expect("a place for the pictures");
    let (tell, orders) = mpsc::channel();
    thread::spawn(move || work(|| run(ring, &orders)));
    let mut letters = io::stdin().lock();
    while let Some(letter) = gemma_shared::order(&mut letters) {
        if let Ok(Letter { order }) = serde_json::from_str(&letter) {
            let _ = tell.send(order);
        }
    }
    std::process::exit(0);
}
