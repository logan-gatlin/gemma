use super::wire::{GOOD, Good, Hash, hash};
use crate::editor::Parcel;
use gemma_shared::Stamp;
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

type Seen = HashMap<PathBuf, (Stamp, Hash)>;

fn hash_file(path: &Path, stamp: &Stamp) -> io::Result<Hash> {
    static SEEN: LazyLock<Mutex<Seen>> = LazyLock::new(Mutex::default);
    let seen = || SEEN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((before, hash)) = seen().get(path)
        && before == stamp
    {
        return Ok(hash.clone());
    }
    let (mut digest, mut file) = (Sha256::new(), fs::File::open(path)?);
    let before = Stamp::opened(&file)?;
    let mut bite = vec![0; BITE];
    loop {
        match file.read(&mut bite)? {
            0 => break,
            read => digest.update(&bite[..read]),
        }
    }
    if &before != stamp || Stamp::opened(&file)? != before || Stamp::read(path)? != before {
        return Err(io::Error::other(format!(
            "{} changed while it was being read.",
            path.display()
        )));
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
    pub fn of(mut parcel: Parcel) -> io::Result<Self> {
        let mut goods = Self::default();
        for (path, stamp) in std::mem::take(&mut parcel.goods.watched) {
            goods.watched.insert(path, Some(stamp));
        }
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
                    let stamp = Stamp::read(&path)?;
                    let bytes = stamp.bytes();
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
            .any(|(path, old)| Stamp::of(path) != *old)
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
    Stamp::read(path)
        .is_ok_and(|s| s.bytes() == good.bytes && hash_file(path, &s).is_ok_and(|h| h == good.hash))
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
        let mut assets = BTreeMap::from([
            (package.file.as_str(), None),
            ("assets", None),
            (READS, None),
        ]);
        for good in &package.list {
            let path = draft.path().join(&good.to);
            fs::create_dir_all(path.parent().unwrap())?;
            fs::copy(self.pin(&good.hash), &path)?;
            #[cfg(unix)]
            if good.runs {
                use std::os::unix::fs::PermissionsExt as _;
                fs::set_permissions(&path, fs::Permissions::from_mode(0o755))?;
            }
            assets.insert(&good.to, Some(Stamp::entry(&path)?));
        }
        fs::create_dir_all(draft.path().join(LIBRARY))?;
        if !draft.path().join(READS).exists() {
            fs::write(draft.path().join(READS), "{}")?;
        }
        let workspace = draft.path().join(&package.file);
        fs::create_dir_all(workspace.parent().unwrap())?;
        fs::write(workspace, &package.text)?;
        fs::write(draft.path().join("assets"), serde_json::to_vec(&assets)?)?;
        self.retire("failed")?;
        self.retire("previous")?;
        self.replace(draft.path(), "previous")?;
        Ok(self.live(package))
    }

    fn replace(&self, from: &Path, backup: &str) -> io::Result<()> {
        let live = self.root.join("live");
        let previous = self.root.join(backup);
        if live.try_exists()? {
            fs::rename(&live, &previous)?;
        }
        if let Err(error) = fs::rename(from, &live) {
            if previous.try_exists()? {
                fs::rename(previous, live)?;
            }
            return Err(error);
        }
        Ok(())
    }

    pub fn restore(&self) -> io::Result<()> {
        let previous = self.root.join("previous");
        if previous.try_exists()? {
            self.replace(&previous, "failed")?;
        }
        Ok(())
    }

    fn retire(&self, name: &str) -> io::Result<()> {
        let folder = self.root.join(name);
        if !folder.try_exists()? {
            return Ok(());
        }
        let assets = gemma_shared::record(&folder.join("assets"))?;
        fn clean(
            folder: &Path,
            at: &Path,
            assets: &BTreeMap<PathBuf, Option<Stamp>>,
        ) -> io::Result<()> {
            for entry in fs::read_dir(at)? {
                let entry = entry?;
                let path = entry.path();
                if entry.file_type()?.is_dir() {
                    clean(folder, &path, assets)?;
                } else if let Some(stamp) = assets.get(path.strip_prefix(folder).unwrap())
                    && stamp
                        .as_ref()
                        .is_none_or(|s| Stamp::entry(&path).as_ref().ok() == Some(s))
                {
                    fs::remove_file(path)?;
                }
            }
            if fs::read_dir(at)?.next().is_none() {
                fs::remove_dir(at)?;
            }
            Ok(())
        }
        clean(&folder, &folder, &assets)?;
        if folder.try_exists()? {
            let outputs = self.root.join("outputs");
            fs::create_dir_all(&outputs)?;
            let place = tempfile::Builder::new()
                .prefix("show-")
                .tempdir_in(outputs)?;
            fs::rename(folder, place.path().join("files"))?;
            let _ = place.keep();
        }
        Ok(())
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
        } else {
            self.retire("live")?;
        }
        self.retire("previous")?;
        self.retire("failed")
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
    fn a_switch_can_restore_the_show_with_its_recordings() {
        let folder = tempfile::tempdir_in("target").unwrap();
        let depot = Depot::open(folder.path().to_owned()).unwrap();
        let package = |name: &str| Package {
            file: format!("project/{name}/workspace.json"),
            text: "{}".into(),
            list: vec![],
        };
        let first = depot.activate(&package("first")).unwrap();
        let take = first.with_file_name("take.wav");
        fs::write(&take, "recording").unwrap();
        assert!(
            depot
                .replace(&folder.path().join("missing"), "previous")
                .is_err()
        );
        assert_eq!(fs::read_to_string(&take).unwrap(), "recording");
        let next = package("next");
        depot.activate(&next).unwrap();
        depot.restore().unwrap();
        assert_eq!(fs::read_to_string(&take).unwrap(), "recording");
        depot.activate(&next).unwrap();
        depot.retain(Some(&next)).unwrap();
        let output = fs::read_dir(folder.path().join("outputs"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        assert_eq!(
            fs::read_to_string(output.join("files/project/first/take.wav")).unwrap(),
            "recording"
        );
    }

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
