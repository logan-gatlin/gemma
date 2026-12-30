use super::{Display, Drawing, Library, NodeKind, Sources};
use crate::editor::sources::program;
use gemma::{Interface, LiveGraph, Metadata};
use serde::{Deserialize, Serialize};
use serde_json::{Value, value::RawValue};
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    io::{self, Write as _},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

const KEPT: usize = 4;

pub(super) fn drawn(cap: &Value) -> Result<Arc<Drawing>, String> {
    Drawing::deserialize(cap)
        .map(Arc::new)
        .map_err(|e| format!("ui: {e}"))
}

#[derive(Serialize, Deserialize)]
pub(super) struct Page {
    metadata: Metadata,
    interface: Interface,
    signature: Arc<gemma::signatures::NodeSignature>,
    display: Box<RawValue>,
}

impl Page {
    pub fn ask(live: &mut LiveGraph, kind: &str) -> Result<Self, String> {
        let (interface, display) = live.template(kind, &[]).map_err(NodeKind::diagnostic)?;
        Ok(Self {
            metadata: live.metadata(kind).unwrap().clone(),
            signature: interface.signature.clone(),
            interface,
            display: serde_json::value::to_raw_value(&display).map_err(|e| e.to_string())?,
        })
    }

    pub fn node(&self, source: &str) -> Result<NodeKind, String> {
        let display: Display =
            serde_json::from_str(self.display.get()).map_err(|e| e.to_string())?;
        let metadata = self.metadata.clone();
        let mut interface = self.interface.clone();
        if let Some(card) = &display.card {
            card.ports.offer(&mut interface);
        }
        Ok(NodeKind {
            stem: String::new(),
            icon: crate::icons::node(&metadata.icon, metadata.accent)?,
            metadata,
            source: source.into(),
            signature: Some(self.signature.clone()),
            rejected: None,
            listed: true,
            interface: Interface {
                signature: self.signature.clone(),
                ..interface
            },
            display: Arc::new(display),
        })
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Book {
    port_cap: Value,
    nodes: BTreeMap<String, Page>,
}

#[derive(Default)]
struct Known {
    nodes: HashMap<String, Arc<NodeKind>>,
    port_cap: Option<Arc<Drawing>>,
    book: Book,
    file: Option<PathBuf>,
    turn: Arc<Mutex<()>>,
}

impl Known {
    fn new(files: [u8; 32]) -> Self {
        let name: String = files.iter().map(|b| format!("{b:02x}")).collect();
        let file = dirs::cache_dir().map(|dir| dir.join("gemma/nodes").join(name + ".json"));
        let read = file.as_ref().and_then(|file| fs::read(file).ok());
        let book = read.and_then(|text| serde_json::from_slice(&text).ok());
        Self {
            file: file.filter(|_| book.is_none()),
            book: book.unwrap_or_default(),
            ..Self::default()
        }
    }

    fn keep(&mut self) {
        let book = std::mem::take(&mut self.book);
        if let Some(file) = self.file.take() {
            let _ = write(&file, &book);
        }
    }
}

fn write(file: &Path, book: &Book) -> io::Result<()> {
    let folder = file.parent().unwrap();
    fs::create_dir_all(folder)?;
    let mut fresh = tempfile::NamedTempFile::new_in(folder)?;
    fresh.write_all(&serde_json::to_vec(book)?)?;
    fresh.persist(file)?;
    let mut books = fs::read_dir(folder)?
        .map(|entry| entry.and_then(|entry| Ok((entry.metadata()?.modified()?, entry.path()))))
        .collect::<io::Result<Vec<_>>>()?;
    books.sort();
    books.iter().rev().skip(KEPT).for_each(|(_, path)| {
        let _ = fs::remove_file(path);
    });
    Ok(())
}

type Shared = Arc<Mutex<Known>>;

pub(super) struct Shelf<'a> {
    files: &'a Sources,
    stage: Option<LiveGraph>,
    known: Option<Shared>,
}

fn hold<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

impl<'a> Shelf<'a> {
    pub fn new(files: &'a Sources) -> Self {
        let libraries = files.project.libraries.as_ref();
        Self {
            files,
            stage: None,
            known: libraries.map(|_| Self::known(files.shelf(program()))),
        }
    }

    fn known(files: [u8; 32]) -> Shared {
        static ALL: Mutex<Vec<([u8; 32], Shared)>> = Mutex::new(Vec::new());
        let mut all = hold(&ALL);
        let entry = match all.iter().position(|(key, _)| *key == files) {
            Some(place) => all.remove(place),
            None => (files, Arc::new(Mutex::new(Known::new(files)))),
        };
        let known = entry.1.clone();
        all.insert(0, entry);
        all.truncate(KEPT);
        known
    }

    fn stage(&mut self) -> Result<&mut LiveGraph, String> {
        if self.stage.is_none() {
            self.stage = Some(self.files.engine()?);
        }
        Ok(self.stage.as_mut().unwrap())
    }

    pub fn port_cap(&mut self) -> Result<Arc<Drawing>, String> {
        let shared = self.known.clone().unwrap_or_default();
        let mut known = hold(&shared);
        if let Some(cap) = &known.port_cap {
            return Ok(cap.clone());
        }
        if known.book.port_cap.is_null() {
            let cap = self.stage()?.port_cap();
            known.book.port_cap = cap.map_err(|e| format!("ui: {e}"))?;
        }
        let cap = drawn(&known.book.port_cap)?;
        known.port_cap = Some(cap.clone());
        Ok(cap)
    }

    fn recall(&self, stem: &str, source: &str) -> Option<Arc<NodeKind>> {
        let files = self.files;
        let shared = self.known.as_ref().filter(|_| files.can_recall(stem))?;
        let mut known = hold(shared);
        if let Some(node) = known.nodes.get(stem) {
            return Some(node.clone());
        }
        let node = known.book.nodes.get(stem)?.node(source).ok()?;
        let node = node.with_file(stem, files);
        node.accepted(files).ok()?;
        let node = Arc::new(node);
        known.nodes.insert(stem.into(), node.clone());
        Some(node)
    }

    pub fn recalled(&mut self) -> Option<(Library, Arc<Drawing>)> {
        {
            let known = hold(self.known.as_ref()?);
            if known.book.port_cap.is_null() && known.port_cap.is_none() {
                return None;
            }
        }
        let nodes = self.files.nodes.iter();
        let nodes = nodes.filter_map(|(kind, source)| {
            let node = self.recall(kind, source)?;
            Some((kind.clone(), node))
        });
        let library: Library = nodes.collect();
        (!library.is_empty()).then_some(())?;
        Some((library, self.port_cap().ok()?))
    }

    pub fn node(&mut self, stem: &str, source: &str) -> Result<Arc<NodeKind>, String> {
        if let Some(node) = self.recall(stem, source) {
            return Ok(node);
        }
        let files = self.files;
        let known = self.known.clone().filter(|_| files.ships(stem));
        let turn = known.as_ref().map(|known| hold(known).turn.clone());
        let _turn = turn.as_deref().map(hold);
        if turn.is_some()
            && let Some(node) = self.recall(stem, source)
        {
            return Ok(node);
        }
        let (node, page) = NodeKind::stage_page(self.stage()?, files, stem, source)?;
        let node = node.with_file(stem, files);
        node.accepted(files)?;
        let node = Arc::new(node);
        if let Some(known) = known
            && let Some(page) = page
        {
            let mut known = hold(&known);
            known.nodes.insert(stem.into(), node.clone());
            known.book.nodes.insert(stem.into(), page);
        }
        Ok(node)
    }

    pub fn keep(&self) {
        if let Some(known) = &self.known {
            hold(known).keep();
        }
    }
}
