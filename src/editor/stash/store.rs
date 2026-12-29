use super::{Card, Own, Saved, Trashed, discard};
use crate::{
    editor::{
        catalog::Catalog,
        disk::{Stamp, blank, same_file, stage},
        document::Document,
        project_preview::bounded,
        projects::home,
        workspace::{Workspace, readable},
    },
    naming::{FORBIDDEN, flaw},
};
use gemma::{Form, Graph, Node, Project, Sheet};
use gemma_shared::{Real as _, numbered, publish_beside, publish_folder, system};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs,
    io::{self, Write as _},
    path::{Component, Path, PathBuf},
    sync::Arc,
};

pub const NODES: &str = "Nodes";
const GROUPS: &str = "Groups";
const VARIANTS: &str = "Variants";
const SHIPPED: [(&str, bool); 2] = [("variants", false), ("groups", true)];
pub const FILE: &str = "setup.json";
const PICTURE: &str = "picture.png";
const FILES: &str = "files";
const LONGEST: usize = 60;
const LARGEST: u64 = 16 << 20;
const DEEPEST: usize = 3;
const MOST: usize = 5000;
const GONE: &str = "It is gone. Someone has moved or deleted it.";

#[cfg(test)]
pub fn folder(project: &Path) -> Option<PathBuf> {
    Some(project.join("shelf"))
}

#[cfg(not(test))]
pub fn folder(_: &Path) -> Option<PathBuf> {
    let folder = match std::env::var_os("GEMMA_LIBRARY").filter(|dir| !dir.is_empty()) {
        Some(dir) => std::path::absolute(dir).ok(),
        None => dirs::document_dir()
            .or_else(|| Some(dirs::home_dir()?.join("Documents")))
            .map(|dir| dir.join("Gemma").join("Library")),
    };
    folder.map(|dir| dir.real().unwrap_or(dir))
}

pub struct Setup {
    pub source: Option<String>,
    pub main: String,
    pub description: String,
    pub tags: Vec<String>,
    pub workspace: Workspace,
}

impl Setup {
    fn parse(text: &[u8]) -> Result<Self, String> {
        let (workspace, own) = Workspace::of(text, Form::Setup)
            .map_err(|error| format!("Its file {FILE} is damaged. {error}"))?;
        Ok(Self {
            source: own.source,
            main: own
                .main
                .ok_or_else(|| format!("Its file {FILE} names no main node."))?,
            description: own.description.unwrap_or_default(),
            tags: own.tags,
            workspace,
        })
    }

    pub fn text(&self) -> String {
        let description = Some(&self.description).filter(|text| !text.is_empty());
        let sheet = Sheet {
            source: self.source.clone(),
            main: Some(self.main.clone()),
            description: description.cloned(),
            tags: self.tags.clone(),
            ..self.workspace.sheet()
        };
        sheet.text()
    }

    pub fn node(&self) -> Option<&Node> {
        let mut nodes = self.workspace.graph.nodes.iter();
        nodes.find(|node| node.id == self.main)
    }

    pub fn kind(&self) -> Option<&str> {
        Some(&self.node()?.kind)
    }

    pub fn read(folder: &Path) -> Result<Self, String> {
        Self::from_bytes(&Self::bytes(folder)?, maker(folder).as_deref())
    }

    fn bytes(folder: &Path) -> Result<Vec<u8>, String> {
        fs::read(folder.join(FILE)).map_err(|e| match e.kind() {
            io::ErrorKind::NotFound => GONE.to_owned(),
            _ => e.to_string(),
        })
    }

    pub(super) fn from_bytes(text: &[u8], package: Option<&str>) -> Result<Self, String> {
        let mut setup = Self::parse(text)?;
        if let Some(package) = package {
            setup.workspace.graph.belong(package);
        }
        Ok(setup)
    }
}

fn maker(folder: &Path) -> Option<String> {
    let mut around = folder.ancestors().skip(1).take(DEEPEST);
    let shelf = around.find(|at| SHIPPED.iter().any(|(name, _)| at.ends_with(name)))?;
    let manifest = fs::read(shelf.with_file_name("package.json")).ok()?;
    let manifest: Value = serde_json::from_slice(&manifest).ok()?;
    Some(manifest["name"].as_str()?.to_owned())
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
    let places = layout.places();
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

impl Saved {
    fn unchanged(&self) -> bool {
        self.bundle
            .iter()
            .all(|(path, stamp)| &Stamp::of(path) == stamp)
    }

    fn identify(&mut self, setup: &mut Setup) -> Result<(), String> {
        let Some(source) = setup.source.take().filter(|s| !s.trim().is_empty()) else {
            return Ok(());
        };
        fn paths(value: &Value, found: &mut BTreeSet<String>) {
            match value {
                Value::String(s) if s.starts_with("files/") => {
                    found.insert(gemma::address::unescape(s).into_owned());
                }
                Value::Array(items) => items.iter().for_each(|v| paths(v, found)),
                Value::Object(items) => items.values().for_each(|v| paths(v, found)),
                _ => {}
            }
        }
        let mut found = BTreeSet::new();
        setup.workspace.graph.update_project(|node| {
            for value in node.config.values() {
                paths(value, &mut found);
            }
        });
        let mut contents = BTreeMap::new();
        for name in found {
            if !Path::new(&name)
                .components()
                .all(|c| matches!(c, Component::Normal(_)))
            {
                return Err(format!("Cannot read {name}."));
            }
            let path = self.path.join(&name);
            self.bundle.insert(path.clone(), Stamp::of(&path));
            let bytes = brought(&self.path, &name)
                .and_then(|p| crate::editor::compare::file_digest(&p).ok().flatten())
                .ok_or_else(|| format!("Cannot read {name}."))?;
            contents.insert(name, bytes);
        }
        let package = self.package.as_deref().unwrap_or_default();
        let body = (&setup.main, setup.workspace.text(), contents);
        self.origin = Some(gemma::GroupOrigin {
            source: format!("{package}#{source}"),
            saved: super::digest(&serde_json::to_vec(&body).unwrap()),
            placed: String::new(),
        });
        Ok(())
    }

    pub(in crate::editor) fn check(&self) -> Result<(), String> {
        let Some(expected) = &self.stamps[0] else {
            return Ok(());
        };
        match Stamp::of(&self.path.join(FILE)) {
            Some(now) if *expected == now && self.unchanged() => Ok(()),
            Some(_) => Err("It changed. Open the library again.".into()),
            None => Err(GONE.into()),
        }
    }

    fn read(folder: &Path, group: bool, stamps: [Option<Stamp>; 2]) -> Self {
        let named = |path: Option<&Path>| {
            let name = path.and_then(Path::file_name).unwrap_or_default();
            name.to_string_lossy().into_owned()
        };
        let mut saved = Self {
            example: None,
            path: folder.to_owned(),
            name: named(Some(folder)),
            node: (!group).then(|| named(folder.parent())),
            kind: None,
            kinds: BTreeSet::new(),
            cards: vec![],
            guests: 0,
            about: String::new(),
            tags: vec![],
            shipped: false,
            package: maker(folder),
            channel: None,
            config: None,
            setup: vec![],
            origin: None,
            damage: None,
            stamps,
            bundle: BTreeMap::new(),
        };
        let setup = Setup::bytes(folder).and_then(|bytes| {
            let setup = Setup::from_bytes(&bytes, saved.package.as_deref())?;
            saved.setup = bytes;
            Ok(setup)
        });
        let setup = setup.and_then(|setup| match setup.kind().is_none() == group {
            true => Ok(setup),
            false => Err("It lies in the wrong folder of the library.".into()),
        });
        match setup {
            Ok(mut setup) => {
                if group {
                    saved.damage = saved.identify(&mut setup).err();
                }
                let graph = &setup.workspace.graph;
                saved.kind = setup.kind().map(str::to_owned);
                let kinds = graph
                    .project()
                    .filter_map(|entry| entry.kind.map(str::to_owned));
                saved.kinds = kinds.collect();
                (saved.cards, saved.guests) = cards(graph, &setup.main, &setup.workspace);
                saved.about = setup.description;
                saved.tags = setup.tags;
            }
            Err(damage) => saved.damage = Some(damage),
        }
        saved
    }
}

pub fn picture(folder: &Path) -> Option<Vec<u8>> {
    bounded(&folder.join(PICTURE), LARGEST)
}

pub fn list(folder: &Path, packages: &[PathBuf], known: &[Arc<Saved>]) -> Vec<Arc<Saved>> {
    let known: HashMap<_, _> = known.iter().map(|old| (&*old.path, old)).collect();
    let mut found = vec![];
    let mut next = vec![
        (folder.join(GROUPS), true, 1, false),
        (folder.join(VARIANTS), false, 1, false),
    ];
    next.extend(
        (packages.iter())
            .flat_map(|dir| SHIPPED.map(|(name, group)| (dir.join(name), group, 1, true))),
    );
    while let Some((folder, group, depth, shipped)) = next.pop() {
        for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path = entry.path();
            let hidden = entry.file_name().to_string_lossy().starts_with('.');
            if hidden || !path.is_dir() || found.len() >= MOST {
                continue;
            }
            let stamps = [FILE, PICTURE].map(|name| Stamp::of(&path.join(name)));
            if stamps[0].is_some() {
                let same = known
                    .get(&*path)
                    .filter(|old| old.stamps == stamps && old.unchanged());
                let saved = same.map(|same| (*same).clone());
                found.push(saved.unwrap_or_else(|| {
                    let mut saved = Saved::read(&path, group, stamps);
                    if shipped && saved.package.is_none() {
                        saved.origin = None;
                    }
                    Arc::new(Saved { shipped, ..saved })
                }));
            } else if depth < DEEPEST {
                next.push((path, group, depth + 1, shipped));
            }
        }
    }
    let node = |saved: &Saved| saved.node.as_deref().map(order);
    found.sort_by_cached_key(|saved| (node(saved), order(&saved.name)));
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

#[derive(Clone, Debug, PartialEq)]
pub enum Refusal {
    Taken(String),
    Other(String),
}

impl Refusal {
    pub fn text(self) -> String {
        match self {
            Self::Taken(name) => format!("There is already one with the name {name}."),
            Self::Other(reason) => reason,
        }
    }
}

impl From<io::Error> for Refusal {
    fn from(error: io::Error) -> Self {
        Self::Other(error.to_string())
    }
}

pub fn title(text: &str) -> Result<String, String> {
    let name = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        return Err("It needs a name.".into());
    }
    if name.chars().count() > LONGEST {
        return Err(format!("Use at most {LONGEST} letters."));
    }
    if name.starts_with('.') {
        return Err("A name cannot begin with a dot.".into());
    }
    flaw(&name).map_or(Ok(name), Err)
}

fn plain(name: &str) -> String {
    let name = name.replace(FORBIDDEN, " ");
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let name: String = name.trim_matches('.').chars().take(LONGEST).collect();
    if name.is_empty() || flaw(&name).is_some() {
        format!("Node {name}").trim_end().into()
    } else {
        name
    }
}

pub fn alike(a: &str, b: &str) -> bool {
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
    let all = list(folder, &[], &[]);
    let folder = folder.join(VARIANTS);
    let own = all.iter().find(|other| other.kind.as_deref() == Some(kind));
    if let Some(shelf) = own.and_then(|own| own.path.parent()) {
        return shelf.to_owned();
    }
    let name = plain(node);
    let place = named(&folder, &name).unwrap_or_else(|| folder.join(&name));
    let other = |saved: &&Arc<Saved>| saved.path.starts_with(&place);
    if all
        .iter()
        .any(|saved| other(&saved) && saved.kind.is_some())
    {
        return folder.join(plain(&format!("{name} ({kind})")));
    }
    place
}

type Picture = Box<dyn FnOnce() -> Option<Vec<u8>> + Send>;

pub struct Draft {
    pub name: String,
    pub node: Option<String>,
    pub setup: Setup,
    pub nodes: Vec<Own>,
    pub project: Arc<Project>,
    pub picture: Picture,
}

fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = fs::File::create_new(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

pub(super) fn free(folder: &Path, wish: &Path, same: impl Fn(&Path) -> bool) -> (PathBuf, bool) {
    numbered(wish, true)
        .find_map(|name| match named(folder, &name.to_string_lossy()) {
            None => Some((folder.join(name), true)),
            Some(taken) => same(&taken).then_some((taken, false)),
        })
        .expect("endless names")
}

pub fn save(
    folder: &Path,
    draft: Draft,
    replace: bool,
) -> Result<(PathBuf, Option<Trashed>), Refusal> {
    let Draft {
        name,
        node,
        mut setup,
        nodes,
        project,
        picture,
    } = draft;
    let name = title(&name).map_err(Refusal::Other)?;
    let shelf = match &node {
        Some(node) => shelf(folder, node, setup.kind().unwrap_or_default()),
        None => folder.join(GROUPS),
    };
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
    if node.is_none() {
        setup.source = Some(
            old.as_deref()
                .and_then(|p| Setup::read(p).ok()?.source)
                .unwrap_or_else(crate::peers::group_identity),
        );
        if let Some(main) = setup
            .workspace
            .graph
            .groups
            .iter_mut()
            .find(|g| g.id == setup.main)
        {
            main.origin = None;
        }
    }
    for node in nodes {
        node.check(&project).map_err(Refusal::Other)?;
        node.keep(folder)?;
    }
    fs::create_dir_all(&shelf)?;
    let stage = stage(&shelf)?;
    let files = stage.path().join(FILES);
    let mut carried: Vec<(PathBuf, String)> = vec![];
    setup.workspace.carry_files(&mut |path, wanted| {
        let from = project.root.join(path);
        if path.is_empty() {
            return Ok(String::new());
        }
        if !wanted || !from.is_file() {
            return from
                .to_str()
                .map(str::to_owned)
                .ok_or_else(|| io::Error::other(home::UNREADABLE));
        }
        let from = from.real()?;
        if let Some((_, known)) = carried.iter().find(|(other, _)| *other == from) {
            return Ok(known.clone());
        }
        fs::create_dir_all(&files)?;
        let (to, _) = free(&files, &from, |_| false);
        fs::copy(&from, &to)?;
        gemma_shared::system::let_write(&to)?;
        let to = home::within(stage.path(), &to)?;
        carried.push((from, to.clone()));
        Ok(to)
    })?;
    let text = setup.text();
    write(&stage.path().join(FILE), text.as_bytes())?;
    readable(Setup::read(stage.path()).map(drop))?;
    if let Some(png) = picture() {
        write(&stage.path().join(PICTURE), &png)?;
    }
    let trashed = old.map(|old| discard(&old)).transpose()?.flatten();
    let place = shelf.join(&name);
    publish_folder(stage, &place)?;
    let trashed = trashed.map(|trashed| trashed.for_heir(place.clone()));
    Ok((place, trashed))
}

pub fn rename(saved: &Path, name: &str) -> Result<PathBuf, Refusal> {
    let name = title(name).map_err(Refusal::Other)?;
    if !saved.join(FILE).is_file() {
        return Err(Refusal::Other(GONE.into()));
    }
    let place = saved.with_file_name(&name);
    relocate(saved, &place)?;
    Ok(place)
}

pub fn relocate(from: &Path, to: &Path) -> Result<(), Refusal> {
    let name = |path: &Path| {
        let name = path.file_name().unwrap_or_default();
        name.to_string_lossy().into_owned()
    };
    if to == from {
        return Ok(());
    }
    let entries = fs::read_dir(to.parent().unwrap_or(to))?.flatten();
    let mut others = entries
        .map(|entry| entry.path())
        .filter(|path| path != from);
    if let Some(taken) = others.find(|path| alike(&name(path), &name(to))) {
        return Err(Refusal::Taken(name(&taken)));
    }
    match system::put(from, to) {
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            if !same_file(from, to) {
                return Err(Refusal::Taken(name(to)));
            }
            Ok(system::rename(from, to)?)
        }
        done => Ok(done?),
    }
}

pub fn remove(saved: &Path) -> io::Result<Option<Trashed>> {
    let trashed = discard(saved)?;
    if let Some(shelf) = saved.parent() {
        let _ = fs::remove_dir(shelf);
    }
    Ok(trashed)
}

fn brought(saved: &Path, path: &str) -> Option<PathBuf> {
    let parts: Vec<_> = Path::new(path).components().collect();
    let plain = parts
        .iter()
        .all(|part| matches!(part, Component::Normal(_)));
    let known = plain && parts.len() > 1 && parts[0] == Component::Normal(FILES.as_ref());
    let real = known.then(|| saved.join(path).real().ok())??;
    let inside = real.starts_with(saved.real().ok()?);
    (inside && real.is_file()).then_some(real)
}

pub fn bring_files(
    saved: &Path,
    clip: &mut Workspace,
    doc: &mut Document,
    catalog: &Catalog,
    copies: &mut Vec<PathBuf>,
) -> Result<(), String> {
    if !saved.join(FILES).is_dir() {
        return Ok(());
    }
    let (interfaces, _) = doc.live.rehearse(&clip.graph, false).unwrap_or_default();
    clip.find_files(&catalog.entries, &interfaces);
    import_files(saved, clip, catalog, copies, |_| true)
}

pub(in crate::editor) fn import_files(
    saved: &Path,
    clip: &mut Workspace,
    catalog: &Catalog,
    copies: &mut Vec<PathBuf>,
    selected: impl Fn(&str) -> bool,
) -> Result<(), String> {
    let mut known = HashMap::<String, String>::new();
    clip.each_file(|config, pick| {
        if !selected(&pick.node) || pick.slot.role == gemma::FileRole::Target {
            return Ok(());
        }
        let Some((text, path)) = pick.setting(config) else {
            return Ok(());
        };
        if !path.starts_with(FILES) || !path.components().all(|c| matches!(c, Component::Normal(_)))
        {
            return Ok(());
        }
        let path = path.to_str().ok_or(home::UNREADABLE)?;
        if let Some(to) = known.get(path) {
            *text = pick.address(to);
            return Ok(());
        }
        let from = brought(saved, path).ok_or_else(|| format!("Cannot read {path}."))?;
        let root = &catalog.sources.project.root;
        let (to, new) = bring(&from, root).map_err(|error| {
            let name = from.file_name().unwrap_or_default().to_string_lossy();
            format!("Could not copy {name} into the project. {error}")
        })?;
        if new {
            copies.push(root.join(&to));
        }
        *text = pick.address(&to);
        known.insert(path.to_owned(), to);
        Ok(())
    })
}

pub fn bring(from: &Path, root: &Path) -> io::Result<(String, bool)> {
    let assets = root.join("assets");
    fs::create_dir_all(&assets)?;
    let size = fs::metadata(from)?.len();
    let same = |other: &Path| {
        let like = fs::metadata(other).is_ok_and(|data| data.is_file() && data.len() == size);
        like && equal(from, other).unwrap_or(false)
    };
    let (mut to, new) = free(&assets, from, same);
    if new {
        let mut draft = blank(&assets)?;
        io::copy(&mut fs::File::open(from)?, draft.as_file_mut())?;
        to = publish_beside(draft.into_temp_path(), &to)?;
    }
    Ok((home::within(root, &to)?, new))
}

pub fn equal(a: &Path, b: &Path) -> io::Result<bool> {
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
        packages,
        sources::Paths,
        stash::{Cue, Fit, Goal, Kinds, nodes},
        workspace::Layout,
    };
    use serde_json::json;

    struct Desk {
        _folder: tempfile::TempDir,
        shelf: PathBuf,
        root: PathBuf,
        doc: Document,
        catalog: Catalog,
    }

    impl Desk {
        fn new() -> Self {
            let (held, paths) = Paths::fixture();
            let (doc, catalog) = Catalog::open(paths.read().unwrap()).unwrap();
            let mut desk = Self {
                shelf: folder(&paths.root).unwrap(),
                root: paths.root,
                _folder: held,
                doc,
                catalog,
            };
            for kind in ["image", "number", "mix"] {
                desk.catalog.ensure(&mut desk.doc, kind).unwrap();
            }
            desk
        }

        fn reload(&mut self) {
            let root = self.root.clone();
            let sources = Paths { root }.read().unwrap();
            self.catalog.reload(&mut self.doc, sources).unwrap();
        }

        fn key(&self, stem: &str) -> String {
            let mut entries = self.catalog.entries.iter();
            let entry = entries.find(|(_, entry)| entry.listed && entry.stem == stem);
            entry.unwrap().0.clone()
        }

        fn setup(&self, graph: Value, main: &str) -> Setup {
            let graph: Graph = serde_json::from_value(graph).unwrap();
            let mut layout = Layout::default();
            layout.complete(&graph);
            let entries = &self.catalog.entries;
            let workspace = Workspace::capture(
                &graph,
                entries,
                &Default::default(),
                &Default::default(),
                layout,
            );
            Setup {
                source: None,
                main: main.into(),
                description: String::new(),
                tags: vec![],
                workspace,
            }
        }

        fn save(&self, name: &str, setup: Setup, replace: bool) -> Result<PathBuf, Refusal> {
            let entries = &self.catalog.entries;
            let title = |kind| entries[kind].metadata.name.clone();
            let node = setup.kind().map(title);
            self.save_as(name, node, setup, replace)
        }

        fn save_as(
            &self,
            name: &str,
            node: Option<String>,
            setup: Setup,
            replace: bool,
        ) -> Result<PathBuf, Refusal> {
            let draft = Draft {
                name: name.into(),
                node,
                setup,
                nodes: vec![],
                project: self.catalog.sources.project.clone(),
                picture: Box::new(|| Some(b"png".to_vec())),
            };
            save(&self.shelf, draft, replace).map(|(place, _)| place)
        }

        fn list(&self) -> Vec<Arc<Saved>> {
            list(&self.shelf, &[], &[])
        }

        fn names(&self) -> Vec<String> {
            let all = self.list();
            all.iter().map(|saved| saved.name.clone()).collect()
        }

        fn trouble(&self, saved: &Saved) -> Option<String> {
            Kinds::of(&self.catalog.entries).trouble(saved)
        }

        fn fit(&mut self, saved: &Arc<Saved>, goal: Goal) -> Result<(), String> {
            let saved = saved.clone();
            let fit = Fit { saved, goal };
            fit.make(&mut self.doc, &mut self.catalog).map(drop)
        }

        fn path(&self, id: &str) -> String {
            let path = &self.doc.live.interfaces()[id].config["file"];
            path.as_str().unwrap().to_owned()
        }
    }

    fn picture(path: &str) -> Value {
        json!({"nodes":{"a":{"kind":"image","settings":{"file":path}}}})
    }

    fn put(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    #[test]
    fn a_replacement_that_fails_leaves_no_file_in_the_project() {
        let mut desk = Desk::new();
        let sun = desk.root.join("art/sun.png");
        put(&sun, "sun");
        let mut group = picture("art/sun.png");
        group["name"] = json!("Sky");
        let group = desk.setup(json!({"nodes":{"g":group}}), "g");
        desk.save_as("Sky", None, group, false).unwrap();
        let node = desk.setup(picture("art/sun.png"), "a");
        desk.save("Sun", node, false).unwrap();
        fs::remove_file(sun).unwrap();
        let assets = desk.root.join("assets");
        let count = || fs::read_dir(&assets).map_or(0, Iterator::count);
        let all = desk.list();
        assert_eq!(all.len(), 2);
        for saved in all {
            let goal = Goal::Swap("gone".into(), Default::default());
            desk.fit(&saved, goal).unwrap_err();
            assert_eq!(count(), 0);
        }
    }

    #[test]
    fn a_variant_keeps_its_files_and_gives_them_to_the_project_that_uses_it() {
        let mut desk = Desk::new();
        put(&desk.root.join("art/sun.png"), "sun");
        let mut graph = picture("art/sun.png");
        graph["nodes"]["a"]["settings"]["caption"] = json!("files/sun.png");
        let setup = desk.setup(graph, "a");
        let place = desk.save("Sun", setup, false).unwrap();
        assert_eq!(place, desk.shelf.join("Variants/Image/Sun"));
        assert_eq!(fs::read(place.join("files/sun.png")).unwrap(), b"sun");
        assert_eq!(fs::read(place.join(PICTURE)).unwrap(), b"png");
        let text = fs::read_to_string(place.join(FILE)).unwrap();
        assert!(text.contains("\"file\": \"files/sun.png\""), "{text}");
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
        assert_eq!(desk.doc.graph.nodes[0].config["caption"], "files/sun.png");
        desk.fit(&all[0], Goal::Apply("image-1".into())).unwrap();
        assert_eq!(desk.path("image-1"), "assets/sun 2.png");
        assert_eq!(fs::read_dir(desk.root.join("assets")).unwrap().count(), 2);

        let known = desk.doc.graph.clone();
        remove(&all[0].path).unwrap();
        assert!(!desk.shelf.join("Variants/Image").exists());
        let error = desk.fit(&all[0], add(None)).unwrap_err();
        assert!(error.contains("Could not use Sun"), "{error}");
        assert_eq!(desk.doc.graph, known);

        let seven = [("value".to_owned(), json!(7))].into_iter().collect();
        let seven = Saved::standing(&desk.catalog.entries["number"], seven);
        desk.fit(&Arc::new(seven), add(None)).unwrap();
        let placed = desk.doc.graph.nodes.last().unwrap();
        assert_eq!((&*placed.kind, &placed.name), ("number", &None));
        assert_eq!(placed.config["value"], 7);

        let mut setup = desk.setup(picture("https://a.b/c.png"), "a");
        setup.workspace.anchor_files(&desk.root);
        let place = desk.save("Address", setup, false).unwrap();
        let text = fs::read_to_string(place.join(FILE)).unwrap();
        assert!(text.contains("\"file\": \"https://a.b/c.png\""), "{text}");
    }

    #[test]
    fn what_was_saved_can_be_read_again_however_large_it_is() {
        let desk = Desk::new();
        let words = "x".repeat(17 << 20);
        let graph = json!({"nodes":{"a":{"kind":"number","settings":{"words":words}}}});
        let place = desk.save("Long", desk.setup(graph, "a"), false).unwrap();
        let setup = Setup::read(&place).unwrap();
        assert_eq!(setup.workspace.graph.nodes[0].config["words"], words);
    }

    #[test]
    fn files_that_nobody_can_copy_keep_their_whole_path() {
        let mut desk = Desk::new();
        put(&desk.root.join("secret.txt"), "secret");
        for path in ["gone.png", "secret.txt"] {
            let setup = desk.setup(picture(path), "a");
            let place = desk.save("Odd", setup, true).unwrap();
            let setup = Setup::read(&place).unwrap();
            let whole = desk.root.join(path);
            let config = &setup.workspace.graph.nodes[0].config;
            assert_eq!(config["file"], whole.to_str().unwrap());
            assert!(!place.join(FILES).exists());
        }
        let mut odd = desk.setup(picture("files/../../../secret.txt"), "a");
        let place = desk.shelf.join("Variants/Image/Odd");
        fs::create_dir(place.join(FILES)).unwrap();
        let mut copies = vec![];
        bring_files(
            &place,
            &mut odd.workspace,
            &mut desk.doc,
            &desk.catalog,
            &mut copies,
        )
        .unwrap();
        let config = &odd.workspace.graph.nodes[0].config;
        assert_eq!(config["file"], "files/../../../secret.txt");
    }

    #[test]
    fn a_name_is_taken_in_any_spelling_until_someone_agrees_to_replace_it() {
        let desk = Desk::new();
        let setup = |value: u32| {
            let graph = json!({"nodes":{"a":{"kind":"number","settings":{"value":value}}}});
            desk.setup(graph, "a")
        };
        desk.save("Deep  glow ", setup(1), false).unwrap();
        let taken = desk.save("deep Glow", setup(2), false);
        assert_eq!(taken, Err(Refusal::Taken("Deep glow".into())));
        let place = desk.save("deep Glow", setup(2), true).unwrap();
        assert_eq!(desk.names(), ["deep Glow"]);
        let value = Setup::read(&place).unwrap().workspace.graph.nodes[0].config["value"].clone();
        assert_eq!(value, 2);

        let other = desk.save("Dim", setup(3), false).unwrap();
        let taken = Refusal::Taken("deep Glow".into());
        assert_eq!(rename(&other, "DEEP GLOW"), Err(taken));
        let other = rename(&other, "dim").unwrap();
        rename(&other, "Dim 10").unwrap();
        desk.save("dim 9", setup(4), false).unwrap();
        assert_eq!(desk.names(), ["deep Glow", "dim 9", "Dim 10"]);
        fs::create_dir(desk.shelf.join("Variants/Number/Mine")).unwrap();
        assert!(matches!(
            desk.save("mine", setup(5), true),
            Err(Refusal::Other(_))
        ));
        for name in ["", " . ", "a/b", "..", "what?", "Con.1", &"x".repeat(61)] {
            assert!(title(name).is_err(), "{name}");
        }
        let hidden = |entry: fs::DirEntry| entry.file_name().to_string_lossy().starts_with('.');
        let mut left = fs::read_dir(desk.shelf.join("Variants/Number"))
            .unwrap()
            .flatten();
        assert!(!left.any(hidden));
    }

    #[test]
    fn damaged_and_foreign_variants_stay_on_the_list_and_say_what_is_wrong() {
        let mut desk = Desk::new();
        let good = desk.setup(picture(""), "a");
        let place = desk.save("Good", good, false).unwrap();
        let text = fs::read_to_string(place.join(FILE)).unwrap();
        let shelf = desk.shelf.join("Variants/Image");
        let write = |name: &str, text: &str| put(&shelf.join(name).join(FILE), text);
        write("Broken", &text[..text.len() / 2]);
        write("Lost", &text.replace("\"main\": \"a\"", "\"main\": \"b\""));
        write(
            "Package",
            &text.replace("\"image\"", "\"@else/where#image\""),
        );
        write("Palette", &text.replace("\"image\"", "\"palette\""));
        put(&desk.shelf.join("notes.txt"), "mine");
        let all = desk.list();
        let reasons: Vec<_> = all.iter().map(|saved| desk.trouble(saved)).collect();
        let expect = [
            Some("is damaged"),
            None,
            Some("there is no node \"b\""),
            Some("the package @else/where"),
            Some("the node palette, which"),
        ];
        assert_eq!(all.len(), expect.len());
        for ((saved, reason), expect) in all.iter().zip(&reasons).zip(expect) {
            let fits = match (reason, expect) {
                (Some(reason), Some(expect)) => reason.contains(expect),
                (reason, expect) => reason.is_none() && expect.is_none(),
            };
            assert!(fits, "{}: {reason:?}", saved.name);
        }
        let before = desk.doc.graph.clone();
        let bad = all
            .iter()
            .zip(&reasons)
            .filter(|(_, reason)| reason.is_some());
        for (saved, _) in bad {
            let goal = Goal::Add {
                canvas: None,
                kind: "image".into(),
                at: Default::default(),
            };
            assert!(desk.fit(saved, goal).is_err(), "{}", saved.name);
        }
        assert_eq!(desk.doc.graph, before);
        let again = list(&desk.shelf, &[], &all);
        assert!(all.iter().zip(&again).all(|(a, b)| Arc::ptr_eq(a, b)));
    }

    #[test]
    fn settings_of_an_older_node_stay() {
        let mut desk = Desk::new();
        let graph = json!({"nodes":{
            "n":{"kind":"number","settings":{"value":3}},
            "m":{"kind":"mix","inputs":{"color0":"n.value"}}
        }});
        let place = desk.save("Old", desk.setup(graph, "m"), false).unwrap();
        let text = fs::read_to_string(place.join(FILE)).unwrap();
        let text = text.replace("\"value\": 3", "\"value\": 3, \"old\": 1");
        fs::write(place.join(FILE), text).unwrap();
        let saved = desk.list()[0].clone();
        let goal = Goal::Add {
            canvas: None,
            kind: "mix".into(),
            at: Default::default(),
        };
        desk.fit(&saved, goal).unwrap();
        let nodes = &desk.doc.graph.nodes;
        assert_eq!(nodes.len(), 2);
        assert!(nodes.iter().any(|node| node.config.contains_key("old")));
        assert!(desk.doc.note.is_none());
    }

    #[test]
    fn a_variant_tells_how_many_cards_it_brings_to_a_node() {
        let desk = Desk::new();
        let number = json!({"kind":"number"});
        let inner = json!({"name":"Inner", "nodes":{"a":number, "b":number}});
        let outer = json!({"name":"Outer", "nodes":{"inner":inner, "c":number}});
        let graph = json!({"nodes":{"outer":outer, "d":number}});
        for (main, guests, group) in [("a", 3, true), ("c", 2, true), ("d", 1, false)] {
            let setup = desk.setup(graph.clone(), main);
            desk.save("Some", setup, true).unwrap();
            let saved = &desk.list()[0];
            assert_eq!(saved.guests, guests, "{main}");
            assert_eq!(saved.cards.len(), 2);
            assert!(saved.cards[0].main && !saved.cards[1].main);
            assert_eq!(saved.cards[0].kind.is_none(), group);
        }
    }

    fn dial(value: u32) -> String {
        format!(
            "export default {{ name: \"Dial\", inputs: {{ value: input(number(), {value}) }} }};"
        )
    }

    #[test]
    fn a_project_takes_its_own_copy_of_a_node_from_the_library() {
        let mut desk = Desk::new();
        let own = desk.shelf.join("Nodes/dial.ts");
        let copy = desk.catalog.sources.path("dial");
        put(&own, &dial(1));
        desk.reload();
        let bring = |desk: &mut Desk| {
            let own = desk.key("~#dial");
            desk.catalog.bring(&mut desk.doc, &own)
        };
        let kind = bring(&mut desk).unwrap();
        desk.doc.add(&kind).unwrap();
        assert_eq!(desk.catalog.entries[&kind].stem, "dial");
        assert_eq!(fs::read_to_string(&copy).unwrap(), dial(1));
        desk.reload();
        assert_eq!(bring(&mut desk).unwrap(), kind);

        put(&own, &dial(2));
        desk.reload();
        assert_eq!(fs::read_to_string(&copy).unwrap(), dial(1));
        assert_eq!(*desk.catalog.entries[&kind].source, dial(1));
        let error = bring(&mut desk).unwrap_err();
        assert!(error.contains("another Dial"), "{error}");
        nodes::take(&own, &copy).unwrap();
        desk.reload();
        let kind = bring(&mut desk).unwrap();
        assert_eq!(*desk.catalog.entries[&kind].source, dial(2));
        assert_eq!(desk.doc.graph.nodes[0].kind, kind);
    }

    #[test]
    fn a_node_from_the_library_takes_over_from_its_missing_file() {
        let mut desk = Desk::new();
        let own = desk.shelf.join("Nodes/dial.ts");
        let text = r#"{"nodes":{"a":{"kind":"dial","settings":{"value":5}}}}"#;
        let open = |desk: &mut Desk| {
            let workspace = Workspace::parse(text.as_bytes()).unwrap();
            workspace.apply(&mut desk.doc, &mut desk.catalog).unwrap();
            let kind = desk.doc.graph.nodes[0].kind.clone();
            desk.catalog.entries[&kind].rejected.is_some()
        };
        assert!(open(&mut desk));
        put(&own, "export default {");
        desk.reload();
        assert!(open(&mut desk));
        put(&own, &dial(1));
        desk.reload();
        let own = desk.key("~#dial");
        let kind = desk.catalog.bring(&mut desk.doc, &own).unwrap();
        assert!(desk.catalog.entries[&kind].rejected.is_none());
        let node = &desk.doc.graph.nodes[0];
        assert_eq!((&node.kind, &node.config["value"]), (&kind, &json!(5)));
    }

    #[test]
    fn a_group_brings_the_nodes_of_its_maker_to_another_project() {
        let mut desk = Desk::new();
        put(&desk.catalog.sources.path("dial"), &dial(1));
        desk.reload();
        let own = || {
            let project = &desk.catalog.sources.project;
            Own::of(&desk.catalog.entries[&desk.key("dial")], project).unwrap()
        };
        let group = json!({"name":"Group", "nodes":{"a":{"kind":desk.key("dial")}}});
        let draft = Draft {
            name: "Dials".into(),
            node: None,
            setup: desk.setup(json!({"nodes":{"g":group}}), "g"),
            nodes: vec![own()],
            project: desk.catalog.sources.project.clone(),
            picture: Box::new(|| None),
        };
        let (place, _) = save(&desk.shelf, draft, false).unwrap();
        assert_eq!(place, desk.shelf.join("Groups/Dials"));
        let mut other = own();
        other.source = dial(2).into();
        other.keep(&desk.shelf).unwrap();
        let kept = desk.shelf.join("Nodes/dial.ts");
        assert_eq!(fs::read_to_string(&kept).unwrap(), dial(1));
        let replaced = other.put(&desk.shelf).unwrap().unwrap();
        assert_eq!(fs::read_to_string(&kept).unwrap(), dial(2));
        replaced.restore().unwrap();
        assert_eq!(fs::read_to_string(&kept).unwrap(), dial(1));
        other.put(&desk.shelf).unwrap();

        let mut desk = {
            let next = Desk::new();
            packages::copy_package(&desk.shelf, &next.shelf).unwrap();
            next
        };
        desk.reload();
        let saved = desk.list().remove(0);
        assert!(saved.is_group() && desk.trouble(&saved).is_none());
        let goal = Goal::Add {
            canvas: None,
            kind: String::new(),
            at: Default::default(),
        };
        desk.fit(&saved, goal).unwrap();
        let graph = &desk.doc.graph;
        assert_eq!(graph.groups[0].name, "Dials");
        assert_eq!(desk.catalog.entries[&graph.nodes[0].kind].stem, "dial");
        let copy = desk.catalog.sources.path("dial");
        assert_eq!(fs::read_to_string(copy).unwrap(), dial(2));
    }

    #[test]
    fn a_group_follows_its_saved_source_and_checks_both_copies_of_a_file() {
        let mut desk = Desk::new();
        let here = desk.root.join("assets/art.png");
        put(&here, "original");
        let make = |desk: &Desk| {
            desk.setup(
                json!({"nodes":{"g":{"nodes":{
                    "a":{"kind":"image","settings":{"file":"assets/art.png"}}
                }}}}),
                "g",
            )
        };
        let path = desk.save("Glow", make(&desk), false).unwrap();
        let old = desk.list().remove(0);
        let fit = Fit {
            saved: old.clone(),
            goal: Goal::Add {
                canvas: None,
                kind: String::new(),
                at: Default::default(),
            },
        }
        .make(&mut desk.doc, &mut desk.catalog)
        .unwrap();
        let group = desk.doc.graph.group(&fit.main).unwrap();
        let text = fs::read_to_string(path.join(FILE)).unwrap();
        put(&path.join(FILE), &(text + "  "));
        assert!(!desk.list()[0].updates(group));
        let path = rename(&path, "Sky").unwrap();
        desk.save("Glow", make(&desk), false).unwrap();
        let both = desk.list();
        assert!(!both[0].updates(group));
        assert_eq!(both[1].origin, old.origin);
        let file = path.join("files/art.png");
        put(&file, "new");
        let saved = list(&desk.shelf, &[], &both).pop().unwrap();
        assert!(saved.updates(group));
        put(&here, "local");
        let now = Workspace::capture(
            &desk.doc.graph,
            &desk.catalog.entries,
            desk.doc.live.interfaces(),
            &Default::default(),
            fit.layout,
        );
        let review = crate::editor::compare::Review {
            now,
            id: fit.main,
            saved: saved.clone(),
            interfaces: desk.doc.interfaces(&desk.doc.routes()),
        };
        let before = review.prepare(&mut desk.doc, &desk.catalog).unwrap();
        assert!(before.extras.update.unwrap().edited);
        assert!(!before.extras.files.is_empty());
        fs::remove_file(file).unwrap();
        assert!(saved.check().is_err());
    }

    #[test]
    fn updates_leave_control_values_and_local_edits_in_place() {
        use crate::editor::compare::{Refresh, Review};
        let mut desk = Desk::new();
        put(
            &desk.root.join("package.json"),
            r#"{"workspaces":["libraries/*"],"dependencies":{"palette":"workspace:*"}}"#,
        );
        let package = desk.root.join("libraries/palette");
        put(
            &package.join("package.json"),
            r#"{"name":"palette","gemma":{"name":"Palette","nodes":{"color":"./color.js"}}}"#,
        );
        fs::copy(desk.root.join("nodes/color.js"), package.join("color.js")).unwrap();
        desk.reload();
        let path = package.join("groups/Color/Glow/setup.json");
        let saved_group = || list(&desk.shelf, std::slice::from_ref(&package), &[]).remove(0);
        let setup = |hue, red, input: &str, output: &str| {
            json!({"source":"glow","main":"g","nodes":{"g":{
                "inputs":{input:null},"outputs":{output:"c.color"},
                "nodes":{"c":{"kind":"color","settings":{"hue":hue,"brightness":0.5},
                    "inputs":{"brightness":format!("in.{input}")}}},
                "variants":{"active":"Blue","others":{"Red":{
                    "nodes":{"other":{"kind":"color","settings":{"hue":red}}},
                    "outputs":{output:"other.color"}
                }}}
            }}})
            .to_string()
        };
        put(&path, &setup(210, 0, "Light", "Color"));
        let saved = saved_group();
        let mut here =
            Workspace::parse(br#"{"nodes":{"parent":{"name":"Parent","nodes":{}}}}"#).unwrap();
        here.clone()
            .apply(&mut desk.doc, &mut desk.catalog)
            .unwrap();
        let mut ids = vec![];
        for _ in 0..3 {
            let goal = Goal::Add {
                canvas: Some("parent".into()),
                kind: String::new(),
                at: Default::default(),
            };
            let fitted = Fit {
                saved: saved.clone(),
                goal,
            }
            .make(&mut desk.doc, &mut desk.catalog)
            .unwrap();
            ids.push(fitted.main);
            here.layout
                .replace_inside("", &Default::default(), fitted.layout);
        }
        here.layout.complete(&desk.doc.graph);
        let mut now = Workspace::capture(
            &desk.doc.graph,
            &desk.catalog.entries,
            desk.doc.live.interfaces(),
            &Default::default(),
            here.layout,
        );
        let group = now
            .graph
            .groups
            .iter_mut()
            .find(|g| g.id == ids[0])
            .unwrap();
        assert_eq!(group.origin.as_ref().unwrap().source, "palette#glow");
        group.name = "Mine".into();
        group.paper = 3;
        let node = group.members[0].clone();
        now.graph
            .nodes
            .iter_mut()
            .find(|n| n.id == node)
            .unwrap()
            .config
            .insert("brightness".into(), json!(0.7));
        let edited = now.graph.group(&ids[2]).unwrap().members[0].clone();
        now.graph
            .nodes
            .iter_mut()
            .find(|n| n.id == edited)
            .unwrap()
            .config
            .insert("hue".into(), json!(80));
        let parent = now
            .graph
            .groups
            .iter_mut()
            .find(|g| g.id == "parent")
            .unwrap();
        parent.inputs.push("Level".into());
        parent.outputs.push("Result".into());
        let endpoint = |node: String, port: &str| gemma::Endpoint {
            node,
            port: port.into(),
        };
        now.graph.connections.extend([
            gemma::Connection::new(
                endpoint(parent.inlet(), "Level"),
                endpoint(ids[0].clone(), "Light"),
            ),
            gemma::Connection::new(
                endpoint(ids[0].clone(), "Color"),
                endpoint(parent.outlet(), "Result"),
            ),
        ]);
        let now = Workspace::parse(now.text().as_bytes()).unwrap();
        now.clone().apply(&mut desk.doc, &mut desk.catalog).unwrap();
        put(&path, &setup(180, 0, "Level", "Paint"));
        let saved = saved_group();
        let interfaces = desk.doc.interfaces(&desk.doc.routes());
        let review = Review {
            now,
            interfaces,
            id: ids[0].clone(),
            saved: saved.clone(),
        };
        let before = review.prepare(&mut desk.doc, &desk.catalog).unwrap();
        let update = before.extras.update.unwrap();
        assert!(!update.edited);
        let batch = update.others.unwrap();
        assert_eq!(batch.ids, ids[..2]);
        let expected = desk.doc.graph.clone();
        let change = Refresh {
            expected,
            proof: update.proof,
            saved: saved.clone(),
            page: batch.page,
            ids: batch.ids,
        };
        let layout = change.apply(&mut desk.doc, &mut desk.catalog).unwrap();
        let graph = &desk.doc.graph;
        let group = graph.group(&ids[0]).unwrap();
        assert_eq!(group.name, "Mine");
        assert_eq!(group.paper, 3);
        assert_eq!(group.inputs, ["Level"]);
        assert_eq!(group.outputs, ["Paint"]);
        assert!(
            graph
                .connections
                .iter()
                .any(|w| w.to == endpoint(ids[0].clone(), "Level") && w.from.node == "parent/in")
        );
        assert!(
            graph
                .connections
                .iter()
                .any(|w| w.from == endpoint(ids[0].clone(), "Paint") && w.to.node == "parent/out")
        );
        assert_eq!(desk.doc.routes().home(&ids[0]), Some("parent"));
        assert_eq!(group.variants.as_ref().unwrap().active, "Blue");
        assert!(!saved.updates(group));
        assert!(saved.updates(graph.group(&ids[2]).unwrap()));
        let config = |id: &str| &graph.nodes.iter().find(|n| n.id == id).unwrap().config;
        assert_eq!(config(&node)["brightness"], json!(0.7));
        assert_eq!(config(&node)["hue"], 180);
        assert_eq!(config(&edited)["hue"], 80);
        let after = Workspace::capture(
            graph,
            &desk.catalog.entries,
            desk.doc.live.interfaces(),
            &Default::default(),
            *layout,
        );
        let reloaded = Workspace::parse(after.text().as_bytes()).unwrap();
        assert_eq!(
            reloaded.fingerprints(&ids, &desk.catalog.sources.project, &mut Default::default())
                [&group.id],
            group.origin.as_ref().unwrap().placed
        );

        use crate::editor::{
            compare::{self, Change},
            worker::Snapshot,
        };
        put(&path, &setup(200, 15, "Light", "Color"));
        let mut snapshot = Snapshot::default();
        snapshot.graph = reloaded.graph.clone();
        let review = Review {
            now: reloaded.clone(),
            interfaces: desk.doc.interfaces(&desk.doc.routes()),
            id: ids[2].clone(),
            saved: saved_group(),
        };
        let before = review.prepare(&mut desk.doc, &desk.catalog).unwrap();
        assert!(before.extras.update.as_ref().unwrap().edited);
        let changes = compare::compare(&before.workspace, &reloaded, &before.extras);
        let red = changes
            .iter()
            .find(|d| d.change == Change::Variant("Red".into()))
            .unwrap();
        assert!(
            red.action(
                &before.workspace,
                &snapshot,
                &before.extras,
                &desk.catalog.entries
            )
            .is_err()
        );
    }

    #[test]
    fn a_package_brings_variants_and_groups_of_its_own_nodes() {
        let desk = Desk::new();
        let package = desk.shelf.join("lung");
        put(&package.join("package.json"), r#"{"name": "lung"}"#);
        put(
            &package.join("variants/breath/Asleep").join(FILE),
            r#"{"nodes": {"breath": {"kind": "breath"}}, "main": "breath"}"#,
        );
        put(
            &package.join("groups/Chart").join(FILE),
            r#"{"nodes": {"g": {"name": "Chart",
                "nodes": {"breath": {"kind": "breath"}}}}, "main": "g"}"#,
        );
        let all = list(&desk.shelf, &[package], &[]);
        let told = |saved: &Arc<Saved>| (saved.name.clone(), saved.is_group(), saved.shipped);
        let expect = [("Chart", true, true), ("Asleep", false, true)];
        let expect = expect.map(|(name, group, shipped)| (name.to_owned(), group, shipped));
        assert_eq!(all.iter().map(told).collect::<Vec<_>>(), expect);
        for saved in &all {
            assert_eq!(saved.damage, None);
            assert_eq!(saved.package.as_deref(), Some("lung"));
            assert!(saved.kinds.iter().eq(["lung#breath"]), "{}", saved.name);
        }
    }

    #[test]
    fn a_held_variant_is_the_card_that_comes_and_changes_nothing_yet() {
        let mut desk = Desk::new();
        put(&desk.root.join("art/sun.png"), "sun");
        let graph = json!({"nodes":{
            "g":{"name":"Group", "outputs":{"Mean":null}, "nodes":{
                "n":{"kind":"color", "settings":{"hue":3}},
                "o":{"kind":"number"},
                "m":{"kind":"mix", "inputs":{"color0":"n.color", "color3":null}}
            }},
            "i":{"kind":"image", "settings":{"file":"art/sun.png"}}
        }});
        let mix = desk.setup(graph.clone(), "m");
        let group = desk.setup(graph, "g");
        desk.save("Pair", mix, false).unwrap();
        desk.save("Both", group, false).unwrap();
        let assets = desk.root.join("assets");
        let files = || fs::read_dir(&assets).map_or(0, Iterator::count);
        for saved in desk.list() {
            let known = (desk.doc.graph.clone(), files());
            let kinds = Kinds::of(&desk.catalog.entries);
            let cue = Cue::prepare(&saved, &mut desk.doc, &desk.catalog, &kinds).unwrap();
            let cast = cue.cast(&mut desk.doc, &desk.catalog).unwrap();
            assert_eq!((desk.doc.graph.clone(), files()), known);
            let goal = Goal::Add {
                canvas: None,
                kind: "mix".into(),
                at: Default::default(),
            };
            desk.fit(&saved, goal).unwrap();
            let all = desk.doc.interfaces(&desk.doc.routes());
            let group = &desk.doc.graph.groups.last().unwrap();
            let mut inside = group.members.iter();
            let mix = inside.find(|id| id.starts_with("mix")).unwrap();
            let main = if saved.is_group() { &group.id } else { mix };
            assert_eq!(*cast.interface(false), *all[&group.id]);
            assert_eq!(*cast.interface(true), *all[main]);
        }
    }

    #[test]
    fn two_nodes_with_one_name_get_shelves_of_their_own() {
        let desk = Desk::new();
        let number = json!({"nodes":{"a":{"kind":"number"}}});
        let one = desk
            .save("Sun", desk.setup(picture(""), "a"), false)
            .unwrap();
        let other = desk.setup(number, "a");
        let two = desk
            .save_as("Sun", Some("Image".into()), other, false)
            .unwrap();
        assert_eq!(one, desk.shelf.join("Variants/Image/Sun"));
        assert_eq!(two, desk.shelf.join("Variants/Image (number)/Sun"));
        assert_eq!(desk.list().len(), 2);
    }
}
