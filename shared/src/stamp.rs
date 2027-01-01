use serde::{Deserialize, Serialize};
#[cfg(unix)]
use std::os::unix::fs::MetadataExt as _;
use std::{
    fs::{self, File},
    io,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

const RECENT: i64 = 3;

type Moment = (i64, i64);

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Stamp {
    len: u64,
    modified: Moment,
    changed: Moment,
    file: (u64, u64),
}

impl Stamp {
    pub fn number(&self) -> u64 {
        self.file.1
    }

    pub fn bytes(&self) -> u64 {
        self.len
    }

    pub fn of(path: &Path) -> Option<Self> {
        Self::read(path).ok()
    }

    pub fn read(path: &Path) -> io::Result<Self> {
        Ok(Self::look(path, true)?.0)
    }

    pub fn entry(path: &Path) -> io::Result<Self> {
        match Self::look(path, false)? {
            (_, true) => Err(io::ErrorKind::IsADirectory.into()),
            (stamp, false) => Ok(stamp),
        }
    }

    #[cfg(unix)]
    fn look(path: &Path, through: bool) -> io::Result<(Self, bool)> {
        let look = if through {
            fs::metadata
        } else {
            fs::symlink_metadata
        };
        Ok(Self::metadata(&look(path)?))
    }

    #[cfg(unix)]
    fn metadata(data: &fs::Metadata) -> (Self, bool) {
        let stamp = Self {
            len: data.len(),
            modified: (data.mtime(), data.mtime_nsec()),
            changed: (data.ctime(), data.ctime_nsec()),
            file: (data.dev(), data.ino()),
        };
        (stamp, data.is_dir())
    }

    #[cfg(unix)]
    pub fn opened(file: &File) -> io::Result<Self> {
        Ok(Self::metadata(&file.metadata()?).0)
    }

    #[cfg(windows)]
    fn look(path: &Path, through: bool) -> io::Result<(Self, bool)> {
        use std::os::windows::fs::OpenOptionsExt as _;
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES,
        };
        let itself = if through {
            0
        } else {
            FILE_FLAG_OPEN_REPARSE_POINT
        };
        let file = File::options()
            .access_mode(FILE_READ_ATTRIBUTES)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | itself)
            .open(path)?;
        Self::handle(&file)
    }

    #[cfg(windows)]
    pub fn opened(file: &File) -> io::Result<Self> {
        Ok(Self::handle(file)?.0)
    }

    #[cfg(windows)]
    fn handle(file: &File) -> io::Result<(Self, bool)> {
        use std::{mem::zeroed, os::windows::io::AsRawHandle as _};
        use windows_sys::Win32::Storage::FileSystem::{
            BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_DIRECTORY, FILE_BASIC_INFO, FileBasicInfo,
            GetFileInformationByHandle, GetFileInformationByHandleEx,
        };
        const EPOCH: i64 = 116_444_736_000_000_000;
        const SECOND: i64 = 10_000_000;
        let handle = file.as_raw_handle();
        let size = size_of::<FILE_BASIC_INFO>() as u32;
        let (facts, times) = unsafe {
            let mut facts = zeroed::<BY_HANDLE_FILE_INFORMATION>();
            let mut times = zeroed::<FILE_BASIC_INFO>();
            let into = (&raw mut times).cast();
            if GetFileInformationByHandle(handle, &raw mut facts) == 0
                || GetFileInformationByHandleEx(handle, FileBasicInfo, into, size) == 0
            {
                return Err(io::Error::last_os_error());
            }
            (facts, times)
        };
        let whole = |high: u32, low: u32| u64::from(high) << 32 | u64::from(low);
        let moment = |ticks: i64| {
            let ticks = ticks - EPOCH;
            (ticks.div_euclid(SECOND), ticks.rem_euclid(SECOND) * 100)
        };
        let stamp = Self {
            len: whole(facts.nFileSizeHigh, facts.nFileSizeLow),
            modified: moment(times.LastWriteTime),
            changed: moment(times.ChangeTime),
            file: (
                facts.dwVolumeSerialNumber.into(),
                whole(facts.nFileIndexHigh, facts.nFileIndexLow),
            ),
        };
        Ok((
            stamp,
            facts.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY != 0,
        ))
    }

    #[cfg(not(any(unix, windows)))]
    fn look(_: &Path, _: bool) -> io::Result<(Self, bool)> {
        Err(io::ErrorKind::Unsupported.into())
    }

    #[cfg(not(any(unix, windows)))]
    pub fn opened(_: &File) -> io::Result<Self> {
        Err(io::ErrorKind::Unsupported.into())
    }

    pub fn is_at(&self, path: &Path) -> bool {
        fs::symlink_metadata(path).is_ok_and(|data| data.is_file())
            && Self::entry(path).is_ok_and(|now| self.same_file(&now))
    }

    pub fn settled(&self, now: SystemTime) -> bool {
        let now = now.duration_since(UNIX_EPOCH).unwrap_or_default();
        let now = now.as_secs() as i64;
        let mut times = [self.modified, self.changed].into_iter();
        times.all(|(seconds, _)| now - seconds > RECENT)
    }

    pub fn same_file(&self, other: &Self) -> bool {
        self.file == other.file
    }

    pub fn same_number(&self, other: &Self) -> bool {
        self.file.1 == other.file.1
    }

    pub fn same_volume(one: &Path, other: &Path) -> io::Result<bool> {
        let (one, _) = Self::look(one, true)?;
        let (other, _) = Self::look(other, true)?;
        Ok(one.file.0 == other.file.0)
    }

    pub fn same_version(&self, other: &Self) -> bool {
        self.same_file(other) && (self.len, self.modified) == (other.len, other.modified)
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
            file.set_modified(UNIX_EPOCH).unwrap();
        }
        let mut watched = Watched::new(&old);
        assert!(!watched.changed(&old));
        fs::rename(new, &old).unwrap();
        assert_eq!([(); 2].map(|()| watched.changed(&old)), [false, true]);
    }
}
