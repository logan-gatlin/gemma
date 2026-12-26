use super::{
    Editor, Pos,
    disk::same_file,
    finger::{Finger, Touched},
    middle,
    motion::{self, Slide, TRAVEL},
    projects::{self, home},
    sources::Paths,
    stash::Refusal,
    view::{
        AskWriting, AskedTab, Command, Exit, Faces, Gap,
        frame::{headed, rims},
        line_input,
        offer::{Offer, Restart},
        pictures::Pictures,
    },
};
use crate::release::{self, Next};
use gpui::{
    App, AsyncWindowContext, Context, Entity, EntityId, EventEmitter, Focusable, Global,
    IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Render, Task,
    WeakEntity, Window, div, prelude::*, px,
};
use gpui_component::input::{InputEvent, InputState};
use std::{
    cell::Cell,
    collections::HashSet,
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Deed {
    Rename,
    SaveAs,
    Export,
}

pub(super) enum TabEvent {
    Does(usize, Deed, Pos),
    Names,
    About(Pos),
    Version,
    Asks(Command),
    Goes(PathBuf),
    Exports(PathBuf),
    Renames(PathBuf, String),
    Renamed(Result<PathBuf, Refusal>),
    Calls,
    Back,
    Gone,
}

impl EventEmitter<TabEvent> for Editor {}

#[derive(Default)]
struct Opened(Vec<PathBuf>);

impl Global for Opened {}

struct Head(f32);

impl Global for Head {}

pub(super) fn head(cx: &App) -> f32 {
    cx.try_global::<Head>().map_or(0., |head| head.0)
}

pub(super) fn set_head(head: f32, cx: &mut App) {
    cx.set_global(Head(head));
}

pub(super) fn opened(cx: &App) -> &[PathBuf] {
    cx.try_global::<Opened>().map_or(&[], |opened| &opened.0)
}

pub(super) fn is_open(path: &Path, cx: &App) -> bool {
    opened(cx).iter().any(|open| same_file(open, path))
}

pub(super) fn may_rename(project: &Path, cx: &App) -> bool {
    let alone = |own: PathBuf| {
        let mut others = opened(cx).iter().filter(|open| *open != project);
        !others.any(|open| open.starts_with(&own))
    };
    home::own(project).is_some_and(alone)
}

pub(super) struct Tab {
    pub id: usize,
    pub path: PathBuf,
    pub width: Slide,
    pub shift: Slide,
    pub calls: bool,
    editor: Option<Entity<Editor>>,
}

impl Tab {
    pub fn edition(&self, cx: &App) -> u64 {
        let editor = self.editor.as_ref();
        editor.map_or(0, |editor| editor.read(cx).edition())
    }
}

pub(super) struct Pull {
    id: usize,
    press: Pixels,
    began: bool,
    held: bool,
}

pub(super) struct Naming {
    pub id: usize,
    pub field: Entity<InputState>,
    pub trouble: Option<String>,
    busy: bool,
}

pub(super) struct Ghost {
    pub at: usize,
    pub width: Slide,
}

pub struct Tabs {
    home: Option<Entity<Editor>>,
    pub(super) open: Vec<Tab>,
    pub(super) ghosts: Vec<Ghost>,
    pub(super) front: Entity<Editor>,
    last: Option<Entity<Editor>>,
    agreed: Option<HashSet<EntityId>>,
    over: Option<(usize, Task<()>)>,
    pull: Option<Pull>,
    pub(super) room: Rc<Cell<Pixels>>,
    pub(super) cut: Gap,
    pub(super) under: Option<usize>,
    pub(super) pictures: Pictures<u64>,
    pub(super) faces: Arc<Faces>,
    count: usize,
    kept: Option<projects::Bar>,
    pub(super) offer: Entity<Offer>,
    next: Option<Next>,
    finger: Finger,
    pub(super) naming: Option<Naming>,
    due: Option<usize>,
    waits: Option<Task<()>>,
}

const SLACK: Pixels = px(4.);
const LINGER: Duration = Duration::from_millis(500);
const HURRY: Duration = Duration::from_secs(3);

enum Way {
    To(Command),
    Previous,
    At(usize),
}

impl Way {
    fn pressed(e: &KeyDownEvent, cx: &App) -> Option<Self> {
        let held = e.keystroke.modifiers;
        let key = e.keystroke.key.as_str();
        let one = held.number_of_modifiers() == 1 && held.secondary(cx);
        match Command::pressed(&e.keystroke, cx) {
            Some(command @ (Command::StartPage | Command::NextTab)) => {
                return Some(Self::To(command));
            }
            Some(_) => return None,
            None => {}
        }
        if key == "tab" && held.control && held.shift && held.number_of_modifiers() == 2 {
            return Some(Self::Previous);
        }
        let digit = key.parse().ok().filter(|digit| (1..=9).contains(digit));
        digit.filter(|_| one).map(Self::At)
    }
}

impl Tabs {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::serve_profile(cx);
        motion::ask(cx);
        super::view::paper::prepare();
        let tabs = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            let asked = tabs.update(cx, |tabs, cx| tabs.asked_to_quit(window, cx));
            asked.unwrap_or(true)
        });
        let mut left = projects::Bar::last();
        let mut paths = None;
        if !release::continues()
            && let Some((asked, file)) = Paths::asked_for()
        {
            let known = left.open.iter().find(|path| same_file(path, &file));
            let known = known.cloned().unwrap_or_else(|| {
                left.open.push(file.clone());
                file
            });
            left.front = Some(known);
            paths = Some(asked);
        }
        let front = match &left.front {
            Some(file) => {
                let paths = paths.unwrap_or_else(|| Paths::of(file, None));
                cx.new(|cx| Editor::at(paths, file.clone(), window, cx))
            }
            None => cx.new(|cx| Editor::home(window, cx)),
        };
        let offer = cx.new(Offer::new);
        cx.subscribe_in(&offer, window, |this, _, Restart(next), window, cx| {
            this.next = Some(next.clone());
            this.agreed = Some(HashSet::new());
            if this.may_quit(window, cx) {
                this.leave(window);
            }
        })
        .detach();
        if let Some(rung) = release::rung() {
            cx.spawn_in(window, async move |this, cx| {
                if rung.await.is_ok() {
                    let _ = this.update_in(cx, Self::quit);
                    cx.background_executor().timer(HURRY).await;
                    let _ = cx.update(|_, cx| cx.quit());
                }
            })
            .detach();
        }
        let mut tabs = Self {
            home: left.front.is_none().then(|| front.clone()),
            open: vec![],
            ghosts: vec![],
            front: front.clone(),
            last: None,
            agreed: None,
            over: None,
            pull: None,
            room: Rc::default(),
            cut: Rc::default(),
            under: None,
            pictures: Pictures::default(),
            faces: Arc::default(),
            count: 0,
            kept: None,
            offer,
            next: None,
            finger: Finger::default(),
            naming: None,
            due: None,
            waits: None,
        };
        for path in left.open {
            let shown = left.front.as_ref() == Some(&path);
            tabs.add(path, shown.then(|| front.clone()), Slide::rest(1.));
        }
        Self::hear(&front, window, cx);
        front.update(cx, |front, cx| front.come_back(cx));
        tabs.tell(cx);
        #[cfg(target_os = "linux")]
        tabs.feel(window, cx);
        tabs
    }

    fn add(&mut self, path: PathBuf, editor: Option<Entity<Editor>>, width: Slide) {
        self.count += 1;
        self.open.push(Tab {
            id: self.count,
            path,
            width,
            shift: Slide::rest(0.),
            calls: false,
            editor,
        });
    }

    pub(super) fn shows(&self, tab: &Tab) -> bool {
        tab.editor.as_ref() == Some(&self.front)
    }

    pub(super) fn at_home(&self) -> bool {
        self.home.as_ref() == Some(&self.front)
    }

    fn hear(editor: &Entity<Editor>, window: &mut Window, cx: &mut Context<Self>) {
        cx.subscribe_in(
            editor,
            window,
            |this, editor, event, window, cx| match event {
                TabEvent::Does(id, deed, at) => this.does(*id, *deed, *at, window, cx),
                TabEvent::Names => {
                    let front = this.open.iter().find(|tab| this.shows(tab));
                    if let Some(id) = front.map(|tab| tab.id) {
                        this.begin_name(id, window, cx);
                    }
                }
                TabEvent::About(at) => this.ask_about(*at, window, cx),
                TabEvent::Version => this.offer.update(cx, Offer::show_version),
                TabEvent::Asks(command) => this.obey(editor, *command, window, cx),
                TabEvent::Goes(path) => {
                    if let Some(at) = this.tab_of(path) {
                        this.show_at(at, window, cx);
                    }
                }
                TabEvent::Exports(path) => {
                    if let Some(at) = this.tab_of(path) {
                        this.show_at(at, window, cx);
                        this.front
                            .update(cx, |front, cx| front.export_soon(middle(window), cx));
                    }
                }
                TabEvent::Renames(path, name) => this.rename(path, name.clone(), window, cx),
                TabEvent::Renamed(result) => this.renamed(result.clone(), window, cx),
                TabEvent::Calls => this.show(editor, window, cx),
                TabEvent::Back => this.go_back(window, cx),
                TabEvent::Gone => {
                    if let Some(agreed) = &mut this.agreed {
                        agreed.insert(editor.entity_id());
                        if this.may_quit(window, cx) {
                            this.leave(window);
                        }
                    } else {
                        this.close(editor, window, cx);
                    }
                }
            },
        )
        .detach();
        cx.observe_in(editor, window, Self::settle).detach();
    }

    fn settle(&mut self, editor: Entity<Editor>, window: &mut Window, cx: &mut Context<Self>) {
        if self.home.as_ref() == Some(&editor)
            && let Some(path) = editor.read(cx).file().map(Path::to_owned)
        {
            self.home = None;
            let width = Slide::new(0., 1., motion::span(TRAVEL), Instant::now());
            self.add(path, Some(editor.clone()), width);
            self.show(&editor, window, cx);
        }
        self.tell(cx);
        self.pay_due(window, cx);
        if !editor.read(cx).starting()
            && let Some(trouble) = release::arrived()
        {
            self.offer.update(cx, |_, cx| {
                Offer::note(async { trouble.await.into_iter().collect() }, cx);
            });
        }
        let mut editors = self.open.iter().filter_map(|tab| tab.editor.as_ref());
        if self.home.is_none() && editors.all(|editor| !editor.read(cx).starting()) {
            let ready = async move |this: WeakEntity<Self>, cx: &mut AsyncWindowContext| {
                cx.background_executor().timer(LINGER).await;
                let _ = this.update_in(cx, |this, window, cx| this.home(window, cx));
            };
            self.waits.get_or_insert_with(|| cx.spawn_in(window, ready));
        }
    }

    fn tell(&mut self, cx: &mut Context<Self>) {
        for tab in &mut self.open {
            let editor = tab.editor.as_ref().map(|editor| editor.read(cx));
            if let Some(path) = editor.and_then(Editor::file)
                && tab.path != path
            {
                tab.path = path.to_owned();
            }
            let calls = editor.is_some_and(Editor::calls);
            if std::mem::replace(&mut tab.calls, calls) != calls {
                cx.notify();
            }
        }
        let files: Vec<_> = self.open.iter().map(|tab| tab.path.clone()).collect();
        let front = self.open.iter().find(|tab| self.shows(tab));
        let front = front.map(|tab| tab.path.clone());
        if opened(cx) != files {
            cx.set_global(Opened(files.clone()));
            cx.notify();
        }
        let bar = projects::Bar { open: files, front };
        if self.kept.as_ref() != Some(&bar) {
            self.kept = Some(bar.clone());
            bar.keep(false);
            cx.background_spawn(async { projects::Bar::settle() })
                .detach();
        }
    }

    fn home(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<Editor> {
        if !self.at_home()
            && let Some(broken) = self.home.take_if(|home| home.read(cx).stopped())
        {
            drop(broken);
        }
        self.waits = None;
        let home = self.home.get_or_insert_with(|| {
            let home = cx.new(|cx| Editor::home(window, cx));
            let known = self.front.read(cx).measured();
            home.update(cx, |home, _| home.know(known));
            Self::hear(&home, window, cx);
            home
        });
        home.clone()
    }

    pub(super) fn show(
        &mut self,
        editor: &Entity<Editor>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if *editor == self.front {
            return;
        }
        let before = std::mem::replace(&mut self.front, editor.clone());
        let naming = self.naming.as_ref().map(|naming| &naming.field);
        let named = naming.is_some_and(|field| before.read(cx).writes_in(field));
        before.update(cx, |before, cx| before.retire(cx));
        if named {
            self.give_name(window, cx);
        }
        if !before.read(cx).homeless() {
            self.last = Some(before);
        }
        self.front.update(cx, |front, cx| front.come_back(cx));
        self.tell(cx);
        window.refresh();
        cx.notify();
    }

    pub(super) fn hover(
        &mut self,
        id: usize,
        enters: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let under = enters.then_some(id);
        if enters || self.under == Some(id) {
            self.under = under;
            cx.notify();
        }
        if !enters {
            if self.over.take_if(|(over, _)| *over == id).is_some() {
                cx.notify();
            }
        } else if self.front.read(cx).carries() {
            let task = cx.spawn_in(window, async move |this, cx| {
                cx.background_executor().timer(LINGER).await;
                let _ = this.update_in(cx, |this, window, cx| {
                    this.pass_cards(id, window, cx);
                });
            });
            self.over = Some((id, task));
            cx.notify();
        }
    }

    pub(super) fn takes(&self, id: usize) -> bool {
        self.over.as_ref().is_some_and(|(over, _)| *over == id)
    }

    fn pass_cards(&mut self, id: usize, window: &mut Window, cx: &mut Context<Self>) {
        let front = self.front.clone();
        let Some(at) = self.open.iter().position(|tab| tab.id == id) else {
            return;
        };
        let to = self.open[at].editor.as_ref();
        if to.is_some_and(|to| front == *to || to.read(cx).stopped()) {
            return;
        }
        if let Some(cards) = front.update(cx, |front, cx| front.hand_over(cx)) {
            let to = self.editor(at, window, cx);
            self.show(&to, window, cx);
            let pointer = window.mouse_position();
            to.update(cx, |to, _| to.take_in_hand(cards, pointer));
        }
    }

    pub(super) fn show_home(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let home = self.home(window, cx);
        self.show(&home, window, cx);
    }

    fn go_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let last = self.last.as_ref();
        let last = last.and_then(|last| self.place(last));
        let last = last.unwrap_or(self.open.len().saturating_sub(1));
        self.show_at(last, window, cx);
    }

    fn tab_of(&self, path: &Path) -> Option<usize> {
        self.open.iter().position(|tab| same_file(&tab.path, path))
    }

    fn place(&self, editor: &Entity<Editor>) -> Option<usize> {
        self.open
            .iter()
            .position(|tab| tab.editor.as_ref() == Some(editor))
    }

    fn step(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.open.len() as isize;
        let here = self.place(&self.front).map(|at| at as isize);
        let next = here.map_or(if by > 0 { 0 } else { count - 1 }, |at| at + by);
        if count > 0 {
            self.show_at(next.rem_euclid(count) as usize, window, cx);
        }
    }

    fn editor(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) -> Entity<Editor> {
        let tab = &mut self.open[at];
        let editor = tab.editor.get_or_insert_with(|| {
            let path = tab.path.clone();
            let editor = cx.new(|cx| Editor::at(Paths::of(&path, None), path, window, cx));
            Self::hear(&editor, window, cx);
            editor
        });
        editor.clone()
    }

    fn show_at(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        if at < self.open.len() {
            let editor = self.editor(at, window, cx);
            self.show(&editor, window, cx);
        }
    }

    pub(super) fn press_tab(
        &mut self,
        id: usize,
        at: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_tab(id, window, cx);
        self.pull = Some(Pull {
            id,
            press: at,
            began: false,
            held: true,
        });
        cx.notify();
    }

    fn pull(&mut self, to: Pixels, cx: &mut Context<Self>) {
        let (room, count) = (self.room.get(), self.open.len());
        let Some(pull) = self.pull.as_mut().filter(|pull| pull.held) else {
            return;
        };
        pull.began |= (to - pull.press).abs() >= SLACK;
        let Some(here) = self.open.iter().position(|tab| tab.id == pull.id) else {
            return;
        };
        if !pull.began || room <= px(0.) {
            return;
        }
        let place = here as f32 + (to - pull.press) / room;
        let place = place.clamp(0., (count - 1) as f32);
        let there = place.round() as usize;
        pull.press += room * (there as f32 - here as f32);
        let now = Instant::now();
        let step = if there > here { 1. } else { -1. };
        let tab = self.open.remove(here);
        self.open.insert(there, tab);
        for (at, tab) in self.open.iter_mut().enumerate() {
            if at == there {
                tab.shift = Slide::rest(place - there as f32);
            } else if (here.min(there)..=here.max(there)).contains(&at) {
                let from = tab.shift.at(now) + step;
                tab.shift = Slide::new(from, 0., motion::span(TRAVEL), now);
            }
        }
        cx.notify();
    }

    fn let_go(&mut self, cx: &mut Context<Self>) {
        let Some(pull) = self.pull.as_mut().filter(|pull| pull.held) else {
            return;
        };
        pull.held = false;
        if let Some(tab) = self.open.iter_mut().find(|tab| tab.id == pull.id) {
            tab.shift.go(0., motion::span(TRAVEL), Instant::now());
        }
        self.tell(cx);
        cx.notify();
    }

    pub(super) fn lifts(&self, tab: &Tab, now: Instant) -> bool {
        let pull = self.pull.as_ref().filter(|pull| pull.id == tab.id);
        pull.is_some_and(|pull| pull.began && (pull.held || tab.shift.moving(now)))
    }

    fn pulling(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let pull = self.pull.as_ref().filter(|pull| pull.held)?;
        let layer = div()
            .absolute()
            .inset_0()
            .occlude()
            .when(!pull.began, |s| s.cursor_pointer())
            .when(pull.began, |s| s.cursor_grabbing())
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                if e.dragging() {
                    this.pull(e.position.x, cx);
                } else {
                    this.let_go(cx);
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.let_go(cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.let_go(cx)),
            );
        Some(layer)
    }

    pub(super) fn show_tab(&mut self, id: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(at) = self.open.iter().position(|tab| tab.id == id) {
            self.show_at(at, window, cx);
        }
    }

    pub(super) fn close_tab(&mut self, id: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.open.iter().position(|tab| tab.id == id) else {
            return;
        };
        if let Some(editor) = self.open[at].editor.clone() {
            return self.ask_to_close(&editor, window, cx);
        }
        self.remove(at);
        self.tell(cx);
        cx.notify();
    }

    fn remove(&mut self, at: usize) {
        self.open.remove(at);
        self.ghosts.push(Ghost {
            at,
            width: Slide::new(1., 0., motion::span(TRAVEL), Instant::now()),
        });
    }

    fn obey(
        &mut self,
        editor: &Entity<Editor>,
        command: Command,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match command {
            Command::Close => self.ask_to_close(editor, window, cx),
            Command::StartPage => self.show_home(window, cx),
            Command::NextTab => self.step(1, window, cx),
            Command::Again => self.open_again(editor, window, cx),
            Command::New | Command::Open => {
                let home = self.home(window, cx);
                if command == Command::Open {
                    self.show(&home, window, cx);
                }
                home.update(cx, |home, cx| home.command(command, window, cx));
            }
            Command::Save | Command::SaveAs | Command::Export => {}
        }
    }

    fn ask_to_close(
        &mut self,
        editor: &Entity<Editor>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.agreed = None;
        self.next = None;
        if !editor.read(cx).homeless() {
            if !self.agrees(editor, window, cx) {
                return self.show(editor, window, cx);
            }
            self.close(editor, window, cx);
        } else if self.open.is_empty() {
            self.leave(window);
        }
    }

    #[allow(clippy::disallowed_methods)]
    fn leave(&mut self, window: &mut Window) {
        if let Some(next) = self.next.take() {
            if let Some(bar) = self.kept.take() {
                bar.keep(true);
            }
            release::follow(next);
        }
        window.remove_window();
    }

    fn agrees(&self, editor: &Entity<Editor>, window: &mut Window, cx: &mut Context<Self>) -> bool {
        editor.update(cx, |editor, cx| {
            editor.asked_to_close(Exit::default(), window, cx)
        })
    }

    fn asked_to_quit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.next = None;
        self.agreed = Some(HashSet::new());
        self.may_quit(window, cx)
    }

    pub(super) fn quit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.asked_to_quit(window, cx) {
            self.leave(window);
        }
    }

    pub(super) fn has_bar(&self, cx: &App) -> bool {
        self.bar_shows(cx) > 0.
    }

    fn may_quit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let others = self.open.iter().filter_map(|tab| tab.editor.as_ref());
        let others = others.filter(|editor| **editor != self.front);
        let all = std::iter::once(&self.front).chain(others);
        let all: Vec<_> = all.cloned().collect();
        for editor in all {
            let id = editor.entity_id();
            if self.agreed.iter().any(|agreed| agreed.contains(&id)) {
                continue;
            }
            if !editor.read(cx).homeless() && !self.agrees(&editor, window, cx) {
                self.show(&editor, window, cx);
                return false;
            }
            self.agreed.get_or_insert_default().insert(id);
        }
        true
    }

    fn close(&mut self, editor: &Entity<Editor>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.place(editor) else { return };
        let home = self.home(window, cx);
        let (left, done) = editor.update(cx, |editor, cx| editor.part(true, cx));
        self.tell(cx);
        self.remove(at);
        self.last.take_if(|last| last == editor);
        if self.front == *editor {
            let next = at.min(self.open.len().saturating_sub(1));
            self.front = if self.open.is_empty() {
                home.clone()
            } else {
                self.editor(next, window, cx)
            };
            self.front.update(cx, |front, cx| front.come_back(cx));
            window.refresh();
        }
        home.update(cx, |home, cx| home.mark_left(left, done, cx));
        self.tell(cx);
        cx.notify();
    }

    pub(super) fn ask_tab(
        &mut self,
        id: usize,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let front = self.front.clone();
        if front.read(cx).shows_choices() {
            return front.update(cx, |front, cx| front.shut_choices(window, cx));
        }
        let Some(asked) = self.asked(id, cx) else {
            return;
        };
        self.end_name(window, cx);
        front.update(cx, |front, cx| front.open_tab_menu(asked, at, window, cx));
    }

    pub(super) fn ask_about(&mut self, at: Pos, window: &mut Window, cx: &mut Context<Self>) {
        let front = self.front.clone();
        if front.read(cx).shows_choices() {
            return front.update(cx, |front, cx| front.shut_choices(window, cx));
        }
        self.end_name(window, cx);
        let newer = self.offer.read(cx).newer();
        front.update(cx, |front, cx| front.open_about(newer, at, window, cx));
    }

    pub(super) fn bar_shows(&self, cx: &App) -> f32 {
        let front = self.front.read(cx);
        let alone = self.open.is_empty() && self.ghosts.is_empty();
        if alone && self.at_home() && front.gallery.read(cx).bare() {
            front.browser.read(cx).travel(Instant::now())
        } else {
            1.
        }
    }

    fn asked(&self, id: usize, cx: &App) -> Option<AskedTab> {
        let tab = self.open.iter().find(|tab| tab.id == id)?;
        let editor = tab.editor.as_ref().map(|editor| editor.read(cx));
        Some(AskedTab {
            id,
            path: tab.path.clone(),
            front: self.shows(tab),
            ships: editor.is_none_or(|editor| editor.ships(cx)),
        })
    }

    fn does(
        &mut self,
        id: usize,
        deed: Deed,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match deed {
            Deed::Rename => self.begin_name(id, window, cx),
            Deed::SaveAs => {
                self.show_tab(id, window, cx);
                self.due = Some(id);
                self.pay_due(window, cx);
            }
            Deed::Export => {
                self.show_tab(id, window, cx);
                self.front.update(cx, |front, cx| front.export_soon(at, cx));
            }
        }
    }

    fn pay_due(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let front = self.front.clone();
        let due = self.due.take_if(|_| !front.read(cx).starting());
        if due.is_some_and(|id| self.open.iter().any(|tab| tab.id == id && self.shows(tab))) {
            front.update(cx, |front, cx| front.command(Command::SaveAs, window, cx));
        }
    }

    fn begin_name(&mut self, id: usize, window: &mut Window, cx: &mut Context<Self>) {
        let mut tabs = self.open.iter();
        let tab = tabs.find(|tab| tab.id == id && may_rename(&tab.path, cx));
        let Some(name) = tab.map(|tab| projects::title(&tab.path)) else {
            return;
        };
        let field = cx.new(|cx| line_input(window, cx).default_value(name));
        field.update(cx, |field, cx| {
            field.focus(window, cx);
            field.select_all(window, cx);
        });
        cx.subscribe_in(&field, window, |this, field, event, window, cx| {
            let naming = this.naming.as_mut();
            let Some(naming) = naming.filter(|naming| naming.field == *field) else {
                return;
            };
            match event {
                InputEvent::Change => naming.trouble = None,
                InputEvent::Blur if this.front.read(cx).writes_in(field) => {}
                InputEvent::PressEnter { .. } | InputEvent::Blur => this.give_name(window, cx),
                InputEvent::Focus => {}
            }
            cx.notify();
        })
        .detach();
        self.naming = Some(Naming {
            id,
            field,
            trouble: None,
            busy: false,
        });
        cx.notify();
    }

    fn end_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(naming) = self.naming.take() {
            if naming.field.focus_handle(cx).is_focused(window) {
                self.front.update(cx, |front, cx| front.come_back(cx));
            }
            cx.notify();
        }
    }

    fn give_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(naming) = self.naming.as_mut().filter(|naming| !naming.busy) else {
            return;
        };
        let name = naming.field.read(cx).value().trim().to_owned();
        let tab = self.open.iter().find(|tab| tab.id == naming.id);
        let path = tab.map(|tab| tab.path.clone());
        let path = path.filter(|path| !name.is_empty() && name != projects::title(path));
        let stays = naming.field.focus_handle(cx).is_focused(window);
        match path {
            Some(path) if stays || naming.trouble.is_none() => {
                naming.busy = true;
                self.rename(&path, name, window, cx);
            }
            _ => self.end_name(window, cx),
        }
    }

    fn renamed(
        &mut self,
        result: Result<PathBuf, Refusal>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.naming.as_ref().is_some_and(|naming| naming.busy) {
            match &result {
                Ok(_) => self.end_name(window, cx),
                Err(refusal) => {
                    let naming = self.naming.as_mut().expect("a name");
                    naming.trouble = Some(refusal.clone().text());
                    naming.busy = false;
                    let field = naming.field.clone();
                    field.update(cx, |field, cx| field.focus(window, cx));
                }
            }
            cx.notify();
        }
        if let Some(home) = &self.home {
            home.update(cx, |home, cx| home.project_named(result, window, cx));
        }
    }

    fn rename(&mut self, path: &Path, name: String, window: &mut Window, cx: &mut Context<Self>) {
        let mut tabs = self.open.iter();
        let Some(tab) = tabs.find(|tab| same_file(&tab.path, path)) else {
            return;
        };
        let editor = tab.editor.as_ref();
        let sound = editor.filter(|editor| {
            let editor = editor.read(cx);
            !editor.stopped() || editor.unsaved()
        });
        if let Some(editor) = sound.cloned() {
            return editor.update(cx, |editor, cx| {
                editor.rename_file(name, true, cx);
                editor.answer_rename(cx);
            });
        }
        let (id, path) = (tab.id, path.to_owned());
        let named = cx.background_spawn(async move { home::rename(&path, &name) });
        cx.spawn_in(window, async move |this, cx| {
            let named = named.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let at = this.open.iter().position(|tab| tab.id == id);
                if let (Ok(path), Some(at)) = (&named, at) {
                    this.replace(at, path.clone(), window, cx);
                }
                this.renamed(named, window, cx);
            });
        })
        .detach();
    }

    fn open_again(&mut self, editor: &Entity<Editor>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.place(editor) else { return };
        let Some(path) = editor.read(cx).file().map(Path::to_owned) else {
            return;
        };
        self.replace(at, path, window, cx);
    }

    fn replace(&mut self, at: usize, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.open[at].path = path;
        if let Some(old) = self.open[at].editor.take() {
            let (_, done) = old.update(cx, |old, cx| old.part(false, cx));
            done.detach();
            self.last.take_if(|last| *last == old);
            if self.front == old {
                self.front = self.editor(at, window, cx);
                self.front.update(cx, |front, cx| front.come_back(cx));
                window.refresh();
            }
        }
        self.tell(cx);
        cx.notify();
    }

    fn key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let asks = self.front.read(cx).shows_choices();
        if e.keystroke.key == "escape" && self.naming.is_some() && !asks {
            cx.stop_propagation();
            window.prevent_default();
            return self.end_name(window, cx);
        }
        let Some(way) = Way::pressed(e, cx) else {
            return;
        };
        cx.stop_propagation();
        window.prevent_default();
        match way {
            Way::To(Command::NextTab) => self.step(1, window, cx),
            Way::Previous => self.step(-1, window, cx),
            _ if e.is_held => {}
            Way::To(_) => self.show_home(window, cx),
            Way::At(9) => self.show_at(self.open.len().saturating_sub(1), window, cx),
            Way::At(digit) => self.show_at(digit - 1, window, cx),
        }
    }
}

impl Touched for Tabs {
    fn finger(&mut self) -> &mut Finger {
        &mut self.finger
    }

    fn front(&self) -> &Entity<Editor> {
        &self.front
    }
}

impl Render for Tabs {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        headed(self.has_bar(cx), cx);
        div()
            .relative()
            .size_full()
            .capture_key_down(cx.listener(Self::key))
            .on_action(cx.listener(|this, ask: &AskWriting, window, cx| {
                let front = this.front.clone();
                front.update(cx, |front, cx| front.asked_to_write(ask, window, cx));
            }))
            .capture_any_mouse_down(cx.listener(|this, e: &MouseDownEvent, window, cx| {
                if e.button == MouseButton::Right && this.front.read(cx).shows_choices() {
                    cx.stop_propagation();
                    let front = this.front.clone();
                    front.update(cx, |front, cx| front.shut_choices(window, cx));
                }
            }))
            .child(Self::fingers(cx))
            .child(self.front.clone())
            .child(self.bar(window, cx))
            .children(self.pulling(cx))
            .children(rims(window))
    }
}
