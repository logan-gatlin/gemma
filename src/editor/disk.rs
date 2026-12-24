use futures::channel::oneshot;
use gemma::Picture;
use image::{
    ExtendedColorType, ImageEncoder as _, ImageError,
    codecs::png::{CompressionType, FilterType, PngEncoder},
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs::{self, Metadata},
    io::{self, BufWriter, Write as _},
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
    thread,
    time::{Duration, SystemTime},
};
use tempfile::{NamedTempFile, TempDir};

pub(super) const PATIENCE: Duration = Duration::from_secs(1);
pub const FULL: &str = "The disk is full";
const RECENT: Duration = Duration::from_secs(3);
const SILENCES: usize = 3;

pub(super) const fn pace(time: Duration) -> Duration {
    if cfg!(test) {
        Duration::from_nanos(time.as_nanos() as u64 / 5)
    } else {
        time
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Stamp {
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

    fn new(data: &Metadata) -> Self {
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
}

pub(super) fn same_file(a: &Path, b: &Path) -> bool {
    #[cfg(unix)]
    if let (Some(a), Some(b)) = (Stamp::of(a), Stamp::of(b))
        && a.file == b.file
    {
        return true;
    }
    a.canonicalize()
        .is_ok_and(|a| b.canonicalize().is_ok_and(|b| a == b))
}

#[cfg_attr(not(unix), allow(unused_variables))]
fn unfinished(mode: u32) -> tempfile::Builder<'static, 'static> {
    let mut options = tempfile::Builder::new();
    options.prefix(".gemma-");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        options.permissions(fs::Permissions::from_mode(mode));
    }
    options
}

pub(super) fn blank(folder: &Path) -> io::Result<NamedTempFile> {
    unfinished(0o666).tempfile_in(folder).map_err(plain)
}

pub fn stage(folder: &Path) -> io::Result<TempDir> {
    unfinished(0o777).tempdir_in(folder).map_err(plain)
}

pub fn develop(picture: &Picture, path: &Path, replace: bool) -> io::Result<()> {
    let mut file = blank(path.parent().unwrap_or(path))?;
    let mut paper = BufWriter::new(&mut file);
    let Picture {
        width,
        height,
        pixels,
    } = picture;
    let (small, best) = (CompressionType::Default, FilterType::Adaptive);
    PngEncoder::new_with_quality(&mut paper, small, best)
        .write_image(pixels, *width, *height, ExtendedColorType::Rgba8)
        .map_err(|error| match error {
            ImageError::IoError(error) => plain(error),
            error => io::Error::other(error),
        })?;
    paper.flush().map_err(plain)?;
    drop(paper);
    let kept = if replace {
        file.persist(path)
    } else {
        file.persist_noclobber(path)
    };
    kept.map(drop).map_err(|failure| plain(failure.error))
}

pub(super) fn rights(path: &Path) -> io::Result<fs::Permissions> {
    let rights = fs::metadata(path)?.permissions();
    if rights.readonly() {
        return Err(io::Error::other("The file is read-only."));
    }
    Ok(rights)
}

pub(super) fn apart<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> impl Future<Output = Option<T>> {
    let (tell, told) = oneshot::channel();
    let thread = thread::Builder::new().name("gemma-disk".into());
    let started = thread.spawn(move || {
        let _ = tell.send(work());
    });
    async move {
        started.ok()?;
        told.await.ok()
    }
}

pub(super) fn each<T: Send + Sync + 'static, R: Send + 'static>(
    items: Vec<T>,
    patience: Duration,
    work: impl Fn(&T) -> R + Send + Sync + 'static,
    wanted: impl Fn() -> bool,
) -> Vec<Option<R>> {
    let count = items.len();
    let (items, work) = (Arc::new(items), Arc::new(work));
    let (mut done, mut silences) = (Vec::with_capacity(count), 0);
    while done.len() < count && silences < SILENCES {
        let (tell, told) = mpsc::channel();
        let (items, work, from) = (items.clone(), work.clone(), done.len());
        let thread = thread::Builder::new().name("gemma-disk".into());
        drop(thread.spawn(move || {
            let mut rest = items[from..].iter();
            let _ = rest.try_for_each(|item| tell.send(work(item)));
        }));
        while done.len() < count {
            let result = told.recv_timeout(patience).ok();
            let silent = result.is_none();
            done.push(result);
            if !wanted() {
                return done;
            }
            if silent {
                silences += 1;
                break;
            }
        }
    }
    done.resize_with(count, || None);
    done
}

pub(super) fn is_folder(path: &Path) -> bool {
    let known = each(
        vec![path.to_owned()],
        PATIENCE,
        |path| path.is_dir(),
        || true,
    );
    known == [Some(true)]
}

pub fn plain(error: io::Error) -> io::Error {
    if error.kind() == io::ErrorKind::StorageFull {
        return io::Error::new(error.kind(), FULL);
    }
    let said = error.to_string();
    let said = said.split(" at path ").next().unwrap_or(&said);
    let said = said.split(" (os error ").next().unwrap_or(said);
    io::Error::new(error.kind(), said)
}

#[derive(Default)]
pub(super) struct Seen {
    paths: BTreeMap<PathBuf, Option<Stamp>>,
    young: HashMap<PathBuf, Option<Vec<u8>>>,
    sure: bool,
}

fn inside(path: &Path) -> Option<Vec<u8>> {
    if path.is_file() {
        return fs::read(path).ok();
    }
    let entries = fs::read_dir(path).ok()?.flatten();
    let mut names: Vec<_> = entries.map(|entry| entry.file_name()).collect();
    names.sort();
    Some(names.join("/".as_ref()).into_encoded_bytes())
}

impl Seen {
    pub fn refresh<T>(&mut self, read: impl FnOnce(&mut BTreeSet<PathBuf>) -> T) -> Option<T> {
        self.refresh_at(SystemTime::now(), read)
    }

    fn refresh_at<T>(
        &mut self,
        now: SystemTime,
        read: impl FnOnce(&mut BTreeSet<PathBuf>) -> T,
    ) -> Option<T> {
        #[cfg(test)]
        rounds::add(|path| self.paths.contains_key(path));
        let stamps: Vec<_> = self.paths.keys().map(|path| Stamp::of(path)).collect();
        let young = self.paths.keys().zip(&stamps).filter_map(|(path, stamp)| {
            let stamp = stamp.as_ref()?;
            (!stamp.settled(now)).then(|| (path.clone(), inside(path)))
        });
        let young: HashMap<_, _> = young.collect();
        let same =
            |(path, now): (_, &Option<_>)| now.is_some() && self.young.get(path) == Some(now);
        let same = self.sure && self.paths.values().eq(&stamps) && young.iter().all(same);
        self.young = young;
        if same {
            return None;
        }
        let mut used = BTreeSet::new();
        let result = read(&mut used);
        let looked = std::mem::take(&mut self.paths).into_keys().zip(stamps);
        let mut looked: HashMap<_, _> = looked.collect();
        self.sure = used.iter().all(|path| looked.contains_key(path));
        self.paths = used
            .into_iter()
            .map(|path| {
                let stamp = looked.remove(&path).flatten();
                (path, stamp)
            })
            .collect();
        Some(result)
    }

    pub fn forget(&mut self) {
        self.sure = false;
    }
}

#[cfg(test)]
pub(super) mod rounds {
    use std::{
        path::{Path, PathBuf},
        sync::{
            Arc, Mutex, Weak,
            atomic::{AtomicUsize, Ordering},
        },
    };

    type Round = (PathBuf, AtomicUsize);
    static ALL: Mutex<Vec<Weak<Round>>> = Mutex::new(Vec::new());

    pub struct Rounds(Arc<Round>);

    impl Rounds {
        pub fn of(path: &Path) -> Self {
            let round = Arc::new((path.to_owned(), AtomicUsize::new(0)));
            ALL.lock().unwrap().push(Arc::downgrade(&round));
            Self(round)
        }

        pub fn passed(&self) -> usize {
            self.0.1.load(Ordering::Acquire).saturating_sub(1)
        }

        pub fn wait(&self, rounds: usize) {
            crate::patience::until(|| self.passed() >= rounds);
        }
    }

    pub fn add(watches: impl Fn(&Path) -> bool) {
        let mut all = ALL.lock().unwrap();
        all.retain(|round| {
            let Some(round) = round.upgrade() else {
                return false;
            };
            if watches(&round.0) {
                round.1.fetch_add(1, Ordering::Release);
            }
            true
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn age(path: &Path) {
        let time = SystemTime::now() - Duration::from_secs(60);
        fs::File::open(path).unwrap().set_modified(time).unwrap();
    }

    #[test]
    fn a_file_that_cannot_be_made_tells_only_why() {
        let gone = Path::new("target/no such folder");
        for made in [blank(gone).map(drop), stage(gone).map(drop)] {
            let error = made.unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::NotFound);
            let said = error.to_string();
            assert!(
                !said.contains(".gemma-") && !said.contains("os error"),
                "{said}"
            );
        }
    }

    #[test]
    fn what_never_answers_holds_up_nothing_but_itself() {
        let (hold, held) = mpsc::channel::<()>();
        let held = std::sync::Mutex::new(held);
        let work = move |&item: &i32| {
            if item % 2 == 1 {
                let _ = held.lock().map(|held| held.recv());
            }
            item * 10
        };
        let done = each(vec![0, 1, 2, 4], Duration::from_millis(500), work, || true);
        assert_eq!(done, [Some(0), None, Some(20), Some(40)]);
        drop(hold);
        let done = each(
            vec![1; 9],
            Duration::from_millis(20),
            |_| thread::park(),
            || true,
        );
        assert_eq!(done, [None; 9]);
    }

    #[test]
    fn only_changed_or_recent_paths_are_read_again() {
        let folder = tempfile::tempdir_in("target").unwrap();
        let (file, missing) = (folder.path().join("a"), folder.path().join("b"));
        fs::write(&file, "one").unwrap();
        let mut seen = Seen::default();
        let read = |seen: &mut Seen, later: u64| {
            seen.refresh_at(SystemTime::now() + Duration::from_secs(later), |used| {
                used.extend([file.clone(), missing.clone()]);
                (fs::read_to_string(&file).ok(), missing.exists())
            })
        };
        let one = Some((Some("one".to_owned()), false));
        assert_eq!(read(&mut seen, 9), one);
        assert_eq!(read(&mut seen, 9), one);
        assert_eq!(read(&mut seen, 9), None);
        assert_eq!(read(&mut seen, 0), one);
        assert_eq!(read(&mut seen, 0), None);
        assert_eq!(read(&mut seen, 9), None);
        seen.forget();
        assert_eq!(read(&mut seen, 9), one);
        assert_eq!(read(&mut seen, 9), None);

        fs::write(&file, "two").unwrap();
        age(&file);
        assert_eq!(read(&mut seen, 9), Some((Some("two".to_owned()), false)));
        fs::write(&missing, "").unwrap();
        assert_eq!(read(&mut seen, 9), Some((Some("two".to_owned()), true)));
        fs::remove_file(&file).unwrap();
        assert_eq!(read(&mut seen, 9), Some((None, true)));
    }
}
