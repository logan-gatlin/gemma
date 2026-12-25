use super::{
    super::super::palette::{self, CREAM, CREASE, YELLOW},
    *,
};
use crate::editor::{
    stash::nodes::SHELF,
    typing::{Typing, Typist},
};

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
                    draft.surface.paint(draft, window, cx);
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
            .bg(rgb(BG))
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
            column()
                .flex_none()
                .gap(px(2.))
                .child(div().font_family(fonts::CODE).child(code.clone()))
                .child(muted(words.clone()))
        });
        self.helping.then(|| {
            column()
                .flex_none()
                .w(px(280.))
                .p(px(16.))
                .gap(px(12.))
                .border_l_1()
                .border_color(rgb(EDGE))
                .text_size(px(12.5))
                .children(lines)
                .id("draft-help")
                .overflow_y_scroll()
        })
    }

    fn toolbar(&self, cx: &Context<Self>) -> Div {
        let owner = self.origin.as_ref().map_or("", |origin| &origin.owner);
        let (caption, action) = match &self.destination {
            Destination::New | Destination::NewIn(_) => (String::new(), "Create node"),
            Destination::File { .. } => {
                let place = match owner {
                    SHELF => "In the library".into(),
                    "" => "In this project".into(),
                    owner => format!("In {owner}"),
                };
                (place, "Save")
            }
            Destination::Text(_) => (self.title.field.clone().unwrap_or_default(), "Apply"),
        };
        let (caption, color) = match &self.disk {
            _ if !self.writable() && !["", SHELF].contains(&owner) => (
                "Read only · To edit it, copy its package in Packages".into(),
                MUTED,
            ),
            _ if !self.writable() => ("Read only".into(), MUTED),
            Disk::Same => (caption, MUTED),
            Disk::Changed(_) => ("Changed on disk".into(), AMBER),
            Disk::Gone => ("Removed from disk".into(), AMBER),
        };
        let bar = row().h(px(54.)).px(px(14.)).gap(px(9.)).flex_none();
        let cancel = |name: &str| button(name, CREASE, cx, Self::cancel);
        let bar = bar
            .child(if let Some(icon) = &self.title.icon {
                div()
                    .flex_none()
                    .child(gpui::img(icon.clone()).size(px(22.)))
            } else {
                div().flex_none().child(symbol("code.svg", px(22.), BLUE))
            })
            .child(
                row()
                    .flex_1()
                    .min_w_0()
                    .gap(px(10.))
                    .child(
                        label(self.title.name.clone())
                            .text_size(px(17.))
                            .min_w_0()
                            .truncate(),
                    )
                    .when(self.buffer.dirty(), |s| {
                        s.child(div().size(px(6.)).flex_none().rounded_full().bg(rgb(BLUE)))
                    })
                    .when(!caption.is_empty(), |s| {
                        let caption = muted(caption).text_color(rgb(color));
                        s.child(caption.text_size(px(13.)).min_w_0().truncate())
                    }),
            );
        if self.mode == Mode::Stopping {
            return bar.child(muted("Stopping…"));
        }
        if self.mode == Mode::Checking {
            return bar.child(muted("Checking…")).child(cancel("Stop"));
        }
        let bar = bar.when(self.can_switch_starter(), |bar| {
            bar.children(STARTERS.map(|(name, text)| {
                let selected = self.buffer.text == text;
                button(
                    name,
                    if selected { CREAM } else { CREASE },
                    cx,
                    move |this: &mut Self, window, cx| {
                        if !this.can_switch_starter() {
                            return;
                        }
                        let mut buffer = Self::starter(text);
                        buffer.revision = this.buffer.revision + 1;
                        this.buffer = buffer;
                        this.focus.focus(window, cx);
                        this.changed(cx);
                    },
                )
            }))
        });
        let shortcut = if cfg!(target_os = "macos") {
            "⌘S"
        } else {
            "Ctrl+S"
        };
        bar.when(self.tool.is_none(), |bar| {
            bar.child(
                row()
                    .h(px(28.))
                    .px(px(9.))
                    .gap(px(6.))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .text_size(px(12.))
                    .text_color(rgb(MUTED))
                    .hover(|s| s.bg(rgb(LIT)).text_color(rgb(TEXT)))
                    .child(symbol("search.svg", px(15.), MUTED))
                    .child("Find")
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| this.open_tool(Tool::Find, window, cx)),
                    ),
            )
        })
        .child(cancel(if self.nested {
            "Back"
        } else if self.writable() {
            "Cancel"
        } else {
            "Close"
        }))
        .when(self.writable(), |s| {
            s.child(
                button(action, YELLOW, cx, Self::submit)
                    .gap(px(10.))
                    .child(div().opacity(0.6).child(shortcut)),
            )
        })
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

    fn status(&self, cx: &Context<Self>) -> Div {
        let (line, col) = self.buffer.position(self.buffer.selection.head);
        let location = format!("Line {line}, column {col}");
        let item = |color| {
            row()
                .gap(px(5.))
                .h(px(26.))
                .px(px(7.))
                .rounded(px(4.))
                .cursor_pointer()
                .hover(move |s| s.bg(rgb(LIT)).text_color(rgb(color)))
        };
        row()
            .h(px(34.))
            .flex_none()
            .px(px(14.))
            .gap(px(10.))
            .text_size(px(12.))
            .text_color(rgb(MUTED))
            .child(self.buffer.language.name())
            .child(item(TEXT).child(location).on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.open_tool(Tool::GoTo, window, cx)),
            ))
            .child(
                item(TEXT)
                    .child("Wrap lines")
                    .when(self.surface.wrap, |s| s.text_color(rgb(BLUE)).bg(rgb(LIT)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            this.focus.focus(window, cx);
                            this.surface.toggle_wrap();
                            cx.notify();
                        }),
                    ),
            )
            .when(!self.help.is_empty(), |s| {
                s.child(
                    item(TEXT)
                        .child("Help")
                        .when(self.helping, |s| s.text_color(rgb(BLUE)).bg(rgb(LIT)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, window, cx| {
                                this.focus.focus(window, cx);
                                this.helping = !this.helping;
                                cx.notify();
                            }),
                        ),
                )
            })
            .when(self.origin.is_some() && self.can_edit(), |s| {
                s.child(
                    item(BLUE)
                        .child("Imports")
                        .text_color(rgb(BLUE))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| this.toggle_imports(cx)),
                        ),
                )
            })
            .child(div().flex_1())
            .when(self.error.is_none(), |s| {
                s.children(
                    self.checker
                        .says()
                        .map(|(said, color)| label(said).text_color(rgb(color))),
                )
            })
    }

    fn diagnostic(&self, error: &Diagnostic, cx: &Context<Self>) -> Div {
        row()
            .flex_none()
            .px(px(14.))
            .py(px(8.))
            .gap(px(10.))
            .border_t_1()
            .border_color(rgb(EDGE))
            .text_color(rgb(RED))
            .text_size(px(13.))
            .when_some(error.offset, |s, offset| {
                let (line, col) = self.buffer.position(offset);
                s.child(
                    label(format!("Line {line}, column {col}"))
                        .flex_none()
                        .cursor_pointer()
                        .underline()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                this.focus.focus(window, cx);
                                this.buffer.move_to(offset, false);
                                this.interact(false, cx);
                            }),
                        ),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .id("draft-diagnostic")
                    .max_h(px(78.))
                    .overflow_y_scroll()
                    .child(error.summary.clone()),
            )
            .child(
                muted("Copy")
                    .flex_none()
                    .cursor_pointer()
                    .hover(|s| s.text_color(rgb(TEXT)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            if let Some(error) = &this.error {
                                cx.write_to_clipboard(ClipboardItem::new_string(
                                    error.full.clone(),
                                ));
                            }
                        }),
                    ),
            )
    }
}

fn panel_bounds(view: gpui::Size<Pixels>, language: Language) -> Bounds<Pixels> {
    let room = Bounds::from_corners(pos(0., BAR), point(view.width, view.height));
    let mut extent = room.size.map(|axis| (axis - px(32.)).max(px(0.)));
    if language == Language::Text {
        extent.width = extent
            .width
            .min((view.width * 0.82).clamp(px(720.), px(1080.)));
        extent.height = extent
            .height
            .min((view.height * 0.82).clamp(px(480.), px(860.)));
    }
    Bounds::centered_at(room.center(), extent)
}

impl Render for Draft {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tools = self.tools(window, cx);
        let bounds = panel_bounds(window.viewport_size(), self.buffer.language);
        let code = self.buffer.language.code();
        let content = sheet()
            .absolute()
            .overflow_hidden()
            .left(bounds.left())
            .top(bounds.top())
            .w(bounds.size.width)
            .h(bounds.size.height)
            .child(self.toolbar(cx))
            .when_some(tools, |s, tools| s.child(tools))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.editor(cx).min_w_0())
                    .children(self.helper()),
            )
            .when_some(self.imports.as_ref(), |s, imports| {
                s.child(self.import_panel(imports, cx))
            })
            .when_some(self.error.as_ref(), |s, error| {
                s.child(self.diagnostic(error, cx))
            })
            .when(code, |s| s.child(self.status(cx)))
            .children(self.asking(cx));
        div()
            .absolute()
            .inset_0()
            .occlude()
            .bg(rgba(VEIL))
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
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    if this.tool.is_some() {
                        this.close_tool(window, cx);
                    } else if this.can_edit() && !code {
                        this.cancel(window, cx);
                    }
                    cx.stop_propagation();
                }),
            )
            .child(content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn writing_panel_is_large_centered_and_fits_the_viewport() {
        for view in [
            size(px(540.), px(380.)),
            size(px(820.), px(570.)),
            size(px(1180.), px(760.)),
            size(px(1920.), px(1080.)),
        ] {
            let code = panel_bounds(view, Language::JavaScript);
            assert_eq!(code, panel_bounds(view, Language::Json));
            assert_eq!(code.origin, pos(16., BAR + 16.));
            assert_eq!(code.size.width, view.width - px(32.));
            assert_eq!(code.size.height, view.height - px(BAR + 32.));

            let text = panel_bounds(view, Language::Text);
            assert_eq!(text.center(), code.center());
            assert!(text.left() >= code.left() && text.top() >= code.top());
            assert!(text.right() <= code.right() && text.bottom() <= code.bottom());
            assert!(text.size.width >= (view.width * 0.8).min(px(1000.)));
            assert!(text.size.height >= (view.height - px(BAR)) * 0.75);
        }
    }
}
