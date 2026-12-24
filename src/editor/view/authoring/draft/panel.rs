use super::*;
use crate::editor::stash::nodes::SHELF;
use gpui::ElementInputHandler;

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
            move |bounds, (), window, cx| {
                paint.update(cx, |draft, cx| {
                    if draft.can_edit() {
                        window.handle_input(
                            &draft.focus,
                            ElementInputHandler::new(bounds, paint.clone()),
                            cx,
                        );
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
        let scroll = Scrollbar::new(&self.surface.scroll).scrollbar_show(ScrollbarShow::Always);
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
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.drag = None),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.drag = None),
            )
            .on_scroll_wheel(cx.listener(|this, event: &ScrollWheelEvent, _, cx| {
                this.surface.wheel(event);
                cx.stop_propagation();
                cx.notify();
            }))
    }

    fn toolbar(&self, cx: &Context<Self>) -> Div {
        let (caption, action) = match &self.destination {
            Destination::New | Destination::NewIn(_) => ("", "Create node"),
            Destination::Module { .. } => ("Shared module", "Save file"),
            Destination::Kind(_) => {
                let owner = self.origin.as_ref().map(|origin| &*origin.owner);
                let place = match owner {
                    Some(SHELF) => "In the library",
                    Some("") => "In this project",
                    _ => "All nodes of this kind",
                };
                (place, "Save changes")
            }
            Destination::Text(_) => (self.title.field.as_deref().unwrap_or_default(), "Apply"),
            Destination::Remove(_) => unreachable!(),
        };
        let caption = if self.writable() {
            caption
        } else if self.origin.as_ref().is_some_and(|o| !o.owner.is_empty()) {
            "Read only · Fork in Packages to edit"
        } else {
            "Read only"
        };
        let bar = row().h(px(54.)).px(px(14.)).gap(px(9.)).flex_none();
        let cancel = |name: &str| {
            button(name, false).on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.cancel(window, cx)),
            )
        };
        if matches!(self.mode, Mode::Discard { .. } | Mode::Remove) {
            let (question, verb) = match self.mode {
                Mode::Remove => ("Move the node to the trash?", "Move"),
                Mode::Discard { close_window: true } => ("Discard changes and quit?", "Discard"),
                _ => ("Discard changes?", "Discard"),
            };
            let border = |selected| rgb(if selected { BLUE } else { 0x2d333e });
            return bar
                .child(label(question).min_w_0().truncate())
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .when(self.mode == Mode::Remove, |s| {
                            s.child(
                                muted(if self.buffer.dirty() {
                                    "Unsaved edits will be lost."
                                } else {
                                    "Its cards run until this project closes."
                                })
                                .truncate(),
                            )
                        }),
                )
                .child(
                    cancel("Keep editing")
                        .border_1()
                        .border_color(border(!self.destructive_selected)),
                )
                .child(
                    button(verb, false)
                        .border_1()
                        .border_color(border(self.destructive_selected))
                        .text_color(rgb(0xff9b94))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, window, cx| this.accept_confirmation(window, cx)),
                        ),
                );
        }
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
                            .line_clamp(1)
                            .text_ellipsis(),
                    )
                    .when(self.buffer.dirty(), |s| {
                        s.child(div().size(px(6.)).flex_none().rounded_full().bg(rgb(BLUE)))
                    })
                    .when(!caption.is_empty(), |s| {
                        s.child(muted(caption).text_size(px(13.)).min_w_0().truncate())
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
                button(name, selected).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        if !this.can_switch_starter() {
                            return;
                        }
                        let mut buffer = Self::starter(text);
                        buffer.revision = this.buffer.revision + 1;
                        this.buffer = buffer;
                        this.focus.focus(window);
                        this.changed(cx);
                    }),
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
                    .h(px(32.))
                    .px(px(9.))
                    .gap(px(6.))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .text_size(px(13.))
                    .text_color(rgb(MUTED))
                    .hover(|s| s.bg(rgb(0x303743)).text_color(rgb(TEXT)))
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
                button(action, true)
                    .gap(px(10.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(0x214b72))
                            .child(shortcut),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| this.submit(false, window, cx)),
                    ),
            )
        })
    }

    fn status(&self, cx: &Context<Self>) -> Div {
        let (line, col) = self.buffer.position(self.buffer.selection.head);
        let location = format!("Ln {line}, Col {col}");
        let item = |color| {
            row()
                .gap(px(5.))
                .h(px(26.))
                .px(px(7.))
                .rounded(px(4.))
                .cursor_pointer()
                .hover(move |s| s.bg(rgb(0x303743)).text_color(rgb(color)))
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
                    .when(self.surface.wrap, |s| {
                        s.text_color(rgb(BLUE)).bg(rgb(0x25384c))
                    })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            this.focus.focus(window);
                            this.surface.toggle_wrap();
                            cx.notify();
                        }),
                    ),
            )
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
            .when(
                self.buffer.language == Language::Wgsl && self.error.is_none(),
                |s| {
                    s.child(if self.checking_wgsl.is_some() {
                        label("Checking…").text_color(rgb(MUTED))
                    } else {
                        label("Valid").text_color(rgb(0x80dbc0))
                    })
                },
            )
            .when(
                self.writable()
                    && self.can_edit()
                    && matches!(self.destination, Destination::Kind(_)),
                |s| {
                    s.child(item(0xff9b94).child("Delete node").on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| this.submit(true, window, cx)),
                    ))
                },
            )
    }

    fn diagnostic(&self, error: &Diagnostic, cx: &Context<Self>) -> Div {
        row()
            .flex_none()
            .px(px(14.))
            .py(px(8.))
            .gap(px(10.))
            .bg(rgb(0x302127))
            .text_color(rgb(0xffaca3))
            .text_size(px(13.))
            .when_some(error.offset, |s, offset| {
                let (line, col) = self.buffer.position(offset);
                s.child(
                    label(format!("Line {line}, col {col}"))
                        .flex_none()
                        .cursor_pointer()
                        .underline()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                this.focus.focus(window);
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
                muted("Copy error")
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
    let mut extent = view.map(|axis| (axis - px(32.)).max(px(0.)));
    if language == Language::Text {
        extent.width = extent
            .width
            .min((view.width * 0.82).clamp(px(720.), px(1080.)));
        extent.height = extent
            .height
            .min((view.height * 0.82).clamp(px(480.), px(860.)));
    }
    Bounds::centered_at(view.center(), extent)
}

impl Render for Draft {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tools = self.tools(window, cx);
        let bounds = panel_bounds(window.viewport_size(), self.buffer.language);
        let code = self.buffer.language.code();
        let content = panel()
            .left(bounds.left())
            .top(bounds.top())
            .w(bounds.size.width)
            .h(bounds.size.height)
            .child(self.toolbar(cx))
            .when_some(tools, |s, tools| s.child(tools))
            .child(self.editor(cx))
            .when_some(self.imports.as_ref(), |s, imports| {
                s.child(self.import_panel(imports, cx))
            })
            .when_some(self.error.as_ref(), |s, error| {
                s.child(self.diagnostic(error, cx))
            })
            .when(code, |s| s.child(self.status(cx)));
        div()
            .absolute()
            .inset_0()
            .occlude()
            .bg(rgba(if code { 0x06090ebd } else { 0x06090e73 }))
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
            .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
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
            assert_eq!(code.origin, pos(16., 16.));
            assert_eq!(code.size.width, view.width - px(32.));
            assert_eq!(code.size.height, view.height - px(32.));

            let text = panel_bounds(view, Language::Text);
            assert_eq!(text.center(), view.center());
            assert!(text.left() >= code.left() && text.top() >= code.top());
            assert!(text.right() <= code.right() && text.bottom() <= code.bottom());
            assert!(text.size.width >= (view.width * 0.8).min(px(1000.)));
            assert!(text.size.height >= view.height * 0.75);
        }
    }
}
