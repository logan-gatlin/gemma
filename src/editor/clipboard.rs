use super::{
    catalog::Catalog,
    document::{Document, excerpt},
    guests::Luggage,
    placement::{Spot, free_position},
    view::{Found, listed},
    workspace::{Layout, Workspace, with_nodes},
    *,
};
use gemma::Graph;
use gpui::{ClipboardItem, Keystroke};
use std::{cell::RefCell, path::PathBuf, rc::Rc};

pub(super) type Clipboard = Rc<RefCell<Option<String>>>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Transfer {
    Cut,
    Copy,
    Paste,
}

pub(super) enum Clip {
    Cards(Box<Workspace>),
    Broken(String),
    Files(Vec<PathBuf>),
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
    pub(super) cards: Vec<String>,
    pub layout: Layout,
    aim: Aim,
    pub(super) brought: Luggage,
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
        for node in &clip.graph.nodes {
            catalog.ensure(doc, &node.kind)?;
        }
        clip.layout.complete(&clip.graph);
        let (interfaces, _) = doc.live.rehearse(&clip.graph, false).unwrap_or_default();
        clip.find_files(&catalog.entries, &interfaces);
        notes.extend(clip.bring_files(from.as_deref(), catalog, &mut brought));
        let canvas = self.canvas.as_deref();
        let ids = match from {
            None => doc.paste(clip.graph, canvas, self.feeds)?,
            Some(_) => doc.bring(clip.graph, canvas)?,
        };
        doc.copy_brought(&clip.brought, &ids);
        notes.extend(doc.note.take().map(|note| note.text));
        doc.note = (!notes.is_empty()).then(|| notes.join("\n").into());
        let mut layout = clip.layout;
        layout.rename(&ids);
        let routes = doc.routes();
        let cards = ids
            .into_values()
            .filter(|id| routes.home(id) == canvas && doc.graph.mounted(id).is_none());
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
        excerpt(&snapshot.graph, &snapshot.interfaces, cards, fed)
    }

    pub(super) fn capture(&self, graph: &Graph) -> Workspace {
        let layout = self.layout_of(graph);
        let mut workspace = Workspace::capture(
            graph,
            &self.worker.library,
            &self.worker.snapshot.interfaces,
            &self.worker.unfinished,
            layout,
        );
        let brought = &self.worker.snapshot.brought;
        workspace.brought.clone_from(brought);
        workspace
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

    pub(super) fn hand_over(&mut self, cx: &mut Context<Self>) -> Option<Handful> {
        let (block, anchor) = self.held_block()?;
        let clip = self.parcel()?.text();
        let grip = anchor - block.origin;
        self.dock(None);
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
        self.dock(None);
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
        if let Some(clipboard) = &self.aimed.clipboard {
            *clipboard.borrow_mut() = Some(clip.text());
        } else {
            cx.write_to_clipboard(ClipboardItem::new_string(clip.text()));
        }
        if transfer == Transfer::Cut {
            self.delete();
        }
    }

    pub(super) fn clipped(&self, cx: &gpui::App) -> Option<Clip> {
        let text = match &self.aimed.clipboard {
            Some(clipboard) => clipboard.borrow().clone()?,
            None => cx.read_from_clipboard()?.text()?,
        };
        match Workspace::parse(text.as_bytes()) {
            Ok(clip) if !clip.graph.nodes.is_empty() || !clip.graph.groups.is_empty() => {
                Some(Clip::Cards(clip.into()))
            }
            Err(error) if with_nodes(text.as_bytes()).unwrap_or(false) => Some(Clip::Broken(error)),
            _ => listed(&text).map(Clip::Files),
        }
    }

    fn paste_cards(&mut self, aim: Option<Pos>, view: gpui::Size<Pixels>, cx: &mut Context<Self>) {
        match self.clipped(cx) {
            Some(Clip::Cards(clip)) => {
                let at = self.aim(aim, view);
                let edit = self.pasting("paste", *clip, vec![], Aim::At(at));
                self.worker.queue(self.paste_at(at, edit));
            }
            Some(Clip::Broken(error)) => self.refuse(format!("Could not paste. {error}")),
            Some(Clip::Files(paths)) => {
                let found = Found::look(paths);
                cx.spawn(async move |this, cx| {
                    let found = found.await;
                    let _ = this.update(cx, |this, cx| {
                        this.add_files(&found, aim, view);
                        cx.notify();
                    });
                })
                .detach();
            }
            None => self.refuse("The clipboard has no nodes and no files."),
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
        self.worker.queue(self.pasting(name, clip, feeds, aim));
    }

    fn pasting(
        &self,
        name: &'static str,
        clip: Workspace,
        feeds: Vec<Connection>,
        aim: Aim,
    ) -> Edit {
        Edit::Paste(Box::new(Paste {
            name,
            clip,
            canvas: self.open_group().map(str::to_owned),
            feeds,
            aim,
        }))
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
        if cards
            .first()
            .is_some_and(|id| self.worker.snapshot.parents.contains_key(id))
        {
            self.selected = cards.into_iter().collect();
            self.selected_wire = None;
        } else {
            self.settle_cards(cards, aim);
        }
    }

    pub(super) fn drop_on_bar(&mut self) {
        self.dock(None);
        if self.hand.take().is_some() {
            self.drag = None;
            self.settle_cards(self.groupable(), Aim::Hand(Pos::default()));
        }
        self.drag = None;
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
        let places = cards
            .iter()
            .filter_map(|id| self.positions.get(id).copied());
        let way = placement::within(places, way);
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
                    let cards = self.selected.clone();
                    self.put_in_hand(&cards, block.origin + way, grip);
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
        let clip = json!({"nodes":{
            "n":{"kind":"number", "at":[440,0], "closed":[">value","value"]},
            "g":{"name":"Pictures", "at":[0,0], "nodes":{
                "a":{"kind":"image", "at":[22,0], "values":{"file":picture}, "brought":"b"},
                "b":{"kind":"image", "at":[22,440], "values":{"file":"/elsewhere/b.png"}}
            }}
        }});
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
        assert_eq!(cards, ["group-7", "number-4"]);
        assert_eq!(pasted.aim, Aim::At(pos(1., 2.)));
        let path = |id: &str| doc.live.interfaces()[id].config["file"].clone();
        assert_eq!(path("image-5"), "assets/a.png");
        assert_eq!(path("image-6"), "/elsewhere/b.png");
        let brought = [("image-5".to_owned(), "image-6".to_owned())];
        assert_eq!(doc.untouched(), brought.into());
        assert_eq!(pasted.layout.plugs.len(), 2);
        let positions = pasted.layout.places();
        assert_eq!(positions["number-4"], pos(440., 0.));
        assert_eq!(positions["image-6"], pos(22., 440.));
        assert_eq!(positions.len(), 6);
        assert_eq!(pasted.layout.stack()[..2], ["number-4", "group-7"]);

        let missing = json!({"nodes":{"n":{"kind":"no-such-node"}}});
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
                "import {{ add }} from \"./sums/add.ts\";
                export default class {{
                    static meta = {{ name: \"Own\" }};
                    static test = 'args picture:address(image/*); out sum:number';
                    constructor(picture = '') {{ this.picture = picture; }}
                    execute() {{ return {{ sum: add({factor}) }}; }}
                }}"
            )
        };
        let put = |paths: &Paths, name: &str, text: &str| {
            let path = paths.root.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        put(&theirs, "nodes/own.ts", &code(2));
        put(
            &theirs,
            "nodes/sums/add.ts",
            "import type { Add } from \"./add-type.ts\";
            export const add: Add = (n) => n + 1",
        );
        put(
            &theirs,
            "nodes/sums/add-type.ts",
            "export type Add = (n: number) => number",
        );
        put(&theirs, "pictures/a.png", "a picture");
        put(&ours, "nodes/own.ts", &code(3).replace("/sums", ""));
        put(&ours, "nodes/add.ts", "export const add = (n: number) => n");
        let (mut doc, mut catalog) = Catalog::open(ours.read().unwrap()).unwrap();
        Workspace::bare().apply(&mut doc, &mut catalog).unwrap();
        let clip = json!({
            "project":theirs.root,
            "nodes":{
                "a":{"kind":"image","values":{"file":theirs.root.join("pictures/a.png")}},
                "b":{"kind":"own","args":{"picture":theirs.root.join("pictures/a.png")}}
            }
        });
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
            assert_eq!(own.args["picture"], "assets/a.png");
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
            ["assets", "nodes/own-2.ts", "nodes/sums"].map(|name| ours.root.join(name));
        assert!(picture.exists() && own.exists() && sums.join("add-type.ts").exists());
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
