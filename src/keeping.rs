use crate::editor::{self, blank, plain};
use gemma_shared::{Stamp, publish, publish_beside, stir};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{self, Read as _},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use tempfile::{PathPersistError, TempPath};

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
}

pub fn around(file: &Path) -> &Path {
    file.parent().unwrap_or(file)
}

pub fn recordings() -> io::Result<PathBuf> {
    let own = dirs::data_local_dir().ok_or(io::ErrorKind::NotFound)?;
    Ok(own.join("gemma").join("recordings"))
}

pub fn put(
    made: TempPath,
    goal: &Path,
    taken: &Taken,
) -> Result<(PathBuf, Option<String>), PathPersistError> {
    let approved = match taken {
        Taken::Next => return Ok((publish_beside(made, goal)?, None)),
        Taken::Replace => Stamp::entry(goal).ok(),
        Taken::Swap(shown) => Some(shown.clone()),
        Taken::Refuse => None,
    };
    let said = publish(made, goal, approved.as_ref())?;
    Ok((goal.to_owned(), said))
}

pub fn lend<T>(
    made: &Path,
    put: impl FnOnce(TempPath) -> Result<T, PathPersistError>,
) -> io::Result<T> {
    put(TempPath::try_from_path(made)?).map_err(|mut failure| {
        failure.path.disable_cleanup(true);
        plain(failure.error)
    })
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
    hold: impl Fn() -> io::Result<T>,
) -> io::Result<(PathBuf, T)> {
    let held = hold()?;
    match lend(film, |film| publish_beside(film, goal)) {
        Err(error) if error.kind() == io::ErrorKind::CrossesDevices => drop(held),
        done => return Ok((done?, held)),
    }
    let draft = blank(around(goal))?;
    let source = Stamp::entry(film)?;
    copy(film, draft.as_file())?;
    let held = hold()?;
    if Stamp::entry(film)? != source {
        return Err(io::Error::other(format!(
            "{} changed during the copy.",
            film.display()
        )));
    }
    let place = publish_beside(draft.into_temp_path(), goal)?;
    if Stamp::entry(film).is_ok_and(|now| now == source) {
        let _ = fs::remove_file(film);
    }
    Ok((place, held))
}

pub fn aside(made: &Path, goal: &Path) -> io::Result<PathBuf> {
    let projects = editor::projects().ok_or(io::ErrorKind::NotFound)?;
    fs::create_dir_all(&projects)?;
    let goal = projects.join(goal.file_name().unwrap_or_default());
    carry(made, &goal, || Ok(())).map(|(place, ())| place)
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
