use crate::bun_command;
use crate::scripts::{CORE, Scripts, Texts, toolkit};
use sha2::{Digest, Sha256};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
    time::{Duration, SystemTime},
};

const KEPT: usize = 16;
const UNUSED: Duration = Duration::from_hours(7 * 24);
const ENTRY: &str = "bun.js";

fn files(engine: &Texts) -> Vec<(PathBuf, String)> {
    let place = |name: &str| match CORE.iter().find(|(core, _)| *core == name) {
        Some((_, path)) => path.into(),
        None => format!("src/{name}.ts").into(),
    };
    let scripts = engine
        .iter()
        .map(|(name, text)| (place(name), text.clone()));
    scripts.chain([(place("ui"), toolkit())]).collect()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn failed(error: impl std::fmt::Display) -> io::Error {
    io::Error::other(error.to_string())
}

fn build(folder: &Path, files: &[(PathBuf, String)]) -> io::Result<()> {
    for (path, text) in files {
        let path = folder.join(path);
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, text)?;
    }
    let built = bun_command()
        .current_dir(folder)
        .args(["build", "--bytecode", "--target=bun", "--format=cjs"])
        .args(["--sourcemap=external", "--outdir=out"])
        .args(
            [
                "bun",
                "office",
                "porch",
                "finder",
                "imports",
                "fetch",
                "thumbnail",
            ]
            .map(|name| format!("src/{name}.ts")),
        )
        .output()?;
    if built.status.success() {
        Ok(())
    } else {
        Err(failed(String::from_utf8_lossy(&built.stderr).trim()))
    }
}

fn prepared(engine: &Texts) -> io::Result<PathBuf> {
    let files = files(engine);
    let mut hash = Sha256::new();
    hash.update(env!("BUN_SHA256"));
    for (path, text) in &files {
        for bytes in [path.as_os_str().as_encoded_bytes(), text.as_bytes()] {
            hash.update(bytes.len().to_le_bytes());
            hash.update(bytes);
        }
    }
    let cache = dirs::cache_dir().ok_or_else(|| failed("The user cache cannot be found."))?;
    let folder = cache.join("gemma/engine");
    let home = folder.join(hex(&hash.finalize()));
    if home.is_dir() {
        let _ = fs::File::open(&home).and_then(|home| home.set_modified(SystemTime::now()));
        return Ok(home.join(ENTRY));
    }
    fs::create_dir_all(&folder)?;
    let work = tempfile::tempdir_in(&folder)?;
    build(work.path(), &files)?;
    let moved = fs::rename(work.path().join("out"), &home);
    if !home.is_dir() {
        moved?;
    }
    let old = fs::read_dir(&folder)?.flatten();
    let old = old.filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())));
    let mut old: Vec<_> = old.collect();
    old.sort();
    for (used, path) in old.iter().rev().skip(KEPT) {
        if used.elapsed().is_ok_and(|age| age > UNUSED) {
            let _ = fs::remove_dir_all(path);
        }
    }
    Ok(home.join(ENTRY))
}

pub fn script(name: &str) -> Result<PathBuf, String> {
    Ok(Scripts::embedded().program()?.with_file_name(name))
}

impl Scripts {
    pub(crate) fn program(&self) -> Result<PathBuf, String> {
        static KNOWN: Mutex<Vec<(Texts, PathBuf)>> = Mutex::new(Vec::new());
        let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
        let at = known.iter().position(|(engine, _)| *engine == self.engine);
        if let Some((engine, path)) = at.map(|at| known.remove(at))
            && path.is_file()
        {
            known.push((engine, path.clone()));
            return Ok(path);
        }
        let path = prepared(&self.engine);
        let path = path.map_err(|error| format!("The engine cannot be prepared: {error}"))?;
        known.push((self.engine.clone(), path.clone()));
        if known.len() > KEPT {
            known.remove(0);
        }
        Ok(path)
    }
}
