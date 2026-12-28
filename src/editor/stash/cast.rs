use super::*;
use crate::editor::{
    catalog,
    display::Display,
    plan::Tracked,
    plugs::{Want, Whole},
    worker::{Previews, Snapshot},
};
use gemma::Graph;
use serde::Deserialize as _;
use std::panic::{AssertUnwindSafe, catch_unwind};

pub struct Cast {
    snapshot: Snapshot,
    previews: Previews,
    positions: Tracked<HashMap<String, Pos>>,
    layouts: Tracked<HashMap<String, CardLayout>>,
    node: String,
    card: String,
    library: Option<Library>,
}

fn held(id: &str) -> String {
    format!("held:{id}")
}

fn set_apart(graph: &mut Graph) {
    let nodes = graph.nodes.iter_mut().map(|node| &mut node.id);
    let groups = graph.groups.iter_mut();
    let groups = groups.flat_map(|group| group.members.iter_mut().chain([&mut group.id]));
    let wires = graph.connections.iter_mut();
    let ends = wires.flat_map(|wire| [&mut wire.from.node, &mut wire.to.node]);
    for id in nodes.chain(groups).chain(ends) {
        *id = held(id);
    }
}

pub struct Cue {
    clip: Workspace,
    main: String,
    alone: bool,
}

impl Cue {
    pub fn prepare(
        saved: &Saved,
        doc: &mut Document,
        catalog: &Catalog,
        kinds: &Kinds,
    ) -> Result<Self, String> {
        if let Some(trouble) = kinds.trouble(saved) {
            return Err(trouble);
        }
        let (mut clip, main) = saved.open()?;
        for node in &mut clip.graph.nodes {
            if let Some(kind) = kinds.key(&node.kind) {
                node.kind = kind.to_owned();
            }
            catalog.ensure(doc, &node.kind)?;
        }
        let nodes = saved.cards.iter().all(|card| card.kind.is_some());
        let alone = !saved.is_group() && saved.cards.len() <= 1 && nodes;
        Ok(Self { clip, main, alone })
    }

    pub fn ends(self, doc: &mut Document, catalog: &Catalog) -> Result<gemma::Interface, String> {
        if !self.alone {
            return Ok(self.make(doc, catalog, false)?.whole().ends);
        }
        let mut nodes = self.clip.graph.nodes.into_iter();
        let node = nodes.find(|node| node.id == self.main);
        let node = node.ok_or("This setup has no node.")?;
        let foreseen = doc.live.preview_node(&node, Default::default());
        foreseen.map_err(|e| e.to_string())
    }

    pub fn cast(self, doc: &mut Document, catalog: &Catalog) -> Result<Cast, String> {
        self.make(doc, catalog, true)
    }

    fn make(self, doc: &mut Document, catalog: &Catalog, shown: bool) -> Result<Cast, String> {
        let Self { mut clip, main, .. } = self;
        clip.layout.complete(&clip.graph);
        let places = clip.layout.places();
        let mut positions = Tracked::<HashMap<_, _>>::default();
        positions.extend(places.into_iter().map(|(id, at)| (held(&id), at)));
        set_apart(&mut clip.graph);
        let rehearsed = doc.live.rehearse(&clip.graph, shown);
        let (nodes, displays) = rehearsed.map_err(|e| e.to_string())?;
        let displays = displays.into_iter().map(|(id, display)| {
            let display = Display::deserialize(display).map_err(|e| e.to_string())?;
            Ok((id, Arc::new(display)))
        });
        let previews = Previews::of(displays.collect::<Result<_, String>>()?);
        let project = catalog.sources.project.clone();
        let snapshot = Snapshot::of(clip.graph, nodes, project, catalog.port_cap.clone())
            .map_err(|e| e.to_string())?;
        let node = held(&main);
        let around = std::iter::successors(Some(&*node), |id| snapshot.routes.home(id));
        let card = around.last().unwrap_or(&node).to_owned();
        Ok(Cast {
            snapshot,
            previews,
            positions,
            layouts: Tracked::default(),
            node,
            card,
            library: None,
        })
    }
}

impl Cast {
    pub fn sketch(workspace: Workspace, mut kinds: catalog::Kinds) -> Option<Self> {
        let Workspace {
            graph, mut layout, ..
        } = workspace;
        layout.complete(&graph);
        let mut positions = Tracked::<HashMap<_, _>>::default();
        positions.extend(layout.places());
        kinds.meet(&graph);
        let snapshot = Snapshot::sketch(graph, &kinds)?;
        Some(Self {
            previews: Previews::of(kinds.faces(&snapshot.graph)),
            snapshot,
            positions,
            layouts: Tracked::default(),
            node: String::new(),
            card: String::new(),
            library: Some(kinds.library),
        })
    }

    pub fn keep_faces(&mut self, ids: &HashSet<String>) {
        self.previews.displays.retain(|id, _| ids.contains(id));
    }

    pub fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }

    pub fn dress(&mut self, editor: &Editor) {
        let own = &editor.worker.snapshot;
        self.snapshot.port_cap = own.port_cap.clone();
        self.snapshot.project = own.project.clone();
    }

    pub fn level(&self, home: Option<&str>) -> Vec<(&str, Option<&str>)> {
        let graph = &self.snapshot.graph;
        let nodes = graph.nodes.iter();
        let nodes = nodes.map(|node| (&*node.id, Some(&*node.kind)));
        let groups = graph.groups.iter().map(|group| (&*group.id, None));
        let own = nodes.chain(groups);
        own.filter(|(id, _)| self.snapshot.routes.home(id) == home)
            .collect()
    }

    pub fn corner(&self, id: &str) -> Pos {
        self.positions.get(id).copied().unwrap_or_default()
    }

    pub fn cards(&self) -> impl Iterator<Item = (&String, &CardLayout)> {
        self.layouts.iter()
    }

    pub fn extent(&self, id: &str) -> Option<gpui::Size<Pixels>> {
        Some(self.layouts.get(id)?.bounds.size)
    }

    pub fn parts(&self, id: &str) -> Vec<String> {
        let graph = &self.snapshot.graph;
        let Some(group) = graph.group(id) else {
            return vec![];
        };
        let fed = group.inputs.iter().flat_map(|port| graph.fed(group, port));
        let ends = [group.inlet(), group.outlet()].into_iter();
        let inside = group.members.iter().cloned().chain(ends);
        inside.chain(fed.map(|end| end.node.clone())).collect()
    }

    pub fn cables(&self, cards: &HashMap<&str, Bounds<Pixels>>) -> Vec<[(Berth, bool); 2]> {
        self.links(cards).map(|(_, ends)| ends).collect()
    }

    pub fn links<'a>(
        &'a self,
        cards: &'a HashMap<&str, Bounds<Pixels>>,
    ) -> impl Iterator<Item = (&'a Connection, [(Berth, bool); 2])> {
        let seat = move |end: &Endpoint, input| {
            let own = cards.get(&*end.node)?;
            let Some(layout) = self.layouts.get(&end.node) else {
                let side = if input { own.left() } else { own.right() };
                return Some(Berth {
                    at: point(side, own.center().y),
                    way: Way::of(input),
                    bare: false,
                });
            };
            let row = row_of(self.snapshot.interfaces.get(&end.node)?, &end.port, input)?;
            Some(layout.ports.seat(input, row)?.moved(own.origin))
        };
        let wires = self.snapshot.graph.connections.iter();
        let mount = move |end: &Endpoint, input| {
            Some((
                seat(end, input)?,
                self.snapshot.graph.group(&end.node).is_some(),
            ))
        };
        wires.filter_map(move |wire| {
            Some((wire, [mount(&wire.from, false)?, mount(&wire.to, true)?]))
        })
    }

    pub fn lay(&mut self, editor: &mut Editor, id: &str) {
        let mut only = HashSet::from([id.to_owned()]);
        if let Some(inside) = self.snapshot.insides.get(id) {
            let names = inside
                .nodes
                .iter()
                .map(|&at| &self.snapshot.graph.nodes[at].id);
            only.extend(
                names
                    .filter(|id| {
                        self.previews
                            .displays
                            .get(*id)
                            .is_some_and(|d| !d.lines.is_empty())
                    })
                    .cloned(),
            );
        }
        self.play(editor, |editor| {
            let worker = &editor.worker;
            let displays = &worker.previews.displays;
            let layouts = editor.laid_out(&worker.snapshot, displays, Some(&only));
            editor.layouts.extend(layouts);
        });
    }

    pub fn play<T>(
        &mut self,
        editor: &mut Editor,
        draw: impl FnOnce(&mut Editor) -> T,
    ) -> Option<T> {
        self.trade(editor);
        let drawn = catch_unwind(AssertUnwindSafe(|| draw(editor)));
        self.trade(editor);
        drawn.ok()
    }

    fn id(&self, alone: bool) -> &str {
        if alone { &self.node } else { &self.card }
    }

    pub fn interface(&self, alone: bool) -> &gemma::Interface {
        &self.snapshot.interfaces[self.id(alone)]
    }

    fn whole(&self) -> Whole {
        let Snapshot {
            graph,
            interfaces,
            routes,
            ..
        } = &self.snapshot;
        let top = interfaces.keys().filter(|id| routes.home(id).is_none());
        let top: Vec<_> = top.map(String::as_str).collect();
        Whole::of(graph, interfaces, &self.card, &top)
    }

    pub fn jack(&self, want: &Want, input: bool) -> Option<Pos> {
        let whole = self.whole();
        let end = *whole.places(want).first()?;
        let row = row_of(self.snapshot.interfaces.get(&end.node)?, &end.port, input)?;
        let at = *self.positions.get(&end.node)? - *self.positions.get(&self.card)?;
        Some(at + self.layouts.get(&end.node)?.ports.seat(input, row)?.at)
    }

    pub fn layout(&self, alone: bool) -> &CardLayout {
        &self.layouts[self.id(alone)]
    }

    pub fn block(&self) -> Option<Bounds<Pixels>> {
        let corner = self.positions[&self.card];
        let places = self.positions.iter();
        let top = places.filter(|(id, _)| self.snapshot.routes.home(id).is_none());
        let prints = top.map(|(id, at)| Spot::of(&self.layouts[id], *at - corner).footprint);
        prints.reduce(|a, b| a.union(&b))
    }

    pub fn measure(
        &mut self,
        mut nested: impl FnMut(&Display, &mut CardLayout, &gemma::Interface) -> bool,
    ) -> bool {
        let mut changed = false;
        for (id, layout) in self.layouts.iter_mut() {
            if let Some(display) = self.previews.displays.get(id) {
                changed |= nested(display, layout, &self.snapshot.interfaces[id]);
            }
        }
        changed
    }

    pub fn lay_out(&mut self, editor: &Editor) -> bool {
        let layouts = editor.laid_out(&self.snapshot, &self.previews.displays, None);
        self.layouts.extend(layouts);
        self.layouts.values().any(CardLayout::needs_measurement)
    }

    pub fn show<T>(
        &mut self,
        editor: &mut Editor,
        alone: bool,
        draw: impl FnOnce(&mut Editor, &str) -> T,
    ) -> Option<T> {
        let id = self.id(alone).to_owned();
        self.play(editor, |editor| draw(editor, &id))
    }

    fn trade(&mut self, editor: &mut Editor) {
        std::mem::swap(&mut self.snapshot, &mut editor.worker.snapshot);
        std::mem::swap(&mut self.previews, &mut editor.worker.previews);
        std::mem::swap(&mut self.positions, &mut editor.positions);
        std::mem::swap(&mut self.layouts, &mut editor.layouts);
        if let Some(library) = &mut self.library {
            std::mem::swap(library, &mut editor.worker.library);
        }
    }
}
