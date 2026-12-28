use super::*;
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader};

pub(super) fn source(path: &Path, root: &Path) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let mut pending = vec![(path.to_path_buf(), String::new())];
    let mut found = BTreeMap::new();
    while let Some((path, name)) = pending.pop() {
        if found.contains_key(&name) {
            continue;
        }
        let bytes = contents(&path)?;
        if gemma::project::module_file(&path) {
            for import in sources::relative_paths(&path, &String::from_utf8_lossy(&bytes)) {
                if let Some(file) = sources::candidates(&import).find(|file| file.is_file()) {
                    let key = file.strip_prefix(root).unwrap_or(&file);
                    let key = key.to_string_lossy().into_owned();
                    pending.push((file, key));
                }
            }
        }
        found.insert(name, bytes);
    }
    Ok(found)
}

pub(in crate::editor) fn digest(path: &Path) -> std::io::Result<Option<[u8; 32]>> {
    let mut file = match fs::File::open(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        result => BufReader::new(result?),
    };
    if !file.get_ref().metadata()?.is_file() {
        return Ok(None);
    }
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
    Ok(Some(hash.finalize().into()))
}

pub(super) fn resources(
    old: &mut Workspace,
    now: &Workspace,
    library: &catalog::Library,
    extras: &mut Extras,
    left: &Path,
    right: &Path,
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
    let mut seen = HashMap::new();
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
        let different =
            *seen
                .entry(path.clone())
                .or_insert_with(|| match (digest(&a), digest(&b)) {
                    (Ok(None), Ok(None)) => a.is_dir() != b.is_dir(),
                    (Ok(x), Ok(y)) => x != y,
                    _ => true,
                });
        if different {
            extras
                .files
                .entry(pick.node.clone())
                .or_default()
                .insert(path);
        }
        Ok(())
    });
}
