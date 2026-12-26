use std::{
    fs::{self, Metadata},
    path::Path,
    time::{Duration, SystemTime},
};

const RECENT: Duration = Duration::from_secs(3);

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Stamp {
    len: u64,
    modified: Option<SystemTime>,
    #[cfg(unix)]
    changed: (i64, i64),
    #[cfg(unix)]
    file: (u64, u64),
}

impl Stamp {
    pub fn of(path: &Path) -> Option<Self> {
        fs::metadata(path).ok().map(|data| Self::new(&data))
    }

    pub fn new(data: &Metadata) -> Self {
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;
        Self {
            len: data.len(),
            modified: data.modified().ok(),
            #[cfg(unix)]
            changed: (data.ctime(), data.ctime_nsec()),
            #[cfg(unix)]
            file: (data.dev(), data.ino()),
        }
    }

    pub fn settled(&self, now: SystemTime) -> bool {
        let old = |time: SystemTime| now.duration_since(time).is_ok_and(|age| age > RECENT);
        #[cfg(unix)]
        if !u64::try_from(self.changed.0)
            .is_ok_and(|seconds| old(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)))
        {
            return false;
        }
        self.modified.is_some_and(old)
    }

    #[cfg(unix)]
    pub fn same_file(&self, other: &Self) -> bool {
        self.file == other.file
    }

    #[cfg(not(unix))]
    pub fn same_file(&self, _: &Self) -> bool {
        false
    }

    #[cfg(unix)]
    pub fn mark(&self) -> Option<String> {
        Some(format!("{} {}", self.file.0, self.file.1))
    }

    #[cfg(not(unix))]
    pub fn mark(&self) -> Option<String> {
        None
    }
}

pub struct Watched {
    first: Option<Stamp>,
    newest: Option<Stamp>,
}

impl Watched {
    pub fn new(path: &Path) -> Self {
        let first = Stamp::of(path);
        Self {
            newest: first.clone(),
            first,
        }
    }

    pub fn changed(&mut self, path: &Path) -> bool {
        let now = Stamp::of(path);
        let rests = now == self.newest;
        self.newest = now;
        rests && self.newest != self.first
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::fs::File;

    #[test]
    fn a_file_put_in_the_place_of_a_twin_is_new_once_it_rests() {
        let folder = tempfile::tempdir().unwrap();
        let [old, new] = ["old", "new"].map(|name| folder.path().join(name));
        for path in [&old, &new] {
            fs::write(path, "same").unwrap();
            let file = File::options().write(true).open(path).unwrap();
            file.set_modified(SystemTime::UNIX_EPOCH).unwrap();
        }
        let mut watched = Watched::new(&old);
        assert!(!watched.changed(&old));
        fs::rename(new, &old).unwrap();
        assert_eq!([(); 2].map(|()| watched.changed(&old)), [false, true]);
    }
}
