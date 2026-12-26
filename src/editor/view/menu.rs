use super::{
    art::Art,
    authoring::packages::Want,
    files::{Command as File, Errand, TOP},
    flower::{Bloom, HUB, Nine},
    library::Ware,
    palette::{CREAM, GREEN, INK, ORANGE, PINK, RED, ROYAL, SKY, VIOLET, YELLOW},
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
    playback::Command,
    plugs,
    projects::home,
    stash::{Fit, Goal, Saved},
    surface::Outlet,
    tabs::{self, TabEvent},
};
use crate::release;
use gpui::Keystroke;
use std::{path::PathBuf, sync::Arc};

const PETALS: usize = 8;
const NO_EXPORT: &str = "Needs a picture, a panel or a Virtual Webcam";
const SPEEDS: [f64; 5] = [0.25, 0.5, 1., 2., 4.];
const RATES: [(u32, u8, u32, usize); 4] = [
    (60, 3, SKY, 1),
    (120, 5, PINK, 3),
    (240, 8, YELLOW, 5),
    (1000, 13, CREAM, 7),
];

pub(super) type Between = (String, Option<Arc<Saved>>);

pub(super) enum Whose {
    Start,
    Library,
    Canvas,
    Cards(Vec<String>),
    Thing(Thing),
    Package(String, String),
    Module(PathBuf),
    Device(Target, Outlet, Vec<String>),
    Port(Socket),
    Cable(Connection),
    Between(WireSource, Endpoint, Vec<Between>),
    Text(Writing),
    Channel(String),
    Panel(Spot),
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Page {
    First,
    Playback,
    Rate,
    Project,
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
    own: bool,
    pastes: bool,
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
            own: false,
            pastes: false,
        }
    }
}

#[derive(Clone)]
pub(super) enum Item {
    Turn(Page),
    More,
    Shut,
    Reset,
    Play,
    Step,
    Speed(f64),
    Hertz(u32),
    Travel(Way),
    File(File),
    NewNode(Destination),
    Packages,
    Away,
    About,
    Package(Action),
    Sure(Action),
    Ask(Want, String),
    AddNode,
    Transfer(Transfer),
    Channels,
    Channel(Ask, String),
    Wireless(Vec<Connection>),
    Insert(Connection),
    Frame(bool),
    Leave,
    Open(String),
    Name(String),
    Group,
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
    Screen(Target),
    Panel,
    Mount(Target),
    Unmount(Target),
    Print(Target, bool),
    Lift(Target),
    Size(Target, u16),
    Card(String),
    Clear(Target),
    Tidy,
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
        match self {
            Self::Turn(page) => *page != Page::First,
            item => matches!(item, Self::More),
        }
    }

    fn look(&self) -> (Art, u32, Option<usize>) {
        let (art, color, seat) = match self {
            Self::Travel(Way::Undo) => (Art::Undo, PINK, 0),
            Self::Transfer(Transfer::Cut) => (Art::Cut, ORANGE, 0),
            Self::Reset => (Art::Start, SKY, 0),
            Self::File(File::SaveAs) => (Art::SaveAs, GREEN, 0),
            Self::Factory(_) => (Art::Factory, ORANGE, 0),
            Self::Transfer(Transfer::Copy) => (Art::Copy, SKY, 1),
            Self::Transfer(Transfer::Paste) => (Art::Paste, SKY, 1),
            Self::Play => (Art::Play, VIOLET, 1),
            Self::Save(_) => (Art::Save, GREEN, 1),
            Self::Travel(Way::Redo) => (Art::Redo, PINK, 2),
            Self::Step => (Art::Step, GREEN, 2),
            Self::File(File::New) => (Art::Sheet, RED, 2),
            Self::Replace => (Art::Replace, PINK, 2),
            Self::Name(_) => (Art::Rename, PINK, 2),
            Self::Deselect(_) => (Art::Off, PINK, 2),
            Self::Leave | Self::Away => (Art::Leave, ROYAL, 3),
            Self::About => (Art::Gem, CREAM, 7),
            Self::Panel => (Art::Panel, ROYAL, 3),
            Self::File(File::Open) => (Art::Open, YELLOW, 3),
            Self::Open(_) => (Art::Enter, ROYAL, 3),
            Self::Group => (Art::Group, ROYAL, 3),
            Self::Edit(..) | Self::Code(_) => (Art::Code, ROYAL, 3),
            Self::Order(Errand::Picture, _) | Self::Lay(Errand::Picture, _) => {
                (Art::Picture, SKY, 3)
            }
            Self::Turn(Page::First) => (Art::Back, INK, HUB),
            Self::Shut => (Art::Close, INK, HUB),
            Self::AddNode | Self::NewNode(_) => (Art::Plus, RED, HUB),
            Self::Place(_) => (Art::Plus, VIOLET, HUB),
            Self::Mount(_) => (Art::Panel, CREAM, HUB),
            Self::Unmount(_) => (Art::Off, CREAM, HUB),
            Self::Print(..) => (Art::Rename, PINK, 1),
            Self::Lift(_) => (Art::Move, YELLOW, 3),
            Self::Card(_) => (Art::Card, SKY, 7),
            Self::Clear(_) => (Art::Off, CREAM, 7),
            Self::Tidy => (Art::Tidy, GREEN, 5),
            Self::Copy(_) => (Art::Duplicate, VIOLET, 3),
            Self::Duplicate => (Art::Duplicate, VIOLET, HUB),
            Self::Frame(_) => (Art::Frame, GREEN, 5),
            Self::Folder(_) => (Art::Folder, YELLOW, 5),
            Self::Click(_) => (Art::Plug, VIOLET, HUB),
            Self::Unplug(_) => (Art::Unplug, RED, 7),
            Self::Order(Errand::Page, _) | Self::Lay(Errand::Page, _) => (Art::Globe, GREEN, 7),
            Self::Order(..) | Self::Lay(..) => (Art::Film, ORANGE, 5),
            Self::Web => (Art::Globe, GREEN, 3),
            Self::StopFilm => (Art::Stop, RED, 5),
            Self::Turn(Page::Project) => (Art::Folder, YELLOW, 6),
            Self::Turn(Page::Settings) => (Art::Settings, YELLOW, 6),
            Self::Turn(Page::Wireless) => (Art::Radio, YELLOW, 1),
            Self::Turn(Page::Rate) => (Art::Bars(6), CREAM, 6),
            Self::Rename(_) => (Art::Rename, PINK, 6),
            Self::Turn(Page::Playback) => (Art::Play, VIOLET, 7),
            Self::File(File::Save) => (Art::Save, ORANGE, 7),
            Self::Delete | Self::Remove(_) => (Art::Bin, RED, 7),
            Self::Channels => (Art::Radio, CREAM, 8),
            Self::Wireless(_) => (Art::Radio, YELLOW, 1),
            Self::Insert(_) => (Art::Insert, PINK, 7),
            Self::File(File::StartPage) => (Art::Home, SKY, 1),
            Self::File(File::Export) => (Art::Export, VIOLET, 5),
            Self::Export(_) => (Art::Export, ORANGE, 2),
            Self::File(File::Close) => (Art::Close, CREAM, 8),
            Self::Turn(Page::Export) => (Art::Export, CREAM, 8),
            Self::Turn(Page::Ship) => (Art::Export, VIOLET, 5),
            Self::Ungroup => (Art::Ungroup, CREAM, 8),
            Self::Browse(_) => (Art::Library, SKY, 8),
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
            Self::Packages | Self::Ask(..) => Art::Package,
            Self::Put(_) => Art::Library,
            Self::Take(_) => Art::Save,
            Self::Screen(_) => Art::Screen,
            Self::Device(..) => Art::Plug,
            _ => Art::More,
        }
    }
}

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
            chosen: false,
        }
    }

    pub fn back((art, color): (Art, u32)) -> Self {
        let back = Self::new(Item::Turn(Page::First), "");
        back.placed(art, color, HUB).under("Back".into())
    }

    pub fn close() -> Self {
        Self::new(Item::Shut, "")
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

    pub fn side(self, side: Option<String>) -> Self {
        Self { side, ..self }
    }

    pub fn under(self, under: String) -> Self {
        let under = Some(under);
        Self { under, ..self }
    }

    pub fn unless(self, trouble: Option<String>) -> Self {
        Self {
            able: trouble.is_none(),
            under: trouble,
            ..self
        }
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
        self.open_choices(Whose::Port(socket), at, window, cx);
        let nine = self.choices().map(|choices| self.nine(choices, cx));
        let tap = nine.is_some_and(|nine| {
            !matches!(
                nine[HUB],
                Some(Choice {
                    item: Item::Shut,
                    ..
                })
            )
        });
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
                true => choice.placed(Art::Unplug, RED, HUB),
                false => choice,
            });
        }
        if !same {
            let unplug = Choice::new(Item::Unplug(socket.clone()), "Disconnect");
            list.push(unplug.able(wired));
        }
        if !socket.input {
            list.extend(self.export_choices(std::slice::from_ref(&socket.endpoint.node), at));
        }
        list
    }

    fn cable_choices(&self, wire: &Connection, page: Page) -> Vec<Choice> {
        let wires = self.worker.snapshot.graph.connections.iter();
        let all: Vec<_> = wires
            .filter(|other| other.from == wire.from)
            .cloned()
            .collect();
        let one = vec![wire.clone()];
        if page == Page::Wireless {
            let count = all.len();
            return vec![
                Choice::new(Item::Wireless(one), "This cable").placed(Art::Radio, YELLOW, 3),
                Choice::new(Item::Wireless(all), format!("All {count}")).placed(
                    Art::Radio,
                    ORANGE,
                    5,
                ),
            ];
        }
        let air = match all.len() {
            1 => Choice::new(Item::Wireless(one), "Wireless"),
            _ => Choice::new(Item::Turn(Page::Wireless), "Wireless"),
        };
        let end = Socket {
            endpoint: wire.to.clone(),
            input: true,
        };
        let unplug = Choice::new(Item::Unplug(end), "Disconnect");
        let see = |id: &str, text: &str, art, color, seat| {
            Choice::new(Item::See(id.to_owned()), text).placed(art, color, seat)
        };
        vec![
            unplug.placed(Art::Unplug, RED, HUB),
            see(&wire.from.node, "Go to start", Art::Back, SKY, 3),
            see(&wire.to.node, "Go to end", Art::Step, GREEN, 5),
            air,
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
        if !self.ship_choices(cx).iter().any(|way| way.able) {
            return self.refuse_at(at, NO_EXPORT);
        }
        self.open_choices(Whose::Canvas, at, window, cx);
        if let Some(choices) = self.choices_mut() {
            choices.now.page = Page::Ship;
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
        choices.own = self.file().and_then(home::own).is_some();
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
        let canvas = matches!(choices.whose, Whose::Canvas);
        choices.pastes = canvas && (self.clipped(cx).is_some() || self.clipped_files(cx).is_some());
        self.open_popup(at, Face::Choices(Box::new(choices)));
        self.mark_first(cx);
        self.focus.focus(window, cx);
        self.rescan_stash(cx);
        cx.notify();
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
        let socket = || self.try_socket_point(&end, !wire.from_input());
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
        self.mark_first(cx);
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

    pub(super) fn mark_first(&mut self, cx: &gpui::App) {
        let mark = self.choices().and_then(|choices| {
            let nine = self.nine(choices, cx);
            nine::able(&nine, HUB).then_some(HUB)
        });
        if let Some(choices) = self.choices_mut() {
            choices.mark = mark;
        }
    }

    pub(super) fn nine(&self, choices: &Choices, cx: &gpui::App) -> Nine {
        self.nine_of(choices, &choices.now, cx)
    }

    pub(super) fn nine_of(&self, choices: &Choices, level: &Level, cx: &gpui::App) -> Nine {
        let at = self.popup.as_ref().map(|popup| popup.at);
        let at = at.unwrap_or(choices.wish);
        let list = match (&choices.whose, level.page) {
            (_, Page::Playback) => self.playback_choices(),
            (_, Page::Rate) => self.rate_choices(),
            (_, Page::Project) => self.project_choices(choices.own, cx),
            (_, Page::Ship) => self.ship_choices(cx).into(),
            (Whose::Start, _) => vec![
                Choice::new(Item::File(File::New), "New project").placed(Art::Sheet, RED, HUB),
                Choice::new(Item::File(File::Open), "Browse"),
                Choice::new(Item::About, format!("Gemma {}", release::name())),
            ],
            (Whose::Library, _) => vec![
                Choice::new(Item::NewNode(Destination::New), "New node"),
                Choice::new(Item::Packages, "Packages"),
                Choice::new(Item::Away, "Close library"),
            ],
            (Whose::Canvas, _) => self.canvas_choices(choices.pastes),
            (Whose::Cards(cards), Page::Settings) => self.setting_choices(cards),
            (Whose::Cards(cards), Page::Export) => self.export_choices(cards, at),
            (Whose::Cards(cards), _) => self.card_choices(cards, choices.control.as_ref(), at),
            (Whose::Thing(thing), _) => self.thing_choices(thing, cx),
            (Whose::Package(owner, name), _) => self.package_choices(owner, name),
            (Whose::Module(path), _) => vec![
                Choice::new(Item::Code(path.clone()), "Edit code"),
                Choice::new(Item::Folder(path.clone()), "Show its folder"),
            ],
            (Whose::Port(socket), _) => self.port_choices(socket, at),
            (Whose::Text(_), Page::Line) => self.line_choices(cx),
            (Whose::Text(_), Page::Letters) => Self::letter_choices(),
            (Whose::Text(writing), _) => self.text_choices(writing, choices.control.as_ref(), cx),
            (Whose::Panel(spot), _) => self.panel_choices(spot),
            (Whose::Cable(wire), page) => self.cable_choices(wire, page),
            (Whose::Between(wire, end, steps), _) => self.step_choices(wire, end, steps),
            (Whose::Channel(id), _) => self.channel_choices(id),
            (Whose::Device(target, of, found), _) => self.device_choices(target, *of, found),
        };
        nine::arrange(list, level.turn, level.heart)
    }

    pub(super) fn way_choices(&self) -> Vec<Choice> {
        let ways = [Way::Undo, Way::Redo].map(|way| {
            let step = self.history.name(way);
            let choice = Choice::new(Item::Travel(way), way.name()).keys(way.keys());
            choice.able(step.is_some()).side(step.map(str::to_owned))
        });
        ways.into()
    }

    pub(super) fn clock_choice(&self) -> Choice {
        let clock = Choice::new(Item::Turn(Page::Playback), "Playback");
        let runs = self.worker.status.runs();
        let clock = clock.art(if runs { Art::Pause } else { Art::Play });
        clock.side(Some(self.time()))
    }

    fn canvas_choices(&self, pastes: bool) -> Vec<Choice> {
        let cards = self.canvas_cards().any(|id| !self.is_end(id));
        let rest = [
            Choice::new(Item::AddNode, "New node").keys("Tab"),
            Choice::new(Item::Transfer(Transfer::Paste), "Paste")
                .keys("Ctrl+V")
                .able(pastes),
            match self.open_group() {
                Some(_) => Choice::new(Item::Leave, "Leave group").keys("Esc"),
                None => Choice::new(Item::Panel, "Panel"),
            },
            Choice::new(Item::Frame(false), "Frame all")
                .keys("Home")
                .able(cards),
            Choice::new(Item::Turn(Page::Project), "Project"),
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
                .able(sound && next.is_some());
            choice.side(next.map(|speed| format!("{speed}×")))
        };
        let hz = self.worker.snapshot.graph.simulation_hz;
        vec![
            Choice::new(Item::Reset, "To the start"),
            Choice::new(Item::Play, play)
                .art(art)
                .keys("Space")
                .able(sound)
                .side(Some(self.time())),
            Choice::new(Item::Step, "One step")
                .keys("Right")
                .able(sound && !self.worker.will_run()),
            speed(false, "Slower", -1, PINK, 3),
            speed(true, "Faster", 1, RED, 5),
            Choice::new(Item::Turn(Page::Rate), "Rate").side(Some(format!("{hz} Hz"))),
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
        let hz = self.worker.snapshot.graph.simulation_hz;
        let rates = RATES.map(|(rate, bars, color, seat)| Choice {
            chosen: hz == rate,
            ..Choice::new(Item::Hertz(rate), format!("{rate} Hz")).placed(
                Art::Bars(bars),
                color,
                seat,
            )
        });
        rates.into()
    }

    fn ship_choices(&self, cx: &gpui::App) -> [Choice; 2] {
        let (free, shows) = (!self.file_bar.read(cx).busy(), self.is_a_show());
        let shapes = self.worker.snapshot.interfaces.values();
        let mut shapes = shapes.flat_map(|spec| spec.outputs.values());
        let drawn = shapes.any(|shape| matches!(shape, gemma::Shape::Texture { .. }));
        let way = |item, text, able, fits, needs: &str| {
            let way = Choice::new(item, text).able(free && able && fits);
            if fits { way } else { way.under(needs.into()) }
        };
        let needs = "Needs a panel, a Screen or a Virtual Webcam";
        let ready = self.ship.is_none();
        [
            way(Item::File(File::Export), "Program", ready, shows, needs),
            way(Item::Web, "Web page", true, drawn, "Needs a picture"),
        ]
    }

    fn project_choices(&self, own: bool, cx: &gpui::App) -> Vec<Choice> {
        let bar = self.file_bar.read(cx);
        let files = File::ALL.map(|file| {
            if file == File::Export {
                let export = Choice::new(Item::Turn(Page::Ship), "Export");
                let able = self.ship_choices(cx).iter().any(|way| way.able);
                let export = export.able(able);
                return if able {
                    export
                } else {
                    export.under(NO_EXPORT.into())
                };
            }
            let name = file.name().trim_end_matches('…');
            let name = name.trim_end_matches(" project");
            let choice = Choice::new(Item::File(file), name);
            let able = matches!(file, File::StartPage | File::Close) || !bar.busy();
            choice.keys(file.keys()).able(able)
        });
        let (name, folder) = bar.about();
        let rename = self.file().map(|path| {
            let rename = Item::Rename(Thing::Project(path.to_owned()));
            let rename = Choice::new(rename, "Rename").keys("F2").side(Some(name));
            rename.able(own && !bar.busy()).under(folder)
        });
        files.into_iter().chain(rename).collect()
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
            "backspace" if first && plain && deep => self.take_tile(HUB, self.pointer, window, cx),
            "escape" | "f10" | "menu" if first => self.shut_popup(window, cx),
            key @ ("up" | "down" | "left" | "right") if plain => self.move_mark(key, cx),
            key => {
                let marked = matches!(key, "enter" | "return" | "space") && plain;
                let keys = pressed(stroke);
                let nine = self.nine(choices, cx);
                let called = |at: &usize| {
                    let choice = nine[*at].as_ref();
                    choice.is_some_and(|choice| choice.keys == keys)
                };
                match mark.filter(|_| marked).or_else(|| (0..9).find(called)) {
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

    pub(super) fn move_mark(&mut self, key: &str, cx: &mut Context<Self>) {
        let mark = self.choices().and_then(|choices| {
            let nine = self.nine(choices, cx);
            nine::step(&nine, choices.mark, key)
        });
        if let Some(choices) = self.choices_mut() {
            choices.mark = mark;
        }
    }

    pub(super) fn take_choice(&mut self, item: Item, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.popup.as_ref().map(|popup| popup.at) else {
            return;
        };
        if !self.stays_after(&item) {
            self.shut_popup(window, cx);
        }
        let view = window.viewport_size();
        match item {
            Item::Turn(_) | Item::More | Item::Shut => {}
            Item::Leave => self.leave_group(),
            Item::Reset => self.worker.queue(Edit::Transport(Command::Reset)),
            Item::Play => self.worker.play_or_pause(),
            Item::Step => self.worker.queue(Edit::Transport(Command::Step)),
            Item::Speed(rate) => self.worker.queue(Edit::Transport(Command::Rate(rate))),
            Item::Hertz(hz) if hz == self.worker.snapshot.graph.simulation_hz => {}
            Item::Hertz(hz) => self.worker.queue(Edit::SimulationHz(hz)),
            Item::Travel(way) => self.travel(way, cx),
            Item::File(command) => self
                .file_bar
                .update(cx, |bar, cx| bar.command(command, window, cx)),
            Item::NewNode(home) => self.new_node(home, window, cx),
            Item::Packages => self.open_packages(window, cx),
            Item::Away => self.shut_library(window, cx),
            Item::About => super::offer::look(cx),
            Item::Package(action) => self.manage(action),
            Item::Sure(action) => self.ask_package(action, at),
            Item::Ask(want, owner) => self.name_package(want, owner, None, at, window, cx),
            Item::AddNode => self.toggle_library(false, Some(at), window, cx),
            Item::Transfer(transfer) => self.transfer_cards(transfer, Some(at), view, cx),
            Item::Channels => self.open_channels(None, at, window, cx),
            Item::Channel(ask, id) => self.ask_channel(ask, id, at, window, cx),
            Item::Wireless(wires) => self.make_wireless(wires, window.viewport_size()),
            Item::Insert(wire) => self.insert_node(wire, at, window, cx),
            Item::Frame(selection) => self.frame_cards(selection, view),
            Item::Open(group) => self.enter_group(&group, view),
            Item::Name(card) => self.begin_rename(&card),
            Item::Group => self.group_selection(),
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
            Item::StopFilm => self.stop_film(cx),
            Item::Browse(kind) => self.browse_variants(kind, window, cx),
            Item::Place(thing) => self.place_thing(&thing, window, cx),
            Item::Edit(kind, card) => self.edit_node(&kind, card, window, cx),
            Item::Code(path) => self.edit_file(path, window, cx),
            Item::Put(kind) => self.put_in_library(&kind, at, cx),
            Item::Take(kind) => self.take_from_library(&kind, at, cx),
            Item::Rename(thing) => self.rename_thing(thing, at, window, cx),
            Item::Copy(project) => self.copy_project(project, at, cx),
            Item::Export(project) if tabs::is_open(&project, cx) => {
                cx.emit(TabEvent::Exports(project));
            }
            Item::Export(project) => self.open_to_export(project, window, cx),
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
            Item::Screen(target) => self.choose_screen(target, at, window, cx),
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
                let own = self.file().filter(|path| home::own(path).is_some());
                if let Some(path) = own.filter(|_| !self.file_bar.read(cx).busy()) {
                    let thing = Thing::Project(path.to_owned());
                    self.rename_thing(thing, pos(ADD_INSET, TOP), window, cx);
                }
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
