use crate::editor::{self, blank, plain};
use gemma_shared::{Stamp, stir};
pub use gemma_shared::{Taken, put};
use std::{
    fs::{self, File},
    io::{self, Read as _, Seek as _},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const LEAST: u64 = 1 << 16;
const MOST: u64 = 1 << 22;
const QUICK: Duration = Duration::from_millis(250);

pub fn around(file: &Path) -> &Path {
    file.parent().unwrap_or(file)
}

pub fn recordings() -> io::Result<PathBuf> {
    let own = dirs::data_local_dir().ok_or(io::ErrorKind::NotFound)?;
    Ok(own.join("gemma").join("recordings"))
}

fn copy(mut from: &File, mut to: &File) -> io::Result<()> {
    from.rewind()?;
    let mut gulp = LEAST;
    loop {
        let start = Instant::now();
        if io::copy(&mut (&mut from).take(gulp), &mut to).map_err(plain)? == 0 {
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

pub fn discard(file: &File, path: &Path) {
    if Stamp::opened(file).is_ok_and(|stamp| stamp.is_at(path)) {
        let _ = fs::remove_file(path);
    }
}

pub fn carry<T>(
    file: &File,
    film: &Path,
    goal: &Path,
    taken: &Taken,
    hold: impl Fn(&File) -> io::Result<T>,
) -> io::Result<(PathBuf, Option<String>, T)> {
    let held = hold(file)?;
    match taken.publish_open(file, film, goal) {
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::CrossesDevices | io::ErrorKind::NotFound
            ) =>
        {
            drop(held)
        }
        done => return done.map(|(place, said)| (place, said, held)),
    }
    let source = Stamp::opened(file)?;
    let (draft, mut path) = blank(around(goal))?.into_parts();
    path.disable_cleanup(true);
    let finish = || {
        crate::saver::writing(&draft, || copy(file, &draft))?;
        let held = hold(&draft)?;
        if !Stamp::opened(file)?.same_version(&source) {
            return Err(io::Error::other(format!(
                "{} changed during the copy.",
                film.display()
            )));
        }
        let (place, said) = taken.publish_open(&draft, &path, goal)?;
        discard(file, film);
        Ok((place, said, held))
    };
    finish().inspect_err(|_| discard(&draft, &path))
}

pub fn aside(file: &File, made: &Path, goal: &Path) -> io::Result<PathBuf> {
    let projects = editor::projects().ok_or(io::ErrorKind::NotFound)?;
    fs::create_dir_all(&projects)?;
    let goal = projects.join(goal.file_name().unwrap_or_default());
    carry(file, made, &goal, &Taken::Next, |_| Ok(())).map(|(place, _, ())| place)
}

pub fn location(path: &Path) -> String {
    let full = std::path::absolute(path);
    full.as_deref().unwrap_or(path).display().to_string()
}
