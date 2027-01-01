use super::{
    art::Art,
    flower::TOP,
    menu::{Asked, Choice, Item, Page, Whose},
    palette::{CREAM, GREEN, ORANGE, PINK, RED, ROYAL, SKY, VIOLET, YELLOW},
    popup::Face,
    *,
};
use crate::editor::{
    buffer::{Buffer, LineEdit},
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

impl Writing {
    pub fn travels(&self, window: &mut Window, cx: &mut App) -> [bool; 2] {
        let Self::Line(line) = self else {
            return [false; 2];
        };
        probe(line, cx, |cx| {
            let (text, marked) = (line.read(cx).value(), line.read(cx).selections());
            let ways = [("z", "y"), ("y", "z")].map(|(way, back)| {
                act(line, way, window, cx);
                let moved = line.read(cx).value() != text;
                if moved {
                    act(line, back, window, cx);
                }
                moved
            });
            line.update(cx, |line, cx| line.set_selections(marked, cx));
            ways
        })
    }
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
        code: None,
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
    pub(in crate::editor) fn asked_to_write(
        &mut self,
        ask: &AskWriting,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_writing(Writing::Line(ask.line.clone()), ask.at, window, cx);
        cx.stop_propagation();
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
            if let Face::Choices(choices) = &mut popup.face {
                choices.aside |= under.is_some();
            }
            popup.under = under;
        }
        if let Writing::Line(line) = &writing {
            let focus = self.focus.clone();
            line.update(cx, |line, cx| line.set_selection_focus(Some(focus), cx));
        }
    }

    fn written(&self, writing: &Writing, asked: Asked, cx: &App) -> Option<Written> {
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
                    writes: true,
                    travels: asked.travels,
                })
            }
        }
    }

    pub(super) fn text_choices(&self, writing: &Writing, asked: Asked, cx: &App) -> Vec<Choice> {
        let Some(written) = self.written(writing, asked, cx) else {
            return vec![];
        };
        let Written {
            marked,
            writes,
            travels: [undoes, redoes],
        } = written;
        let choice = |key, keys, text: &str, art, color, seat| {
            let choice = Choice::new(Item::Strike(writing.clone(), key), text);
            choice.placed(art, color, seat).keys(keys)
        };
        let (copy, cut) = match marked {
            true => (("c", "Ctrl+C", "Copy"), ("x", "Ctrl+X", "Cut")),
            false => (("ac", "", "Copy all"), ("ax", "", "Cut all")),
        };
        let copy = choice(copy.0, copy.1, copy.2, Art::Copy, SKY, 5);
        let cut = choice(cut.0, cut.1, cut.2, Art::Cut, ORANGE, 3);
        let mut list = vec![copy];
        if writes {
            let undo = choice("z", Way::Undo.keys(), "Undo", Art::Undo, PINK, 0);
            let redo = choice("y", Way::Redo.keys(), "Redo", Art::Redo, PINK, 2);
            let paste = choice("v", "Ctrl+V", "Paste", Art::Paste, GREEN, 7);
            list.extend([
                cut,
                paste.sometimes(asked.pastes),
                undo.sometimes(undoes),
                redo.sometimes(redoes),
            ]);
        }
        if matches!(writing, Writing::Code) {
            let turn = |page, text: &str| Choice::new(Item::Turn(page), text);
            list.extend([
                choice("f", "Ctrl+F", "Find", Art::Find, ROYAL, TOP),
                turn(Page::Line, "Lines").placed(Art::Line(0), VIOLET, 8),
                turn(Page::Letters, "Letter size").placed(Art::Letter, YELLOW, 6),
            ]);
        } else {
            list.push(self.all_choice(writing, TOP));
        }
        list
    }

    fn all_choice(&self, writing: &Writing, seat: usize) -> Choice {
        let choice = Choice::new(Item::Strike(writing.clone(), "a"), "Select all");
        choice.placed(Art::Dots, CREAM, seat).keys("Ctrl+A")
    }

    pub(super) fn line_choices(&self, cx: &App) -> Vec<Choice> {
        let written = self.code_written(cx);
        let writes = written.is_some_and(|written| written.writes);
        let choice = |edit, keys, text: &str, art, color, seat| {
            let choice = Choice::new(Item::Line(edit), text);
            choice.placed(art, color, seat).keys(keys)
        };
        let comment = choice(LineEdit::Comment, "Ctrl+/", "Comment", Art::Code, ORANGE, 0);
        let comment = self.code_comments(cx).then_some(comment);
        let edits = [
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
        let edits = comment.into_iter().chain(edits).filter(|_| writes);
        edits.chain([self.all_choice(&Writing::Code, 6)]).collect()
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
        let held = || cx.read_from_clipboard()?.text();
        if key == "v" && held().is_none() {
            return self.refuse("The clipboard has no text.");
        }
        for key in key.split("").filter(|key| !key.is_empty()) {
            match writing {
                Writing::Code => {
                    let press = struck(key, cx);
                    self.strike_code(&press, window, cx);
                }
                Writing::Entry => _ = self.edit_key(&struck(key, cx), window, cx),
                Writing::Line(line) => act(line, key, window, cx),
            }
        }
        if self.choices().is_some() {
            self.focus.focus(window, cx);
        }
        let writing = writing.clone();
        cx.defer_in(window, move |this, window, cx| {
            if this.choices().is_some() {
                let travels = writing.travels(window, cx);
                if let Some(choices) = this.choices_mut() {
                    choices.asked.travels = travels;
                }
                cx.notify();
            }
        });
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
