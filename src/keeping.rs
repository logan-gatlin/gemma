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

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Taken {
    Replace,
    Refuse,
    Next,
}

impl Taken {
    pub fn replaced(replace: bool) -> Self {
        if replace { Self::Replace } else { Self::Refuse }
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

fn holds(place: &Path, own: &File) -> bool {
    let both = [fs::metadata(place), own.metadata()];
    let [Ok(there), Ok(own)] = both.map(|data| data.map(|data| Stamp::new(&data))) else {
        return false;
    };
    there == own || there.same_file(&own)
}

fn settle(made: &Path, place: &Path, replace: bool) -> io::Result<()> {
    let mut held = TempPath::try_from_path(made)?;
    held.disable_cleanup(true);
    let settled = if replace {
        held.persist(place)
    } else {
        held.persist_noclobber(place)
    };
    let Err(failure) = settled else { return Ok(()) };
    let known = [io::ErrorKind::AlreadyExists, io::ErrorKind::CrossesDevices];
    if replace || known.contains(&failure.error.kind()) {
        return Err(failure.error);
    }
    let own = File::create_new(place)?;
    let done = copy(made, &own);
    if !holds(place, &own) {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    done.inspect_err(|_| _ = fs::remove_file(place))?;
    let _ = fs::remove_file(made);
    Ok(())
}

pub fn put(made: &Path, goal: &Path, taken: Taken) -> io::Result<PathBuf> {
    let mut number = 1;
    loop {
        let place = numbered(goal, number);
        match settle(made, &place, taken == Taken::Replace) {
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
