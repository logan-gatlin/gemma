use super::projects;
use futures::channel::oneshot;
pub(super) use gemma_shared::Stamp;
use gemma_shared::{Real as _, system};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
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
const LIMIT: usize = 24;
pub(super) const TIMEOUT: Duration = Duration::from_secs(12);
static READS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
struct Permit;
impl Permit {
    fn take() -> Option<Self> {
        use std::sync::atomic::Ordering::Relaxed;
        let limit = if cfg!(test) { 512 } else { LIMIT };
        READS
            .try_update(Relaxed, Relaxed, |count| {
                (count < limit).then_some(count + 1)
            })
            .ok()
            .map(|_| Self)
    }
}
impl Drop for Permit {
    fn drop(&mut self) {
        READS.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
    }
}

pub(super) fn read<T: Send + 'static, W: FnOnce() -> T + Send + 'static>(
    executor: &gpui::BackgroundExecutor,
    work: W,
) -> impl Future<Output = Option<T>> + use<T, W> {
    timed(executor.timer(TIMEOUT), work)
}

pub(super) fn timed<T: Send + 'static>(
    timer: impl Future<Output = ()>,
    work: impl FnOnce() -> T + Send + 'static,
) -> impl Future<Output = Option<T>> {
    let read = Permit::take().map(|permit| {
        apart(move || {
            let _permit = permit;
            work()
        })
    });
    async move {
        use futures::future::{Either, select};
        match select(Box::pin(read?), Box::pin(timer)).await {
            Either::Left((done, _)) => done,
            Either::Right(_) => None,
        }
    }
}

pub(super) fn guard(mut child: std::process::Child) -> io::Result<mpsc::Sender<()>> {
    let (keep, alive) = mpsc::channel();
    thread::Builder::new()
        .name("gemma-helper".into())
        .spawn(move || {
            while alive.recv_timeout(TIMEOUT).is_ok() {}
            let _ = child.kill();
            let _ = child.wait();
        })?;
    Ok(keep)
}
pub(super) const SILENT: &str = "The folder does not answer.";

pub(super) const fn pace(time: Duration) -> Duration {
    if cfg!(test) {
        Duration::from_nanos(time.as_nanos() as u64 / 5)
    } else {
        time
    }
}

#[derive(Default, PartialEq)]
pub(super) struct Occupied {
    pub open: Vec<PathBuf>,
    pub moving: Vec<PathBuf>,
    pub writing: Vec<(PathBuf, usize)>,
}

static OPEN: std::sync::LazyLock<Mutex<Arc<Occupied>>> = std::sync::LazyLock::new(Default::default);

pub(super) fn tabs() -> MutexGuard<'static, Arc<Occupied>> {
    OPEN.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(super) async fn with_tabs<T: Send + 'static>(
    executor: &gpui::BackgroundExecutor,
    work: impl FnOnce(&Occupied) -> T + Clone + Send + 'static,
) -> Option<T> {
    loop {
        let before = tabs().clone();
        let (snapshot, check) = (before.clone(), work.clone());
        let result = read(executor, move || check(&snapshot)).await?;
        if Arc::ptr_eq(&before, &tabs()) {
            return Some(result);
        }
    }
}

struct Identity {
    stamp: Option<Stamp>,
    place: PathBuf,
    entry: PathBuf,
}

impl Identity {
    fn of(path: &Path) -> io::Result<Self> {
        let entry = if let Some((parent, name)) = path.parent().zip(path.file_name()) {
            parent.real()?.join(name)
        } else {
            path.real()?
        };
        let (stamp, place) = match entry.real() {
            Ok(real) => (Some(Stamp::entry(&real)?), real),
            Err(error) if error.kind() == io::ErrorKind::NotFound => (None, entry.clone()),
            Err(error) => return Err(error),
        };
        Ok(Self {
            stamp,
            place,
            entry,
        })
    }

    fn is(&self, other: &Self) -> bool {
        let stamps = self.stamp.as_ref().zip(other.stamp.as_ref());
        self.place == other.place
            || self.entry == other.entry
            || stamps.is_some_and(|(a, b)| a.same_file(b))
    }
}

pub(super) fn same_file(a: &Path, b: &Path) -> bool {
    a == b
        || Stamp::of(a)
            .zip(Stamp::of(b))
            .is_some_and(|(a, b)| a.same_file(&b))
}

impl Occupied {
    fn paths(
        &self,
        except: Option<&Path>,
        own: Option<usize>,
    ) -> impl Iterator<Item = (&PathBuf, bool)> + Clone {
        let writes = self
            .writing
            .iter()
            .filter_map(move |(p, id)| (Some(*id) != own).then_some((p, true)));
        let known = self.open.iter().chain(&self.moving);
        let others = known.filter(move |p| Some(p.as_path()) != except);
        writes.chain(others.map(|p| (p, false)))
    }

    pub fn restore(&self, mut bar: projects::Bar) -> projects::Bar {
        let live = self.paths(None, None).map(|(path, _)| path);
        bar.open.retain(|path| !self.open.contains(path));
        if bar.open.is_empty() {
            bar.front = None;
            return bar;
        }
        let paths = live.clone().chain(&bar.open).cloned().collect();
        let mut ids = each(paths, PATIENCE, Identity::of).into_iter();
        let mut seen = vec![];
        let mut certain = true;
        for path in live {
            match ids.next().flatten() {
                Some(Ok(id)) => seen.push((id, path.clone())),
                _ => certain = false,
            }
        }
        bar.open.retain(|path| {
            let id = match ids.next().flatten() {
                Some(Ok(id)) if id.stamp.is_none() => return false,
                Some(Err(e)) if e.kind() == io::ErrorKind::IsADirectory => return false,
                Some(Ok(id)) if certain => id,
                _ => {
                    if !bar.waiting.contains(path) {
                        bar.waiting.push(path.clone());
                    }
                    return false;
                }
            };
            if let Some((_, first)) = seen.iter().find(|(other, _)| id.is(other)) {
                if bar.front.as_ref() == Some(path) {
                    bar.front = Some(first.clone());
                }
                return false;
            }
            seen.push((id, path.clone()));
            true
        });
        bar.front = bar.front.filter(|p| bar.open.contains(p));
        bar
    }

    pub fn find(
        &self,
        path: &Path,
        except: Option<&Path>,
        folder: Option<&Path>,
        own: Option<usize>,
    ) -> Result<Option<PathBuf>, String> {
        let all = self.paths(except, own);
        let paths = std::iter::once(path.to_owned()).chain(all.clone().map(|(p, _)| p.clone()));
        let found = each(paths.collect(), PATIENCE, Identity::of);
        let mut ids = found.into_iter().map(|id| id.and_then(Result::ok));
        let own = ids.next().flatten().ok_or(SILENT)?;
        let mut same = None;
        for ((open, writing), id) in all.zip(ids) {
            let Some(id) = id else {
                let name = projects::title(open);
                return Err(format!("The folder of {name} does not answer."));
            };
            if own.is(&id) {
                if writing {
                    return Err("This file is being saved.".into());
                }
                same.get_or_insert_with(|| open.clone());
            } else if folder
                .is_some_and(|dir| id.entry.starts_with(dir) || id.place.starts_with(dir))
            {
                return Err("Another project in its folder is open.".into());
            }
        }
        Ok(same)
    }
}

pub(super) fn closed(
    path: &Path,
    except: Option<&Path>,
    folder: Option<&Path>,
    own: Option<usize>,
) -> io::Result<()> {
    let current = tabs().clone();
    if current.open.is_empty() && current.writing.is_empty() && current.moving.is_empty() {
        return Ok(());
    }
    if current
        .find(path, except, folder, own)
        .map_err(io::Error::other)?
        .is_some()
    {
        return Err(io::Error::other("This project is open in a tab."));
    }
    if !Arc::ptr_eq(&current, &tabs()) {
        return Err(io::Error::other("The open projects changed. Try again."));
    }
    Ok(())
}

type Look = (PathBuf, Instant, bool);
static LOOKS: Mutex<Vec<Look>> = Mutex::new(Vec::new());

struct Held(Look);

fn reserve(path: &Path, preview: bool) -> Option<Held> {
    let mut all = LOOKS.lock().unwrap_or_else(PoisonError::into_inner);
    let mut same = all.iter().filter(|(_, _, kind)| *kind == preview);
    if preview && same.clone().count() >= LIMIT / 2
        || same.any(|(p, t, _)| p == path && (preview || t.elapsed() >= PATIENCE))
    {
        return None;
    }
    let look = (path.to_owned(), Instant::now(), preview);
    all.push(look.clone());
    Some(Held(look))
}

impl Drop for Held {
    fn drop(&mut self) {
        let mut all = LOOKS.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(at) = all.iter().position(|look| *look == self.0) {
            all.swap_remove(at);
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
    } else if let Some(permit) = Permit::take() {
        let own = place.to_owned();
        let thread = thread::Builder::new().name("gemma-disk".into());
        if thread
            .spawn(move || {
                let _permit = permit;
                serve(&own, work)
            })
            .is_ok()
        {
            readers.insert(place.to_owned(), None);
        }
        None
    } else {
        Some(work)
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

pub(super) async fn single<T: Send + 'static>(
    timer: impl Future<Output = ()>,
    path: PathBuf,
    preview: bool,
    work: impl FnOnce(&Path) -> T + Send + 'static,
) -> Option<T> {
    let held = reserve(&path, preview)?;
    timed(timer, move || {
        let _held = held;
        work(&path)
    })
    .await
}

pub(super) fn available(
    paths: Vec<PathBuf>,
    patience: Duration,
    check: impl Fn(&Path) -> bool + Send + Sync + 'static,
) -> HashSet<PathBuf> {
    let check = Arc::new(check);
    let (tell, told) = mpsc::channel();
    let start = Instant::now();
    for path in paths {
        let Some(permit) = Permit::take() else {
            break;
        };
        let Some(held) = reserve(&path, false) else {
            continue;
        };
        let (tell, check) = (tell.clone(), check.clone());
        let thread = thread::Builder::new().name("gemma-place".into());
        drop(thread.spawn(move || {
            let _keep = (permit, held);
            if check(&path) {
                let _ = tell.send(path);
            }
        }));
    }
    drop(tell);
    let left = || patience.saturating_sub(start.elapsed());
    std::iter::from_fn(|| told.recv_timeout(left()).ok()).collect()
}

pub(super) fn each<R: Send + 'static>(
    items: Vec<PathBuf>,
    patience: Duration,
    work: impl Fn(&Path) -> R + Send + Sync + 'static,
) -> Vec<Option<R>> {
    let count = items.len();
    let (items, work) = (Arc::new(items), Arc::new(work));
    let (mut done, mut silences) = (Vec::with_capacity(count), 0);
    while done.len() < count && silences < SILENCES {
        let (tell, told) = mpsc::channel();
        let (items, work, from) = (items.clone(), work.clone(), done.len());
        let Some(permit) = Permit::take() else {
            break;
        };
        let thread = thread::Builder::new().name("gemma-disk".into());
        drop(thread.spawn(move || {
            let _permit = permit;
            let mut rest = items[from..].iter();
            let _ =
                rest.try_for_each(|item| tell.send(reserve(item, false).map(|_held| work(item))));
        }));
        while done.len() < count {
            let result = told.recv_timeout(patience).ok();
            let silent = result.is_none();
            done.push(result.flatten());
            if silent {
                silences += 1;
                break;
            }
        }
    }
    done.resize_with(count, || None);
    done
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
        fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(time)
            .unwrap();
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

    #[cfg(unix)]
    #[test]
    fn a_link_is_checked_where_it_points_now_and_where_it_lives() {
        let folder = tempfile::tempdir_in("target").unwrap();
        let root = folder.path().real().unwrap();
        let a = root.join("a.json");
        let b = root.join("b.json");
        let link = root.join("workspace.json");
        fs::write(&a, "a").unwrap();
        fs::hard_link(&a, &b).unwrap();
        std::os::unix::fs::symlink(&b, &link).unwrap();
        let mut tabs = Occupied::default();
        tabs.open.push(a.clone());
        let check = |folder| tabs.find(&link, None, folder, None);
        assert_eq!(check(None), Ok(Some(a.clone())));
        let left = projects::Bar {
            open: vec![a.clone(), b.clone(), link.clone()],
            front: Some(link.clone()),
            ..Default::default()
        };
        let bar = Occupied::default().restore(left.clone());
        assert_eq!(bar.open, std::slice::from_ref(&a));
        assert_eq!(bar.front, Some(a.clone()));
        let merged = tabs.restore(left);
        assert!(merged.open.is_empty() && merged.waiting.is_empty());
        fs::remove_file(&b).unwrap();
        fs::write(&b, "b").unwrap();
        assert_eq!(check(None), Ok(None));
        assert!(check(Some(&root)).is_err());
        tabs.open.push(root.join("gone/project.json"));
        assert!(tabs.find(&link, None, None, None).is_err());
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
        let done = each(own, Duration::from_millis(500), work);
        assert_eq!(done, [Some(true), None, Some(false), Some(false)]);
        let own = items(["b", "c"]).to_vec();
        until(|| reserve(&own[0], false).is_none());
        let begun = Instant::now();
        let done = each(own, Duration::from_secs(9), |_| ());
        assert_eq!(done, [None, Some(())]);
        assert!(begun.elapsed() < Duration::from_secs(5));
        let folder = tempfile::tempdir_in("target").unwrap();
        let [asked, other] = ["asked", "other"].map(|name| folder.path().join(name));
        fs::write(&asked, "").unwrap();
        fs::write(&other, "").unwrap();
        let mut live = Occupied::default();
        live.open.push(asked.clone());
        let silent = PathBuf::from("silent/b");
        let left = live.restore(projects::Bar {
            open: vec![silent.clone(), asked.clone(), other.clone()],
            front: Some(silent.clone()),
            ..Default::default()
        });
        assert_eq!(left.open, std::slice::from_ref(&other));
        assert_eq!(left.waiting, [silent]);
        assert_eq!(left.front, None);
        assert_eq!(live.find(&other, None, None, None), Ok(None));
        drop(hold);
        let done = each(
            (0..9).map(|n| format!("dead/{n}").into()).collect(),
            Duration::from_millis(20),
            |_| thread::park(),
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
