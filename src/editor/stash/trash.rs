use crate::editor::packages;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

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
}

impl From<String> for Note {
    fn from(text: String) -> Self {
        let trashed = None;
        Self { text, trashed }
    }
}

impl Note {
    pub fn in_trash(name: &str, trashed: Option<Trashed>) -> Self {
        let text = format!("{name} is in the trash.");
        Self { text, trashed }
    }
}

impl Trashed {
    pub fn for_heir(self, heir: PathBuf) -> Self {
        let heir = Some(heir);
        Self { heir, ..self }
    }

    pub fn restore(self) -> io::Result<()> {
        let Self {
            from,
            to,
            heir,
            manifest,
        } = self;
        fs::symlink_metadata(&to)?;
        if let Some(heir) = heir {
            discard(&heir)?;
        }
        if fs::symlink_metadata(&from).is_ok() {
            let reason = "Something else has its place now. It stays in the trash.";
            return Err(io::Error::new(io::ErrorKind::AlreadyExists, reason));
        }
        fs::create_dir_all(from.parent().unwrap_or(&from))?;
        fs::rename(&to, &from)?;
        if let Some(Manifest {
            path,
            before,
            after,
        }) = manifest
            && let Err(error) = packages::write(&path, Some(&after), Some(&before))
        {
            fs::rename(&from, &to)?;
            return Err(error);
        }
        #[cfg(target_os = "linux")]
        if let (Some(bin), Some(name)) = (to.parent().and_then(Path::parent), to.file_name()) {
            let mut name = name.to_owned();
            name.push(".trashinfo");
            let _ = fs::remove_file(bin.join("info").join(name));
        }
        Ok(())
    }
}

pub fn discard(path: &Path) -> io::Result<Option<Trashed>> {
    if fs::symlink_metadata(path).is_err_and(|e| e.kind() == io::ErrorKind::NotFound) {
        return Ok(None);
    }
    let place = if path.is_symlink() {
        fs::remove_file(path).map(|()| None)
    } else {
        trash(path)
    };
    let place = place
        .map_err(|error| io::Error::other(format!("It could not go to the trash. {error}")))?;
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
