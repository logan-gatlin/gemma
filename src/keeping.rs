use crate::editor::{self, blank, plain};
use gemma_shared::{Stamp, stir};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{self, Read as _},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use tempfile::TempPath;

const LEAST: u64 = 1 << 16;
const MOST: u64 = 1 << 22;
const QUICK: Duration = Duration::from_millis(250);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Taken {
    Replace,
    Swap(Stamp),
    Refuse,
    Next,
}

impl Taken {
    pub fn agreed(old: Option<Stamp>) -> Self {
        old.map_or(Self::Refuse, Self::Swap)
    }

    fn replaces(&self, goal: &Path) -> bool {
        match self {
            Self::Replace => true,
            Self::Swap(old) => Stamp::of(goal).as_ref() == Some(old),
            Self::Refuse | Self::Next => false,
        }
    }
}

pub fn around(file: &Path) -> &Path {
    file.parent().unwrap_or(file)
}

pub fn recordings() -> io::Result<PathBuf> {
    let own = dirs::data_local_dir().ok_or(io::ErrorKind::NotFound)?;
    Ok(own.join("gemma").join("recordings"))
}

fn numbered(path: &Path, number: u32) -> PathBuf {
    if number == 1 {
        return path.to_owned();
    }
    let mut name = path.file_stem().unwrap_or_default().to_owned();
    name.push(format!(" {number}"));
    if let Some(ending) = path.extension() {
        name.push(".");
        name.push(ending);
    }
    path.with_file_name(name)
}

fn settle(made: &Path, place: &Path, replace: bool) -> io::Result<()> {
    let mut held = TempPath::try_from_path(made)?;
    held.disable_cleanup(true);
    let settled = if replace {
        held.persist(place)
    } else {
        held.persist_noclobber(place)
    };
    settled.map_err(|failure| failure.error)
}

pub fn put(made: &Path, goal: &Path, taken: Taken) -> io::Result<PathBuf> {
    let mut number = 1;
    loop {
        let place = numbered(goal, number);
        match settle(made, &place, taken.replaces(goal)) {
            Ok(()) => return Ok(place),
            Err(error) if taken != Taken::Next || error.kind() != io::ErrorKind::AlreadyExists => {
                return Err(plain(error));
            }
            Err(_) => number += 1,
        }
    }
}

fn copy(from: &Path, to: &File) -> io::Result<()> {
    let (from, mut to, mut gulp) = (File::open(from)?, to, LEAST);
    loop {
        let start = Instant::now();
        if io::copy(&mut (&from).take(gulp), &mut to).map_err(plain)? == 0 {
            return Ok(());
        }
        to.sync_data().map_err(plain)?;
        stir();
        gulp = if start.elapsed() < QUICK {
            MOST.min(2 * gulp)
        } else {
            LEAST.max(gulp / 2)
        };
    }
}

pub fn carry<T>(
    film: &Path,
    goal: &Path,
    hold: impl Fn(&dyn Fn() -> io::Result<PathBuf>) -> io::Result<T>,
) -> io::Result<T> {
    match hold(&|| put(film, goal, Taken::Next)) {
        Err(error) if error.kind() == io::ErrorKind::CrossesDevices => {}
        done => return done,
    }
    let draft = blank(around(goal))?;
    copy(film, draft.as_file())?;
    let draft = draft.into_temp_path();
    hold(&|| put(&draft, goal, Taken::Next))
}

pub fn aside(made: &Path, goal: &Path) -> io::Result<PathBuf> {
    let projects = editor::projects().ok_or(io::ErrorKind::NotFound)?;
    fs::create_dir_all(&projects)?;
    let goal = projects.join(goal.file_name().unwrap_or_default());
    carry(made, &goal, |put| put())
}

pub fn told(kept: &Path, goal: &Path) -> String {
    let name = kept.file_name().unwrap_or_default().display();
    let folder = kept.parent().filter(|_| kept.parent() != goal.parent());
    let place = folder.map_or_else(String::new, |folder| {
        if editor::projects().is_some_and(|projects| projects == folder) {
            " in your projects folder".into()
        } else {
            format!(" in {}", folder.display())
        }
    });
    format!("saved as {name}{place}.")
}

#[cfg(test)]
#[test]
fn only_the_file_that_someone_gave_up_is_replaced() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let [made, goal] = ["made", "goal"].map(|name| folder.path().join(name));
    fs::write(&made, "new").unwrap();
    fs::write(&goal, "old").unwrap();
    let agreed = Taken::agreed(Stamp::of(&goal));
    fs::write(&goal, "another").unwrap();
    let error = put(&made, &goal, agreed).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
    assert_eq!(fs::read_to_string(&goal).unwrap(), "another");
    let agreed = Taken::agreed(Stamp::of(&goal));
    assert_eq!(put(&made, &goal, agreed).unwrap(), goal);
    assert_eq!(fs::read_to_string(&goal).unwrap(), "new");
}
