use crate::films::{FILMS, FRAMES, LENGTH, RATE, film};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::{BufRead, BufReader, Write},
    os::{
        fd::AsRawFd,
        unix::{fs::FileExt, net::UnixStream, process::CommandExt},
    },
    path::Path,
    process::{Child, Command},
    time::Duration,
};

struct Film {
    child: Child,
    lines: BufReader<UnixStream>,
    ring: Option<File>,
    facts: Value,
    size: usize,
    slots: usize,
    held: Vec<(usize, f64, f64)>,
}

impl Drop for Film {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Film {
    fn open(path: &Path) -> Result<Self, String> {
        let (ours, theirs) = UnixStream::pair().unwrap();
        ours.set_read_timeout(Some(Duration::from_secs(30)))
            .unwrap();
        let mut command = Command::new(env!("CARGO_BIN_EXE_gemma-film"));
        let fd = theirs.as_raw_fd();
        let give = move || {
            let given = unsafe {
                if fd == 3 {
                    libc::fcntl(3, libc::F_SETFD, 0)
                } else {
                    libc::dup2(fd, 3)
                }
            };
            if given < 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        };
        let child = unsafe { command.pre_exec(give) }.spawn().unwrap();
        let mut film = Self {
            child,
            lines: BufReader::new(ours),
            ring: None,
            facts: Value::Null,
            size: 0,
            slots: 0,
            held: vec![],
        };
        film.tell(&json!({ "open": path }));
        let news = film.hear().unwrap();
        if let Some(error) = news["error"].as_str() {
            return Err(error.into());
        }
        film.facts = news["facts"].clone();
        film.size = news["size"].as_u64().unwrap() as usize;
        film.slots = news["slots"].as_u64().unwrap() as usize;
        let ring = news["ring"].as_str().unwrap();
        film.ring = Some(File::open(ring).unwrap());
        fs::remove_file(ring).unwrap();
        Ok(film)
    }

    fn tell(&mut self, order: &Value) {
        let mut letter = order.clone();
        letter["film"] = 1.into();
        self.lines
            .get_mut()
            .write_all(format!("{letter}\n").as_bytes())
            .unwrap();
    }

    fn hear(&mut self) -> Option<Value> {
        let mut line = String::new();
        let read = self.lines.read_line(&mut line).ok()?;
        assert!(read > 0, "the helper ended");
        Some(serde_json::from_str(&line).unwrap())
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
        self.tell(&json!({ "want": { "at": at, "back": back, "free": free } }));
    }

    fn number(&self, slot: usize) -> usize {
        let part = &self.facts["parts"][0];
        let of = |key: &str| part[key].as_u64().unwrap();
        let ring = self.ring.as_ref().unwrap();
        (0..16)
            .filter(|i| {
                let mut bytes = [0; 2];
                let place = of("start") + 8 * of("row") + (8 * i + 4) * of("step");
                let whole = (slot * self.size) as u64 + place;
                ring.read_exact_at(&mut bytes, whole).unwrap();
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
            let news = self.hear().expect("no picture came");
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
        self.held.push((
            news["slot"].as_u64().unwrap() as usize,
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
    for (name, _) in &FILMS[..8] {
        let mut film = Film::open(&film(name)).unwrap();
        let steps = jumps
            .into_iter()
            .map(|n| (n, false))
            .chain(forward.clone().map(|n| (n, false)))
            .chain(backward.clone().map(|n| (n, true)));
        for (n, back) in steps {
            let at = (n as f64 + 0.5) / RATE;
            assert_eq!(film.at(at, back), Ok(n), "{name} at {at}, back: {back}");
        }
    }
}

#[test]
fn a_still_film_fills_only_its_ring() {
    let mut film = Film::open(&film("plain.mp4")).unwrap();
    film.lines
        .get_ref()
        .set_read_timeout(Some(Duration::from_millis(500)))
        .unwrap();
    film.want(1.01, false);
    while let Some(news) = film.hear() {
        film.hold(&news);
    }
    let ahead = film.held.iter().filter(|(_, _, to)| *to > 1.01).count();
    assert_eq!(ahead, 8);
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
    let strange = open("strange.mp4", &[7; 5000]).err().unwrap();
    assert_eq!(strange, "This file is not a film that Gemma can read");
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
