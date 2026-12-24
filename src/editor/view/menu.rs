use super::{
    files::{Command as File, Errand, TOP},
    popup::Face,
    stash::Thing,
    *,
};
use crate::editor::{
    catalog::Destination,
    clipboard::Transfer,
    controls::Target,
    history::Way,
    playback::Command,
    projects::home,
    stash::{self, Fit, Goal, Saved},
    surface::Outlet,
};
use gpui::{Entity, Focusable as _, Keystroke, ScrollHandle};
use gpui_component::input::{Input, InputState};
use std::{path::PathBuf, sync::Arc};

const SPEEDS: [f64; 5] = [0.25, 0.5, 1., 2., 4.];
const RATES: [u32; 4] = [60, 120, 240, 1000];
pub(super) const WIDTH: f32 = 300.;
const LINE: f32 = 32.;
const PHOTO: gpui::Size<f32> = gpui::Size {
    width: 40.,
    height: 25.,
};

pub(super) enum Whose {
    Main,
    Library,
    Canvas,
    Cards(Vec<String>),
    Thing(Thing),
    Device(Target, Outlet, Vec<String>),
}

#[derive(Clone, Copy, PartialEq)]
enum Subject {
    Title,
    Rate,
}

struct Typing {
    subject: Subject,
    input: Entity<InputState>,
    trouble: Option<String>,
}

pub(super) struct Choices {
    pub whose: Whose,
    mark: Option<usize>,
    reveal: bool,
    typing: Option<Typing>,
    own: bool,
    scroll: ScrollHandle,
}

impl Choices {
    fn types(&self, subject: Subject) -> Option<&Typing> {
        let typing = self.typing.as_ref();
        typing.filter(|typing| typing.subject == subject)
    }

    pub fn object(&mut self, reason: &str) -> bool {
        let typing = self.typing.as_mut();
        let typing = typing.filter(|typing| typing.subject == Subject::Title);
        typing
            .map(|typing| typing.trouble = Some(reason.to_owned()))
            .is_some()
    }
}

#[derive(Clone)]
pub(super) enum Item {
    Reset,
    Play,
    Step,
    Speed(f64),
    Rate,
    Hertz(u32),
    Field,
    Title,
    Travel(Way),
    File(File),
    NewNode,
    Packages,
    AddNode,
    Transfer(Transfer),
    SelectAll,
    Frame(bool),
    Open(String),
    Name(String),
    Group,
    Ungroup,
    Replace,
    Duplicate,
    Delete,
    Factory(Vec<String>),
    Wear(String, Arc<Saved>),
    Save(Vec<String>),
    Order(Errand, Endpoint),
    StopFilm,
    Browse(String),
    Edit(String),
    Put(String, bool),
    Take(String, bool),
    Rename(Thing),
    Copy(PathBuf),
    Folder(PathBuf),
    Remove(Thing),
    Device(Target, String),
    Screen(Target),
}

impl Item {
    fn stays(&self) -> bool {
        matches!(
            self,
            Self::Reset
                | Self::Play
                | Self::Step
                | Self::Speed(_)
                | Self::Rate
                | Self::Hertz(_)
                | Self::Field
                | Self::Title
                | Self::Travel(_)
        )
    }
}

pub(super) struct Choice {
    item: Item,
    text: String,
    keys: &'static str,
    side: Option<String>,
    icon: Option<&'static str>,
    under: Option<String>,
    able: bool,
    chosen: bool,
}

impl Choice {
    pub fn new(item: Item, text: impl Into<String>) -> Self {
        Self {
            item,
            text: text.into(),
            keys: "",
            side: None,
            icon: None,
            under: None,
            able: true,
            chosen: false,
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

    pub fn unless(self, trouble: Option<String>) -> Self {
        Self {
            able: trouble.is_none(),
            under: trouble,
            ..self
        }
    }

    pub fn icon(self, icon: &'static str) -> Self {
        let icon = Some(icon);
        Self { icon, ..self }
    }
}

pub(super) enum Line {
    Rule,
    Note(Div),
    Choice(Choice),
    Keys(Div, Vec<Choice>),
    Field(Choice),
}

impl Line {
    fn choices(self) -> Vec<Choice> {
        match self {
            Self::Rule | Self::Note(_) => vec![],
            Self::Choice(choice) | Self::Field(choice) => vec![choice],
            Self::Keys(_, choices) => choices,
        }
    }
}

impl From<Choice> for Line {
    fn from(choice: Choice) -> Self {
        Self::Choice(choice)
    }
}

pub(super) fn title(text: impl Into<String>) -> Line {
    Line::Note(muted(text).px(px(9.)).pb(px(4.)))
}

pub(super) fn paragraphs(parts: impl IntoIterator<Item = Vec<Line>>) -> Vec<Line> {
    let mut lines = vec![];
    for part in parts.into_iter().filter(|part| !part.is_empty()) {
        if !lines.is_empty() {
            lines.push(Line::Rule);
        }
        lines.extend(part);
    }
    lines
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

fn printed(keys: &str) -> String {
    if cfg!(target_os = "macos") {
        keys.replace("Ctrl+Shift+", "⇧⌘").replace("Ctrl+", "⌘")
    } else {
        keys.to_owned()
    }
}

fn next(
    rows: &[Vec<usize>],
    at: Option<usize>,
    key: &str,
    able: impl Fn(usize) -> bool,
    likely: impl Fn(usize) -> bool,
) -> Option<usize> {
    let found = rows.iter().enumerate().find_map(|(row, items)| {
        let place = items.iter().position(|item| Some(*item) == at)?;
        Some((row, place))
    });
    let usable = |item: &usize| able(*item);
    let n = rows.len();
    match (key, found) {
        ("left", Some((row, place))) => {
            let mut before = rows[row][..place].iter().rev().copied();
            before.find(usable).or(at)
        }
        ("right", Some((row, place))) => {
            let mut after = rows[row][place + 1..].iter().copied();
            after.find(usable).or(at)
        }
        ("up" | "down", _) => (1..=n).find_map(|far| {
            let row = match (key, found) {
                ("up", Some((row, _))) => row + n - far,
                ("up", None) => n - far,
                (_, Some((row, _))) => row + far,
                (_, None) => far - 1,
            };
            let mut usable = rows[row % n].iter().copied().filter(|item| able(*item));
            let first = usable.clone().next();
            usable.find(|item| likely(*item)).or(first)
        }),
        _ => at,
    }
}

impl Editor {
    pub(super) fn open_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_choices(Whose::Main, pos(MENU_LEFT, TOP), window, cx);
    }

    pub(in crate::editor) fn shows_menu(&self) -> bool {
        self.choices()
            .is_some_and(|choices| matches!(choices.whose, Whose::Main))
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

    pub(in crate::editor) fn open_card_menu(
        &mut self,
        id: &str,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_panel(id) || self.film.is_some() {
            return;
        }
        if !self.selected.contains(id) {
            self.select_card(id, false);
        }
        self.selected_wire = None;
        self.open_choices(Whose::Cards(self.groupable()), at, window, cx);
    }

    fn open_selection_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cards = self.groupable();
        let Some(extent) = self.extent(cards.iter().map(String::as_str)) else {
            return self.open_canvas_menu(self.pointer, window, cx);
        };
        let corner = self.camera.project(extent.origin) + pos(24., 24.);
        let view = window.viewport_size();
        let corner = corner.clamp(&Pos::default(), &point(view.width, view.height));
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
        let choices = Choices {
            whose,
            mark: None,
            reveal: false,
            typing: None,
            own: self.file().and_then(home::own).is_some(),
            scroll: ScrollHandle::new(),
        };
        self.open_popup(at, Face::Choices(choices));
        self.focus.focus(window, cx);
        self.rescan_stash(cx);
        cx.notify();
    }

    fn choices(&self) -> Option<&Choices> {
        match &self.popup.as_ref()?.face {
            Face::Choices(choices) => Some(choices),
            _ => None,
        }
    }

    fn choices_mut(&mut self) -> Option<&mut Choices> {
        match &mut self.popup.as_mut()?.face {
            Face::Choices(choices) => Some(choices),
            _ => None,
        }
    }

    fn lines(&self, choices: &Choices, cx: &gpui::App) -> Vec<Line> {
        match &choices.whose {
            Whose::Main => self.main_lines(choices, cx),
            Whose::Library => vec![
                Choice::new(Item::NewNode, "New node").into(),
                Choice::new(Item::Packages, "Packages").into(),
            ],
            Whose::Canvas => self.canvas_lines(cx),
            Whose::Cards(cards) => {
                let at = self.popup.as_ref().map(|popup| popup.at);
                self.card_lines(cards, at.unwrap_or_default())
            }
            Whose::Thing(thing) => self.thing_lines(thing, cx),
            Whose::Device(target, of, found) => self.device_lines(target, *of, found),
        }
    }

    fn main_lines(&self, choices: &Choices, cx: &gpui::App) -> Vec<Line> {
        let rates = choices.types(Subject::Rate);
        let status = &self.worker.status;
        let sound = status.fault.is_none();
        let word = |text| div().flex_1().child(text);
        let time = self.time();
        let (icon, play) = match status.runs() {
            true => ("pause.svg", "Pause"),
            false => ("play.svg", "Play"),
        };
        let time = word(time)
            .text_size(px(15.))
            .text_color(rgb(if status.runs() { TEXT } else { MUTED }));
        let step = Choice::new(Item::Step, "Step").icon("step.svg");
        let keys = vec![
            Choice::new(Item::Reset, "Reset to 0 s").icon("start.svg"),
            Choice::new(Item::Play, play)
                .icon(icon)
                .keys("Space")
                .able(sound),
            step.keys("Right").able(sound && !self.worker.will_run()),
        ];
        let mut clock = vec![Line::Keys(time, keys)];
        if let Some((title, reason)) = self.time_trouble() {
            let text = muted(format!("{title}. {reason}")).px(px(9.)).pb(px(6.));
            clock.push(Line::Note(text.text_color(rgb(AMBER))));
        }
        let speeds = SPEEDS.map(|rate| Choice {
            chosen: status.rate == rate,
            ..Choice::new(Item::Speed(rate), format!("{rate}×")).able(sound)
        });
        let hz = self.worker.snapshot.graph.simulation_hz;
        let arrow = match rates {
            Some(_) => "expanded.svg",
            None => "collapsed.svg",
        };
        clock.push(Line::Keys(word("Speed".into()), speeds.into()));
        let rate = Choice::new(Item::Rate, "Simulation rate").icon(arrow);
        clock.push(rate.side(Some(format!("{hz} Hz"))).into());
        if let Some(rates) = rates {
            let own = RATES.map(|rate| Choice {
                chosen: hz == rate,
                ..Choice::new(Item::Hertz(rate), rate.to_string())
            });
            let note = match &rates.trouble {
                Some(trouble) => muted(trouble.clone()).text_color(rgb(AMBER)),
                None => muted("Changing the rate restarts at 0 s."),
            };
            clock.extend([
                Line::Keys(div().flex_1(), own.into()),
                Line::Field(Choice::new(Item::Field, "Apply")),
                Line::Note(note.px(px(9.)).py(px(4.))),
            ]);
        }
        let ways = [Way::Undo, Way::Redo].map(|way| {
            let step = self.history.name(way);
            let text = step.map_or(way.name().into(), |step| format!("{} {step}", way.name()));
            let choice = Choice::new(Item::Travel(way), text).keys(way.keys());
            choice.able(step.is_some()).into()
        });
        let bar = self.file_bar.read(cx);
        let files = File::ALL.map(|file| {
            let choice = Choice::new(Item::File(file), file.name()).keys(file.keys());
            choice.able(!bar.busy()).into()
        });
        let (name, folder, trouble) = bar.about();
        let note = |text: String| muted(text).px(px(9.)).pb(px(6.));
        let mut project: Vec<Line> = match choices.types(Subject::Title) {
            Some(typing) => {
                let under = match typing.trouble.clone() {
                    Some(trouble) => note(trouble).text_color(rgb(AMBER)),
                    None => note(folder),
                };
                vec![
                    Line::Field(Choice::new(Item::Title, "")),
                    Line::Note(under.pt(px(4.)).text_size(px(12.))),
                ]
            }
            None if choices.own => vec![
                Choice {
                    under: Some(folder),
                    ..Choice::new(Item::Title, name).keys("F2")
                }
                .able(!bar.busy())
                .into(),
            ],
            None => vec![Line::Note(
                column()
                    .px(px(9.))
                    .py(px(5.))
                    .gap(px(2.))
                    .child(library::one_line(label(name)))
                    .child(muted(folder).min_w_0()),
            )],
        };
        project.extend(trouble.map(|text| Line::Note(note(text).text_color(rgb(AMBER)))));
        project.extend(files);
        paragraphs([clock, ways.into(), project])
    }

    fn canvas_lines(&self, cx: &gpui::App) -> Vec<Line> {
        let mut lines = vec![Choice::new(Item::AddNode, "Add node").keys("Tab").into()];
        if self.clipped(cx).is_some() || self.clipped_files(cx).is_some() {
            let paste = Choice::new(Item::Transfer(Transfer::Paste), "Paste");
            lines.push(paste.keys("Ctrl+V").into());
        }
        if self.canvas_cards().any(|id| !self.is_panel(id)) {
            let all = Choice::new(Item::SelectAll, "Select all").keys("Ctrl+A");
            let frame = Choice::new(Item::Frame(false), "Frame all").keys("Home");
            lines.extend([all.into(), frame.into()]);
        }
        lines
    }

    pub(super) fn choices_key(
        &mut self,
        stroke: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let first = !self.held_key.repeats;
        let Some(choices) = self.choices() else {
            return false;
        };
        let typing = choices.typing.as_ref();
        let typing = typing.filter(|typing| typing.input.focus_handle(cx).is_focused(window));
        let typing = typing.map(|typing| typing.subject);
        let mark = choices.mark;
        let plain = !stroke.modifiers.modified();
        match stroke.key.as_str() {
            "escape" if typing == Some(Subject::Title) => {
                if let Some(choices) = self.choices_mut().filter(|_| first) {
                    choices.typing = None;
                    self.focus.focus(window, cx);
                }
            }
            "escape" | "f10" | "menu" if first => self.shut_popup(window, cx),
            key @ ("up" | "down") if plain => self.move_mark(key, window, cx),
            "enter" | "return" if first && typing.is_some() => self.submit_typing(window, cx),
            _ if typing.is_some() => return false,
            key @ ("left" | "right") if plain && mark.is_some() => self.move_mark(key, window, cx),
            key => {
                let marked = matches!(key, "enter" | "return" | "space") && plain;
                let mark = mark.filter(|_| marked);
                let keys = pressed(stroke);
                let lines = self.lines(choices, cx).into_iter();
                let mut all = lines.flat_map(Line::choices);
                let choice = match mark {
                    Some(at) => all.nth(at),
                    None => all.find(|choice| choice.keys == keys),
                };
                match choice.filter(|choice| choice.able) {
                    Some(choice) if first => self.take_choice(choice.item, window, cx),
                    None if !marked => return false,
                    _ => {}
                }
            }
        }
        true
    }

    pub(super) fn move_mark(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(choices) = self.choices() else {
            return;
        };
        let (mut rows, mut all) = (vec![], vec![]);
        for line in self.lines(choices, cx) {
            let own = line.choices();
            if !own.is_empty() {
                rows.push((all.len()..all.len() + own.len()).collect());
                all.extend(own);
            }
        }
        let likely = |at: usize| all[at].chosen || matches!(all[at].item, Item::Play);
        let mark = next(&rows, choices.mark, key, |at| all[at].able, likely);
        let typed = |item: &Item| match item {
            Item::Field => Some(Subject::Rate),
            Item::Title => Some(Subject::Title),
            _ => None,
        };
        let subject = mark.and_then(|at| typed(&all[at].item));
        let Some(choices) = self.choices_mut() else {
            return;
        };
        choices.mark = mark;
        choices.reveal = true;
        match &choices.typing {
            Some(typing) if subject == Some(typing.subject) => {
                (typing.input).update(cx, |input, cx| input.focus(window, cx));
            }
            _ => self.focus.focus(window, cx),
        }
    }

    pub(super) fn take_choice(&mut self, item: Item, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.popup.as_ref().map(|popup| popup.at) else {
            return;
        };
        if !item.stays() {
            self.shut_popup(window, cx);
        }
        let view = window.viewport_size();
        match item {
            Item::Reset => self.worker.queue(Edit::Transport(Command::Reset)),
            Item::Play => self.worker.play_or_pause(),
            Item::Step => self.worker.queue(Edit::Transport(Command::Step)),
            Item::Speed(rate) => self.worker.queue(Edit::Transport(Command::Rate(rate))),
            Item::Hertz(hz) => self.set_simulation_hz(hz, window, cx),
            Item::Field => self.submit_typing(window, cx),
            Item::Title => self.type_title(window, cx),
            Item::Rate => self.toggle_rates(window, cx),
            Item::Travel(way) => self.travel(way, cx),
            Item::File(command) => self
                .file_bar
                .update(cx, |bar, cx| bar.command(command, window, cx)),
            Item::NewNode => self.new_node(Destination::New, window, cx),
            Item::Packages => self.open_packages(window, cx),
            Item::AddNode => self.toggle_library(false, Some(at), window, cx),
            Item::Transfer(transfer) => self.transfer_cards(transfer, Some(at), view, cx),
            Item::SelectAll => self.select_all_cards(),
            Item::Frame(selection) => self.frame_cards(selection, view),
            Item::Open(group) => self.enter_group(&group, view),
            Item::Name(group) => self.begin_rename(&group),
            Item::Group => self.group_selection(),
            Item::Ungroup => self.ungroup_selection(),
            Item::Replace => self.toggle_library(true, None, window, cx),
            Item::Duplicate => self.duplicate_cards(),
            Item::Delete => self.delete(),
            Item::Factory(nodes) => {
                for id in &nodes {
                    self.stash.unwear(id);
                }
                self.worker.queue(Edit::Reset(nodes));
            }
            Item::Wear(id, saved) => {
                let goal = Goal::Apply(id);
                self.worker.queue(Edit::Fit(Box::new(Fit { saved, goal })));
            }
            Item::Save(cards) => self.name_saved(cards, at, window, cx),
            Item::Order(errand, from) => self.begin_order(errand, from, window, cx),
            Item::StopFilm => self.stop_film(cx),
            Item::Browse(kind) => self.browse_variants(kind, window, cx),
            Item::Edit(kind) => self.edit_node(&kind, window, cx),
            Item::Put(kind, agreed) => self.put_in_library(&kind, agreed, at, cx),
            Item::Take(kind, agreed) => self.take_from_library(&kind, agreed, at, cx),
            Item::Rename(thing) => self.rename_thing(thing, at, window, cx),
            Item::Copy(project) => self.copy_project(project, at, cx),
            Item::Folder(path) => cx.reveal_path(&path),
            Item::Remove(thing) => self.throw_away(thing, at, cx),
            Item::Device(target, name) => {
                self.worker
                    .set_field(&target.node, &target.key, name.into());
            }
            Item::Screen(target) => self.choose_screen(target, at, window, cx),
        }
        cx.notify();
    }

    fn toggle_rates(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = cx.new(|cx| {
            let most = gemma::MAX_SIMULATION_HZ;
            InputState::new(window, cx).placeholder(format!("Other, 1 to {most}"))
        });
        if let Some(choices) = self.choices_mut() {
            let shown = choices.types(Subject::Rate).is_some();
            choices.typing = (!shown).then_some(Typing {
                subject: Subject::Rate,
                input,
                trouble: None,
            });
        }
        self.focus.focus(window, cx);
    }

    fn begin_title(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let own = self.choices().is_some_and(|choices| choices.own);
        if own && !self.file_bar.read(cx).busy() {
            self.type_title(window, cx);
        }
    }

    fn type_title(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.file_bar.read(cx).about().0;
        let input = cx.new(|cx| InputState::new(window, cx).default_value(name));
        let Some(choices) = self.choices_mut() else {
            return;
        };
        if choices.types(Subject::Title).is_some() {
            return self.submit_typing(window, cx);
        }
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
        choices.typing = Some(Typing {
            subject: Subject::Title,
            input,
            trouble: None,
        });
    }

    pub(super) fn leave_title(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let choices = self.choices();
        let typing = choices.and_then(|choices| choices.types(Subject::Title));
        let fresh = typing.is_some_and(|typing| typing.trouble.is_none());
        if fresh {
            self.submit_typing(window, cx);
        }
        fresh
    }

    fn set_simulation_hz(&mut self, hz: u32, window: &mut Window, cx: &mut Context<Self>) {
        if self.worker.snapshot.graph.simulation_hz != hz {
            self.worker.queue(Edit::SimulationHz(hz));
        }
        if let Some(choices) = self.choices_mut() {
            choices.typing = None;
            choices.mark = None;
        }
        self.focus.focus(window, cx);
    }

    fn submit_typing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typing = self.choices_mut().and_then(|it| it.typing.as_mut());
        let Some(typing) = typing else { return };
        typing.trouble = None;
        let text = typing.input.read(cx).value();
        let trouble = match typing.subject {
            Subject::Rate => match text.trim().parse() {
                Ok(hz @ 1..=gemma::MAX_SIMULATION_HZ) => {
                    return self.set_simulation_hz(hz, window, cx);
                }
                _ => format!("Use a whole number from 1 to {}.", gemma::MAX_SIMULATION_HZ),
            },
            Subject::Title => match stash::title(&text) {
                Ok(name) => return self.retitle(name, window, cx),
                Err(trouble) => trouble,
            },
        };
        typing.trouble = Some(trouble);
        (typing.input).update(cx, |input, cx| input.focus(window, cx));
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
            "f10" if !held.modified() && first => self.open_menu(window, cx),
            "menu" | "f10" if menu && first => self.open_selection_menu(window, cx),
            "f2" if !held.modified() && first && self.selected.is_empty() => {
                if self.file().and_then(home::own).is_some() {
                    self.open_menu(window, cx);
                    self.begin_title(window, cx);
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

    pub(super) fn choices_panel(
        &mut self,
        most: Pixels,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        let reveal = std::mem::take(&mut self.choices_mut()?.reveal);
        let choices = self.choices()?;
        let lines = self.lines(choices, cx);
        if lines.is_empty() {
            return None;
        }
        let worn = lines.iter().filter_map(|line| match line {
            Line::Choice(Choice {
                item: Item::Wear(_, saved),
                ..
            }) => Some(saved.clone()),
            _ => None,
        });
        let worn: Vec<_> = worn.collect();
        let mut at = 0;
        let mut rows = vec![];
        for (row, line) in lines.into_iter().enumerate() {
            let first = at;
            rows.push(
                match line {
                    Line::Rule => div().h(px(1.)).my(px(6.)).bg(rgb(EDGE)),
                    Line::Note(note) => note,
                    Line::Choice(choice) => {
                        at += 1;
                        self.choice(choice, first, choices.mark, cx)
                    }
                    Line::Keys(label, keys) => {
                        at += keys.len();
                        let keys = keys.into_iter().zip(first..);
                        let keys = keys.map(|(key, at)| self.key(key, at, choices.mark, cx));
                        let line = super::row().h(px(LINE)).pl(px(9.)).pr(px(2.));
                        line.child(label).children(keys)
                    }
                    Line::Field(choice) => {
                        at += 1;
                        let input = choices.typing.as_ref().map(|typing| {
                            let input = Input::new(&typing.input).appearance(false);
                            let field = div().min_w_0().flex_1().rounded(px(6.)).bg(rgb(BG));
                            field.child(input.text_size(px(12.)))
                        });
                        let apply = (!choice.text.is_empty())
                            .then(|| button(&choice.text, false, cx, Self::submit_typing));
                        let line = super::row().px(px(9.)).gap(px(6.));
                        line.children(input).children(apply)
                    }
                }
                .flex_none(),
            );
            if reveal && choices.mark.is_some_and(|mark| (first..at).contains(&mark)) {
                choices.scroll.scroll_to_item(row);
            }
        }
        let panel = sheet()
            .p(px(7.))
            .id("choices")
            .w(px(WIDTH))
            .max_h(most)
            .overflow_y_scroll()
            .track_scroll(&choices.scroll)
            .children(rows)
            .into_any_element();
        self.develop_photos(&worn, self.photo_room(window), cx);
        Some(panel)
    }

    fn choice(
        &self,
        choice: Choice,
        at: usize,
        mark: Option<usize>,
        cx: &mut Context<Self>,
    ) -> Div {
        let able = choice.able;
        let ink = |s: Div| s.when(!able, |s| s.text_color(rgb(DIM)));
        let photo = match &choice.item {
            Item::Wear(_, saved) => {
                let photo = self.photo(saved, PHOTO.map(px));
                Some(photo.rounded(px(3.)).when(!able, |s| s.opacity(0.4)))
            }
            _ => None,
        };
        let under = choice.under;
        let words = column()
            .flex_1()
            .min_w_0()
            .child(library::one_line(div()).child(choice.text))
            .children(under.map(|under| muted(under).text_size(px(12.))));
        let keys = (!choice.keys.is_empty()).then(|| printed(choice.keys));
        let side = choice.side.or(keys);
        let part = row()
            .min_h(px(LINE))
            .px(px(if photo.is_some() { 5. } else { 9. }))
            .py(px(3.))
            .gap(px(10.))
            .children(photo)
            .child(words)
            .children(side.map(|side| ink(muted(side)).flex_none()))
            .children(choice.icon.map(|icon| symbol(icon, px(7.), MUTED)));
        Self::takeable(part, choice.item, able, at, mark, cx)
    }

    fn key(&self, choice: Choice, at: usize, mark: Option<usize>, cx: &mut Context<Self>) -> Div {
        let (able, chosen) = (choice.able, choice.chosen);
        let part = row().h(px(30.)).justify_center();
        let part = match choice.icon {
            Some(icon) => {
                let hint = match choice.keys {
                    "" => choice.text.clone(),
                    keys => format!("{} ({})", choice.text, printed(keys)),
                };
                let area = div().absolute().inset_0();
                part.relative()
                    .w(px(34.))
                    .child(symbol(icon, px(15.), if able { TEXT } else { DIM }))
                    .child(controls::full_label(area, hint.clone(), &hint))
            }
            None => part
                .px(px(7.))
                .text_size(px(12.))
                .text_color(rgb(if chosen { BLUE } else { MUTED }))
                .when(chosen, |s| s.font_weight(FontWeight::SEMIBOLD))
                .child(choice.text),
        };
        Self::takeable(part, choice.item, able, at, mark, cx)
    }

    fn takeable(
        part: Div,
        item: Item,
        able: bool,
        at: usize,
        mark: Option<usize>,
        cx: &mut Context<Self>,
    ) -> Div {
        part.rounded(px(6.))
            .when(!able, |s| s.text_color(rgb(DIM)))
            .when(able && mark == Some(at), |s| s.bg(rgb(LIT)))
            .when(able, |s| s.cursor_pointer())
            .on_mouse_move(cx.listener(move |this, _, _, cx| {
                let mark = able.then_some(at);
                if let Some(choices) = this.choices_mut()
                    && choices.mark != mark
                {
                    choices.mark = mark;
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    if able {
                        this.take_choice(item.clone(), window, cx);
                    }
                }),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_go_round_the_menu_and_skip_what_has_no_effect() {
        let rows = [vec![0, 1, 2], vec![3, 4, 5], vec![6], vec![7]];
        let able = |at| at != 2 && at != 6;
        let likely = |at| at == 1 || at == 4;
        let walk = |mut at: Option<usize>, keys: &[&str]| {
            for key in keys {
                at = next(&rows, at, key, able, likely);
            }
            at.unwrap()
        };
        assert_eq!(walk(None, &["down"]), 1);
        assert_eq!(walk(None, &["up"]), 7);
        assert_eq!(walk(None, &["up", "down"]), 1);
        assert_eq!(walk(Some(1), &["right"]), 1);
        assert_eq!(walk(Some(1), &["left", "left"]), 0);
        assert_eq!(walk(Some(1), &["down", "right"]), 5);
        assert_eq!(walk(Some(4), &["down"]), 7);
        assert_eq!(walk(Some(7), &["up"]), 4);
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
