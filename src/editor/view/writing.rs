use super::{
    art::Art,
    flower::TOP,
    menu::{Asked, Choice, Item, Page, Whose},
    palette::{CREAM, GREEN, ORANGE, PINK, RED, ROYAL, SKY, VIOLET, YELLOW},
    popup::Face,
    *,
};
use crate::{
    editor::buffer::{Buffer, LineEdit},
    settings::keys::{self, Code, Edit},
};
use gpui::{Action, App, Entity, Focusable, KeyBinding, KeyContext};
use gpui_component::input::{self, InputHitArea, InputState};

use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

static LISTENING: AtomicUsize = AtomicUsize::new(0);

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
            let ways = [(Edit::Undo, Edit::Redo), (Edit::Redo, Edit::Undo)].map(|(way, back)| {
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

fn action(edit: Edit) -> &'static dyn Action {
    match edit {
        Edit::Undo => &input::Undo,
        Edit::Redo => &input::Redo,
        Edit::Cut => &input::Cut,
        Edit::Copy => &input::Copy,
        Edit::Paste => &input::Paste,
        Edit::SelectAll => &input::SelectAll,
        Edit::Find => &input::Search,
    }
}

fn act(line: &Entity<InputState>, edit: Edit, window: &mut Window, cx: &mut App) {
    line.focus_handle(cx)
        .dispatch_action(action(edit), window, cx);
}

pub(super) struct Listening(());

impl Listening {
    pub fn begin() -> Self {
        LISTENING.fetch_add(1, Relaxed);
        Self(())
    }
}

impl Drop for Listening {
    fn drop(&mut self) {
        LISTENING.fetch_sub(1, Relaxed);
    }
}

pub(super) fn bind_edits(cx: &mut App) {
    let keys = cx.key_bindings();
    let edits = |key: &KeyBinding| {
        let mut edits = Edit::ALL.iter().map(|edit| action(*edit));
        edits.any(|edit| edit.partial_eq(key.action()))
    };
    let kept: Vec<_> = keys.borrow().bindings().cloned().collect();
    let kept: Vec<_> = kept.into_iter().filter(|key| !edits(key)).collect();
    cx.clear_key_bindings();
    cx.bind_keys(kept);
    cx.intercept_keystrokes(|e, window, cx| {
        let types = |stack: &[KeyContext]| stack.last().is_some_and(|it| it.contains("Input"));
        if LISTENING.load(Relaxed) > 0
            || !types(&e.context_stack)
            || !window.is_action_available(&input::SelectAll, cx)
        {
            return;
        }
        let edit = keys::edit(&e.keystroke).map(action);
        if let Some(edit) = edit.filter(|edit| window.is_action_available(*edit, cx)) {
            cx.stop_propagation();
            window.dispatch_action(edit.boxed_clone(), cx);
        }
    })
    .detach();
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
        let choice = |edits: &'static [Edit], text: &str, art, color, seat| {
            let choice = Choice::new(Item::Strike(writing.clone(), edits), text);
            let choice = choice.placed(art, color, seat);
            match edits {
                [edit] => choice.keys(*edit),
                _ => choice,
            }
        };
        let (copy, cut): ((&[_], _), (&[_], _)) = match marked {
            true => ((&[Edit::Copy], "Copy"), (&[Edit::Cut], "Cut")),
            false => (
                (&[Edit::SelectAll, Edit::Copy], "Copy all"),
                (&[Edit::SelectAll, Edit::Cut], "Cut all"),
            ),
        };
        let copy = choice(copy.0, copy.1, Art::Copy, SKY, 5);
        let cut = choice(cut.0, cut.1, Art::Cut, ORANGE, 3);
        let mut list = vec![copy];
        if writes {
            let undo = choice(&[Edit::Undo], "Undo", Art::Undo, PINK, 0);
            let redo = choice(&[Edit::Redo], "Redo", Art::Redo, PINK, 2);
            let paste = choice(&[Edit::Paste], "Paste", Art::Paste, GREEN, 7);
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
                choice(&[Edit::Find], "Find", Art::Find, ROYAL, TOP),
                turn(Page::Line, "Lines").placed(Art::Line(0), VIOLET, 8),
                turn(Page::Letters, "Font size").placed(Art::Letter, YELLOW, 6),
            ]);
        } else {
            list.push(self.all_choice(writing, TOP));
        }
        list
    }

    fn all_choice(&self, writing: &Writing, seat: usize) -> Choice {
        let choice = Choice::new(
            Item::Strike(writing.clone(), &[Edit::SelectAll]),
            "Select all",
        );
        choice.placed(Art::Dots, CREAM, seat).keys(Edit::SelectAll)
    }

    pub(super) fn line_choices(&self, cx: &App) -> Vec<Choice> {
        let written = self.code_written(cx);
        let writes = written.is_some_and(|written| written.writes);
        let choice = |edit, keys: Code, text: &str, art, color, seat| {
            let choice = Choice::new(Item::Line(edit), text);
            choice.placed(art, color, seat).keys(keys)
        };
        let comment = choice(
            LineEdit::Comment,
            Code::Comment,
            "Comment",
            Art::Code,
            ORANGE,
            0,
        );
        let comment = self.code_comments(cx).then_some(comment);
        let edits = [
            choice(
                LineEdit::MoveUp,
                Code::Rise,
                "Move up",
                Art::Line(-90),
                SKY,
                TOP,
            ),
            choice(
                LineEdit::Duplicate,
                Code::Double,
                "Duplicate",
                Art::Duplicate,
                VIOLET,
                2,
            ),
            choice(
                LineEdit::Outdent,
                Code::Outdent,
                "Outdent",
                Art::Line(180),
                PINK,
                3,
            ),
            choice(
                LineEdit::Indent,
                Code::Indent,
                "Indent",
                Art::Line(0),
                GREEN,
                5,
            ),
            choice(
                LineEdit::MoveDown,
                Code::Sink,
                "Move down",
                Art::Line(90),
                YELLOW,
                7,
            ),
            choice(LineEdit::Delete, Code::Remove, "Delete", Art::Bin, RED, 8),
        ];
        let edits = comment.into_iter().chain(edits).filter(|_| writes);
        edits.chain([self.all_choice(&Writing::Code, 6)]).collect()
    }

    pub(super) fn letter_choices() -> Vec<Choice> {
        vec![
            Choice::new(Item::Letters(-1), "Smaller")
                .placed(Art::Smaller, PINK, 3)
                .keys(Code::Decrease),
            Choice::new(Item::Letters(0), "Normal")
                .placed(Art::Letter, YELLOW, TOP)
                .keys(Code::Reset),
            Choice::new(Item::Letters(1), "Larger")
                .placed(Art::Bigger, GREEN, 5)
                .keys(Code::Increase),
        ]
    }

    pub(super) fn strike(
        &mut self,
        writing: &Writing,
        edits: &[Edit],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.return_to(writing, window, cx);
        let held = || cx.read_from_clipboard()?.text();
        if edits == [Edit::Paste] && held().is_none() {
            return self.refuse("The clipboard has no text.");
        }
        for &edit in edits {
            match writing {
                Writing::Code => self.strike_code(edit, window, cx),
                Writing::Entry => _ = self.edit_entry(edit, window, cx),
                Writing::Line(line) => act(line, edit, window, cx),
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
