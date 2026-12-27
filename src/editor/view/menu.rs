use super::{
    art::Art,
    authoring::packages::Want,
    files::{Command as File, Errand},
    flower::{Bloom, HUB, TOP},
    library::Ware,
    nine::{Emblem, Heart, Nine, Stand},
    palette::{CREAM, FADED, GREEN, INK, ORANGE, PINK, RED, ROYAL, SKY, VIOLET, YELLOW},
    panel::Spot,
    plant::Level,
    popup::Face,
    radio::Ask,
    stash::Thing,
    writing::Writing,
    *,
};
use crate::editor::{
    buffer::LineEdit,
    catalog::Destination,
    clipboard::Transfer,
    controls::Target,
    history::Way,
    packages::Action,
    parcel::{NOTHING, Presentation, UNSEEN},
    playback::Command,
    plugs,
    stash::{Fit, Goal, Saved},
    tabs::{Deed, TabEvent},
};
use crate::release;
use gpui::Keystroke;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

const PETALS: usize = 8;
const SPEEDS: [f64; 5] = [0.25, 0.5, 1., 2., 4.];
const RATES: [(u32, u8, u32, usize); 4] = [
    (60, 3, SKY, 1),
    (120, 5, PINK, 3),
    (240, 8, YELLOW, 5),
    (1000, 13, CREAM, 7),
];

pub(super) type Between = (String, Option<Arc<Saved>>);

pub(super) enum Whose {
    Gemma(bool),
    Start,
    Library,
    Canvas,
    Cards(Vec<String>),
    Thing(Thing),
    Package(String, String),
    Module(PathBuf),
    Device(Target, Vec<Choice>),
    Port(Socket),
    Cable(Connection),
    Between(WireSource, Endpoint, Vec<Between>),
    Text(Writing),
    Channel(String),
    Panel(Spot),
    Tab(Tab),
}

pub(in crate::editor) struct Tab {
    pub id: usize,
    pub path: PathBuf,
    pub front: bool,
    pub ships: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Page {
    First,
    Playback,
    Rate,
    Settings,
    Export,
    Ship,
    Wireless,
    Line,
    Letters,
}

pub(super) struct Choices {
    pub whose: Whose,
    pub control: Option<Target>,
    pub aside: bool,
    pub stem: Vec<Level>,
    pub now: Level,
    pub gone: Vec<(usize, Level)>,
    pub pointer: Pos,
    pub rest: Option<(Pos, usize, gpui::Task<()>)>,
    pub wish: Pos,
    pub center: Pos,
    pub from: Pos,
    pub since: Instant,
    pub mark: Option<usize>,
    pub moved: bool,
    pub held: bool,
    pub tap: bool,
    pub asked: Asked,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Asked {
    pub pastes: bool,
    pub licensed: bool,
    pub owned: bool,
    pub renames: bool,
    pub removes: bool,
    pub ships: bool,
    pub travels: [bool; 2],
}

impl Choices {
    pub fn new(whose: Whose, at: Pos) -> Self {
        let now = Instant::now();
        Self {
            aside: matches!(whose, Whose::Text(_)),
            whose,
            control: None,
            stem: vec![],
            now: Level::first(at, now),
            gone: vec![],
            pointer: at,
            rest: None,
            wish: at,
            center: at,
            from: at,
            since: now,
            mark: None,
            moved: false,
            held: true,
            tap: false,
            asked: Asked::default(),
        }
    }
}

#[derive(Clone)]
pub(super) enum Item {
    Version,
    Licenses,
    Turn(Page),
    More,
    Reset,
    Play,
    Step,
    Speed(f64),
    Hertz(u32),
    Travel(Way),
    File(File),
    NewNode(Destination),
    Packages,
    Package(Action),
    Sure(Action),
    Ask(Want, String),
    AddNode,
    Transfer(Transfer),
    Channels,
    Channel(Ask, String),
    Wireless(Vec<Connection>),
    Insert(Connection),
    Leave,
    Open(String),
    Name(String),
    Group,
    Independent(String),
    Ungroup,
    Replace,
    Deselect(String),
    Duplicate,
    Delete,
    Factory(Vec<String>),
    Wear(String, Arc<Saved>),
    Save(Vec<String>),
    Order(Errand, Endpoint),
    Web,
    Lay(Errand, Endpoint),
    Record(String),
    StopFilm,
    Browse(String),
    Place(Thing),
    Edit(String, Option<String>),
    Code(PathBuf),
    Put(String),
    Take(String),
    Rename(Thing),
    Copy(PathBuf),
    Export(PathBuf),
    Folder(PathBuf),
    Remove(Thing),
    Device(Target, String),
    Click(Socket),
    Unplug(Socket),
    Between(Between, WireSource, Endpoint),
    See(String),
    Strike(Writing, &'static str),
    Line(LineEdit),
    Letters(i32),
    Screen(Target, String, Option<[i32; 2]>),
    Panel,
    Mount(Target),
    Unmount(Target),
    Print(Target, bool),
    Lift(Target),
    Size(Target, u16),
    Card(String),
    Clear(Target),
    Tidy,
    Tab(usize, Deed),
}

impl Item {
    pub fn stays(&self) -> bool {
        matches!(
            self,
            Self::Reset
                | Self::Play
                | Self::Step
                | Self::Speed(_)
                | Self::Hertz(_)
                | Self::Travel(_)
                | Self::Strike(_, "z" | "y" | "a")
                | Self::Line(_)
                | Self::Letters(_)
        )
    }

    pub fn leads(&self) -> bool {
        matches!(self, Self::Turn(_) | Self::More)
    }

    fn look(&self) -> (Art, u32, Option<usize>) {
        let (art, color, seat) = match self {
            Self::Version => (Art::Update, GREEN, TOP),
            Self::Licenses => (Art::Words, SKY, 7),
            Self::Travel(Way::Undo) => (Art::Undo, PINK, 0),
            Self::Transfer(Transfer::Cut) => (Art::Cut, ORANGE, 0),
            Self::Reset => (Art::Start, SKY, 0),
            Self::Factory(_) => (Art::Factory, ORANGE, 0),
            Self::Transfer(Transfer::Copy) => (Art::Copy, SKY, 5),
            Self::Transfer(Transfer::Paste) => (Art::Paste, SKY, 8),
            Self::Play => (Art::Play, VIOLET, 1),
            Self::Save(_) => (Art::Save, GREEN, 2),
            Self::Travel(Way::Redo) => (Art::Redo, PINK, 2),
            Self::Step => (Art::Step, GREEN, 2),
            Self::Replace => (Art::Replace, PINK, 2),
            Self::Name(_) => (Art::Rename, PINK, TOP),
            Self::Deselect(_) => (Art::Off, PINK, 2),
            Self::Leave => (Art::Leave, ROYAL, 3),
            Self::Panel => (Art::Panel, ROYAL, 3),
            Self::Open(_) => (Art::Enter, ROYAL, 3),
            Self::Group => (Art::Group, ROYAL, 3),
            Self::Edit(..) | Self::Code(_) => (Art::Code, ROYAL, 3),
            Self::Order(Errand::Picture, _) | Self::Lay(Errand::Picture, _) => {
                (Art::Picture, SKY, TOP)
            }
            Self::AddNode | Self::NewNode(_) => (Art::Plus, RED, TOP),
            Self::Place(_) => (Art::Plus, VIOLET, TOP),
            Self::Mount(_) => (Art::Panel, CREAM, 0),
            Self::Unmount(_) => (Art::Off, CREAM, 0),
            Self::Print(..) => (Art::Rename, PINK, 1),
            Self::Lift(_) => (Art::Move, YELLOW, 3),
            Self::Card(_) => (Art::Card, SKY, 7),
            Self::Clear(_) => (Art::Off, CREAM, 7),
            Self::Tidy => (Art::Tidy, GREEN, 5),
            Self::Duplicate => (Art::Duplicate, VIOLET, TOP),
            Self::Copy(_) => (Art::Duplicate, VIOLET, 3),
            Self::Folder(_) => (Art::Folder, YELLOW, 5),
            Self::Click(_) => (Art::Plug, VIOLET, TOP),
            Self::Unplug(_) => (Art::Unplug, RED, 7),
            Self::Order(Errand::Page, _) | Self::Lay(Errand::Page, _) => (Art::Globe, GREEN, 3),
            Self::Record(_) | Self::Order(..) | Self::Lay(..) => (Art::Film, ORANGE, 5),
            Self::Web => (Art::Globe, GREEN, 7),
            Self::StopFilm => (Art::Stop, RED, 5),
            Self::Turn(Page::Settings) => (Art::Settings, YELLOW, 6),
            Self::Turn(Page::Wireless) => (Art::Radio, YELLOW, 6),
            Self::Turn(Page::Rate) => (Art::Bars(6), CREAM, 6),
            Self::Rename(_) => (Art::Rename, PINK, 6),
            Self::Turn(Page::Playback) => (Art::Clock, VIOLET, 7),
            Self::Delete | Self::Remove(_) => (Art::Bin, RED, 7),
            Self::Channels => (Art::Radio, CREAM, 5),
            Self::Wireless(_) => (Art::Radio, YELLOW, 6),
            Self::Insert(_) => (Art::Insert, PINK, 7),
            Self::File(File::Export) => (Art::Screen, VIOLET, TOP),
            Self::Tab(_, Deed::Rename) => (Art::Rename, PINK, TOP),
            Self::Tab(_, Deed::SaveAs) => (Art::SaveAs, GREEN, 3),
            Self::Tab(_, Deed::Export) => (Art::Export, ORANGE, 5),
            Self::Export(_) => (Art::Export, ORANGE, 2),
            Self::Turn(Page::Export) => (Art::Export, CREAM, 8),
            Self::Turn(Page::Ship) => (Art::Export, ORANGE, 5),
            Self::Independent(_) => (Art::Clock, VIOLET, 8),
            Self::Ungroup => (Art::Ungroup, CREAM, 8),
            Self::Browse(_) => (Art::Library, SKY, 8),
            Self::Packages => (Art::Package, YELLOW, 7),
            other => return (other.art(), CREAM, None),
        };
        (art, color, Some(seat))
    }

    fn art(&self) -> Art {
        match self {
            Self::Package(Action::Pack(_)) => Art::Export,
            Self::Package(Action::Tree | Action::Why(_)) => Art::Tree,
            Self::Package(Action::Move { .. }) => Art::Enter,
            Self::Package(Action::Install { .. }) => Art::Plus,
            Self::Package(_) => Art::Update,
            Self::Sure(Action::Remove { .. }) => Art::Bin,
            Self::Sure(_) => Art::Globe,
            Self::Ask(Want::File, _) => Art::Sheet,
            Self::Ask(Want::Version, _) => Art::Version,
            Self::Ask(Want::Copy, _) => Art::Duplicate,
            Self::Ask(..) => Art::Package,
            Self::Put(_) => Art::Library,
            Self::Take(_) => Art::Save,
            Self::Screen(..) => Art::Screen,
            Self::Device(..) => Art::Plug,
            _ => Art::More,
        }
    }
}

#[derive(Clone)]
pub(super) struct Choice {
    pub item: Item,
    pub text: String,
    pub art: Art,
    pub color: u32,
    pub seat: Option<usize>,
    pub keys: &'static str,
    pub side: Option<String>,
    pub under: Option<String>,
    pub icon: Option<Arc<gpui::RenderImage>>,
    pub able: bool,
    pub stand: Stand,
    pub chosen: bool,
}

impl Choice {
    pub fn new(item: Item, text: impl Into<String>) -> Self {
        let (art, color, seat) = item.look();
        Self {
            item,
            text: text.into(),
            art,
            color,
            seat,
            keys: "",
            side: None,
            under: None,
            icon: None,
            able: true,
            stand: Stand::Free,
            chosen: false,
        }
    }

    pub fn seat(self, seat: usize) -> Self {
        let seat = Some(seat);
        Self { seat, ..self }
    }

    pub fn lines(&self) -> Vec<String> {
        let mut lines = vec![String::new()];
        for word in self.text.split_whitespace() {
            let line = lines.last_mut().expect("a line");
            if line.is_empty() {
                line.push_str(word);
            } else if line.chars().count() + word.chars().count() < 11 {
                line.extend([" ", word]);
            } else {
                lines.push(word.to_owned());
            }
        }
        lines
    }

    pub fn short(&self, most: usize) -> Option<String> {
        let mut lines = self.lines();
        let cut = lines.len() > most || lines.iter().any(|line| line.chars().count() > 13);
        cut.then(|| {
            lines.truncate(most);
            let last = lines.last_mut().expect("a line");
            *last = last.chars().take(10).chain(['…']).collect();
            lines.join(" ")
        })
    }

    pub fn wraps(&self) -> bool {
        self.text.chars().count() > 10 && self.text.contains(' ')
    }

    pub fn photo(&self) -> Option<&Arc<Saved>> {
        match &self.item {
            Item::Wear(_, saved) | Item::Between((_, Some(saved)), ..) => Some(saved),
            _ => None,
        }
    }

    pub fn placed(self, art: Art, color: u32, seat: usize) -> Self {
        let seat = Some(seat);
        Self {
            art,
            color,
            seat,
            ..self
        }
    }

    pub fn keys(self, keys: &'static str) -> Self {
        Self { keys, ..self }
    }

    pub fn able(self, able: bool) -> Self {
        Self { able, ..self }
    }

    fn offer(&mut self, choices: impl IntoIterator<Item = Self>) {
        let mut options = choices.into_iter().filter(|choice| choice.able);
        let Some(one) = options.next() else {
            self.able = false;
            return;
        };
        if options.next().is_none() {
            self.item = one.item;
            self.side = Some(one.text);
            self.under = one.under;
            self.keys = one.keys;
        }
    }

    pub fn kept(self, able: bool) -> Self {
        let stand = Stand::Firm;
        Self {
            able,
            stand,
            ..self
        }
    }

    pub fn between(self, able: bool) -> Self {
        let stand = Stand::Between;
        Self {
            able,
            stand,
            ..self
        }
    }

    pub fn side(self, side: Option<String>) -> Self {
        Self { side, ..self }
    }

    pub fn under(self, under: String) -> Self {
        let under = Some(under);
        Self { under, ..self }
    }

    pub fn icon(self, icon: Arc<gpui::RenderImage>) -> Self {
        let icon = Some(icon);
        Self { icon, ..self }
    }

    pub fn pictured(&self) -> bool {
        self.icon.is_some() || self.photo().is_some()
    }

    pub fn art(self, art: Art) -> Self {
        Self { art, ..self }
    }
}

fn pressed(stroke: &Keystroke) -> String {
    let held = stroke.modifiers;
    let mut text = String::new();
    for (held, name) in [
        (held.control || held.platform, "Ctrl+"),
        (held.alt, "Alt+"),
        (held.shift, "Shift+"),
    ] {
        text.push_str(if held { name } else { "" });
    }
    let key = match stroke.key.as_str() {
        "delete" | "backspace" => "del",
        "return" => "enter",
        key => key,
    };
    let mut letters = key.chars();
    text.extend(letters.next().map(|first| first.to_ascii_uppercase()));
    text + letters.as_str()
}

pub(super) fn printed(keys: &str) -> String {
    if cfg!(target_os = "macos") {
        keys.replace("Ctrl+Shift+", "⇧⌘").replace("Ctrl+", "⌘")
    } else {
        keys.to_owned()
    }
}

impl Editor {
    pub(in crate::editor) fn shows_choices(&self) -> bool {
        self.choices().is_some()
    }

    pub(in crate::editor) fn shows_clock(&self) -> bool {
        self.choices()
            .is_some_and(|choices| match choices.now.page {
                Page::First => matches!(choices.whose, Whose::Canvas | Whose::Panel(Spot::Ground)),
                page => page == Page::Playback,
            })
    }

    pub(in crate::editor) fn open_canvas_menu(
        &mut self,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.film.is_none() {
            self.open_choices(Whose::Canvas, at, window, cx);
        }
    }

    pub(in crate::editor) fn open_cable_menu(
        &mut self,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.drag = None;
        self.pointer = at;
        self.laid = Some(self.camera.unproject(at));
        self.raise_choices(Whose::Canvas, at, window, cx);
    }

    pub(in crate::editor) fn open_panel_menu(
        &mut self,
        spot: Spot,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_choices(Whose::Panel(spot), at, window, cx);
    }

    pub(in crate::editor) fn open_card_menu(
        &mut self,
        id: &str,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_end(id) || self.film.is_some() {
            return;
        }
        if !self.selected.contains(id) {
            self.select_card(id, false);
        }
        self.selected_wire = None;
        self.open_choices(Whose::Cards(self.groupable()), at, window, cx);
    }

    pub(in crate::editor) fn open_plug_menu(
        &mut self,
        at: Pos,
        end: Result<Socket, Connection>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let socket = match end {
            Ok(socket) => socket,
            Err(wire) => return self.open_choices(Whose::Cable(wire), at, window, cx),
        };
        let card = socket.endpoint.node.clone();
        self.open_choices(Whose::Port(socket), at, window, cx);
        let Some(choices) = self.choices() else {
            return self.open_card_menu(&card, at, window, cx);
        };
        let nine = self.nine(choices, cx);
        let top = nine[TOP].as_ref();
        let tap = top.is_some_and(|top| matches!(top.item, Item::Click(_)));
        if let Some(choices) = self.choices_mut() {
            choices.tap = tap;
            choices.now.bloom = Bloom::new(at, choices.since + nine::TAP);
        }
    }

    fn port_choices(&self, socket: &Socket, at: Pos) -> Vec<Choice> {
        let mut list = vec![];
        let click = self.port_click(socket);
        let wired = socket.wired(&self.worker.snapshot);
        let same = matches!(click, Some((_, Some(Edit::Disconnect(_)))));
        if let Some((does, _)) = click {
            let choice = Choice::new(Item::Click(socket.clone()), words::capital(does));
            list.push(match same {
                true => choice.placed(Art::Unplug, RED, TOP),
                false => choice,
            });
        }
        if !same {
            let unplug = Choice::new(Item::Unplug(socket.clone()), "Disconnect");
            list.push(unplug.able(wired));
        }
        if !socket.input {
            let cards = std::slice::from_ref(&socket.endpoint.node);
            let exports = self
                .export_choices(cards, at, Some(&socket.endpoint.port))
                .into_iter();
            let first = list.iter().all(|choice| !choice.able);
            list.extend(exports.map(|choice| match choice.seat {
                _ if first => choice,
                Some(TOP) => choice.seat(3),
                Some(3) => choice.seat(8),
                _ => choice,
            }));
        }
        list
    }

    fn cable_choices(&self, wire: &Connection, page: Page) -> Vec<Choice> {
        if page == Page::Wireless {
            let wires = self.worker.snapshot.graph.connections.iter();
            let all: Vec<_> = wires
                .filter(|other| other.from == wire.from)
                .cloned()
                .collect();
            let one = vec![wire.clone()];
            let count = all.len();
            return vec![
                Choice::new(Item::Wireless(one), "This cable").placed(Art::Radio, YELLOW, TOP),
                Choice::new(Item::Wireless(all), format!("All {count}"))
                    .placed(Art::Radio, ORANGE, 7)
                    .able(count > 1),
            ];
        }
        let end = Socket {
            endpoint: wire.to.clone(),
            input: true,
        };
        let unplug = Choice::new(Item::Unplug(end), "Disconnect");
        let see = |id: &str, text: &str, art, color, seat| {
            Choice::new(Item::See(id.to_owned()), text).placed(art, color, seat)
        };
        vec![
            unplug.placed(Art::Unplug, RED, TOP),
            see(&wire.from.node, "Go to start", Art::End(false), SKY, 3),
            see(&wire.to.node, "Go to end", Art::End(true), GREEN, 5),
            Choice::new(Item::Turn(Page::Wireless), "Use a channel"),
            Choice::new(Item::Insert(wire.clone()), "Insert node"),
        ]
    }

    fn open_selection_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cards = self.groupable();
        let Some(extent) = self.extent(cards.iter().map(String::as_str)) else {
            return self.open_canvas_menu(self.pointer, window, cx);
        };
        let corner = self.camera.project(extent.origin) + pos(24., 24.);
        let view = window.viewport_size();
        let corner = corner.clamp(&pos(0., BAR), &point(view.width, view.height));
        self.open_choices(Whose::Cards(cards), corner, window, cx);
    }

    pub(super) fn open_choices(
        &mut self,
        whose: Whose,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.drop_all();
        self.raise_choices(whose, at, window, cx);
    }

    pub(super) fn open_exports(&mut self, at: Pos, window: &mut Window, cx: &mut Context<Self>) {
        let mut export = Choice::new(Item::Turn(Page::Ship), "Export");
        export.offer(self.ship_choices(cx));
        if !export.able {
            return self.refuse_at(at, NOTHING);
        }
        self.open_choices(Whose::Canvas, at, window, cx);
        let Item::Turn(page) = export.item else {
            return self.take_choice(export.item, window, cx);
        };
        if let Some(choices) = self.choices_mut() {
            choices.now.page = page;
            choices.now.heart = Some(Heart::new(Emblem::Art(export.art), &export.text));
            choices.mark = None;
        }
    }

    pub(super) fn raise_choices(
        &mut self,
        whose: Whose,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut choices = Choices::new(whose, at);
        choices.control = match &choices.whose {
            Whose::Cards(cards) => {
                let control = self.control_at(at);
                control.filter(|control| cards[..] == [self.holder(&control.node)])
            }
            Whose::Text(Writing::Entry) => {
                let entry = self.controls.entry.as_ref();
                let node = entry.map(|entry| &entry.target.target().node);
                let control = self.control_at(at);
                control.filter(|control| node == Some(&control.node))
            }
            _ => None,
        };
        if let Some(entry) = &self.controls.entry
            && choices.control.is_some()
        {
            choices.aside &= entry.buffer.selected().len() < entry.buffer.text.len();
        }
        choices.asked = self.ask_once(&choices.whose, window, cx);
        self.open_popup(at, Face::Choices(Box::new(choices)));
        if self.choices().is_some_and(|choices| {
            let nine = self.nine(choices, cx);
            nine.bare()
        }) {
            self.popup = self.popup.take().and_then(|popup| Some(*popup.under?));
            return;
        }
        self.focus.focus(window, cx);
        self.rescan_stash(cx);
        cx.notify();
    }

    fn ask_once(&self, whose: &Whose, window: &mut Window, cx: &mut gpui::App) -> Asked {
        let mut asked = Asked::default();
        match whose {
            Whose::Canvas => asked.pastes = self.clipped(cx).is_some(),
            Whose::Text(writing) => {
                let held = cx.read_from_clipboard();
                asked.pastes = held.is_some_and(|item| item.text().is_some());
                asked.travels = writing.travels(window, cx);
            }
            Whose::Gemma(_) => asked.licensed = release::licenses().is_some(),
            Whose::Tab(tab) => asked.renames = tabs::may_rename(&tab.path, cx),
            Whose::Thing(thing) => {
                asked.owned = self.owns_thing(thing);
                (asked.renames, asked.removes) = match thing {
                    Thing::Project(path) => (tabs::may_rename(path, cx), self.may_remove(path, cx)),
                    _ => (true, true),
                };
                if let Thing::Project(path) = thing {
                    asked.ships = tabs::ships(path, cx);
                }
            }
            _ => {}
        }
        asked
    }

    pub(in crate::editor) fn offer_steps(
        &mut self,
        wire: WireSource,
        end: Endpoint,
        at: Option<Pos>,
        cx: &mut Context<Self>,
    ) -> bool {
        let steps = self.steps_between(&wire, &end);
        let busy = self.drag.is_some() || self.wire_source.is_some() || self.popup.is_some();
        let socket = || self.socket_point(&end, !wire.from_input());
        let Some(at) = at.or_else(|| Some(self.camera.project(socket()?))) else {
            return false;
        };
        if steps.is_empty() || busy || !self.canvas_focused(cx) {
            return false;
        }
        for saved in steps.iter().filter_map(|(_, saved)| saved.as_ref()) {
            self.ask_cast(saved, cx);
        }
        self.drop_all();
        let choices = Choices::new(Whose::Between(wire, end, steps), at);
        self.open_popup(at, Face::Choices(Box::new(choices)));
        true
    }

    fn wants(&self, wire: &WireSource, end: &Endpoint) -> Option<[plugs::Want; 2]> {
        let want = |wire| plugs::Want::of(wire, &self.worker.snapshot.interfaces);
        Some([want(wire)?, want(&wire.answer(end.clone()))?])
    }

    fn steps(&self) -> impl Iterator<Item = (&str, &gemma::Interface)> {
        let labels = &self.worker.snapshot.project.labels;
        let nodes = library::shelved(&self.worker.library, labels).into_iter();
        let nodes = nodes.filter(|(_, node)| node.listed);
        nodes.map(|(kind, node)| (kind, &node.interface))
    }

    fn steps_between(&self, wire: &WireSource, end: &Endpoint) -> Vec<Between> {
        let Some([from, to]) = self.wants(wire, end) else {
            return vec![];
        };
        let rack = self.rack();
        let made = |kind, wares: &[Ware]| {
            let wares = wares.iter().filter(|ware| ware.trouble.is_none());
            let wares = wares.filter_map(|ware| Some((ware.saved.clone(), ware.ends.clone()?)));
            wares
                .map(move |(saved, ends)| ((kind, Some(saved)), ends))
                .collect::<Vec<_>>()
        };
        let groups = made("", &rack.groups);
        let nodes = self.steps().map(|(kind, spec)| ((kind, None), spec));
        let nodes = nodes.chain(groups.iter().map(|(key, ends)| (key.clone(), &**ends)));
        let mut steps = from.between(&to, nodes);
        let kinds = steps
            .iter()
            .filter_map(|(kind, _)| Some((*kind, rack.kinds.get(*kind)?)));
        let kinds: Vec<_> = kinds.flat_map(|(kind, wares)| made(kind, wares)).collect();
        let kinds = kinds.iter().map(|(key, ends)| (key.clone(), &**ends));
        steps.extend(from.between(&to, kinds));
        steps.truncate(PETALS);
        let steps = steps.into_iter();
        steps
            .map(|(kind, saved)| (kind.to_owned(), saved))
            .collect()
    }

    pub(in crate::editor) fn step_between(
        &self,
        wire: &WireSource,
        end: &Endpoint,
    ) -> Option<(String, String)> {
        let [from, to] = self.wants(wire, end)?;
        let kind = from.step(&to, self.steps())?;
        let name = &self.worker.library.get(kind)?.metadata.name;
        Some((kind.to_owned(), format!("Put {name} between them")))
    }

    fn step_choices(&self, wire: &WireSource, end: &Endpoint, steps: &[Between]) -> Vec<Choice> {
        let steps = steps.iter().filter_map(|step| {
            let item = Item::Between(step.clone(), wire.clone(), end.clone());
            if let Some(saved) = &step.1 {
                return Some(Choice::new(item, saved.name.clone()));
            }
            let node = self.worker.library.get(&step.0)?;
            let choice = Choice::new(item, node.metadata.name.clone());
            Some(choice.icon(node.icon.clone()))
        });
        steps.collect()
    }

    pub(super) fn nine(&self, choices: &Choices, cx: &gpui::App) -> Nine {
        self.nine_of(choices, &choices.now, cx)
    }

    pub(super) fn nine_of(&self, choices: &Choices, level: &Level, cx: &gpui::App) -> Nine {
        let mut list = self.page_choices(choices, level.page, cx);
        for choice in &mut list {
            if let Item::Turn(page) = choice.item {
                choice.offer(self.page_choices(choices, page, cx));
            }
        }
        let heart = level.heart.clone();
        nine::arrange(
            list,
            level.turn,
            heart.unwrap_or_else(|| self.heart(choices)),
        )
    }

    fn page_choices(&self, choices: &Choices, page: Page, cx: &gpui::App) -> Vec<Choice> {
        let at = self.popup.as_ref().map(|popup| popup.at);
        let at = at.unwrap_or(choices.wish);
        match (&choices.whose, page) {
            (_, Page::Playback) => self.playback_choices(),
            (_, Page::Rate) => self.rate_choices(),
            (_, Page::Ship) => self.ship_choices(cx).into(),
            (Whose::Tab(tab), _) => self.tab_choices(tab, choices.asked.renames),
            (Whose::Gemma(newer), _) => {
                let licenses = Choice::new(Item::Licenses, "Licenses");
                let licenses = licenses.able(choices.asked.licensed);
                match newer {
                    true => vec![Choice::new(Item::Version, "New version"), licenses],
                    false => vec![licenses.seat(TOP)],
                }
            }
            (Whose::Start, _) => vec![
                Choice::new(Item::File(File::New), "New project").placed(Art::Sheet, ORANGE, TOP),
                Choice::new(Item::File(File::Open), "Open a file").placed(Art::Open, PINK, 7),
            ],
            (Whose::Library, _) => vec![
                Choice::new(Item::NewNode(Destination::New), "New node"),
                Choice::new(Item::Packages, "Packages"),
            ],
            (Whose::Canvas, _) => self.canvas_choices(choices.asked.pastes),
            (Whose::Cards(cards), Page::Settings) => self.setting_choices(cards),
            (Whose::Cards(cards), Page::Export) => self.export_choices(cards, at, None),
            (Whose::Cards(cards), _) => self.card_choices(cards, choices.control.as_ref(), at),
            (Whose::Thing(thing), _) => self.thing_choices(thing, choices.asked),
            (Whose::Package(owner, name), _) => self.package_choices(owner, name),
            (Whose::Module(path), _) => vec![
                Choice::new(Item::Code(path.clone()), "Edit code").seat(TOP),
                Choice::new(Item::Folder(path.clone()), "Show its folder"),
            ],
            (Whose::Port(socket), _) => self.port_choices(socket, at),
            (Whose::Text(_), Page::Line) => self.line_choices(cx),
            (Whose::Text(_), Page::Letters) => Self::letter_choices(),
            (Whose::Text(writing), _) => {
                self.text_choices(writing, choices.control.as_ref(), choices.asked, cx)
            }
            (Whose::Panel(spot), _) => self.panel_choices(spot),
            (Whose::Cable(wire), page) => self.cable_choices(wire, page),
            (Whose::Between(wire, end, steps), _) => self.step_choices(wire, end, steps),
            (Whose::Channel(id), _) => self.channel_choices(id),
            (Whose::Device(_, choices), _) => choices.clone(),
        }
    }

    fn heart(&self, choices: &Choices) -> Heart {
        let sign = |art, word: &str| Heart::new(Emblem::Art(art), word);
        let project = |path: &Path| sign(Art::Canvas, &projects::title(path));
        let card = |id: &str| {
            let name = self.worker.thing(id).unwrap_or_default();
            let icon = self.node_kind(id).and_then(|kind| self.kind_emblem(kind));
            Heart::new(icon.unwrap_or(Emblem::Art(Art::Group)), &name)
        };
        match &choices.whose {
            Whose::Gemma(_) => Heart::new(Emblem::Gemma, "Gemma"),
            Whose::Start | Whose::Library | Whose::Panel(Spot::Ground) => Heart::default(),
            Whose::Canvas if self.wire_source.is_some() => sign(Art::Cable, "Cable"),
            Whose::Canvas => Heart::default(),
            Whose::Cards(cards) => match &cards[..] {
                [one] => card(one),
                all => Heart::new(Emblem::Count(all.len()), "selected"),
            },
            Whose::Thing(Thing::Node(kind)) => {
                let node = self.worker.library.get(kind);
                let name = node.map_or("", |node| &node.metadata.name);
                Heart::new(
                    self.kind_emblem(kind).unwrap_or(Emblem::Art(Art::Library)),
                    name,
                )
            }
            Whose::Thing(Thing::Saved(saved)) => {
                let kind = self.kinds().home(saved).filter(|_| !saved.is_group());
                let icon = kind.and_then(|kind| self.kind_emblem(kind));
                Heart::new(icon.unwrap_or(Emblem::Art(Art::Group)), &saved.name)
            }
            Whose::Thing(Thing::Project(path)) => project(path),
            Whose::Tab(tab) => project(&tab.path),
            Whose::Package(_, name) => sign(Art::Package, &self.package_name(name)),
            Whose::Module(path) => {
                let name = path.file_name().unwrap_or_default();
                sign(Art::Code, &name.to_string_lossy())
            }
            Whose::Device(target, ..) => card(&target.node),
            Whose::Port(Socket { endpoint, input }) => {
                let spec = self.worker.snapshot.interfaces.get(&endpoint.node);
                let name = spec.map(|spec| spec.name(*input, &endpoint.port));
                let ring = match (input, spec) {
                    (true, Some(spec)) => Ring::input(spec.role(&endpoint.port), false),
                    _ => Ring::output(false),
                };
                let port = Art::Port(ring.color().unwrap_or(FADED));
                sign(port, &name.unwrap_or_default())
            }
            Whose::Cable(_) => sign(Art::Cable, "Cable"),
            Whose::Between(..) => sign(Art::Insert, "Between"),
            Whose::Text(Writing::Code) => sign(Art::Code, "Code"),
            Whose::Text(_) => sign(Art::Letter, "Text"),
            Whose::Channel(id) => self.channel_heart(id),
            Whose::Panel(Spot::Piece(target) | Spot::Title(target)) => {
                sign(Art::Panel, self.panel_name(target))
            }
        }
    }

    fn kind_emblem(&self, kind: &str) -> Option<Emblem> {
        let node = self.worker.library.get(kind)?;
        Some(Emblem::Icon(node.icon.clone(), INK))
    }

    pub(super) fn way_choices(&self) -> Vec<Choice> {
        let ways = [Way::Undo, Way::Redo].map(|way| {
            let step = self.history.name(way);
            let choice = Choice::new(Item::Travel(way), way.name()).keys(way.keys());
            choice.between(step.is_some()).side(step.map(str::to_owned))
        });
        ways.into()
    }

    pub(super) fn clock_choice(&self) -> Choice {
        Choice::new(Item::Turn(Page::Playback), "Playback").side(Some(self.time()))
    }

    fn canvas_choices(&self, pastes: bool) -> Vec<Choice> {
        let rest = [
            Choice::new(Item::AddNode, "New node").keys("Tab"),
            Choice::new(Item::Transfer(Transfer::Paste), "Paste")
                .keys("Ctrl+V")
                .between(pastes),
            match self.open_group() {
                Some(_) => Choice::new(Item::Leave, "Leave group").keys("Esc"),
                None => Choice::new(Item::Panel, "Panel"),
            },
            self.clock_choice(),
            Choice::new(Item::Channels, "Channels"),
        ];
        self.way_choices().into_iter().chain(rest).collect()
    }

    fn playback_choices(&self) -> Vec<Choice> {
        let status = &self.worker.status;
        let sound = status.fault.is_none();
        let (art, play) = match status.runs() {
            true => (Art::Pause, "Pause"),
            false => (Art::Play, "Play"),
        };
        let near = |faster: bool| {
            let mut speeds = SPEEDS.into_iter();
            match faster {
                true => speeds.find(|speed| *speed > status.rate),
                false => speeds.rfind(|speed| *speed < status.rate),
            }
        };
        let speed = |faster, text: &str, way, color, seat| {
            let next = near(faster);
            let choice = Choice::new(Item::Speed(next.unwrap_or(status.rate)), text);
            let choice = choice
                .placed(Art::Gauge(way), color, seat)
                .kept(sound && next.is_some());
            choice.side(next.map(|speed| format!("{speed}×")))
        };
        let hz = self.worker.snapshot.graph.ticks;
        vec![
            Choice::new(Item::Reset, "To the start"),
            Choice::new(Item::Play, play)
                .art(art)
                .keys("Space")
                .able(sound)
                .side(Some(self.time())),
            Choice::new(Item::Step, "One step").able(sound),
            speed(false, "Slower", -1, PINK, 3),
            speed(true, "Faster", 1, RED, 5),
            Choice::new(Item::Turn(Page::Rate), "Steps").side(Some(format!("{hz} a second"))),
            Choice {
                chosen: status.rate == 1.,
                ..Choice::new(Item::Speed(1.), "Normal")
                    .placed(Art::Gauge(0), YELLOW, 7)
                    .able(sound)
                    .side(Some(format!("{}×", status.rate)))
            },
        ]
    }

    fn rate_choices(&self) -> Vec<Choice> {
        let hz = self.worker.snapshot.graph.ticks;
        let rates = RATES.map(|(rate, bars, color, seat)| Choice {
            chosen: hz == rate,
            ..Choice::new(Item::Hertz(rate), format!("{rate} a second")).placed(
                Art::Bars(bars),
                color,
                seat,
            )
        });
        rates.into()
    }

    fn ship_choices(&self, cx: &gpui::App) -> [Choice; 2] {
        let free = !self.file_bar.read(cx).busy();
        let shapes = self.worker.snapshot.interfaces.values();
        let mut shapes = shapes.flat_map(|spec| spec.outputs.values());
        let drawn = shapes.any(gemma::Shape::is_picture);
        let program = Choice::new(Item::File(File::Export), "Program")
            .able(free && self.shipping().is_none());
        let program = match self.presentation() {
            Presentation::Ready => program,
            Presentation::Unseen => program.under(UNSEEN.into()),
            Presentation::None => program.able(false),
        };
        [
            program,
            Choice::new(Item::Web, "Web page").able(free && drawn),
        ]
    }

    pub(in crate::editor) fn ships(&self, cx: &gpui::App) -> bool {
        self.ship_choices(cx).iter().any(|way| way.able)
    }

    fn tab_choices(&self, tab: &Tab, renames: bool) -> Vec<Choice> {
        let deed = |deed, text: &str, keys| {
            let choice = Choice::new(Item::Tab(tab.id, deed), text);
            choice.keys(if tab.front { keys } else { "" })
        };
        let export = match tab.front {
            true => Choice::new(Item::Turn(Page::Ship), "Export"),
            false => deed(Deed::Export, "Export", "").able(tab.ships),
        };
        vec![
            deed(Deed::Rename, "Rename", "F2").able(renames),
            deed(Deed::SaveAs, "Save as", "Ctrl+Shift+S"),
            Choice::new(Item::Folder(tab.path.clone()), "Show its folder").placed(
                Art::Folder,
                YELLOW,
                7,
            ),
            export,
        ]
    }

    pub(in crate::editor) fn open_about(
        &mut self,
        newer: bool,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_choices(Whose::Gemma(newer), at, window, cx);
    }

    pub(in crate::editor) fn open_tab_menu(
        &mut self,
        tab: Tab,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_choices(Whose::Tab(tab), at, window, cx);
    }

    pub(super) fn choices_key(
        &mut self,
        stroke: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let first = !self.held_key.repeats;
        let Some(choices) = self.choices_mut() else {
            return false;
        };
        choices.held = false;
        let Some(choices) = self.choices() else {
            return false;
        };
        let mark = choices.mark;
        let deep = !choices.stem.is_empty();
        let plain = !stroke.modifiers.modified();
        match stroke.key.as_str() {
            "backspace" if first && plain && deep => self.step_back(cx),
            "escape" | "f10" | "menu" if first => self.shut_popup(window, cx),
            key @ ("up" | "down" | "left" | "right") if plain => self.move_mark(key),
            key => {
                let marked = matches!(key, "enter" | "return" | "space") && plain;
                let keys = pressed(stroke);
                let nine = self.nine(choices, cx);
                let called = |at: &usize| {
                    let choice = nine[*at].as_ref();
                    choice.is_some_and(|choice| choice.keys == keys)
                };
                match mark
                    .filter(|at| marked && *at != HUB)
                    .or_else(|| (0..9).find(called))
                {
                    Some(at) if first => {
                        let spot = choices.now.bloom.spot(at);
                        self.take_tile(at, spot, window, cx);
                    }
                    None if !marked => return false,
                    _ => {}
                }
            }
        }
        true
    }

    pub(super) fn move_mark(&mut self, key: &str) {
        let mark = self
            .choices()
            .and_then(|choices| nine::step(&choices.now.bloom.form, choices.mark, key));
        if let Some(choices) = self.choices_mut() {
            (choices.mark, choices.moved) = (mark, false);
            choices.from = choices.pointer;
        }
    }

    pub(super) fn take_choice(&mut self, item: Item, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.popup.as_ref().map(|popup| popup.at) else {
            return;
        };
        let held = self.wire_source.is_some() && self.laid.is_some();
        if !self.stays_after(&item) {
            self.shut_popup(window, cx);
        }
        if held && !matches!(item, Item::AddNode) {
            self.cancel_wire();
        }
        let view = window.viewport_size();
        match item {
            Item::Turn(_) | Item::More => {}
            Item::Leave => self.leave_group(),
            Item::Reset => self.worker.queue(Edit::Transport(Command::Reset)),
            Item::Play => self.worker.play_or_pause(),
            Item::Step => self.worker.queue(Edit::Transport(Command::Step)),
            Item::Speed(rate) => self.worker.queue(Edit::Transport(Command::Rate(rate))),
            Item::Hertz(hz) if hz == self.worker.snapshot.graph.ticks => {}
            Item::Hertz(hz) => self.worker.queue(Edit::Ticks(hz)),
            Item::Travel(way) => self.travel(way, cx),
            Item::File(command) => self
                .file_bar
                .update(cx, |bar, cx| bar.command(command, window, cx)),
            Item::NewNode(home) => self.new_node(home, window, cx),
            Item::Packages => self.open_packages(window, cx),
            Item::Package(action) => self.manage(action),
            Item::Sure(action) => self.ask_package(action, at),
            Item::Ask(want, owner) => self.name_package(want, owner, None, at, window, cx),
            Item::AddNode if held => self.lay_wire(at, window, cx),
            Item::AddNode => self.toggle_library(false, Some(at), window, cx),
            Item::Transfer(transfer) => self.transfer_cards(transfer, Some(at), view, cx),
            Item::Channels => self.open_channels(None, at, window, cx),
            Item::Channel(ask, id) => self.ask_channel(ask, id, at, window, cx),
            Item::Wireless(wires) => self.make_wireless(wires, window.viewport_size()),
            Item::Insert(wire) => self.insert_node(wire, at, window, cx),
            Item::Open(group) => self.enter_group(&group, view),
            Item::Name(card) => self.begin_rename(&card),
            Item::Group => self.group_selection(),
            Item::Independent(id) => self.worker.queue(Edit::Independent(id)),
            Item::Ungroup => self.ungroup_selection(),
            Item::Replace => self.toggle_library(true, None, window, cx),
            Item::Deselect(id) => {
                self.selected.remove(&id);
            }
            Item::Duplicate => self.duplicate_cards(),
            Item::Delete => self.delete(),
            Item::Factory(nodes) => self.worker.queue(Edit::Reset(nodes)),
            Item::Wear(id, saved) => {
                let goal = Goal::Apply(id);
                self.worker.queue(Edit::Fit(Box::new(Fit { saved, goal })));
            }
            Item::Save(cards) => self.name_saved(cards, at, window, cx),
            Item::Order(errand, from) => self.begin_order(errand, from, window, cx),
            Item::Web => {
                if let Some(from) = self.pictured() {
                    self.begin_order(Errand::Page, from, window, cx);
                }
            }
            Item::Lay(errand, drawing) => self.lay_on_cel(errand, drawing, view),
            Item::Record(id) => self.name_length(id, at, window, cx),
            Item::StopFilm => self.stop_export(true, cx),
            Item::Browse(kind) => self.browse_variants(kind, window, cx),
            Item::Place(thing) => self.place_thing(&thing, window, cx),
            Item::Edit(kind, card) => self.edit_node(&kind, card, window, cx),
            Item::Code(path) => self.edit_file(path, window, cx),
            Item::Put(kind) => self.put_in_library(&kind, at, cx),
            Item::Take(kind) => self.take_from_library(&kind, at, cx),
            Item::Rename(thing) => self.rename_thing(thing, at, window, cx),
            Item::Copy(project) => self.copy_project(project, at, cx),
            Item::Export(project) => cx.emit(TabEvent::Exports(project)),
            Item::Folder(path) => cx.reveal_path(&path),
            Item::Remove(thing) => self.throw_away(thing, at, cx),
            Item::Device(target, name) => {
                self.worker
                    .set_field(&target.node, &target.key, name.into());
            }
            Item::Click(socket) => match self.port_click(&socket) {
                Some((_, Some(edit))) => self.worker.queue(edit),
                Some((_, None)) => self.toggle_port(socket, cx),
                None => {}
            },
            Item::Unplug(socket) => self.worker.queue(Edit::Disconnect(socket)),
            Item::Between((kind, saved), wire, end) => {
                self.put_between(kind, saved, wire, end, view);
            }
            Item::Strike(writing, key) => self.strike(&writing, key, window, cx),
            Item::Line(edit) => self.edit_line(edit, window, cx),
            Item::Letters(delta) => self.change_letters(delta, window, cx),
            Item::See(id) => self.look_at(&HashSet::from([id])),
            Item::Screen(target, address, position) => {
                self.choose_screen(target, address, position, at, window, cx)
            }
            Item::Panel => self.turn_panel(cx),
            Item::Mount(target) => self.mount(target, cx),
            Item::Unmount(target) => self.unmount(&target, cx),
            Item::Print(target, heading) => self.begin_print(target, heading),
            Item::Lift(target) => self.lift(target, cx),
            Item::Size(target, wide) => self.resize_piece(target, wide, cx),
            Item::Card(node) => {
                self.turn_panel(cx);
                self.visit(&node, window.viewport_size());
            }
            Item::Clear(target) => self.clear_zone(&target, cx),
            Item::Tidy => self.tidy_panel(cx),
            Item::Tab(id, deed) => cx.emit(TabEvent::Does(id, deed, at)),
            Item::Version => cx.emit(TabEvent::Version),
            Item::Licenses => {
                if let Some(folder) = release::licenses() {
                    cx.open_with_system(&folder);
                }
            }
        }
        cx.notify();
    }

    pub(super) fn canvas_key(
        &mut self,
        key: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.canvas_free() {
            return false;
        }
        let (held, first) = (key.modifiers, !self.held_key.repeats);
        let view = window.viewport_size();
        let cards = !self.groupable().is_empty();
        let transfer = Transfer::of(key).filter(|transfer| cards || *transfer == Transfer::Paste);
        if let Some(transfer) = transfer {
            if first {
                self.transfer_cards(transfer, Some(self.pointer), view, cx);
            }
            return true;
        }
        let command = held.secondary(cx) && held.number_of_modifiers() == 1;
        let menu = key.key == "menu" || held.shift && held.number_of_modifiers() == 1;
        match key.key.as_str() {
            "f10" if !held.modified() && first => self.open_canvas_menu(self.pointer, window, cx),
            "menu" | "f10" if menu && first => self.open_selection_menu(window, cx),
            "f2" if !held.modified() && first && self.selected.is_empty() => {
                cx.emit(TabEvent::Names);
            }
            "a" if command && first => self.select_all_cards(),
            "d" if command && first => self.duplicate_cards(),
            "f" | "home" if !held.modified() && first => {
                self.frame_cards(key.key == "f" && !self.selected.is_empty(), view);
            }
            "menu" | "f10" | "a" | "d" | "f" | "home" => return !first,
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_flower_needs_two_available_choices() {
        let export = |program, web| {
            let mut export = Choice::new(Item::Turn(Page::Ship), "Export");
            export.offer([
                Choice::new(Item::File(File::Export), "Program").able(program),
                Choice::new(Item::Web, "Web page").able(web),
            ]);
            export
        };
        assert!(!export(false, false).able);
        assert!(export(true, true).item.leads());
        let one = export(false, true);
        assert!(matches!(one.item, Item::Web));
        assert_eq!(one.text, "Export");
        assert_eq!(one.side.as_deref(), Some("Web page"));
    }

    #[test]
    fn a_pressed_key_reads_as_it_stands_in_the_menu() {
        for (stroke, keys) in [
            ("ctrl-shift-g", "Ctrl+Shift+G"),
            ("ctrl-c", "Ctrl+C"),
            ("shift-tab", "Shift+Tab"),
            ("delete", "Del"),
            ("f2", "F2"),
            ("space", "Space"),
        ] {
            assert_eq!(pressed(&Keystroke::parse(stroke).unwrap()), keys);
        }
    }
}
