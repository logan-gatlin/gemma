mod shelf;

#[cfg(test)]
use super::sources::Paths;
use super::{
    controls::Target,
    display::Display,
    document::{Document, NODE_GONE},
    project_preview::Cards,
    sources::{Sources, path_of, split},
    stash::{
        Note,
        nodes::{self, Own},
    },
    surface::Drawing,
};
use gemma::{
    Interface, Metadata, Project, Values,
    project::{SCRIPTS, moved},
    signatures::{Declaration, Execution, NodeSignature, Several},
};
use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    path::{Path, PathBuf},
    sync::Arc,
    thread::sleep,
    time::{Duration, Instant},
};

use shelf::{Page, Shelf};

type Displays = BTreeMap<String, Arc<Display>>;

pub const IN_USE: &str = "Nodes of this project use it.";

#[derive(Clone, Debug)]
pub enum Destination {
    New,
    NewIn(String),
    File {
        path: PathBuf,
        expected: Option<Arc<str>>,
    },
    Text(Target),
}

pub(super) struct Placement<'a> {
    pub group: Option<&'a str>,
    pub added: &'a mut Option<String>,
}

#[derive(Clone, Debug)]
pub struct Rewrite {
    pub path: PathBuf,
    dest: Destination,
    old: Option<Arc<str>>,
    new: Option<Arc<str>>,
}

impl Rewrite {
    pub fn reversed(self) -> Self {
        Self {
            old: self.new,
            new: self.old,
            ..self
        }
    }

    pub(super) fn removes_file(&self) -> bool {
        self.new.is_none()
    }

    pub fn changes(&self) -> bool {
        self.old != self.new
    }

    pub(super) fn reaches_start_of(&self, first: &Self) -> bool {
        self.new == first.old
    }

    pub fn move_to(&mut self, from: &Path, to: &Path) {
        self.path = moved(&self.path, from, to);
    }

    pub fn weight(&self) -> usize {
        let texts = [&self.old, &self.new].into_iter().flatten();
        texts.map(|text| text.len()).sum()
    }
}

#[cfg(test)]
impl Destination {
    pub fn of(node: &NodeKind, project: &Project) -> Self {
        Self::File {
            path: path_of(project, &node.stem),
            expected: Some(node.source.clone()),
        }
    }
}

#[derive(Clone)]
pub struct NodeKind {
    pub(super) stem: String,
    pub metadata: Metadata,
    pub icon: Arc<gpui::RenderImage>,
    pub source: Arc<str>,
    signature: Option<Arc<gemma::signatures::NodeSignature>>,
    pub rejected: Option<Rejected>,
    pub listed: bool,
    pub interface: Interface,
    pub display: Arc<Display>,
}

#[derive(Clone)]
pub struct Rejected {
    pub trace: Arc<str>,
    runnable: Arc<str>,
    pub placeholder: bool,
}

pub fn node_at<'a>(
    library: &'a Library,
    project: &Project,
    file: &Path,
) -> Option<(&'a String, &'a Arc<NodeKind>)> {
    let at = |listed| {
        let mut nodes = library
            .iter()
            .filter(move |(_, node)| node.listed == listed);
        nodes.find(|(_, node)| path_of(project, &node.stem) == file)
    };
    at(true).or_else(|| at(false))
}

fn could_not_save(error: std::io::Error) -> String {
    format!("Could not save. {error}")
}

const NO_ICON: &str = r#"<svg viewBox="0 0 1 1"></svg>"#;
pub(super) const BUDGET: Duration = Duration::from_secs(2);
#[derive(Clone, Default)]
pub(super) struct Checks {
    pub files: Option<Arc<Sources>>,
    base: Option<Arc<Project>>,
    invalidated: BTreeSet<PathBuf>,
    entries: Library,
    error: Option<String>,
    looks: usize,
    pub anew: bool,
    pub held: HashSet<String>,
}

struct Shown {
    displays: Displays,
    late: bool,
    lost: Option<String>,
}

type Rebuilt = (Library, Arc<Drawing>, Displays);

const LOOKS: usize = 10;
const PAUSE: Duration = Duration::from_millis(20);

impl Checks {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn anew() -> Self {
        Self {
            anew: true,
            ..Self::default()
        }
    }

    fn prepared_for(&self, sources: &Sources) -> bool {
        self.base
            .as_ref()
            .is_some_and(|base| Arc::ptr_eq(base, &sources.project))
    }

    pub fn needs_restart(&self, files: &Sources, previous: &Sources) -> bool {
        self.anew || !self.prepared_for(previous) && files.needs_restart(previous)
    }

    fn get(&self, stem: &str, source: &str) -> Option<&NodeKind> {
        let entry = self.entries.get(stem)?;
        (entry.source.as_ref() == source).then_some(entry)
    }
}

impl NodeKind {
    pub fn used_by(&self, graph: &gemma::Graph, key: &str) -> bool {
        graph
            .project()
            .any(|n| n.kind == Some(if n.parked.is_some() { &self.stem } else { key }))
    }

    pub(super) fn unread(stem: &str, known: Option<&Metadata>) -> Self {
        let unknown = || Metadata {
            name: split(stem).1.into(),
            ..Metadata::default()
        };
        let metadata = known.cloned().unwrap_or_else(unknown);
        let icon = crate::icons::node(&metadata.icon, metadata.accent);
        let none = |_| crate::icons::node(NO_ICON, 0).expect("an empty icon");
        Self {
            stem: stem.into(),
            icon: icon.unwrap_or_else(none),
            metadata,
            source: "".into(),
            signature: None,
            rejected: None,
            listed: false,
            interface: Interface::default(),
            display: Arc::default(),
        }
    }

    pub(super) fn runnable(&self) -> &str {
        self.rejected.as_ref().map_or(&self.source, |r| &r.runnable)
    }

    fn reject(&mut self, source: &str, trace: String) {
        self.rejected = Some(Rejected {
            runnable: self.runnable().into(),
            trace: trace.into(),
            placeholder: self.rejected.as_ref().is_some_and(|r| r.placeholder),
        });
        self.source = source.into();
    }

    fn diagnostic(error: gemma::Error) -> String {
        match error {
            gemma::Error::Definition { message, .. } | gemma::Error::Resolve { message, .. } => {
                message
            }
            other => other.to_string(),
        }
    }

    fn stage(
        live: &mut gemma::LiveGraph,
        files: &Sources,
        stem: &str,
        source: &str,
    ) -> Result<Self, String> {
        Self::stage_page(live, files, stem, source).map(|(node, _)| node)
    }

    fn stage_page(
        live: &mut gemma::LiveGraph,
        files: &Sources,
        stem: &str,
        source: &str,
    ) -> Result<(Self, Option<Page>), String> {
        let path = files.path(stem);
        let checked = files.checked().signature(&path);
        let known = checked.as_ref().ok().and_then(Clone::clone);
        let result = checked.and_then(|signature| {
            live.register_signed_at(stem, source, Some(&path), signature.as_deref())
                .map_err(Self::diagnostic)?;
            let page = Page::ask(live, stem)?;
            let node = page.node(source)?;
            Ok((node, Some(page)))
        });
        let trace = match result {
            Ok(staged) => return Ok(staged),
            Err(trace) => trace,
        };
        let name = live.name(stem).unwrap_or_else(|| split(stem).1).to_owned();
        let key = format!("#placeholder#{stem}");
        let signature = known.unwrap_or_else(|| Arc::new(Self::empty_signature()));
        let mut t = Self::inert(live, &key, &name, signature)?;
        t.rejected = Some(Rejected {
            trace: trace.into(),
            runnable: t.source.clone(),
            placeholder: true,
        });
        t.source = source.into();
        Ok((t, None))
    }

    fn accepted(&self, files: &Sources) -> Result<(), String> {
        let rejected = self.rejected.as_ref();
        let refused = rejected.filter(|_| files.doubts(&self.stem));
        refused.map_or(Ok(()), |rejected| Err(rejected.trace.to_string()))
    }

    fn empty_signature() -> NodeSignature {
        NodeSignature {
            execute: Execution::Sync,
            ..Default::default()
        }
    }

    fn inert(
        live: &mut gemma::LiveGraph,
        key: &str,
        name: &str,
        mut signature: Arc<NodeSignature>,
    ) -> Result<Self, String> {
        Arc::make_mut(&mut signature).execute = Execution::Sync;
        let source = format!(
            "export default class {{ static meta = {{ name: {} }}; execute() {{}} }}",
            serde_json::json!(name),
        );
        live.register_signed_at(key, &source, None, Some(&signature))
            .map_err(Self::diagnostic)?;
        let mut entry = Self::resolve(live, key, &source)?;
        entry.signature = Some(signature);
        Ok(entry)
    }

    fn with_file(mut self, stem: &str, files: &Sources) -> Self {
        self.stem = stem.to_owned();
        if self.metadata.name_is_default {
            self.metadata.name = self.stem.rsplit('#').next().unwrap().into();
        }
        if let Some(rejected) = &mut self.rejected
            && let Some(error) = files.read_errors.get(stem)
        {
            rejected.trace = error.as_str().into();
        }
        self
    }

    fn resolve(live: &mut gemma::LiveGraph, kind: &str, source: &str) -> Result<Self, String> {
        Page::ask(live, kind)?.node(source)
    }
}

pub type Library = BTreeMap<String, Arc<NodeKind>>;

const SHOWING: Duration = Duration::from_millis(200);

pub struct Kinds {
    pub library: Library,
    pub port_cap: Arc<Drawing>,
    pub project: Arc<Project>,
    pub cards: Option<Arc<Cards>>,
}

fn gone(stem: &str) -> String {
    format!("Missing · {stem}")
}

impl Kinds {
    pub fn meet(&mut self, graph: &gemma::Graph) {
        let kept = self.cards.as_deref().map(|cards| &cards.kinds);
        for node in &graph.nodes {
            let own = || {
                let known = kept.and_then(|kinds| kinds.get(&node.kind));
                let mut kind = NodeKind::unread(&node.kind, known);
                let nodes = &self.project.nodes;
                if known.is_none() && !nodes.is_empty() && !nodes.contains_key(&node.kind) {
                    kind.metadata.name = gone(&node.kind);
                }
                Arc::new(kind)
            };
            self.library.entry(node.kind.clone()).or_insert_with(own);
        }
    }

    pub fn faces(&self, graph: &gemma::Graph) -> BTreeMap<String, Arc<Display>> {
        let nodes = graph.nodes.iter();
        let faces = nodes.map(|node| (node.id.clone(), self.library[&node.kind].display.clone()));
        let kept = self.cards.iter().flat_map(|cards| cards.displays.clone());
        let mut faces: BTreeMap<_, _> = faces.chain(kept).collect();
        for wire in &graph.connections {
            for (side, end) in [(0, &wire.to), (1, &wire.from)] {
                if let Some(face) = faces.get_mut(&end.node)
                    && face
                        .card
                        .as_ref()
                        .is_some_and(|card| card.ports.hidden[side].contains(&end.port))
                    && let Some(card) = &mut Arc::make_mut(face).card
                {
                    card.ports.hidden[side].retain(|name| name != &end.port);
                }
            }
        }
        faces
    }

    pub fn interfaces(&self, graph: &gemma::Graph) -> gemma::Interfaces {
        let nodes = graph.nodes.iter().map(|node| {
            let mut spec = self.library[&node.kind].interface.clone();
            let config = node.config.iter().chain(node.args.iter());
            spec.config
                .extend(config.map(|(key, value)| (key.clone(), value.clone())));
            (&*node.id, spec)
        });
        let mut nodes: BTreeMap<_, _> = nodes.collect();
        for wire in &graph.connections {
            if let Some(from) = nodes.get_mut(&*wire.from.node) {
                let port = from.outputs.entry(wire.from.port.clone());
                port.or_insert(gemma::Shape::Any);
            }
            if let Some(to) = nodes.get_mut(&*wire.to.node) {
                to.vacant.remove(&wire.to.port);
                let port = to.inputs.entry(wire.to.port.clone());
                port.or_insert(gemma::Shape::Any);
            }
        }
        let nodes = nodes.into_iter();
        nodes
            .map(|(id, spec)| (id.to_owned(), Arc::new(spec)))
            .collect()
    }
}

fn port_cap(live: &mut gemma::LiveGraph) -> Result<Arc<Drawing>, String> {
    shelf::drawn(&live.port_cap().map_err(|e| format!("ui: {e}"))?)
}

#[derive(Clone)]
pub struct Catalog {
    pub(super) sources: Sources,
    pub entries: Library,
    pub port_cap: Arc<Drawing>,
    revision: usize,
}

impl Catalog {
    pub fn describe(sources: &Sources) -> Result<(), String> {
        let known = Shelf::new(sources).recalled();
        let shipped = sources.nodes.keys().filter(|stem| sources.ships(stem));
        if known.is_some_and(|(library, _)| library.len() == shipped.count()) {
            return Ok(());
        }
        Self::open(sources.clone()).map(drop)
    }

    pub fn open(sources: Sources) -> Result<(Document, Self), String> {
        Self::open_showing(sources, |_| {})
    }

    pub fn recalled(sources: &Sources) -> Option<Kinds> {
        let (library, port_cap) = Shelf::new(sources).recalled()?;
        Some(Kinds {
            library,
            port_cap,
            project: sources.project.clone(),
            cards: None,
        })
    }

    pub fn open_showing(
        sources: Sources,
        show: impl Fn(Kinds),
    ) -> Result<(Document, Self), String> {
        Self::recalled(&sources).into_iter().for_each(&show);
        let live = sources.engine()?;
        let mut shelf = Shelf::new(&sources);
        let port_cap = shelf.port_cap()?;
        let mut entries = Library::new();
        let mut shown = Instant::now();
        for (kind, source) in &sources.nodes {
            entries.insert(kind.clone(), shelf.node(kind, source)?);
            if shown.elapsed() > SHOWING {
                show(Kinds {
                    library: entries.clone(),
                    port_cap: port_cap.clone(),
                    project: sources.project.clone(),
                    cards: None,
                });
                shown = Instant::now();
            }
        }
        shelf.keep();
        let doc = Document::new(live);
        let catalog = Self {
            entries,
            port_cap,
            revision: 0,
            sources,
        };
        Ok((doc, catalog))
    }

    pub fn runs(&self, graph: &gemma::Graph) -> bool {
        graph.nodes.iter().all(|node| {
            let mut entries = self.entries.values();
            entries.any(|entry| entry.stem == node.kind && entry.rejected.is_none())
        })
    }

    pub fn stand_in(&mut self, doc: &mut Document, graph: &gemma::Graph) -> Result<(), String> {
        let stems = graph.nodes.iter().map(|node| &node.kind);
        for stem in stems.collect::<std::collections::BTreeSet<_>>() {
            let existing = self.entries.iter().find(|(_, entry)| entry.stem == *stem);
            if let Some((key, entry)) = existing
                && (doc.live.metadata(key).is_some()
                    || !entry.rejected.as_ref().is_some_and(|r| r.placeholder)
                    || !entry.interface.inputs.is_empty()
                    || !entry.interface.outputs.is_empty()
                    || !entry.interface.config.is_empty())
            {
                continue;
            }
            let mut signature = NodeKind::empty_signature();
            let mut groups = std::collections::BTreeSet::new();
            for node in graph.nodes.iter().filter(|n| n.kind == *stem) {
                for key in node.args.keys() {
                    signature.args.entry(key.clone()).or_default();
                }
                for key in node.config.keys() {
                    let local = Declaration {
                        optional: true,
                        ..Default::default()
                    };
                    signature.fields.insert(key.clone(), local.clone());
                    signature.inputs.insert(
                        key.clone(),
                        Declaration {
                            field: Some(key.clone()),
                            ..local
                        },
                    );
                }
                for name in &node.open {
                    let prefix = name.trim_end_matches(|c: char| c.is_ascii_digit());
                    if !prefix.is_empty() && prefix != name {
                        groups.insert(prefix);
                    }
                }
                for wire in &graph.connections {
                    if wire.to.node == node.id {
                        signature.inputs.entry(wire.to.port.clone()).or_default();
                    }
                    if wire.from.node == node.id {
                        signature.outputs.entry(wire.from.port.clone()).or_default();
                    }
                }
            }
            signature.inputs.retain(|key, _| {
                let group = key.trim_end_matches(|c: char| c.is_ascii_digit());
                !signature.args.contains_key(key) && (group == key || !groups.contains(group))
            });
            for group in groups {
                if !signature.args.contains_key(group) {
                    signature.inputs.insert(
                        group.into(),
                        Declaration {
                            optional: true,
                            several: Some(Several { min: 0, id: None }),
                            ..Default::default()
                        },
                    );
                }
            }
            let (key, original) = match existing {
                Some((key, entry)) => (key.clone(), Some(entry.clone())),
                None => (self.next_kind(doc), None),
            };
            let name = original.as_ref().map(|entry| entry.metadata.name.clone());
            let name = name.unwrap_or_else(|| gone(stem));
            let mut entry = NodeKind::inert(&mut doc.live, &key, &name, Arc::new(signature))?;
            let runnable = entry.source.clone();
            entry.stem = stem.clone();
            entry.listed = original.as_ref().is_some_and(|entry| entry.listed);
            let trace = if let Some(original) = original {
                entry.source = original.source.clone();
                original.rejected.as_ref().unwrap().trace.clone()
            } else {
                format!("{} to resume this node.", self.sources.way_back(stem)).into()
            };
            entry.rejected = Some(Rejected {
                trace,
                runnable,
                placeholder: true,
            });
            self.entries.insert(key, Arc::new(entry));
        }
        Ok(())
    }

    pub fn take(&mut self, doc: &mut Document, kind: &str) -> Result<String, String> {
        let Some(own) = self.entries.get(kind).cloned() else {
            return Err(format!("Missing node {kind}"));
        };
        let Some(id) = nodes::id(&own.stem) else {
            return Ok(kind.to_owned());
        };
        let name = &own.metadata.name;
        let mut entries = self.entries.iter();
        if let Some((key, here)) = entries.find(|(_, here)| here.listed && here.stem == id) {
            if here.source != own.source {
                return Err(format!(
                    "This project has another {name}. To use this one, choose “Take from library” in the menu of the other."
                ));
            }
            return Ok(key.clone());
        }
        if own.rejected.is_some() {
            return Err(format!(
                "Its code has an error. Fix {name} in the library first."
            ));
        }
        let from = self.sources.path(&own.stem);
        let file = from.file_name().unwrap_or_default();
        let to = self.sources.project.root.join("nodes").join(file);
        let mut sources = self.sources.clone();
        Arc::make_mut(&mut sources.project)
            .nodes
            .insert(id.to_owned(), to);
        sources
            .save(id, None, Some(&own.source))
            .map_err(|e| format!("Could not copy {name} into the project. {e}"))?;
        let checks = Checks {
            entries: [(id.to_owned(), own.clone())].into(),
            ..Checks::new()
        };
        self.reload_checked(doc, sources, &checks)?;
        let mut entries = self.entries.iter();
        let copy = entries.find(|(_, entry)| entry.stem == id);
        copy.map(|(key, _)| key.clone())
            .ok_or_else(|| format!("Missing node {id}"))
    }

    pub fn fill(&mut self, doc: &mut Document, graph: &gemma::Graph) {
        for node in &graph.nodes {
            let mut entries = self.entries.values();
            if entries
                .any(|entry| entry.stem == node.kind && (entry.listed || entry.rejected.is_none()))
            {
                continue;
            }
            let own = nodes::stem(&node.kind);
            let mut entries = self.entries.iter();
            let own = entries.find(|(_, entry)| entry.stem == own);
            if let Some(own) = own.map(|(key, _)| key.clone()) {
                let _ = self.take(doc, &own);
            }
        }
    }

    pub fn bring(&mut self, doc: &mut Document, kind: &str) -> Result<String, String> {
        let kind = self.take(doc, kind)?;
        self.ensure(doc, &kind)?;
        Ok(kind)
    }

    pub fn ensure(&self, doc: &mut Document, kind: &str) -> Result<(), String> {
        if doc.live.metadata(kind).is_none() {
            let entry = self
                .entries
                .get(kind)
                .ok_or_else(|| format!("Missing node {kind}"))?;
            doc.live
                .register_signed_at(
                    kind,
                    entry.runnable(),
                    Some(&self.sources.path(&entry.stem)),
                    entry.signature.as_deref(),
                )
                .map_err(NodeKind::diagnostic)?;
        }
        Ok(())
    }

    pub fn check_changes(old: Option<&Sources>, new: &Sources) -> Checks {
        let mut checks = Checks {
            files: Some(Arc::new(new.clone())),
            ..Checks::new()
        };
        if old.is_some_and(|old| new.needs_restart(old)) {
            return checks;
        }
        if let Some(old) = old {
            checks.base = Some(old.project.clone());
            checks.invalidated = new.invalidated(old);
        }
        let mut stage = None;
        let prepared = new.nodes.iter().try_for_each(|(stem, source)| {
            if old.is_some_and(|old| {
                old.ui == new.ui && new.same_node(old, stem, &checks.invalidated)
            }) {
                return Ok(());
            }
            if stage.is_none() {
                stage = Some(new.engine()?);
            }
            let node = NodeKind::stage(stage.as_mut().unwrap(), new, stem, source)?;
            checks.entries.insert(stem.clone(), Arc::new(node));
            Ok(())
        });
        checks.error = prepared.err();
        checks
    }

    pub fn ui_only(&self, files: &Sources, checks: &Checks) -> bool {
        files.ui != self.sources.ui
            && files.same_code(&self.sources)
            && files.checked() == self.sources.checked()
            && files.project == self.sources.project
            && files.read_errors == self.sources.read_errors
            && !self.entries.values().any(|old| {
                old.rejected.is_some()
                    && checks
                        .get(&old.stem, &old.source)
                        .is_some_and(|next| next.rejected.is_none())
            })
    }

    pub fn prepare_ui(
        &self,
        doc: &mut Document,
        files: Sources,
        mut checks: Checks,
    ) -> impl FnOnce() -> Result<Result<Rebuilt, Checks>, String> + Send + use<> {
        let catalog = self.clone();
        let mut entries = self.entries.clone();
        let check = Self::check_instances(doc, &entries, &files.ui);
        move || {
            catalog.check_templates(&files, &checks, &mut entries)?;
            let shown = check()?;
            checks.looks += 1;
            if shown.late && checks.looks < LOOKS {
                sleep(PAUSE);
                checks.files = Some(Arc::new(files));
                return Ok(Err(checks));
            }
            shown.lost.map_or(Ok(()), Err)?;
            let port_cap = port_cap(&mut files.engine()?)?;
            Ok(Ok((entries, port_cap, shown.displays)))
        }
    }

    fn install_ui(
        &self,
        doc: &mut Document,
        files: &Sources,
        checks: &Checks,
        entries: &mut Library,
    ) -> Result<(), String> {
        self.check_templates(files, checks, entries)?;
        let mut lost = None;
        for _ in 0..LOOKS {
            let shown = Self::check_instances(doc, entries, &files.ui)()?;
            lost = shown.lost;
            if !shown.late {
                break;
            }
            sleep(PAUSE);
        }
        lost.map_or(Ok(()), Err)?;
        doc.live.install_ui(&files.ui).map_err(|e| e.to_string())
    }

    fn check_templates(
        &self,
        files: &Sources,
        checks: &Checks,
        entries: &mut Library,
    ) -> Result<(), String> {
        if let Some(error) = &checks.error {
            return Err(error.clone());
        }
        let mut stage = None;
        for (kind, old) in entries.iter_mut() {
            if !self.entries.contains_key(kind) {
                continue;
            }
            let candidate;
            let t = if let Some(t) = checks.get(&old.stem, old.runnable()) {
                t
            } else {
                if stage.is_none() {
                    stage = Some(files.engine()?);
                }
                candidate =
                    NodeKind::stage(stage.as_mut().unwrap(), files, &old.stem, old.runnable())?;
                &candidate
            };
            if let Some(rejection) = &t.rejected {
                return Err(format!("{}: {}", old.metadata.name, rejection.trace));
            }
            let old = Arc::make_mut(old);
            old.interface = t.interface.clone();
            old.display = t.display.clone();
        }
        Ok(())
    }

    fn check_instances(
        doc: &mut Document,
        entries: &Library,
        source: &str,
    ) -> impl FnOnce() -> Result<Shown, String> + Send + use<> {
        let nodes = doc.graph.nodes.iter();
        let names: BTreeMap<_, _> = nodes
            .filter_map(|node| {
                let name = entries.get(&node.kind)?.metadata.name.clone();
                Some((node.id.clone(), name))
            })
            .collect();
        let ids: Vec<_> = names.keys().cloned().collect();
        let check = doc.live.check_ui(&ids, source);
        move || {
            let ([old, new], late) = check.map_err(|e| e.to_string())?;
            let current = old.displays;
            let next = new.displays;
            let lost = current.keys().find(|id| !next.contains_key(*id));
            let lost = lost.map(|id| format!("{}: its face is never ready.", names[id]));
            let mut ready = BTreeMap::new();
            for (id, raw) in next {
                let display: Display =
                    serde_json::from_value(raw).unwrap_or_else(|e| Display::failed(&e));
                if let Some(error) = &display.error
                    && let Some(old) = current.get(&id)
                    && serde_json::from_value::<Display>(old.clone())
                        .is_ok_and(|old| old.error.is_none())
                {
                    return Err(format!("{}: {error}", names[&id]));
                }
                ready.insert(id, Arc::new(display));
            }
            Ok(Shown {
                displays: ready,
                late,
                lost,
            })
        }
    }

    #[cfg(test)]
    pub fn reload(&mut self, doc: &mut Document, files: Sources) -> Result<(), String> {
        self.reload_checked(doc, files, &Checks::new())
    }

    pub fn reload_checked(
        &mut self,
        doc: &mut Document,
        files: Sources,
        checks: &Checks,
    ) -> Result<(), String> {
        let invalidated = if checks.prepared_for(&self.sources) {
            checks.invalidated.clone()
        } else {
            files.invalidated(&self.sources)
        };
        if let Some(error) = &checks.error {
            return Err(error.clone());
        }
        let mixed = files.ui != self.sources.ui;
        let mut stage = None;
        let mut entries = Library::new();
        let mut changes = BTreeMap::new();
        let mut by_stem = BTreeMap::<_, Vec<_>>::new();
        for (key, entry) in &self.entries {
            by_stem
                .entry(entry.stem.clone())
                .or_default()
                .push(key.clone());
        }
        for stem in files.nodes.keys() {
            by_stem.entry(stem.clone()).or_default();
        }

        for (stem, keys) in by_stem {
            let old = keys
                .iter()
                .find(|key| self.entries[*key].listed)
                .or(keys.first())
                .cloned();
            let stem = stem.as_str();
            let listed = files.nodes.contains_key(stem);
            if !listed && !doc.graph.nodes.iter().any(|n| keys.contains(&n.kind)) {
                continue;
            }
            let source = files
                .nodes
                .get(stem)
                .map(String::as_str)
                .unwrap_or_else(|| &self.entries[old.as_ref().unwrap()].source);
            let read_error = files.read_errors.get(stem);
            let (key, mut definition) = if read_error == self.sources.read_errors.get(stem)
                && (!listed || files.same_node(&self.sources, stem, &invalidated))
                && let Some(key) = &old
                && self.entries[key].source.as_ref() == source
                && !(mixed && self.entries[key].rejected.is_some())
            {
                (key.clone(), self.entries[key].clone())
            } else {
                let mut t = if let Some(t) = checks.get(stem, source) {
                    t.clone()
                } else {
                    if stage.is_none() {
                        stage = Some(files.engine()?);
                    }
                    NodeKind::stage(stage.as_mut().unwrap(), &files, stem, source)?
                }
                .with_file(stem, &files);
                t.accepted(&files)?;
                let key = if let Some(failed) = &t.rejected
                    && let Some(previous) = &old
                {
                    let trace = failed.trace.to_string();
                    t = (*self.entries[previous]).clone();
                    t.reject(source, trace);
                    previous.clone()
                } else {
                    self.next_kind(doc)
                };
                (key, Arc::new(t))
            };
            for old in keys {
                if old != key {
                    changes.insert(old, key.clone());
                }
            }
            if definition.listed != listed {
                Arc::make_mut(&mut definition).listed = listed;
            }
            entries.insert(key, definition);
        }

        if !invalidated.is_empty()
            && !entries
                .values()
                .any(|entry| entry.rejected.is_none() && !files.ships(&entry.stem))
        {
            for (key, entry) in &entries {
                if let Some(error) = &entry.rejected
                    && self
                        .entries
                        .get(key)
                        .is_some_and(|old| !old.rejected.as_ref().is_some_and(|r| r.placeholder))
                    && files.checked().signature(&files.path(&entry.stem)).is_ok()
                {
                    return Err(error.trace.to_string());
                }
            }
        }
        if mixed {
            self.install_ui(doc, &files, checks, &mut entries)?;
        }
        if !invalidated.is_empty() {
            doc.live
                .reload_imports(invalidated.iter().collect())
                .map_err(|e| e.to_string())?;
        }
        if let Err(error) = self.switch_kinds(doc, &mut entries, changes, &files, &checks.held) {
            if mixed {
                doc.live
                    .install_ui(&self.sources.ui)
                    .map_err(|e| e.to_string())?;
            }
            return Err(error);
        }
        if mixed {
            self.port_cap = port_cap(&mut doc.live)?;
        }
        self.sources = files;
        self.entries = entries;
        self.prune(doc);
        Ok(())
    }

    fn switch_kinds(
        &self,
        doc: &mut Document,
        entries: &mut Library,
        mut changes: BTreeMap<String, String>,
        files: &Sources,
        held: &HashSet<String>,
    ) -> Result<(), String> {
        loop {
            let mut graph = doc.graph.clone();
            let mut changed = false;
            for node in &mut graph.nodes {
                if let Some(new) = changes.get(&node.kind) {
                    if held.contains(&node.id) {
                        let mut old = (*self.entries[&node.kind]).clone();
                        old.listed = false;
                        entries.insert(node.kind.clone(), Arc::new(old));
                        continue;
                    }
                    changed = true;
                    node.kind.clone_from(new);
                }
                if doc.live.metadata(&node.kind).is_none() {
                    let entry = &entries[&node.kind];
                    doc.live
                        .register_signed_at(
                            &node.kind,
                            entry.runnable(),
                            Some(&files.path(&entry.stem)),
                            entry.signature.as_deref(),
                        )
                        .map_err(NodeKind::diagnostic)?;
                }
            }
            if !changed {
                break;
            }
            match doc.recode(&graph) {
                Ok(()) => break,
                Err(gemma::Error::Resolve { id, kind, message }) => {
                    let shared = self.sources.ui != files.ui || files.doubtful();
                    let mut nodes = doc.graph.nodes.iter();
                    let node =
                        nodes.find(|node| node.id == id && changes.get(&node.kind) == Some(&kind));
                    let Some(node) = node.filter(|_| !shared) else {
                        let error = gemma::Error::Resolve { id, kind, message };
                        return Err(doc.failure(error).into());
                    };
                    let old = &node.kind;
                    changes.remove(old);
                    let failed = &entries[&kind];
                    let mut previous = (*self.entries[old]).clone();
                    previous.reject(&failed.source, message);
                    let shared = changes.values().any(|other| other == &kind)
                        || doc.graph.nodes.iter().any(|node| node.kind == kind);
                    previous.listed = failed.listed && !shared;
                    if !shared {
                        entries.remove(&kind);
                    }
                    entries.insert(old.clone(), Arc::new(previous));
                }
                Err(error) => return Err(doc.refuse(error, &graph).into()),
            }
        }
        Ok(())
    }

    fn next_kind(&mut self, doc: &Document) -> String {
        loop {
            self.revision += 1;
            let key = format!("node-{}", self.revision);
            if !self.entries.contains_key(&key) && doc.live.metadata(&key).is_none() {
                return key;
            }
        }
    }

    fn new_stem(&self, name: &str, prefix: &str) -> String {
        let slug = name
            .split(|c: char| !c.is_alphanumeric())
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("-")
            .to_lowercase();
        let slug = if slug.is_empty() { "node" } else { &slug };
        let there = |stem: &str| {
            let path = self.sources.path(stem);
            let mut scripts = SCRIPTS.iter();
            scripts.any(|ending| path.with_extension(ending).exists())
        };
        let mut stem = format!("{prefix}{slug}");
        let mut suffix = 2;
        while self
            .entries
            .values()
            .any(|t| nodes::id(&t.stem).unwrap_or(&t.stem) == stem)
            || there(&stem)
        {
            stem = format!("{prefix}{slug}-{suffix}");
            suffix += 1;
        }
        stem
    }

    pub fn prune(&mut self, doc: &Document) {
        self.entries
            .retain(|kind, entry| entry.listed || doc.graph.nodes.iter().any(|n| n.kind == *kind));
    }

    fn save_module(
        &self,
        doc: &mut Document,
        path: &Path,
        expected: Option<&str>,
        source: &str,
    ) -> Result<(), String> {
        let mut stage = doc
            .live
            .validation(Some((path, source)))
            .map_err(|e| e.to_string())?;
        let shared = self.sources.has_shipped(path);
        let checked = self.sources.check(None, Some((path, source)));
        for (key, entry) in &self.entries {
            let apart = !shared && self.sources.ships(&entry.stem);
            if apart && !doc.graph.nodes.iter().any(|node| node.kind == *key) {
                continue;
            }
            let origin = self.sources.path(&entry.stem);
            let signature = if entry.rejected.is_some() {
                entry.signature.clone()
            } else {
                checked.signature(&origin)?
            };
            stage
                .register_signed_at(key, entry.runnable(), Some(&origin), signature.as_deref())
                .map_err(NodeKind::diagnostic)?;
            if !apart && entry.rejected.is_none() {
                NodeKind::resolve(&mut stage, key, entry.runnable())
                    .map_err(|e| format!("{}: {e}", entry.metadata.name))?;
            }
        }
        Document::new(stage).fit(&doc.graph)?;
        checked.verify()?;
        let done = super::packages::write(path, expected, Some(source));
        doc.note = done.map_err(could_not_save)?.beside.map(Note::from);
        Ok(())
    }

    pub fn trash(&mut self, doc: &mut Document, kind: &str) -> Result<(), String> {
        let entry = self.entries.get(kind).filter(|entry| entry.listed);
        let entry = entry.ok_or(NODE_GONE)?;
        if entry.used_by(&doc.graph, kind) {
            return Err(IN_USE.into());
        }
        let stem = &entry.stem;
        let known = !self.sources.read_errors.contains_key(stem);
        let mut done = self
            .sources
            .save(stem, known.then_some(&*entry.source), None)
            .map_err(|error| error.to_string())?;
        let mut note = Note::in_trash(&entry.metadata.name, done.trashed.take());
        note.text = done.tell(note.text);
        doc.note = Some(note);
        self.entries.remove(kind);
        Ok(())
    }

    pub fn apply(
        &mut self,
        doc: &mut Document,
        dest: Destination,
        source: String,
    ) -> Result<Option<Rewrite>, String> {
        self.publish(doc, dest, source, None)
    }

    pub(super) fn publish(
        &mut self,
        doc: &mut Document,
        dest: Destination,
        source: String,
        place: Option<Placement<'_>>,
    ) -> Result<Option<Rewrite>, String> {
        use Destination::*;
        let old = match &dest {
            File { expected, .. } => expected.clone(),
            _ => None,
        };
        let rewrite = |path: PathBuf, dest| Rewrite {
            path,
            dest,
            old: old.clone(),
            new: Some(source.as_str().into()),
        };
        let prefix = match &dest {
            NewIn(name) => {
                super::packages::owner_dir(&self.sources.project, name)?;
                format!("{name}#")
            }
            _ => String::new(),
        };
        let (previous, expected) = match &dest {
            File { path, expected } => {
                let expected = expected.as_deref();
                let node = node_at(&self.entries, &self.sources.project, path);
                let Some((kind, entry)) = node else {
                    self.save_module(doc, path, expected, &source)?;
                    return Ok(Some(rewrite(path.clone(), dest)));
                };
                if !self.sources.writable(&entry.stem) {
                    return Err("Make a copy of this package to edit it.".into());
                }
                (Some(kind.clone()), expected)
            }
            Text(target) => {
                let values = Values::from([(target.key.clone(), source.into())]);
                let before = doc.graph.clone();
                doc.set(&target.node, values)?;
                let interrupt = doc.live.interrupt_handle();
                if interrupt.finish(|| ()).is_none() {
                    interrupt.resume();
                    doc.commit(before)?;
                    return Err("Changing the text was stopped.".into());
                }
                return Ok(None);
            }
            New | NewIn(_) => (None, None),
        };
        let previous = previous.as_ref();

        let kind = self.next_kind(doc);
        let draft = format!("{prefix}draft");
        let path = previous.map_or_else(
            || self.sources.path(&draft),
            |old| self.sources.path(&self.entries[old].stem),
        );
        let mut checked = self.sources.check(Some((&path, &source)), None);
        let mut signature = checked.signature(&path)?;
        let mut definition = {
            let mut stage = doc.live.validation(None).map_err(|e| e.to_string())?;
            stage
                .register_signed_at(&kind, &source, Some(&path), signature.as_deref())
                .map_err(NodeKind::diagnostic)?;
            NodeKind::resolve(&mut stage, &kind, &source)?
        };
        if let Some(old) = previous
            && nodes::id(&self.entries[old].stem).is_some()
        {
            let own = Own {
                id: self.entries[old].stem.clone(),
                name: definition.metadata.name.clone(),
                path: path.clone(),
                source: source.as_str().into(),
            };
            own.check(&self.sources.project)?;
        }
        checked.verify()?;
        let mut rollback = None;
        if let Some(old) = previous
            && doc.graph.nodes.iter().any(|node| node.kind == *old)
        {
            doc.live
                .register_signed_at(&kind, &source, Some(&path), signature.as_deref())
                .map_err(NodeKind::diagnostic)?;
            definition = NodeKind::resolve(&mut doc.live, &kind, &source)?;
            let original = doc.graph.clone();
            let mut graph = doc.graph.clone();
            for node in graph.nodes.iter_mut().filter(|node| node.kind == *old) {
                node.kind.clone_from(&kind);
            }
            doc.recode(&graph)
                .map_err(|error| doc.refuse(error, &graph))?;
            rollback = Some(original);
        }
        let stem = match previous {
            Some(old) => self.entries[old].stem.clone(),
            None if definition.metadata.name_is_default => self.new_stem(&kind, &prefix),
            None => self.new_stem(&definition.metadata.name, &prefix),
        };
        let final_path = self.sources.path(&stem);
        if path != final_path {
            checked = self.sources.check(Some((&final_path, &source)), None);
            signature = checked.signature(&final_path)?;
            let mut stage = doc.live.validation(None).map_err(|e| e.to_string())?;
            stage
                .register_signed_at(&kind, &source, Some(&final_path), signature.as_deref())
                .map_err(NodeKind::diagnostic)?;
            definition = NodeKind::resolve(&mut stage, &kind, &source)?;
            checked.verify()?;
        }
        let mut added = None;
        if let Some(place) = place {
            doc.live
                .register_signed_at(&kind, &source, Some(&final_path), signature.as_deref())
                .map_err(NodeKind::diagnostic)?;
            rollback = Some(doc.graph.clone());
            let id = doc.add_to(place.group, &kind)?;
            added = Some((place, id));
        }
        definition.signature = signature;
        let definition = definition.with_file(&stem, &self.sources);
        let interrupt = doc.live.interrupt_handle();
        let saved =
            interrupt.finish(|| self.sources.save(&definition.stem, expected, Some(&source)));
        let Some(saved) = saved else {
            if let Some(graph) = rollback {
                interrupt.resume();
                doc.commit(graph)?;
            }
            return Err("Saving the file was stopped.".into());
        };
        match saved {
            Ok(done) => doc.note = done.beside.map(Note::from),
            Err(error) => {
                if let Some(graph) = rollback {
                    doc.commit(graph)?;
                }
                return Err(could_not_save(error));
            }
        }
        if let Some(old) = previous {
            self.entries.remove(old);
        }
        if let Some((place, id)) = added {
            *place.added = Some(id);
        }
        let path = self.sources.path(&definition.stem);
        self.entries.insert(kind, Arc::new(definition));
        self.prune(doc);
        Ok(Some(rewrite(path, dest)))
    }

    pub fn rewrite(&mut self, doc: &mut Document, code: Rewrite) -> Result<Rewrite, String> {
        let name = code.path.file_name().unwrap_or_default().to_string_lossy();
        let found = std::fs::read_to_string(&code.path).ok();
        if found.as_deref() != code.old.as_deref() {
            return Err(format!(
                "{name} was changed outside Gemma, so its code stays as it is."
            ));
        }
        let unchanged = |error: String| format!("The code of {name} stays as it is. {error}");
        let Some(source) = &code.new else {
            let node = node_at(&self.entries, &self.sources.project, &code.path);
            if let Some(kind) = node.map(|(kind, _)| kind.clone()) {
                self.trash(doc, &kind).map_err(unchanged)?;
                doc.note.iter_mut().for_each(|note| note.trashed = None);
            } else {
                super::packages::write(&code.path, code.old.as_deref(), None)
                    .map_err(|error| unchanged(error.to_string()))?;
            }
            return Ok(code);
        };
        let dest = match (&code.dest, &code.old) {
            (dest @ (Destination::New | Destination::NewIn(_)), None) => dest.clone(),
            _ => Destination::File {
                path: code.path.clone(),
                expected: code.old.clone(),
            },
        };
        let done = self.apply(doc, dest, source.to_string());
        let done = done.map_err(unchanged)?;
        Ok(Rewrite {
            dest: code.dest,
            ..done.expect("a file")
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shown::look;
    use std::fs;

    #[test]
    fn the_first_layout_has_a_seat_for_an_input_missing_from_the_sample() {
        let graph: gemma::Graph = serde_json::from_str(
            r#"{"nodes":{"a":{"kind":"n"},"b":{"kind":"n","inputs":{"extra":"a.out"}}}}"#,
        )
        .unwrap();
        let mut kind = NodeKind::unread("n", None);
        kind.interface
            .inputs
            .insert("extra".into(), gemma::Shape::Any);
        kind.interface.vacant.insert("extra".into());
        let kinds = Kinds {
            library: Library::from([("n".into(), kind.into())]),
            port_cap: Default::default(),
            project: Default::default(),
            cards: None,
        };
        let specs = kinds.interfaces(&graph);
        let layout = crate::editor::CardLayout::new(&specs["b"], None);
        assert!(layout.ports.seat(true, 0).is_some());
    }

    #[test]
    fn automatic_connections_follow_the_fresh_and_current_face() {
        use crate::editor::{WireSource, plugs::Want};
        use serde_json::json;
        let mut engine = gemma::Engine::new().unwrap();
        let number = json!({"kind":{"type":"number"}});
        let signature = serde_json::from_value(json!({
            "args": {}, "fields": {"flip":{"kind":{"type":"boolean"},"initialized":true}},
            "slots":{}, "variables": [], "execute":"sync", "inputs":{"feedback":number, "hidden":number},
            "outputs":{"a":number,"b":number}
        }))
        .unwrap();
        let source = r#"import { plate } from "@gemma/ui";
            export default class {
                flip = false;
                execute() { return {a:1, b:2}; }
                display() { return plate().hide("hidden").hide(this.flip ? "b" : "a"); }
            }"#;
        engine
            .register_signed_at("meter", source, None, Some(&signature))
            .unwrap();
        let graph = serde_json::from_value(json!({"nodes":{"x":{"kind":"meter"}}})).unwrap();
        let mut doc = Document::new(engine.live(&graph).unwrap());
        doc.graph = graph;
        let end = gemma::Endpoint {
            node: "x".into(),
            port: "feedback".into(),
        };
        let wire = WireSource::EmptyInput(end.clone());
        let want = Want::of(&wire, doc.live.interfaces()).unwrap();
        let fresh = Page::ask(&mut doc.live, "meter")
            .unwrap()
            .node(source)
            .unwrap();
        let choices = want.seats(&fresh.interface);
        assert_eq!(
            choices.iter().map(|(_, key)| *key).collect::<Vec<_>>(),
            ["b"]
        );
        assert_eq!(doc.plug(&wire, "x", &[]).unwrap().from.port, "b");
        doc.set("x", Values::from([("flip".into(), json!(true))]))
            .unwrap();
        assert_eq!(doc.graph.connections[0].from.port, "b");
        doc.disconnect(&end, true).unwrap();
        assert_eq!(doc.plug(&wire, "x", &[]).unwrap().from.port, "a");
        let x = doc.swap("x", "meter").unwrap();
        assert_eq!(doc.graph.connections[0].from.port, "b");
        doc.disconnect(&doc.graph.connections[0].to.clone(), true)
            .unwrap();
        let y = doc.add("meter").unwrap();
        let group = doc.group(&[x, y], &[], 0).unwrap();
        let group = doc.graph.group(&group).unwrap();
        assert_eq!(group.inputs, ["Feedback", "Feedback 2"]);
        assert_eq!(group.outputs, ["B", "B 2"]);
    }

    impl Sources {
        fn sample(&mut self, stem: String, code: String) {
            self.update_node(&stem, self.path(&stem), Some(code));
        }
    }

    #[test]
    fn a_remembered_node_keeps_its_generic_ports() {
        let files = Paths::local().read().unwrap();
        let mut live = files.engine().unwrap();
        let either = "export default class { static test = 'in value?:T; out value:T'; execute(row) { return row; } }";
        use crate::fixture::Fixture;
        live.fixture("either", either).unwrap();
        let page = Page::ask(&mut live, "either").unwrap();
        let kept = serde_json::to_string(&page).unwrap();
        let kept: Page = serde_json::from_str(&kept).unwrap();
        let kept = kept.node(either).unwrap();
        assert_eq!(kept.interface.signature.variables.len(), 1);
        assert_eq!(
            kept.signature,
            Some(page.node(either).unwrap().interface.signature)
        );
    }

    #[test]
    fn the_toolkit_and_a_node_can_change_a_name_in_the_same_save() {
        let (_folder, paths) = Paths::bare();
        let files = paths.read().unwrap();
        let version = |name: &str, max: u32| {
            let mut next = files.clone();
            next.ui += &format!(
                "numberProfiles.default = {{ ...numberProfiles.default, format: n => ({{ text: '{name} ' + n }}) }};"
            );
            next.sample(
                "meter".into(),
                format!(
                    r#"
                import {{ words }} from "@gemma/ui";
                export default class {{
                    count = 0;
                    static test = 'fields count:number(,{max},1); in count';
                    display({{ count }}) {{ return gp.text(words(count)); }}
                }}
            "#
                ),
            );
            std::fs::write(next.path("meter"), &next.nodes["meter"]).unwrap();
            next
        };
        let (mut doc, mut catalog) = Catalog::open(version("First", 4)).unwrap();
        catalog.ensure(&mut doc, "meter").unwrap();
        let id = doc.add("meter").unwrap();
        doc.set(&id, Values::from([("count".into(), 3.into())]))
            .unwrap();
        let label = |doc: &mut Document| {
            look(&mut doc.live, std::slice::from_ref(&id), None).displays[&id]["card"]["root"]
                ["text"]
                .clone()
        };
        assert_eq!(label(&mut doc), "First 3");
        let renamed = version("Renamed", 5);
        let checks = Catalog::check_changes(Some(&catalog.sources), &renamed);
        catalog.reload_checked(&mut doc, renamed, &checks).unwrap();
        assert_eq!(label(&mut doc), "Renamed 3");
        catalog.reload(&mut doc, version("Strict", 1)).unwrap();
        assert_eq!(label(&mut doc), "Strict 1");
        catalog.reload(&mut doc, version("Fixed", 4)).unwrap();
        assert_eq!(label(&mut doc), "Fixed 3");
    }

    fn file(catalog: &Catalog, kind: &str) -> Destination {
        Destination::of(&catalog.entries[kind], &catalog.sources.project)
    }

    fn node_kind<'a>(doc: &'a Document, id: &str) -> &'a str {
        &doc.graph.nodes.iter().find(|n| n.id == id).unwrap().kind
    }

    fn with_starter(sources: Sources) -> (Document, Catalog) {
        let (mut doc, mut catalog) = Catalog::open(sources).unwrap();
        crate::editor::workspace::Workspace::bare()
            .apply(&mut doc, &mut catalog)
            .unwrap();
        (doc, catalog)
    }

    #[test]
    fn a_helper_edit_reaches_indirect_importers_and_leaves_other_instances_running() {
        let (_folder, paths) = Paths::bare();
        fs::write(
            paths.root.join("tsconfig.json"),
            r#"{"compilerOptions":{"paths":{"amount":["./amount.ts"]},"allowImportingTsExtensions":true}}"#,
        )
        .unwrap();
        let helper = paths.root.join("amount.ts");
        fs::write(&helper, "export const amount: number = 2;").unwrap();
        fs::write(
            paths.root.join("indirect.ts"),
            "export { amount } from 'amount';",
        )
        .unwrap();
        fs::write(
            paths.root.join("nodes/reader.ts"),
            "import { amount } from '../indirect.ts';
            export default class Reader { execute() { return { amount }; } }",
        )
        .unwrap();
        fs::write(
            paths.root.join("nodes/other.ts"),
            "let calls = 0;
            export default class Other { execute() { return { calls: ++calls }; } }",
        )
        .unwrap();
        let (mut doc, mut catalog) = Catalog::open(paths.read().unwrap()).unwrap();
        let ids = ["reader", "other"].map(|kind| {
            catalog.ensure(&mut doc, kind).unwrap();
            doc.add(kind).unwrap()
        });
        doc.live.refresh(&ids).unwrap();
        assert_eq!(doc.live.results()[&ids[0]]["amount"], 2);
        let original = node_kind(&doc, &ids[1]).to_owned();
        fs::write(&helper, "export const amount: number = 5;").unwrap();
        let files = paths.read_again(&catalog.sources).unwrap();
        let checks = Catalog::check_changes(Some(&catalog.sources), &files);
        catalog.reload_checked(&mut doc, files, &checks).unwrap();
        doc.live.refresh(&ids).unwrap();
        assert_eq!(doc.live.results()[&ids[0]]["amount"], 5);
        assert_eq!(node_kind(&doc, &ids[1]), original);
        assert_eq!(doc.live.results()[&ids[1]]["calls"], 1);
    }

    #[test]
    fn a_type_error_keeps_the_last_working_ports_until_the_import_is_fixed() {
        let (_folder, paths) = Paths::bare();
        let file = paths.root.join("nodes/own.ts");
        let dependency = paths.root.join("row.ts");
        let helper = paths.root.join("helper.ts");
        fs::write(&helper, "export const n: number = 1;").unwrap();
        fs::write(
            paths.root.join("nodes/other.ts"),
            r#"import { n } from "../helper.ts";
            export default class Other {
                execute() { return { n }; }
            }"#,
        )
        .unwrap();
        let source = r#"import type { Row } from "../row.ts";
            export default class Own {
                execute({ value }: Row) { return { first: value, status: "started" }; }
            }"#;
        fs::write(&file, source).unwrap();
        fs::write(&dependency, "export type Row = { value?: number };").unwrap();
        let (mut doc, mut catalog) = Catalog::open(paths.read().unwrap()).unwrap();
        let initial = &catalog.entries["own"];
        assert!(
            initial.rejected.is_none(),
            "{:?}",
            initial.rejected.as_ref().map(|e| &e.trace)
        );
        assert!(initial.interface.outputs.contains_key("first"));
        catalog.ensure(&mut doc, "own").unwrap();
        let id = doc.add("own").unwrap();
        catalog.ensure(&mut doc, "other").unwrap();
        let other = doc.add("other").unwrap();
        let reading = |doc: &mut Document| {
            doc.live.refresh(std::slice::from_ref(&other)).unwrap();
            doc.live.results()[&other]["n"].clone()
        };
        let running = |doc: &mut Document| {
            doc.live.step().unwrap();
            doc.live.refresh(std::slice::from_ref(&id)).unwrap();
            doc.live.results()[&id]["status"].clone()
        };
        assert_eq!(running(&mut doc), serde_json::json!("started"));
        assert_eq!(reading(&mut doc), serde_json::json!(1));
        fs::write(&dependency, "export type Row = { value: Missing };").unwrap();
        fs::write(&helper, "export const n: number = 2;").unwrap();
        let broken = paths.read_again(&catalog.sources).unwrap();
        assert!(broken.invalidated(&catalog.sources).contains(&helper));
        catalog.reload(&mut doc, broken).unwrap();
        assert_eq!(reading(&mut doc), serde_json::json!(2));
        let rejected = &catalog.entries["own"];
        assert!(
            rejected
                .rejected
                .as_ref()
                .unwrap()
                .trace
                .contains("row.ts:1:")
        );
        assert!(rejected.interface.outputs.contains_key("first"));
        assert_eq!(running(&mut doc), serde_json::json!("started"));
        fs::write(&dependency, "export type Row = { value?: string };").unwrap();
        let fixed = paths.read_again(&catalog.sources).unwrap();
        catalog.reload(&mut doc, fixed).unwrap();
        let entry = catalog
            .entries
            .values()
            .find(|entry| entry.stem == "own")
            .unwrap();
        assert!(entry.rejected.is_none());
        assert_eq!(entry.interface.outputs["first"], gemma::Shape::String);
        let edit = Destination::of(entry, &catalog.sources.project);
        catalog
            .apply(
                &mut doc,
                edit,
                source
                    .replace("first", "second")
                    .replace("started", "repaired"),
            )
            .unwrap();
        assert_eq!(running(&mut doc), serde_json::json!("repaired"));
        assert_eq!(
            doc.live.interfaces()[&id].outputs["second"],
            gemma::Shape::String
        );
    }

    #[test]
    fn invalid_files_do_not_reject_working_nodes() {
        let (_folder, paths) = Paths::fixture();
        let mut files = paths.read().unwrap();
        files.sample("repeat".into(), "export default class {".into());
        files.sample(
            "broken".into(),
            r#"export default class {
                static meta = { name: "Bad display" };
                file = "";
                static test = 'fields file:address(.txt); in file; out places:record(x:number)[]';
                display() { missing(); }
            }"#
            .into(),
        );
        let (mut doc, mut catalog) = Catalog::open(files).unwrap();
        let mut scene = crate::editor::workspace::Workspace::bare();
        scene.graph.nodes.push(gemma::Node::new("a", "broken"));
        scene.apply(&mut doc, &mut catalog).unwrap();
        let broken = &catalog.entries["broken"];
        let trace = broken.display.error.as_ref().unwrap();
        assert!(
            trace.contains("missing") && trace.contains("at display"),
            "{trace}"
        );
        assert_eq!(broken.metadata.name, "Bad display");
        let ports = &doc.live.interfaces()["a"];
        assert_eq!(ports.inputs["file"], gemma::Shape::Address);
        assert!(ports.outputs.contains_key("places"));
        assert!(catalog.entries["repeat"].rejected.is_some());
        assert!(catalog.entries["color"].rejected.is_none());
        assert_eq!(doc.graph.connections.len(), 2);
    }

    #[test]
    fn a_missing_node_keeps_args_and_values_without_guessing_their_type() {
        use crate::editor::workspace::Workspace;
        let (_folder, paths) = Paths::fixture();
        let (mut doc, mut catalog) = with_starter(paths.read().unwrap());
        let node = serde_json::json!({"kind":"missing", "args":{"scale":3}, "values":{"transmits":"channel:Signal%3F"}});
        let file = serde_json::json!({"nodes":{"a":node}}).to_string();
        let file = Workspace::parse(file.as_bytes()).unwrap();
        file.apply(&mut doc, &mut catalog).unwrap();
        assert_eq!(doc.graph.nodes[0].args["scale"], 3);
        assert_eq!(doc.graph.nodes[0].config["transmits"], "channel:Signal%3F");
        assert!(doc.live.interfaces()["a"].channels.is_empty());
    }

    #[test]
    fn a_new_node_gets_a_free_id_beside_the_largest_number() {
        use crate::editor::workspace::Workspace;
        let (_folder, paths) = Paths::fixture();
        let (mut doc, mut catalog) = with_starter(paths.read().unwrap());
        let ids = [
            "a-18446744073709551615",
            "a-4294967295",
            "number-4294967296",
        ];
        let nodes: serde_json::Map<_, _> = ids
            .map(|id| (id.to_owned(), serde_json::json!({"kind":"number"})))
            .into_iter()
            .collect();
        let file = serde_json::json!({"nodes":nodes}).to_string();
        let file = Workspace::parse(file.as_bytes()).unwrap();
        file.apply(&mut doc, &mut catalog).unwrap();
        for _ in 0..2 {
            doc.add("number").unwrap();
        }
        assert_eq!(doc.graph.nodes.len(), 5);
    }

    #[test]
    fn unused_failure_is_inert_then_gives_no_value_until_repaired() {
        let (_folder, paths) = Paths::fixture();
        let (mut doc, mut catalog) = with_starter(paths.read().unwrap());
        let mut files = catalog.sources.clone();
        files.sample(
            "broken".into(),
            r#"
            throw new Error("missing data");
            export default class {
                static test = 'out foo:number bar:string';
                execute() { return { foo: 8, bar: "wrong" }; }
            }
        "#
            .into(),
        );
        catalog.reload(&mut doc, files.clone()).unwrap();
        let (key, entry) = catalog
            .entries
            .iter()
            .find(|(_, t)| t.stem == "broken")
            .unwrap();
        let rejected = entry.rejected.as_ref().unwrap();
        assert!(rejected.placeholder);
        assert!(rejected.trace.contains("missing data"));
        assert!(doc.live.metadata(key).is_none());
        catalog.ensure(&mut doc, key).unwrap();
        let id = doc.add(key).unwrap();
        let ids = [id.clone(), "mix-3".into()];
        doc.live.refresh(&ids).unwrap();
        assert!(doc.live.results()[&id].is_empty());
        assert_eq!(doc.live.results()["mix-3"]["mixed"][0], 0.6);
        files.sample(
            "broken".into(),
            r#"export default class {
            static test = 'out foo:number bar:string';
            execute() { return { foo: 9, bar: "ok" }; }
        }"#
            .into(),
        );
        catalog.reload(&mut doc, files).unwrap();
        doc.live.refresh(&ids).unwrap();
        assert_eq!(doc.live.results()[&id]["foo"], serde_json::json!(9));
        assert!(catalog.entries[node_kind(&doc, &id)].rejected.is_none());
    }

    #[test]
    fn a_toolkit_is_tried_with_a_card_whose_places_nobody_has_read() {
        if std::env::var_os("GEMMA_NO_GRAPHICS").is_some() {
            return;
        }
        let (_folder, paths) = Paths::fixture();
        let mut files = paths.read().unwrap();
        let places = "
            import { computeColumns } from 'ROOT/libraries/graphics/pass.ts';
            import { words } from '@gemma/ui';
            const code = `@group(0) @binding(1) var<storage, read_write> position: array<f32>;
                @compute @workgroup_size(64) fn main(@builtin(global_invocation_id) id: vec3u) { position[id.x] = 1; }`;
            export default class {
                static test = 'out places:points(position:vector3)';
                execute() {
                    return { places: { length: 3, ...computeColumns({ code, groups: 1, columns: { position: 9 } }) } };
                }
                display(_, result) {
                    return gp.text(result?.places?.position?.[0] ? words(31) : '');
                }
            }";
        let places = places.replace("ROOT", env!("GEMMA_TEST_ROOT"));
        files.sample("places".into(), places);
        let (mut doc, mut catalog) = Catalog::open(files.clone()).unwrap();
        let (key, _) = catalog
            .entries
            .iter()
            .find(|(_, t)| t.stem == "places")
            .unwrap();
        let key = key.clone();
        catalog.ensure(&mut doc, &key).unwrap();
        doc.add(&key).unwrap();
        doc.live.step().unwrap();
        files.ui += "\n{ const plain = numberProfiles.default; numberProfiles.default = { ...plain, format(n, ...more) {
            if (n === 31) throw Error('no words'); return plain.format(n, ...more); } }; }";
        let refused = catalog.reload(&mut doc, files).unwrap_err();
        assert!(refused.contains("no words"), "{refused}");
    }

    #[test]
    fn an_input_value_that_new_code_refuses_waits_for_code_that_takes_it() {
        let (_folder, paths) = Paths::fixture();
        let (mut doc, mut catalog) = with_starter(paths.read().unwrap());
        let mut files = catalog.sources.clone();
        let original = files.nodes["color"].clone();
        let links = doc.graph.connections.clone();
        let changed = original
            .replace("hue:number", r#"hue:{"type":"choice","union":[{"type":"literal","literal":30},{"type":"literal","literal":120}]}"#)
            .replace("[...color, 1]", "[0, 1, 0, 1]");
        files.sample("color".into(), changed);
        let mix = files.nodes["mix"].replace(r#""Mix""#, r#""Blend""#);
        files.sample("mix".into(), mix);
        catalog.reload(&mut doc, files.clone()).unwrap();
        let ids = ["color-1".into(), "color-2".into()];
        doc.live.refresh(&ids).unwrap();
        for id in &ids {
            assert_eq!(
                doc.live.results()[id]["color"],
                serde_json::json!([0, 1, 0, 1])
            );
        }
        assert_eq!(node_kind(&doc, "color-1"), node_kind(&doc, "color-2"));
        assert!(catalog.entries.values().all(|t| t.rejected.is_none()));
        assert_eq!(
            catalog.entries[node_kind(&doc, "mix-3")].metadata.name,
            "Blend"
        );
        assert_eq!(doc.graph.connections, links);
        files.sample("color".into(), original);
        catalog.reload(&mut doc, files).unwrap();
        assert_eq!(doc.graph.connections, links);
        doc.live.refresh(&ids).unwrap();
        assert_eq!(doc.live.results()["color-1"]["color"][0], 1.);
        assert_eq!(doc.live.results()["color-2"]["color"][1], 0.6);
    }

    #[test]
    fn disk_reload_updates_all_nodes_and_checks_changed_wires_as_a_batch() {
        let (_folder, paths) = Paths::fixture();
        let (mut doc, mut catalog) = with_starter(paths.read().unwrap());
        let color = catalog.entries["color"].source.clone();
        let mut files = catalog.sources.clone();
        files.sample(
            "a".into(),
            "export default class { static test = 'args n:number; out x:number'; constructor(n = 2) { this.n = n; } execute() { return { x: this.n }; } }"
                .into(),
        );
        files.sample(
            "b".into(),
            "export default class { static test = 'in y:number'; }".into(),
        );
        catalog.reload(&mut doc, files.clone()).unwrap();
        let key = |name: &str| {
            catalog
                .entries
                .iter()
                .find(|(_, t)| t.stem == name)
                .unwrap()
                .0
                .clone()
        };
        for name in ["a", "b"] {
            catalog.ensure(&mut doc, &key(name)).unwrap();
        }
        let a = doc.add(&key("a")).unwrap();
        doc.set(&a, [("n".into(), 9.into())].into()).unwrap();
        let b = doc.add(&key("b")).unwrap();
        doc.connect(
            gemma::Endpoint {
                node: a.clone(),
                port: "x".into(),
            },
            gemma::Endpoint {
                node: b,
                port: "y".into(),
            },
        )
        .unwrap();
        let links = doc.graph.connections.clone();
        files.sample("color".into(), color.replace(r#""Color""#, r#""Updated""#));
        files.sample(
            "a".into(),
            "export default class { static test = 'fields n:number; out x:string'; n = 2; execute() { return { x: String(this.n) }; } }".into(),
        );
        files.sample(
            "b".into(),
            "export default class { static test = 'in y:string'; }".into(),
        );
        catalog.reload(&mut doc, files).unwrap();
        assert_eq!(node_kind(&doc, "color-1"), node_kind(&doc, "color-2"));
        assert_eq!(
            catalog.entries[node_kind(&doc, "color-2")].metadata.name,
            "Updated"
        );
        assert_eq!(links, doc.graph.connections);
        doc.live.refresh(std::slice::from_ref(&a)).unwrap();
        assert_eq!(doc.live.results()[&a]["x"], serde_json::json!("2"));
    }

    #[test]
    fn concurrent_saves_and_deletes_cannot_erase_external_changes() {
        let (_folder, paths) = Paths::fixture();
        let (mut doc, mut catalog) = with_starter(paths.read().unwrap());
        let path = catalog.sources.path("color");
        let external = catalog.sources.nodes["color"].replace(r#""Color""#, r#""External""#);
        fs::write(&path, &external).unwrap();
        let links = doc.graph.connections.clone();
        let err = catalog
            .apply(
                &mut doc,
                file(&catalog, "color"),
                "export default class {}".into(),
            )
            .unwrap_err();
        assert!(err.contains("just changed on disk"), "{err}");
        assert_eq!(node_kind(&doc, "color-1"), "color");
        assert_eq!(doc.graph.connections, links);
        doc.delete(&["color-1", "color-2"].map(str::to_owned).into())
            .unwrap();
        let err = catalog.trash(&mut doc, "color").unwrap_err();
        assert!(err.contains("just changed on disk"), "{err}");
        assert_eq!(fs::read_to_string(&path).unwrap(), external);
        assert!(catalog.entries["color"].listed);
        catalog.reload(&mut doc, paths.read().unwrap()).unwrap();
        let mut nodes = catalog.entries.values();
        assert!(nodes.any(|node| node.metadata.name == "External"));
    }

    #[test]
    fn saving_the_code_of_a_removed_node_brings_its_file_back() {
        let (_folder, paths) = Paths::fixture();
        let (mut doc, mut catalog) = with_starter(paths.read().unwrap());
        let path = catalog.sources.path("color");
        let source = catalog.sources.nodes["color"].replace(r#""Color""#, r#""Paint""#);
        fs::remove_file(&path).unwrap();
        let without = paths.read_again(&catalog.sources).unwrap();
        catalog.reload(&mut doc, without).unwrap();
        assert!(!catalog.entries["color"].listed);
        let expected = None;
        let dest = Destination::File { path, expected };
        catalog.apply(&mut doc, dest, source.clone()).unwrap();
        assert_eq!(paths.read().unwrap().nodes["color"], source);
        let node = &catalog.entries[node_kind(&doc, "color-1")];
        assert!(node.listed && node.metadata.name == "Paint");
    }

    #[test]
    fn only_unnamed_modules_take_their_file_name() {
        let folder = tempfile::tempdir_in("target").unwrap();
        let paths = Paths {
            root: folder.path().to_owned(),
        };
        let mut files = paths.read().unwrap();
        files
            .save(
                "custom",
                None,
                Some("export default class { static meta = { name: 'candidate' } }"),
            )
            .unwrap();
        let (mut doc, mut catalog) = Catalog::open(files).unwrap();
        assert_eq!(catalog.entries["custom"].metadata.name, "candidate");

        let mut kind = "custom".to_owned();
        for (source, expected) in [
            (
                "export default class { static meta = { name: 'placeholder' } }",
                "placeholder",
            ),
            (
                "export default class { static meta = { name: 'node-2' } }",
                "node-2",
            ),
            ("export default class {}", "custom"),
        ] {
            catalog.ensure(&mut doc, &kind).unwrap();
            let id = doc.add(&kind).unwrap();
            catalog
                .apply(&mut doc, file(&catalog, &kind), source.into())
                .unwrap();
            kind = node_kind(&doc, &id).to_owned();
            assert_eq!(catalog.entries[&kind].metadata.name, expected);
            let (_, reopened) = Catalog::open(paths.read().unwrap()).unwrap();
            assert_eq!(reopened.entries["custom"].metadata.name, expected);
        }
    }

    #[test]
    fn a_project_without_nodes_has_those_of_gemma_and_new_files_do_not_collide() {
        let folder = tempfile::tempdir_in("target").unwrap();
        let paths = Paths {
            root: folder.path().to_owned(),
        };
        let (mut doc, mut catalog) = Catalog::open(paths.read().unwrap()).unwrap();
        assert!(doc.graph.nodes.is_empty());
        let own = |catalog: &Catalog| {
            let mut stems = catalog.entries.values().map(|entry| entry.stem.as_str());
            assert!(stems.any(|stem| stem == "@gemma/basics#number"));
            let stems = catalog.entries.values().map(|entry| entry.stem.as_str());
            stems.filter(|stem| !stem.starts_with("@gemma/")).count()
        };
        assert_eq!(own(&catalog), 0);
        let source = "export default class { static meta = { name: '../Gain control' } }";
        for _ in 0..2 {
            catalog
                .apply(&mut doc, Destination::New, source.into())
                .unwrap();
        }
        assert_eq!(catalog.sources.nodes["gain-control"], source);
        assert_eq!(catalog.sources.nodes["gain-control-2"], source);
        let file = catalog.sources.path("outside");
        fs::write(&file, "export default class {}").unwrap();
        let source = "export default class { static meta = { name: 'Outside' } }";
        catalog
            .apply(&mut doc, Destination::New, source.into())
            .unwrap();
        assert_eq!(catalog.sources.nodes["outside-2"], source);
        assert_eq!(fs::read_to_string(file).unwrap(), "export default class {}");
        let (doc, catalog) = Catalog::open(paths.read().unwrap()).unwrap();
        assert!(doc.graph.nodes.is_empty());
        assert_eq!(own(&catalog), 4);
    }

    #[test]
    fn copying_each_library_source_preserves_its_icon_under_a_new_kind() {
        let (_, catalog) = Catalog::open(Paths::local().read().unwrap()).unwrap();
        let mut engine = gemma::Engine::new().unwrap();
        for (kind, definition) in &catalog.entries {
            let key = format!("copy-{kind}");
            engine
                .register_at(
                    &key,
                    definition.source.as_ref(),
                    Some(&catalog.sources.path(kind)),
                )
                .unwrap();
            let copy = engine.metadata(&key).unwrap();
            assert!(copy.icon.starts_with("<svg"), "{kind}");
            assert!(definition.source.contains(&copy.icon), "{kind}");
            let icon = crate::icons::node(&copy.icon, copy.accent).unwrap();
            assert_eq!(icon.as_bytes(0), definition.icon.as_bytes(0), "{kind}");
            let (pixels, _) = icon.as_bytes(0).unwrap().as_chunks::<4>();
            assert!(pixels.iter().any(|p| p[3] != 0), "{kind}");
            if kind == "@gemma/graphics#color" {
                for [r, g, b] in [[0xff, 0x76, 0x6e], [0x66, 0xc6, 0xff], [0xff, 0xca, 0x69]] {
                    assert!(pixels.contains(&[b, g, r, 255]));
                }
            }
        }
    }

    #[test]
    fn editing_a_kind_updates_existing_and_future_nodes_together() {
        let (_folder, paths) = Paths::fixture();
        let (mut doc, mut catalog) = with_starter(paths.read().unwrap());
        let original = catalog.entries["color"].source.clone();
        let links = doc.graph.connections.clone();
        let updated = original
            .replace(r#""Color""#, r#""Shared""#)
            .replace("[...color, 1]", "[0, 1, 0, 1]");
        catalog
            .apply(&mut doc, file(&catalog, "color"), updated.clone())
            .unwrap();
        let kind = node_kind(&doc, "color-1").to_string();
        assert_eq!(node_kind(&doc, "color-2"), kind);
        assert!(catalog.entries[&kind].listed);
        assert_eq!(catalog.entries[&kind].metadata.name, "Shared");
        assert_eq!(paths.read().unwrap().nodes["color"], updated);
        assert_eq!(doc.graph.connections, links);
        assert_eq!(doc.live.interfaces()["color-1"].config["hue"], 8);
        assert_eq!(doc.live.interfaces()["color-2"].config["hue"], 210);
        let third = doc.add(&kind).unwrap();
        doc.live.refresh(&["mix-3".into(), third.clone()]).unwrap();
        assert_eq!(
            doc.live.results()["mix-3"]["mixed"],
            serde_json::json!([0, 1, 0, 1])
        );
        assert_eq!(
            doc.live.results()[&third]["color"],
            serde_json::json!([0, 1, 0, 1])
        );

        for bad in [
            "export default class {",
            "export default class { execute() { return 42; } }",
            "export default class { display() { return gp.text('missing').edit('missing'); } }",
            "export default class { static meta = { icon: '<svg><path></svg>' } }",
            "export default class { display() { return gp.svg('<svg><path></svg>'); } }",
            "export default class { display() { return gp.svg('<svg/>', {width:0}); } }",
            "export default class { display() { return gp.svg('<svg/>', {height:1025}); } }",
        ] {
            assert!(
                catalog
                    .apply(&mut doc, file(&catalog, &kind), bad.into())
                    .is_err()
            );
            for id in ["color-1", "color-2", &third] {
                assert_eq!(node_kind(&doc, id), kind);
            }
            assert_eq!(doc.graph.connections, links);
        }
        catalog
            .apply(
                &mut doc,
                file(&catalog, &kind),
                "export default class {}".into(),
            )
            .unwrap();
        for (wire, link) in doc.graph.connections.iter().zip(&links) {
            assert_eq!((&wire.from, &wire.to), (&link.from, &link.to));
        }
        assert!(doc.live.interfaces()["color-1"].covers(false, "color"));
        let revised = node_kind(&doc, &third).to_string();
        assert_eq!(node_kind(&doc, "color-1"), revised);
        assert_eq!(node_kind(&doc, "color-2"), revised);
        assert_eq!(catalog.entries[&revised].metadata.name, "color");
        assert_eq!(catalog.trash(&mut doc, &revised).unwrap_err(), IN_USE);
        let cards = ["color-1", "color-2", &third].map(str::to_owned);
        doc.delete(&cards.into()).unwrap();
        catalog.trash(&mut doc, &revised).unwrap();
        let Note { text, trashed, .. } = doc.note.take().unwrap();
        assert_eq!(text, "color is in the trash.");
        let files = paths.read().unwrap();
        assert!(!files.nodes.contains_key("color"));
        trashed.unwrap().restore().unwrap();
        assert!(paths.read().unwrap().nodes.contains_key("color"));
        let (_, catalog) = Catalog::open(files).unwrap();
        assert!(catalog.entries.contains_key("mix"));
    }

    #[test]
    fn library_round_trip_creates_updates_and_deletes_individual_files() {
        let (_folder, paths) = Paths::fixture();
        {
            let (mut doc, mut catalog) = with_starter(paths.read().unwrap());
            let source = r##"export default class {
              static meta = {
                name: "Message", tags: ["Caption", "Sign"],
                icon: `<svg viewBox="0 0 8 8"><path d="M0 0H8V8Z" fill="currentColor"/></svg>`,
                description: "Edit labels", accent: "#abcdef",
              };
              static test = 'args code:string';
              constructor(code = "1") { this.code = code; }
              display() { return gp.div().edit("code", { language: "javascript" }); }
            }"##;
            catalog
                .apply(&mut doc, Destination::New, source.into())
                .unwrap();
            catalog
                .apply(
                    &mut doc,
                    file(&catalog, "number"),
                    "export default class { static meta = { name: 'Compass' } }".into(),
                )
                .unwrap();
            catalog.trash(&mut doc, "list").unwrap();
            catalog
                .apply(
                    &mut doc,
                    file(&catalog, "mix"),
                    "export default class { static meta = { name: 'Local' } }".into(),
                )
                .unwrap();
            let saved = paths.read().unwrap();
            assert_eq!(saved.nodes["message"], source);
            assert!(!saved.nodes.contains_key("list"));
            assert_eq!(
                saved.nodes["number"],
                "export default class { static meta = { name: 'Compass' } }"
            );
            assert!(!saved.nodes.contains_key("compass"));
            assert!(
                catalog
                    .apply(
                        &mut doc,
                        Destination::New,
                        "export default class { static meta = { tags: 42 } }".into()
                    )
                    .is_err()
            );
            assert!(paths.read().unwrap() == saved);
        }
        let (_, catalog) = Catalog::open(paths.read().unwrap()).unwrap();
        let entries = &catalog.entries;
        assert!(!entries.contains_key("list"));
        assert_eq!(entries["mix"].metadata.name, "Local");
        assert!(entries.values().any(|t| t.metadata.name == "Compass"));
        let mut named = entries.values().filter(|t| t.metadata.name == "Message");
        let custom = named.next().unwrap();
        assert_eq!(custom.metadata.accent, 0xabcdef);
        assert!(custom.source.contains(&custom.metadata.icon));
        assert!(custom.metadata.icon.contains("M0 0H8V8Z"));
        let code = custom
            .display
            .card
            .as_ref()
            .unwrap()
            .root
            .words
            .as_ref()
            .unwrap();
        assert_eq!(code.language, crate::editor::display::Language::JavaScript);
    }

    #[test]
    fn arguments_can_change_while_the_code_is_broken() {
        let (_folder, paths) = Paths::fixture();
        let (mut doc, mut catalog) = Catalog::open(paths.read().unwrap()).unwrap();
        catalog.ensure(&mut doc, "text").unwrap();
        let id = doc.add("text").unwrap();
        let draft = Destination::Text(Target::new(&id, "text"));
        let good = catalog.sources.clone();
        let mut broken = good.clone();
        broken.sample("text".into(), "export default class {".into());
        catalog.reload(&mut doc, broken).unwrap();
        catalog.apply(&mut doc, draft, "written".into()).unwrap();
        assert_eq!(doc.live.interfaces()[&id].config["text"], "written");
        catalog.reload(&mut doc, good).unwrap();
        assert_eq!(doc.live.interfaces()[&id].config["text"], "written");
    }

    #[test]
    fn text_config_is_committed_as_a_string_and_validated_on_the_worker() {
        let (mut doc, mut catalog) = Catalog::open(Paths::local().read().unwrap()).unwrap();
        catalog.ensure(&mut doc, "@gemma/basics#text").unwrap();
        let id = doc.add("@gemma/basics#text").unwrap();
        let value = "héllo\n世界 🟢";
        catalog
            .apply(
                &mut doc,
                Destination::Text(Target::new(&id, "text")),
                value.into(),
            )
            .unwrap();
        doc.live.refresh(std::slice::from_ref(&id)).unwrap();
        assert_eq!(doc.live.results()[&id]["text"], serde_json::json!(value));
    }
}
