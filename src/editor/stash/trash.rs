#[cfg(windows)]
mod recycle;

use crate::editor::packages;
use gemma_shared::system;
#[cfg(all(not(test), windows))]
use recycle::trash;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

const STUCK: &str = "It could not come back from the trash.";
const OCCUPIED: &str = "Something else has its place now. It stays in the trash.";

#[derive(Clone, Debug, PartialEq)]
pub struct Trashed {
    from: PathBuf,
    to: PathBuf,
    heir: Option<PathBuf>,
    pub manifest: Option<Manifest>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Manifest {
    pub path: PathBuf,
    pub before: String,
    pub after: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub text: String,
    pub trashed: Option<Trashed>,
    pub cards: Vec<String>,
}

impl From<String> for Note {
    fn from(text: String) -> Self {
        Self {
            text,
            trashed: None,
            cards: vec![],
        }
    }
}

impl Note {
    pub fn in_trash(name: &str, trashed: Option<Trashed>) -> Self {
        Self {
            trashed,
            ..format!("{name} is in the trash.").into()
        }
    }
}

impl Trashed {
    pub fn for_heir(self, heir: PathBuf) -> Self {
        let heir = Some(heir);
        Self { heir, ..self }
    }

    pub fn restore(self) -> io::Result<Option<String>> {
        let Self {
            from,
            to,
            heir,
            manifest,
        } = self;
        fs::symlink_metadata(&to).map_err(plain("It is no longer in the trash."))?;
        if let Some(heir) = heir {
            discard(&heir)?;
        }
        let back = fs::create_dir_all(from.parent().unwrap_or(&from))
            .and_then(|()| system::put(&to, &from));
        back.map_err(|error| match error.kind() {
            io::ErrorKind::AlreadyExists => plain(OCCUPIED)(error),
            _ => plain(STUCK)(error),
        })?;
        let named = manifest.map(|manifest| {
            let (before, after) = (&*manifest.before, &*manifest.after);
            packages::write(&manifest.path, Some(after), Some(before))
        });
        let named = named.transpose().map_err(|error| {
            let back = system::put(&from, &to).err();
            plain(STUCK)(back.unwrap_or(error))
        })?;
        forget(&to);
        Ok(named.and_then(|named| named.beside))
    }
}

fn plain(text: &'static str) -> impl Fn(io::Error) -> io::Error {
    move |error| {
        eprintln!("Gemma: {text} {error}");
        io::Error::new(error.kind(), text)
    }
}

fn forget(place: &Path) {
    let name = place.file_name().unwrap_or_default().to_string_lossy();
    let note = if cfg!(windows) {
        let name = name.strip_prefix("$R");
        name.map(|name| place.with_file_name(format!("$I{name}")))
    } else if cfg!(target_os = "linux") {
        let bin = place.parent().and_then(Path::parent);
        bin.map(|bin| bin.join("info").join(format!("{name}.trashinfo")))
    } else {
        None
    };
    if let Some(note) = note {
        let _ = fs::remove_file(note);
    }
}

pub fn discard(path: &Path) -> io::Result<Option<Trashed>> {
    if fs::symlink_metadata(path).is_err_and(|e| e.kind() == io::ErrorKind::NotFound) {
        return Ok(None);
    }
    let place = if path.is_symlink() {
        let gone = fs::remove_file(path).or_else(|_| fs::remove_dir(path));
        gone.map(|()| None)
    } else {
        trash(path)
    };
    let place = place.map_err(plain("It could not go to the trash."))?;
    Ok(place.filter(|to| to != path && to.exists()).map(|to| {
        let from = path.to_owned();
        Trashed {
            from,
            to,
            heir: None,
            manifest: None,
        }
    }))
}

#[cfg(test)]
fn trash(path: &Path) -> io::Result<Option<PathBuf>> {
    let bin = tempfile::Builder::new()
        .prefix("test-trash-")
        .tempdir_in("target")?;
    let to = bin.keep().join(path.file_name().unwrap_or_default());
    fs::rename(path, &to)?;
    Ok(Some(to))
}

#[cfg(all(not(test), target_os = "linux"))]
fn trash(path: &Path) -> io::Result<Option<PathBuf>> {
    use std::os::fd::AsRawFd as _;
    let file = fs::File::open(path)?;
    let trashed = ashpd::desktop::trash::trash_file(&file);
    futures::executor::block_on(trashed).map_err(io::Error::other)?;
    Ok(fs::read_link(format!("/proc/self/fd/{}", file.as_raw_fd())).ok())
}

#[cfg(all(not(test), target_os = "macos"))]
fn trash(path: &Path) -> io::Result<Option<PathBuf>> {
    use objc2_foundation::{NSFileManager, NSURL};
    let url = NSURL::from_file_path(path).ok_or(io::ErrorKind::InvalidInput)?;
    let mut place = None;
    NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(&url, Some(&mut place))
        .map_err(|error| io::Error::other(error.localizedDescription().to_string()))?;
    Ok(place.and_then(|url| url.to_file_path()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_comes_back_from_the_trash_never_replaces_anything() {
        let folder = tempfile::tempdir_in("target").unwrap();
        let path = folder.path().join("shelf/glow");
        fs::create_dir_all(&path).unwrap();
        fs::write(path.join("a"), "one").unwrap();
        let trashed = discard(&path).unwrap().unwrap();
        fs::remove_dir(path.parent().unwrap()).unwrap();
        trashed.clone().restore().unwrap();
        assert_eq!(fs::read_to_string(path.join("a")).unwrap(), "one");
        let trashed = discard(&path).unwrap().unwrap();
        fs::write(&path, "two").unwrap();
        assert!(trashed.restore().is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "two");
        assert_eq!(discard(&folder.path().join("gone")).unwrap(), None);

        let trashed = discard(&path).unwrap().unwrap().for_heir(path.clone());
        fs::write(&path, "three").unwrap();
        trashed.clone().restore().unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "two");
        assert!(trashed.restore().is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "two");
    }
}
