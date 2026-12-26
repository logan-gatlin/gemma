use super::workspace::place;
use futures::channel::oneshot;
pub(super) use gemma_shared::Stamp;
use gemma_shared::system;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs, io,
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc},
    thread,
    time::{Duration, Instant, SystemTime},
};
use tempfile::{NamedTempFile, TempDir};

pub(super) const PATIENCE: Duration = Duration::from_secs(1);
pub const FULL: &str = "The disk is full";
const SILENCES: usize = 3;
const STUCK: usize = 8;
const SHORT: Duration = Duration::from_millis(100);

pub(super) const fn pace(time: Duration) -> Duration {
    if cfg!(test) {
        Duration::from_nanos(time.as_nanos() as u64 / 5)
    } else {
        time
    }
}

struct Identity {
    stamp: Option<Stamp>,
    place: Option<PathBuf>,
}

impl Identity {
    fn of(path: &Path) -> Self {
        Self {
            stamp: Stamp::of(path),
            place: place(path).ok(),
        }
    }

    fn is(&self, other: &Self) -> bool {
        let stamps = self.stamp.as_ref().zip(other.stamp.as_ref());
        stamps.is_some_and(|(a, b)| a.same_file(b))
            || self.place.is_some() && self.place == other.place
    }
}

pub(super) fn same_file(a: &Path, b: &Path) -> bool {
    a == b || Identity::of(a).is(&Identity::of(b))
}

pub(super) fn known_as(path: PathBuf, others: Vec<PathBuf>) -> PathBuf {
    let all = std::iter::once(&path).chain(&others).cloned().collect();
    let mut found = each(all, SHORT, Identity::of, || true).into_iter();
    let Some(own) = found.next().flatten() else {
        return path;
    };
    let mut others = others.into_iter().zip(found);
    let twin = others.find_map(|(other, found)| own.is(&found?).then_some(other));
    twin.unwrap_or(path)
}

pub(super) struct Busy(Mutex<Vec<(PathBuf, Instant)>>);

pub(super) struct Held {
    busy: &'static Busy,
    path: PathBuf,
    since: Instant,
}

impl Busy {
    pub const fn new() -> Self {
        Self(Mutex::new(vec![]))
    }

    fn paths(&self) -> MutexGuard<'_, Vec<(PathBuf, Instant)>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn hold(&'static self, path: &Path) -> Held {
        let since = Instant::now();
        self.paths().push((path.to_owned(), since));
        Held {
            busy: self,
            path: path.to_owned(),
            since,
        }
    }

    pub fn free(&self, path: &Path, patience: Duration) -> bool {
        let paths = self.paths();
        let stuck = paths
            .iter()
            .filter(|(_, since)| since.elapsed() >= patience);
        let mut beside = 0;
        for (other, _) in stuck {
            beside += usize::from(other.ancestors().nth(2) == path.ancestors().nth(2));
            if other == path || beside >= STUCK {
                return false;
            }
        }
        true
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        let mut paths = self.busy.paths();
        let own = |(path, since): &(PathBuf, Instant)| *path == self.path && *since == self.since;
        if let Some(at) = paths.iter().position(own) {
            paths.swap_remove(at);
        }
    }
}

type Work = Box<dyn FnOnce() + Send>;

static READERS: Mutex<BTreeMap<PathBuf, Option<Work>>> = Mutex::new(BTreeMap::new());

fn readers() -> MutexGuard<'static, BTreeMap<PathBuf, Option<Work>>> {
    READERS.lock().unwrap_or_else(PoisonError::into_inner)
}

fn serve(place: &Path, mut work: Work) {
    loop {
        let _ = catch_unwind(AssertUnwindSafe(work));
        let mut readers = readers();
        let Some(next) = readers.get_mut(place).and_then(Option::take) else {
            readers.remove(place);
            return;
        };
        work = next;
    }
}

pub(super) fn ask<T: Send + 'static, W: FnOnce() -> T + Send + 'static>(
    place: &Path,
    work: W,
) -> impl Future<Output = Option<T>> + use<T, W> {
    let (tell, told) = oneshot::channel();
    let work: Work = Box::new(move || {
        let _ = tell.send(work());
    });
    let mut readers = readers();
    let before = if let Some(waiting) = readers.get_mut(place) {
        waiting.replace(work)
    } else {
        let own = place.to_owned();
        let thread = thread::Builder::new().name("gemma-disk".into());
        if thread.spawn(move || serve(&own, work)).is_ok() {
            readers.insert(place.to_owned(), None);
        }
        None
    };
    drop(readers);
    drop(before);
    async move { told.await.ok() }
}

fn unfinished(mode: u32) -> tempfile::Builder<'static, 'static> {
    let mut options = tempfile::Builder::new();
    options.prefix(".gemma-");
    system::begin_with(&mut options, mode);
    options
}

pub fn blank(folder: &Path) -> io::Result<NamedTempFile> {
    unfinished(0o666).tempfile_in(folder).map_err(plain)
}

pub fn stage(folder: &Path) -> io::Result<TempDir> {
    unfinished(0o777).tempdir_in(folder).map_err(plain)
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

static LOOKS: Busy = Busy::new();

pub(super) fn each<R: Send + 'static>(
    items: Vec<PathBuf>,
    patience: Duration,
    work: impl Fn(&Path) -> R + Send + Sync + 'static,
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
            let _ = rest.try_for_each(|item| {
                let free = LOOKS.free(item, PATIENCE);
                tell.send(free.then(|| {
                    let _held = LOOKS.hold(item);
                    work(item)
                }))
            });
        }));
        while done.len() < count {
            let result = told.recv_timeout(patience).ok();
            let silent = result.is_none();
            done.push(result.flatten());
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
    use crate::patience::until;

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
        let items = |names: [&str; 2]| names.map(|name| Path::new("silent").join(name));
        let (hold, held) = mpsc::channel::<()>();
        let held = Mutex::new(held);
        let work = move |item: &Path| {
            if item.ends_with("b") {
                let _ = held.lock().map(|held| held.recv());
            }
            item.ends_with("a")
        };
        let own = [items(["a", "b"]), items(["c", "d"])].concat();
        let done = each(own, Duration::from_millis(500), work, || true);
        assert_eq!(done, [Some(true), None, Some(false), Some(false)]);
        let own = items(["b", "c"]).to_vec();
        until(|| !LOOKS.free(&own[0], PATIENCE));
        let begun = Instant::now();
        let done = each(own, Duration::from_secs(9), |_| (), || true);
        assert_eq!(done, [None, Some(())]);
        assert!(begun.elapsed() < Duration::from_secs(5));
        drop(hold);
        let done = each(
            (0..9).map(|n| format!("dead/{n}").into()).collect(),
            Duration::from_millis(20),
            |_| thread::park(),
            || true,
        );
        assert_eq!(done, [None; 9]);
    }

    #[test]
    fn a_place_has_one_reader_and_one_waiting_question() {
        let place = Path::new("a stalled place");
        let (hold, held) = mpsc::channel::<()>();
        let (begun, begins) = mpsc::channel();
        let first = ask(place, move || {
            begun.send(thread::current().id()).unwrap();
            let _ = held.recv();
            1
        });
        let own = begins.recv().unwrap();
        let second = ask(place, || panic!("nobody waits for this"));
        let third = ask(place, move || thread::current().id() == own);
        drop(hold);
        let answers =
            futures::executor::block_on(async { (first.await, second.await, third.await) });
        assert_eq!(answers, (Some(1), None::<()>, Some(true)));
        until(|| !readers().contains_key(place));
        let again = futures::executor::block_on(ask(place, || 4));
        assert_eq!(again, Some(4));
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
