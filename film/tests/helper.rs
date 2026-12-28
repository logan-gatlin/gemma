use crate::{
    films::{FILMS, FRAMES, LENGTH, RATE, film},
    patience::{arrives, stays_quiet, until},
};
use gemma_shared::system;
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::{BufRead as _, BufReader, Write as _},
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc::{Receiver, channel},
    thread,
};

struct Film {
    child: Child,
    lines: Receiver<String>,
    ring: File,
    facts: Value,
    size: usize,
    slots: usize,
    held: Vec<(usize, f64, f64)>,
    parts: Vec<Value>,
}

impl Drop for Film {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Film {
    fn open(path: &Path) -> Result<Self, String> {
        let shared = gemma_shared::make().unwrap();
        let ring = shared.reopen().unwrap();
        let mut child = Command::new(env!("CARGO_BIN_EXE_gemma-film"))
            .arg(shared.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let news = BufReader::new(child.stdout.take().unwrap());
        let (tell, lines) = channel();
        thread::spawn(move || news.lines().try_for_each(|line| tell.send(line.unwrap())));
        let mut film = Self {
            child,
            lines,
            ring,
            facts: Value::Null,
            size: 0,
            slots: 0,
            held: vec![],
            parts: vec![],
        };
        film.tell(&json!({ "open": path }));
        let news = film.hear();
        if let Some(error) = news["error"].as_str() {
            return Err(error.into());
        }
        film.facts = news["facts"].clone();
        film.size = news["size"].as_u64().unwrap() as usize;
        film.slots = news["slots"].as_u64().unwrap() as usize;
        film.parts = vec![Value::Null; film.slots];
        Ok(film)
    }

    fn tell(&mut self, order: &Value) {
        let mut letter = order.clone();
        letter["film"] = 1.into();
        let orders = self.child.stdin.as_mut().unwrap();
        writeln!(orders, "{letter}").unwrap();
    }

    fn hear(&self) -> Value {
        serde_json::from_str(&arrives(&self.lines)).unwrap()
    }

    fn want(&mut self, at: f64, back: bool) {
        let length = self.facts["seconds"].as_f64().unwrap();
        let far = |&(_, from, to): &(usize, f64, f64)| {
            let gap = if from <= at && at < to {
                return -1.;
            } else if back {
                at - to.min(length)
            } else {
                from.max(0.) - at
            };
            gap.rem_euclid(length)
        };
        self.held.sort_by(|a, b| far(a).total_cmp(&far(b)));
        let most = self.held.len().min(self.slots * 3 / 4);
        let free: Vec<_> = self.held.drain(most..).map(|(slot, ..)| slot).collect();
        self.tell(&json!({ "want": { "at": at, "back": back, "still": false, "free": free } }));
    }

    fn number(&self, slot: usize) -> usize {
        let part = &self.parts[slot][0];
        let of = |key: &str| part[key].as_u64().unwrap();
        (0..16)
            .filter(|i| {
                let mut bytes = [0; 2];
                let place = of("start") + 8 * of("row") + (8 * i + 4) * of("step");
                let whole = (slot * self.size) as u64 + place;
                system::read_at(&self.ring, &mut bytes, whole).unwrap();
                let value = u32::from(u16::from_le_bytes(bytes)) >> of("shift");
                value & ((1 << of("depth")) - 1) > 1 << (of("depth") - 1)
            })
            .map(|i| 1 << i)
            .sum()
    }

    fn at(&mut self, at: f64, back: bool) -> Result<usize, String> {
        self.want(at, back);
        loop {
            let found = self
                .held
                .iter()
                .find(|(_, from, to)| *from <= at && at < *to);
            if let Some((slot, ..)) = found {
                return Ok(self.number(*slot));
            }
            let news = self.hear();
            if let Some(error) = news["error"].as_str() {
                return Err(error.into());
            }
            self.hold(&news);
            if self.held.len() == self.slots {
                self.want(at, back);
            }
        }
    }

    fn hold(&mut self, news: &Value) {
        let slot = news["slot"].as_u64().unwrap() as usize;
        self.parts[slot] = news["parts"].clone();
        self.held.push((
            slot,
            news["from"].as_f64().unwrap(),
            news["to"].as_f64().unwrap(),
        ));
    }
}

#[test]
fn every_moment_has_its_own_picture() {
    let jumps = [0, 1, 85, 23, 24, 25, 22, 47, 48, 3, 89, 30, 29, 61, 45];
    let forward = 50..75;
    let backward = (10..38).rev();
    let seam = (84..90).chain(0..90).chain(0..6);
    for (name, _) in &FILMS[..8] {
        let mut film = Film::open(&film(name)).unwrap();
        let steps = jumps
            .into_iter()
            .map(|n| (n, false))
            .chain(forward.clone().map(|n| (n, false)))
            .chain(backward.clone().map(|n| (n, true)))
            .chain(seam.clone().map(|n| (n, false)));
        for (n, back) in steps {
            let at = (n as f64 + 0.5) / RATE;
            assert_eq!(film.at(at, back), Ok(n), "{name} at {at}, back: {back}");
        }
    }
}

#[test]
fn two_pictures_at_one_moment_do_not_end_a_film() {
    let mut film = Film::open(&film("twice.mkv")).unwrap();
    for n in [83, 88, 0, 87] {
        assert_eq!(film.at((f64::from(n) + 0.5) / RATE, false), Ok(n as usize));
    }
}

#[test]
fn a_still_film_fills_only_its_ring() {
    let mut film = Film::open(&film("plain.mp4")).unwrap();
    film.want(1.01, false);
    until(|| {
        while let Ok(news) = film.lines.try_recv() {
            film.hold(&serde_json::from_str(&news).unwrap());
        }
        film.held.iter().filter(|(_, _, to)| *to > 1.01).count() == 8
    });
    assert!(stays_quiet(&film.lines, 300));
    assert!(film.held.len() < 12);
}

#[test]
fn a_damaged_film_gives_what_it_has() {
    let dir = tempfile::tempdir().unwrap();
    let open = |name: &str, bytes: &[u8]| {
        let file = dir.path().join(name);
        fs::write(&file, bytes).unwrap();
        Film::open(&file)
    };
    for kind in ["noise.mp4", "open.mkv"] {
        let mut bytes = fs::read(film(kind)).unwrap();
        let end = bytes.len() / 2;
        let mut short = open(&format!("short-{kind}"), &bytes[..end]).unwrap();
        for n in [10, 85, 20] {
            short.at((f64::from(n) + 0.5) / RATE, false).unwrap();
        }
        for (i, byte) in bytes.iter_mut().enumerate().skip(end).take(400) {
            *byte = (i * 7) as u8;
        }
        let mut torn = open(&format!("torn-{kind}"), &bytes).unwrap();
        for n in [FRAMES - 3, 45, 50, 10] {
            torn.at((f64::from(n) + 0.5) / RATE, false).unwrap();
        }
    }
    let mut empty = fs::read(film("one.mp4")).unwrap();
    let start = empty.windows(4).position(|word| word == b"mdat").unwrap();
    let end = empty.windows(4).position(|word| word == b"moov").unwrap();
    empty[start + 9..end - 4].fill(0);
    for bytes in [&empty[..], &[7; 5000]] {
        let strange = open("strange.mp4", bytes).err().unwrap();
        assert_eq!(strange, "This file is not a film that Gemma can read");
    }
    let tune = Film::open(Path::new("../tests/sounds/chirp.opus"));
    assert_eq!(tune.err().unwrap(), "This file has no picture");
    let nothing = Film::open(&dir.path().join("nothing.mp4"));
    assert_eq!(nothing.err().unwrap(), "There is no such file");
}

#[test]
fn a_film_lasts_as_long_as_its_picture() {
    for name in ["plain.mp4", "single.mov", "open.mkv", "small.webm"] {
        let film = Film::open(&film(name)).unwrap();
        let seconds = film.facts["seconds"].as_f64().unwrap();
        assert!((seconds - LENGTH).abs() < 0.0015, "{name}: {seconds}");
    }
}
