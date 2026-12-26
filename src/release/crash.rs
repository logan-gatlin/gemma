use super::{
    follow::{back, continues, then, turn},
    home::{FRESH, Home, own},
    name, word,
};
use gemma_start::runs;
use semver::Version;
use std::{
    env,
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    process::{self, Command},
    sync::Mutex,
};

static OPEN: Mutex<Option<Mark>> = Mutex::new(None);

struct Mark {
    place: PathBuf,
    held: File,
}

impl Mark {
    fn new(folder: &Path, version: &Version, number: u32) -> io::Result<Self> {
        let name = format!("{}{number}", prefix(version));
        let fresh = folder.join(format!(".{name}"));
        let held = File::create(&fresh)?;
        held.lock_shared()?;
        let place = folder.join(name);
        fs::rename(fresh, &place)?;
        Ok(Self { place, held })
    }

    fn end(self) {
        let _ = fs::remove_file(self.place);
    }
}

fn prefix(version: &Version) -> String {
    format!("gemma-{version}-")
}

fn folder() -> Option<PathBuf> {
    let own = (!cfg!(target_os = "linux")).then(env::temp_dir);
    dirs::runtime_dir().or(own)
}

fn left(folder: &Path, version: &Version) -> Vec<PathBuf> {
    let prefix = prefix(version);
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries
        .filter(|entry| entry.file_name().to_string_lossy().starts_with(&prefix))
        .map(|entry| entry.path())
        .filter(|mark| !runs(mark))
        .collect()
}

pub fn crashed(version: &Version) -> bool {
    folder().is_some_and(|folder| !left(&folder, version).is_empty())
}

fn forget() {
    let left = folder().map(|folder| left(&folder, &own()));
    for mark in left.into_iter().flatten() {
        let _ = fs::remove_file(mark);
    }
}

pub fn begin() {
    if let Some(folder) = folder().filter(|_| Home::here().is_some()) {
        forget();
        *OPEN.lock().unwrap() = Mark::new(&folder, &own(), process::id()).ok();
    }
}

pub fn fault(text: &str) {
    use io::Write as _;
    let open = OPEN.lock().unwrap();
    if let Some(mark) = open.as_ref() {
        eprintln!("{text}");
        let _ = writeln!(&mark.held, "{text}");
    } else {
        gemma_start::fault(text);
    }
}

pub fn end() {
    if let Some(mark) = OPEN.lock().unwrap().take() {
        mark.end();
    }
}

pub struct Crash {
    home: Home,
    before: Version,
}

impl Crash {
    pub fn last() -> Option<Self> {
        let home = Home::here().filter(|_| !continues() && crashed(&own()))?;
        let before = home.before()?;
        Some(Self { home, before })
    }

    pub fn said(&self) -> [String; 2] {
        let (own, before) = (name(), word(&self.before.to_string()).to_owned());
        [
            format!("{own} crashed"),
            format!(
                "Open it again, or go back to {before}. \
                Projects that you saved since then may not open in {before}."
            ),
        ]
    }

    pub fn open_again(self) {
        forget();
        let mut program = Command::new(self.home.program(&own()));
        program.env_remove(FRESH);
        then(program);
    }

    pub fn go_back(self) {
        let _ = self.home.refuse(&own());
        let _ = turn(&self.home, &self.before);
        forget();
        then(back(
            &self.home,
            &self.before,
            format!("{} crashed", name()),
        ));
    }
}

#[test]
fn only_what_ended_without_a_word_has_crashed() {
    let folder = tempfile::tempdir().unwrap();
    let version = Version::new(0, 0, 1);
    let open = |number| Mark::new(folder.path(), &version, number).unwrap();
    let crashed = || left(folder.path(), &version).len();
    let [first, second, third] = [1, 2, 3].map(open);
    first.end();
    assert_eq!(crashed(), 0);
    second.held.unlock().unwrap();
    assert_eq!(crashed(), 1);
    third.end();
    assert_eq!(crashed(), 1);
    assert!(left(folder.path(), &Version::new(0, 0, 10)).is_empty());
}
