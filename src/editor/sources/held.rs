use gemma::Code;
use gemma_shared::Real as _;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, LazyLock, Mutex, MutexGuard},
    time::SystemTime,
};
use tempfile::TempDir;

const LINKED: [&str; 4] = ["node_modules", "demos", "variants", "groups"];

#[derive(Default)]
struct Held {
    good: Option<Arc<Code>>,
    bad: Option<Arc<Code>>,
    folder: Option<TempDir>,
}

fn held() -> MutexGuard<'static, BTreeMap<PathBuf, Held>> {
    static HELD: Mutex<BTreeMap<PathBuf, Held>> = Mutex::new(BTreeMap::new());
    HELD.lock().unwrap()
}

pub fn release() {
    held().clear();
}

struct Program {
    path: PathBuf,
    built: SystemTime,
}

static PROGRAM: LazyLock<Option<Program>> = LazyLock::new(|| {
    let path = std::env::current_exe().ok()?;
    let built = modified(&path)?;
    Some(Program { path, built })
});

pub fn remember_program() {
    LazyLock::force(&PROGRAM);
}

pub fn program() -> &'static str {
    static NAME: LazyLock<String> = LazyLock::new(|| {
        let program = PROGRAM.as_ref();
        program.map_or_else(String::new, |p| format!("{:?} {:?}", p.path, p.built))
    });
    &NAME
}

fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).ok()?.modified().ok()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gemma {
    pub base: PathBuf,
    pub code: Arc<Code>,
    pub kept: Option<PathBuf>,
    newer: bool,
}

impl Gemma {
    pub fn around(root: &Path, used: &mut BTreeSet<PathBuf>) -> Option<Self> {
        let shipped = gemma::project::libraries().and_then(Path::parent);
        let base = [Some(root), shipped].into_iter().flatten().find(|dir| {
            let program = dir.join("src/bun.ts");
            let there = program.is_file();
            used.insert(program);
            there
        })?;
        let mut code = Code::new();
        for folder in ["src", "ui"] {
            scripts(base, Path::new(folder), &mut code, used);
        }
        library(base, Path::new("libraries"), &mut code, used);
        let mut gemma = Self {
            base: base.to_owned(),
            code: Arc::new(code),
            kept: None,
            newer: newer(base, used),
        };
        gemma.hold();
        Some(gemma)
    }

    fn hold(&mut self) {
        let mut all = held();
        let Some(held) = all.get_mut(&self.base) else {
            return;
        };
        if held.bad.as_ref() != Some(&self.code) {
            return;
        }
        let Some(good) = held.good.clone() else {
            return;
        };
        if held.folder.is_none() {
            held.folder = written(&self.base, &good).ok();
        }
        if let Some(folder) = &held.folder {
            self.kept = Some(folder.path().to_owned());
            self.code = good;
        }
    }

    pub fn libraries(&self) -> Option<PathBuf> {
        let dir = self.kept.as_ref().unwrap_or(&self.base).join("libraries");
        dir.join("core/package.json").is_file().then_some(dir)
    }

    pub fn doubtful(&self) -> bool {
        self.newer
            && self.kept.is_none()
            && (held().get(&self.base))
                .and_then(|held| held.good.as_ref())
                .is_some_and(|good| *good != self.code)
    }

    pub fn fits(&self) {
        if self.kept.is_none() {
            let good = Some(self.code.clone());
            let (bad, folder) = Default::default();
            held().insert(self.base.clone(), Held { good, bad, folder });
        }
    }

    pub fn misfits(&self) -> bool {
        let doubtful = self.doubtful();
        if doubtful && let Some(held) = held().get_mut(&self.base) {
            held.bad = Some(self.code.clone());
        }
        doubtful
    }
}

fn entries(dir: &Path) -> impl Iterator<Item = fs::DirEntry> + use<> {
    let entries = fs::read_dir(dir).into_iter().flatten().flatten();
    entries.filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
}

fn add(base: &Path, file: PathBuf, code: &mut Code, used: &mut BTreeSet<PathBuf>) {
    if let Ok(bytes) = fs::read(base.join(&file)) {
        used.insert(base.join(&file));
        code.insert(file, bytes);
    }
}

fn scripts(base: &Path, folder: &Path, code: &mut Code, used: &mut BTreeSet<PathBuf>) {
    used.insert(base.join(folder));
    for entry in entries(&base.join(folder)) {
        let file = folder.join(entry.file_name());
        if file
            .extension()
            .is_some_and(|kind| kind == "js" || kind == "ts" || kind == "json")
        {
            add(base, file, code, used);
        }
    }
}

fn library(base: &Path, folder: &Path, code: &mut Code, used: &mut BTreeSet<PathBuf>) {
    used.insert(base.join(folder));
    for entry in entries(&base.join(folder)) {
        let file = folder.join(entry.file_name());
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => {
                if !LINKED.iter().any(|name| entry.file_name() == *name) {
                    library(base, &file, code, used);
                }
            }
            Ok(kind) if kind.is_file() => add(base, file, code, used),
            _ => {}
        }
    }
}

pub(super) fn same_package(original: &Path, local: &Path, used: &mut BTreeSet<PathBuf>) -> bool {
    fn files(dir: &Path, used: &mut BTreeSet<PathBuf>) -> io::Result<BTreeSet<PathBuf>> {
        used.insert(dir.to_owned());
        let mut files = BTreeSet::new();
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            if LINKED.iter().any(|name| entry.file_name() == *name) {
                continue;
            }
            let path = entry.path();
            let kind = entry.file_type()?;
            if kind.is_symlink() {
                return Err(io::ErrorKind::InvalidData.into());
            }
            if kind.is_dir()
                || super::module_file(&path)
                || path.extension().is_some_and(|ext| ext == "json")
                || path.to_string_lossy().ends_with(".d.ts")
            {
                files.insert(entry.file_name().into());
            }
        }
        Ok(files)
    }
    let (Ok(source), Ok(copy)) = (files(original, used), files(local, used)) else {
        return false;
    };
    source == copy
        && source.into_iter().all(|file| {
            let from = original.join(&file);
            let to = local.join(&file);
            if from.is_dir() {
                return same_package(&from, &to, used);
            }
            used.insert(to.clone());
            used.insert(from.clone());
            fs::read(from).is_ok_and(|bytes| fs::read(to).is_ok_and(|found| bytes == found))
        })
}

fn newer(base: &Path, used: &mut BTreeSet<PathBuf>) -> bool {
    fn rust(dir: &Path, files: &mut Vec<PathBuf>) {
        for entry in entries(dir) {
            let path = entry.path();
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                rust(&path, files);
            } else if path.extension().is_some_and(|kind| kind == "rs") {
                files.push(path);
            }
        }
    }
    let Some(Program { path, built }) = &*PROGRAM else {
        return false;
    };
    let mut files = vec![path.clone(), base.join("Cargo.lock")];
    rust(&base.join("src"), &mut files);
    let newer = |path: &PathBuf| modified(path).is_some_and(|time| time > *built);
    let found = files.iter().any(newer);
    used.extend(files);
    found
}

fn written(base: &Path, code: &Code) -> io::Result<TempDir> {
    let folder = tempfile::Builder::new()
        .prefix("gemma-")
        .tempdir_in(std::env::temp_dir().real()?)?;
    for (file, bytes) in code {
        let path = folder.path().join(file);
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, bytes)?;
    }
    for entry in entries(&folder.path().join("libraries")) {
        let library = base.join("libraries").join(entry.file_name());
        for name in LINKED {
            let linked = library.join(name);
            if linked.is_dir() {
                let _ = gemma_shared::system::link(linked, entry.path().join(name));
            }
        }
    }
    Ok(folder)
}
