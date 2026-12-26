use super::*;
use crate::editor::{
    cable::row_of,
    display::Display,
    plan::Tracked,
    plugs::{Want, Whole},
    worker::{Previews, Snapshot},
};
use gemma::Graph;
use serde::Deserialize as _;

pub struct Cast {
    snapshot: Snapshot,
    previews: Previews,
    positions: Tracked<HashMap<String, Pos>>,
    layouts: Tracked<HashMap<String, CardLayout>>,
    node: String,
    card: String,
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
    pub fn next(
        cue: &mut Option<Self>,
        saved: &Saved,
        doc: &mut Document,
        catalog: &Catalog,
    ) -> Result<Option<Self>, String> {
        let Some(open) = cue.take() else {
            *cue = Some(Self::open(saved, catalog)?);
            return Ok(None);
        };
        let mut kinds = open.clip.graph.nodes.iter().map(|node| &node.kind);
        let Some(missing) = kinds.find(|kind| doc.live.metadata(kind).is_none()) else {
            return Ok(Some(open));
        };
        catalog.ensure(doc, missing)?;
        *cue = Some(open);
        Ok(None)
    }

    fn open(saved: &Saved, catalog: &Catalog) -> Result<Self, String> {
        let (mut clip, main) = saved.open()?;
        let kinds = Kinds::of(&catalog.entries);
        if let Some(trouble) = kinds.trouble(saved) {
            return Err(trouble);
        }
        for node in &mut clip.graph.nodes {
            if let Some(kind) = kinds.key(&node.kind) {
                node.kind = kind.to_owned();
            }
        }
        let alone = !saved.is_group() && saved.cards.len() <= 1;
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
        })
    }
}

impl Cast {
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
        Some(at + self.layouts.get(&end.node)?.ports.place(input, row)?)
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
    ) -> T {
        let id = self.id(alone).to_owned();
        self.trade(editor);
        let drawn = draw(editor, &id);
        self.trade(editor);
        drawn
    }

    fn trade(&mut self, editor: &mut Editor) {
        std::mem::swap(&mut self.snapshot, &mut editor.worker.snapshot);
        std::mem::swap(&mut self.previews, &mut editor.worker.previews);
        std::mem::swap(&mut self.positions, &mut editor.positions);
        std::mem::swap(&mut self.layouts, &mut editor.layouts);
    }
}
