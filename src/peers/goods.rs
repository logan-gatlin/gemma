use super::wire::{GOOD, Good, Hash, hash};
use crate::editor::Parcel;
use gemma_start::{CACHE, Cargo, LIBRARY, PROJECT};
use quinn::{Connection, RecvStream};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use smol::io::{AsyncReadExt, AsyncWriteExt as _};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs,
    io::{self, Read as _},
    path::{Component, Path, PathBuf},
    sync::{LazyLock, Mutex, PoisonError},
    time::SystemTime,
};

pub const READS: &str = "reads";
const COMING: &str = "coming";
const BITE: usize = 1 << 18;

enum Source {
    File(PathBuf),
    Text(Vec<u8>),
}

#[derive(Default)]
pub struct Goods {
    pub file: String,
    pub text: String,
    pub list: Vec<Good>,
    sources: HashMap<Hash, Source>,
    watched: BTreeMap<PathBuf, Option<Stamp>>,
    pub missing: BTreeMap<String, String>,
}

#[derive(Clone, PartialEq)]
struct Stamp {
    time: Option<SystemTime>,
    size: u64,
    #[cfg(unix)]
    changed: (i64, i64),
}

fn stamp(path: &Path) -> io::Result<Stamp> {
    let data = path.metadata()?;
    #[cfg(unix)]
    use std::os::unix::fs::MetadataExt;
    Ok(Stamp {
        time: data.modified().ok(),
        size: data.len(),
        #[cfg(unix)]
        changed: (data.ctime(), data.ctime_nsec()),
    })
}

type Seen = HashMap<PathBuf, (Stamp, Hash)>;

fn hash_file(path: &Path, stamp: &Stamp) -> io::Result<Hash> {
    static SEEN: LazyLock<Mutex<Seen>> = LazyLock::new(Mutex::default);
    let seen = || SEEN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((before, hash)) = seen().get(path)
        && stamp.time.is_some()
        && before == stamp
    {
        return Ok(hash.clone());
    }
    let (mut digest, mut file) = (Sha256::new(), fs::File::open(path)?);
    let mut bite = vec![0; BITE];
    loop {
        match file.read(&mut bite)? {
            0 => break,
            read => digest.update(&bite[..read]),
        }
    }
    let hash = hex(&digest.finalize());
    let mut cache = seen();
    if cache.len() >= 2048 {
        cache.clear();
    }
    cache.insert(path.to_owned(), (stamp.clone(), hash.clone()));
    Ok(hash)
}

fn hex(bytes: &[u8]) -> Hash {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

impl Goods {
    pub fn of(parcel: Parcel) -> io::Result<Self> {
        let mut goods = Self::default();
        for absent in &parcel.goods.lacking {
            goods.watched.insert(absent.path.clone(), None);
            goods
                .missing
                .entry(absent.owner.clone())
                .or_insert_with(|| format!("There is no such file: {}", absent.file));
        }
        for piece in parcel.pieces() {
            let inside = |folder: &str| {
                let rest = piece.to.strip_prefix(folder);
                rest.is_some_and(|rest| rest.starts_with('/'))
            };
            if !inside(PROJECT) && !inside(LIBRARY) && !inside(CACHE) && piece.to != READS {
                continue;
            }
            let (hash, bytes) = match piece.cargo {
                Cargo::Link(_) => return Err(io::Error::other("A link cannot be sent.")),
                Cargo::Text(text) => {
                    let is_graph = piece.to.matches('/').count() == 2
                        && inside(PROJECT)
                        && piece.to.ends_with("/workspace.json");
                    if is_graph {
                        goods.file = piece.to;
                        goods.text = String::from_utf8(text).map_err(io::Error::other)?;
                        continue;
                    }
                    let hash = hash(&text);
                    let bytes = text.len() as u64;
                    goods.sources.insert(hash.clone(), Source::Text(text));
                    (hash, bytes)
                }
                Cargo::File(path) => {
                    let stamp = stamp(&path)?;
                    let bytes = stamp.size;
                    let hash = hash_file(&path, &stamp)?;
                    goods.watched.insert(path.clone(), Some(stamp));
                    goods.sources.insert(hash.clone(), Source::File(path));
                    (hash, bytes)
                }
            };
            goods.list.push(Good {
                to: piece.to,
                hash,
                runs: piece.runs,
                bytes,
            });
        }
        Ok(goods)
    }

    pub fn changed(&self) -> bool {
        self.watched
            .iter()
            .any(|(path, old)| stamp(path).ok() != *old)
    }

    pub async fn send(&self, line: &Connection, hash: &Hash) -> Option<()> {
        let source = self.sources.get(hash)?;
        let mut stream = line.open_uni().await.ok()?;
        let _ = stream.set_priority(-1);
        stream.write_all(&[GOOD]).await.ok()?;
        stream.write_all(hash.as_bytes()).await.ok()?;
        match source {
            Source::Text(text) => stream.write_all(text).await.ok()?,
            Source::File(path) => {
                let mut file = smol::fs::File::open(path).await.ok()?;
                let mut bite = vec![0; BITE];
                loop {
                    match AsyncReadExt::read(&mut file, &mut bite).await.ok()? {
                        0 => break,
                        read => stream.write_all(&bite[..read]).await.ok()?,
                    }
                }
            }
        }
        stream.finish().ok()
    }
}

pub fn depot() -> Option<PathBuf> {
    Some(dirs::data_local_dir()?.join("gemma").join("lent"))
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Package {
    pub file: String,
    pub text: String,
    pub list: Vec<Good>,
}

fn valid(path: &Path, good: &Good) -> bool {
    stamp(path)
        .is_ok_and(|s| s.size == good.bytes && hash_file(path, &s).is_ok_and(|h| h == good.hash))
}

pub struct Depot {
    root: PathBuf,
    list: Vec<Good>,
    missing: BTreeMap<Hash, Option<u64>>,
    graph: Option<(String, String)>,
}

pub(super) fn safe(to: &str) -> bool {
    let path = Path::new(to);
    let mut parts = path.components();
    let first = parts.next().and_then(|part| part.as_os_str().to_str());
    let inner = parts.clone().count() > 0;
    let known = match first {
        Some(PROJECT | LIBRARY | CACHE) => inner,
        Some(READS) => !inner,
        _ => false,
    };
    known
        && !to.split('/').any(|part| matches!(part, "" | "." | ".."))
        && !to.contains('\\')
        && path
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
}

impl Depot {
    pub fn open(root: PathBuf) -> io::Result<Self> {
        let _ = fs::remove_dir_all(root.join(COMING));
        fs::create_dir_all(root.join(COMING))?;
        fs::create_dir_all(root.join("files"))?;
        Ok(Self {
            root,
            list: vec![],
            missing: BTreeMap::new(),
            graph: None,
        })
    }

    pub fn expect(&mut self, list: Vec<Good>) -> Option<Vec<Hash>> {
        let mut paths = BTreeSet::new();
        let mut sizes = BTreeMap::new();
        if !list.iter().all(|good| {
            safe(&good.to)
                && paths.insert(&good.to)
                && good.hash.len() == 64
                && good.hash.bytes().all(|byte| byte.is_ascii_hexdigit())
                && sizes
                    .insert(&good.hash, good.bytes)
                    .is_none_or(|size| size == good.bytes)
                && !good.to.ends_with("/workspace.json")
        }) {
            return None;
        }
        let there = |good: &Good| {
            valid(&self.pin(&good.hash), good) || valid(&self.coming(&good.hash), good)
        };
        let wanted = list.iter().filter(|good| !there(good));
        let missing: BTreeMap<_, _> = wanted
            .map(|good| (good.hash.clone(), Some(good.bytes)))
            .collect();
        let wanted = missing.keys().cloned().collect();
        (self.missing, self.list) = (missing, list);
        Some(wanted)
    }

    pub fn coming(&self, hash: &str) -> PathBuf {
        self.root.join(COMING).join(hash)
    }

    pub fn requested(&mut self, hash: &str) -> Option<(PathBuf, u64)> {
        let bytes = self.missing.get_mut(hash)?.take()?;
        Some((self.coming(hash), bytes))
    }

    pub fn landed(&mut self, hash: &str) {
        self.missing.remove(hash);
    }

    pub fn show(
        &mut self,
        file: String,
        text: String,
        setup: Option<&str>,
    ) -> Option<Result<(), String>> {
        if !safe(&file)
            || !file.starts_with("project/")
            || !file.ends_with("/workspace.json")
            || file.matches('/').count() != 2
        {
            return None;
        }
        let graph = serde_json::from_str::<gemma::Graph>(&text).ok()?;
        let selected = graph.setups.first().map_or("Original", |s| s.name.as_str());
        if let Some(name) = setup
            && name != selected
        {
            return Some(Err(format!(
                "Waiting for setup “{name}”. The editor chose “{selected}”."
            )));
        }
        self.graph = Some((file, text));
        Some(Ok(()))
    }

    fn pin(&self, hash: &str) -> PathBuf {
        self.root.join("files").join(hash)
    }

    pub fn lay(&mut self) -> io::Result<Package> {
        let (file, text) = self
            .graph
            .take_if(|_| self.missing.is_empty())
            .ok_or(io::ErrorKind::InvalidData)?;
        for good in &self.list {
            let source = self.coming(&good.hash);
            if source.exists() {
                if !valid(&source, good) {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                fs::rename(source, self.pin(&good.hash))?;
            }
            if !valid(&self.pin(&good.hash), good) {
                return Err(io::Error::other(format!(
                    "{} is missing or damaged.",
                    good.to
                )));
            }
        }
        Ok(Package {
            file,
            text,
            list: std::mem::take(&mut self.list),
        })
    }

    pub fn live(&self, package: &Package) -> PathBuf {
        self.root.join("live").join(&package.file)
    }

    pub fn activate(&self, package: &Package) -> io::Result<PathBuf> {
        let draft = tempfile::tempdir_in(self.root.join(COMING))?;
        for good in &package.list {
            let path = draft.path().join(&good.to);
            fs::create_dir_all(path.parent().unwrap())?;
            fs::copy(self.pin(&good.hash), &path)?;
            #[cfg(unix)]
            if good.runs {
                use std::os::unix::fs::PermissionsExt as _;
                fs::set_permissions(&path, fs::Permissions::from_mode(0o755))?;
            }
        }
        fs::create_dir_all(draft.path().join(LIBRARY))?;
        if !draft.path().join(READS).exists() {
            fs::write(draft.path().join(READS), "{}")?;
        }
        let workspace = draft.path().join(&package.file);
        fs::create_dir_all(workspace.parent().unwrap())?;
        fs::write(workspace, &package.text)?;
        let live = self.root.join("live");
        if live.exists() {
            fs::remove_dir_all(&live)?;
        }
        fs::rename(draft.path(), live)?;
        Ok(self.live(package))
    }

    pub fn retain(&self, saved: Option<&Package>) -> io::Result<()> {
        for entry in fs::read_dir(self.root.join(COMING))? {
            fs::remove_file(entry?.path())?;
        }
        let keep = saved
            .into_iter()
            .flat_map(|p| &p.list)
            .map(|g| &g.hash)
            .collect::<BTreeSet<_>>();
        for entry in fs::read_dir(self.root.join("files"))? {
            let path = entry?.path();
            if !keep.contains(&path.file_name().unwrap().to_string_lossy().into_owned()) {
                fs::remove_file(path)?;
            }
        }
        if let Some(package) = saved {
            let file = self.live(package);
            if fs::read_to_string(&file).ok().as_ref() != Some(&package.text) {
                fs::write(file, &package.text)?;
            }
        } else if self.root.join("live").exists() {
            fs::remove_dir_all(self.root.join("live"))?;
        }
        Ok(())
    }
}

pub async fn receive(
    stream: &mut RecvStream,
    coming: impl Fn(&str) -> Option<(PathBuf, u64)>,
) -> Option<Hash> {
    let mut name = [0; 64];
    stream.read_exact(&mut name).await.ok()?;
    let name = String::from_utf8(name.to_vec()).ok()?;
    if !name.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let ((to, mut left), mut digest) = (coming(&name)?, Sha256::new());
    let part = to.with_extension("part");
    let mut file = smol::fs::File::create(&part).await.ok()?;
    while let Some(chunk) = stream.read_chunk(BITE, true).await.ok()? {
        left = left.checked_sub(chunk.bytes.len() as u64)?;
        digest.update(&chunk.bytes);
        file.write_all(&chunk.bytes).await.ok()?;
    }
    file.flush().await.ok()?;
    drop(file);
    if left != 0 || hex(&digest.finalize()) != name {
        return None;
    }
    smol::fs::rename(part, to).await.ok()?;
    Some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_lands_outside_the_folder_for_lent_projects() {
        for (to, fits) in [
            ("project/Show/workspace.json", true),
            ("library/nodes/lamp.js", true),
            ("reads", true),
            ("reads/more", false),
            ("project", false),
            ("project/../../.bashrc", false),
            ("/etc/passwd", false),
            ("project\\..\\x", false),
            ("libraries/core/index.ts", false),
        ] {
            assert_eq!(safe(to), fits, "{to}");
        }
    }
}
