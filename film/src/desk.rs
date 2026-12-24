use crate::reader::{END, Reader};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    fs::File,
    io::{BufRead, BufReader, Write},
    os::{fd::FromRawFd, unix::fs::FileExt},
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant, SystemTime},
};
use tempfile::NamedTempFile;

const ROOM: usize = 192 << 20;
const AHEAD: usize = 8;
const FEWEST: usize = 8;
const MOST: usize = 48;
const GLIMPSE: Duration = Duration::from_millis(80);
const CHECK: Duration = Duration::from_secs(1);

#[derive(Deserialize)]
struct Letter {
    film: u32,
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
    free: Vec<usize>,
}

type Stamp = Option<(SystemTime, u64)>;

fn stamp(path: &Path) -> Stamp {
    let about = path.metadata().ok()?;
    Some((about.modified().ok()?, about.len()))
}

struct Line {
    pipe: Arc<File>,
    film: u32,
}

impl Line {
    fn say(&self, mut news: Value) {
        news["film"] = self.film.into();
        let _ = (&*self.pipe).write_all(format!("{news}\n").as_bytes());
    }
}

struct Desk {
    reader: Reader,
    ring: NamedTempFile,
    held: Vec<Option<(f64, f64)>>,
    wish: Option<(f64, bool)>,
    run: Option<(f64, f64)>,
    bytes: Vec<u8>,
    shown: Instant,
}

impl Desk {
    fn open(path: &Path) -> Result<Self, String> {
        film_length::readable(path)?;
        let reader = Reader::open(path)?;
        let memory = Path::new("/dev/shm");
        let folder = if memory.is_dir() {
            memory.to_owned()
        } else {
            std::env::temp_dir()
        };
        let ring = tempfile::Builder::new()
            .prefix("gemma-film-")
            .tempfile_in(folder)
            .map_err(|e| e.to_string())?;
        let slots = (ROOM / reader.size.max(1)).clamp(FEWEST, MOST);
        Ok(Self {
            reader,
            ring,
            held: vec![None; slots],
            wish: None,
            run: None,
            bytes: vec![],
            shown: Instant::now(),
        })
    }

    fn take(&mut self, wish: Wish) {
        for slot in wish.free {
            if let Some(held) = self.held.get_mut(slot) {
                *held = None;
            }
        }
        self.wish = Some((wish.at, wish.back));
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
        let most = if back {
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
            let facts = &self.reader.facts;
            let length = (slots / 2) as f64 / facts.rate;
            self.run = Some(((at.min(facts.seconds) - length).max(0.).min(at), at));
        }
        self.run
    }

    fn step(&mut self, line: &Line) -> Result<bool, String> {
        let Some((mut from, to)) = self.goal() else {
            return Ok(false);
        };
        while let Some((_, ends)) = self.covering(from) {
            from = ends;
        }
        if !self.reader.leads_to(from) {
            self.reader.seek(from)?;
        }
        let Some((starts, ends, picture)) = self.reader.next() else {
            return Ok(true);
        };
        let wanted = ends > from && starts <= to && !self.held.contains(&Some((starts, ends)));
        let glimpse = ends <= from
            && self.shown.elapsed() >= GLIMPSE
            && self.wish.is_some_and(|(at, _)| self.covering(at).is_none());
        if !wanted && !glimpse {
            return Ok(true);
        }
        let slot = self.held.iter().position(Option::is_none).unwrap();
        self.reader.write(&picture, &mut self.bytes)?;
        let place = (slot * self.bytes.len()) as u64;
        let ring = self.ring.as_file();
        ring.write_all_at(&self.bytes, place)
            .map_err(|e| format!("No room for the pictures of this film: {e}"))?;
        self.held[slot] = Some((starts, ends));
        self.shown = Instant::now();
        line.say(json!({ "slot": slot, "from": starts, "to": ends }));
        Ok(true)
    }
}

fn run(path: &Path, orders: &Receiver<Order>, line: &Line) {
    let first = stamp(path);
    let (mut newest, mut checked) = (first, Instant::now());
    let mut desk = match Desk::open(path) {
        Ok(desk) => {
            line.say(json!({
                "facts": desk.reader.facts,
                "ring": desk.ring.path(),
                "size": desk.reader.size,
                "slots": desk.held.len(),
            }));
            Some(desk)
        }
        Err(error) => {
            line.say(json!({ "error": error }));
            None
        }
    };
    let mut busy = false;
    loop {
        let mut wait = if busy { Duration::ZERO } else { CHECK };
        loop {
            match orders.recv_timeout(wait) {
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
            let now = stamp(path);
            if now == newest && now != first {
                return line.say(json!({ "changed": true }));
            }
            newest = now;
        }
        let step = desk.as_mut().map_or(Ok(false), |desk| desk.step(line));
        busy = step == Ok(true);
        if let Err(error) = step {
            line.say(json!({ "error": error }));
            desk = None;
        }
    }
}

pub fn serve() {
    unsafe {
        #[cfg(target_os = "linux")]
        libc::setpriority(libc::PRIO_PROCESS, 0, 5);
        ffmpeg_sys_next::av_log_set_level(ffmpeg_sys_next::AV_LOG_QUIET);
    }
    let pipe = Arc::new(unsafe { File::from_raw_fd(3) });
    let mut films = HashMap::<u32, Sender<Order>>::new();
    for letter in BufReader::new(&*pipe).lines() {
        let Ok(letter) = letter else { break };
        let Ok(Letter { film, order }) = serde_json::from_str(&letter) else {
            continue;
        };
        match order {
            Order::Open(path) => {
                let (tell, orders) = mpsc::channel();
                let line = Line {
                    pipe: pipe.clone(),
                    film,
                };
                films.insert(film, tell);
                thread::spawn(move || run(&path, &orders, &line));
            }
            Order::Close(()) => {
                films.remove(&film);
            }
            order @ Order::Want(_) => {
                if let Some(film) = films.get(&film) {
                    let _ = film.send(order);
                }
            }
        }
    }
    std::process::exit(0);
}
