use crate::editor::{
    disk::{self, PATIENCE, Stamp, each},
    projects,
};
use gemma_shared::{Real as _, system};
use serde::{Deserialize, Serialize};
use std::{
    cmp::{Ordering, Reverse},
    collections::HashMap,
    ffi::OsString,
    fs,
    io::{self, BufRead as _, BufReader, Write as _},
    path::{Component, Path, PathBuf},
    process::{ChildStdin, ChildStdout, Command, Stdio},
    time::{Duration, Instant, SystemTime},
};

const PORTION: Duration = Duration::from_millis(400);

#[derive(Clone, Copy, Debug, Hash, PartialEq, Serialize, Deserialize)]
pub enum Kind {
    Folder,
    Project { folder: bool },
    File,
    Lost,
    Silent,
    Odd,
}

impl Kind {
    pub fn is_folder(self) -> bool {
        matches!(self, Self::Folder | Self::Project { folder: true })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub name: OsString,
    pub text: String,
    pub kind: Kind,
    pub changed: Option<i128>,
    pub key: String,
}

impl Entry {
    fn new(name: OsString, kind: Kind) -> Self {
        let text = name.to_string_lossy().into_owned();
        let kind = match kind {
            Kind::File | Kind::Project { folder: false } if name.to_str().is_none() => Kind::Odd,
            kind => kind,
        };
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
        projects::apart(&self.key)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Listing {
    pub entries: Vec<Entry>,
    newest: Vec<u32>,
    pub whole: bool,
    pub package: bool,
    pub real: Option<PathBuf>,
}

impl Listing {
    fn new(mut entries: Vec<Entry>, whole: bool) -> Self {
        let last = |entry: &Entry| (entry.kind != Kind::Folder, entry.hidden());
        entries.sort_by(|a, b| {
            let names = || natural(&a.key, &b.key).then_with(|| a.name.cmp(&b.name));
            last(a).cmp(&last(b)).then_with(names)
        });
        let mut newest = vec![];
        if whole {
            newest.extend(0..entries.len() as u32);
            newest.sort_by_cached_key(|&at| {
                let entry = &entries[at as usize];
                (last(entry), Reverse(entry.changed))
            });
        }
        let manifest = |entry: &Entry| entry.name == "package.json" && entry.kind == Kind::File;
        Self {
            package: whole && entries.iter().any(manifest),
            entries,
            newest,
            whole,
            real: None,
        }
    }

    pub fn sift(&self, sieve: &Sieve) -> Vec<u32> {
        let fits = |at: &u32| sieve.lets(&self.entries[*at as usize]);
        if sieve.newest && self.whole {
            self.newest.iter().copied().filter(fits).collect()
        } else {
            (0..self.entries.len() as u32).filter(fits).collect()
        }
    }

    pub fn left_out(&self, sieve: &Sieve) -> Left {
        let mut left = Left::default();
        for entry in &self.entries {
            if entry.hidden() && !sieve.all {
                left.hidden += 1;
            } else if !sieve.suits(entry) {
                left.barred += 1;
            }
        }
        left
    }

    pub fn fresh(&self) -> String {
        let taken: std::collections::HashSet<_> = self
            .entries
            .iter()
            .map(|entry| entry.key.as_str())
            .collect();
        let names = (2..).map(|n| format!("New folder {n}"));
        let mut names = std::iter::once("New folder".to_owned()).chain(names);
        names
            .find(|name| !taken.contains(name.to_lowercase().as_str()))
            .expect("endless names")
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Left {
    pub hidden: usize,
    pub barred: usize,
}

impl Left {
    pub fn any(self) -> bool {
        self.hidden + self.barred > 0
    }
}

#[derive(Clone, Debug, Default)]
pub struct Sieve {
    pub endings: Vec<String>,
    pub every: bool,
    pub all: bool,
    pub newest: bool,
    exact: bool,
    spelled: OsString,
    query: String,
}

impl Sieve {
    pub fn seek(&mut self, text: &str, exact: bool) {
        (self.spelled, self.query) = (text.into(), text.to_lowercase());
        self.exact = exact;
    }

    pub fn seeks(&self) -> bool {
        !self.query.is_empty()
    }

    fn lets(&self, entry: &Entry) -> bool {
        if self.seeks() && entry.key == self.query {
            return true;
        }
        self.suits(entry) && (self.all || !entry.hidden()) && entry.key.contains(&self.query)
    }

    fn suits(&self, entry: &Entry) -> bool {
        match entry.kind {
            Kind::Folder | Kind::Project { .. } => true,
            Kind::File | Kind::Lost | Kind::Silent | Kind::Odd => {
                self.every || self.all || self.endings.iter().any(|e| e == entry.ending())
            }
        }
    }

    pub fn best(&self, listing: &Listing, shown: &[u32]) -> Option<usize> {
        let place = |fits: &dyn Fn(&Entry) -> bool| {
            let mut shown = shown.iter();
            shown.position(|at| fits(&listing.entries[*at as usize]))
        };
        let own = place(&|entry| entry.name == self.spelled);
        if self.exact {
            return own;
        }
        own.or_else(|| place(&|entry| entry.key == self.query))
            .or_else(|| place(&|entry| entry.key.starts_with(&self.query)))
            .or(Some(0))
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

fn look(path: &Path, projects: bool) -> Option<Entry> {
    let name = path.file_name()?;
    let entry = |kind| Entry::new(name.to_owned(), kind);
    let Ok(data) = fs::metadata(path) else {
        return Some(entry(Kind::Lost));
    };
    let json = || entry(Kind::File).ending() == "json";
    let kind = if data.is_dir() {
        match projects && path.join(projects::USUAL).is_file() {
            true => Kind::Project { folder: true },
            false => Kind::Folder,
        }
    } else if projects && json() && projects::looks_right(path) {
        Kind::Project { folder: false }
    } else {
        Kind::File
    };
    let changed = if kind == (Kind::Project { folder: true }) {
        fs::metadata(path.join(projects::USUAL))
            .ok()?
            .modified()
            .ok()
    } else {
        data.modified().ok()
    };
    let changed = changed.map(|time| match time.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(after) => after.as_nanos() as i128,
        Err(before) => -(before.duration().as_nanos() as i128),
    });
    (data.is_dir() || data.is_file()).then(|| Entry {
        changed,
        ..entry(kind)
    })
}

pub fn read(
    folder: &Path,
    projects: bool,
    mut part: impl FnMut(&[Entry]) -> bool,
    wanted: impl Fn() -> bool,
) -> io::Result<Option<Listing>> {
    let (mut sure, mut unsure) = (vec![], vec![]);
    let (mut told, mut pause) = (Instant::now(), PORTION);
    for entry in fs::read_dir(folder)? {
        if !wanted() {
            return Ok(None);
        }
        let entry = entry?;
        let kind = entry.file_type().ok();
        let name = entry.file_name();
        match kind {
            Some(kind) if kind.is_dir() => sure.push(Entry::new(name, Kind::Folder)),
            Some(kind) if kind.is_file() => sure.push(Entry::new(name, Kind::File)),
            _ => unsure.push(Entry::new(name, Kind::Silent)),
        }
        if told.elapsed() > pause {
            if !part(&sure) {
                return Ok(None);
            }
            (told, pause) = (Instant::now(), pause * 2);
        }
    }
    if !part(&sure) {
        return Ok(None);
    }
    sure.append(&mut unsure);
    let paths = sure.iter().map(|entry| folder.join(&entry.name)).collect();
    let seen = each(paths, PATIENCE, move |path| look(path, projects), &wanted);
    if !wanted() {
        return Ok(None);
    }
    let known = sure.into_iter().zip(seen);
    let known = known.filter_map(|(entry, seen)| seen.unwrap_or(Some(entry)));
    Ok(Some(Listing::new(known.collect(), true)))
}

type Facts = (Kind, Option<i128>);

pub fn above(folder: &Path) -> bool {
    let mut parts = folder.components();
    parts.any(|part| part == Component::ParentDir)
}

type News = Result<Listing, String>;

pub fn inspect() -> io::Result<()> {
    let mut words = std::env::args_os().skip(2);
    let folder = words.next().ok_or(io::ErrorKind::InvalidInput)?;
    let mut watch = Watch::new(folder.into(), words.next().is_some());
    let stdin = io::stdin();
    let say = |news: Option<News>| -> io::Result<()> {
        let mut out = io::stdout().lock();
        serde_json::to_writer(&mut out, &news)?;
        writeln!(out)
    };
    for line in stdin.lock().lines() {
        let (near, partial): (Vec<OsString>, bool) = serde_json::from_str(&line?)?;
        watch.look(&near, partial, |news| say(Some(news)).is_ok(), || true);
        say(None)?;
    }
    Ok(())
}

pub struct Reader {
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    alive: std::sync::mpsc::Sender<()>,
}

impl Reader {
    pub fn new(folder: &Path, projects: bool) -> io::Result<Self> {
        let mut command = Command::new(system::own()?);
        command.arg("inspect-folder").arg(folder);
        if projects {
            command.arg("projects");
        }
        let mut child = system::unseen(&mut command)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let input = child.stdin.take().unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        let alive = disk::guard(child)?;
        Ok(Self {
            input,
            output,
            alive,
        })
    }

    pub fn look(
        &mut self,
        near: &[OsString],
        partial: bool,
        tell: impl Fn(News) -> bool,
    ) -> io::Result<()> {
        let _ = self.alive.send(());
        serde_json::to_writer(&mut self.input, &(near, partial))?;
        writeln!(self.input)?;
        let mut line = String::new();
        loop {
            line.clear();
            self.output.read_line(&mut line)?;
            let Some(news) = serde_json::from_str::<Option<News>>(&line)? else {
                return Ok(());
            };
            if !tell(news) {
                return Err(io::ErrorKind::Interrupted.into());
            }
            let _ = self.alive.send(());
        }
    }
}

pub struct Watch {
    folder: PathBuf,
    projects: bool,
    real: Option<PathBuf>,
    last: Option<Option<Stamp>>,
    settled: bool,
    known: HashMap<OsString, Facts>,
}

impl Watch {
    pub fn new(folder: PathBuf, projects: bool) -> Self {
        Self {
            folder,
            projects,
            real: None,
            last: None,
            settled: false,
            known: HashMap::new(),
        }
    }

    pub fn look(
        &mut self,
        near: &[OsString],
        partial: bool,
        tell: impl Fn(Result<Listing, String>) -> bool,
        wanted: impl Fn() -> bool,
    ) {
        if self.real.is_none() && above(&self.folder) {
            match self.folder.real() {
                Ok(real) => {
                    self.folder.clone_from(&real);
                    self.real = Some(real);
                }
                Err(error) => {
                    tell(Err(refusal(error)));
                    return;
                }
            }
        }
        let real = self.real.clone();
        let tell = |news: Result<Listing, String>| {
            let real = real.clone();
            tell(news.map(|listing| Listing { real, ..listing }))
        };
        let first = partial && self.last.is_none();
        let changed = self.changed(SystemTime::now());
        if !changed && !self.altered(near, &wanted) {
            return;
        }
        let part = |entries: &[Entry]| !first || tell(Ok(Listing::new(entries.to_vec(), false)));
        let known = match read(&self.folder, self.projects, part, &wanted) {
            Ok(None) => return,
            Ok(Some(listing)) => {
                let facts = |entry: &Entry| (entry.name.clone(), (entry.kind, entry.changed));
                let known = listing.entries.iter().map(facts).collect();
                tell(Ok(listing));
                known
            }
            Err(error) => {
                tell(Err(refusal(error)));
                HashMap::new()
            }
        };
        self.known = known;
    }

    fn altered(&self, near: &[OsString], wanted: impl Fn() -> bool) -> bool {
        let near: Vec<_> = near
            .iter()
            .filter_map(|name| self.known.get_key_value(name))
            .collect();
        let paths = near
            .iter()
            .map(|(name, _)| self.folder.join(name))
            .collect();
        let projects = self.projects;
        let seen = each(paths, PATIENCE, move |path| look(path, projects), wanted);
        let mut seen = near.into_iter().zip(seen);
        seen.any(|((_, known), seen)| {
            let facts = seen.map(|seen| seen.map(|entry| (entry.kind, entry.changed)));
            facts.is_some_and(|facts| facts != Some(*known))
        })
    }

    fn changed(&mut self, now: SystemTime) -> bool {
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
        let listing = read(folder, projects, |_| true, || true).unwrap().unwrap();
        assert!(listing.whole);
        listing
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
            "B.png",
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
            "B.png",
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
        let (hidden, barred) = (2, 1);
        assert_eq!(listing.left_out(&sieve), Left { hidden, barred });

        sieve.seek("a1", false);
        assert_eq!(names(&listing, &sieve), ["a10.png"]);
        sieve.seek("notes.txt", false);
        assert_eq!(names(&listing, &sieve), ["notes.txt"]);
        let best = |sieve: &Sieve| {
            let shown = listing.sift(sieve);
            let best = shown[sieve.best(&listing, &shown).unwrap()];
            &listing.entries[best as usize]
        };
        sieve.seek("o", false);
        assert_eq!(best(&sieve).text, "odd\u{fffd}.png");
        assert_eq!(best(&sieve).kind, Kind::Odd);
        for spelled in ["B.png", "b.PNG"] {
            sieve.seek(spelled, false);
            assert_eq!(best(&sieve).text, spelled);
        }
        sieve.seek("", false);
        sieve.all = true;
        let all = names(&listing, &sieve);
        assert_eq!(
            (all.len(), &*all[4], &*all[14]),
            (15, ".cache", ".secret.png")
        );
        assert_eq!(listing.left_out(&sieve), Left::default());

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
        let mut watch = Watch::new(root.clone(), false);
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
    fn a_file_in_sight_that_is_written_anew_is_seen() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("a");
        fs::write(&file, "").unwrap();
        let age = |file: &Path, seconds| {
            let time = SystemTime::now() - Duration::from_secs(seconds);
            fs::File::open(file).unwrap().set_modified(time).unwrap();
        };
        let mut watch = Watch::new(folder.path().to_owned(), false);
        let told = std::cell::Cell::new(0);
        let tell = |news: Result<Listing, String>| {
            told.set(told.get() + usize::from(news.unwrap().whole));
            true
        };
        let near = ["a".into(), "gone".into()];
        let mut look = || {
            watch.look(&near, true, tell, || true);
            told.take()
        };
        assert_eq!([look(), look()], [1, 0]);
        age(&file, 60);
        assert_eq!([look(), look()], [1, 0]);
    }

    #[test]
    fn projects_are_told_from_other_folders_and_files() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        let project = r#"{"nodes":{}}"#;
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
        let part = |_: &[Entry]| {
            told.set(told.get() + 1);
            true
        };
        let asked = std::cell::Cell::new(0);
        let wanted = || {
            asked.set(asked.get() + 1);
            asked.get() < 60
        };
        let listing = read(folder.path(), false, part, wanted).unwrap();
        assert_eq!((told.get(), listing.is_none()), (1, true));
        let gone = read(&folder.path().join("gone"), false, |_| true, || true);
        assert_eq!(refusal(gone.unwrap_err()), "This folder is not there.");
        let file = read(&folder.path().join("1"), false, |_| true, || true);
        assert_eq!(refusal(file.unwrap_err()), "This is a file, not a folder.");
    }
}
