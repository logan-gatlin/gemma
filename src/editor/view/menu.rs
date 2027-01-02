use super::{
    art::Art,
    authoring::packages::Want,
    files::{Command as File, Errand, Laid},
    flower::{Bloom, HUB, NOOK, SEATS, TOP},
    library::Ware,
    nine::{Emblem, Heart, Nine, Stand},
    palette::{CREAM, FADED, GREEN, INK, ORANGE, PINK, RED, ROYAL, SKY, VIOLET, YELLOW},
    plant::Level,
    popup::Face,
    stash::Thing,
    writing::Writing,
    *,
};
use crate::editor::{
    buffer::LineEdit,
    catalog::Destination,
    clipboard::Transfer,
    controls::{Input, Target},
    history::Way,
    packages::Action,
    parcel::{NOTHING, Presentation, UNSEEN},
    plugs,
    shoot::SOUND,
    stash::{Fit, Goal, Saved},
    tabs::{Deed, TabEvent},
};
use crate::{
    peers::Key,
    release,
    settings::keys::{Command, Things},
};
use gpui::Keystroke;
use std::{
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::Arc,
};

const PETALS: usize = 8;
const LONGEST: usize = 13;
const MANAGING: &str = "Gemma is still working on the packages.";
const SAVING: &str = "Gemma is still saving a film or a sound.";

pub(super) type Between = (String, Option<Arc<Saved>>);

pub(super) enum Whose {
    Gemma(bool),
    Start,
    Library,
    Canvas,
    Playback,
    Cards(Vec<String>),
    Thing(Thing, Option<String>),
    Package(String, String),
    Module(PathBuf),
    Device(Target, Vec<Choice>, Vec<Vec<Choice>>),
    Port(Socket),
    Cable(Connection),
    Between(WireSource, Endpoint, Vec<Between>),
    Text(Writing),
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
    Pairs(usize),
    All,
    Groups,
    Settings,
    Reset,
    Library,
    Move,
    Export,
    Ship,
    Wireless,
    Machines,
    Compare,
    CompareVariants,
    Show,
    Watch,
    Paper,
    Variants,
    Setups,
    Line,
    Letters,
}

pub(super) struct Choices {
    pub whose: Whose,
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
    pub tap: Option<usize>,
    pub asked: Asked,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Asked {
    pub pastes: bool,
    pub licensed: bool,
    pub owned: bool,
    pub renames: bool,
    pub removes: bool,
    pub travels: [bool; 2],
}

impl Choices {
    pub fn new(whose: Whose, at: Pos) -> Self {
        let now = Instant::now();
        Self {
            aside: matches!(whose, Whose::Text(_)),
            whose,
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
            tap: None,
            asked: Asked::default(),
        }
    }
}

#[derive(Clone)]
pub(super) enum Item {
    Version,
    Connect,
    Licenses,
    Settings,
    Turn(Page),
    More,
    Playback,
    FindInProject,
    FindSlow,
    Trace(Socket),
    Travel(Way),
    CompareFile,
    ComparePast(u64),
    CompareVariant(String, String),
    Review(String, Arc<Saved>),
    File(File),
    NewNode(Destination),
    Packages,
    Package(Action),
    Sure(Action),
    Ask(Want, String),
    AddNode,
    SelectAll,
    Untangle(Option<Vec<String>>),
    Chat,
    Transfer(Transfer),
    Channels,
    Wireless(Vec<Connection>),
    Insert(Connection),
    Leave,
    Open(String),
    Name(String),
    Group,
    Paper(String, u8),
    Independent(String),
    Variant(Option<String>, gemma::Change),
    CopyLend,
    Share,
    Watch(Key),
    Give(String, Option<Key>),
    Browser(String, bool),
    OpenBrowser(String),
    CopyBrowser(String),
    Screens(String, Vec<String>, bool),
    Meet(String, String, SocketAddr),
    Address(String),
    Ungroup,
    Replace,
    Deselect(String),
    Duplicate,
    Delete,
    Factory(Vec<String>),
    ResetArgument(Target),
    Wear(String, Arc<Saved>),
    Save(Vec<String>),
    Order(Errand, Endpoint),
    Web,
    Lay(Laid, Endpoint),
    Record(String, &'static str),
    StopFilm,
    Browse(String),
    Place(String),
    Edit(String, Option<String>),
    Code(PathBuf),
    Put(String),
    Take(String),
    Rename(Thing),
    Copy(crate::editor::projects::Target),
    Export(crate::editor::projects::Target),
    Folder(PathBuf),
    Remove(Thing),
    Device(Target, String, Option<crate::editor::surface::Outlet>),
    Unavailable,
    Click(Socket),
    Unplug(Socket),
    Between(Between, WireSource, Endpoint),
    See(String),
    Strike(Writing, &'static [keys::Edit]),
    Line(LineEdit),
    Letters(i32),
    Screen(Target, String, Option<[i32; 2]>),
    Tab(usize, Deed),
}

impl Item {
    pub fn stays(&self) -> bool {
        matches!(
            self,
            Self::Travel(_)
                | Self::Strike(
                    _,
                    [keys::Edit::Undo | keys::Edit::Redo | keys::Edit::SelectAll]
                )
                | Self::Line(_)
                | Self::Letters(_)
        )
    }

    pub fn leads(&self) -> bool {
        matches!(self, Self::Turn(_) | Self::More)
    }

    fn look(&self) -> (Art, u32, Option<usize>) {
        let (art, color, seat) = match self {
            Self::Turn(Page::Compare | Page::CompareVariants) => (Art::Duplicate, SKY, 2),
            Self::CompareFile => (Art::Open, SKY, TOP),
            Self::CompareVariant(..) => return (Art::Group, SKY, None),
            Self::Review(..) => (Art::Update, GREEN, 0),
            Self::ComparePast(_) => return (Art::Clock, PINK, None),
            Self::Version => (Art::Update, GREEN, TOP),
            Self::Connect => (Art::Plug, VIOLET, 5),
            Self::Licenses => (Art::Words, SKY, 7),
            Self::Settings => (Art::Settings, YELLOW, 3),
            Self::Travel(Way::Undo) => (Art::Undo, PINK, 0),
            Self::Transfer(Transfer::Cut) => (Art::Cut, ORANGE, 0),
            Self::Factory(_) | Self::Turn(Page::Reset) => (Art::Factory, ORANGE, 0),
            Self::ResetArgument(_) => return (Art::Factory, ORANGE, None),
            Self::Turn(Page::All) => (Art::Dots, YELLOW, NOOK),
            Self::Turn(Page::Groups) => (Art::Group, ROYAL, 3),
            Self::Turn(Page::Library) => (Art::Library, SKY, 2),
            Self::Turn(Page::Move) => (Art::Enter, GREEN, 0),
            Self::Transfer(Transfer::Copy) => (Art::Copy, SKY, 5),
            Self::Transfer(Transfer::Paste) => (Art::Paste, SKY, 8),
            Self::Save(_) => (Art::Save, GREEN, 3),
            Self::Travel(Way::Redo) => (Art::Redo, PINK, 2),
            Self::Replace => (Art::Replace, PINK, 2),
            Self::Name(_) => (Art::Rename, PINK, TOP),
            Self::Deselect(_) => (Art::Off, PINK, 2),
            Self::Leave => (Art::Leave, ROYAL, 3),
            Self::Open(_) => (Art::Enter, ROYAL, 3),
            Self::Group => (Art::Group, ROYAL, 3),
            Self::Edit(..) | Self::Code(_) => (Art::Code, ROYAL, 3),
            Self::Order(Errand::Picture, _) | Self::Lay(Laid::Picture(Errand::Picture), _) => {
                (Art::Picture, SKY, TOP)
            }
            Self::AddNode => (Art::Plus, RED, TOP),
            Self::NewNode(_) => (Art::Code, ROYAL, TOP),
            Self::Place(_) => (Art::Plus, VIOLET, TOP),
            Self::Duplicate => (Art::Duplicate, VIOLET, TOP),
            Self::Copy(_) => (Art::Duplicate, VIOLET, 3),
            Self::Folder(_) => (Art::Folder, YELLOW, 5),
            Self::Click(_) => (Art::Plug, VIOLET, TOP),
            Self::Unplug(_) => (Art::Unplug, RED, 7),
            Self::Order(Errand::Page, _) | Self::Lay(Laid::Picture(Errand::Page), _) => {
                (Art::Globe, GREEN, 3)
            }
            Self::Record(_, SOUND) | Self::Lay(Laid::Sound, _) => (Art::Sound, PINK, 6),
            Self::Record(..) | Self::Order(..) | Self::Lay(..) => (Art::Film, ORANGE, 5),
            Self::Web => (Art::Globe, GREEN, 7),
            Self::StopFilm => (Art::Stop, RED, 5),
            Self::Turn(Page::Settings) => (Art::Settings, YELLOW, 6),
            Self::Turn(Page::Wireless) => (Art::Radio, YELLOW, 6),
            Self::Rename(_) => (Art::Rename, PINK, 6),
            Self::Playback => (Art::Clock, VIOLET, 7),
            Self::FindInProject | Self::FindSlow => (Art::Find, YELLOW, 3),
            Self::Trace(_) => (Art::Find, YELLOW, 2),
            Self::Delete | Self::Remove(_) => (Art::Bin, RED, 7),
            Self::Chat => (Art::Words, ORANGE, 6),
            Self::Untangle(_) => (Art::Tree, GREEN, 8),
            Self::SelectAll => (Art::Dots, YELLOW, 6),
            Self::Channels => (Art::Radio, CREAM, 5),
            Self::Wireless(_) => (Art::Radio, YELLOW, 6),
            Self::Insert(_) => (Art::Insert, PINK, 7),
            Self::File(File::Export) => (Art::Screen, VIOLET, TOP),
            Self::Tab(_, Deed::Rename) => (Art::Rename, PINK, 0),
            Self::Tab(_, Deed::SaveAs) => (Art::SaveAs, GREEN, TOP),
            Self::Tab(_, Deed::Export) => (Art::Export, ORANGE, 2),
            Self::Export(_) => (Art::Export, ORANGE, 2),
            Self::Turn(Page::Export) => (Art::Export, CREAM, 8),
            Self::Turn(Page::Ship) => (Art::Export, ORANGE, 2),
            Self::Independent(_) => (Art::Clock, VIOLET, 8),
            Self::Turn(Page::Setups) => (Art::Plug, ROYAL, 3),
            Self::Turn(Page::Paper) => (Art::Sheet, YELLOW, 0),
            Self::Turn(Page::Variants) => (Art::Library, SKY, 2),
            Self::Variant(_, gemma::Change::New(_)) => (Art::Plus, SKY, TOP),
            Self::Variant(_, gemma::Change::Rename(_)) => (Art::Rename, PINK, 6),
            Self::Variant(_, gemma::Change::Remove) => (Art::Bin, RED, 7),
            Self::Turn(Page::Watch) => (Art::Enter, YELLOW, 0),
            Self::CopyLend => (Art::Copy, ORANGE, 5),
            Self::Share => (Art::Screen, ORANGE, 5),
            Self::Turn(Page::Show) => (Art::Screen, VIOLET, 7),
            Self::Turn(Page::Machines) => (Art::Screen, VIOLET, 8),
            Self::Ungroup => (Art::Ungroup, CREAM, 2),
            Self::Browse(_) => (Art::Library, SKY, 2),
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
            Self::Screen(..) | Self::Watch(_) => Art::Screen,
            Self::Device(..) | Self::Unavailable | Self::Turn(Page::Pairs(_)) => Art::Plug,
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
    pub keys: Keys,
    pub side: Option<String>,
    pub under: Option<String>,
    pub icon: Option<Arc<gpui::RenderImage>>,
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
            keys: Keys::None,
            side: None,
            under: None,
            icon: None,
            stand: Stand::Always,
            chosen: false,
        }
    }

    pub fn seat(self, seat: usize) -> Self {
        let seat = Some(seat);
        Self { seat, ..self }
    }

    pub fn ungroup() -> Self {
        Self::new(Item::Ungroup, "Ungroup").keys(keys::Canvas::Ungroup)
    }

    pub fn write_node(home: Destination) -> Self {
        Self::new(Item::NewNode(home), "Write node")
    }

    pub fn rows(&self, most: usize) -> (Vec<String>, bool) {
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
        let more = lines.len() > most;
        let mut clipped = more;
        lines.truncate(most);
        for (at, line) in lines.iter_mut().enumerate() {
            if line.chars().count() > LONGEST || more && at + 1 == most {
                *line = line.chars().take(LONGEST - 3).chain(['…']).collect();
                clipped = true;
            }
        }
        (lines, clipped)
    }

    pub fn hint(&self, clipped: bool) -> Option<String> {
        let detail = self.under.clone().or_else(|| self.keys.shown());
        if !clipped {
            return detail;
        }
        let mut name = self.text.clone();
        if let Some(side) = &self.side {
            name.push_str(" · ");
            name.push_str(side);
        }
        if let Some(detail) = detail {
            name.push('\n');
            name.push_str(&detail);
        }
        Some(name)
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

    pub fn keys(self, keys: impl Into<Keys>) -> Self {
        let keys = keys.into();
        Self { keys, ..self }
    }

    pub fn sometimes(self, there: bool) -> Self {
        let stand = Stand::Sometimes(there);
        Self { stand, ..self }
    }

    pub fn there(&self) -> bool {
        self.stand != Stand::Sometimes(false)
    }

    pub fn joined(mut list: Vec<Self>, page: Page, text: &str) -> Self {
        let join = Self::new(Item::Turn(page), text).sometimes(!list.is_empty());
        if list.len() != 1 {
            return join;
        }
        let Self { color, seat, .. } = join;
        let one = list.remove(0);
        Self { color, seat, ..one }.sometimes(true)
    }

    pub fn offer(&mut self, choices: impl IntoIterator<Item = Self>) {
        let mut options = choices.into_iter().filter(Self::there);
        let Some(one) = options.next() else {
            debug_assert_ne!(self.stand, Stand::Always, "{} leads nowhere", self.text);
            self.stand = Stand::Sometimes(false);
            return;
        };
        if options.next().is_none() {
            self.item = one.item;
            self.side = Some(one.text);
            self.under = one.under;
            self.keys = one.keys;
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
}

#[derive(Clone, Copy, Default)]
pub(super) enum Keys {
    #[default]
    None,
    Fixed(&'static str),
    Of(&'static str),
}

impl From<&'static str> for Keys {
    fn from(text: &'static str) -> Self {
        Self::Fixed(text)
    }
}

impl<C: Command> From<C> for Keys {
    fn from(command: C) -> Self {
        Self::Of(command.key())
    }
}

impl Keys {
    fn shown(self) -> Option<String> {
        match self {
            Self::None => None,
            Self::Fixed(text) => Some(text.into()),
            Self::Of(key) => keys::shown(key),
        }
    }

    fn heard(self, stroke: &Keystroke) -> bool {
        matches!(self, Self::Of(key) if keys::heard(key, stroke))
    }
}

impl Editor {
    pub(in crate::editor) fn shows_choices(&self) -> bool {
        self.choices().is_some()
    }

    pub(in crate::editor) fn shows_clock(&self, cx: &gpui::App) -> bool {
        self.player_here(cx)
            || self.choices().is_some_and(|choices| {
                let canvas = matches!(choices.whose, Whose::Canvas);
                canvas && choices.now.page == Page::First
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
        let does = |does: fn(&Item) -> bool| {
            (0..SEATS).find(|seat| nine[*seat].as_ref().is_some_and(|at| does(&at.item)))
        };
        let tap = does(|item| matches!(item, Item::Click(_)));
        let tap = tap.or_else(|| does(|item| matches!(item, Item::Unplug(_))));
        if let Some(choices) = self.choices_mut() {
            choices.tap = tap;
            choices.now.bloom = Bloom::new(at, choices.since + nine::TAP);
        }
    }

    fn port_choices(&self, socket: &Socket, at: Pos) -> Vec<Choice> {
        let click = self.port_click(socket);
        let click = click.filter(|(_, edit)| !matches!(edit, Some(Edit::Disconnect(_))));
        let click =
            click.map(|(does, _)| Choice::new(Item::Click(socket.clone()), words::capital(does)));
        let mut list = match socket.input {
            true => vec![],
            false => {
                let cards = std::slice::from_ref(&socket.endpoint.node);
                self.export_choices(cards, at, Some(&socket.endpoint.port))
            }
        };
        if click.is_some() {
            for choice in &mut list {
                choice.seat = choice.seat.map(|seat| match seat {
                    TOP => 3,
                    3 => 8,
                    seat => seat,
                });
            }
        }
        list.extend(click);
        let unplug = Choice::new(Item::Unplug(socket.clone()), "Disconnect");
        let unplug = match list[..] {
            [] => unplug.seat(TOP),
            _ => unplug,
        };
        list.push(unplug.sometimes(socket.wired(&self.worker.snapshot)));
        let Endpoint { node, port } = &socket.endpoint;
        if self
            .worker
            .snapshot
            .interfaces
            .get(node)
            .is_some_and(|spec| {
                if socket.input {
                    spec.inputs.contains_key(port)
                } else {
                    spec.outputs.contains_key(port)
                }
            })
        {
            list.push(Choice::new(Item::Trace(socket.clone()), "Trace value"));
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
            let one = Choice::new(Item::Wireless(one), "This cable");
            let all = Choice::new(Item::Wireless(all), format!("All {count}"));
            let all = all.placed(Art::Radio, ORANGE, 7);
            let one = one.placed(Art::Radio, YELLOW, TOP);
            return [one]
                .into_iter()
                .chain((count > 1).then_some(all))
                .collect();
        }
        let end = Socket {
            endpoint: wire.to.clone(),
            input: true,
        };
        let unplug = Choice::new(Item::Unplug(end.clone()), "Disconnect");
        let see = |id: &str, text: &str, art, color, seat| {
            Choice::new(Item::See(id.to_owned()), text).placed(art, color, seat)
        };
        vec![
            unplug.placed(Art::Unplug, RED, TOP),
            Choice::new(Item::Trace(end), "Trace value"),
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
        let mut export = Choice::new(Item::Turn(Page::Ship), "Export").sometimes(true);
        export.offer(self.ship_choices(cx));
        if !export.there() {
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
        let mut choices = self.menu_choices(whose, at, None, cx);
        if let Whose::Text(writing) = &choices.whose {
            let held = cx.read_from_clipboard();
            choices.asked.pastes = held.is_some_and(|item| item.text().is_some());
            choices.asked.travels = writing.travels(window, cx);
        }
        if matches!(choices.whose, Whose::Text(Writing::Entry))
            && let Some(entry) = &self.controls.entry
            && matches!(entry.target, Input::Field(_))
        {
            choices.aside = entry.buffer.selected().len() < entry.buffer.text.len();
        }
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

    pub(super) fn menu_choices(
        &self,
        whose: Whose,
        at: Pos,
        copied: Option<bool>,
        cx: &gpui::App,
    ) -> Choices {
        let mut choices = Choices::new(whose, at);
        let asked = &mut choices.asked;
        match &choices.whose {
            Whose::Canvas => asked.pastes = copied.unwrap_or_else(|| self.clipped(cx).is_some()),
            Whose::Gemma(_) => asked.licensed = release::licenses().is_some(),
            Whose::Tab(tab) => asked.renames = tabs::may_rename(&tab.path, cx),
            Whose::Thing(thing, _) => {
                asked.owned = self.owns_thing(thing);
                (asked.renames, asked.removes) = match thing {
                    Thing::Project(path) => (tabs::may_rename(path, cx), self.may_remove(path, cx)),
                    _ => (true, true),
                };
            }
            _ => {}
        }
        choices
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
        let list = self.offered(choices, level.page, cx);
        let heart = level.heart.clone();
        nine::arrange(
            list,
            level.turn,
            heart.unwrap_or_else(|| self.heart(choices)),
        )
    }

    pub(super) fn offered(&self, choices: &Choices, page: Page, cx: &gpui::App) -> Vec<Choice> {
        let mut list = self.page_choices(choices, page, cx);
        for choice in &mut list {
            if let Item::Turn(page) = choice.item {
                if page == Page::Compare {
                    if self.history.position()[0].is_none() {
                        choice.offer([Choice::new(Item::CompareFile, "Another project")]);
                    }
                } else {
                    choice.offer(self.page_choices(choices, page, cx));
                }
            }
        }
        list
    }

    pub(super) fn page_choices(
        &self,
        choices: &Choices,
        page: Page,
        cx: &gpui::App,
    ) -> Vec<Choice> {
        let at = self.popup.as_ref().map(|popup| popup.at);
        let at = at.unwrap_or(choices.wish);
        match (&choices.whose, page) {
            (_, Page::Setups) => self.setup_choices(),
            (_, Page::Show) => self.machine_choices(""),
            (_, Page::Watch) => self
                .worker
                .fleet
                .known()
                .into_iter()
                .filter(|m| m.met)
                .map(|m| Choice::new(Item::Watch(m.key), m.name))
                .collect(),
            (_, Page::Ship) => self.ship_choices(cx).into(),
            (Whose::Tab(_), Page::Compare) => {
                let mut choices = vec![Choice::new(Item::CompareFile, "Another project")];
                let steps = self.history.entries(Way::Undo, usize::MAX);
                for (at, (id, name)) in steps.into_iter().enumerate() {
                    let ago = if at == 0 {
                        "1 edit ago".into()
                    } else {
                        format!("{} edits ago", at + 1)
                    };
                    choices.push(Choice::new(Item::ComparePast(id), ago).side(Some(name.into())));
                }
                choices
            }
            (Whose::Tab(tab), _) => self.tab_choices(tab, choices.asked.renames),
            (Whose::Gemma(newer), _) => {
                let licensed = choices.asked.licensed;
                let licenses = licensed.then(|| Choice::new(Item::Licenses, "Licenses"));
                let version = if *newer { "New version" } else { "Version" };
                let version = Choice::new(Item::Version, version);
                let connect = Choice::new(Item::Connect, "Connect an AI");
                let chat = Choice::new(Item::Chat, "Chat");
                let settings = Choice::new(Item::Settings, "Settings").keys(keys::Tabs::Settings);
                licenses
                    .into_iter()
                    .chain([version, connect, chat, settings])
                    .collect()
            }
            (Whose::Start, _) => vec![
                Choice::new(Item::File(File::New), "New project").placed(Art::Sheet, ORANGE, TOP),
                Choice::new(Item::File(File::Open), "Open a file").placed(Art::Open, PINK, 7),
            ],
            (Whose::Library, _) => vec![
                Choice::write_node(Destination::New),
                Choice::new(Item::Packages, "Packages"),
            ],
            (Whose::Canvas, Page::All) => self.all_choices(),
            (Whose::Canvas, _) => self.canvas_choices(choices.asked.pastes),
            (Whose::Cards(cards), Page::Groups) => {
                let group = Choice::new(Item::Group, "Group")
                    .keys(keys::Canvas::Group)
                    .seat(TOP);
                let ungroup = self.ungroups(cards).then(|| Choice::ungroup().seat(7));
                [group].into_iter().chain(ungroup).collect()
            }
            (Whose::Cards(cards), Page::Reset) => self.reset_choices(cards),
            (Whose::Cards(cards), Page::Library) => self.library_choices(cards),
            (Whose::Thing(Thing::Node(kind), _), Page::Move) => self.home_choices(kind),
            (Whose::Cards(cards), Page::Paper) => {
                let id = &cards[0];
                let active = self.worker.snapshot.graph.group(id).map(|g| g.paper);
                palette::PAPERS
                    .iter()
                    .enumerate()
                    .map(|(i, &(name, color))| Choice {
                        chosen: active == Some(i as u8),
                        color,
                        art: Art::Sheet,
                        ..Choice::new(Item::Paper(id.clone(), i as u8), name)
                            .seat([1, 2, 5, 8, 7, 6, 3, 0][i])
                    })
                    .collect()
            }
            (Whose::Cards(cards), Page::CompareVariants) => {
                let id = &cards[0];
                self.worker
                    .snapshot
                    .graph
                    .group(id)
                    .and_then(|g| g.variants.as_ref())
                    .into_iter()
                    .flat_map(|v| v.names().skip(1))
                    .map(|name| {
                        Choice::new(Item::CompareVariant(id.clone(), name.clone()), name.clone())
                    })
                    .collect()
            }
            (Whose::Cards(cards), Page::Variants) => self.variant_choices(&cards[0]),
            (Whose::Playback, _) => vec![
                Choice::new(Item::FindSlow, "Find slow nodes").side(Some("5 seconds".into())),
                Choice::new(Item::Playback, "Hide playback"),
            ],
            (Whose::Cards(cards), Page::Machines) => match &cards[..] {
                [group] => self.machine_choices(group),
                _ => vec![],
            },
            (Whose::Cards(cards), Page::Settings) => self.setting_choices(cards),
            (Whose::Cards(cards), Page::Export) => self.export_choices(cards, at, None),
            (Whose::Cards(cards), _) => self.card_choices(cards, at),
            (Whose::Thing(thing, key), _) => {
                self.thing_choices(thing, key.as_deref(), choices.asked)
            }
            (Whose::Package(owner, name), _) => self.package_choices(owner, name),
            (Whose::Module(path), _) => vec![
                Choice::new(Item::Code(path.clone()), "Edit code").seat(TOP),
                Choice::new(Item::Folder(path.clone()), "Show its folder"),
            ],
            (Whose::Port(socket), _) => self.port_choices(socket, at),
            (Whose::Text(_), Page::Line) => self.line_choices(cx),
            (Whose::Text(_), Page::Letters) => Self::letter_choices(),
            (Whose::Text(writing), _) => self.text_choices(writing, choices.asked, cx),
            (Whose::Cable(wire), page) => self.cable_choices(wire, page),
            (Whose::Between(wire, end, steps), _) => self.step_choices(wire, end, steps),
            (Whose::Device(_, _, pages), Page::Pairs(id)) => pages[id].clone(),
            (Whose::Device(_, choices, _), _) => choices.clone(),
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
            Whose::Start | Whose::Library => Heart::default(),
            Whose::Canvas if self.wire_source.is_some() => sign(Art::Cable, "Cable"),
            Whose::Canvas => Heart::default(),
            Whose::Playback => sign(Art::Clock, "Playback"),
            Whose::Cards(cards) => match &cards[..] {
                [one] => card(one),
                all => Heart::new(Emblem::Count(all.len()), "selected"),
            },
            Whose::Thing(Thing::Node(kind), _) => {
                let node = self.worker.library.get(kind);
                let name = node.map_or("", |node| &node.metadata.name);
                Heart::new(
                    self.kind_emblem(kind).unwrap_or(Emblem::Art(Art::Library)),
                    name,
                )
            }
            Whose::Thing(Thing::Saved(saved), _) => {
                let kind = self.kinds().home(saved).filter(|_| !saved.is_group());
                let icon = kind.and_then(|kind| self.kind_emblem(kind));
                Heart::new(icon.unwrap_or(Emblem::Art(Art::Group)), &saved.name)
            }
            Whose::Thing(Thing::Project(path), _) => project(path),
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
        }
    }

    fn kind_emblem(&self, kind: &str) -> Option<Emblem> {
        let node = self.worker.library.get(kind)?;
        Some(Emblem::Icon(node.icon.clone(), INK))
    }

    pub(super) fn way_choices(&self) -> Vec<Choice> {
        let ways = [Way::Undo, Way::Redo].map(|way| {
            let step = self.history.name(way);
            let choice = Choice::new(Item::Travel(way), way.name()).keys(way.command());
            choice
                .sometimes(step.is_some())
                .side(step.map(str::to_owned))
        });
        ways.into()
    }

    pub(super) fn clock_choice(&self) -> Choice {
        Choice::new(Item::Playback, "Playback").side(Some(self.time()))
    }

    pub(super) fn group_update(&self, group: &gemma::NodeGroup) -> Option<&Arc<Saved>> {
        let here = group.origin.as_ref()?;
        let mut matches = self
            .all_saved()
            .iter()
            .filter(|s| s.origin.as_ref().is_some_and(|o| o.source == here.source));
        let saved = matches.next()?;
        if matches.next().is_some() || !saved.updates(group) {
            return None;
        }
        self.kinds().trouble(saved).is_none().then_some(saved)
    }

    fn variant_choices(&self, id: &str) -> Vec<Choice> {
        let Some(group) = self.worker.snapshot.graph.group(id) else {
            return vec![];
        };
        let options = group.variants.as_ref().into_iter().flat_map(|v| v.names());
        let mut choices = Self::options(Some(id.to_owned()), options);
        if group
            .variants
            .as_ref()
            .is_some_and(|v| v.names().nth(1).is_some())
        {
            choices.push(Choice::new(
                Item::Turn(Page::CompareVariants),
                "Compare with",
            ));
        }
        if let Some(saved) = self.group_update(group) {
            choices.push(
                Choice::new(Item::Review(id.to_owned(), saved.clone()), "Review update")
                    .side(Some(saved.name.clone())),
            );
        }
        choices
    }

    fn setup_choices(&self) -> Vec<Choice> {
        let setups = &self.worker.snapshot.graph.setups;
        let names = setups
            .iter()
            .filter(|_| setups.len() > 1)
            .map(|setup| &setup.name);
        let mut options = Self::options(None, names);
        if self.worker.file().is_none() {
            return options;
        }
        if self.aimed.clipboard.is_none() {
            if self.host.is_none() {
                options.push(match crate::peers::watch::audience() {
                    Some(names) => Choice::new(Item::Share, "Share show").under(names),
                    None => Choice::new(Item::CopyLend, "Share show")
                        .side(Some("Copy command".into()))
                        .under(
                            "Pair first. Copy gemma lend to run in a terminal on this computer."
                                .into(),
                        ),
                });
            }
            options.push(
                Choice::new(Item::Turn(Page::Watch), "Watch show")
                    .sometimes(self.worker.fleet.known().iter().any(|m| m.met))
                    .under("Open a read-only tab on a paired computer’s show.".into()),
            );
        }
        let home = self.worker.fleet.home("");
        let status = home.as_ref().map_or_else(
            || "Stops on close. On sleep, only lent groups run.".into(),
            |home| {
                home.trouble
                    .clone()
                    .unwrap_or_else(|| super::machines::told(home))
            },
        );
        let name = home.and_then(|home| home.name);
        let label = if name.is_some() {
            "Show runs on"
        } else {
            "Keep show running"
        };
        options.push(
            Choice::new(Item::Turn(Page::Show), label)
                .side(name)
                .under(status),
        );
        options
    }

    fn options<'a>(id: Option<String>, names: impl Iterator<Item = &'a String>) -> Vec<Choice> {
        use gemma::Change;
        let item = |change| Item::Variant(id.clone(), change);
        let (new, rename, delete, art) = if id.is_some() {
            (
                "New variant",
                "Rename variant",
                "Delete variant",
                Art::Group,
            )
        } else {
            ("New setup", "Rename", "Delete", Art::Plug)
        };
        let mut choices = vec![Choice::new(item(Change::New(String::new())), new)];
        let mut active = None;
        for name in names {
            choices.push(Choice {
                chosen: active.is_none(),
                art,
                ..Choice::new(item(Change::Pick(name.clone())), format!("“{name}”"))
            });
            active.get_or_insert(name);
        }
        if let Some(active) = active {
            let rename = Choice::new(item(Change::Rename(active.clone())), rename);
            let delete = Choice::new(item(Change::Remove), delete);
            choices.extend(match id {
                Some(_) => [rename, delete],
                None => [rename.sometimes(true), delete.seat(8).sometimes(true)],
            });
        }
        choices
    }

    pub(super) fn setup_choice(&self) -> Choice {
        let setups = &self.worker.snapshot.graph.setups;
        let name = setups
            .first()
            .filter(|_| setups.len() > 1)
            .map(|s| s.name.clone());
        Choice::new(Item::Turn(Page::Setups), "Setups").side(name)
    }

    pub(super) fn change_variant(&mut self, id: Option<String>, change: gemma::Change) {
        let layout = self.layout();
        self.worker
            .queue(Edit::Variant(id, change, Box::new(layout)));
    }

    fn canvas_choices(&self, pastes: bool) -> Vec<Choice> {
        let rest = [
            Choice::new(Item::AddNode, "New node").keys(keys::Canvas::Library),
            Choice::new(Item::Transfer(Transfer::Paste), "Paste")
                .keys(keys::Edit::Paste)
                .sometimes(pastes),
            match self.open_group() {
                Some(_) => Choice::new(Item::Leave, "Leave group").keys("Esc"),
                None => self.setup_choice(),
            },
            self.clock_choice(),
            Choice::new(Item::Channels, "Channels"),
            Choice::new(Item::Chat, "Chat"),
            Choice::joined(self.all_choices(), Page::All, "All cards"),
        ];
        self.way_choices().into_iter().chain(rest).collect()
    }

    fn all_choices(&self) -> Vec<Choice> {
        let selects = self.selectable_cards().next().is_some();
        let select = Choice::new(Item::SelectAll, "Select all")
            .keys(keys::Edit::SelectAll)
            .seat(TOP);
        let untangle = Choice::new(Item::Untangle(None), "Untangle").seat(7);
        let untangles = self.canvas_cards().nth(1).is_some();
        let select = selects.then_some(select).into_iter();
        select.chain(untangles.then_some(untangle)).collect()
    }

    fn ship_choices(&self, cx: &gpui::App) -> [Choice; 2] {
        let free = !self.file_bar.read(cx).busy();
        let shapes = self.worker.snapshot.interfaces.values();
        let mut shapes = shapes.flat_map(|spec| spec.outputs.values());
        let drawn = shapes.any(gemma::Shape::is_picture);
        let program = Choice::new(Item::File(File::Export), "Program");
        let shown = self.presentation();
        let ready = free && self.shipping().is_none() && !matches!(shown, Presentation::None);
        let program = match shown {
            Presentation::Unseen => program.under(UNSEEN.into()),
            _ => program,
        };
        [
            program.sometimes(ready),
            Choice::new(Item::Web, "Web page").sometimes(free && drawn),
        ]
    }

    pub(in crate::editor) fn ships(&self, cx: &gpui::App) -> bool {
        self.ship_choices(cx).iter().any(Choice::there)
    }

    fn tab_choices(&self, tab: &Tab, renames: bool) -> Vec<Choice> {
        let deed = |deed, text: &str, keys: Keys| {
            let choice = Choice::new(Item::Tab(tab.id, deed), text);
            choice.keys(if tab.front { keys } else { Keys::None })
        };
        let export = match tab.front {
            true => Choice::new(Item::Turn(Page::Ship), "Export").sometimes(true),
            false => deed(Deed::Export, "Export", Keys::None).sometimes(tab.ships),
        };
        let mut choices = vec![
            deed(Deed::Rename, "Rename", keys::Things::Rename.into()).sometimes(renames),
            deed(Deed::SaveAs, "Save as", keys::Tabs::SaveAs.into()),
            Choice::new(Item::Folder(tab.path.clone()), "Show its folder").placed(
                Art::Folder,
                YELLOW,
                7,
            ),
            export,
        ];
        if tab.front {
            choices
                .push(Choice::new(Item::FindInProject, "Find in project").keys(keys::Edit::Find));
            choices.push(Choice::new(Item::Turn(Page::Compare), "Compare with").seat(5));
        }
        choices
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
            "escape" if first => self.shut_popup(window, cx),
            _ if first && matches!(keys::things(stroke), Some(Things::Menu | Things::Own)) => {
                self.shut_popup(window, cx);
            }
            key @ ("up" | "down" | "left" | "right") if plain => self.move_mark(key),
            key => {
                let marked = matches!(key, "enter" | "return" | "space") && plain;
                let nine = self.nine(choices, cx);
                let called = |at: &usize| {
                    let choice = nine[*at].as_ref();
                    choice.is_some_and(|choice| choice.keys.heard(stroke))
                };
                match mark
                    .filter(|at| marked && *at != HUB)
                    .or_else(|| (0..SEATS).find(called))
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
        let folder = match self.choices().map(|choices| &choices.whose) {
            Some(Whose::Thing(Thing::Project(project), _)) => Some(project.clone()),
            _ => None,
        };
        if !self.stays_after(&item) {
            self.shut_popup(window, cx);
        }
        if held && !matches!(item, Item::AddNode) {
            self.cancel_wire();
        }
        let press = window.mouse_position();
        let view = window.viewport_size();
        let busy = self.worker.managing();
        match item {
            Item::Turn(_) | Item::More => {}
            Item::Package(_) | Item::Sure(_) if busy => self.refuse_at(press, MANAGING),
            Item::Ask(want, _) if busy && want != Want::File => self.refuse_at(press, MANAGING),
            Item::Record(..)
            | Item::Order(Errand::Film, _)
            | Item::Lay(Laid::Sound | Laid::Picture(Errand::Film), _)
                if self.saving_film().is_some() =>
            {
                self.refuse_at(press, SAVING);
            }
            Item::Leave => self.leave_group(),
            Item::Playback => self.toggle_player(window, cx),
            Item::FindInProject => self.find_in_project(window, cx),
            Item::FindSlow => self.find_slow(cx),
            Item::Trace(socket) => self.trace_value(socket, window, cx),
            Item::Travel(way) => self.travel(way, cx),
            Item::CompareFile => self.choose_comparison(window, cx),
            Item::Review(id, saved) => self.review_group(id, saved, cx),
            Item::CompareVariant(id, name) => self.compare_variant(id, name, cx),
            Item::ComparePast(id) => self.compare_past(id, cx),
            Item::File(command) => self
                .file_bar
                .update(cx, |bar, cx| bar.command(command, window, cx)),
            Item::NewNode(home) => self.new_node(home, window, cx),
            Item::Packages => self.open_packages(window, cx),
            Item::Package(action) => self.manage(action),
            Item::Sure(action) => self.ask_package(action, press),
            Item::Ask(want, owner) => self.name_package(want, owner, None, press, window, cx),
            Item::AddNode if held => self.lay_wire(at, window, cx),
            Item::AddNode => self.toggle_library(false, Some(at), window, cx),
            Item::Transfer(transfer) => self.transfer_cards(transfer, Some(at), view, cx),
            Item::SelectAll => self.select_all_cards(),
            Item::Chat => cx.emit(TabEvent::Chat),
            Item::Settings => cx.emit(TabEvent::Settings),
            Item::Untangle(cards) => self.untangle(cards, cx),
            Item::Channels => self.open_channels(None, window, cx),
            Item::Wireless(wires) => self.make_wireless(wires, window.viewport_size()),
            Item::Insert(wire) => self.insert_node(wire, at, window, cx),
            Item::Open(group) => self.enter_group(&group, view),
            Item::Name(card) => self.begin_rename(&card),
            Item::Group => self.group_selection(),
            Item::Variant(id, gemma::Change::New(_)) => {
                self.name_variant(id, None, press, window, cx)
            }
            Item::Variant(id, gemma::Change::Rename(name)) => {
                self.name_variant(id, Some(name), press, window, cx)
            }
            Item::Variant(id, change) => self.change_variant(id, change),
            Item::Paper(id, color) => self.worker.queue(Edit::Paper(id, color)),
            Item::Independent(id) => self.worker.queue(Edit::Independent(id)),
            Item::Screens(group, nodes, show) => self.worker.fleet.screens(&group, nodes, show),
            Item::CopyLend => {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string("gemma lend".into()));
                self.say(None, "Copied gemma lend. Run it here in a terminal. On the other computer choose this one in Setups → Keep show running. Confirm the matching number, then stop the command.".to_owned(), cx);
            }
            Item::Share => {
                if self.aimed.clipboard.is_none()
                    && let Err(error) = self.share(None)
                {
                    self.refuse(error)
                }
            }
            Item::Watch(key) => {
                if self.aimed.clipboard.is_none() {
                    cx.emit(crate::editor::tabs::TabEvent::Watch(key));
                }
            }
            Item::Give(group, key) => self
                .worker
                .run_on(group, move |fleet, id| fleet.give(id, key)),
            Item::Browser(group, network) => self
                .worker
                .run_on(group, move |fleet, id| fleet.browser(id, network)),
            Item::CopyBrowser(group) => {
                if let Some((link, _)) = self.worker.fleet.link(&group) {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(link));
                }
            }
            Item::OpenBrowser(group) => {
                if let Some((link, _)) = self.worker.fleet.link(&group) {
                    cx.open_url(&link);
                }
            }
            Item::Meet(group, name, place) => self
                .worker
                .run_on(group, move |fleet, id| fleet.meet(&name, place, id)),
            Item::Address(group) => self.name_address(group, press, window, cx),
            Item::Ungroup => self.ungroup_selection(),
            Item::Replace => self.toggle_library(true, None, window, cx),
            Item::Deselect(id) => {
                self.selected.remove(&id);
            }
            Item::Duplicate => self.duplicate_cards(),
            Item::Delete => self.delete(),
            Item::Factory(nodes) => self.worker.queue(Edit::Reset(nodes)),
            Item::ResetArgument(target) => self.worker.queue(Edit::ResetArgument(target)),
            Item::Wear(id, saved) => {
                let goal = Goal::Apply(id);
                self.worker.queue(Edit::Fit(Box::new(Fit { saved, goal })));
            }
            Item::Save(cards) => self.name_saved(cards, press, window, cx),
            Item::Order(errand, from) => self.begin_order(errand, from, window, cx),
            Item::Web => {
                if let Some(from) = self.pictured() {
                    self.begin_order(Errand::Page, from, window, cx);
                }
            }
            Item::Lay(laid, from) => self.lay(laid, from, view),
            Item::Record(id, _) => self.begin_take(id, press, window, cx),
            Item::StopFilm => self.stop_export(true, cx),
            Item::Browse(kind) => self.browse_variants(kind, window, cx),
            Item::Place(key) => self.place_node(&key, window, cx),
            Item::Edit(kind, card) => self.edit_node(&kind, card, window, cx),
            Item::Code(path) => self.edit_file(path, window, cx),
            Item::Put(kind) => self.put_in_library(&kind, press, cx),
            Item::Take(kind) => self.take_from_library(&kind, press, cx),
            Item::Rename(thing) => self.rename_thing(thing, press, window, cx),
            Item::Copy(project) => self.copy_project(project, press, cx),
            Item::Export(project) => cx.emit(TabEvent::Exports(project)),
            Item::Folder(path) if let Some(project) = folder => {
                let check =
                    crate::editor::disk::read(cx.background_executor(), move || project.check());
                cx.spawn(async move |this, cx| {
                    let checked = check.await;
                    let _ = this.update(cx, |this, cx| match checked {
                        Some(Ok(())) => cx.reveal_path(&path),
                        Some(Err(error)) => this.refuse(error.to_string()),
                        None => this.refuse(crate::editor::disk::SILENT),
                    });
                })
                .detach();
            }
            Item::Folder(path) => cx.reveal_path(&path),
            Item::Remove(thing) => self.throw_away(thing, press, cx),
            Item::Unavailable => {}
            Item::Device(target, name, _) => {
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
            Item::Strike(writing, edits) => self.strike(&writing, edits, window, cx),
            Item::Line(edit) => self.edit_line(edit, window, cx),
            Item::Letters(delta) => authoring::change_font_size(delta, cx),
            Item::See(id) => self.look_at(&HashSet::from([id])),
            Item::Screen(target, address, position) => {
                self.choose_screen(target, address, position, press, window, cx)
            }
            Item::Tab(id, deed) => cx.emit(TabEvent::Does(id, deed, at)),
            Item::Version => cx.emit(TabEvent::Version),
            Item::Connect => cx.emit(TabEvent::Connect),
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
        stroke: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let edit = keys::edit(stroke);
        let things = keys::things(stroke);
        let canvas = keys::canvas(stroke);
        edit.is_some_and(|edit| self.edit_cards(edit, window, cx))
            || things.is_some_and(|things| self.name_or_ask(things, window, cx))
            || canvas.is_some_and(|canvas| self.canvas_command(canvas, window, cx))
    }

    fn edit_cards(
        &mut self,
        edit: keys::Edit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        use keys::Edit;
        let first = !self.held_key.repeats;
        let (aim, view) = (Some(self.pointer), window.viewport_size());
        match edit {
            Edit::Undo => self.travel_by_key(Way::Undo, cx),
            Edit::Redo => self.travel_by_key(Way::Redo, cx),
            Edit::Find => return false,
            _ if !self.canvas_free() => return false,
            Edit::Cut | Edit::Copy if self.groupable().is_empty() => return false,
            _ if !first => {}
            Edit::Cut => self.transfer_cards(Transfer::Cut, aim, view, cx),
            Edit::Copy => self.transfer_cards(Transfer::Copy, aim, view, cx),
            Edit::Paste => self.transfer_cards(Transfer::Paste, aim, view, cx),
            Edit::SelectAll => self.select_all_cards(),
        }
        true
    }

    fn name_or_ask(
        &mut self,
        things: keys::Things,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        use keys::Things;
        let mut cards = self.selected.iter();
        let (one, more) = (cards.next().cloned(), cards.next().is_some());
        match things {
            _ if !self.canvas_free() => return false,
            _ if self.held_key.repeats => {}
            Things::Menu => self.open_canvas_menu(self.pointer, window, cx),
            Things::Own => self.open_selection_menu(window, cx),
            Things::Rename if more => return false,
            Things::Rename => match one {
                Some(id) => self.begin_rename(&id),
                None => cx.emit(TabEvent::Names),
            },
        }
        true
    }

    pub(super) fn canvas_command(
        &mut self,
        command: keys::Canvas,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        use keys::Canvas;
        let view = window.viewport_size();
        match command {
            Canvas::Delete => self.delete(),
            _ if self.held_key.repeats => {}
            Canvas::Play => self.worker.play_or_pause(),
            Canvas::Step if self.worker.status.fault.is_some() => return false,
            Canvas::Step => self.worker.queue(Edit::Transport(playback::Command::Step)),
            Canvas::Group => self.group_selection(),
            Canvas::Ungroup => self.ungroup_selection(),
            Canvas::Open => return self.enter_selected(window, cx),
            _ if !self.canvas_free() => return false,
            Canvas::Library => self.toggle_library(false, Some(self.pointer), window, cx),
            Canvas::Replace => self.toggle_library(true, Some(self.pointer), window, cx),
            Canvas::Duplicate => self.duplicate_cards(),
            Canvas::Selection => self.frame_cards(!self.selected.is_empty(), view),
            Canvas::Fit => self.frame_cards(false, view),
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
            let mut export = Choice::new(Item::Turn(Page::Ship), "Export").sometimes(true);
            export.offer([
                Choice::new(Item::File(File::Export), "Program").sometimes(program),
                Choice::new(Item::Web, "Web page").sometimes(web),
            ]);
            export
        };
        assert!(!export(false, false).there());
        assert!(export(true, true).item.leads());
        let one = export(false, true);
        assert!(matches!(one.item, Item::Web));
        assert_eq!(one.text, "Export");
        assert_eq!(one.side.as_deref(), Some("Web page"));
    }
}
