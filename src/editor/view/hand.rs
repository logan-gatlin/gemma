use super::{
    files::Errand,
    flower::SEATS,
    frame::{keys_width, on_rim},
    library::stock,
    menu::{Choice, Choices, Item, Page, Whose},
    palette::{CREAM, WORD, ink},
    popup::{Face, Popup},
    *,
};
use crate::editor::{
    Socket, Tabs,
    controls::Input,
    hand::{Grasp, Handle, MenuOf, Of, Seat, Side, Spot, alike, drift},
    motion,
    surface::Area,
    tabs::Deed,
};
use gpui::{App, PathBuilder, PlatformInput};
use std::cell::RefCell;

const UNSEEN: std::time::Duration = std::time::Duration::from_millis(500);
const SAYS: f32 = 270.;
const ARROW: [(f32, f32); 4] = [(0., 0.), (5.4, 17.), (8.9, 9.9), (16., 6.4)];

#[derive(Default)]
pub(in crate::editor) struct Aimed {
    pub(in crate::editor) listening: bool,
    pub(in crate::editor) chat: Pixels,
    pub(in crate::editor) typing_path: bool,
    pub(super) leave: Gap,
    pub(in crate::editor) pressed: Option<Grasp>,
    paper: Rc<RefCell<Option<gpui::Hitbox>>>,
    card: Option<String>,
    seats: Rc<RefCell<Vec<Handle>>>,
    drags: Rc<RefCell<Vec<(gpui::HitboxId, Grasp)>>>,
    pub(in crate::editor) clipboard: Option<crate::editor::clipboard::Clipboard>,
}

impl Aimed {
    pub(super) fn paper(&self) -> impl IntoElement + use<> {
        let paper = self.paper.clone();
        canvas(
            move |bounds, window, _| {
                *paper.borrow_mut() =
                    Some(window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal));
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    }

    pub(super) fn card(&self) -> Option<&str> {
        self.card.as_deref()
    }

    pub fn is(&self, card: &str) -> bool {
        self.card.as_deref() == Some(card)
    }

    pub fn handles(&self, card: &str) -> Vec<Handle> {
        match self.is(card) {
            true => self.seats.borrow().clone(),
            false => vec![],
        }
    }

    pub(super) fn mark_drag(&self, el: &mut Div, grasp: Grasp) {
        let drags = self.drags.clone();
        let shape = el.interactivity().on_hitboxes.take();
        el.interactivity().on_hitboxes = Some(Box::new(move |bounds, hits| {
            if let Some(shape) = shape {
                shape(bounds, hits);
            }
            if let Some(hit) = hits.first() {
                drags.borrow_mut().push((hit.id, grasp));
            }
        }));
    }

    pub(super) fn redraw(&self, id: &str) {
        if self.is(id) {
            self.drags.borrow_mut().clear();
        }
    }

    pub fn mark(&self, grasp: Grasp, area: Option<&Area>) -> gpui::Canvas<()> {
        let (seats, area) = (self.seats.clone(), area.cloned());
        let place = move |bounds, _: &mut Window, _: &mut App| {
            let mut seats = seats.borrow_mut();
            seats.retain(|own| own.grasp != grasp);
            seats.push(Handle {
                grasp: grasp.clone(),
                bounds,
                area: area.clone(),
            });
        };
        canvas(place, |_, (), _, _| {}).absolute().inset_0()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::editor) enum Asks {
    Nothing,
    File(Errand),
    Words,
    Line(&'static str),
    Node,
    Code,
    Copy,
}

pub(in crate::editor) enum Effect {
    Ask(&'static str),
    Device(Target, String),
    Paste,
    Travel(crate::editor::history::Way),
    Reset(Vec<String>),
    Argument(Target),
    Variant(Option<String>, gemma::Change),
    Duplicate,
    Wear(String, Arc<crate::editor::stash::Saved>),
    Between(String, Option<Arc<crate::editor::stash::Saved>>, Endpoint),
    Input(Endpoint),
    Unplug(Socket),
    Again,
    Save,

    Folder(std::path::PathBuf),
    Place(String),
}

pub(in crate::editor) struct Petal {
    pub effect: Option<Effect>,
    pub path: Vec<String>,
    pub side: Option<String>,
    pub there: bool,
    pub leads: bool,
    pub asks: Asks,
    pub makes: Option<String>,
    pub copies: bool,
    pub renames: bool,
    selects: bool,
}

impl Petal {
    pub fn told(&self) -> String {
        let mut path = self.path.join(" > ");
        if let Some(side) = &self.side {
            path += &format!(" “{side}”");
        }
        if matches!(self.asks, Asks::File(_)) {
            path += " (file path in `with`)";
        }
        if self.asks == Asks::Copy {
            path += " (copies its package, then set Card.Node code)";
        }
        if self.asks == Asks::Code {
            path += " (whole source in `with`, places the card)";
        }
        path
    }

    fn answers(&self, wanted: &[String]) -> bool {
        if self.selects && self.path.last() != wanted.last() {
            return false;
        }
        let Some(start) = self.path.len().checked_sub(wanted.len()) else {
            return false;
        };
        !wanted.is_empty()
            && self.path[start..]
                .iter()
                .zip(wanted)
                .all(|(own, word)| alike(own, word))
    }

    pub fn find<'a>(petals: &'a [Self], wanted: &[String]) -> Option<&'a Self> {
        petals
            .iter()
            .filter(|petal| petal.answers(wanted))
            .min_by_key(|petal| (!petal.there, petal.leads))
    }
}

impl Item {
    fn asks(&self) -> Asks {
        match self {
            Self::Order(errand, _) | Self::Lay(Laid::Picture(errand), _) => Asks::File(*errand),
            Self::Web => Asks::File(Errand::Page),
            Self::CompareFile => Asks::File(Errand::Compare),
            Self::File(Command::Export) => Asks::File(Errand::Show),
            Self::Tab(_, Deed::SaveAs) => Asks::File(Errand::Save),
            Self::Address(_) => Asks::Line("an address"),
            Self::Variant(_, gemma::Change::New(_) | gemma::Change::Rename(_))
            | Self::Name(_)
            | Self::Rename(_)
            | Self::Tab(_, Deed::Rename) => Asks::Line("a name"),
            Self::Save(_) | Self::Ask(..) => Asks::Words,
            Self::NewNode(_) => Asks::Code,
            Self::AddNode | Self::Replace | Self::Insert(_) => Asks::Node,
            _ => Asks::Nothing,
        }
    }
}

pub(in crate::editor) fn beyond(event: &PlatformInput, window: &Window, cx: &App) -> bool {
    let at = match event {
        PlatformInput::MouseMove(e) => e.position,
        PlatformInput::MouseDown(e) => e.position,
        PlatformInput::MouseUp(e) => e.position,
        _ => return false,
    };
    let keys = window.is_bare()
        && at.y < px(BAR)
        && at.x > window.viewport_size().width - px(keys_width(window, cx));
    keys || on_rim(at, window)
}

impl Editor {
    pub(in crate::editor) fn canvas_size(&self, window: &Window) -> gpui::Size<Pixels> {
        let mut view = window.viewport_size();
        view.width -= self.aimed.chat;
        view
    }

    pub(in crate::editor) fn canvas_at(&self, at: Pos, window: &Window, cx: &App) -> bool {
        at.y > px(BAR)
            && self.canvas_focused(cx)
            && !self.on_player(at, cx)
            && self
                .aimed
                .paper
                .borrow()
                .as_ref()
                .is_some_and(|hit| hit.is_hovered_at(at, window))
    }

    pub(in crate::editor) fn shows_cards(&self, cx: &App) -> bool {
        self.canvas_shown(cx)
    }

    pub(in crate::editor) fn frame_for(
        &self,
        of: &Of,
        window: &Window,
    ) -> Result<crate::editor::Camera, String> {
        let selection = match of {
            Of::Cards(cards) => {
                let mut ids = std::collections::HashSet::new();
                for card in cards {
                    let Some(id) = card.id.as_deref() else {
                        return Err(format!("{} is gone.", card.name));
                    };
                    let id = self.worker.snapshot.ancestors(id).last().unwrap_or(id);
                    if self.card_extent(id).is_none() {
                        return Err(format!("{} isn't on this canvas.", card.name));
                    }
                    ids.insert(id.to_owned());
                }
                Some(ids)
            }
            _ => None,
        };
        self.camera_over(selection.as_ref(), self.canvas_size(window))
            .ok_or_else(|| "There are no cards to show.".into())
    }

    pub(in crate::editor) fn seek(&self, query: &str) -> Vec<String> {
        let labels = &self.worker.snapshot.project.labels;
        let rack = stock::Rack::default();
        let found = stock::stock(&self.worker.library, labels, &rack, stock::Wish::Any, query);
        let rows = found.shelves.into_iter().flat_map(|shelf| shelf.rows);
        rows.flat_map(|row| row.items)
            .map(|item| item.kind)
            .collect()
    }

    pub(in crate::editor) fn library_open(&self) -> bool {
        let open = self.picker.is_some() && self.library_travel(Instant::now()) >= 1.;
        open && !self.flowers.folds()
    }

    pub(in crate::editor) fn in_the_way(&self, at: Pos, window: &Window) -> bool {
        match &self.popup {
            Some(_) => self.popup_in_the_way(at, window),
            None => self.library_opening(),
        }
    }

    fn library_opening(&self) -> bool {
        self.picker.is_some() && self.library_travel(Instant::now()) < 1.
    }

    fn popup_in_the_way(&self, at: Pos, window: &Window) -> bool {
        let fresh = |popup: &&Popup| popup.since.elapsed() < UNSEEN;
        match self.popup.as_ref().filter(fresh).map(|popup| &popup.face) {
            Some(Face::Choices(choices)) => !choices.covers(at),
            Some(Face::Opened(..)) => {
                let place = self.popup_place(self.canvas_size(window));
                place.is_some_and(|place| !place.contains(&at))
            }
            _ => false,
        }
    }

    pub(in crate::editor) fn step_aside(
        &mut self,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        while self.popup_in_the_way(at, window) {
            self.shut_popup(window, cx);
        }
        if self.library_opening() {
            self.shut_library(window, cx);
        }
        self.redraw(cx);
        cx.notify();
    }

    pub(in crate::editor) fn petals(
        &self,
        of: &Of,
        copied: bool,
        newer: bool,
        cx: &App,
    ) -> Option<Vec<Petal>> {
        let whose = match of {
            Of::Paper => Whose::Canvas,
            Of::Library => Whose::Library,
            Of::Cards(cards) => {
                let ids: Option<Vec<_>> = cards.iter().map(|card| card.id.clone()).collect();
                let ids = ids?.into_iter().filter(|id| !self.is_end(id));
                Whose::Cards(ids.collect())
            }
            Of::Socket(spot) => Whose::Port(Socket {
                endpoint: spot.end()?,
                input: matches!(spot.part, Some((Side::Input, ..))),
            }),
            Of::Cable(from, to) => {
                let (from, to) = (from.end()?, to.end()?);
                let mut wires = self.worker.snapshot.graph.connections.iter();
                let wire = wires.find(|wire| wire.from == from && wire.to == to)?;
                Whose::Cable(wire.clone())
            }
            Of::Project => {
                let path = self.file()?.to_owned();
                Whose::Tab(AskedTab {
                    id: 0,
                    path,
                    front: true,
                    ships: self.ships(cx),
                })
            }
            Of::Gemma => Whose::Gemma(newer),
        };
        let choices = self.menu_choices(whose, Pos::default(), Some(copied), cx);
        Some(self.petals_in(&choices, cx))
    }

    pub(in crate::editor) fn open_petals(&self, cx: &App) -> Option<Vec<Petal>> {
        Some(self.petals_in(self.choices()?, cx))
    }

    pub(in crate::editor) fn menu_is(&self, meant: &MenuOf) -> bool {
        let Some(choices) = self.choices() else {
            return false;
        };
        let of = match (meant, &choices.whose) {
            (MenuOf::Project(target), Whose::Thing(stash::Thing::Project(own), _)) => {
                return own.same(target);
            }
            (MenuOf::Project(_), _) => return false,
            (MenuOf::Of(of), _) => of,
        };
        match (of, &choices.whose) {
            (Of::Paper, Whose::Canvas)
            | (Of::Library, Whose::Library)
            | (Of::Gemma, Whose::Gemma(_)) => true,
            (Of::Cards(cards), Whose::Cards(own)) => {
                let ids = cards.iter().filter_map(|card| card.id.as_deref());
                let ids: std::collections::HashSet<_> = ids.filter(|id| !self.is_end(id)).collect();
                ids == own.iter().map(String::as_str).collect()
            }
            (Of::Socket(spot), Whose::Port(own)) => {
                let input = matches!(spot.part, Some((Side::Input, ..)));
                own.input == input && spot.end().as_ref() == Some(&own.endpoint)
            }
            (Of::Socket(spot), Whose::Cable(wire)) => {
                let end = spot.end();
                [&wire.from, &wire.to]
                    .into_iter()
                    .any(|own| end.as_ref() == Some(own))
            }
            (Of::Cable(from, to), Whose::Cable(wire)) => {
                from.end().as_ref() == Some(&wire.from) && to.end().as_ref() == Some(&wire.to)
            }
            (Of::Project, Whose::Tab(tab)) => self.file() == Some(tab.path.as_path()),
            _ => false,
        }
    }

    fn petals_in(&self, choices: &Choices, cx: &App) -> Vec<Petal> {
        let mut petals = vec![];
        self.collect_petals(choices, Page::First, &[], cx, &mut petals);
        petals
    }

    fn collect_petals(
        &self,
        choices: &Choices,
        page: Page,
        above: &[String],
        cx: &App,
        petals: &mut Vec<Petal>,
    ) {
        for choice in self.offered(choices, page, cx) {
            if matches!(
                choice.item,
                Item::Share | Item::Turn(Page::Watch) | Item::Watch(_)
            ) {
                continue;
            }
            let within = match choice.item {
                Item::Turn(page) => Some(page),
                _ => None,
            };
            let path: Vec<_> = above.iter().chain([&choice.text]).cloned().collect();
            let leads = choice.item.leads();
            let opens = within.filter(|_| leads || !choice.there());
            if let Item::Edit(kind, Some(_)) = &choice.item
                && !self.owns(kind)
                && self
                    .worker
                    .library
                    .get(kind)
                    .is_some_and(|node| node.listed)
            {
                let mut copy = self.petal(choices, choice.clone(), path.clone(), false);
                copy.path.push("Make a copy".into());
                copy.effect = Some(Effect::Ask("write new code"));
                copy.asks = Asks::Copy;
                petals.push(copy);
            }
            petals.push(self.petal(choices, choice, path.clone(), leads));
            if let Some(page) = opens {
                self.collect_petals(choices, page, &path, cx, petals);
            }
        }
    }

    fn petal(&self, choices: &Choices, choice: Choice, path: Vec<String>, leads: bool) -> Petal {
        let makes = match (&choice.item, &choices.whose) {
            (Item::Group, _) => Some("Group".into()),
            (Item::Duplicate, Whose::Cards(cards)) => match &cards[..] {
                [card] => self.worker.thing(card),
                _ => None,
            },
            _ => None,
        };
        use super::authoring::packages::Want;
        use super::{stash::Thing, writing::Writing};
        use crate::editor::{clipboard::Transfer, surface::Outlet};
        let effect = match &choice.item {
            Item::NewNode(_)
            | Item::Ask(Want::File | Want::Copy, _)
            | Item::Strike(Writing::Code, _)
            | Item::Line(_) => Some(Effect::Ask("write new code")),
            Item::Package(_)
            | Item::Sure(_)
            | Item::Ask(Want::Package | Want::Dependency | Want::Version, _) => {
                Some(Effect::Ask("change packages"))
            }
            Item::Put(_) => Some(Effect::Ask("put code in your library for every project")),
            Item::Take(_) => Some(Effect::Ask(
                "replace project code with code from your library",
            )),
            Item::Save(_) => Some(Effect::Ask("save a variant or group in your library")),
            Item::Remove(Thing::Saved(_) | Thing::Node(_))
            | Item::Rename(Thing::Saved(_) | Thing::Node(_)) => {
                Some(Effect::Ask("change a file in your library"))
            }
            Item::Screen(..) => Some(Effect::Ask("capture a screen or window")),
            Item::Device(..) if choice.chosen => None,
            Item::Device(_, _, Some(Outlet::Camera)) => Some(Effect::Ask("turn on a camera")),
            Item::Device(_, _, Some(Outlet::Microphone)) => {
                Some(Effect::Ask("turn on a microphone"))
            }
            Item::Device(_, _, Some(Outlet::Screen | Outlet::Window)) => {
                Some(Effect::Ask("capture a screen or window"))
            }
            Item::Device(
                target,
                address,
                None
                | Some(
                    Outlet::Midi
                    | Outlet::MidiInput
                    | Outlet::Serial
                    | Outlet::Pad
                    | Outlet::ScreenOutput
                    | Outlet::Sound,
                ),
            ) => Some(Effect::Device(target.clone(), address.clone())),
            Item::Browser(..) => Some(Effect::Ask("run a group in a browser")),
            Item::OpenBrowser(_) => Some(Effect::Ask("open a link in your browser")),
            Item::Meet(..)
            | Item::Address(_)
            | Item::Give(_, Some(_))
            | Item::Share
            | Item::Watch(_) => Some(Effect::Ask("connect to another computer")),
            Item::Folder(path) | Item::Code(path) => Some(Effect::Folder(path.clone())),
            Item::Travel(way) => Some(Effect::Travel(*way)),
            Item::Transfer(Transfer::Paste) => Some(Effect::Paste),
            Item::Place(key) => Some(Effect::Place(key.clone())),
            Item::Between((key, saved), wire, target) => Some(Effect::Between(
                key.clone(),
                saved.clone(),
                wire.input_end(target).clone(),
            )),
            Item::Wear(id, saved) => Some(Effect::Wear(id.clone(), saved.clone())),
            Item::Duplicate => Some(Effect::Duplicate),
            Item::Factory(ids) => Some(Effect::Reset(ids.clone())),
            Item::ResetArgument(target) => Some(Effect::Argument(target.clone())),
            Item::Variant(id, change @ (gemma::Change::Pick(_) | gemma::Change::Remove)) => {
                Some(Effect::Variant(id.clone(), change.clone()))
            }
            Item::Click(socket) | Item::Unplug(socket) => Some(Effect::Unplug(socket.clone())),
            Item::Record(id, _) => Some(Effect::Input(Endpoint {
                node: id.clone(),
                port: "save".into(),
            })),
            Item::File(Command::Again) => Some(Effect::Again),
            Item::File(Command::Save) => Some(Effect::Save),
            Item::Version
            | Item::Connect
            | Item::Licenses
            | Item::Settings
            | Item::Turn(_)
            | Item::More
            | Item::Playback
            | Item::FindInProject
            | Item::FindSlow
            | Item::Trace(_)
            | Item::CompareFile
            | Item::ComparePast(_)
            | Item::CompareVariant(..)
            | Item::Review(..)
            | Item::File(
                Command::New
                | Command::Open
                | Command::SaveAs
                | Command::Export
                | Command::Close
                | Command::StartPage
                | Command::NextTab
                | Command::Settings,
            )
            | Item::Packages
            | Item::AddNode
            | Item::SelectAll
            | Item::Untangle(_)
            | Item::Chat
            | Item::Transfer(Transfer::Cut | Transfer::Copy)
            | Item::Channels
            | Item::Wireless(_)
            | Item::Insert(_)
            | Item::Leave
            | Item::Open(_)
            | Item::Name(_)
            | Item::Group
            | Item::Paper(..)
            | Item::Independent(_)
            | Item::Variant(_, gemma::Change::New(_) | gemma::Change::Rename(_))
            | Item::CopyLend
            | Item::Give(_, None)
            | Item::CopyBrowser(_)
            | Item::Screens(..)
            | Item::Ungroup
            | Item::Replace
            | Item::Deselect(_)
            | Item::Delete
            | Item::Order(..)
            | Item::Web
            | Item::Lay(..)
            | Item::StopFilm
            | Item::Browse(_)
            | Item::Edit(..)
            | Item::Rename(Thing::Project(_))
            | Item::Copy(_)
            | Item::Export(_)
            | Item::Remove(Thing::Project(_))
            | Item::Unavailable
            | Item::See(_)
            | Item::Strike(Writing::Entry | Writing::Line(_), _)
            | Item::Letters(_)
            | Item::Tab(_, Deed::SaveAs | Deed::Export | Deed::Rename) => None,
        };
        Petal {
            effect,
            path,
            there: choice.there(),
            asks: choice.item.asks(),
            copies: matches!(choice.item, Item::Duplicate),
            renames: matches!(choice.item, Item::Name(_)),
            selects: matches!(choice.item, Item::Variant(_, gemma::Change::Pick(_))),
            side: match choice.item {
                Item::Variant(..) | Item::Turn(Page::Variants | Page::Setups) => None,
                _ => choice.side,
            },
            leads,
            makes,
        }
    }

    pub(in crate::editor) fn flower_depth(&self) -> Option<usize> {
        Some(self.choices()?.stem.len())
    }

    pub(in crate::editor) fn petal_seat(&self, word: &str, cx: &App) -> Option<(Pos, bool)> {
        let choices = self.choices()?;
        let nine = self.nine(choices, cx);
        petal_seat(&nine, &choices.now.bloom, word)
    }

    pub(in crate::editor) fn asks_words(&self) -> bool {
        let entry = self.controls.entry.as_ref();
        let line = entry.is_some_and(|entry| matches!(entry.target, Input::Name(_)));
        let popup = self.popup.as_ref();
        line || popup.is_some_and(|popup| matches!(popup.face, Face::Naming(_)))
    }

    pub(in crate::editor) fn close_sign(&self, cx: &App) -> Option<(Pos, MouseButton)> {
        if let Some(choices) = self.choices() {
            return Some((choices.center, MouseButton::Middle));
        }
        if self.popup.is_some() {
            return None;
        }
        let at = if self.authoring.editing() {
            self.authoring.close_sign(cx)?
        } else if self.picker.is_some() || self.file_bar.read(cx).choosing() {
            let leave = self.aimed.leave.get();
            (!leave.is_empty()).then(|| leave.center())?
        } else {
            return None;
        };
        Some((at, MouseButton::Left))
    }

    pub(in crate::editor) fn open_things(&self, cx: &App) -> Option<String> {
        let files = self.file_bar.read(cx);
        if let Some(popup) = &self.popup {
            return Some(match &popup.face {
                Face::Choices(choices) => {
                    let nine = self.nine(choices, cx);
                    let petals =
                        (0..SEATS).filter_map(|seat| Some(nine[seat].as_ref()?.text.clone()));
                    let petals = gemma::words::list(petals, SEATS).unwrap_or_default();
                    format!("a menu with {petals}")
                }
                Face::Naming(_) => "a line for a name".into(),
                Face::Question(..) => "a question for the user".into(),
                Face::Opened(target, _) => format!("the choice of {}", target.key),
                Face::Channels(_) => "the list of channels".into(),
            });
        }
        if files.filing() {
            return Some(files.describe(self.browser.read(cx), cx));
        }
        if self.authoring.editing() {
            return Some("the page where a node is written".into());
        }
        self.picker.as_ref().map(|_| "the library".into())
    }

    pub(in crate::editor) fn engages(&self, cx: &App) -> Option<&'static str> {
        let files = self.file_bar.read(cx);
        if let Some(popup) = &self.popup {
            return Some(match &popup.face {
                Face::Choices(_) => "a menu is open",
                Face::Naming(_) => "a name is being written",
                Face::Question(..) => "a question is open",
                Face::Opened(..) | Face::Channels(_) => "a list is open",
            });
        }
        let searched = self.gallery.as_ref();
        if self.controls.entry.is_some() {
            Some("a field is open")
        } else if files.filing() || files.choosing() || files.asks() {
            Some("the file window is open")
        } else if self.authoring.editing() {
            Some("the code page is open")
        } else if self.picker.is_some() {
            Some("the library is open")
        } else if self.inspection.is_some() {
            Some("a page is open")
        } else if self.inspector.is_some() || self.strip.asked() {
            Some("a slip is open")
        } else if self.hand.is_some() || self.wire_source.is_some() || self.drag.is_some() {
            Some("something is picked up")
        } else if searched.is_some_and(|it| it.read(cx).filter_text().is_some()) {
            Some("a search is open")
        } else {
            None
        }
    }

    pub(in crate::editor) fn press_beside(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.commit_entry();
        let written = match self.popup.as_ref().map(|popup| &popup.face) {
            None | Some(Face::Question(..)) => true,
            Some(Face::Naming(naming)) => naming.written(cx),
            Some(_) => false,
        };
        if !self.leave_name(window, cx) && !written {
            self.shut_popup(window, cx);
        }
        self.redraw(cx);
        cx.notify();
    }

    pub(in crate::editor) fn stop_typing_path(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if std::mem::take(&mut self.aimed.typing_path) && self.file_bar.read(cx).choosing() {
            self.file_bar.update(cx, |bar, cx| bar.cancel(window, cx));
            self.browser.update(cx, |browser, _| browser.rest());
            self.controls.wanting = None;
        }
    }

    pub(in crate::editor) fn hands_free(
        &mut self,
        keeps: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.hands_off(cx);
        self.drop_held(cx);
        self.worker.finish_setting(false);
        if !keeps {
            self.abandon_page(cx);
            self.leave_entry();
        }
        self.fold_strip();
        self.inspector = None;
        if self.drag.is_some() || self.wire_source.is_some() || self.hand.is_some() {
            self.escape(cx);
        }
        self.drop_all();
        if self.picker.is_some() {
            self.shut_library(window, cx);
        }
        self.mark_card(None, cx);
        self.redraw(cx);
        cx.notify();
    }

    pub(in crate::editor) fn marked(&self) -> Option<&str> {
        self.aimed.card.as_deref()
    }

    pub(in crate::editor) fn mark_card(&mut self, card: Option<&str>, cx: &mut Context<Self>) {
        let old = std::mem::replace(&mut self.aimed.card, card.map(str::to_owned));
        self.aimed.seats.borrow_mut().clear();
        self.aimed.drags.borrow_mut().clear();
        self.aimed.pressed = None;
        let cards = old.into_iter().chain(card.map(str::to_owned));
        self.canvas.owe(cards);
        self.redraw(cx);
    }

    pub(in crate::editor) fn handles(&self, card: &str) -> Option<Vec<Handle>> {
        Some(self.aimed.handles(card)).filter(|handles| !handles.is_empty())
    }

    pub(in crate::editor) fn drag_at(&self, id: &str, at: Pos) -> Option<Grasp> {
        let hit = self.canvas.painted(id)?.left_control(at)?;
        self.aimed
            .drags
            .borrow()
            .iter()
            .find_map(|(own, grasp)| (*own == hit).then(|| grasp.clone()))
    }

    pub(in crate::editor) fn grasp_seat(
        &self,
        card: &str,
        grasp: &Grasp,
    ) -> Option<Bounds<Pixels>> {
        let handles = self.aimed.handles(card);
        let mut bounds = handles.iter().find(|handle| handle.grasp == *grasp)?.bounds;
        if let Grasp::Field { key, path, .. } = grasp {
            for handle in &handles {
                if let Grasp::Slide {
                    key: own,
                    path: part,
                    ..
                } = &handle.grasp
                    && key == own
                    && path == part
                    && bounds.contains(&handle.bounds.center())
                    && handle.bounds.right() < bounds.right()
                {
                    bounds.size.width = bounds.right() - handle.bounds.right();
                    bounds.origin.x = handle.bounds.right();
                }
            }
        }
        Some(bounds)
    }
}

pub(super) fn arrow(color: u32, scale: f32) -> gpui::Canvas<()> {
    let paint = move |bounds: Bounds<Pixels>, (), window: &mut Window, _: &mut App| {
        let points = ARROW.map(|(x, y)| bounds.origin + pos(x * scale, y * scale));
        for (path, color) in [
            (PathBuilder::stroke(px(4. * scale)), CREAM),
            (PathBuilder::stroke(px(1.6 * scale)), color),
            (PathBuilder::fill(), color),
        ] {
            let mut path = path;
            path.add_polygon(&points, true);
            if let Ok(path) = path.build() {
                window.paint_path(path, rgb(color));
            }
        }
    };
    let size = |at: f32| px(at * scale);
    canvas(|_, _, _| (), paint).w(size(16.)).h(size(17.))
}

impl Tabs {
    fn spot(&self, on: &Spot, cx: &App) -> Option<Pos> {
        let front = self.front.read(cx);
        front.shows_cards(cx).then(|| front.spot_seen(on)).flatten()
    }

    pub(in crate::editor) fn nest(&self, window: &Window) -> Pos {
        let nest = self.hand.nest.get();
        match nest.is_empty() {
            false => nest.origin,
            true => {
                let view = window.viewport_size();
                point(view.width, view.height) - pos(120., INSET + FIELD / 2.)
            }
        }
    }

    pub(in crate::editor) fn hand_layer(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if self.front.read(cx).visit.is_some() {
            return vec![];
        }
        let seats = self.hand.seats.iter();
        let present: Vec<_> = seats.map(|seat| self.present(seat)).collect();
        if !present.contains(&true) {
            self.hand.marks.set(Bounds::default());
            return vec![];
        }
        let mut sways = false;
        for at in 0..self.hand.seats.len() {
            let seat = &mut self.hand.seats[at];
            let working = self.hand.holder == Some(seat.id) && seat.pointer.on.is_none();
            let editor = working.then(|| self.front.read(cx));
            let style = working
                .then(|| window.cursor_style())
                .flatten()
                .unwrap_or(CursorStyle::Arrow);
            sways |= seat.glove.pose(style, seat.pointer.holds, editor);
            let on = self.hand.seats[at].pointer.on.clone();
            let seen = on.and_then(|on| self.spot(&on, cx));
            let since = self.hand.seats[at].pointer.since;
            let seen = seen.map(|seen| seen + drift(since.elapsed()));
            sways |= seen.is_some();
            let nest = self.hand.seats[at].pointer.home;
            let nest = nest.then(|| self.nest(window));
            if let Some(seen) = seen.or(nest) {
                self.hand.seats[at].pointer.at = seen;
            }
        }
        if sways && motion::enabled() {
            cx.on_next_frame(window, |_, _, cx| cx.notify());
        }
        let mut view = window.viewport_size();
        view.width -= self.front.read(cx).aimed.chat;
        let out = self.hand.seats.iter_mut().zip(&present);
        let out = out.filter(|(seat, present)| **present && !seat.pointer.home);
        let pointers = out.map(|(seat, _)| Self::hand_pointer(seat, view));
        let pointers: Vec<_> = pointers.collect();
        let mut marks = row()
            .absolute()
            .bottom(px(INSET))
            .right(px(INSET) + self.front.read(cx).aimed.chat)
            .occlude()
            .accept_kept_input()
            .rounded_full()
            .bg(rgb(CREAM))
            .shadow(rim())
            .child(bar::measured(self.hand.marks.clone()));
        for seat in self.hand.seats.iter().filter(|seat| self.present(seat)) {
            let mut mark = row()
                .text_color(rgb(palette::INK))
                .size(px(FIELD))
                .justify_center()
                .child(arrow(seat.color, 0.9));
            let asks = self
                .hand
                .question(self.front.entity_id())
                .is_some_and(|q| q.guest == seat.id);
            if asks {
                if !self.hand.panel.open {
                    mark = mark
                        .w_auto()
                        .px(px(12.))
                        .gap(px(6.))
                        .child(bold("Answer", WORD));
                }
            } else if self.hand.holder.is_none()
                && self.hand.queue.next(self.owner(seat.id)).is_some()
            {
                let waiting = self.hand.pressing
                    || self.occupied(cx).is_some()
                    || self.hand.delay().as_secs_f32() > 0.8;
                mark = mark
                    .w_auto()
                    .px(px(12.))
                    .gap(px(6.))
                    .child(bold(if waiting { "Waiting" } else { "Resuming…" }, WORD));
            }
            let id = seat.id;
            let unread = asks && !self.hand.panel.open
                || self.hand.chats.get(&self.here()).is_some_and(|chat| {
                    chat.unread && chat.messages.last().is_some_and(|m| m.name == seat.name)
                });
            marks = marks.child(
                mark.relative()
                    .rounded_full()
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(palette::CREASE)))
                    .when(unread, |s| {
                        s.child(dot(palette::RED).absolute().top(px(1.)).right(px(1.)))
                    })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.toggle_chat(Some(id), cx);
                        }),
                    ),
            );
        }
        let mut layers = vec![
            marks
                .child(bar::measured(self.hand.nest.clone()))
                .into_any_element(),
        ];
        for tab in &self.open {
            let Some(batch) = self
                .hand
                .queue
                .batches
                .iter()
                .find(|b| tab.of(b.owner.desk))
            else {
                continue;
            };
            let Some(seat) = self.hand.seat(batch.owner.guest) else {
                continue;
            };
            let Some([left, wide]) = self.ways.seat(tab.id) else {
                continue;
            };
            let [from, till] = self.strip(window, cx);
            if left < from || left + 18. > till || wide < 32. {
                continue;
            }
            let paused = !self.shows(tab) || self.hand.holder != Some(seat.id);
            layers.push(
                row()
                    .absolute()
                    .left(px(left + 16.))
                    .top(px(3.))
                    .gap(px(1.))
                    .child(arrow(seat.color, 0.6))
                    .when(paused, |s| {
                        s.child(bold("Ⅱ", 9.).text_color(rgb(palette::INK)))
                    })
                    .into_any_element(),
            );
        }
        layers.extend(pointers);
        layers
    }

    fn hand_pointer(seat: &mut Seat, view: gpui::Size<Pixels>) -> AnyElement {
        let edge = point(view.width, view.height);
        let at = seat.pointer.at.clamp(&Pos::default(), &edge);
        let name = row()
            .h(px(21.))
            .px(px(8.))
            .rounded_full()
            .bg(rgb(seat.color))
            .text_color(rgb(ink(seat.color)))
            .shadow(ring())
            .child(bold(&*seat.name, WORD));
        let says = seat.pointer.says.clone().map(|says| {
            slip()
                .max_w(px(SAYS))
                .px(px(13.))
                .py(px(9.))
                .text_size(px(14.))
                .child(says)
        });
        let words = column().items_start().gap(px(6.)).child(name);
        let words = gpui::anchored()
            .position(at + pos(12., 19.))
            .snap_to_window_with_margin(px(8.))
            .child(words.children(says));
        let tip = seat.glove.draw(seat.color, at);
        let both = div().absolute().inset_0().child(tip).child(words);
        both.into_any_element()
    }
}

fn ring() -> Vec<gpui::BoxShadow> {
    vec![gpui::BoxShadow::new(px(0.), px(0.), rgb(CREAM).into()).spread_radius(px(1.5))]
}

fn petal_seat(nine: &nine::Nine, bloom: &flower::Bloom, word: &str) -> Option<(Pos, bool)> {
    let seat = |wanted: &dyn Fn(&Choice) -> bool| {
        (0..SEATS).find(|seat| nine[*seat].as_ref().is_some_and(wanted))
    };
    let own = seat(&|own| own.text == word);
    let more = own.is_none();
    let seat = own.or_else(|| seat(&|own| matches!(own.item, Item::More)))?;
    (!bloom.left(seat)).then(|| (bloom.spot(seat), more))
}

#[test]
fn the_hand_can_reach_open_and_leave_group_without_a_display_frame() {
    let center = pos(535., 546.);
    let now = Instant::now();
    for (item, word) in [
        (Item::Open("box".into()), "Open"),
        (Item::Leave, "Leave group"),
    ] {
        let choices = vec![Choice::new(item, word), Choice::new(Item::More, "More")];
        let menu = nine::arrange(choices, 0, nine::Heart::default());
        let mut bloom = flower::Bloom::new(center, now);
        bloom.fit(&menu, None);
        motion::offscreen(|| bloom.step(now, center, flower::Pose::Open(None)));
        let (at, more) = petal_seat(&menu, &bloom, word).unwrap();
        assert!(!more);
        let hit = bloom.touched(at).unwrap();
        assert_eq!(menu[hit].as_ref().unwrap().text, word);
    }
}
