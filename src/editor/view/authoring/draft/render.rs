use super::{
    super::super::one_line,
    super::super::palette::{
        self, CREAM, CREASE, FIELD, GREEN, HEADING, INK, ORANGE, SAYING, TOP, WORD, YELLOW,
    },
    *,
};
use crate::{
    editor::{
        stash::nodes::SHELF,
        typing::{Typing, Typist},
    },
    settings::keys::Command as _,
};

const HEAD: f32 = BAR + TOP;
pub(super) const MORE: f32 = 44.;
pub(super) const START: f32 = 50.;
const TEXT_WIDTH: f32 = 900.;
const HELP: f32 = 280.;

impl Typist for Draft {
    fn page(&mut self) -> Option<&mut Buffer> {
        Some(&mut self.buffer)
    }

    fn enter(&mut self, text: &str, put: impl FnOnce(&mut Buffer, &str), cx: &mut Context<Self>) {
        if self.can_edit() && self.writable() {
            put(&mut self.buffer, text);
            self.changed(cx);
        }
    }

    fn caret(&mut self, range: Range<usize>) -> Option<Bounds<Pixels>> {
        self.surface.caret_bounds(&self.buffer, range)
    }

    fn index(&mut self, at: Pos) -> Option<usize> {
        let inside = self.surface.bounds.contains(&at);
        inside.then(|| self.surface.hit(&self.buffer, at, false))
    }
}

impl Draft {
    fn editor(&self, cx: &mut Context<Self>) -> Div {
        let input = cx.entity();
        let paint = input.clone();
        let canvas = canvas(
            move |bounds, window, cx| {
                input.update(cx, |this, _| {
                    this.surface.layout(bounds, &this.buffer, window)
                })
            },
            move |_, (), window, cx| {
                paint.update(cx, |draft, cx| {
                    if draft.can_edit() {
                        window.handle_input(&draft.focus, Typing(paint.clone()), cx);
                    }
                    let shown = Shown {
                        buffer: &draft.buffer,
                        matches: &draft.matches,
                        fault: draft.error.as_ref().and_then(|error| error.offset),
                        caret: draft.focus.is_focused(window)
                            && draft.can_edit()
                            && draft.cursor_visible,
                    };
                    draft.surface.paint(&shown, window, cx);
                    if draft.drag.is_some() {
                        let target = paint.downgrade();
                        window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                            if phase.capture() && e.dragging() {
                                let _ = target.update(cx, |this, cx| this.drag_to(e.position, cx));
                            }
                        });
                    }
                });
            },
        );
        let scroll = Scrollbar::new(&self.surface.scroll)
            .mode(ScrollbarMode::Always)
            .viewport_from_layout();
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .key_context("Input")
            .track_focus(&self.focus)
            .cursor(CursorStyle::IBeam)
            .child(canvas.size_full())
            .child(div().absolute().inset_0().child(scroll))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::press))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::point))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.drag = None),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.drag = None),
            )
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _, cx| {
                this.surface.wheel(event);
                this.drag_to(event.position, cx);
                cx.stop_propagation();
                cx.notify();
            }))
    }

    fn helper(&self) -> Option<impl IntoElement + use<>> {
        let lines = self.help.iter().map(|(code, words)| {
            let code = div().font_family(fonts::CODE).child(code.clone());
            column()
                .flex_none()
                .gap(px(2.))
                .text_size(px(WORD))
                .child(code)
                .child(said(words.clone()).text_size(px(WORD)))
        });
        self.helping.then(|| {
            column()
                .flex_none()
                .w(px(HELP))
                .p(px(16.))
                .gap(px(12.))
                .bg(rgb(CREAM))
                .text_color(rgb(INK))
                .children(lines)
                .id("draft-help")
                .overflow_y_scroll()
        })
    }

    fn foreign(&self) -> Option<&str> {
        let owner = &*self.origin.as_ref()?.owner;
        (!self.writable() && !["", SHELF].contains(&owner)).then_some(owner)
    }

    fn title(&self) -> Div {
        let owner = self.origin.as_ref().map_or("", |origin| &origin.owner);
        let place = match &self.destination {
            Destination::New | Destination::NewIn(_) => String::new(),
            Destination::File { .. } if owner == SHELF => "In the library".into(),
            Destination::File { .. } if owner.is_empty() => "In this project".into(),
            Destination::File { .. } => format!("In {owner}"),
            Destination::Text(_) => self.title.field.clone().unwrap_or_default(),
        };
        let (side, asks) = match &self.disk {
            _ if self.foreign().is_some() => (place, false),
            _ if !self.writable() => ("Read only".into(), false),
            Disk::Same => (place, false),
            Disk::Changed(_) => ("Changed on disk".into(), true),
            Disk::Gone => ("Removed from disk".into(), true),
        };
        let icon = match &self.title.icon {
            Some(icon) => gpui::img(icon.clone()).size(px(17.)).into_any_element(),
            None => symbol("code.svg", px(16.), CREAM).into_any_element(),
        };
        let icon = row()
            .flex_none()
            .justify_center()
            .size(px(26.))
            .rounded(px(6.))
            .bg(rgb(INK))
            .child(icon);
        let name = one_line(bold(self.title.name.clone(), HEADING));
        row()
            .flex_initial()
            .min_w(px(26.))
            .overflow_hidden()
            .gap(px(8.))
            .child(icon)
            .child(name.flex_shrink(0.5))
            .children(self.buffer.dirty().then(|| dot(INK).size(px(6.))))
            .children(asks.then(|| dot(ORANGE).ml(px(4.))))
            .when(!side.is_empty(), |s| s.child(one_line(said(side))))
    }

    fn starters(&self, cx: &Context<Self>) -> Option<Div> {
        let starters = STARTERS.map(|(name, text)| {
            let chosen = self.buffer.text == text;
            switch(name, chosen, cx, move |this: &mut Self, window, cx| {
                if !this.can_switch_starter() {
                    return;
                }
                let mut buffer = Self::starter(text);
                buffer.revision = this.buffer.revision + 1;
                this.buffer = buffer;
                this.focus.focus(window, cx);
                this.changed(cx);
            })
        });
        let shown = self.can_switch_starter();
        shown.then(|| row().flex_none().gap(px(2.)).children(starters))
    }

    fn ways(&self, cx: &Context<Self>) -> Div {
        let ways = row().flex_none().gap(px(4.));
        if self.checking() {
            let stops = matches!(self.mode, Mode::Reading | Mode::Checking);
            let stop = stops.then(|| button("Stop", CREASE, cx, Self::cancel));
            let says = if stops { "Checking…" } else { "Stopping…" };
            return ways.gap(px(12.)).child(said(says)).children(stop);
        }
        let action = match &self.destination {
            Destination::New | Destination::NewIn(_) => "Create node",
            Destination::File { .. } => "Save",
            Destination::Text(_) => "Apply",
        };
        let state = match &self.preview {
            Some(_) if self.running.is_some() => Some(said("Checking…")),
            Some(_) if self.error.is_none() => {
                Some(row().gap(px(6.)).child(dot(GREEN)).child(said("Valid")))
            }
            _ => None,
        };
        let finds = self.tool.is_some();
        let code = self.buffer.language.code();
        let help = (!self.help.is_empty()).then(|| {
            switch("Help", self.helping, cx, |this: &mut Self, window, cx| {
                this.focus.focus(window, cx);
                this.helping = !this.helping;
            })
        });
        let wrap = code.then(|| {
            let press = |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                this.focus.focus(window, cx);
                settings::set("wrap_lines", !settings::wrap_lines(), cx);
            };
            switch("Wrap lines", self.surface.wrap, cx, press)
        });
        let imports = self.origin.is_some().then(|| {
            let shown = self.imports.is_some();
            switch("Imports", shown, cx, |this: &mut Self, _, cx| {
                this.toggle_imports(cx)
            })
        });
        let find = switch("Find", finds, cx, |this: &mut Self, window, cx| {
            if this.tool.is_some() {
                this.close_tool(window, cx);
            } else {
                this.open_tool(Tool::Find, window, cx);
            }
        });
        let done = self.writable().then(|| {
            let done = button(action, YELLOW, cx, Self::submit);
            let done = done.h(px(FIELD)).px(px(20.)).ml(px(8.));
            let save = keys::shown(keys::Tabs::Save.key()).unwrap_or_else(|| action.into());
            tipped(done, "apply-draft".into(), &save)
        });
        let owner = self.foreign().filter(|_| !self.nested).map(str::to_owned);
        let copy = owner.map(|owner| {
            let press = move |_: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                cx.emit(DraftEvent::Copy(owner.clone(), window.mouse_position()));
            };
            let copy = button("Make a copy", YELLOW, cx, press);
            copy.h(px(FIELD))
                .px(px(20.))
                .ml(px(8.))
                .relative()
                .child(bar::measured(self.copy.clone()))
        });
        ways.children(state.map(|state| state.flex_none().mr(px(8.))))
            .children(help)
            .children(wrap)
            .children(imports)
            .child(find)
            .children(done)
            .children(copy)
    }

    fn head(&self, lines: Vec<Div>, cx: &Context<Self>) -> Div {
        let leave = if self.nested {
            icon_button("back.svg", 13., INK, cx, Self::cancel)
        } else {
            cross(INK, cx, Self::cancel)
        };
        let first = row()
            .flex_none()
            .h(px(TOP))
            .pl(px(START - 34.))
            .pr(px(ADD_INSET))
            .gap(px(8.))
            .child(
                leave
                    .size(px(26.))
                    .relative()
                    .child(bar::measured(self.close.clone())),
            )
            .child(self.title())
            .children(self.starters(cx))
            .child(self.ways(cx).ml_auto());
        top_row(cx)
            .flex_col()
            .items_stretch()
            .gap(px(0.))
            .h(px(HEAD + MORE * lines.len() as f32))
            .child(first)
            .children(lines)
    }

    fn asking(&self, cx: &Context<Self>) -> Option<Div> {
        let (title, note) = match self.mode {
            Mode::Changed => (
                "Something else has changed this file.",
                Some("After loading it, Undo brings your text back.".into()),
            ),
            Mode::Discard { close_window: true } => ("Discard changes and close?", None),
            Mode::Discard { .. } => ("Discard changes?", None),
            _ => return None,
        };
        let texts = self.mode.answers();
        let answers = texts.iter().enumerate().map(|(at, &text)| {
            let press = move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                this.accept(at, window, cx);
            };
            let loses = at + 1 == texts.len();
            let face = if loses { palette::RED } else { CREASE };
            let button = answer(button(text, face, cx, press), at == self.answer);
            button.when(loses, |s| s.ml_auto())
        });
        let cover = row().absolute().inset_0().occlude().justify_center();
        Some(cover.child(question(title, note, answers)))
    }

    fn diagnostic(&self, error: &Diagnostic, cx: &Context<Self>) -> Div {
        let place = error.offset.map(|offset| {
            let (line, _) = self.buffer.position(offset);
            let go = move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                this.focus.focus(window, cx);
                this.buffer.move_to(offset, false);
                this.interact(false, cx);
            };
            button(format!("Line {line}"), CREASE, cx, go)
        });
        let copy = quiet_button("Copy", cx, |this: &mut Self, _, cx| {
            if let Some(error) = &this.error {
                cx.write_to_clipboard(ClipboardItem::new_string(error.full.clone()));
            }
        });
        let summary = div()
            .flex_1()
            .min_w_0()
            .id("draft-diagnostic")
            .max_h(px(78.))
            .overflow_y_scroll()
            .child(error.summary.clone());
        row()
            .flex_none()
            .px(px(ADD_INSET))
            .py(px(8.))
            .gap(px(12.))
            .bg(rgb(CREAM))
            .text_color(rgb(INK))
            .text_size(px(SAYING))
            .child(dot(palette::RED))
            .children(place)
            .child(summary)
            .child(copy)
    }
}

impl Render for Draft {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let lines = self.tool_lines(cx);
        let below = HEAD + MORE * lines.len() as f32;
        let page = div().flex().flex_1().min_h_0();
        let page = if self.buffer.language.code() {
            page.child(self.editor(cx).min_w_0())
        } else {
            let text = self.editor(cx).min_w_0().max_w(px(TEXT_WIDTH));
            page.justify_center().child(text)
        };
        let imports = self.imports.as_ref().map(|imports| {
            let imports = self.import_slip(imports, cx);
            let place = div().absolute().right(px(ADD_INSET));
            place.top(px(below + 12.)).child(imports)
        });
        let body = column()
            .size_full()
            .pt(px(below))
            .child(page.children(self.helper()))
            .children(self.error.as_ref().map(|error| self.diagnostic(error, cx)));
        div()
            .absolute()
            .inset_0()
            .occlude()
            .bg(rgb(INK))
            .capture_key_down(cx.listener(Self::key))
            .capture_action::<input::IndentInline>(cx.listener(|this, _, window, cx| {
                cx.stop_propagation();
                this.tab(false, window, cx);
            }))
            .capture_action::<input::OutdentInline>(cx.listener(|this, _, window, cx| {
                cx.stop_propagation();
                this.tab(true, window, cx);
            }))
            .capture_action::<input::Search>(cx.listener(|this, _, window, cx| {
                cx.stop_propagation();
                this.open_tool(Tool::Find, window, cx);
            }))
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(body)
            .child(self.head(lines, cx))
            .children(imports)
            .children(self.asking(cx))
    }
}
