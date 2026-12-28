use super::{
    called,
    follow::{back, then},
    home::Home,
    record::Folder,
};
use gemma_start::runs;
use std::{
    env,
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    process::{self, Command},
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
};

static OPEN: Mutex<Option<Mark>> = Mutex::new(None);
static STAYS: AtomicBool = AtomicBool::new(false);

struct Mark {
    place: PathBuf,
    held: File,
}

impl Mark {
    fn new(folder: &Path, program: &Folder, number: u32) -> io::Result<Self> {
        let name = format!("{}{number}", prefix(program));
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

fn prefix(Folder(program): &Folder) -> String {
    format!("gemma-{program}-")
}

fn folder() -> Option<PathBuf> {
    let own = (!cfg!(target_os = "linux")).then(env::temp_dir);
    dirs::runtime_dir().or(own)
}

pub(super) fn left(folder: &Path, program: &Folder) -> Vec<PathBuf> {
    let prefix = prefix(program);
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries
        .filter(|entry| entry.file_name().to_string_lossy().starts_with(&prefix))
        .map(|entry| entry.path())
        .filter(|mark| !runs(mark))
        .collect()
}

pub fn crashed(program: &Folder) -> bool {
    folder().is_some_and(|folder| !left(&folder, program).is_empty())
}

pub(super) fn forget(program: &Folder) {
    let left = folder().map(|folder| left(&folder, program));
    for mark in left.into_iter().flatten() {
        let _ = fs::remove_file(mark);
    }
}

pub fn begin() {
    if let Some((folder, me)) = folder().zip(Home::here().and_then(|home| home.me)) {
        forget(&me);
        open(&folder, &me);
    }
}

pub(super) fn open(folder: &Path, me: &Folder) {
    *OPEN.lock().unwrap() = Mark::new(folder, me, process::id()).ok();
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

pub(super) fn stay(stays: bool) {
    STAYS.store(stays, Relaxed);
}

pub fn end() {
    if let Some(mark) = OPEN.lock().unwrap().take()
        && !STAYS.load(Relaxed)
    {
        mark.end();
    }
}

pub struct Crash {
    pub(super) home: Home,
    pub(super) broken: Folder,
    pub(super) to: Folder,
    pub(super) held: File,
}

impl Crash {
    pub fn said(&self) -> [String; 2] {
        let [broken, to] = [&self.broken, &self.to].map(|folder| called(&folder.version()));
        [
            format!("{broken} crashed"),
            format!(
                "Open it again, or go back to {to}. \
                Projects that you saved since then may not open in {to}."
            ),
        ]
    }

    pub fn open_again(self) {
        forget(&self.broken);
        if let Some(me) = &self.home.me {
            then(Command::new(self.home.program(me)), None);
        }
    }

    pub fn go_back(self) {
        let Self {
            home,
            broken,
            to,
            held,
        } = self;
        let noted = home.change(|record| record.go_back(&broken, &to)).is_ok();
        if noted {
            forget(&broken);
        }
        then(back(&home.program(&to), &broken, noted), Some(held));
    }
}

#[test]
fn only_what_ended_without_a_word_has_crashed() {
    let folder = tempfile::tempdir().unwrap();
    let program = Folder("v0.0.1-a".into());
    let open = |number| Mark::new(folder.path(), &program, number).unwrap();
    let crashed = || left(folder.path(), &program).len();
    let [first, second, third] = [1, 2, 3].map(open);
    first.end();
    assert_eq!(crashed(), 0);
    second.held.unlock().unwrap();
    assert_eq!(crashed(), 1);
    third.end();
    assert_eq!(crashed(), 1);
    assert!(left(folder.path(), &Folder("v0.0.1-ab".into())).is_empty());
}
