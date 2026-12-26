use super::{
    art::Art,
    flower::TOP,
    menu::{Choice, Item, Page, Whose},
    palette::{CREAM, GREEN, ORANGE, PINK, RED, ROYAL, SKY, VIOLET, YELLOW},
    popup::Face,
    *,
};
use crate::editor::{
    buffer::{Buffer, LineEdit},
    controls::Target,
    history::Way,
};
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
    whole: bool,
    writes: bool,
    travels: [bool; 2],
}

impl Written {
    pub fn new(buffer: &Buffer, writes: bool) -> Self {
        Self {
            marked: !buffer.selection.empty(),
            whole: buffer.selection.range().len() == buffer.text.len(),
            writes,
            travels: [false, true].map(|redo| buffer.undoes(redo)),
        }
    }
}

#[derive(Clone, PartialEq, gpui::Action)]
#[action(namespace = gemma, no_json)]
pub(in crate::editor) struct AskWriting {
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

impl Editor {
    pub(in crate::editor) fn writes_in(&self, line: &Entity<InputState>) -> bool {
        let whose = self.choices().map(|choices| &choices.whose);
        matches!(whose, Some(Whose::Text(Writing::Line(at))) if at == line)
    }

    pub(in crate::editor) fn asked_to_write(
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
        if let Writing::Line(line) = &writing {
            let focus = self.focus.clone();
            line.update(cx, |line, cx| line.set_selection_focus(Some(focus), cx));
        }
    }

    fn written(&self, writing: &Writing, cx: &App) -> Option<Written> {
        match writing {
            Writing::Code => self.code_written(cx),
            Writing::Entry => {
                let entry = self.controls.entry.as_ref()?;
                Some(Written::new(&entry.buffer, true))
            }
            Writing::Line(line) => {
                let line = line.read(cx);
                let marked = line.selected_range();
                Some(Written {
                    marked: !marked.is_empty(),
                    whole: marked.len() == line.value().len(),
                    writes: true,
                    travels: [false; 2],
                })
            }
        }
    }

    pub(super) fn text_choices(
        &self,
        writing: &Writing,
        control: Option<&Target>,
        cx: &App,
    ) -> Vec<Choice> {
        let Some(written) = self.written(writing, cx) else {
            return vec![];
        };
        let Written {
            marked,
            whole,
            writes,
            travels: [undoes, redoes],
        } = written;
        let pastes = || {
            let held = cx.read_from_clipboard();
            held.is_some_and(|item| item.text().is_some())
        };
        let choice = |key, keys, text: &str, art, color, seat| {
            let choice = Choice::new(Item::Strike(writing.clone(), key), text);
            choice.placed(art, color, seat).keys(keys)
        };
        let undo = choice("z", Way::Undo.keys(), "Undo", Art::Undo, PINK, 0);
        let redo = choice("y", Way::Redo.keys(), "Redo", Art::Redo, PINK, 2);
        let copy = choice("c", "Ctrl+C", "Copy", Art::Copy, SKY, 5);
        let code = matches!(writing, Writing::Code);
        let travels = code && writes && (undoes || redoes);
        let ways = [(undo, undoes), (redo, redoes)];
        let ways = ways.map(|(way, able)| match travels {
            true => way.kept(able),
            false => way.between(writes && able),
        });
        let mut list: Vec<_> = ways.into();
        let cut = choice("x", "Ctrl+X", "Cut", Art::Cut, ORANGE, 3);
        let paste = choice("v", "Ctrl+V", "Paste", Art::Paste, GREEN, TOP);
        let rest = [
            (copy, marked),
            (cut, writes && marked),
            (paste, writes && pastes()),
        ];
        list.extend(rest.map(|(choice, able)| match writes && !code {
            true => choice.kept(able),
            false => choice.able(able),
        }));
        list.extend((!code).then(|| self.all_choice(writing, 7).kept(!whole)));
        list.extend(control.map(|control| self.mount_choice(control)));
        if code {
            list.extend([
                choice("f", "Ctrl+F", "Find", Art::Find, ROYAL, 6),
                Choice::new(Item::Turn(Page::Line), "Lines").placed(Art::Line(0), VIOLET, 8),
                Choice::new(Item::Turn(Page::Letters), "Letter size").placed(
                    Art::Letter,
                    YELLOW,
                    7,
                ),
            ]);
        }
        list
    }

    fn all_choice(&self, writing: &Writing, seat: usize) -> Choice {
        let choice = Choice::new(Item::Strike(writing.clone(), "a"), "Select all");
        choice.placed(Art::Dots, CREAM, seat).keys("Ctrl+A")
    }

    pub(super) fn line_choices(&self, cx: &App) -> Vec<Choice> {
        let written = self.code_written(cx);
        let writes = written.as_ref().is_some_and(|written| written.writes);
        let whole = written.is_some_and(|written| written.whole);
        let choice = |edit, keys, text: &str, art, color, seat| {
            let choice = Choice::new(Item::Line(edit), text);
            choice.placed(art, color, seat).keys(keys)
        };
        let comment = choice(LineEdit::Comment, "Ctrl+/", "Comment", Art::Code, ORANGE, 0);
        let edits = [
            comment.able(self.code_comments(cx)),
            choice(
                LineEdit::MoveUp,
                "Alt+Up",
                "Move up",
                Art::Line(-90),
                SKY,
                TOP,
            ),
            choice(
                LineEdit::Duplicate,
                "Ctrl+Shift+D",
                "Duplicate",
                Art::Duplicate,
                VIOLET,
                2,
            ),
            choice(
                LineEdit::Outdent,
                "Ctrl+[",
                "Outdent",
                Art::Line(180),
                PINK,
                3,
            ),
            choice(LineEdit::Indent, "Ctrl+]", "Indent", Art::Line(0), GREEN, 5),
            choice(
                LineEdit::MoveDown,
                "Alt+Down",
                "Move down",
                Art::Line(90),
                YELLOW,
                7,
            ),
            choice(LineEdit::Delete, "Ctrl+Shift+K", "Delete", Art::Bin, RED, 8),
        ];
        let edits = edits.map(|edit| Choice {
            able: edit.able && writes,
            ..edit
        });
        let all = self.all_choice(&Writing::Code, 6).able(!whole);
        edits.into_iter().chain([all]).collect()
    }

    pub(super) fn letter_choices() -> Vec<Choice> {
        vec![
            Choice::new(Item::Letters(-1), "Smaller")
                .placed(Art::Smaller, PINK, 3)
                .keys("Ctrl+-"),
            Choice::new(Item::Letters(0), "Normal")
                .placed(Art::Letter, YELLOW, TOP)
                .keys("Ctrl+0"),
            Choice::new(Item::Letters(1), "Larger")
                .placed(Art::Bigger, GREEN, 5)
                .keys("Ctrl+="),
        ]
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
