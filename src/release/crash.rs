use super::{
    follow::{back, continues, then, turn},
    home::{FRESH, Home, own},
    name, word,
};
use gemma_start::runs;
use semver::Version;
use std::{
    fs::{self, File},
    path::PathBuf,
    process::Command,
    sync::OnceLock,
};

static OPEN: OnceLock<File> = OnceLock::new();

fn mark(version: &Version) -> Option<PathBuf> {
    Some(dirs::runtime_dir()?.join(format!("gemma-{version}")))
}

pub fn crashed(version: &Version) -> bool {
    mark(version).is_some_and(|mark| mark.exists() && !runs(&mark))
}

fn forget() {
    if let Some(mark) = mark(&own()) {
        let _ = fs::remove_file(mark);
    }
}

pub fn begin() {
    if Home::here().is_some()
        && let Some(open) = mark(&own()).and_then(|mark| File::create(mark).ok())
        && open.lock_shared().is_ok()
    {
        let _ = OPEN.set(open);
    }
}

pub fn end() {
    if OPEN.get().is_some() {
        forget();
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
