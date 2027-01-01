mod cast;
mod example;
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
pub use cast::{Cast, Cue};
pub(super) use example::Examples;
use gemma::{Channel, Config, Graph, Node, Sheet};
use nodes::{Own, Twins};
use serde_json::json;
use std::{collections::BTreeSet, path::PathBuf, sync::Arc};
pub(super) use store::import_files;
pub use store::{
    Draft, NODES, Refusal, Setup, alike, bring, equal, folder, list, picture, relocate, remove,
    rename, save, title, usual,
};
pub use trash::{Manifest, Note, Trashed, discard};

#[derive(Debug, Default, PartialEq)]
pub struct Saved {
    example: Option<example::Files>,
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
    pub package: Option<String>,
    pub channel: Option<Channel>,
    standing: Option<Node>,
    setup: Vec<u8>,
    pub origin: Option<gemma::GroupOrigin>,
    damage: Option<String>,
    pub stamps: Stamps,
    pub(super) bundle: BTreeMap<PathBuf, Option<Stamp>>,
}

pub type Stamps = [Option<Stamp>; 2];

#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub kind: Option<String>,
    pub offset: Pos,
    pub main: bool,
}

pub(super) fn digest(bytes: &[u8]) -> String {
    use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
    use sha2::{Digest, Sha256};
    URL_SAFE_NO_PAD.encode(&Sha256::digest(bytes)[..16])
}

#[derive(Default)]
pub(in crate::editor) struct Proof {
    files: BTreeMap<PathBuf, (Option<Stamp>, Option<String>)>,
}

impl Proof {
    pub fn get(&mut self, path: PathBuf) -> Option<String> {
        self.files
            .entry(path.clone())
            .or_insert_with(|| {
                let stamp = Stamp::of(&path);
                let hash = super::compare::file_digest(&path).ok().map(|v| {
                    use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
                    URL_SAFE_NO_PAD.encode(&v[..16])
                });
                (stamp, hash)
            })
            .1
            .clone()
    }

    pub fn check(&self) -> Result<(), String> {
        if self
            .files
            .iter()
            .any(|(path, (stamp, _))| *stamp != Stamp::of(path))
        {
            return Err("A project file changed. Compare again.".into());
        }
        Ok(())
    }
}

impl Workspace {
    pub fn origins(
        &self,
        ids: &[String],
        project: &gemma::Project,
        proof: &mut Proof,
        origin: &gemma::GroupOrigin,
    ) -> BTreeMap<String, Arc<gemma::GroupOrigin>> {
        self.fingerprints(ids, project, proof)
            .into_iter()
            .map(|(id, placed)| {
                (
                    id,
                    Arc::new(gemma::GroupOrigin {
                        placed,
                        ..origin.clone()
                    }),
                )
            })
            .collect()
    }

    pub fn fingerprints(
        &self,
        ids: &[String],
        project: &gemma::Project,
        proof: &mut Proof,
    ) -> BTreeMap<String, String> {
        let ids = ids.iter().map(String::as_str).collect();
        let bodies = self.sheet().group_bodies(&ids, |id, item| {
            if let Some(kind) = &mut item.kind
                && !kind.contains('#')
                && let Some(path) = project.nodes.get(kind)
            {
                let hash = proof.get(path.clone());
                kind.push('#');
                kind.push_str(hash.as_deref().unwrap_or("missing"));
            }
            let Some(fields) = item.resources.as_ref().or_else(|| self.resources.get(id)) else {
                return;
            };
            for slot in &fields.files {
                if slot.role == gemma::FileRole::Target {
                    continue;
                }
                let pick = workspace::Pick {
                    node: id.into(),
                    title: String::new(),
                    slot: slot.clone(),
                };
                let config = item
                    .args
                    .as_mut()
                    .filter(|args| args.contains_key(&slot.key))
                    .or(item.values.as_mut());
                if let Some((text, path)) = config.and_then(|config| pick.setting(config)) {
                    let hash = proof.get(project.root.join(path));
                    text.push('#');
                    text.push_str(hash.as_deref().unwrap_or("missing"));
                }
            }
        });
        bodies
            .into_iter()
            .map(|(id, mut item)| {
                item.layout(Layout::complete_body);
                (id, digest(&serde_json::to_vec(&item).unwrap()))
            })
            .collect()
    }
}

impl Saved {
    pub fn remember(&self, doc: &mut Document, catalog: &Catalog, layout: &Layout, ids: &[String]) {
        let Some(origin) = &self.origin else { return };
        if ids.is_empty() {
            return;
        }
        let mut placed = Workspace::capture(
            &doc.graph,
            &catalog.entries,
            doc.live.interfaces(),
            &Default::default(),
            layout.clone(),
        );
        placed.brought = doc.untouched();
        let mut origins =
            placed.origins(ids, &catalog.sources.project, &mut Proof::default(), origin);
        doc.graph.set_origins(&mut origins);
    }

    pub fn is_group(&self) -> bool {
        self.node.is_none()
    }

    pub fn stems(&self) -> impl Iterator<Item = &str> {
        self.kinds.iter().map(String::as_str)
    }

    pub fn standing(kind: &NodeKind, config: Config) -> Self {
        let stem = Some(kind.stem.clone());
        let name = kind.metadata.name.clone();
        let path = PathBuf::from("standing").join(json!([stem, config]).to_string());
        let mut node = Node::new("main", &kind.stem);
        for (key, value) in config {
            let map = if kind.metadata.args.contains_key(&key) {
                &mut node.args
            } else {
                &mut node.config
            };
            map.insert(key, value);
        }
        Self {
            example: None,
            path,
            name: name.clone(),
            node: Some(name),
            kinds: stem.iter().cloned().collect(),
            cards: vec![Card {
                kind: stem.clone(),
                offset: Pos::default(),
                main: true,
            }],
            kind: stem,
            guests: 0,
            about: String::new(),
            tags: vec![],
            shipped: true,
            package: None,
            channel: None,
            standing: Some(node),
            setup: vec![],
            origin: None,
            damage: None,
            stamps: [None, None],
            bundle: BTreeMap::new(),
        }
    }

    pub fn tuned(channel: &Channel, kind: &NodeKind) -> Option<Self> {
        let (key, _) = kind.interface.wave()?;
        let config = [(key.to_owned(), json!(Channel::address(&channel.name)))];
        Some(Self {
            name: channel.name.clone(),
            about: channel.description.clone(),
            tags: vec![channel.category.clone()],
            channel: Some(channel.clone()),
            ..Self::standing(kind, config.into_iter().collect())
        })
    }

    pub fn edits(&self) -> Config {
        let Some(node) = &self.standing else {
            return Config::new();
        };
        node.args
            .iter()
            .chain(node.config.iter())
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect()
    }

    pub(in crate::editor) fn open(&self) -> Result<(Workspace, String), String> {
        if let Some(node) = &self.standing {
            let graph = Graph {
                nodes: vec![node.clone()],
                ..Graph::default()
            };
            return Ok((Sheet::from(graph).into(), "main".into()));
        }
        let Setup {
            main,
            mut workspace,
            ..
        } = Setup::from_bytes(&self.setup, self.package.as_deref())?;
        let mut groups = workspace.graph.groups.iter_mut();
        if let Some(group) = groups.find(|group| group.id == main) {
            group.name.clone_from(&self.name);
        }
        let mut nodes = workspace.graph.nodes.iter_mut();
        if let Some(node) = nodes.find(|node| node.id == main) {
            node.name = Some(self.name.clone());
        }
        Ok((workspace, main))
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
            .filter(|(_, kind)| !kind.listed)
            .chain(library.iter().filter(|(_, kind)| kind.listed))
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

    pub fn cards(&self) -> Vec<&str> {
        self.cards.iter().map(String::as_str).collect()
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
        let mut copies = vec![];
        self.put(doc, catalog, &mut copies).map_err(|error| {
            for copy in copies {
                let _ = std::fs::remove_file(copy);
            }
            format!("Could not use {name}. {error}")
        })
    }

    fn put(
        self,
        doc: &mut Document,
        catalog: &mut Catalog,
        copies: &mut Vec<PathBuf>,
    ) -> Result<Fitted, String> {
        self.saved.check()?;
        let (mut clip, main) = self.saved.open()?;
        let mut nodes = clip.graph.nodes.iter();
        if matches!(self.goal, Goal::Swap(..)) && nodes.all(|node| node.id != main) {
            return Err("A group cannot replace a node.".into());
        }
        if !matches!(self.goal, Goal::Add { .. }) {
            let routes = clip.graph.routes().map_err(|e| e.to_string())?;
            let mut home = routes.home(&main);
            while let Some(id) = home {
                if clip
                    .graph
                    .group(id)
                    .is_some_and(|group| group.variants.is_some())
                {
                    return Err(super::document::SHARED.into());
                }
                home = routes.home(id);
            }
        }
        let kinds = Kinds::of(&catalog.entries);
        if let Some(trouble) = kinds.trouble(&self.saved) {
            return Err(trouble);
        }
        clip.resolve(doc, catalog)?;
        for node in &clip.graph.nodes {
            catalog.ensure(doc, &node.kind)?;
        }
        clip.layout.complete(&clip.graph);
        let assets = if let Some(files) = &self.saved.example {
            files
                .copy(&mut clip.graph, &catalog.sources.project.root)
                .map_err(|e| e.to_string())?
        } else {
            store::bring_files(&self.saved.path, &mut clip, doc, catalog, copies)?;
            None
        };
        let mut nodes = clip.graph.nodes.iter();
        let kind = nodes.find(|node| node.id == main);
        let kind = kind.map(|node| node.kind.clone());
        let before = (doc.graph.clone(), doc.next_id);
        let (seat, canvas, at) = match self.goal {
            Goal::Add { canvas, at, .. } => (None, canvas, Some(at)),
            Goal::Apply(id) => (Some(id), None, None),
            Goal::Swap(id, at) => {
                let kind = kind.expect("the main node");
                let same = |node: &&gemma::Node| node.id == id && node.kind == kind;
                match doc.graph.nodes.iter().find(same) {
                    Some(_) => (Some(id), None, None),
                    None => (
                        Some(doc.swap_from(&id, &clip.graph, &main)?),
                        None,
                        Some(at),
                    ),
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
        let places = clip.layout.places();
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
            doc.bring(clip.graph, canvas.as_deref())?
        };
        if let Some(folder) = assets {
            let _ = folder.keep();
        }
        doc.copy_brought(&clip.brought, &ids);
        clip.layout.rename(&ids);
        self.saved.remember(
            doc,
            catalog,
            &clip.layout,
            std::slice::from_ref(&ids[&main]),
        );
        doc.record_brought(&ids[&main], &ids);
        let main = ids[&anchor].clone();
        let routes = doc.routes();
        let home = routes.home(&main);
        let own = ids.into_values().filter(|id| *id != main);
        let mut cards: Vec<_> = own.filter(|id| routes.home(id) == home).collect();
        cards.sort_unstable();
        Ok(Fitted {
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
            main,
            at,
            from,
            cards,
            ..
        } = fitted;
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
