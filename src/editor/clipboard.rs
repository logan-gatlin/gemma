use super::{
    catalog::Catalog,
    document::{Document, excerpt},
    guests::Luggage,
    placement::{GroupMove, Spot, free_position},
    workspace::{Layout, Workspace, with_graph},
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
    pub aim: Aim,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Aim {
    At(Pos),
    Hand(Pos),
}

pub struct Pasted {
    cards: Vec<String>,
    pub layout: Layout,
    aim: Aim,
    brought: Luggage,
}

pub(super) struct Handful {
    clip: String,
    grip: Pos,
    brought: Luggage,
}

impl Paste {
    pub fn make(self, doc: &mut Document, catalog: &mut Catalog) -> Result<Pasted, String> {
        let mut clip = self.clip;
        let ours = &catalog.sources.project.root;
        let from = clip.project.take().filter(|root| root != ours);
        let mut brought = Luggage::default();
        let mut notes = match &from {
            Some(from) => clip.bring_nodes(from, doc, catalog, &mut brought),
            None => vec![],
        };
        clip.resolve(doc, catalog)?;
        clip.layout.complete(&clip.graph);
        notes.extend(clip.bring_files(from.as_deref(), catalog, &mut brought));
        for node in &clip.graph.nodes {
            catalog.ensure(doc, &node.kind)?;
        }
        let canvas = self.canvas.as_deref();
        let ids = doc.paste(clip.graph, canvas, self.feeds)?;
        notes.extend(doc.note.take().map(|note| note.text));
        doc.note = (!notes.is_empty()).then(|| notes.join("\n").into());
        let mut layout = clip.layout;
        layout.rename(&ids);
        let routes = doc.routes();
        let cards = ids.into_values().filter(|id| routes.home(id) == canvas);
        Ok(Pasted {
            cards: cards.collect(),
            layout,
            aim: self.aim,
            brought,
        })
    }
}

impl Editor {
    pub(super) fn cut(&self, cards: &[String], fed: bool) -> (Graph, Vec<Connection>) {
        let snapshot = &self.worker.snapshot;
        excerpt(&snapshot.graph, cards, fed)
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

    fn parcel(&self) -> Option<Workspace> {
        let (mut clip, _) = self.clip(false)?;
        let root = &self.worker.snapshot.project.root;
        clip.anchor_files(root);
        clip.project = Some(root.clone());
        Some(clip)
    }

    pub(super) const fn carries(&self) -> bool {
        matches!(self.drag, Some(Drag::Move(_)))
    }

    pub(super) fn hand_over(&mut self, cx: &mut Context<Self>) -> Option<Handful> {
        let Some(Drag::Move(group)) = &self.drag else {
            return None;
        };
        let clip = self.parcel()?.text().ok()?;
        let cards = self.groupable();
        let origins = cards.iter().filter_map(|id| {
            let at = *group.origins.get(id)?;
            Some(Spot::of(self.layouts.get(id)?, at).footprint)
        });
        let block = origins.reduce(|a, b| a.union(&b))?;
        let grip = group.anchor - block.origin;
        self.positions.extend(group.origins.clone());
        self.drag = None;
        let held = self.empty_hand(cx);
        Some(held.unwrap_or(Handful {
            clip,
            grip,
            brought: Luggage::default(),
        }))
    }

    pub(super) fn empty_hand(&mut self, cx: &mut Context<Self>) -> Option<Handful> {
        let mut hand = self.hand.take()?;
        self.drag = None;
        self.travel(history::Way::Undo, cx);
        let brought = std::mem::take(&mut hand.brought);
        self.worker.queue(Edit::GiveBack(Box::new(brought)));
        Some(hand)
    }

    pub(super) fn take_in_hand(&mut self, hand: Handful, pointer: Pos) {
        self.pointer = pointer;
        match Workspace::parse(hand.clip.as_bytes()) {
            Ok(clip) => {
                self.history.lay_aside();
                self.bring("paste", clip, vec![], Aim::Hand(hand.grip));
            }
            Err(error) => return self.refuse(error),
        }
        self.hand = Some(hand);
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
        let Some(clip) = self.parcel() else {
            return;
        };
        match clip.text() {
            Ok(text) => cx.write_to_clipboard(ClipboardItem::new_string(text)),
            Err(error) => return self.refuse(error),
        }
        if transfer == Transfer::Cut {
            self.delete();
        }
    }

    pub(super) fn clipped(&self, cx: &gpui::App) -> Option<Result<Workspace, String>> {
        let text = cx.read_from_clipboard()?.text()?;
        let clip = Workspace::parse(text.as_bytes());
        let ours = match &clip {
            Ok(clip) => !clip.graph.nodes.is_empty() || !clip.graph.groups.is_empty(),
            Err(_) => with_graph(text.as_bytes()).unwrap_or(false),
        };
        ours.then_some(clip)
    }

    fn paste_cards(&mut self, aim: Option<Pos>, view: gpui::Size<Pixels>, cx: &mut Context<Self>) {
        match self.clipped(cx) {
            Some(Ok(clip)) => self.bring("paste", clip, vec![], Aim::At(self.aim(aim, view))),
            Some(Err(error)) => self.refuse(format!("Could not paste. {error}")),
            None => match self.clipped_files(cx) {
                Some(files) => self.add_files(files, aim, view),
                None => self.refuse("The clipboard has no nodes and no files."),
            },
        }
    }

    pub(super) fn duplicate_cards(&mut self) {
        let cards = self.groupable();
        let extent = self.extent(cards.iter().map(String::as_str));
        if let (Some(extent), Some((clip, feeds))) = (extent, self.clip(true)) {
            self.bring("duplicate", clip, feeds, Aim::At(extent.center()));
        }
    }

    pub(super) fn bring(
        &mut self,
        name: &'static str,
        clip: Workspace,
        feeds: Vec<Connection>,
        aim: Aim,
    ) {
        let canvas = self.open_group().map(str::to_owned);
        self.worker.queue(Edit::Paste(Box::new(Paste {
            name,
            clip,
            canvas,
            feeds,
            aim,
        })));
    }

    pub(super) fn settle_paste(&mut self, pasted: Pasted) {
        let Pasted {
            cards,
            aim,
            brought,
            ..
        } = pasted;
        if let Some(hand) = &mut self.hand {
            hand.brought = brought;
        }
        self.settle_cards(cards, aim);
    }

    pub(super) fn drop_on_bar(&mut self) {
        if self.hand.take().is_some() {
            self.drag = None;
            self.settle_cards(self.groupable(), Aim::Hand(Pos::default()));
        } else if let Some(Drag::Move(group)) = self.drag.take() {
            self.positions.extend(group.origins);
        }
    }

    fn settle_cards(&mut self, cards: Vec<String>, aim: Aim) {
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
        let held = self.hand.is_some() && here && self.drag.is_none();
        let pointer = self.camera.unproject(self.pointer);
        let way = match aim {
            Aim::Hand(grip) if held => free_position(
                &[block],
                &fixed,
                snap_to_grid(pointer - grip - block.origin),
            ),
            Aim::Hand(_) if self.pointer.y < px(BAR) => {
                let center = view.map_or(block.center(), |view| self.aim(None, view));
                self.room_near(block, &fixed, center, view)
            }
            Aim::Hand(grip) => {
                let center = pointer - grip + block.center() - block.origin;
                self.room_near(block, &fixed, center, view)
            }
            Aim::At(aim) => self.room_near(block, &fixed, aim, view),
        };
        for id in &cards {
            if let Some(at) = self.positions.get_mut(id) {
                *at += way;
            }
        }
        if let Some(view) = view {
            self.selected = cards.into_iter().collect();
            self.selected_wire = None;
            match aim {
                Aim::Hand(grip) if held => {
                    let cards = self.selected.iter();
                    self.drag = Some(Drag::Move(GroupMove {
                        anchor: block.origin + way + grip,
                        origins: cards.map(|id| (id.clone(), self.positions[id])).collect(),
                    }));
                    self.move_selection();
                }
                _ => self.reveal(block + way, view),
            }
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
        let starter = Workspace::bare();
        starter.apply(&mut doc, &mut catalog).unwrap();
        let picture = paths.root.join("assets/a.png");
        let clip = json!({"graph":{
                "nodes":[
                    {"id":"a", "kind":"image", "config":{"file":picture}},
                    {"id":"b", "kind":"image", "config":{"file":"/elsewhere/b.png"}},
                    {"id":"n", "kind":"number"}],
                "groups":[{"id":"g", "name":"Pictures", "members":["a", "b"]}]},
            "layout":{
                "positions":{"g":[0,0], "n":[440,0], "a":[22,0], "b":[22,440]},
                "placed":{"g":[0,0]},
                "order":["n", "g"],
                "closed":[{"endpoint":{"node":"n", "port":"value"}, "input":false}]}});
        let paste = |clip: &serde_json::Value| Paste {
            name: "paste",
            clip: Workspace::parse(clip.to_string().as_bytes()).unwrap(),
            canvas: None,
            feeds: vec![],
            aim: Aim::At(pos(1., 2.)),
        };
        let pasted = paste(&clip).make(&mut doc, &mut catalog).unwrap();
        let mut cards = pasted.cards;
        cards.sort_unstable();
        assert_eq!(cards, ["group-7", "number-6"]);
        assert_eq!(pasted.aim, Aim::At(pos(1., 2.)));
        let path = |id: &str| doc.live.interfaces()[id].config["file"].clone();
        assert_eq!(path("image-4"), "assets/a.png");
        assert_eq!(path("image-5"), "/elsewhere/b.png");
        let [positions, placed] = pasted.layout.places();
        assert_eq!(positions["number-6"], pos(440., 0.));
        assert_eq!(positions["image-5"], pos(22., 440.));
        assert_eq!(positions.len(), 6);
        assert_eq!(placed, HashMap::from([("group-7".into(), Pos::default())]));
        assert_eq!(pasted.layout.stack()[..2], ["number-6", "group-7"]);

        let missing = json!({"graph":{"nodes":[{"id":"n", "kind":"no-such-node"}]}});
        let pasted = paste(&missing).make(&mut doc, &mut catalog).unwrap();
        let mut nodes = doc.graph.nodes.iter();
        let node = nodes.find(|node| pasted.cards.contains(&node.id)).unwrap();
        assert!(catalog.entries[&node.kind].rejected.is_some());
    }

    #[test]
    fn cards_of_another_project_come_with_their_code_and_files() {
        let [(_there, theirs), (_here, ours)] = [(); 2].map(|()| Paths::fixture());
        let code = |factor: u8| {
            format!(
                "import {{ number }} from \"@gemma/core\";
                import {{ add }} from \"./sums/add.js\";
                export default {{name: \"Own\", inputs: {{}},
                    outputs: {{ sum: number() }}, execute: () => ({{ sum: add({factor}) }})}}"
            )
        };
        let put = |paths: &Paths, name: &str, text: &str| {
            let path = paths.root.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        put(&theirs, "nodes/own.js", &code(2));
        put(
            &theirs,
            "nodes/sums/add.js",
            "export const add = (n) => n + 1",
        );
        put(&theirs, "pictures/a.png", "a picture");
        put(&ours, "nodes/own.js", &code(3).replace("/sums", ""));
        put(&ours, "nodes/add.js", "export const add = (n) => n");
        let (mut doc, mut catalog) = Catalog::open(ours.read().unwrap()).unwrap();
        Workspace::bare().apply(&mut doc, &mut catalog).unwrap();
        let clip = json!({"project": theirs.root, "graph":{"nodes":[
            {"id":"a", "kind":"image", "config":{"file":theirs.root.join("pictures/a.png")}},
            {"id":"b", "kind":"own"}]}});
        let mut paste = || {
            let paste = Paste {
                name: "paste",
                clip: Workspace::parse(clip.to_string().as_bytes()).unwrap(),
                canvas: None,
                feeds: vec![],
                aim: Aim::At(Pos::default()),
            };
            let brought = paste.make(&mut doc, &mut catalog).unwrap().brought;
            assert_eq!(doc.note, None);
            let mut last = doc.graph.nodes.iter().rev();
            let own = last.next().unwrap().clone();
            let path = last.next().unwrap().config["file"].clone();
            doc.live.refresh(std::slice::from_ref(&own.id)).unwrap();
            let name = catalog.entries[&own.kind].stem.clone();
            let sum = doc.live.results()[&own.id]["sum"].clone();
            ((name, path, sum), brought)
        };
        let (first, brought) = paste();
        assert_eq!(first, ("own-2".into(), json!("assets/a.png"), json!(3)));
        let (again, nothing) = paste();
        assert_eq!(again, first);
        catalog.give_back(&mut doc, nothing).unwrap();
        let [picture, own, sums] =
            ["assets", "nodes/own-2.js", "nodes/sums"].map(|name| ours.root.join(name));
        assert!(picture.exists() && own.exists() && sums.exists());
        Workspace::bare().apply(&mut doc, &mut catalog).unwrap();
        catalog.give_back(&mut doc, brought).unwrap();
        assert!(!picture.exists() && !own.exists() && !sums.exists());
        assert!(!catalog.sources.nodes.contains_key("own-2"));
    }

    #[test]
    fn both_families_of_shortcuts_mean_the_same() {
        let of = |text: &'static str| Transfer::of(&Keystroke::parse(text).unwrap());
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
