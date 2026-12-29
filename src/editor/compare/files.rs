use super::*;
use sha2::{Digest, Sha256};
use std::io::{self, BufRead, BufReader};

type Hash = [u8; 32];

#[derive(Default)]
pub(super) struct Files {
    hashes: HashMap<PathBuf, Hash>,
}

pub(in crate::editor) fn digest(path: &Path) -> io::Result<Hash> {
    if !path.metadata()?.is_file() {
        return Err(io::Error::other("Expected a file."));
    }
    let mut file = BufReader::new(fs::File::open(path)?);
    let mut hash = Sha256::new();
    loop {
        let bytes = file.fill_buf()?;
        if bytes.is_empty() {
            break;
        }
        hash.update(bytes);
        let used = bytes.len();
        file.consume(used);
    }
    Ok(hash.finalize().into())
}

impl Files {
    pub(super) fn sources<'a>(
        &mut self,
        project: &'a Project,
    ) -> Result<BTreeMap<&'a str, BTreeSet<PathBuf>>, String> {
        let nodes = local_files(project);
        let root = &project.root;
        let mut pending: BTreeSet<_> = nodes.values().map(|path| path.to_path_buf()).collect();
        let mut imports = HashMap::<PathBuf, Vec<PathBuf>>::new();
        while !pending.is_empty() {
            let mut sources = Vec::new();
            for path in std::mem::take(&mut pending) {
                let text =
                    fs::read_to_string(&path).map_err(|e| format!("{} · {e}", path.display()))?;
                self.hashes
                    .insert(path.clone(), Sha256::digest(text.as_bytes()).into());
                imports.insert(path.clone(), vec![]);
                sources.push((path, text));
            }
            let entries: Vec<_> = sources
                .iter()
                .map(|(p, s)| (p.as_path(), s.as_str(), root.as_path()))
                .collect();
            for import in packages::imports(root, &entries, false, project.libraries.as_deref())? {
                let Some(path) = import.path else { continue };
                let inside = path.strip_prefix(root).ok();
                if inside.is_none() && !import.specifier.starts_with('.')
                    || inside.is_some_and(|p| p.iter().any(|name| name == "node_modules"))
                {
                    continue;
                }
                if gemma::project::module_file(&path) && !imports.contains_key(&path) {
                    pending.insert(path.clone());
                }
                imports.entry(import.entry).or_default().push(path);
            }
        }
        let mut found = BTreeMap::new();
        for (kind, path) in nodes {
            let mut files = BTreeSet::new();
            let mut pending = vec![path];
            while let Some(path) = pending.pop() {
                if files.insert(path.to_owned())
                    && let Some(more) = imports.get(path)
                {
                    pending.extend(more.iter().map(PathBuf::as_path));
                }
            }
            found.insert(kind, files);
        }
        Ok(found)
    }

    pub(super) fn fingerprints<'a>(
        &mut self,
        root: &Path,
        paths: impl Iterator<Item = &'a PathBuf>,
    ) -> Result<BTreeMap<PathBuf, Hash>, String> {
        paths
            .map(|path| {
                let name = path.strip_prefix(root).unwrap_or(path).to_owned();
                let hash = self
                    .hash(path)
                    .map_err(|e| format!("{} · {e}", path.display()))?;
                Ok((name, hash))
            })
            .collect()
    }

    fn hash(&mut self, path: &Path) -> io::Result<Hash> {
        if let Some(hash) = self.hashes.get(path) {
            return Ok(*hash);
        }
        let hash = if path.metadata()?.is_dir() {
            let mut entries = fs::read_dir(path)?.collect::<io::Result<Vec<_>>>()?;
            entries.sort_by_key(|entry| entry.file_name());
            let mut hash = Sha256::new();
            for entry in entries {
                let name = entry.file_name();
                let kind = entry.file_type()?;
                if (!kind.is_file() && !kind.is_dir()) || projects::apart(&name.to_string_lossy()) {
                    continue;
                }
                let bytes = name.as_encoded_bytes();
                hash.update([u8::from(kind.is_dir())]);
                hash.update((bytes.len() as u64).to_le_bytes());
                hash.update(bytes);
                hash.update(self.hash(&entry.path())?);
            }
            hash.finalize().into()
        } else {
            digest(path)?
        };
        self.hashes.insert(path.to_owned(), hash);
        Ok(hash)
    }

    fn resource(&mut self, path: &Path) -> io::Result<Option<(bool, Hash)>> {
        let info = match path.metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            info => info?,
        };
        Ok(Some((info.is_dir(), self.hash(path)?)))
    }

    pub(super) fn resources(
        &mut self,
        old: &mut Workspace,
        now: &Workspace,
        library: &catalog::Library,
        extras: &mut Extras,
        [left, right]: [&Path; 2],
        cards: Option<&project_preview::Cards>,
    ) {
        let stems: HashMap<_, _> = library.values().map(|kind| (&*kind.stem, kind)).collect();
        for n in &old.graph.nodes {
            let known = cards.and_then(|c| c.interfaces.get(&n.id)).map(Arc::as_ref);
            let fields = known
                .and_then(gemma::Resources::of)
                .or_else(|| now.resources.get(&n.id).cloned())
                .or_else(|| gemma::Resources::of(&stems.get(&*n.kind)?.interface));
            if let Some(fields) = fields {
                old.resources.insert(n.id.clone(), fields);
            }
        }
        let _ = old.each_file::<()>(|config, pick| {
            if pick.slot.role == gemma::FileRole::Target {
                return Ok(());
            }
            let Some((_, path)) = pick.setting(config) else {
                return Ok(());
            };
            let a = left.join(&path);
            let b = right.join(&path);
            if a == b {
                return Ok(());
            }
            if !matches!((self.resource(&a), self.resource(&b)), (Ok(x), Ok(y)) if x == y) {
                extras
                    .files
                    .entry(pick.node.clone())
                    .or_default()
                    .insert(path);
            }
            Ok(())
        });
    }
}
