pub(super) mod home;
pub(super) mod tints;

use super::{
    disk::{PATIENCE, blank, each},
    sources::Paths,
    workspace::Workspace,
};
use gemma_shared::{Real as _, Stamp, system};
use serde::{
    Deserialize, Serialize,
    de::{DeserializeOwned, IgnoredAny},
};
use std::{
    collections::{BTreeMap, HashSet},
    ffi::OsStr,
    fs,
    io::{self, Read, Seek as _, Write as _},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant, SystemTime},
};

pub(super) const USUAL: &str = "workspace.json";

const DEPTH: usize = 3;
const FOLDERS: usize = 1500;
const FILES: usize = 160;
const TIME: Duration = Duration::from_millis(1500);
const SIZE: u64 = 16 << 20;
const MEMORY: usize = 60;
const RECENT: usize = 24;
const USED: usize = 3;
const PROJECTS: &str = "recent.json";
const TABS: &str = "tabs";
pub(super) const KIND: &str = "Projects";
const FOLDERS_USED: &str = "folders.json";

type Folders = BTreeMap<String, Vec<PathBuf>>;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Project {
    pub path: PathBuf,
    pub title: String,
    pub origin: Option<String>,
    pub real: PathBuf,
    pub stamp: Option<Arc<Identity>>,
}

#[derive(Clone, Debug)]
pub(super) struct Target {
    pub path: PathBuf,
    pub stamp: Option<Arc<Identity>>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Identity {
    stamp: Stamp,
    created: Option<SystemTime>,
}

impl Identity {
    fn of(path: &Path) -> Option<Self> {
        let path = subject(path);
        let stamp = Stamp::of(path)?;
        let created = fs::metadata(path).ok()?.created().ok();
        Some(Self { stamp, created })
    }

    pub fn same_file(&self, other: &Self) -> bool {
        self.stamp.same_file(&other.stamp) && self.created == other.created
    }
}

fn subject(path: &Path) -> &Path {
    if path.file_name().is_some_and(|name| name == USUAL) {
        path.parent().unwrap_or(path)
    } else {
        path
    }
}

impl Target {
    pub fn new(path: PathBuf) -> Self {
        Self { path, stamp: None }
    }

    pub fn read(path: PathBuf) -> Option<Self> {
        let stamp = Some(Arc::new(Identity::of(&path)?));
        Some(Self { path, stamp })
    }

    pub fn same(&self, other: &Self) -> bool {
        self.path == other.path
            && match (&self.stamp, &other.stamp) {
                (Some(own), Some(other)) => own.same_file(other),
                (_, other) => other.is_none(),
            }
    }

    pub fn check(&self) -> io::Result<()> {
        if let Some(stamp) = &self.stamp
            && (!Identity::of(&self.path).is_some_and(|now| stamp.same_file(&now))
                || !self.path.is_file())
        {
            return Err(io::Error::other("This project has moved or been replaced."));
        }
        Ok(())
    }
}

impl std::ops::Deref for Target {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.path
    }
}

#[derive(Clone, Default, Deserialize, PartialEq, Serialize)]
pub(super) struct Bar {
    pub open: Vec<PathBuf>,
    pub front: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waiting: Vec<PathBuf>,
}

static OWN: Mutex<Option<fs::File>> = Mutex::new(None);

impl Bar {
    pub fn last() -> Self {
        let Some(folder) = memory(TABS) else {
            return Self::default();
        };
        let Ok((bar, own)) = Self::take_over(&folder) else {
            return Self::default();
        };
        *OWN.lock().unwrap_or_else(PoisonError::into_inner) = Some(own);
        bar
    }

    fn take_over(folder: &Path) -> io::Result<(Self, fs::File)> {
        fs::create_dir_all(folder)?;
        let mut left = vec![];
        for entry in fs::read_dir(folder)?.flatten() {
            let file = fs::File::options()
                .read(true)
                .write(true)
                .open(entry.path());
            let Ok(file) = file.and_then(|file| file.try_lock().map(|()| file).map_err(Into::into))
            else {
                continue;
            };
            let known: Self = serde_json::from_reader(&file).unwrap_or_default();
            left.push((file.metadata()?.modified()?, known, file, entry.path()));
        }
        left.sort_by_key(|(time, ..)| std::cmp::Reverse(*time));
        let mut bar = Self::default();
        for (_, known, ..) in &left {
            for path in &known.open {
                if !bar.open.contains(path) {
                    bar.open.push(path.clone());
                }
            }
            for path in &known.waiting {
                if !bar.waiting.contains(path) {
                    bar.waiting.push(path.clone());
                }
            }
            bar.front = bar.front.or_else(|| known.front.clone());
        }
        let (own, _) = tempfile::Builder::new()
            .prefix("window-")
            .tempfile_in(folder)?
            .keep()?;
        own.lock()?;
        bar.write(&own)?;
        for (_, _, file, path) in left {
            file.set_len(0)?;
            fs::remove_file(path)?;
        }
        Ok((bar, own))
    }

    fn write(&self, mut file: &fs::File) -> io::Result<()> {
        let text = serde_json::to_vec(self)?;
        file.rewind()?;
        file.write_all(&text)?;
        file.set_len(text.len() as u64)
    }

    pub fn keep(mut self, whole: bool) {
        if !whole {
            self.open.retain(|path| lasts(path));
            self.waiting.retain(|path| lasts(path));
            self.front.take_if(|path| !lasts(path));
        }
        *due() = Some(self);
    }

    pub fn settle() {
        let own = OWN.lock().unwrap_or_else(PoisonError::into_inner);
        let bar = due().take();
        if let Some((bar, own)) = bar.zip(own.as_ref()) {
            let _ = bar.write(own);
        }
    }
}

pub(crate) fn stem(path: &Path) -> String {
    let own = path.file_name().is_none_or(|name| name != USUAL);
    let name = if own {
        path.file_stem()
    } else {
        path.parent().and_then(Path::file_name)
    };
    name.or(path.file_name())
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

pub(super) fn title(path: &Path) -> String {
    let name: Vec<char> = stem(path).chars().collect();
    let digit = |at: Option<usize>| {
        at.and_then(|at| name.get(at))
            .is_some_and(char::is_ascii_digit)
    };
    let mut plain = String::new();
    for (i, &c) in name.iter().enumerate() {
        let number = c == '-' && digit(i.checked_sub(1)) && digit(Some(i + 1));
        plain.push(if c.is_control() || c == '_' || c == '-' && !number {
            ' '
        } else {
            c
        });
    }
    let plain = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    if plain.is_empty() {
        name.into_iter().collect()
    } else {
        super::words::capital(&plain)
    }
}

#[derive(Deserialize)]
struct Head {
    main: Option<IgnoredAny>,
    nodes: BTreeMap<String, IgnoredAny>,
}

fn cards(path: &Path) -> io::Result<Option<usize>> {
    let mut file = fs::File::open(path)?;
    let mut start = Vec::new();
    Read::by_ref(&mut file).take(4096).read_to_end(&mut start)?;
    let holds = |word: &[u8]| start.windows(word.len()).any(|part| part == word);
    if !holds(b"\"nodes\"") {
        return Ok(None);
    }
    let all = io::BufReader::new(io::Cursor::new(start).chain(file));
    let head: Head = serde_json::from_reader(all)?;
    Ok(head.main.is_none().then_some(head.nodes.len()))
}

pub(super) fn looks_right(path: &Path) -> bool {
    cards(path).is_ok_and(|cards| cards.is_some())
}

pub(super) fn worth_showing(path: &Path) -> bool {
    let data = fs::metadata(path);
    data.is_ok_and(|data| data.is_file() && data.len() <= SIZE)
        && cards(path).is_ok_and(|cards| cards > Some(0))
}

pub(super) fn another(path: &Path) -> bool {
    worth_showing(path) && Workspace::read(path).is_ok()
}

pub(super) fn apart(name: &str) -> bool {
    name.starts_with('.') || name == "node_modules"
}

fn skipped(name: &str) -> bool {
    apart(name) || matches!(name, "target" | "dist" | "build")
}

struct Search {
    seen: BTreeMap<PathBuf, Option<Stamp>>,
    found: Vec<PathBuf>,
    folders: usize,
    end: Instant,
    all: bool,
    whole: bool,
    cut: bool,
}

impl Search {
    fn new() -> Self {
        Self {
            seen: BTreeMap::new(),
            found: vec![],
            folders: 0,
            end: Instant::now() + TIME,
            all: false,
            whole: false,
            cut: false,
        }
    }

    fn over(&mut self) -> bool {
        let many = self.folders >= FOLDERS || self.found.len() >= FILES;
        self.cut |= !self.whole && (many || Instant::now() > self.end);
        self.cut
    }

    fn folder(&mut self, root: &Path, depth: usize) {
        let mut level = vec![root.to_owned()];
        for depth in (0..=depth).rev() {
            let mut below = vec![];
            for folder in std::mem::take(&mut level) {
                if self.over() {
                    return;
                }
                if self.seen.contains_key(&folder) {
                    continue;
                }
                self.seen.insert(folder.clone(), Stamp::of(&folder));
                self.folders += 1;
                let named = folder == root || folder.join(USUAL).is_file();
                let Ok(entries) = fs::read_dir(&folder) else {
                    continue;
                };
                let most = if self.whole { usize::MAX } else { 4 * FOLDERS };
                for entry in entries.flatten().take(most) {
                    if self.over() {
                        return;
                    }
                    let (Ok(kind), name) = (entry.file_type(), entry.file_name()) else {
                        continue;
                    };
                    let name = name.to_string_lossy();
                    if kind.is_dir() {
                        if depth > 0 && !skipped(&name) {
                            below.push(entry.path());
                        }
                    } else if (name == USUAL || named && name.ends_with(".json"))
                        && !name.starts_with('.')
                    {
                        let path = entry.path();
                        self.seen.insert(path.clone(), Stamp::of(&path));
                        if self.all && name == USUAL || worth_showing(&path) {
                            self.found.push(path);
                        }
                    }
                }
            }
            below.sort();
            level = below;
        }
    }
}

fn everybodys(folder: &Path) -> bool {
    let home = dirs::home_dir().and_then(|home| home.real().ok());
    folder.parent().is_none()
        || folder == std::env::temp_dir()
        || home.is_some_and(|home| home.starts_with(folder))
}

fn near(file: Option<&Path>, start: &Path) -> Search {
    let mut search = Search::new();
    let own = file.and_then(Path::parent);
    let mut roots = vec![];
    if let Some(folder) = own {
        roots.push((folder.to_owned(), 1));
        let outer = file.into_iter().flat_map(Path::ancestors).skip(1);
        let outer = outer.take_while(|dir| {
            let name = dir.file_name().unwrap_or_default().to_string_lossy();
            !everybodys(dir) && !skipped(&name)
        });
        let outer = outer.filter(|dir| Paths::around(&dir.join(USUAL)).as_deref() == Some(*dir));
        roots.extend(outer.last().map(|dir| (dir.to_owned(), DEPTH)));
        if !folder.join(".git").exists() {
            roots.extend(folder.parent().map(|dir| (dir.to_owned(), 1)));
        }
    }
    roots.push((start.to_owned(), DEPTH));
    let home = home::folder();
    roots.retain(|(root, _)| !home.as_ref().is_some_and(|home| root.starts_with(home)));
    roots.sort_by_key(|(_, depth)| std::cmp::Reverse(*depth));
    for (root, depth) in roots {
        if !everybodys(&root) {
            search.folder(&root, depth);
        }
    }
    search
}

fn stored(whole: bool) -> Search {
    let mut search = Search::new();
    (search.all, search.whole) = (true, whole);
    if let Some(folder) = home::folder() {
        search.folder(&folder, DEPTH);
    }
    search
}

pub(super) struct Changes(BTreeMap<PathBuf, Option<Stamp>>);

impl Changes {
    pub fn changed(&self) -> bool {
        self.0.iter().any(|(path, stamp)| Stamp::of(path) != *stamp)
    }
}

pub(super) fn find(
    open: Option<&Path>,
    start: &Path,
    whole: bool,
) -> (Vec<Project>, bool, Changes) {
    let stored = stored(whole);
    let near = near(open, start);
    let mut seen = stored.seen;
    seen.extend(near.seen);
    let mut recent = vec![];
    if let Some(path) = memory(PROJECTS) {
        seen.insert(path.clone(), Stamp::of(&path));
        recent = remembered(&path);
    }
    let found = list(recent, stored.found, near.found, &mut seen);
    (found, stored.cut, Changes(seen))
}

fn list(
    recent: Vec<PathBuf>,
    mut stored: Vec<PathBuf>,
    mut near: Vec<PathBuf>,
    watched: &mut BTreeMap<PathBuf, Option<Stamp>>,
) -> Vec<Project> {
    stored.sort_by_cached_key(|path| stem(path).to_lowercase());
    near.sort_by_cached_key(|path| stem(path).to_lowercase());
    let mut seen = HashSet::new();
    let mut resolve = |paths: Vec<PathBuf>, limit| {
        let real = each(paths.clone(), PATIENCE, |path| {
            let real = path.real().ok().filter(|real| real.is_file())?;
            let file = Stamp::of(path)?;
            let stamp = Arc::new(Identity::of(path)?);
            Some((real, file, stamp))
        });
        for (path, item) in paths.iter().zip(&real) {
            let stamp = item
                .as_ref()
                .and_then(Option::as_ref)
                .map(|(_, file, _)| file.clone());
            watched.entry(path.clone()).or_insert(stamp);
        }
        paths
            .into_iter()
            .zip(real)
            .filter_map(|(path, real)| {
                let (real, _, stamp) = real??;
                seen.insert(real.clone()).then_some((path, (real, stamp)))
            })
            .take(limit)
            .collect::<Vec<_>>()
    };
    let mut known = resolve(recent, RECENT);
    known.extend(resolve(
        stored.into_iter().chain(near).collect(),
        usize::MAX,
    ));
    let (paths, reals): (Vec<_>, Vec<_>) = known.into_iter().unzip();
    let titles: Vec<_> = paths.iter().map(|path| title(path)).collect();
    let mut twins: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (at, title) in titles.iter().enumerate() {
        twins.entry(title).or_default().push(at);
    }
    let mut names = vec![None; paths.len()];
    for twins in twins.into_values().filter(|twins| twins.len() > 1) {
        let own: Vec<&Path> = twins.iter().map(|&at| &*paths[at]).collect();
        for (at, name) in twins.into_iter().zip(origins(&own)) {
            names[at] = Some(name);
        }
    }
    let named = paths.into_iter().zip(titles).zip(names);
    named
        .zip(reals)
        .map(|(((path, title), origin), (real, stamp))| Project {
            stamp: Some(stamp),
            path,
            title,
            origin,
            real,
        })
        .collect()
}

fn origins(paths: &[&Path]) -> Vec<String> {
    let usual = |path: &Path| usize::from(path.file_name().is_some_and(|name| name == USUAL));
    let folders: Vec<Vec<_>> = paths
        .iter()
        .map(|path| {
            let above = path.ancestors().skip(1 + usual(path));
            above.filter_map(Path::file_name).collect()
        })
        .collect();
    let ways: Vec<_> = (0..paths.len())
        .map(|at| {
            let own = &folders[at];
            (1..=own.len()).map(|n| &own[..n]).find(|way| {
                let mut others = folders.iter().enumerate().filter(|(i, _)| *i != at);
                others.all(|(_, other)| !other.starts_with(way))
            })
        })
        .collect();
    let whole = |parts: &[&OsStr]| {
        let path: PathBuf = parts.iter().rev().collect();
        path.display().to_string()
    };
    let last = |at: usize| ways[at].and_then(<[_]>::last);
    (0..paths.len())
        .map(|at| match (ways[at], last(at)) {
            (Some(way), Some(name)) => {
                if (0..paths.len()).any(|i| i != at && last(i) == Some(name)) {
                    whole(way)
                } else {
                    name.to_string_lossy().into_owned()
                }
            }
            _ => {
                let path = paths[at];
                let mut parents = path.ancestors().skip(1 + usual(path));
                let name = parents.find_map(|parent| {
                    let tail = path.strip_prefix(parent).ok()?;
                    let mut others = (0..paths.len()).filter(|&i| i != at && ways[i].is_none());
                    others.all(|i| !paths[i].ends_with(tail)).then_some(tail)
                });
                name.unwrap_or(path).display().to_string()
            }
        })
        .collect()
}

pub(super) fn matches(project: &Project, home: Option<&Path>, query: &str) -> bool {
    let own = home.and_then(|home| project.path.strip_prefix(home).ok());
    let own = own.unwrap_or(&project.path);
    let own = own.parent().unwrap_or(own);
    let mut names: Vec<_> = (own.iter().rev().take(2))
        .map(|part| part.to_string_lossy().to_lowercase())
        .collect();
    let file = project.path.file_name().filter(|name| *name != USUAL);
    names.extend(file.map(|name| name.to_string_lossy().to_lowercase()));
    names.push(project.title.to_lowercase());
    names.extend(project.origin.as_ref().map(|name| name.to_lowercase()));
    has_words(&query.to_lowercase(), &names)
}

pub(super) fn has_words(query: &str, names: &[String]) -> bool {
    query
        .split_whitespace()
        .all(|word| names.iter().any(|name| name.contains(word)))
}

static WRITING: Mutex<()> = Mutex::new(());
static DUE: Mutex<Option<Bar>> = Mutex::new(None);

fn due() -> MutexGuard<'static, Option<Bar>> {
    DUE.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn memory(file: &str) -> Option<PathBuf> {
    let folder = dirs::state_dir().or_else(dirs::data_local_dir)?;
    Some(folder.join("gemma").join(file))
}

pub fn remembered<T: DeserializeOwned + Default>(list: &Path) -> T {
    gemma_shared::record(list).unwrap_or_default()
}

pub(super) fn folders(kind: &str) -> Vec<PathBuf> {
    let known: Option<Folders> = memory(FOLDERS_USED).map(|list| remembered(&list));
    known
        .and_then(|mut known| known.remove(kind))
        .unwrap_or_default()
}

pub(super) fn around<'a>(project: &'a Path, home: Option<&Path>) -> Option<&'a Path> {
    let usual = usize::from(project.ends_with(USUAL));
    let around = project.ancestors().nth(1 + usual);
    around.filter(|dir| home.is_none_or(|home| !dir.starts_with(home)))
}

pub(super) fn use_folder(kind: &str, folder: &Path) {
    if let Some(list) = memory(FOLDERS_USED) {
        let _ = revise(&list, |known: &mut Folders| {
            put_first(known.entry(kind.to_owned()).or_default(), folder, USED);
        });
    }
}

fn lasts(path: &Path) -> bool {
    let short_lived = [std::env::temp_dir(), "/tmp".into(), "/var/tmp".into()];
    !short_lived.iter().any(|dir| path.starts_with(dir))
}

pub(super) fn visit(path: &Path) {
    if lasts(path)
        && let Some(list) = memory(PROJECTS)
    {
        let _ = remember(&list, path);
        if let Some(folder) = around(path, home::folder().as_deref()) {
            use_folder(KIND, folder);
        }
    }
}

fn remember(list: &Path, path: &Path) -> io::Result<()> {
    revise(list, |paths| put_first(paths, path, MEMORY))
}

fn put_first(paths: &mut Vec<PathBuf>, path: &Path, most: usize) {
    paths.retain(|old| old != path);
    paths.insert(0, path.to_owned());
    paths.truncate(most);
}

fn follow(list: &Path, from: &Path, to: &Path) -> io::Result<()> {
    revise(list, |paths: &mut Vec<PathBuf>| {
        for path in paths {
            if path == from {
                *path = to.to_owned();
            } else if let Ok(inner) = path.strip_prefix(from) {
                *path = to.join(inner);
            }
        }
    })
}

pub fn revise<T>(list: &Path, change: impl FnOnce(&mut T)) -> io::Result<()>
where
    T: Clone + Default + DeserializeOwned + PartialEq + Serialize,
{
    let _alone = WRITING.lock();
    let old: T = remembered(list);
    let mut new = old.clone();
    change(&mut new);
    if new == old {
        return Ok(());
    }
    let text = serde_json::to_vec_pretty(&new)?;
    let folder = list.parent().unwrap_or(list);
    fs::create_dir_all(folder)?;
    let mut file = blank(folder)?;
    file.write_all(&text)?;
    system::persist(file, list)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORKSPACE: &str = r#"{"nodes":{"a":{"kind":"b"}}}"#;

    fn folder() -> (tempfile::TempDir, PathBuf) {
        let folder = tempfile::tempdir_in("target").unwrap();
        let root = folder.path().real().unwrap();
        (folder, root)
    }

    fn put(root: &Path, file: &str, text: &str) -> PathBuf {
        let path = root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        path
    }

    #[test]
    fn a_title_comes_from_the_folder_or_from_a_name_of_its_own() {
        for (path, name) in [
            ("/p/figure-2-9/workspace.json", "Figure 2-9"),
            ("/p/trim-path/workspace.json", "Trim path"),
            ("/p/wheel/night_ride.json", "Night ride"),
            ("/p/Été/workspace.json", "Été"),
            ("/p/--/workspace.json", "--"),
            ("/workspace.json", "Workspace.json"),
        ] {
            assert_eq!(title(Path::new(path)), name, "{path}");
        }
    }

    #[test]
    fn each_window_keeps_its_tabs_and_the_next_one_gets_those_of_closed_windows() {
        let (_folder, root) = folder();
        let tabs = root.join(TABS);
        let bar = |name: &str| Bar {
            open: vec![name.into()],
            front: Some(name.into()),
            waiting: vec!["offline".into()],
        };
        let (_, one) = Bar::take_over(&tabs).unwrap();
        let (_, two) = Bar::take_over(&tabs).unwrap();
        bar("one").write(&one).unwrap();
        bar("two").write(&two).unwrap();
        assert!(Bar::take_over(&tabs).unwrap().0.open.is_empty());
        one.unlock().unwrap();
        let (next, _held) = Bar::take_over(&tabs).unwrap();
        assert!(next == bar("one"));
        two.unlock().unwrap();
        assert!(Bar::take_over(&tabs).unwrap().0 == bar("two"));
    }

    #[test]
    fn a_project_is_kept_in_a_folder_that_is_worth_going_back_to() {
        let folder = |path| around(Path::new(path), Some(Path::new("/home/a/Gemma")));
        for (path, kept) in [
            ("/w/Songs/Beat/workspace.json", Some("/w/Songs")),
            ("/w/Songs/take 2.json", Some("/w/Songs")),
            ("/home/a/Gemma/Beat/workspace.json", None),
        ] {
            assert_eq!(folder(path), kept.map(Path::new), "{path}");
        }
    }

    #[test]
    fn the_search_finds_workspaces_and_leaves_other_files_and_folders_alone() {
        let (_folder, root) = folder();
        let own = put(&root, "workspace.json", WORKSPACE);
        put(&root, "package.json", r#"{"name": "songs"}"#);
        let copy = put(&root, "night.json", WORKSPACE);
        let deep = put(&root, "songs/wheel/workspace.json", WORKSPACE);
        for (file, text) in [
            ("src/starter.json", WORKSPACE),
            ("songs/wheel/graph.json", r#"{"version":1,"nodes":{}}"#),
            ("songs/empty/workspace.json", r#"{"nodes":{}}"#),
            ("setup.json", r#"{"main":"a","nodes":{"a":{"kind":"b"}}}"#),
            ("songs/broken/workspace.json", r#"{"nodes": {"a": {"#),
            ("node_modules/x/workspace.json", WORKSPACE),
            ("target/x/workspace.json", WORKSPACE),
            (".trash/x/workspace.json", WORKSPACE),
            ("a/b/c/d/workspace.json", WORKSPACE),
        ] {
            put(&root, file, text);
        }
        for start in [&own, &deep] {
            let mut found = near(Some(start), &root).found;
            found.sort();
            assert_eq!(found, [copy.clone(), deep.clone(), own.clone()]);
        }
    }

    #[test]
    fn the_start_page_notices_a_project_in_an_empty_folder_and_its_removal() {
        let (_folder, root) = folder();
        let empty = root.join("new");
        fs::create_dir(&empty).unwrap();
        let changes = || Changes(near(None, &root).seen);
        let before = changes();
        assert!(!before.changed());
        let make = || put(&root, "new/workspace.json", WORKSPACE);
        let remove = || fs::remove_file(empty.join("workspace.json"));
        crate::patience::until(|| {
            let _ = remove();
            make();
            before.changed()
        });
        let before = changes();
        crate::patience::until(|| {
            make();
            remove().unwrap();
            before.changed()
        });
    }

    #[cfg(unix)]
    #[test]
    fn a_circle_of_links_ends_and_names_no_file_twice() {
        let (_folder, root) = folder();
        let own = put(&root, "songs/one/workspace.json", WORKSPACE);
        std::os::unix::fs::symlink(&root, root.join("songs/again")).unwrap();
        assert_eq!(near(Some(&own), &root).found, std::slice::from_ref(&own));
    }

    #[test]
    fn a_missing_recent_project_is_watched_and_its_replacement_is_not_the_original() {
        let (_folder, root) = folder();
        let file = root.join("one/workspace.json");
        let mut watched = BTreeMap::new();
        assert!(list(vec![file.clone()], vec![], vec![], &mut watched).is_empty());
        let changes = Changes(watched);
        assert!(!changes.changed());
        put(&root, "one/workspace.json", WORKSPACE);
        assert!(changes.changed());
        let old = list(vec![file.clone()], vec![], vec![], &mut BTreeMap::new()).remove(0);
        let target = Target {
            path: file,
            stamp: old.stamp,
        };
        target.check().unwrap();
        fs::rename(root.join("one"), root.join("elsewhere")).unwrap();
        put(&root, "one/workspace.json", WORKSPACE);
        assert!(target.check().is_err());
    }

    #[test]
    fn nothing_is_listed_twice() {
        let (_folder, root) = folder();
        let file = |name: &str| put(&root, name, WORKSPACE);
        let own = file("workspace.json");
        let (wheel, sweep) = (
            file("a/wheel/workspace.json"),
            file("b/sweep/workspace.json"),
        );
        let old = file("old/workspace.json");
        let all = list(
            vec![
                own.clone(),
                old.clone(),
                root.join("gone.json"),
                own.clone(),
            ],
            vec![wheel.clone()],
            vec![wheel.clone(), sweep.clone(), old.clone(), own.clone()],
            &mut BTreeMap::new(),
        );
        let paths: Vec<_> = all.into_iter().map(|project| project.path).collect();
        assert_eq!(paths, [own, old, wheel, sweep]);
    }

    #[test]
    fn projects_with_one_title_name_the_folder_that_differs() {
        let (_folder, root) = folder();
        let file = |name: &str| put(&root, name, WORKSPACE);
        let recent = vec![
            file("may/songs/wheel/workspace.json"),
            file("june/songs/wheel/workspace.json"),
            file("july/wheel.json"),
            file("july/other.json"),
        ];
        let all = list(recent, vec![], vec![], &mut BTreeMap::new());
        let origins: Vec<_> = all.iter().map(|p| p.origin.as_deref()).collect();
        assert_eq!(origins, [Some("may"), Some("june"), Some("july"), None]);
        assert!(matches(&all[0], None, "MAY wheel") && !matches(&all[1], None, "may wheel"));
    }

    #[test]
    fn no_two_projects_have_one_title_and_one_origin() {
        let origins = |paths: &[&str]| {
            let paths: Vec<_> = paths.iter().map(Path::new).collect();
            origins(&paths).join(" | ").replace('\\', "/")
        };
        assert_eq!(
            origins(&[
                "/may/songs/wheel/workspace.json",
                "/june/songs/wheel/workspace.json",
                "/june/wheel.json",
            ]),
            "may | june/songs | june"
        );
        assert_eq!(
            origins(&["/art/wheel.json", "/art/wheel/workspace.json"]),
            "wheel.json | wheel/workspace.json"
        );
        assert_eq!(
            origins(&["/art/wheel.json", "/old/art/wheel.json"]),
            "wheel.json | old"
        );
        assert_eq!(
            origins(&[
                "/may/wheel.json",
                "/may/wheel/workspace.json",
                "/june/wheel.json",
                "/june/wheel/workspace.json",
            ]),
            "may/wheel.json | may/wheel/workspace.json | june/wheel.json | june/wheel/workspace.json"
        );
    }

    #[test]
    fn a_large_folder_does_not_break_the_limits() {
        let (_folder, root) = folder();
        for i in 0..FILES + 40 {
            put(&root, &format!("{i}.json"), WORKSPACE);
        }
        put(&root, "below/workspace.json", WORKSPACE);
        let mut search = Search::new();
        search.end += Duration::from_secs(60);
        search.folder(&root, 1);
        assert_eq!((search.found.len(), search.cut), (FILES, true));
        let mut search = Search::new();
        search.whole = true;
        search.folder(&root, 1);
        assert_eq!((search.found.len(), search.cut), (FILES + 41, false));
        let mut search = Search::new();
        search.end = Instant::now();
        search.folder(&root, 1);
        assert!(search.found.is_empty());
    }

    #[test]
    fn the_last_file_comes_first_and_the_list_stays_short() {
        let (_folder, root) = folder();
        let list = root.join("state/recent.json");
        let known = || remembered::<Vec<PathBuf>>(&list);
        let file = |n: usize| PathBuf::from(format!("/w/{n}.json"));
        for n in (0..MEMORY + 5).chain([MEMORY, MEMORY]) {
            remember(&list, &file(n)).unwrap();
        }
        let paths = known();
        assert_eq!(paths.len(), MEMORY);
        assert_eq!(paths[..2], [file(MEMORY), file(MEMORY + 4)]);
        follow(&list, Path::new("/w"), Path::new("/v")).unwrap();
        assert_eq!(known()[0], Path::new("/v").join(format!("{MEMORY}.json")));
        fs::write(&list, "{").unwrap();
        assert!(known().is_empty());
        remember(&list, &file(1)).unwrap();
        assert_eq!(known(), [file(1)]);
    }
}
