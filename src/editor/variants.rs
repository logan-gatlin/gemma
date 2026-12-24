mod store;

use super::{
    catalog::{Catalog, Library, NodeKind},
    disk::Stamp,
    document::{Document, dissolve},
    placement::{Spot, free_position},
    workspace::Layout,
    *,
};
use gemma::Project;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::Arc,
};
pub use store::{Draft, Refusal, Saved, folder, list, remove, rename, save, title};

#[derive(Debug, PartialEq)]
pub struct Variant {
    pub path: PathBuf,
    pub name: String,
    pub node: String,
    pub kind: Option<String>,
    kinds: BTreeSet<String>,
    pub cards: Vec<Card>,
    pub guests: usize,
    project: Option<PathBuf>,
    damage: Option<String>,
    stamps: [Option<Stamp>; 2],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub kind: Option<String>,
    pub offset: Pos,
    pub main: bool,
}

#[cfg(test)]
impl Variant {
    pub fn sample(name: &str, node: &str, kind: Option<&str>) -> Self {
        Self {
            path: Path::new(node).join(name),
            name: name.into(),
            node: node.into(),
            kind: kind.map(str::to_owned),
            kinds: kind.map(str::to_owned).into_iter().collect(),
            cards: vec![],
            guests: 0,
            project: None,
            damage: kind.is_none().then(|| "It is damaged.".into()),
            stamps: [None, None],
        }
    }
}

pub struct Kinds<'a> {
    project: &'a Project,
    stems: HashMap<&'a str, (&'a str, &'a NodeKind)>,
}

impl<'a> Kinds<'a> {
    pub fn of(project: &'a Project, library: &'a Library) -> Self {
        let kinds = library.iter().filter(|(_, kind)| {
            let rejected = kind.rejected.as_ref();
            !rejected.is_some_and(|rejected| rejected.placeholder)
        });
        let stems = kinds.map(|(key, kind)| (&*kind.stem, (&**key, &**kind)));
        Self {
            project,
            stems: stems.collect(),
        }
    }

    fn find(&self, stem: &str) -> Option<(&'a str, &'a NodeKind)> {
        let current = self.project.resolve(stem).unwrap_or(stem);
        self.stems.get(current).copied()
    }

    pub fn key(&self, stem: &str) -> Option<&'a str> {
        self.find(stem).map(|(key, _)| key)
    }

    pub fn main(&self, variant: &Variant) -> Option<&'a str> {
        let stem = variant.kind.as_deref()?;
        let (key, kind) = self.find(stem)?;
        let same = stem.contains('#')
            || kind.metadata.name == variant.node
            || variant.project.as_ref() == Some(&self.project.root);
        same.then_some(key)
    }

    pub fn home(&self, variant: &Variant) -> Option<&'a str> {
        self.main(variant).or_else(|| {
            let mut kinds = self.stems.values();
            let same = |kind: &NodeKind| kind.listed && kind.metadata.name == variant.node;
            let named = kinds.find(|(_, kind)| variant.damage.is_some() && same(kind));
            named.map(|(key, _)| *key)
        })
    }

    pub fn trouble(&self, variant: &Variant) -> Option<String> {
        if let Some(damage) = &variant.damage {
            return Some(damage.clone());
        }
        let stem = variant.kind.as_deref()?;
        if self.main(variant).is_none() {
            return Some(missing(stem, &variant.node, variant.project.as_deref()));
        }
        let mut kinds = variant.kinds.iter();
        let lost = kinds.find(|stem| self.find(stem).is_none())?;
        Some(missing(lost, lost, variant.project.as_deref()))
    }
}

fn missing(stem: &str, name: &str, project: Option<&Path>) -> String {
    if let Some((package, _)) = stem.split_once('#') {
        return format!("This project does not have the package {package}, which it needs.");
    }
    match project.and_then(Path::file_name) {
        Some(home) => format!(
            "It needs the node {name}, which belongs to the project {}.",
            home.to_string_lossy()
        ),
        None => format!("It needs the node {name}, which this project does not have."),
    }
}

pub enum Goal {
    Add {
        canvas: Option<String>,
        kind: String,
        at: Pos,
    },
    Apply(String),
    Swap(String, Pos),
}

pub struct Fit {
    pub variant: Arc<Variant>,
    pub goal: Goal,
}

pub struct Fitted {
    name: String,
    node: String,
    main: String,
    at: Option<Pos>,
    from: Pos,
    cards: Vec<String>,
    pub layout: Layout,
    note: Option<String>,
}

impl Fitted {
    pub fn arrival(&self) -> Option<(&str, Pos)> {
        self.at.map(|at| (&*self.main, at))
    }
}

fn plural(count: usize, one: &str, many: &str) -> String {
    match count {
        1 => format!("1 {one}"),
        n => format!("{n} {many}"),
    }
}

fn lost(settings: usize, cables: usize) -> Option<String> {
    let parts = [
        (settings, "setting", "settings"),
        (cables, "cable", "cables"),
    ];
    let parts = parts.into_iter().filter(|(count, ..)| *count > 0);
    let parts: Vec<_> = parts
        .map(|(count, one, many)| plural(count, one, many))
        .collect();
    (!parts.is_empty()).then(|| {
        format!(
            "The nodes have changed since someone saved this variant. It came without {}.",
            parts.join(" and ")
        )
    })
}

impl Fit {
    pub fn applied(&self) -> Option<&str> {
        match &self.goal {
            Goal::Apply(id) => Some(id),
            _ => None,
        }
    }

    pub fn make(self, doc: &mut Document, catalog: &mut Catalog) -> Result<Fitted, String> {
        let name = self.variant.name.clone();
        self.put(doc, catalog)
            .map_err(|error| format!("Could not use the variant {name}. {error}"))
    }

    fn put(self, doc: &mut Document, catalog: &mut Catalog) -> Result<Fitted, String> {
        let saved = Saved::read(&self.variant.path)?;
        let kinds = Kinds::of(&catalog.sources.project, &catalog.entries);
        if let Some(trouble) = kinds.trouble(&self.variant) {
            return Err(trouble);
        }
        let (mut clip, main) = (saved.workspace, saved.main);
        clip.resolve(doc, catalog)?;
        let mut settings = 0;
        for node in &mut clip.graph.nodes {
            catalog.ensure(doc, &node.kind)?;
            let known = &catalog.entries[&node.kind].interface.config;
            let count = node.config.len();
            node.config.retain(|key, _| known.contains_key(key));
            settings += count - node.config.len();
        }
        clip.layout.complete(&clip.graph);
        let root = catalog.sources.project.root.clone();
        store::bring_files(&self.variant.path, &mut clip.graph, &root)?;
        let mut kind = clip.graph.nodes.iter().filter(|node| node.id == main);
        let kind = kind.next().ok_or("It names no node.")?.kind.clone();
        let before = (doc.graph.clone(), doc.next_id);
        let (seat, canvas, at) = match self.goal {
            Goal::Add { canvas, at, .. } => (None, canvas, Some(at)),
            Goal::Apply(id) => (Some(id), None, None),
            Goal::Swap(id, at) => {
                let same = |node: &&gemma::Node| node.id == id && node.kind == kind;
                match doc.graph.nodes.iter().find(same) {
                    Some(_) => (Some(id), None, None),
                    None => (Some(doc.swap(&id, &kind)?), None, Some(at)),
                }
            }
        };
        let mut anchor = main.clone();
        loop {
            let routes = clip.graph.routes().map_err(|e| e.to_string())?;
            let Some(home) = routes.home(&anchor).map(str::to_owned) else {
                break;
            };
            if seat.is_some() {
                let group = clip.graph.group(&home).expect("a group with a card");
                clip.layout.dissolve(group);
                dissolve(&mut clip.graph, &home)?;
            } else {
                anchor = home;
            }
        }
        let [places, _] = clip.layout.places();
        let from = places.get(&anchor).copied().unwrap_or_default();
        let wires = clip.graph.connections.clone();
        let ids = if let Some(id) = &seat {
            clip.layout.forget(std::slice::from_ref(&main));
            doc.refit(clip.graph, &main, id).inspect_err(|_| {
                if doc.graph != before.0 {
                    let _ = doc.commit(before.0, false);
                    doc.next_id = before.1;
                }
            })?
        } else {
            let ids = doc.paste(clip.graph, canvas.as_deref(), vec![])?;
            doc.record_brought(&ids[&main], &ids, vec![]);
            ids
        };
        let there = |wire: &Connection| {
            let end = |end: &Endpoint| Endpoint {
                node: ids[&end.node].clone(),
                port: end.port.clone(),
            };
            let (from, to) = (end(&wire.from), end(&wire.to));
            doc.graph.connections.contains(&Connection { from, to })
        };
        let cables = wires.iter().filter(|wire| !there(wire)).count();
        clip.layout.rename(&ids);
        let node = ids[&main].clone();
        let main = ids[&anchor].clone();
        let routes = doc.routes();
        let home = routes.home(&main);
        let own = ids.into_values().filter(|id| *id != main);
        let mut cards: Vec<_> = own.filter(|id| routes.home(id) == home).collect();
        cards.sort_unstable();
        Ok(Fitted {
            name: self.variant.name.clone(),
            node,
            main,
            at,
            from,
            cards,
            layout: clip.layout,
            note: lost(settings, cables),
        })
    }
}

impl Editor {
    pub(super) fn settle_fit(&mut self, fitted: Fitted) {
        let Fitted {
            name,
            node,
            main,
            at,
            from,
            cards,
            note,
            ..
        } = fitted;
        self.variants.wear(&node, name);
        if let Some(note) = note {
            self.action_error = Some((self.pointer, note));
        }
        if let Some(at) = at {
            self.positions.insert(main.clone(), at);
            if !self.order.contains(&main) {
                self.order.push(main.clone());
            }
        }
        let Some(&middle) = self.positions.get(&main) else {
            return;
        };
        let canvas = self.worker.snapshot.routes.home(&main).map(str::to_owned);
        for id in &cards {
            if let Some(at) = self.positions.get_mut(id) {
                *at += middle - from;
            }
        }
        let spots: Vec<_> = cards
            .iter()
            .filter_map(|id| Some(Spot::of(self.layouts.get(id)?, *self.positions.get(id)?)))
            .collect();
        let others = self.others(canvas.as_deref(), |id| cards.iter().any(|card| card == id));
        let fixed: Vec<_> = others.iter().map(|card| card.room_beside(&spots)).collect();
        let prints: Vec<_> = spots.iter().map(|spot| spot.footprint).collect();
        let way = free_position(&prints, &fixed, Pos::default());
        for id in &cards {
            if let Some(at) = self.positions.get_mut(id) {
                *at += way;
            }
        }
        if canvas.as_deref() != self.open_group() || cards.is_empty() && at.is_none() {
            return;
        }
        if at.is_some() {
            self.selected = cards.iter().chain([&main]).cloned().collect();
            self.selected_wire = None;
        }
        let all = cards.iter().chain([&main]).map(String::as_str);
        if let (Some(view), Some(extent)) = (self.viewport.size(), self.extent(all)) {
            let size = self.destination().project_size(extent.size);
            let area = view::clear_area(view).size;
            if size.width <= area.width && size.height <= area.height {
                self.reveal(extent, view);
            } else if at.is_some() {
                self.look_at(&self.selected.clone());
            }
        }
    }
}
