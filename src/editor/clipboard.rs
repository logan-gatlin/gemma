use super::{
    catalog::Catalog,
    document::{Document, excerpt},
    placement::Spot,
    workspace::{Layout, Workspace},
    *,
};
use gemma::Graph;
use gpui::{ClipboardItem, Keystroke};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Transfer {
    Cut,
    Copy,
    Paste,
}

impl Transfer {
    pub fn of(stroke: &Keystroke) -> Option<Self> {
        let held = stroke.modifiers;
        if held.alt {
            return None;
        }
        let command = held.control || held.platform;
        match stroke.key.as_str() {
            "x" if command => Some(Self::Cut),
            "c" | "insert" if command => Some(Self::Copy),
            "v" if command => Some(Self::Paste),
            "delete" if held.shift && !command => Some(Self::Cut),
            "insert" if held.shift => Some(Self::Paste),
            _ => None,
        }
    }
}

pub struct Paste {
    pub name: &'static str,
    pub clip: Workspace,
    pub canvas: Option<String>,
    pub feeds: Vec<Connection>,
    pub aim: Pos,
}

pub struct Pasted {
    cards: Vec<String>,
    pub layout: Layout,
    aim: Pos,
}

impl Paste {
    pub fn make(self, doc: &mut Document, catalog: &mut Catalog) -> Result<Pasted, String> {
        let mut clip = self.clip;
        clip.resolve(doc, catalog)?;
        clip.layout.complete(&clip.graph);
        clip.adopt_files(catalog);
        for node in &clip.graph.nodes {
            catalog.ensure(doc, &node.kind)?;
        }
        let canvas = self.canvas.as_deref();
        let ids = doc.paste(clip.graph, canvas, self.feeds)?;
        let mut layout = clip.layout;
        layout.rename(&ids);
        let routes = doc.routes();
        let cards = ids.into_values().filter(|id| routes.home(id) == canvas);
        Ok(Pasted {
            cards: cards.collect(),
            layout,
            aim: self.aim,
        })
    }
}

impl Editor {
    pub(super) fn cut(&self, cards: &[String], fed: bool) -> (Graph, Vec<Connection>) {
        let library = &self.worker.library;
        let snapshot = &self.worker.snapshot;
        let (graph, specs) = (&snapshot.graph, &snapshot.interfaces);
        let kinds = |kind: &str| library.get(kind).map(|kind| &kind.metadata);
        excerpt(graph, specs, kinds, cards, fed)
    }

    pub(super) fn capture(&self, graph: &Graph) -> Workspace {
        let (library, displays) = (&self.worker.library, &self.worker.previews.displays);
        Workspace::capture(graph, library, displays, self.layout_of(graph))
    }

    fn clip(&self, fed: bool) -> Option<(Workspace, Vec<Connection>)> {
        let cards = self.groupable();
        if cards.is_empty() {
            return None;
        }
        let (graph, feeds) = self.cut(&cards, fed);
        Some((self.capture(&graph), feeds))
    }

    pub(super) fn transfer_cards(
        &mut self,
        transfer: Transfer,
        aim: Option<Pos>,
        view: gpui::Size<Pixels>,
        cx: &mut Context<Self>,
    ) {
        if transfer == Transfer::Paste {
            return self.paste_cards(aim, view, cx);
        }
        let Some((mut clip, _)) = self.clip(false) else {
            return;
        };
        clip.anchor_files(&self.worker.snapshot.project.root);
        match clip.text() {
            Ok(text) => cx.write_to_clipboard(ClipboardItem::new_string(text)),
            Err(error) => {
                self.action_error = Some((self.pointer, error));
                return;
            }
        }
        if transfer == Transfer::Cut {
            self.delete();
        }
    }

    fn paste_cards(&mut self, aim: Option<Pos>, view: gpui::Size<Pixels>, cx: &mut Context<Self>) {
        let text = cx.read_from_clipboard().and_then(|item| item.text());
        let clip = text.and_then(|text| Workspace::parse(text.as_bytes()).ok());
        let full = |clip: &Workspace| !clip.graph.nodes.is_empty() || !clip.graph.groups.is_empty();
        match clip.filter(full) {
            Some(clip) => self.bring("paste", clip, vec![], self.aim(aim, view)),
            None => {
                let error = "The clipboard has no cards.";
                self.action_error = Some((self.pointer, error.into()));
            }
        }
    }

    pub(super) fn duplicate_cards(&mut self) {
        let cards = self.groupable();
        let extent = self.extent(cards.iter().map(String::as_str));
        if let (Some(extent), Some((clip, feeds))) = (extent, self.clip(true)) {
            self.bring("duplicate", clip, feeds, extent.center());
        }
    }

    fn bring(&mut self, name: &'static str, clip: Workspace, feeds: Vec<Connection>, aim: Pos) {
        self.action_error = None;
        let canvas = self.open_group().map(str::to_owned);
        self.worker.queue(Edit::Paste(Box::new(Paste {
            name,
            clip,
            canvas,
            feeds,
            aim,
        })));
    }

    pub(super) fn settle_paste(&mut self, Pasted { cards, aim, .. }: Pasted) {
        let Some(canvas) = cards.first().map(|id| {
            let home = self.worker.snapshot.routes.home(id);
            home.map(str::to_owned)
        }) else {
            return;
        };
        let spots = cards.iter().filter_map(|id| {
            let at = *self.positions.get(id)?;
            Some(Spot::of(self.layouts.get(id)?, at).footprint)
        });
        let Some(block) = spots.reduce(|a, b| a.union(&b)) else {
            return;
        };
        let here = canvas.as_deref() == self.open_group();
        let view = self.viewport.size().filter(|_| here);
        let others = self.others(canvas.as_deref(), |id| cards.iter().any(|card| card == id));
        let fixed: Vec<_> = others.iter().map(Spot::room).collect();
        let way = self.room_near(block, &fixed, aim, view);
        for id in &cards {
            if let Some(at) = self.positions.get_mut(id) {
                *at += way;
            }
        }
        if let Some(view) = view {
            self.selected = cards.into_iter().collect();
            self.selected_wire = None;
            self.reveal(block + way, view);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::sources::Paths;
    use serde_json::json;

    #[test]
    fn a_clip_finds_its_nodes_files_and_places_in_a_project() {
        let (_folder, paths) = Paths::fixture();
        let (mut doc, mut catalog) = Catalog::open(paths.read().unwrap()).unwrap();
        let starter = Workspace::starter();
        starter.apply(&mut doc, &mut catalog).unwrap();
        let picture = paths.root.join("assets/a.png");
        let clip = json!({"version":1,
            "graph":{
                "nodes":[
                    {"id":"a", "kind":"image", "config":{"path":picture}},
                    {"id":"b", "kind":"image", "config":{"path":"/elsewhere/b.png"}},
                    {"id":"n", "kind":"number"}],
                "groups":[{"id":"g", "name":"Pictures", "members":["a", "b"]}]},
            "layout":{
                "positions":{"g":[0,0], "n":[440,0], "a":[22,0], "b":[22,440]},
                "placed":{"g":[0,0]},
                "order":["n", "g"],
                "expanded":[{"node":"n", "key":"range"}],
                "closed":[{"endpoint":{"node":"n", "port":"value"}, "input":false}]}});
        let paste = |clip: &serde_json::Value| Paste {
            name: "paste",
            clip: Workspace::parse(clip.to_string().as_bytes()).unwrap(),
            canvas: None,
            feeds: vec![],
            aim: pos(1., 2.),
        };
        let pasted = paste(&clip).make(&mut doc, &mut catalog).unwrap();
        let mut cards = pasted.cards;
        cards.sort_unstable();
        assert_eq!(cards, ["group-7", "number-6"]);
        assert_eq!(pasted.aim, pos(1., 2.));
        let path = |id: &str| doc.live.interfaces()[id].config["path"].clone();
        assert_eq!(path("image-4"), "assets/a.png");
        assert_eq!(path("image-5"), "/elsewhere/b.png");
        let [positions, placed] = pasted.layout.places();
        assert_eq!(positions["number-6"], pos(440., 0.));
        assert_eq!(positions["image-5"], pos(22., 440.));
        assert_eq!(positions.len(), 6);
        assert_eq!(placed, HashMap::from([("group-7".into(), Pos::default())]));
        let (order, expanded) = pasted.layout.stack();
        assert_eq!(order[..2], ["number-6", "group-7"]);
        assert_eq!(expanded.iter().next().unwrap().node, "number-6");

        let missing = json!({"version":1, "graph":{"nodes":[{"id":"n", "kind":"no-such-node"}]}});
        let pasted = paste(&missing).make(&mut doc, &mut catalog).unwrap();
        let mut nodes = doc.graph.nodes.iter();
        let node = nodes.find(|node| pasted.cards.contains(&node.id)).unwrap();
        assert!(catalog.entries[&node.kind].rejected.is_some());
    }

    #[test]
    fn both_families_of_shortcuts_mean_the_same() {
        let of = |text: &str| Transfer::of(&Keystroke::parse(text).unwrap());
        for (text, transfer) in [
            ("ctrl-x", Transfer::Cut),
            ("shift-delete", Transfer::Cut),
            ("ctrl-c", Transfer::Copy),
            ("ctrl-insert", Transfer::Copy),
            ("ctrl-shift-c", Transfer::Copy),
            ("cmd-v", Transfer::Paste),
            ("shift-insert", Transfer::Paste),
            ("ctrl-shift-v", Transfer::Paste),
        ] {
            assert_eq!(of(text), Some(transfer), "{text}");
        }
        for text in [
            "c",
            "shift-v",
            "delete",
            "ctrl-delete",
            "insert",
            "ctrl-alt-v",
        ] {
            assert_eq!(of(text), None, "{text}");
        }
    }
}
