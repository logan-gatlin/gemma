use super::{Card, Variant};
use crate::editor::{disk::Stamp, project_preview::bounded, projects::home, workspace::Workspace};
use gemma::Graph;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeSet,
    fs,
    io::{self, Write as _},
    path::{Component, Path, PathBuf},
    sync::Arc,
};

const VERSION: u32 = 1;
pub const FILE: &str = "variant.json";
pub const PICTURE: &str = "picture.png";
const FILES: &str = "files";
const LONGEST: usize = 60;
const LARGEST: u64 = 16 << 20;
const DEEPEST: usize = 3;
const MOST: usize = 5000;
const FORBIDDEN: [char; 9] = ['/', '\\', ':', '*', '?', '"', '<', '>', '|'];
const GONE: &str = "This variant is gone. Someone has moved or deleted its folder.";

pub fn folder() -> Option<PathBuf> {
    #[cfg(test)]
    let folder = tests::FOLDER.get().cloned();
    #[cfg(not(test))]
    let folder = match std::env::var_os("GEMMA_VARIANTS").filter(|dir| !dir.is_empty()) {
        Some(dir) => std::path::absolute(dir).ok(),
        None => dirs::document_dir()
            .or_else(|| Some(dirs::home_dir()?.join("Documents")))
            .map(|dir| dir.join("Gemma").join("Library").join("Variants")),
    };
    folder.map(|dir| dir.canonicalize().unwrap_or(dir))
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Saved {
    version: u32,
    pub node: String,
    pub main: String,
    pub workspace: Workspace,
}

impl Saved {
    pub fn new(node: String, main: String, workspace: Workspace) -> Self {
        Self {
            version: VERSION,
            node,
            main,
            workspace,
        }
    }

    fn parse(text: &[u8]) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct Versioned {
            version: u32,
        }
        let broken = |e: serde_json::Error| {
            let line = e.line();
            format!("Its file {FILE} is damaged at line {line}.")
        };
        let Versioned { version } = serde_json::from_slice(text).map_err(broken)?;
        if version > VERSION {
            return Err("It comes from a newer version of Gemma.".into());
        }
        let saved: Self = serde_json::from_slice(text).map_err(broken)?;
        saved.workspace.check()?;
        let graph = &saved.workspace.graph;
        graph.routes().map_err(|e| e.to_string())?;
        if saved.kind().is_none() {
            return Err(format!("Its file {FILE} names no node."));
        }
        Ok(saved)
    }

    pub fn kind(&self) -> Option<&str> {
        let mut nodes = self.workspace.graph.nodes.iter();
        let main = nodes.find(|node| node.id == self.main);
        main.map(|node| node.kind.as_str())
    }

    pub fn read(folder: &Path) -> Result<Self, String> {
        let file = folder.join(FILE);
        match fs::metadata(&file) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Err(GONE.into()),
            Err(e) => return Err(e.to_string()),
            Ok(data) if data.len() > LARGEST => return Err("It is too large.".into()),
            Ok(_) => {}
        }
        let text = bounded(&file, LARGEST).ok_or("Gemma cannot read it.")?;
        Self::parse(&text)
    }
}

fn cards(graph: &Graph, main: &str, workspace: &Workspace) -> (Vec<Card>, usize) {
    let Ok(routes) = graph.routes() else {
        return (vec![], 0);
    };
    let mut anchor = main;
    let mut around = vec![None];
    while let Some(home) = routes.home(anchor) {
        anchor = home;
        around.push(Some(home));
    }
    let nodes = graph.nodes.iter().map(|node| &node.id);
    let all = nodes.chain(graph.groups.iter().map(|group| &group.id));
    let near = all.filter(|id| around.contains(&routes.home(id))).count();
    let mut layout = workspace.layout.clone();
    layout.complete(graph);
    let [places, _] = layout.places();
    let at = |id: &str| places.get(id).copied().unwrap_or_default();
    let nodes = graph.nodes.iter();
    let nodes = nodes.map(|node| (&node.id, Some(node.kind.clone())));
    let groups = graph.groups.iter().map(|group| (&group.id, None));
    let top = nodes
        .chain(groups)
        .filter(|(id, _)| routes.home(id).is_none());
    let mut cards: Vec<_> = top
        .map(|(id, kind)| Card {
            kind,
            offset: at(id) - at(anchor),
            main: id == anchor,
        })
        .collect();
    cards.sort_by_key(|card| !card.main);
    (cards, near - around.len())
}

impl Variant {
    fn read(folder: &Path, stamps: [Option<Stamp>; 2]) -> Self {
        let named = |path: Option<&Path>| {
            let name = path.and_then(Path::file_name).unwrap_or_default();
            name.to_string_lossy().into_owned()
        };
        let mut variant = Self {
            path: folder.to_owned(),
            name: named(Some(folder)),
            node: named(folder.parent()),
            kind: None,
            kinds: BTreeSet::new(),
            cards: vec![],
            guests: 0,
            project: None,
            damage: None,
            stamps,
        };
        match Saved::read(folder) {
            Ok(saved) => {
                variant.kind = saved.kind().map(str::to_owned);
                variant.node.clone_from(&saved.node);
                let graph = &saved.workspace.graph;
                let kinds = graph.nodes.iter().map(|node| node.kind.clone());
                variant.kinds = kinds.collect();
                (variant.cards, variant.guests) = cards(graph, &saved.main, &saved.workspace);
                variant.project = saved.workspace.project;
            }
            Err(damage) => variant.damage = Some(damage),
        }
        variant
    }

    pub fn picture(&self) -> Option<PathBuf> {
        self.stamps[1].as_ref().map(|_| self.path.join(PICTURE))
    }
}

pub fn list(folder: &Path, known: &[Arc<Variant>]) -> Vec<Arc<Variant>> {
    let mut found = vec![];
    let mut next = vec![(folder.to_owned(), 0)];
    while let Some((folder, depth)) = next.pop() {
        for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path = entry.path();
            let hidden = entry.file_name().to_string_lossy().starts_with('.');
            if hidden || !path.is_dir() || found.len() >= MOST {
                continue;
            }
            let stamps = [FILE, PICTURE].map(|name| Stamp::of(&path.join(name)));
            if stamps[0].is_some() {
                let mut known = known.iter();
                let same = known.find(|old| old.path == path && old.stamps == stamps);
                let variant = same.cloned();
                found.push(variant.unwrap_or_else(|| Arc::new(Variant::read(&path, stamps))));
            } else if depth + 1 < DEEPEST {
                next.push((path, depth + 1));
            }
        }
    }
    found.sort_by_cached_key(|variant| (order(&variant.node), order(&variant.name)));
    found
}

fn order(name: &str) -> Vec<(String, u64)> {
    let mut parts = vec![(String::new(), 0_u64)];
    let mut digits = false;
    for c in name.chars().flat_map(char::to_lowercase) {
        let (text, number) = parts.last_mut().expect("at least one part");
        if let Some(digit) = c.to_digit(10) {
            *number = number.saturating_mul(10).saturating_add(digit.into());
        } else if digits {
            parts.push((c.to_string(), 0));
        } else {
            text.push(c);
        }
        digits = c.is_ascii_digit();
    }
    parts
}

#[derive(Debug, PartialEq)]
pub enum Refusal {
    Taken(String),
    Other(String),
}

impl From<io::Error> for Refusal {
    fn from(error: io::Error) -> Self {
        Self::Other(error.to_string())
    }
}

pub fn title(text: &str) -> Result<String, String> {
    let name = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        return Err("A variant needs a name.".into());
    }
    if name.chars().count() > LONGEST {
        return Err(format!("Use at most {LONGEST} letters."));
    }
    if let Some(c) = name.chars().find(|c| FORBIDDEN.contains(c)) {
        return Err(format!("A name cannot have {c} in it."));
    }
    if name.starts_with('.') || name.ends_with('.') {
        return Err("A name cannot begin or end with a dot.".into());
    }
    Ok(name)
}

fn plain(name: &str) -> String {
    let name = name.replace(FORBIDDEN, " ");
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let name: String = name.trim_matches('.').chars().take(LONGEST).collect();
    if name.is_empty() { "Node".into() } else { name }
}

fn alike(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

fn named(folder: &Path, name: &str) -> Option<PathBuf> {
    let entries = fs::read_dir(folder).ok()?.flatten();
    let mut same: Vec<_> = entries
        .filter(|entry| alike(&entry.file_name().to_string_lossy(), name))
        .map(|entry| entry.path())
        .collect();
    same.sort_by_key(|path| path.file_name().is_none_or(|other| other != name));
    same.into_iter().next()
}

fn shelf(folder: &Path, node: &str, kind: &str) -> PathBuf {
    let all = list(folder, &[]);
    let own = all.iter().find(|other| {
        other.kind.as_deref() == Some(kind) && (kind.contains('#') || other.node == node)
    });
    if let Some(shelf) = own.and_then(|own| own.path.parent()) {
        return shelf.to_owned();
    }
    let name = plain(node);
    let place = named(folder, &name).unwrap_or_else(|| folder.join(&name));
    let other = |variant: &&Arc<Variant>| variant.path.starts_with(&place);
    if all
        .iter()
        .any(|variant| other(&variant) && variant.kind.is_some())
    {
        return folder.join(plain(&format!("{name} ({kind})")));
    }
    place
}

type Picture = Box<dyn FnOnce() -> Option<Vec<u8>> + Send>;

pub struct Draft {
    pub name: String,
    pub saved: Saved,
    pub root: PathBuf,
    pub picture: Picture,
}

fn stage(shelf: &Path) -> io::Result<tempfile::TempDir> {
    let mut options = tempfile::Builder::new();
    options.prefix(".gemma-");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        options.permissions(fs::Permissions::from_mode(0o777));
    }
    options.tempdir_in(shelf)
}

fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = fs::File::create_new(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

fn free(folder: &Path, wish: &Path, same: impl Fn(&Path) -> bool) -> PathBuf {
    let [stem, ending] =
        [wish.file_stem(), wish.extension()].map(|part| part.unwrap_or_default().to_string_lossy());
    let dot = if ending.is_empty() { "" } else { "." };
    let names = (1..).map(|n| match n {
        1 => format!("{stem}{dot}{ending}"),
        n => format!("{stem} {n}{dot}{ending}"),
    });
    let mut places = names.filter_map(|name| match named(folder, &name) {
        None => Some(folder.join(name)),
        Some(taken) => same(&taken).then_some(taken),
    });
    places.next().expect("endless names")
}

pub fn save(folder: &Path, draft: Draft, replace: bool) -> Result<PathBuf, Refusal> {
    let Draft {
        name,
        mut saved,
        root,
        picture,
    } = draft;
    let name = title(&name).map_err(Refusal::Other)?;
    let kind = saved.kind().unwrap_or_default().to_owned();
    fs::create_dir_all(folder)?;
    let shelf = shelf(folder, &saved.node, &kind);
    let old = named(&shelf, &name);
    if let Some(old) = &old {
        if !old.join(FILE).is_file() {
            let reason = format!("{} is something else.", old.display());
            return Err(Refusal::Other(reason));
        }
        if !replace {
            let name = old.file_name().unwrap_or_default();
            return Err(Refusal::Taken(name.to_string_lossy().into_owned()));
        }
    }
    fs::create_dir_all(&shelf)?;
    let stage = stage(&shelf)?;
    let files = stage.path().join(FILES);
    let mut carried: Vec<(PathBuf, String)> = vec![];
    saved.workspace.carry_files(&mut |path, wanted| {
        let from = root.join(path);
        if path.is_empty() {
            return Ok(String::new());
        }
        if !wanted || !from.is_file() {
            return Ok(from.to_string_lossy().into_owned());
        }
        let from = from.canonicalize()?;
        if let Some((_, known)) = carried.iter().find(|(other, _)| *other == from) {
            return Ok(known.clone());
        }
        fs::create_dir_all(&files)?;
        let to = free(&files, &from, |_| false);
        fs::copy(&from, &to)?;
        writable(&to)?;
        let to = home::within(stage.path(), &to);
        carried.push((from, to.clone()));
        Ok(to)
    })?;
    let mut text = serde_json::to_string_pretty(&saved).map_err(io::Error::from)?;
    text.push('\n');
    write(&stage.path().join(FILE), text.as_bytes())?;
    if let Some(png) = picture() {
        write(&stage.path().join(PICTURE), &png)?;
    }
    let place = shelf.join(&name);
    let Some(old) = old else {
        fs::rename(stage.path(), &place)?;
        return Ok(place);
    };
    let aside = tempfile::Builder::new()
        .prefix(".gemma-")
        .tempdir_in(&shelf)?;
    let kept = aside.path().join("old");
    fs::rename(&old, &kept)?;
    let settled = match fs::rename(stage.path(), &place) {
        Ok(()) => keep_others(&kept, &place),
        Err(error) => fs::rename(&kept, &old).and(Err(error)),
    };
    if settled.is_err() && kept.exists() {
        let _ = aside.keep();
    }
    settled?;
    Ok(place)
}

fn keep_others(from: &Path, to: &Path) -> io::Result<()> {
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        if ![FILE, PICTURE, FILES].iter().any(|own| name == *own) {
            fs::rename(entry.path(), to.join(name))?;
        }
    }
    Ok(())
}

#[cfg(unix)]
fn writable(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt as _;
    let mode = fs::metadata(path)?.permissions().mode();
    if mode & 0o200 == 0 {
        fs::set_permissions(path, fs::Permissions::from_mode(mode | 0o200))?;
    }
    Ok(())
}

#[cfg(not(unix))]
fn writable(_: &Path) -> io::Result<()> {
    Ok(())
}

pub fn rename(variant: &Path, name: &str) -> Result<PathBuf, Refusal> {
    let name = title(name).map_err(Refusal::Other)?;
    if !variant.join(FILE).is_file() {
        return Err(Refusal::Other(GONE.into()));
    }
    let place = variant.with_file_name(&name);
    if place == variant {
        return Ok(place);
    }
    let shelf = variant.parent().unwrap_or(variant);
    let entries = fs::read_dir(shelf)?.flatten().map(|entry| entry.path());
    let taken = entries.filter(|path| path != variant).find(|path| {
        let other = path.file_name().unwrap_or_default();
        alike(&other.to_string_lossy(), &name)
    });
    if let Some(taken) = taken {
        let name = taken.file_name().unwrap_or_default();
        return Err(Refusal::Taken(name.to_string_lossy().into_owned()));
    }
    fs::rename(variant, &place)?;
    Ok(place)
}

pub fn remove(variant: &Path) -> io::Result<()> {
    let gone = |result: io::Result<()>| match result {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    };
    gone(fs::remove_file(variant.join(FILE)))?;
    gone(fs::remove_file(variant.join(PICTURE)))?;
    gone(fs::remove_dir_all(variant.join(FILES)))?;
    for folder in variant.ancestors().take(2) {
        if fs::remove_dir(folder).is_err() {
            break;
        }
    }
    Ok(())
}

fn brought(variant: &Path, path: &str) -> Option<PathBuf> {
    let parts: Vec<_> = Path::new(path).components().collect();
    let plain = parts
        .iter()
        .all(|part| matches!(part, Component::Normal(_)));
    let known = plain && parts.len() > 1 && parts[0] == Component::Normal(FILES.as_ref());
    let real = known.then(|| variant.join(path).canonicalize().ok())??;
    let inside = real.starts_with(variant.canonicalize().ok()?);
    (inside && real.is_file()).then_some(real)
}

pub fn bring_files(variant: &Path, graph: &mut Graph, root: &Path) -> Result<(), String> {
    let mut known = std::collections::HashMap::new();
    for node in &mut graph.nodes {
        for value in node.config.values_mut() {
            let Value::String(path) = value else { continue };
            let Some(from) = brought(variant, path) else {
                continue;
            };
            if !known.contains_key(path) {
                let to = bring(&from, root).map_err(|error| {
                    let name = from.file_name().unwrap_or_default().to_string_lossy();
                    format!("Could not copy {name} into the project. {error}")
                })?;
                known.insert(path.clone(), to);
            }
            path.clone_from(&known[path]);
        }
    }
    Ok(())
}

fn bring(from: &Path, root: &Path) -> io::Result<String> {
    let assets = root.join("assets");
    fs::create_dir_all(&assets)?;
    let size = fs::metadata(from)?.len();
    let same = |other: &Path| {
        let like = fs::metadata(other).is_ok_and(|data| data.is_file() && data.len() == size);
        like && equal(from, other).unwrap_or(false)
    };
    let to = free(&assets, from, same);
    if fs::symlink_metadata(&to).is_err() {
        let mut draft = tempfile::Builder::new();
        draft.prefix(".gemma-");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            draft.permissions(fs::Permissions::from_mode(0o666));
        }
        let mut draft = draft.tempfile_in(&assets)?;
        io::copy(&mut fs::File::open(from)?, draft.as_file_mut())?;
        draft.as_file().sync_all()?;
        draft.persist_noclobber(&to).map_err(|e| e.error)?;
    }
    Ok(home::within(root, &to))
}

fn equal(a: &Path, b: &Path) -> io::Result<bool> {
    use io::BufRead as _;
    let open =
        |path| Ok::<_, io::Error>(io::BufReader::with_capacity(1 << 16, fs::File::open(path)?));
    let (mut a, mut b) = (open(a)?, open(b)?);
    loop {
        let (left, right) = (a.fill_buf()?, b.fill_buf()?);
        let count = left.len().min(right.len());
        if count == 0 {
            return Ok(left.len() == right.len());
        }
        if left[..count] != right[..count] {
            return Ok(false);
        }
        a.consume(count);
        b.consume(count);
    }
}

#[cfg(test)]
pub(in crate::editor) mod tests {
    use super::*;
    use crate::editor::{
        catalog::Catalog,
        document::Document,
        sources::Paths,
        variants::{Fit, Goal, Kinds},
        workspace::Layout,
    };
    use serde_json::json;
    use std::sync::OnceLock;

    pub static FOLDER: OnceLock<PathBuf> = OnceLock::new();

    struct Desk {
        _folder: tempfile::TempDir,
        shelf: PathBuf,
        root: PathBuf,
        doc: Document,
        catalog: Catalog,
    }

    impl Desk {
        fn new() -> Self {
            let (folder, paths) = Paths::fixture();
            let (doc, catalog) = Catalog::open(paths.read().unwrap()).unwrap();
            let mut desk = Self {
                shelf: paths.root.join("shelf"),
                root: paths.root,
                _folder: folder,
                doc,
                catalog,
            };
            for kind in ["image", "number", "mix"] {
                desk.catalog.ensure(&mut desk.doc, kind).unwrap();
            }
            desk
        }

        fn saved(&self, graph: Value, main: &str) -> Saved {
            let graph: Graph = serde_json::from_value(graph).unwrap();
            let mut layout = Layout::default();
            layout.complete(&graph);
            let entries = &self.catalog.entries;
            let workspace = Workspace::capture(&graph, entries, &Default::default(), layout);
            let mut nodes = graph.nodes.iter();
            let main = nodes.find(|node| node.id == main).unwrap();
            let title = entries[&main.kind].metadata.name.clone();
            Saved::new(title, main.id.clone(), workspace)
        }

        fn save(&self, name: &str, saved: Saved, replace: bool) -> Result<PathBuf, Refusal> {
            let draft = Draft {
                name: name.into(),
                saved,
                root: self.root.clone(),
                picture: Box::new(|| Some(b"png".to_vec())),
            };
            save(&self.shelf, draft, replace)
        }

        fn list(&self) -> Vec<Arc<Variant>> {
            list(&self.shelf, &[])
        }

        fn names(&self) -> Vec<String> {
            let all = self.list();
            all.iter().map(|variant| variant.name.clone()).collect()
        }

        fn trouble(&self, variant: &Variant) -> Option<String> {
            let project = &self.catalog.sources.project;
            Kinds::of(project, &self.catalog.entries).trouble(variant)
        }

        fn fit(&mut self, variant: &Arc<Variant>, goal: Goal) -> Result<(), String> {
            let variant = variant.clone();
            let fit = Fit { variant, goal };
            fit.make(&mut self.doc, &mut self.catalog).map(drop)
        }

        fn path(&self, id: &str) -> String {
            let path = &self.doc.live.interfaces()[id].config["path"];
            path.as_str().unwrap().to_owned()
        }
    }

    fn picture(path: &str) -> Value {
        json!({"nodes":[{"id":"a", "kind":"image", "config":{"path":path}}]})
    }

    fn put(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    #[test]
    fn a_variant_keeps_its_files_and_gives_them_to_the_project_that_uses_it() {
        let mut desk = Desk::new();
        put(&desk.root.join("art/sun.png"), "sun");
        let saved = desk.saved(picture("art/sun.png"), "a");
        let place = desk.save("Sun", saved, false).unwrap();
        assert_eq!(place, desk.shelf.join("Image/Sun"));
        assert_eq!(fs::read(place.join("files/sun.png")).unwrap(), b"sun");
        assert_eq!(fs::read(place.join(PICTURE)).unwrap(), b"png");
        let text = fs::read_to_string(place.join(FILE)).unwrap();
        assert!(text.contains("\"path\": \"files/sun.png\""), "{text}");
        fs::remove_dir_all(desk.root.join("art")).unwrap();

        put(&desk.root.join("assets/Sun.png"), "another sun");
        let all = desk.list();
        let add = |canvas| Goal::Add {
            canvas,
            kind: "image".into(),
            at: Default::default(),
        };
        desk.fit(&all[0], add(None)).unwrap();
        assert_eq!(desk.path("image-1"), "assets/sun 2.png");
        desk.fit(&all[0], Goal::Apply("image-1".into())).unwrap();
        assert_eq!(desk.path("image-1"), "assets/sun 2.png");
        assert_eq!(fs::read_dir(desk.root.join("assets")).unwrap().count(), 2);

        let known = desk.doc.graph.clone();
        remove(&all[0].path).unwrap();
        assert!(!desk.shelf.join("Image").exists());
        let error = desk.fit(&all[0], add(None)).unwrap_err();
        assert!(error.contains("Could not use the variant Sun"), "{error}");
        assert_eq!(desk.doc.graph, known);
    }

    #[test]
    fn files_that_nobody_can_copy_keep_their_whole_path() {
        let desk = Desk::new();
        put(&desk.root.join("secret.txt"), "secret");
        for path in ["gone.png", "secret.txt"] {
            let saved = desk.saved(picture(path), "a");
            let place = desk.save("Odd", saved, true).unwrap();
            let saved = Saved::read(&place).unwrap();
            let whole = desk.root.join(path);
            let config = &saved.workspace.graph.nodes[0].config;
            assert_eq!(config["path"], whole.to_str().unwrap());
            assert!(!place.join(FILES).exists());
        }
        let mut graph: Graph =
            serde_json::from_value(picture("files/../../../secret.txt")).unwrap();
        bring_files(&desk.shelf.join("Image/Odd"), &mut graph, &desk.root).unwrap();
        assert_eq!(graph.nodes[0].config["path"], "files/../../../secret.txt");
    }

    #[test]
    fn a_name_is_taken_in_any_spelling_until_someone_agrees_to_replace_it() {
        let desk = Desk::new();
        let saved = |value: u32| {
            let graph = json!({"nodes":[{"id":"a", "kind":"number", "config":{"value":value}}]});
            let mut saved = desk.saved(graph, "a");
            saved.node = "Image".into();
            saved
        };
        desk.save("Deep  glow ", saved(1), false).unwrap();
        let taken = desk.save("deep Glow", saved(2), false);
        assert_eq!(taken, Err(Refusal::Taken("Deep glow".into())));
        put(&desk.shelf.join("Image/Deep glow/notes.txt"), "mine");
        let place = desk.save("deep Glow", saved(2), true).unwrap();
        assert_eq!(desk.names(), ["deep Glow"]);
        assert_eq!(fs::read(place.join("notes.txt")).unwrap(), b"mine");
        let value = Saved::read(&place).unwrap().workspace.graph.nodes[0].config["value"].clone();
        assert_eq!(value, 2);

        let other = desk.save("Dim", saved(3), false).unwrap();
        let taken = Refusal::Taken("deep Glow".into());
        assert_eq!(rename(&other, "DEEP GLOW"), Err(taken));
        let other = rename(&other, "dim").unwrap();
        rename(&other, "Dim 10").unwrap();
        desk.save("dim 9", saved(4), false).unwrap();
        assert_eq!(desk.names(), ["deep Glow", "dim 9", "Dim 10"]);
        fs::create_dir(desk.shelf.join("Image/Mine")).unwrap();
        assert!(matches!(
            desk.save("mine", saved(5), true),
            Err(Refusal::Other(_))
        ));
        for name in ["", " . ", "a/b", "..", "what?", &"x".repeat(61)] {
            assert!(title(name).is_err(), "{name}");
        }
        let hidden = |entry: fs::DirEntry| entry.file_name().to_string_lossy().starts_with('.');
        let mut left = fs::read_dir(desk.shelf.join("Image")).unwrap().flatten();
        assert!(!left.any(hidden));
    }

    #[test]
    fn damaged_and_foreign_variants_stay_on_the_list_and_say_what_is_wrong() {
        let mut desk = Desk::new();
        let good = desk.saved(picture(""), "a");
        let place = desk.save("Good", good, false).unwrap();
        let text = fs::read_to_string(place.join(FILE)).unwrap();
        let write =
            |name: &str, text: &str| put(&desk.shelf.join("Image").join(name).join(FILE), text);
        write("Broken", &text[..text.len() / 2]);
        write("Later", "{\"version\": 2, \"shape\": []}");
        write("Lost", &text.replace("\"main\": \"a\"", "\"main\": \"b\""));
        write(
            "Package",
            &text.replace("\"image\"", "\"@else/where#image\""),
        );
        write("Palette", &text.replace("\"image\"", "\"palette\""));
        write("Stranger", &text.replace("\"Image\"", "\"Picture\""));
        put(&desk.shelf.join("notes.txt"), "mine");
        let all = desk.list();
        let reasons: Vec<_> = all.iter().map(|variant| desk.trouble(variant)).collect();
        let expect = [
            Some("is damaged"),
            None,
            Some("newer version of Gemma"),
            Some("names no node"),
            Some("the package @else/where"),
            Some("the node Image, which"),
            Some("the node Picture, which"),
        ];
        assert_eq!(all.len(), expect.len());
        for ((variant, reason), expect) in all.iter().zip(&reasons).zip(expect) {
            let fits = match (reason, expect) {
                (Some(reason), Some(expect)) => reason.contains(expect),
                (reason, expect) => reason.is_none() && expect.is_none(),
            };
            assert!(fits, "{}: {reason:?}", variant.name);
        }
        let before = desk.doc.graph.clone();
        for variant in all.iter().filter(|variant| variant.name != "Good") {
            let goal = Goal::Add {
                canvas: None,
                kind: "image".into(),
                at: Default::default(),
            };
            assert!(desk.fit(variant, goal).is_err(), "{}", variant.name);
        }
        assert_eq!(desk.doc.graph, before);
        let again = list(&desk.shelf, &all);
        assert!(all.iter().zip(&again).all(|(a, b)| Arc::ptr_eq(a, b)));
    }

    #[test]
    fn settings_and_cables_of_an_older_node_get_left_out_with_a_word_about_it() {
        let mut desk = Desk::new();
        let graph = json!({
            "nodes":[
                {"id":"n", "kind":"number", "config":{"value":3}},
                {"id":"m", "kind":"mix"}],
            "connections":[
                {"from":{"node":"n", "port":"value"}, "to":{"node":"m", "port":"in0"}}]});
        let place = desk.save("Old", desk.saved(graph, "m"), false).unwrap();
        let text = fs::read_to_string(place.join(FILE)).unwrap();
        let text = text.replace("\"value\": 3", "\"value\": 3, \"old\": 1");
        let text = text.replace("\"port\": \"in0\"", "\"port\": \"former\"");
        fs::write(place.join(FILE), text).unwrap();
        let variant = desk.list()[0].clone();
        let goal = Goal::Add {
            canvas: None,
            kind: "mix".into(),
            at: Default::default(),
        };
        let fit = Fit { variant, goal };
        fit.make(&mut desk.doc, &mut desk.catalog).unwrap();
        assert_eq!(desk.doc.graph.nodes.len(), 2);
        let note = desk.doc.note.take().unwrap();
        assert_eq!(note, "Left out 1 setting and 1 cable that no longer fit.");
    }

    #[test]
    fn a_variant_tells_how_many_cards_it_brings_to_a_node() {
        let desk = Desk::new();
        let numbers = ["a", "b", "c", "d"].map(|id| json!({"id":id, "kind":"number"}));
        let graph = json!({"nodes":numbers, "groups":[
            {"id":"inner", "name":"Inner", "members":["a", "b"]},
            {"id":"outer", "name":"Outer", "members":["inner", "c"]}]});
        for (main, guests, group) in [("a", 3, true), ("c", 2, true), ("d", 1, false)] {
            let saved = desk.saved(graph.clone(), main);
            desk.save("Some", saved, true).unwrap();
            let variant = &desk.list()[0];
            assert_eq!(variant.guests, guests, "{main}");
            assert_eq!(variant.cards.len(), 2);
            assert!(variant.cards[0].main && !variant.cards[1].main);
            assert_eq!(variant.cards[0].kind.is_none(), group);
        }
    }

    #[test]
    fn two_nodes_with_one_name_get_shelves_of_their_own() {
        let desk = Desk::new();
        let number = json!({"nodes":[{"id":"a", "kind":"number"}]});
        let one = desk
            .save("Sun", desk.saved(picture(""), "a"), false)
            .unwrap();
        let mut other = desk.saved(number, "a");
        other.node = "Image".into();
        let two = desk.save("Sun", other, false).unwrap();
        assert_eq!(one, desk.shelf.join("Image/Sun"));
        assert_eq!(two, desk.shelf.join("Image (number)/Sun"));
        assert_eq!(desk.list().len(), 2);
    }
}
