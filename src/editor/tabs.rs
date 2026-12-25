use super::{
    Editor,
    disk::same_file,
    motion::{self, Slide, TRAVEL},
    projects,
    view::{Command, Exit},
};
use gpui::{
    App, Context, Entity, EntityId, EventEmitter, Global, IntoElement, KeyDownEvent, Render,
    Window, div, prelude::*,
};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    time::Instant,
};

pub(super) enum TabEvent {
    Asks(Command),
    Goes(PathBuf),
    Calls,
    Back,
    Gone,
}

impl EventEmitter<TabEvent> for Editor {}

#[derive(Default)]
struct Opened(Vec<PathBuf>);

impl Global for Opened {}

pub(super) fn opened(cx: &App) -> &[PathBuf] {
    cx.try_global::<Opened>().map_or(&[], |opened| &opened.0)
}

pub(super) fn is_open(path: &Path, cx: &App) -> bool {
    opened(cx).iter().any(|open| same_file(open, path))
}

pub(super) struct Tab {
    pub editor: Entity<Editor>,
    pub width: Slide,
}

pub(super) struct Ghost {
    pub at: usize,
    pub name: String,
    pub width: Slide,
}

pub struct Tabs {
    home: Option<Entity<Editor>>,
    pub(super) open: Vec<Tab>,
    pub(super) ghosts: Vec<Ghost>,
    front: Entity<Editor>,
    last: Option<Entity<Editor>>,
    agreed: Option<HashSet<EntityId>>,
}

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
            let asked = tabs.update(cx, |tabs, cx| {
                tabs.agreed = Some(HashSet::new());
                tabs.may_quit(window, cx)
            });
            asked.unwrap_or(true)
        });
        let front = cx.new(|cx| Editor::new(window, cx));
        let homeless = front.read(cx).homeless();
        let mut tabs = Self {
            home: homeless.then(|| front.clone()),
            open: vec![],
            ghosts: vec![],
            front: front.clone(),
            last: None,
            agreed: None,
        };
        if !homeless {
            tabs.open.push(Tab {
                editor: front.clone(),
                width: Slide::rest(1.),
            });
        }
        Self::hear(&front, window, cx);
        front.update(cx, |front, cx| front.come_back(cx));
        tabs.tell(cx);
        tabs
    }

    pub(super) fn front(&self) -> &Entity<Editor> {
        &self.front
    }

    pub(super) fn at_home(&self) -> bool {
        self.home.as_ref() == Some(&self.front)
    }

    fn hear(editor: &Entity<Editor>, window: &mut Window, cx: &mut Context<Self>) {
        cx.subscribe_in(
            editor,
            window,
            |this, editor, event, window, cx| match event {
                TabEvent::Asks(command) => this.obey(editor, *command, window, cx),
                TabEvent::Goes(path) => {
                    let mut tabs = this.open.iter();
                    let shows = |tab: &&Tab| {
                        let file = tab.editor.read(cx).file();
                        file.is_some_and(|file| same_file(file, path))
                    };
                    if let Some(tab) = tabs.find(shows) {
                        let editor = tab.editor.clone();
                        this.show(&editor, window, cx);
                    }
                }
                TabEvent::Calls => this.show(editor, window, cx),
                TabEvent::Back => this.go_back(window, cx),
                TabEvent::Gone => {
                    if let Some(agreed) = &mut this.agreed {
                        agreed.insert(editor.entity_id());
                        if this.may_quit(window, cx) {
                            leave(window);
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
        if self.home.as_ref() == Some(&editor) && !editor.read(cx).homeless() {
            self.home = None;
            self.open.push(Tab {
                editor: editor.clone(),
                width: Slide::new(0., 1., motion::span(TRAVEL), Instant::now()),
            });
            self.show(&editor, window, cx);
        }
        self.tell(cx);
        let ready = |tab: &Tab| !tab.editor.read(cx).starting();
        if self.home.is_none() && self.open.iter().all(ready) {
            self.home(window, cx);
        }
    }

    fn tell(&self, cx: &mut Context<Self>) {
        let files = self
            .open
            .iter()
            .filter_map(|tab| tab.editor.read(cx).file());
        let files: Vec<_> = files.map(Path::to_owned).collect();
        if opened(cx) != files {
            cx.set_global(Opened(files));
            cx.notify();
        }
    }

    fn home(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<Editor> {
        if !self.at_home()
            && let Some(broken) = self.home.take_if(|home| home.read(cx).stopped())
        {
            drop(broken);
        }
        let home = self.home.get_or_insert_with(|| {
            let home = cx.new(|cx| Editor::home(window, cx));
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
        before.update(cx, |before, cx| before.retire(cx));
        if !before.read(cx).homeless() {
            self.last = Some(before);
        }
        self.front.update(cx, |front, cx| front.come_back(cx));
        window.refresh();
        cx.notify();
    }

    pub(super) fn show_home(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let home = self.home(window, cx);
        self.show(&home, window, cx);
    }

    fn go_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let last = self.last.as_ref();
        let last = last.filter(|last| self.place(last).is_some()).cloned();
        let last = last.or_else(|| self.open.last().map(|tab| tab.editor.clone()));
        if let Some(last) = last {
            self.show(&last, window, cx);
        }
    }

    fn place(&self, editor: &Entity<Editor>) -> Option<usize> {
        self.open.iter().position(|tab| tab.editor == *editor)
    }

    fn step(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.open.len() as isize;
        let here = self.place(&self.front).map(|at| at as isize);
        let next = here.map_or(if by > 0 { 0 } else { count - 1 }, |at| at + by);
        if count > 0 {
            self.show_at(next.rem_euclid(count) as usize, window, cx);
        }
    }

    fn show_at(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.open.get(at) {
            let editor = tab.editor.clone();
            self.show(&editor, window, cx);
        }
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
            Command::Save | Command::SaveAs => {}
        }
    }

    pub(super) fn ask_to_close(
        &mut self,
        editor: &Entity<Editor>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.agreed = None;
        if !editor.read(cx).homeless() {
            if !self.agrees(editor, window, cx) {
                return self.show(editor, window, cx);
            }
            self.close(editor, window, cx);
        } else if self.open.is_empty() {
            leave(window);
        }
    }

    fn agrees(&self, editor: &Entity<Editor>, window: &mut Window, cx: &mut Context<Self>) -> bool {
        editor.update(cx, |editor, cx| {
            editor.asked_to_close(Exit::default(), window, cx)
        })
    }

    fn may_quit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let others = self.open.iter().map(|tab| &tab.editor);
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
        self.open.remove(at);
        let (left, done) = editor.update(cx, |editor, cx| editor.part(true, cx));
        self.ghosts.push(Ghost {
            at,
            name: projects::title(&left),
            width: Slide::new(1., 0., motion::span(TRAVEL), Instant::now()),
        });
        self.last.take_if(|last| last == editor);
        if self.front == *editor {
            let next = self.open.get(at).or(self.open.last());
            self.front = next.map_or_else(|| home.clone(), |tab| tab.editor.clone());
            self.front.update(cx, |front, cx| front.come_back(cx));
            window.refresh();
        }
        home.update(cx, |home, cx| home.mark_left(left, done, cx));
        self.tell(cx);
        cx.notify();
    }

    fn open_again(&mut self, editor: &Entity<Editor>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.place(editor) else { return };
        let Some(path) = editor.read(cx).file().map(Path::to_owned) else {
            return;
        };
        let (_, done) = editor.update(cx, |editor, cx| editor.part(false, cx));
        done.detach();
        let fresh = cx.new(|cx| Editor::at(path, window, cx));
        Self::hear(&fresh, window, cx);
        self.open[at].editor = fresh.clone();
        if self.front == *editor {
            fresh.update(cx, |fresh, cx| fresh.come_back(cx));
            self.front = fresh;
            window.refresh();
        }
        cx.notify();
    }

    fn key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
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

impl Render for Tabs {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .capture_key_down(cx.listener(Self::key))
            .child(self.front.clone())
            .children(self.bar(window, cx))
    }
}

#[allow(clippy::disallowed_methods)]
fn leave(window: &mut Window) {
    window.remove_window();
}
