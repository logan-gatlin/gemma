use crate::editor::{
    disk::{self, PATIENCE, Stamp, each},
    projects,
};
use std::{
    cmp::{Ordering, Reverse},
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
    time::SystemTime,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Folder,
    Project { folder: bool },
    File,
    Lost,
    Silent,
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub name: OsString,
    pub text: String,
    pub kind: Kind,
    pub changed: Option<SystemTime>,
    key: String,
}

impl Entry {
    fn new(name: OsString, kind: Kind) -> Self {
        let text = name.to_string_lossy().into_owned();
        Self {
            key: text.to_lowercase(),
            text,
            name,
            kind,
            changed: None,
        }
    }

    pub fn ending(&self) -> &str {
        let ending = self
            .key
            .rsplit_once('.')
            .filter(|(stem, _)| !stem.is_empty());
        ending.map_or("", |(_, ending)| ending)
    }

    fn hidden(&self) -> bool {
        self.key.starts_with('.')
    }
}

#[derive(Clone, Default)]
pub struct Listing {
    pub entries: Vec<Entry>,
    newest: Vec<u32>,
    pub whole: bool,
}

impl Listing {
    fn new(mut entries: Vec<Entry>, whole: bool) -> Self {
        let last = |entry: &Entry| entry.kind != Kind::Folder;
        entries.sort_by(|a, b| {
            let names = || natural(&a.key, &b.key).then_with(|| a.name.cmp(&b.name));
            last(a).cmp(&last(b)).then_with(names)
        });
        let mut newest: Vec<_> = (0..entries.len() as u32).collect();
        newest.sort_by_key(|&at| {
            let entry = &entries[at as usize];
            (last(entry), Reverse(entry.changed))
        });
        Self {
            entries,
            newest,
            whole,
        }
    }

    pub fn sift(&self, sieve: &Sieve) -> Vec<u32> {
        let fits = |at: &u32| sieve.lets(&self.entries[*at as usize]);
        if sieve.newest {
            self.newest.iter().copied().filter(fits).collect()
        } else {
            (0..self.entries.len() as u32).filter(fits).collect()
        }
    }

    pub fn left_out(&self, sieve: &Sieve) -> (usize, usize) {
        let hidden = self.entries.iter().filter(|entry| entry.hidden()).count();
        let hidden = if sieve.hidden { 0 } else { hidden };
        (hidden, self.entries.len() - hidden)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Sieve {
    pub query: String,
    pub endings: Vec<String>,
    pub all: bool,
    pub hidden: bool,
    pub newest: bool,
}

impl Sieve {
    fn lets(&self, entry: &Entry) -> bool {
        if !self.query.is_empty() && entry.key == self.query {
            return true;
        }
        let kind = match entry.kind {
            Kind::Folder | Kind::Project { .. } => true,
            Kind::File | Kind::Lost | Kind::Silent => {
                self.all || self.endings.iter().any(|e| e == entry.ending())
            }
        };
        kind && (self.hidden || !entry.hidden()) && entry.key.contains(&self.query)
    }

    pub fn best(&self, listing: &Listing, shown: &[u32]) -> usize {
        let key = |at: &u32| &listing.entries[*at as usize].key;
        let whole = shown.iter().position(|at| *key(at) == self.query);
        let start = || shown.iter().position(|at| key(at).starts_with(&self.query));
        whole.or_else(start).unwrap_or(0)
    }
}

pub fn natural(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a, b);
    loop {
        let digits = |text: &str| {
            let end = text.find(|c: char| !c.is_ascii_digit());
            end.unwrap_or(text.len())
        };
        let (own, other) = (digits(a), digits(b));
        if own > 0 && other > 0 {
            let numbers = [&a[..own], &b[..other]].map(|n| n.trim_start_matches('0'));
            let order = (numbers[0].len().cmp(&numbers[1].len())).then(numbers[0].cmp(numbers[1]));
            if order.is_ne() {
                return order;
            }
            (a, b) = (&a[own..], &b[other..]);
            continue;
        }
        let (mut left, mut right) = (a.chars(), b.chars());
        match (left.next(), right.next()) {
            (None, None) => return Ordering::Equal,
            (own, other) if own != other => return own.cmp(&other),
            _ => (a, b) = (left.as_str(), right.as_str()),
        }
    }
}

pub fn refusal(error: io::Error) -> String {
    match error.kind() {
        io::ErrorKind::NotFound => "This folder is not there.".into(),
        io::ErrorKind::PermissionDenied => "You may not look into this folder.".into(),
        io::ErrorKind::NotADirectory => "This is a file, not a folder.".into(),
        _ => format!("This folder cannot be read: {}.", disk::plain(error)),
    }
}

fn look(folder: &Path, entry: &Entry, projects: bool) -> Option<Entry> {
    let path = folder.join(&entry.name);
    let mut entry = entry.clone();
    let Ok(data) = fs::metadata(&path) else {
        entry.kind = Kind::Lost;
        return Some(entry);
    };
    entry.changed = data.modified().ok();
    entry.kind = if data.is_dir() {
        match projects && path.join(projects::USUAL).is_file() {
            true => Kind::Project { folder: true },
            false => Kind::Folder,
        }
    } else if projects && entry.ending() == "json" && projects::looks_right(&path) {
        Kind::Project { folder: false }
    } else {
        Kind::File
    };
    (data.is_dir() || data.is_file()).then_some(entry)
}

pub fn read(
    folder: &Path,
    projects: bool,
    mut tell: impl FnMut(Listing) -> bool,
    wanted: impl Fn() -> bool,
) -> io::Result<()> {
    let (mut sure, mut unsure) = (vec![], vec![]);
    for entry in fs::read_dir(folder)? {
        if !wanted() {
            return Ok(());
        }
        let entry = entry?;
        let kind = entry.file_type().ok();
        let name = entry.file_name();
        match kind {
            Some(kind) if kind.is_dir() => sure.push(Entry::new(name, Kind::Folder)),
            Some(kind) if kind.is_file() => sure.push(Entry::new(name, Kind::File)),
            _ => unsure.push(Entry::new(name, Kind::Silent)),
        }
    }
    if !tell(Listing::new(sure.clone(), false)) {
        return Ok(());
    }
    sure.append(&mut unsure);
    let own = folder.to_owned();
    let look = move |entry: &Entry| look(&own, entry, projects);
    let seen = each(sure.clone(), PATIENCE, look, &wanted);
    if wanted() {
        let known = sure.into_iter().zip(seen);
        let known = known.filter_map(|(entry, seen)| seen.unwrap_or(Some(entry)));
        tell(Listing::new(known.collect(), true));
    }
    Ok(())
}

pub struct Watch {
    folder: PathBuf,
    last: Option<Option<Stamp>>,
    settled: bool,
}

impl Watch {
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            last: None,
            settled: false,
        }
    }

    pub fn changed(&mut self, now: SystemTime) -> bool {
        let stamp = Stamp::of(&self.folder);
        let settled = stamp.as_ref().is_none_or(|stamp| stamp.settled(now));
        let changed = self.last.as_ref() != Some(&stamp) || settled && !self.settled;
        if changed {
            (self.last, self.settled) = (Some(stamp), settled);
        }
        changed
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::{ffi::OsStringExt as _, fs::symlink};

    fn whole(folder: &Path, projects: bool) -> Listing {
        let mut last = Listing::default();
        let hear = |listing| {
            last = listing;
            true
        };
        read(folder, projects, hear, || true).unwrap();
        assert!(last.whole);
        last
    }

    fn names(listing: &Listing, sieve: &Sieve) -> Vec<String> {
        let shown = listing.sift(sieve).into_iter();
        shown
            .map(|at| listing.entries[at as usize].text.clone())
            .collect()
    }

    #[test]
    fn a_folder_shows_what_fits_with_folders_first_and_numbers_in_order() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        for name in ["Zoo", "album 2", "album 10", ".cache"] {
            fs::create_dir(root.join(name)).unwrap();
        }
        for name in [
            "b.PNG",
            "a10.png",
            "a9.png",
            "notes.txt",
            ".secret.png",
            "日本.png",
        ] {
            fs::write(root.join(name), "").unwrap();
        }
        symlink(root.join("Zoo"), root.join("Yard")).unwrap();
        symlink(root.join("nowhere"), root.join("gone.png")).unwrap();
        symlink(root.join("loop.png"), root.join("loop.png")).unwrap();
        fs::write(root.join(OsString::from_vec(b"odd\xff.png".into())), "").unwrap();
        let listing = whole(root, false);
        let mut sieve = Sieve {
            endings: vec!["png".into()],
            ..Sieve::default()
        };
        let folders = ["album 2", "album 10", "Yard", "Zoo"];
        let files = [
            "a9.png",
            "a10.png",
            "b.PNG",
            "gone.png",
            "loop.png",
            "odd\u{fffd}.png",
        ];
        let all: Vec<_> = folders
            .into_iter()
            .chain(files)
            .chain(["日本.png"])
            .collect();
        assert_eq!(names(&listing, &sieve), all);
        assert_eq!(listing.left_out(&sieve), (2, 12));

        sieve.query = "a1".into();
        assert_eq!(names(&listing, &sieve), ["a10.png"]);
        sieve.query = "notes.txt".into();
        assert_eq!(names(&listing, &sieve), ["notes.txt"]);
        sieve.query = "o".into();
        let shown = listing.sift(&sieve);
        let best = shown[sieve.best(&listing, &shown)];
        assert_eq!(listing.entries[best as usize].text, "odd\u{fffd}.png");
        sieve.query.clear();
        (sieve.all, sieve.hidden) = (true, true);
        assert_eq!(names(&listing, &sieve).len(), 14);

        let lost = listing.entries.iter().filter(|e| e.kind == Kind::Lost);
        assert_eq!(lost.count(), 2);
        assert_eq!(
            natural("a07", "a7").then(natural("x2y", "x10")),
            Ordering::Less
        );
    }

    #[test]
    fn a_folder_is_read_again_when_something_in_it_has_changed() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path().join("shown");
        fs::create_dir(&root).unwrap();
        let mut watch = Watch::new(root.clone());
        let mut changed = |later| {
            let now = SystemTime::now() + std::time::Duration::from_secs(later);
            [watch.changed(now), watch.changed(now)]
        };
        assert_eq!(changed(0), [true, false]);
        assert_eq!(changed(9), [true, false]);
        fs::write(root.join("a"), "").unwrap();
        assert_eq!(changed(9), [true, false]);
        fs::rename(root.join("a"), root.join("b")).unwrap();
        assert_eq!(changed(9), [true, false]);
        fs::remove_dir_all(&root).unwrap();
        assert_eq!(changed(9), [true, false]);
        fs::create_dir(&root).unwrap();
        assert_eq!(changed(9), [true, false]);
    }

    #[test]
    fn projects_are_told_from_other_folders_and_files() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        let project = r#"{"graph": {"nodes": []}}"#;
        fs::create_dir(root.join("song")).unwrap();
        fs::write(root.join("song/workspace.json"), project).unwrap();
        fs::write(root.join("beat.json"), project).unwrap();
        fs::write(root.join("package.json"), "{}").unwrap();
        let listing = whole(root, true);
        assert_eq!(names(&listing, &Sieve::default()), ["beat.json", "song"]);
        let listing = whole(root, false);
        assert_eq!(names(&listing, &Sieve::default()), ["song"]);
    }

    #[test]
    fn a_folder_that_nobody_waits_for_is_given_up() {
        let folder = tempfile::tempdir().unwrap();
        for n in 0..50 {
            fs::write(folder.path().join(n.to_string()), "").unwrap();
        }
        let told = std::cell::Cell::new(0);
        let tell = |_| {
            told.set(told.get() + 1);
            true
        };
        let asked = std::cell::Cell::new(0);
        let wanted = || {
            asked.set(asked.get() + 1);
            asked.get() < 60
        };
        read(folder.path(), false, tell, wanted).unwrap();
        assert_eq!(told.get(), 1);
        let gone = read(&folder.path().join("gone"), false, |_| true, || true);
        assert_eq!(refusal(gone.unwrap_err()), "This folder is not there.");
        let file = read(&folder.path().join("1"), false, |_| true, || true);
        assert_eq!(refusal(file.unwrap_err()), "This is a file, not a folder.");
    }
}
