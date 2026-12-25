use super::{
    art::Art,
    menu::{Choice, Item, Whose},
    palette::{CREAM, GREEN, ORANGE, PINK, ROYAL, SKY, VIOLET, YELLOW},
    popup::Face,
    *,
};
use crate::editor::{buffer::Buffer, controls::Target};
use gpui::{App, Entity, Focusable, Keystroke};
use gpui_component::input::{self, InputHitArea, InputState};

#[derive(Clone)]
pub(super) enum Writing {
    Code,
    Entry,
    Line(Entity<InputState>),
}

pub(super) struct Written {
    marked: bool,
    writes: bool,
    travels: [bool; 2],
}

impl Written {
    pub fn new(buffer: &Buffer, writes: bool) -> Self {
        Self {
            marked: !buffer.selection.empty(),
            writes,
            travels: [false, true].map(|redo| buffer.undoes(redo)),
        }
    }
}

#[derive(Clone, PartialEq, gpui::Action)]
#[action(namespace = gemma, no_json)]
pub(super) struct AskWriting {
    line: Entity<InputState>,
    at: Pos,
}

impl AskWriting {
    pub fn new(line: Entity<InputState>, at: Pos, cx: &mut App) -> Self {
        line.update(cx, |line, cx| {
            let marked = line.selected_range();
            if let Some(hit) = line.hit_test(at)
                && let InputHitArea::Text { offset, .. } = hit.area
                && (offset < marked.start || offset > marked.end)
            {
                line.set_selected_range(offset..offset, cx);
            }
        });
        Self { line, at }
    }
}

fn struck(key: &'static str, cx: &App) -> KeyDownEvent {
    KeyDownEvent {
        keystroke: Keystroke {
            modifiers: gpui::Modifiers::secondary_key(cx),
            key: key.to_owned(),
            ..Default::default()
        },
        is_held: false,
        prefer_character_input: false,
    }
}

fn act(line: &Entity<InputState>, key: &str, window: &mut Window, cx: &mut App) {
    let action: &dyn gpui::Action = match key {
        "z" => &input::Undo,
        "y" => &input::Redo,
        "x" => &input::Cut,
        "c" => &input::Copy,
        "v" => &input::Paste,
        "a" => &input::SelectAll,
        _ => return,
    };
    line.focus_handle(cx).dispatch_action(action, window, cx);
}

fn travels(line: &Entity<InputState>, window: &mut Window, cx: &mut App) -> [bool; 2] {
    let marked = line.read(cx).selected_range();
    let able = [("z", "y"), ("y", "z")].map(|(way, back)| {
        let text = line.read(cx).value();
        act(line, way, window, cx);
        let able = line.read(cx).value() != text;
        if able {
            act(line, back, window, cx);
        }
        able
    });
    line.update(cx, |line, cx| line.set_selected_range(marked, cx));
    able
}

impl Editor {
    pub(super) fn asked_to_write(
        &mut self,
        ask: &AskWriting,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_writing(Writing::Line(ask.line.clone()), ask.at, window, cx);
    }

    pub(super) fn open_writing(
        &mut self,
        writing: Writing,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let under = self.popup.take().map(Box::new);
        self.raise_choices(Whose::Text(writing.clone()), at, window, cx);
        if let Some(popup) = &mut self.popup {
            if let Face::Choices(choices) = &mut popup.face
                && under.is_some()
            {
                choices.control = None;
            }
            popup.under = under;
        }
        self.see_travels(&writing, window, cx);
        if let Writing::Line(line) = &writing {
            let focus = self.focus.clone();
            line.update(cx, |line, cx| line.set_selection_focus(Some(focus), cx));
        }
    }

    fn see_travels(&mut self, writing: &Writing, window: &mut Window, cx: &mut Context<Self>) {
        if let Writing::Line(line) = writing {
            let able = travels(line, window, cx);
            if let Some(choices) = self.choices_mut() {
                choices.travels = able;
            }
        }
    }

    fn written(&self, writing: &Writing, travels: [bool; 2], cx: &App) -> Option<Written> {
        match writing {
            Writing::Code => self.code_written(cx),
            Writing::Entry => {
                let entry = self.controls.entry.as_ref()?;
                Some(Written::new(&entry.buffer, true))
            }
            Writing::Line(line) => Some(Written {
                marked: !line.read(cx).selected_range().is_empty(),
                writes: true,
                travels,
            }),
        }
    }

    pub(super) fn text_choices(
        &self,
        writing: &Writing,
        travels: [bool; 2],
        control: Option<&Target>,
        cx: &App,
    ) -> Vec<Choice> {
        let Some(written) = self.written(writing, travels, cx) else {
            return vec![];
        };
        let Written {
            marked,
            writes,
            travels: [undoes, redoes],
        } = written;
        let pastes = || {
            let held = cx.read_from_clipboard();
            writes && held.is_some_and(|item| item.text().is_some())
        };
        let choice = |key, keys, text: &str, art, color, seat, able| {
            let choice = Choice::new(Item::Strike(writing.clone(), key), text);
            choice.placed(art, color, seat).keys(keys).able(able)
        };
        let mut list = vec![
            choice("z", "Ctrl+Z", "Undo", Art::Undo, PINK, 0, writes && undoes),
            choice("c", "Ctrl+C", "Copy", Art::Copy, SKY, 1, marked),
            choice("y", "Ctrl+Y", "Redo", Art::Redo, PINK, 2, writes && redoes),
            choice("x", "Ctrl+X", "Cut", Art::Cut, ORANGE, 3, writes && marked),
            choice("v", "Ctrl+V", "Paste", Art::Paste, GREEN, 5, pastes()),
            choice("a", "Ctrl+A", "Select all", Art::Dots, CREAM, 8, true),
        ];
        list.extend(control.map(|control| {
            let choice = self.mount_choice(control);
            let art = choice.art;
            choice.placed(art, VIOLET, 7)
        }));
        if matches!(writing, Writing::Code) {
            let comments = writes && self.code_comments(cx);
            list.extend([
                choice("f", "Ctrl+F", "Find", Art::Find, YELLOW, 6, true),
                choice("/", "Ctrl+/", "Comment", Art::Code, ROYAL, 7, comments),
            ]);
        }
        list
    }

    pub(super) fn strike(
        &mut self,
        writing: &Writing,
        key: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.return_to(writing, window, cx);
        match writing {
            Writing::Code => {
                let press = struck(key, cx);
                self.strike_code(&press, window, cx);
            }
            Writing::Entry => _ = self.edit_key(&struck(key, cx), cx),
            Writing::Line(line) => act(line, key, window, cx),
        }
        if self.shows_choices() {
            self.see_travels(writing, window, cx);
            self.focus.focus(window, cx);
        }
    }

    pub(super) fn return_to(
        &mut self,
        writing: &Writing,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match writing {
            Writing::Code => self.focus_draft(window, cx),
            Writing::Entry => self.focus.focus(window, cx),
            Writing::Line(line) => line.focus_handle(cx).focus(window, cx),
        }
        cx.notify();
    }
}
