use crate::{CACHE, CHUNK, PROGRAM, SEAL};
use gemma_shared::{publish, publish_folder, system};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions, TryLockError},
    io::{self, Error, ErrorKind, Read as _, Seek as _, SeekFrom, Write as _},
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
    thread,
    time::{Duration, SystemTime},
};
use tempfile::Builder;

const STAGE: &str = ".new-";
const LOCK: &str = ".lock";
const UNUSED: Duration = Duration::from_hours(30 * 24);

#[derive(Serialize, Deserialize)]
pub struct Show {
    pub name: String,
    pub place: String,
    pub made: u64,
    pub watch: bool,
    pub(crate) cached: Vec<String>,
    pub(crate) files: Vec<Entry>,
    pub(crate) links: Vec<(String, String)>,
    pub(crate) chunks: Vec<(u64, u64)>,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Entry {
    pub path: String,
    pub runs: bool,
    pub size: u64,
    pub at: u64,
    pub whole: bool,
}

fn broken() -> Error {
    Error::new(ErrorKind::InvalidData, "This file is not complete.")
}

pub fn runs(program: &Path) -> bool {
    File::open(program).is_ok_and(|file| matches!(file.try_lock(), Err(TryLockError::WouldBlock)))
}

fn inside(folder: &Path) -> impl Iterator<Item = PathBuf> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries.map(|entry| entry.path())
}

pub fn running(shows: &Path) -> Option<String> {
    let shelf = inside(shows).find(|shelf| {
        let mut programs = inside(shelf).map(|place| place.join(PROGRAM));
        runs(&shelf.join(LOCK)) || programs.any(|program| runs(&program))
    })?;
    let place = shelf.file_name()?.to_string_lossy();
    let name = place.rsplit_once('-').map_or(&*place, |(name, _)| name);
    Some(name.to_owned())
}

fn forgotten(lock: &File) -> bool {
    let started = lock.metadata().and_then(|lock| lock.modified());
    started.is_ok_and(|at| at.elapsed().is_ok_and(|age| age > UNUSED))
}

fn tidy(shelf: &Path, goes: impl Fn(u64) -> bool) {
    for entry in fs::read_dir(shelf).into_iter().flatten().flatten() {
        let (path, name) = (entry.path(), entry.file_name());
        let name = name.to_string_lossy();
        if name.parse().is_ok_and(&goes) && !runs(&path.join(PROGRAM)) {
            let gone = shelf.join(format!("{STAGE}{name}"));
            let _ = fs::rename(&path, &gone).and_then(|()| fs::remove_dir_all(gone));
        } else if name.starts_with(STAGE) {
            let _ = fs::remove_dir_all(path);
        }
    }
}

fn bring(to: &Path, fill: impl FnOnce(&Path) -> io::Result<()>) -> io::Result<()> {
    let stage = Builder::new()
        .prefix(STAGE)
        .tempdir_in(to.parent().unwrap_or(to))?;
    fill(stage.path())?;
    publish_folder(stage, to)
}

fn lend(from: &Path, to: &Path) -> io::Result<()> {
    if from.is_dir() {
        return bring(to, |stage| share(from, stage));
    }
    let folder = to.parent().unwrap_or(to);
    let mut name = Builder::new();
    name.prefix(STAGE);
    let draft = match name.make_in(folder, |at| fs::hard_link(from, at)) {
        Ok(link) => link.into_temp_path(),
        Err(_) => {
            let copy = name.tempfile_in(folder)?.into_temp_path();
            fs::copy(from, &copy)?;
            copy
        }
    };
    publish(draft, to, None)?;
    Ok(())
}

fn share(from: &Path, to: &Path) -> io::Result<()> {
    if from.is_dir() {
        fs::create_dir_all(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            share(&entry.path(), &to.join(entry.file_name()))?;
        }
        return Ok(());
    }
    fs::hard_link(from, to).or_else(|_| fs::copy(from, to).map(drop))
}

impl Show {
    pub fn read(file: &File) -> io::Result<Self> {
        let size = file.metadata()?.len();
        let mut foot = [0; 24];
        let start = size.checked_sub(24).ok_or_else(broken)?;
        system::read_at(file, &mut foot, start)?;
        let [at, length] = [0, 8].map(|i| u64::from_le_bytes(foot[i..i + 8].try_into().unwrap()));
        if foot[16..] != SEAL || at.checked_add(length) != Some(start) {
            return Err(broken());
        }
        let mut list = vec![0; length as usize];
        system::read_at(file, &mut list, at)?;
        Ok(serde_json::from_slice(&zstd::decode_all(&*list)?)?)
    }

    fn total(&self) -> u64 {
        let packed = self.files.iter().filter(|entry| !entry.whole);
        packed.map(|entry| entry.at + entry.size).max().unwrap_or(0)
    }

    fn write_chunk(&self, file: &File, number: usize, to: &Path) -> io::Result<()> {
        let (at, length) = self.chunks[number];
        let mut packed = vec![0; length as usize];
        system::read_at(file, &mut packed, at)?;
        let start = (number * CHUNK) as u64;
        let room = (self.total() - start).min(CHUNK as u64);
        let bytes = zstd::bulk::decompress(&packed, room as usize)?;
        let end = start + bytes.len() as u64;
        let first =
            |entry: &&Entry| !entry.whole && entry.at < end && start < entry.at + entry.size;
        for entry in self.files.iter().filter(first) {
            let [from, until] = [start.max(entry.at), end.min(entry.at + entry.size)];
            let part = &bytes[(from - start) as usize..(until - start) as usize];
            let file = OpenOptions::new().write(true).open(to.join(&entry.path))?;
            system::write_at(&file, part, from - entry.at)?;
        }
        Ok(())
    }

    fn write(&self, file: &File, to: &Path, last: &Path) -> io::Result<()> {
        for path in self.files.iter().map(|entry| &entry.path) {
            fs::create_dir_all(to.join(path).parent().unwrap_or(to))?;
        }
        for (path, target) in &self.links {
            let around = Path::new(path).parent().unwrap_or(Path::new(""));
            fs::create_dir_all(to.join(around))?;
            let target = if cfg!(windows) {
                last.join(around).join(target)
            } else {
                target.into()
            };
            system::link_folder(target, to.join(path))?;
        }
        for entry in &self.files {
            let mut fresh = File::create_new(to.join(&entry.path))?;
            if entry.runs {
                system::let_run(&fresh)?;
            }
            if entry.whole {
                let mut from = file.try_clone()?;
                from.seek(SeekFrom::Start(entry.at))?;
                if io::copy(&mut from.take(entry.size), &mut fresh)? != entry.size {
                    return Err(broken());
                }
            } else {
                fresh.set_len(entry.size)?;
            }
        }
        let next = AtomicUsize::new(0);
        let work = || {
            loop {
                let number = next.fetch_add(1, Ordering::Relaxed);
                if number >= self.chunks.len() {
                    return Ok::<_, Error>(());
                }
                self.write_chunk(file, number, to)?;
            }
        };
        let hands = thread::available_parallelism().map_or(1, |count| count.get().min(8));
        thread::scope(|scope| {
            let hands: Vec<_> = (0..hands).map(|_| scope.spawn(work)).collect();
            hands.into_iter().try_for_each(|hand| hand.join().unwrap())
        })
    }

    pub fn settle(&self, file: &File, shows: &Path) -> io::Result<PathBuf> {
        let shelf = shows.join(&self.place);
        fs::create_dir_all(&shelf)?;
        let lock = File::create(shelf.join(LOCK))?;
        lock.lock()?;
        lock.set_modified(SystemTime::now())?;
        let place = shelf.join(self.made.to_string());
        if !place.exists() {
            bring(&place, |fresh| self.write(file, fresh, &place))?;
        }
        let program = File::open(place.join(PROGRAM))?;
        program.lock_shared()?;
        system::pass_on(program);
        tidy(&shelf, |made| made < self.made);
        self.sweep(shows);
        Ok(place)
    }

    pub fn lend(&self, place: &Path, cache: &Path) -> io::Result<()> {
        for inner in &self.cached {
            let (from, to) = (place.join(CACHE).join(inner), cache.join(inner));
            if to.exists() {
                continue;
            }
            fs::create_dir_all(to.parent().unwrap_or(cache))?;
            if let Err(error) = lend(&from, &to)
                && error.kind() != ErrorKind::AlreadyExists
            {
                return Err(error);
            }
        }
        Ok(())
    }

    fn sweep(&self, shows: &Path) {
        for entry in fs::read_dir(shows).into_iter().flatten().flatten() {
            let lock = OpenOptions::new().write(true).open(entry.path().join(LOCK));
            if *entry.file_name() != *self.place
                && let Ok(lock) = lock
                && forgotten(&lock)
                && lock.try_lock().is_ok()
            {
                tidy(&entry.path(), |_| true);
            }
        }
    }
}

pub(crate) fn seal(show: &Show, out: &mut File, level: i32) -> io::Result<()> {
    let list = zstd::encode_all(&*serde_json::to_vec(show)?, level)?;
    let at = out.stream_position()?;
    out.write_all(&list)?;
    out.write_all(&at.to_le_bytes())?;
    out.write_all(&(list.len() as u64).to_le_bytes())?;
    out.write_all(&SEAL)?;
    system::let_run(out)?;
    out.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cargo, Contents, Piece, pack};

    #[test]
    fn a_show_unpacks_once_and_takes_the_place_of_the_older_one() {
        let folder = tempfile::tempdir().unwrap();
        let top = folder.path();
        let mut state = 1u32;
        let noise = (0..CHUNK + 5000).map(|_| {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            (state >> 24) as u8
        });
        let (noise, starter) = (noise.collect::<Vec<_>>(), top.join("starter"));
        let text = b"night ".repeat(2 * CHUNK / 6 + 9);
        fs::write(&starter, "start").unwrap();
        fs::write(top.join("noise"), &noise).unwrap();
        let piece = |to: &str, cargo| Piece::new(to.into(), cargo, to == PROGRAM).unwrap();
        let pieces = [
            piece(PROGRAM, Cargo::Text(b"run".into())),
            piece("a/text", Cargo::Text(text.clone())),
            piece("a/empty", Cargo::Text(vec![])),
            piece("b/noise", Cargo::File(top.join("noise"))),
            piece("b/link", Cargo::Link("../a".into())),
            piece("cache/m/one/a", Cargo::Text(b"one".into())),
            piece("cache/m/two", Cargo::Text(b"two".into())),
        ];
        let packed = |made| {
            let path = top.join(format!("show {made}"));
            let mut out = File::create(&path).unwrap();
            pack(
                &starter,
                ["Night", "night"],
                made,
                &pieces,
                Contents {
                    watch: true,
                    cached: vec!["m/one".into(), "m/two".into()],
                },
                &mut out,
                |_| true,
            )
            .unwrap();
            path
        };
        let settle = |path: &Path| {
            let file = File::open(path).unwrap();
            Show::read(&file).unwrap().settle(&file, top)
        };
        let [old, new] = [packed(1), packed(2)];
        assert!(fs::metadata(&new).unwrap().len() < noise.len() as u64 + 9000);
        let first = settle(&old).unwrap();
        assert_eq!(fs::read(first.join("b/link/text")).unwrap(), text);
        assert_eq!(fs::read(first.join("b/noise")).unwrap(), noise);
        assert_eq!(fs::read(first.join("a/empty")).unwrap(), b"");
        fs::write(first.join("a/empty"), "same").unwrap();
        assert_eq!(settle(&old).unwrap(), first);
        assert_eq!(fs::read(first.join("a/empty")).unwrap(), b"same");
        let second = settle(&new).unwrap();
        let cache = top.join("kept");
        fs::create_dir_all(cache.join("m")).unwrap();
        fs::write(cache.join("m/two"), "own").unwrap();
        let show = Show::read(&File::open(&new).unwrap()).unwrap();
        assert!(show.watch);
        show.lend(&second, &cache).unwrap();
        assert_eq!(fs::read(cache.join("m/one/a")).unwrap(), b"one");
        assert_eq!(fs::read(cache.join("m/two")).unwrap(), b"own");
        fs::remove_file(cache.join("m/two")).unwrap();
        show.lend(&second, &cache).unwrap();
        assert_eq!(fs::read(cache.join("m/two")).unwrap(), b"two");
        let half = |fresh: &Path| fs::write(fresh.join("piece"), "half").and(Err(broken()));
        assert!(bring(&cache.join("m/three"), half).is_err());
        assert_eq!(fs::read_dir(cache.join("m")).unwrap().count(), 2);

        let whole = fs::read(&new).unwrap();
        fs::write(&new, &whole[..whole.len() - 1]).unwrap();
        assert!(Show::read(&File::open(&new).unwrap()).is_err());
    }

    #[test]
    fn a_show_that_was_not_started_for_a_month_makes_room_unless_it_runs() {
        let folder = tempfile::tempdir().unwrap();
        let top = folder.path();
        let starter = top.join("starter");
        fs::write(&starter, "start").unwrap();
        let program = Piece::new(PROGRAM.into(), Cargo::Text(b"run".into()), true);
        let pieces = [program.unwrap()];
        let start = |place: &str| {
            let path = top.join(format!("{place} file"));
            let mut out = File::create(&path).unwrap();
            pack(
                &starter,
                [place; 2],
                1,
                &pieces,
                Contents::default(),
                &mut out,
                |_| true,
            )
            .unwrap();
            let file = File::open(path).unwrap();
            Show::read(&file).unwrap().settle(&file, top).unwrap()
        };
        let first = start("runs");
        let [rests, fresh] = ["rests", "fresh"].map(|place| top.join(place).join("1"));
        for place in [&rests, &fresh] {
            fs::create_dir_all(place).unwrap();
            fs::write(place.join(PROGRAM), "run").unwrap();
            File::create(place.with_file_name(LOCK)).unwrap();
        }
        assert_eq!(running(top).as_deref(), Some("runs"));
        for place in [&first, &rests] {
            let lock = OpenOptions::new()
                .write(true)
                .open(place.with_file_name(LOCK));
            let old = SystemTime::now() - UNUSED - Duration::from_hours(1);
            lock.unwrap().set_modified(old).unwrap();
        }
        let night = start("night");
        assert_eq!(
            [night, first, fresh, rests].map(|place| place.exists()),
            [true, true, true, false]
        );
    }
}
