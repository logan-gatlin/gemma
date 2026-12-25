mod cast;
pub mod nodes;
mod store;
mod trash;

use super::{
    catalog::{Catalog, Library, NodeKind},
    disk::Stamp,
    document::{Document, dissolve},
    placement::{Spot, free_position},
    workspace::{Layout, Workspace},
    *,
};
pub use cast::Cast;
use gemma::{Channel, RECEIVES};
use nodes::{Own, Twins};
use serde_json::json;
use std::{collections::BTreeSet, path::PathBuf, sync::Arc};
pub use store::{
    Draft, NODES, Refusal, Setup, alike, bring, equal, folder, list, picture, relocate, remove,
    rename, save, title,
};
pub use trash::{Manifest, Note, Trashed, discard};

#[derive(Debug, PartialEq)]
pub struct Saved {
    pub path: PathBuf,
    pub name: String,
    pub node: Option<String>,
    pub kind: Option<String>,
    kinds: BTreeSet<String>,
    pub cards: Vec<Card>,
    pub guests: usize,
    pub about: String,
    pub tags: Vec<String>,
    pub shipped: bool,
    pub channel: Option<Channel>,
    damage: Option<String>,
    pub stamps: Stamps,
}

pub type Stamps = [Option<Stamp>; 2];

#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub kind: Option<String>,
    pub offset: Pos,
    pub main: bool,
}

impl Saved {
    pub fn is_group(&self) -> bool {
        self.node.is_none()
    }

    pub fn stems(&self) -> impl Iterator<Item = &str> {
        self.kinds.iter().map(String::as_str)
    }

    pub fn tuned(channel: &Channel, kind: &NodeKind) -> Self {
        let stem = Some(kind.stem.clone());
        Self {
            path: PathBuf::from("channel").join(format!("{} {}", channel.id, channel.name)),
            name: channel.name.clone(),
            node: Some(kind.metadata.name.clone()),
            kinds: stem.iter().cloned().collect(),
            cards: vec![Card {
                kind: stem.clone(),
                offset: Pos::default(),
                main: true,
            }],
            kind: stem,
            guests: 0,
            about: channel.description.clone(),
            tags: vec![channel.category.clone()],
            shipped: true,
            channel: Some(Channel {
                sender: None,
                ..channel.clone()
            }),
            damage: None,
            stamps: [None, None],
        }
    }

    fn open(&self) -> Result<(Workspace, String), String> {
        if let Some((channel, kind)) = self.channel.as_ref().zip(self.kind.as_ref()) {
            let node = json!({"id": "receiver", "kind": kind, "config": {RECEIVES: channel.id}});
            let graph = json!({"nodes": [node], "connections": [], "channels": [channel]});
            let workspace = json!({ "graph": graph });
            let workspace = serde_json::from_value(workspace).map_err(|e| e.to_string())?;
            return Ok((workspace, "receiver".into()));
        }
        let Setup {
            main,
            mut workspace,
            ..
        } = Setup::read(&self.path)?;
        let mut groups = workspace.graph.groups.iter_mut();
        if let Some(group) = groups.find(|group| group.id == main) {
            group.name.clone_from(&self.name);
        }
        Ok((workspace, main))
    }

    #[cfg(test)]
    pub fn sample(name: &str, node: Option<&str>, kind: Option<&str>) -> Self {
        Self {
            path: PathBuf::from(node.unwrap_or_default()).join(name),
            name: name.into(),
            node: node.map(str::to_owned),
            kind: kind.map(str::to_owned),
            kinds: kind.map(str::to_owned).into_iter().collect(),
            cards: vec![],
            guests: 0,
            about: String::new(),
            tags: vec![],
            shipped: false,
            channel: None,
            damage: (kind.is_none() && node.is_some()).then(|| "It is damaged.".into()),
            stamps: [None, None],
        }
    }
}

pub struct Kinds<'a> {
    library: &'a Library,
    stems: HashMap<&'a str, (&'a str, &'a NodeKind)>,
    twins: Twins<'a>,
}

impl<'a> Kinds<'a> {
    pub fn of(library: &'a Library) -> Self {
        let sound = |kind: &NodeKind| !kind.rejected.as_ref().is_some_and(|r| r.placeholder);
        let twins = Twins::of(library);
        let here = library
            .iter()
            .map(|(key, kind)| (&*kind.stem, (&**key, &**kind)));
        let all = twins.all().chain(here);
        let stems = all.filter(|(_, (_, kind))| sound(kind)).collect();
        Self {
            library,
            stems,
            twins,
        }
    }

    fn find(&self, stem: &str) -> Option<(&'a str, &'a NodeKind)> {
        self.stems.get(stem).copied()
    }

    pub fn key(&self, stem: &str) -> Option<&'a str> {
        self.find(stem).map(|(key, _)| key)
    }

    pub fn home(&self, saved: &Saved) -> Option<&'a str> {
        let main = saved.kind.as_deref().and_then(|stem| self.key(stem));
        main.or_else(|| {
            let node = saved.node.as_ref().filter(|_| saved.damage.is_some())?;
            let mut kinds = self.stems.values();
            let named = kinds.find(|(_, kind)| kind.listed && kind.metadata.name == *node);
            named.map(|(key, _)| *key)
        })
    }

    pub fn tile<'k>(&self, key: &'k str) -> &'k str
    where
        'a: 'k,
    {
        let kind = self.library.get(key);
        let twin = kind.and_then(|kind| self.twins.of_kind(kind));
        twin.filter(|twin| twin.same).map_or(key, |twin| twin.key)
    }

    pub fn trouble(&self, saved: &Saved) -> Option<String> {
        if let Some(damage) = &saved.damage {
            return Some(damage.clone());
        }
        let mut kinds = saved.kinds.iter();
        let lost = kinds.find(|stem| self.find(stem).is_none())?;
        Some(match lost.split_once('#') {
            Some((package, _)) => {
                format!("This project does not have the package {package}, which it needs.")
            }
            None => format!("It needs the node {lost}, which is not in the library."),
        })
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
    pub saved: Arc<Saved>,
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
}

impl Fitted {
    pub fn arrival(&self) -> Option<(&str, Pos)> {
        self.at.map(|at| (&*self.main, at))
    }
}

impl Fit {
    pub fn applied(&self) -> Option<&str> {
        match &self.goal {
            Goal::Apply(id) => Some(id),
            _ => None,
        }
    }

    pub fn make(self, doc: &mut Document, catalog: &mut Catalog) -> Result<Fitted, String> {
        let name = self.saved.name.clone();
        self.put(doc, catalog)
            .map_err(|error| format!("Could not use {name}. {error}"))
    }

    fn put(self, doc: &mut Document, catalog: &mut Catalog) -> Result<Fitted, String> {
        let (mut clip, main) = self.saved.open()?;
        let kinds = Kinds::of(&catalog.entries);
        if let Some(trouble) = kinds.trouble(&self.saved) {
            return Err(trouble);
        }
        clip.resolve(doc, catalog)?;
        for node in &clip.graph.nodes {
            catalog.ensure(doc, &node.kind)?;
        }
        clip.layout.complete(&clip.graph);
        let root = catalog.sources.project.root.clone();
        store::bring_files(&self.saved.path, &mut clip.graph, &root)?;
        let mut nodes = clip.graph.nodes.iter();
        let kind = nodes.find(|node| node.id == main);
        let kind = kind.map(|node| node.kind.clone());
        let before = (doc.graph.clone(), doc.next_id);
        let (seat, canvas, at) = match self.goal {
            Goal::Add { canvas, at, .. } => (None, canvas, Some(at)),
            Goal::Apply(id) => (Some(id), None, None),
            Goal::Swap(id, at) => {
                let kind = kind.ok_or("A group cannot replace a node.")?;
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
        let ids = if let Some(id) = &seat {
            clip.layout.forget(std::slice::from_ref(&main));
            doc.refit(clip.graph, &main, id).inspect_err(|_| {
                if doc.graph != before.0 {
                    let _ = doc.commit(before.0);
                    doc.next_id = before.1;
                }
            })?
        } else {
            let ids = doc.paste(clip.graph, canvas.as_deref(), vec![])?;
            doc.record_brought(&ids[&main], &ids, vec![]);
            ids
        };
        clip.layout.rename(&ids);
        let node = ids[&main].clone();
        let main = ids[&anchor].clone();
        let routes = doc.routes();
        let home = routes.home(&main);
        let own = ids.into_values().filter(|id| *id != main);
        let mut cards: Vec<_> = own.filter(|id| routes.home(id) == home).collect();
        cards.sort_unstable();
        Ok(Fitted {
            name: self.saved.name.clone(),
            node,
            main,
            at,
            from,
            cards,
            layout: clip.layout,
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
            ..
        } = fitted;
        self.stash.wear(&node, name);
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
