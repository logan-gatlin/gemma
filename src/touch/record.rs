use super::{
    Ask, HANGS,
    story::{Kind, Slow},
    table::{Cell, Fault, Table},
};
use futures::channel::mpsc::UnboundedSender;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::{
    collections::{BTreeMap, VecDeque},
    fs::{self, File},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering::Relaxed},
        mpsc::{self, RecvTimeoutError},
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const APART: Duration = Duration::from_secs(2);
const PATIENCE: Duration = Duration::from_secs(30);
const FLUSH: Duration = Duration::from_millis(500);
const AGAIN: Duration = Duration::from_secs(5);
const ANSWER: Duration = Duration::from_millis(400);
const REFRESH: Duration = Duration::from_secs(60);
const DAYS: i64 = 60;
const ROOM: i64 = 200 << 20;
const COPY: usize = 40 << 20;
const QUEUE: usize = 128;
const DUE: usize = 32;
const WHOLE: [i64; 2] = [1, 4];
const FILE: u64 = 256 << 10;
const FILES: usize = 4 << 20;
const DEPTH: usize = 6;
const CODE: [&str; 8] = ["ts", "tsx", "js", "mjs", "json", "wgsl", "glsl", "css"];

pub const MISSED: &str = "missed";

pub struct Scene {
    pub root: Option<PathBuf>,
    pub names: BTreeMap<String, (String, String)>,
    pub facts: Value,
    pub sizes: Option<mpsc::Receiver<Value>>,
    pub workspace: Option<Box<dyn FnOnce() -> String + Send>>,
}

enum News {
    Slow(Box<Slow>, Value, Vec<Value>),
    Look,
    End(mpsc::Sender<()>),
}

pub struct Recorder(mpsc::SyncSender<News>);

static LINE: Mutex<Option<mpsc::SyncSender<News>>> = Mutex::new(None);
static LOST: AtomicU64 = AtomicU64::new(0);

pub fn end() {
    let line = LINE.lock().unwrap_or_else(|e| e.into_inner()).take();
    let (done, ended) = mpsc::channel();
    if line.is_some_and(|line| line.try_send(News::End(done)).is_ok()) {
        let _ = ended.recv_timeout(ANSWER);
    }
}

pub fn recall(before: &mut VecDeque<(String, String, f64, usize)>, slow: &Slow) {
    if let Some((verb, node, ms, times)) = before.front_mut()
        && *verb == slow.verb
        && *node == slow.node
    {
        *ms = ms.max(slow.longest());
        *times += 1;
    } else {
        before.push_front((slow.verb.clone(), slow.node.clone(), slow.longest(), 1));
    }
}

impl Recorder {
    pub fn start(asks: UnboundedSender<Ask>) -> Self {
        let (send, news) = mpsc::sync_channel(QUEUE);
        *LINE.lock().unwrap_or_else(|e| e.into_inner()) = Some(send.clone());
        let _ = thread::Builder::new()
            .name("gemma-slow".into())
            .spawn(move || write(&asks, &news));
        Self(send)
    }

    pub fn write(&self, slow: Slow, load: Value, before: &VecDeque<(String, String, f64, usize)>) {
        let before = before.iter().map(
            |(verb, node, ms, times)| json!({"did": verb, "node": node, "ms": ms, "times": times}),
        );
        let news = News::Slow(Box::new(slow), load, before.collect());
        self.miss(self.0.try_send(news).is_err().into());
    }

    pub fn miss(&self, times: u64) {
        LOST.fetch_add(times, Relaxed);
    }

    pub fn look(&self) {
        let _ = self.0.try_send(News::Look);
    }
}

pub fn file() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    let folder = dirs::state_dir().or_else(dirs::data_local_dir)?;
    Some(folder.join("gemma/slow/slow.db"))
}

const MAKE: [&str; 9] = [
    "PRAGMA auto_vacuum = INCREMENTAL",
    "PRAGMA journal_mode = WAL",
    "PRAGMA synchronous = NORMAL",
    "CREATE TABLE IF NOT EXISTS groups (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        kind TEXT NOT NULL, action TEXT NOT NULL, node TEXT NOT NULL, part TEXT NOT NULL,
        UNIQUE (kind, action, node, part)
    )",
    "CREATE TABLE IF NOT EXISTS states (hash TEXT PRIMARY KEY, files BLOB NOT NULL)",
    "CREATE TABLE IF NOT EXISTS entries (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        whose INTEGER NOT NULL, at INTEGER NOT NULL, version TEXT NOT NULL,
        ms REAL NOT NULL, times INTEGER NOT NULL, lit INTEGER NOT NULL,
        open INTEGER NOT NULL, told INTEGER NOT NULL DEFAULT 0, body TEXT, state TEXT
    )",
    "CREATE INDEX IF NOT EXISTS entries_whose ON entries (whose, ms)",
    "CREATE TABLE IF NOT EXISTS worse (
        whose INTEGER NOT NULL, version TEXT NOT NULL, ms REAL NOT NULL,
        PRIMARY KEY (whose, version)
    )",
    "CREATE TABLE IF NOT EXISTS notes (name TEXT PRIMARY KEY, number INTEGER NOT NULL)",
];

const KNOWN: [&str; 5] = [
    "SELECT id, kind, action, node, part FROM groups LIMIT 1",
    "SELECT hash, files FROM states LIMIT 1",
    "SELECT id, whose, at, version, ms, times, lit, open, told, body, state FROM entries LIMIT 1",
    "SELECT whose, version, ms FROM worse LIMIT 1",
    "SELECT name, number FROM notes LIMIT 1",
];

fn cannot(error: impl ToString) -> Fault {
    Fault::new(0xff, error)
}

#[cfg(unix)]
fn private(file: &Path, folder: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _, PermissionsExt as _};
    let folders = fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder);
    folders?;
    fs::set_permissions(folder, fs::Permissions::from_mode(0o700))?;
    let mut open = fs::OpenOptions::new();
    open.create(true).append(true).mode(0o600).open(file)?;
    for end in ["", "-wal", "-shm"] {
        let mut name = file.as_os_str().to_owned();
        name.push(end);
        if Path::new(&name).exists() {
            fs::set_permissions(name, fs::Permissions::from_mode(0o600))?;
        }
    }
    Ok(())
}

#[cfg(not(unix))]
fn private(_: &Path, folder: &Path) -> std::io::Result<()> {
    fs::create_dir_all(folder)
}

#[cfg(unix)]
fn same(file: &Path) -> Option<[u64; 2]> {
    use std::os::unix::fs::MetadataExt as _;
    fs::metadata(file)
        .ok()
        .map(|about| [about.dev(), about.ino()])
}

#[cfg(not(unix))]
fn same(file: &Path) -> Option<[u64; 2]> {
    file.exists().then_some([0; 2])
}

fn try_open(file: &Path) -> Result<Table, Fault> {
    private(file, file.parent().unwrap_or(Path::new("."))).map_err(cannot)?;
    let db = Table::open(file)?;
    for order in MAKE.into_iter().chain(KNOWN) {
        db.run(order, &[])?;
    }
    Ok(db)
}

pub fn open(file: &Path) -> Result<Table, Fault> {
    try_open(file).or_else(|fault| {
        if fault.broken() {
            mend(file)
        } else {
            Err(fault)
        }
    })
}

fn whole(file: &Path) -> Result<Table, Fault> {
    let db = try_open(file)?;
    db.sound()?;
    Ok(db)
}

fn mend(file: &Path) -> Result<Table, Fault> {
    let lock = File::create(file.with_extension("lock")).map_err(cannot)?;
    lock.lock().map_err(cannot)?;
    match whole(file) {
        Err(fault) if fault.broken() => {
            let aside = file.with_extension("broken.db");
            fs::rename(file, &aside).map_err(cannot)?;
            for end in ["db-wal", "db-shm"] {
                let _ = fs::remove_file(file.with_extension(end));
            }
            eprintln!(
                "The record of what was slow was broken ({fault}). It is now in {}, and a new one begins.",
                aside.display()
            );
            try_open(file)
        }
        db => db,
    }
}

struct State {
    hash: String,
    packed: Vec<u8>,
}

struct Episode {
    row: Option<i64>,
    since: SystemTime,
    last: Instant,
    written: Instant,
    times: usize,
    worst: Slow,
    load: Value,
    before: Vec<Value>,
    facts: Value,
    names: BTreeMap<String, (String, String)>,
    state: Option<Arc<State>>,
    sizes: Option<mpsc::Receiver<Value>>,
    dirty: bool,
    over: bool,
}

struct Known {
    root: Option<PathBuf>,
    names: BTreeMap<String, (String, String)>,
    facts: Value,
    state: Option<Arc<State>>,
}

#[derive(Default)]
struct Book {
    db: Option<(Table, [u64; 2])>,
    failed: Option<Instant>,
}

impl Book {
    fn open(&mut self) -> Result<&Table, Fault> {
        let file = file().ok_or_else(|| cannot("There is no folder for it."))?;
        if self
            .db
            .as_ref()
            .is_some_and(|(_, id)| same(&file) != Some(*id))
        {
            self.db = None;
        }
        if self.db.is_none() {
            let db = open(&file)?;
            let id = same(&file).ok_or_else(|| cannot("The file is gone."))?;
            self.db = Some((db, id));
        }
        Ok(&self.db.as_ref().unwrap().0)
    }

    fn keep(&mut self, episode: &mut Episode) -> bool {
        let done = self.open().and_then(|db| store(db, episode));
        let done = match done {
            Err(fault) if fault.broken() => {
                self.db = None;
                let mended = file().map(|file| mend(&file));
                mended
                    .unwrap_or(Err(fault))
                    .map(drop)
                    .and_then(|()| self.open().and_then(|db| store(db, episode)))
            }
            done => done,
        };
        match done {
            Ok(()) => {
                self.failed = None;
                true
            }
            Err(fault) => {
                if self.failed.replace(Instant::now()).is_none() {
                    eprintln!("Gemma cannot write down what was slow: {fault}. It tries again.");
                }
                false
            }
        }
    }

    fn rests(&self) -> bool {
        self.failed.is_some_and(|at| at.elapsed() < AGAIN)
    }
}

fn write(asks: &UnboundedSender<Ask>, news: &mpsc::Receiver<News>) {
    let mut book = Book::default();
    let mut known: Option<Known> = None;
    let mut looked = None;
    let mut episodes: Vec<Episode> = vec![];
    loop {
        let next = if episodes.is_empty() {
            news.recv().map_err(|_| RecvTimeoutError::Disconnected)
        } else {
            news.recv_timeout(FLUSH)
        };
        let mut ended = None;
        match next {
            Ok(News::Slow(slow, load, before)) => {
                if let Some(episode) = episodes.iter_mut().find(|old| old.takes(&slow)) {
                    episode.last = Instant::now();
                    episode.times += usize::from(slow.finished);
                    if slow.longest() > episode.worst.longest() || slow.kind != episode.worst.kind {
                        episode.worst = *slow;
                        episode.load = load;
                    }
                    episode.dirty = true;
                } else {
                    let scene = ask(asks, true);
                    looked = Some(Instant::now());
                    let sizes = take(scene, &mut known);
                    let (names, facts, state) = known
                        .as_ref()
                        .map(|known| {
                            let known = (&known.names, &known.facts, &known.state);
                            (known.0.clone(), known.1.clone(), known.2.clone())
                        })
                        .unwrap_or_default();
                    episodes.push(Episode {
                        row: None,
                        since: SystemTime::now(),
                        last: Instant::now(),
                        written: Instant::now() - FLUSH,
                        times: 1,
                        worst: *slow,
                        load,
                        before,
                        facts,
                        names,
                        state,
                        sizes,
                        dirty: true,
                        over: false,
                    });
                }
            }
            Ok(News::Look) => {
                if looked.is_none_or(|at: Instant| at.elapsed() > REFRESH) {
                    looked = Some(Instant::now());
                    if let Some(scene) = ask(asks, false) {
                        known = Some(Known {
                            root: scene.root,
                            names: scene.names,
                            facts: scene.facts,
                            state: None,
                        });
                    }
                }
            }
            Ok(News::End(done)) => ended = Some(done),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        for episode in &mut episodes {
            let sizes = episode
                .sizes
                .as_ref()
                .and_then(|sizes| sizes.try_recv().ok());
            if let Some(sizes) = sizes {
                episode.facts["outputs"] = sizes;
                episode.sizes = None;
                episode.dirty = true;
            }
            if !episode.over && (ended.is_some() || !episode.goes_on()) {
                (episode.over, episode.dirty) = (true, true);
            }
        }
        let now = ended.is_some();
        for episode in episodes.iter_mut().filter(|episode| episode.dirty) {
            if !now && book.rests() {
                break;
            }
            if now || episode.over || episode.written.elapsed() >= FLUSH {
                episode.written = Instant::now();
                episode.dirty = !book.keep(episode);
            }
        }
        episodes.retain(|episode| episode.dirty || !episode.over);
        shorten(&mut episodes);
        if let Some(done) = ended {
            let _ = done.send(());
            return;
        }
    }
}

fn shorten(episodes: &mut Vec<Episode>) {
    while episodes.len() > DUE {
        episodes.remove(0);
        LOST.fetch_add(1, Relaxed);
    }
    let mut room = COPY;
    let mut last: Option<Arc<State>> = None;
    for episode in episodes.iter_mut().rev() {
        let Some(state) = &episode.state else {
            continue;
        };
        if last.as_ref().is_some_and(|last| Arc::ptr_eq(last, state)) {
            continue;
        }
        if let Some(left) = room.checked_sub(state.packed.len()) {
            room = left;
            last = Some(state.clone());
        } else {
            episode.state = None;
        }
    }
}

impl Episode {
    fn goes_on(&self) -> bool {
        let patience = if self.worst.finished || self.worst.kind == Kind::Lost {
            APART
        } else {
            PATIENCE
        };
        self.last.elapsed() < patience
    }

    fn takes(&self, slow: &Slow) -> bool {
        let worst = &self.worst;
        let hung = worst.verb == HANGS && !worst.finished;
        let kind = worst.kind == slow.kind || !worst.finished && slow.kind == Kind::Lost;
        let what = (&worst.node, &worst.control) == (&slow.node, &slow.control);
        !self.over && kind && worst.verb == slow.verb && (what || hung) && self.goes_on()
    }
}

fn ask(asks: &UnboundedSender<Ask>, whole: bool) -> Option<Scene> {
    let (tell, told) = mpsc::channel();
    asks.unbounded_send(Ask::Scene(whole, tell)).ok()?;
    told.recv_timeout(ANSWER).ok()
}

fn take(scene: Option<Scene>, known: &mut Option<Known>) -> Option<mpsc::Receiver<Value>> {
    let (mut text, mut sizes) = (None, None);
    if let Some(scene) = scene {
        sizes = scene.sizes;
        text = scene.workspace.map(|workspace| workspace());
        *known = Some(Known {
            root: scene.root,
            names: scene.names,
            facts: scene.facts,
            state: known.take().and_then(|known| known.state),
        });
    }
    let known = known.as_mut()?;
    let mut files = BTreeMap::new();
    let mut room = FILES;
    if let Some(root) = &known.root {
        gather(root, root, DEPTH, &mut room, &mut files);
    }
    files.extend(text.map(|text| ("workspace.json".to_owned(), text)));
    known.state = pack(&files, known.state.take());
    sizes
}

fn pack(files: &BTreeMap<String, String>, last: Option<Arc<State>>) -> Option<Arc<State>> {
    if files.is_empty() {
        return None;
    }
    let text = json!(files).to_string();
    let hash: String = Sha256::digest(&text)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    last.filter(|last| last.hash == hash).or_else(|| {
        let packed = zstd::encode_all(text.as_bytes(), 3).ok()?;
        (packed.len() <= COPY).then(|| Arc::new(State { hash, packed }))
    })
}

fn gather(
    root: &Path,
    folder: &Path,
    depth: usize,
    room: &mut usize,
    files: &mut BTreeMap<String, String>,
) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let (path, name) = (entry.path(), entry.file_name());
        let name = name.to_string_lossy();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if name.starts_with('.') || matches!(&*name, "node_modules" | "assets" | "target") {
            continue;
        }
        if kind.is_dir() && depth > 0 {
            gather(root, &path, depth - 1, room, files);
        } else if kind.is_file()
            && path
                .extension()
                .is_some_and(|kind| CODE.iter().any(|code| kind == *code))
            && entry.metadata().is_ok_and(|about| about.len() <= FILE)
            && let Ok(text) = fs::read_to_string(&path)
            && let Some(left) = room.checked_sub(text.len())
            && let Ok(inside) = path.strip_prefix(root)
        {
            *room = left;
            files.insert(inside.to_string_lossy().replace('\\', "/"), text);
        }
    }
}

pub fn seconds(at: SystemTime) -> i64 {
    at.duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs() as i64)
}

fn store(db: &Table, episode: &mut Episode) -> Result<(), Fault> {
    let worst = &episode.worst;
    let title = |id: &str| {
        let name = episode.names.get(id);
        name.map_or(id.to_owned(), |(title, _)| title.clone())
    };
    let id = Some(&worst.held).filter(|held| !held.is_empty());
    let id = id.unwrap_or(&worst.node);
    let kind = episode.names.get(id).map(|(_, kind)| kind.as_str());
    let node = kind.unwrap_or(id);
    let part = worst.chain.iter().max_by(|a, b| a.ms.total_cmp(&b.ms));
    let part = part.map_or("", |part| part.part.as_str());
    let mut action = worst.verb.clone();
    if action.is_empty() {
        action.clone_from(&worst.gesture);
    }
    if !worst.control.is_empty() {
        action = format!("{action} {}", worst.control);
    }
    let mut slow = json!(worst);
    for ran in slow["ran"].as_array_mut().into_iter().flatten() {
        let name = ran["node"].as_str().map(title);
        ran["title"] = json!(name);
    }
    let body = json!({
        "said": worst.said(title),
        "slow": slow,
        "load": episode.load,
        "before": episode.before,
        "scene": episode.facts,
    });
    let (ms, body) = (worst.longest(), body.to_string());
    let sort = json!(worst.kind);
    let group = [sort.as_str().unwrap_or_default(), &action, node, part].map(Cell::from);
    let lost = LOST.load(Relaxed);
    let lit = if worst.hand.or(worst.picture).is_some() {
        i64::from(worst.lit)
    } else {
        2
    };
    let row = db.together(|| {
        let old = match episode.row {
            Some(row) => {
                let own = "SELECT whose, (SELECT count(*) FROM entries e
                    WHERE e.whose = entries.whose) FROM entries WHERE id = ?1";
                db.run(own, &[row.into()])?
                    .first()
                    .map(|own| (row, own[0].whole(), own[1].whole() == 1))
            }
            None => None,
        };
        if old.is_none()
            && let Some(state) = &episode.state
        {
            let known = db.run(
                "SELECT 1 FROM states WHERE hash = ?1",
                &[(&*state.hash).into()],
            )?;
            if known.is_empty() {
                let state = [(&*state.hash).into(), state.packed.clone().into()];
                db.run("INSERT INTO states VALUES (?1, ?2)", &state)?;
            }
        }
        let find =
            "SELECT id FROM groups WHERE kind = ?1 AND action = ?2 AND node = ?3 AND part = ?4";
        let found = db.run(find, &group)?;
        let whose = if let Some(row) = found.first() {
            row[0].whole()
        } else if let Some((_, whose, true)) = old {
            let change = "UPDATE groups SET kind = ?1, action = ?2, node = ?3, part = ?4
                WHERE id = ?5";
            let [sort, action, node, part] = group;
            db.run(change, &[sort, action, node, part, whose.into()])?;
            whose
        } else {
            let add = "INSERT INTO groups (kind, action, node, part) VALUES (?1, ?2, ?3, ?4)";
            db.run(add, &group)?;
            db.last()
        };
        let facts = [
            whose.into(),
            ms.into(),
            (episode.times as i64).into(),
            lit.into(),
            i64::from(!episode.over).into(),
            (&*body).into(),
        ];
        let row = if let Some((row, ..)) = old {
            let change = "UPDATE entries SET whose = ?1, ms = ?2, times = ?3, lit = ?4,
                open = ?5, body = ?6 WHERE id = ?7";
            db.run(change, &[&facts[..], &[row.into()]].concat())?;
            row
        } else {
            let more = [
                seconds(episode.since).into(),
                crate::release::VERSION.into(),
                episode
                    .state
                    .as_ref()
                    .map_or(Cell::None, |state| (&*state.hash).into()),
            ];
            db.run(
                "INSERT INTO entries (whose, ms, times, lit, open, body, at, version, state)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                &[&facts[..], &more].concat(),
            )?;
            db.last()
        };
        if lost > 0 {
            db.run(
                "INSERT INTO notes VALUES (?1, ?2)
                ON CONFLICT (name) DO UPDATE SET number = number + ?2",
                &[MISSED.into(), (lost as i64).into()],
            )?;
        }
        tidy(db, whose)?;
        shrink(db, ROOM)?;
        Ok(row)
    })?;
    episode.row = Some(row);
    LOST.fetch_sub(lost, Relaxed);
    let _ = db.run("PRAGMA incremental_vacuum", &[]);
    Ok(())
}

pub fn size() -> u64 {
    let Some(file) = file().filter(|file| file.exists()) else {
        return 0;
    };
    let held = open(&file).and_then(|db| db.run("SELECT 1 FROM entries LIMIT 1", &[]));
    if held.is_ok_and(|found| found.is_empty()) {
        return 0;
    }
    let parts = ["", "-wal", "-shm"].map(|end| {
        let mut name = file.as_os_str().to_owned();
        name.push(end);
        fs::metadata(name).map_or(0, |part| part.len())
    });
    parts.iter().sum()
}

pub fn clear() -> Result<(), String> {
    let Some(file) = file().filter(|file| file.exists()) else {
        return Ok(());
    };
    let emptied = || -> Result<(), Fault> {
        let db = open(&file)?;
        for order in [
            "DELETE FROM entries",
            "DELETE FROM states",
            "DELETE FROM worse",
            "DELETE FROM groups",
            "VACUUM",
            "PRAGMA wal_checkpoint(TRUNCATE)",
        ] {
            db.run(order, &[])?;
        }
        Ok(())
    };
    emptied().map_err(|fault| fault.to_string())
}

fn tidy(db: &Table, whose: i64) -> Result<(), Fault> {
    db.run(
        "UPDATE entries SET body = NULL, state = NULL
        WHERE whose = ?1 AND body IS NOT NULL
        AND id NOT IN (SELECT id FROM entries WHERE whose = ?1 ORDER BY ms DESC, id LIMIT ?2)
        AND id NOT IN (SELECT id FROM entries WHERE whose = ?1 ORDER BY id DESC LIMIT ?3)",
        &[whose, WHOLE[0], WHOLE[1]].map(Cell::from),
    )?;
    db.run(
        "DELETE FROM entries WHERE at < ?1 +
            (SELECT min(at) FROM (SELECT at FROM entries ORDER BY id DESC LIMIT 20))",
        &[(-DAYS * 24 * 3600).into()],
    )?;
    forget(db)
}

fn forget(db: &Table) -> Result<(), Fault> {
    for order in [
        "DELETE FROM states WHERE hash NOT IN
            (SELECT state FROM entries WHERE state IS NOT NULL)",
        "DELETE FROM groups WHERE id NOT IN (SELECT whose FROM entries)",
        "DELETE FROM worse WHERE whose NOT IN (SELECT id FROM groups)",
    ] {
        db.run(order, &[])?;
    }
    Ok(())
}

const LEAVE: [&str; 4] = [
    "UPDATE entries SET state = NULL WHERE state = (SELECT hash FROM states
        WHERE hash NOT IN (SELECT state FROM kept) AND hash NOT IN (SELECT state FROM worst)
        ORDER BY length(files) DESC LIMIT 1)",
    "UPDATE entries SET state = NULL WHERE state = (SELECT hash FROM states
        WHERE hash NOT IN (SELECT state FROM kept)
        ORDER BY length(files) DESC LIMIT 1)",
    "UPDATE entries SET body = NULL WHERE id IN (SELECT id FROM entries
        WHERE body IS NOT NULL AND id NOT IN (SELECT id FROM kept)
        AND id NOT IN (SELECT id FROM worst) ORDER BY id LIMIT 50)",
    "DELETE FROM entries WHERE id IN (SELECT id FROM entries
        WHERE id NOT IN (SELECT id FROM kept) AND id NOT IN (SELECT id FROM worst)
        ORDER BY id LIMIT 50)",
];

fn shrink(db: &Table, room: i64) -> Result<(), Fault> {
    let number = |name: &str| -> Result<i64, Fault> {
        let rows = db.run(&format!("PRAGMA {name}"), &[])?;
        Ok(rows.first().map_or(0, |row| row[0].whole()))
    };
    let mut ways = LEAVE.iter().peekable();
    while let Some(way) = ways.peek()
        && (number("page_count")? - number("freelist_count")?) * number("page_size")? > room
    {
        let order = format!(
            "WITH kept AS (SELECT id, ifnull(state, '') AS state FROM entries
                ORDER BY id DESC LIMIT 1),
            worst AS (SELECT id, ifnull(state, '') AS state FROM entries e WHERE id =
                (SELECT id FROM entries WHERE whose = e.whose ORDER BY ms DESC, id LIMIT 1))
            {way}"
        );
        db.run(&order, &[])?;
        if db.changed() == 0 {
            ways.next();
        }
        forget(db)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slow(verb: &str, ms: f64) -> Slow {
        Slow {
            start: Instant::now(),
            at: Instant::now(),
            gesture: "move".into(),
            verb: verb.into(),
            node: "a".into(),
            control: String::new(),
            held: String::new(),
            guest: false,
            kind: Kind::Use,
            finished: true,
            lit: false,
            hand: None,
            picture: Some(ms),
            whole: None,
            chain: vec![],
            ran: vec![],
        }
    }

    fn episode(verb: &str, ms: f64, copy: usize) -> Episode {
        let mut packed = vec![0; copy];
        for (at, piece) in packed.chunks_mut(32).enumerate() {
            let noise = Sha256::digest(format!("{verb}{ms}{at}"));
            piece.copy_from_slice(&noise[..piece.len()]);
        }
        let hash = format!("{verb}{ms}");
        Episode {
            row: None,
            since: SystemTime::now(),
            last: Instant::now(),
            written: Instant::now(),
            times: 1,
            worst: slow(verb, ms),
            load: Value::Null,
            before: vec![],
            facts: Value::Null,
            names: BTreeMap::new(),
            state: Some(Arc::new(State { hash, packed })),
            sizes: None,
            dirty: true,
            over: true,
        }
    }

    fn count(db: &Table, what: &str) -> i64 {
        db.run(&format!("SELECT {what}"), &[]).unwrap()[0][0].whole()
    }

    #[test]
    fn a_group_counts_every_time_and_keeps_its_worst_whole() {
        let folder = tempfile::tempdir().unwrap();
        let db = open(&folder.path().join("slow/slow.db")).unwrap();
        for ms in [900., 200., 210., 220., 230., 240., 250.] {
            store(&db, &mut episode("turned", ms, 10)).unwrap();
        }
        assert_eq!(count(&db, "count(*) FROM entries"), 7);
        assert_eq!(
            count(&db, "count(*) FROM entries WHERE body IS NOT NULL"),
            5
        );
        assert_eq!(count(&db, "count(*) FROM states"), 5);
        let groups = crate::touch::report::groups(&db, 0).unwrap();
        let listed: Vec<_> = groups
            .iter()
            .map(|g| (g.times, g.worst_ms, g.usual_ms))
            .collect();
        assert_eq!(listed, [(7, 900., 230.)]);

        let mut more = episode("moved", 300., 10);
        store(&db, &mut more).unwrap();
        let before = count(&db, "whose FROM entries ORDER BY id DESC LIMIT 1");
        more.worst = slow("pressed", 400.);
        store(&db, &mut more).unwrap();
        assert_eq!(
            before,
            count(&db, "whose FROM entries ORDER BY id DESC LIMIT 1")
        );
        db.run("DELETE FROM entries", &[]).unwrap();
        store(&db, &mut more).unwrap();
        assert_eq!(count(&db, "count(*) FROM entries"), 1);
    }

    #[test]
    fn large_copies_go_before_any_entry() {
        let folder = tempfile::tempdir().unwrap();
        let db = open(&folder.path().join("slow.db")).unwrap();
        for ms in 0..40 {
            store(&db, &mut episode("turned", ms.into(), 100)).unwrap();
        }
        for verb in ["a", "b", "c", "d"] {
            store(&db, &mut episode(verb, 50., 400_000)).unwrap();
        }
        shrink(&db, 700_000).unwrap();
        assert_eq!(count(&db, "count(*) FROM entries"), 44);
        assert_eq!(count(&db, "count(*) FROM states WHERE hash = 'd50'"), 1);
        shrink(&db, 0).unwrap();
        let left = "count(*) FROM entries WHERE body IS NOT NULL";
        assert_eq!(count(&db, left), 5);
        assert_eq!(count(&db, "CAST(max(ms) AS INTEGER) FROM entries"), 50);
    }

    #[test]
    fn a_broken_or_old_file_is_put_aside() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("slow.db");
        for old in [vec![7; 9000], vec![]] {
            fs::write(&file, &old).unwrap();
            if old.is_empty() {
                let db = Table::open(&file).unwrap();
                db.run("CREATE TABLE groups (id INTEGER)", &[]).unwrap();
            }
            let db = open(&file).unwrap();
            store(&db, &mut episode("turned", 100., 10)).unwrap();
            assert!(file.with_extension("broken.db").exists());
        }
    }
}
