use super::palette::ORANGE;
use super::writing::Writing;
use super::*;
use crate::editor::controls::{
    ControlDrag, Entry, Field, Gesture, Input, Laid, Move, Sweep, Target,
};
use crate::editor::digits::Digits;
use crate::editor::display::{Language, Page, Widget, legible};
use crate::editor::layout::WidgetLayout;
use gpui::ContentMask;
use std::{cell::Cell, ops::Range, rc::Rc};
use unicode_segmentation::UnicodeSegmentation;

gpui::actions!(gemma, [NextField, PreviousField]);
pub(super) const TYPING_CONTEXT: &str = "GemmaTyping";
const BEYOND: f32 = 60.;

pub(super) fn draggable(element: Div, gesture: Gesture, cx: &mut Context<Editor>) -> Div {
    drag_area(element, gesture, size(px(0.), px(0.)), cx)
}

fn drag_area(
    element: Div,
    gesture: Gesture,
    inset: gpui::Size<Pixels>,
    cx: &mut Context<Editor>,
) -> Div {
    drag_with_handle(element, None, gesture, inset, cx)
}

fn drag_with_handle(
    element: Div,
    handle: Option<Div>,
    gesture: Gesture,
    inset: gpui::Size<Pixels>,
    cx: &mut Context<Editor>,
) -> Div {
    if printing() {
        return element.children(handle);
    }
    let button = match &gesture {
        Gesture::Action {
            press: Some(button),
            ..
        } => *button,
        _ => MouseButton::Left,
    };
    let rect = Rc::new(Cell::new(Bounds::default()));
    let layout = rect.clone();
    let press = move |this: &mut Editor,
                      e: &MouseDownEvent,
                      window: &mut Window,
                      cx: &mut Context<Editor>| {
        if window.default_prevented() {
            return;
        }
        if button == MouseButton::Right {
            if this.wire_source.is_some() || this.drag.is_some() || this.authoring.editing() {
                return;
            }
            cx.stop_propagation();
        }
        let bounds = rect.get();
        window.prevent_default();
        let mut drag = ControlDrag {
            travel: Default::default(),
            sent: None,
            gesture: gesture.clone(),
            bounds,
        };
        if let Gesture::Scrub { start, .. } = &mut drag.gesture {
            *start = e.position;
            drag.travel = this.cursor.begin(window, cx);
        } else if let Gesture::Flick { state, .. } = &mut drag.gesture {
            state.start = e.position.y;
        } else {
            this.update_control(&mut drag, e.position, e.modifiers.shift);
        }
        if !matches!(drag.gesture, Gesture::Action { press: Some(_), .. }) {
            this.drag = Some(Drag::Control(Box::new(drag)));
        }
        cx.notify();
    };
    let handle = handle.map(|part| part.on_mouse_down(button, cx.listener(press.clone())));
    element
        .children(handle)
        .child(
            canvas(move |bounds, _, _| layout.set(bounds), |_, _, _, _| {})
                .absolute()
                .inset_0()
                .left(inset.width)
                .right(inset.width)
                .top(inset.height)
                .bottom(inset.height),
        )
        .on_mouse_down(button, cx.listener(press))
}

fn typed_line(
    entry: &Entry,
    live: bool,
    align: f32,
    scale: f32,
    cx: &Context<Editor>,
) -> impl IntoElement + Styled + use<> {
    let original = entry.buffer.text.to_string();
    let (text, places) = legible(&original);
    let selection = entry.buffer.selection;
    let whole = selection.range() == (0..original.len());
    let marked = entry.buffer.marked.clone();
    let caret = entry.caret.clone();
    let laid = entry.laid.clone();
    let editor = cx.weak_entity();
    let sweeps = entry.sweep.is_some();
    let dial = entry.dial().filter(|_| live && !sweeps);
    let held = entry.laid.clone();
    canvas(
        move |bounds, window, _| {
            let pointer = window.mouse_position();
            let style = window.text_style();
            let font = style.font_size.to_pixels(window.rem_size());
            let run = style.to_run(text.len());
            let line = window
                .text_system()
                .shape_line(text.into(), font, &[run], None);
            let cursor = px(1.5 * scale).max(px(1.));
            let width = bounds.size.width;
            let head = line.x_for_index(places[selection.head]);
            let mut laid = laid.borrow_mut();
            let mut shift = laid.as_ref().map_or(px(0.), |laid| laid.shift);
            if !whole {
                let room = (font * 0.5).min(width * 0.25);
                shift = shift.min(head).max(head + room - width);
            }
            shift = shift.min(line.width - width).max(px(0.));
            let left = if line.width <= width {
                bounds.left() + (width - line.width) * align
            } else {
                bounds.left() - shift
            };
            let ends = original.grapheme_indices(true).map(|(at, _)| at);
            let ends = ends.chain([original.len()]);
            let ends = ends.map(|at| (at, line.x_for_index(places[at]))).collect();
            let laid = laid.insert(Laid {
                field: bounds,
                left,
                shift,
                ends,
            });
            let points = move |laid: &Laid, at: Pos| {
                let near = at.y > bounds.top() - font && at.y < bounds.bottom() + font;
                let place = dial
                    .as_ref()
                    .filter(|_| near)?
                    .place(laid, &original, at.x)?;
                Some(laid.seat(&Digits::of(&original)?, place))
            };
            let seat = points(laid, pointer);
            (line, left, font, cursor, places, seat, points)
        },
        move |bounds, (line, left, font, cursor, places, seat, points), window, cx| {
            let mut mask = ContentMask { bounds };
            let end = seat.map_or(px(0.), |(_, end)| end - bounds.right());
            mask.bounds.size.width += cursor.max(end);
            let color = window.text_style().color;
            window.with_content_mask(Some(mask), |window| {
                let height = (font * 1.3).min(bounds.size.height);
                let top = bounds.center().y - height * 0.5;
                let bar = |range: Range<usize>, y, height| {
                    let [from, to] =
                        [range.start, range.end].map(|at| line.x_for_index(places[at]));
                    let origin = point(left + from.min(to), y);
                    Bounds::new(origin, size((to - from).abs().max(cursor), height))
                };
                if live {
                    caret.set(Some(bar(selection.head..selection.head, top, height)));
                    let range = selection.range();
                    let ink = if range.is_empty() {
                        color
                    } else {
                        color.opacity(0.3)
                    };
                    window.paint_quad(fill(bar(range, top, height), ink));
                    if let Some(marked) = marked {
                        let line = bar(marked, top + height - cursor, cursor);
                        window.paint_quad(fill(line, color));
                    }
                }
                if let Some((from, to)) = seat {
                    let origin = point(from, top + height - cursor * 1.5);
                    let mark = Bounds::new(origin, size(to - from, cursor * 1.5));
                    window.paint_quad(fill(mark, rgb(ORANGE)));
                }
                let _ = line.paint(
                    point(left, top),
                    height,
                    gpui::TextAlign::Left,
                    None,
                    window,
                    cx,
                );
            });
            if live {
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                    let laid = held.borrow();
                    let moved = |laid: &Laid| points(laid, e.position) != seat;
                    let turns = laid.as_ref().is_some_and(moved);
                    drop(laid);
                    if phase.capture() && (sweeps || turns) {
                        let _ = editor.update(cx, |this, cx| {
                            this.sweep_entry(e, cx);
                            if turns {
                                cx.notify();
                            }
                        });
                    }
                });
            }
        },
    )
}

impl Editor {
    pub(super) fn typing_shortcuts(surface: Div, cx: &Context<Self>) -> Div {
        surface
            .key_context(TYPING_CONTEXT)
            .on_action(cx.listener(|this, _: &NextField, _, cx| {
                this.move_entry(Move::Next);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &PreviousField, _, cx| {
                this.move_entry(Move::Previous);
                cx.notify();
            }))
    }

    pub(super) fn editing_register(
        &self,
        register: Div,
        (entry, live): (&Entry, bool),
        scale: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let line = typed_line(entry, live, 0., scale, cx);
        let register = register.child(line.flex_1().min_w_0().h_full());
        if live {
            Self::select_register(register, entry, cx)
        } else {
            register
        }
    }

    pub(super) fn typed(
        element: Div,
        (entry, live): (&Entry, bool),
        shown: &str,
        scale: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        use gpui::{JustifyContent, TextAlign};
        let mut element = element;
        let style = element.style();
        let align = match (style.justify_content, style.text.text_align) {
            (Some(JustifyContent::End | JustifyContent::FlexEnd), _) => 1.,
            (Some(JustifyContent::Center), _) => 0.5,
            (_, Some(TextAlign::Right)) => 1.,
            (_, Some(TextAlign::Center)) => 0.5,
            _ => 0.,
        };
        let line = typed_line(entry, live, align, scale, cx);
        let shown = if shown.is_empty() { "0" } else { shown };
        let line = div()
            .relative()
            .whitespace_nowrap()
            .child(div().opacity(0.).child(shown.to_owned()))
            .child(line.absolute().inset_0());
        let element = element.child(div().flex_1().min_w_0().child(line));
        if live {
            Self::select_register(element, entry, cx)
        } else {
            element
        }
    }

    fn sweep_entry(&mut self, e: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(entry) = &mut self.controls.entry else {
            return;
        };
        if !e.dragging() {
            entry.sweep = None;
        } else if entry.sweep(e.position.x) {
            cx.notify();
        }
    }

    fn follow_sweep(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some(sweep) = self.controls.entry.as_mut().and_then(|e| e.sweep.as_mut()) else {
            return;
        };
        sweep.beyond = Some(cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(35))
                    .await;
                let sweeps = this.update_in(cx, |this, window, cx| {
                    let entry = this.controls.entry.as_mut()?;
                    entry.sweep.as_ref()?;
                    let field = entry.laid.borrow().as_ref()?.field;
                    let x = window.mouse_position().x;
                    let near = x.clamp(field.left() - px(BEYOND), field.right() + px(BEYOND));
                    let beyond = x < field.left() || x > field.right();
                    if beyond && entry.sweep(near) {
                        cx.notify();
                    }
                    Some(())
                });
                if !matches!(sweeps, Ok(Some(()))) {
                    break;
                }
            }
        }));
    }

    fn select_register(register: Div, entry: &Entry, cx: &mut Context<Self>) -> Div {
        let target = entry.target.clone();
        let active = move |entry: &Entry| entry.target == target;
        let (left, right) = (active.clone(), active.clone());
        register
            .cursor(CursorStyle::IBeam)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                    if let Some(entry) = this.controls.entry.as_mut().filter(|e| left(e)) {
                        entry.press(e.position.x, e.click_count, e.modifiers.shift);
                        this.follow_sweep(window, cx);
                        cx.notify();
                    }
                    cx.stop_propagation();
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                    if let Some(entry) = this.controls.entry.as_mut().filter(|e| right(e)) {
                        entry.sweep = None;
                        if let Some(at) = entry.place(e.position.x) {
                            entry.buffer.point(at);
                        }
                        this.open_writing(Writing::Entry, e.position, window, cx);
                    }
                    cx.stop_propagation();
                }),
            )
            .on_scroll(cx.listener(|this, e: &ScrollEvent, _, cx| {
                if this
                    .controls
                    .entry
                    .as_ref()
                    .is_some_and(|entry| entry.target.numeric())
                {
                    let lines = e.delta.pixel_delta(px(28.)).y / px(84.);
                    this.turn_digit(e.position.x, lines);
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .on_mouse_down_out(cx.listener(move |this, _, _, cx| {
                let left = this.controls.entry.as_ref().is_some_and(&active);
                if left && this.choices().is_none() {
                    this.commit_entry();
                    cx.notify();
                }
            }))
    }

    pub(super) fn editable(
        element: Div,
        field: Field,
        text: String,
        cx: &mut Context<Self>,
    ) -> Div {
        let whole = (field.clone(), text.clone());
        let rect = Rc::new(Cell::new(Bounds::default()));
        let layout = rect.clone();
        let element = element.child(
            canvas(move |bounds, _, _| layout.set(bounds), |_, _, _, _| {})
                .absolute()
                .inset_0(),
        );
        let element = element.on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                let busy = this.wire_source.is_some() || this.drag.is_some();
                if busy || this.authoring.editing() || window.default_prevented() {
                    return;
                }
                cx.stop_propagation();
                let (field, text) = whole.clone();
                this.controls.entry = Some(Entry::new(Input::Field(field), text));
                this.open_writing(Writing::Entry, e.position, window, cx);
            }),
        );
        element.on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                if window.default_prevented() {
                    return;
                }
                let numeric = field.rules.is_some();
                if numeric {
                    this.drag = Some(Drag::Control(Box::new(ControlDrag {
                        travel: this.cursor.begin(window, cx),
                        sent: None,
                        gesture: Gesture::Draw {
                            field: field.clone(),
                            press: e.position,
                            click: Some(text.clone()),
                            from: 0.,
                            fine: 1.,
                        },
                        bounds: rect.get(),
                    })));
                }
                this.controls.entry = (!numeric).then(|| Entry {
                    sweep: Some(Sweep::new(None, e.position.x, 1)),
                    ..Entry::new(Input::Field(field.clone()), text.clone())
                });
                this.follow_sweep(window, cx);
                cx.notify();
            }),
        )
    }
}

fn locked_field(element: Div, cx: &mut Context<Editor>) -> Div {
    let cover = Editor::part_of_canvas(div().absolute().inset_0(), cx);
    element.child(cover.cursor(CursorStyle::OperationNotAllowed))
}

impl Editor {
    pub(super) fn body(&self, card: CardData<'_>, cx: &mut Context<Self>) -> Div {
        let Some(display) = card.display else {
            return div();
        };
        let spot = self.spot(card.id);
        div().absolute().inset_0().children(
            display
                .widgets
                .iter()
                .zip(&card.layout.widgets)
                .enumerate()
                .map(|(i, (widget, layout))| {
                    self.widget(card, widget, layout, &format!("{spot}.{i}"), cx)
                }),
        )
    }

    fn blank(&self, card: CardData<'_>, widget: &Widget, layout: &WidgetLayout) -> Div {
        use Widget::*;
        let scale = self.camera.scale();
        let bounds = Bounds::new(
            layout.bounds.origin * scale,
            layout.bounds.size.map(|n| n * scale),
        );
        let area = super::cards::place(div(), bounds);
        match widget {
            Row { children, .. } | Column { children, .. } => {
                let parts = children.iter().zip(&layout.children);
                area.children(parts.map(|(child, rect)| self.blank(card, child.content(), rect)))
            }
            Surface(s) if s.root.empty() => area,
            _ => {
                let key = widget.binding();
                let key = key.filter(|key| !card.spec.inputs.contains_key(*key));
                area.child(instruments::blank(key.map(words::capital), scale))
            }
        }
    }

    fn widget(
        &self,
        card: CardData<'_>,
        widget: &Widget,
        layout: &WidgetLayout,
        path: &str,
        cx: &mut Context<Self>,
    ) -> Div {
        use Widget::*;
        if widget.unused(card.spec) {
            return self.blank(card, widget.content(), layout);
        }
        let display = card.display.expect("widget has a display");
        let scale = self.camera.scale();
        let config = &card.spec.config;
        let bounds = Bounds::new(
            layout.bounds.origin * scale,
            layout.bounds.size.map(|n| n * scale),
        );
        let driven = widget.binding().and_then(|key| display.driven.get(key));
        let content = match widget {
            Ports { widget, .. } => {
                return self.widget(card, widget, layout, path, cx);
            }
            Surface(s) => super::surface::Tree {
                node: card.id,
                display,
                scale,
                measuring: None,
                armed: self
                    .controls
                    .learning
                    .as_ref()
                    .is_some_and(|target| target.node == card.id),
                sent: Some(&self.canvas.sent),
                sign: self.sign(card.id, card.spec),
                controls: Some(&self.controls),
            }
            .root(&s.root, path, cx),
            Row { children, .. } | Column { children, .. } => {
                div()
                    .relative()
                    .children(children.iter().zip(&layout.children).enumerate().map(
                        |(i, (child, rect))| {
                            self.widget(card, child, rect, &format!("{path}.{i}"), cx)
                        },
                    ))
            }
            TextEditor {
                binding,
                label,
                language,
                page,
                ..
            } => self.text_field(
                Target::new(card.id, binding),
                label.as_deref(),
                display.effective(binding, config).as_str(),
                *language,
                page,
                cx,
            ),
        };
        let interactive = !matches!(widget,Surface(s) if !s.root.interactive())
            && !matches!(widget, Row { .. } | Column { .. });
        let id = card.id.to_string();
        let placed =
            |part: Div| super::cards::place(column(), bounds).child(part.size_full().flex_none());
        let element = placed(content);
        if !interactive {
            return element;
        }
        if let Some(value) = driven {
            let drawn = matches!(
                widget,
                Surface(_)
                    | TextEditor {
                        page: Page { sheet: true, .. },
                        language: Language::Text,
                        ..
                    }
            );
            if value.is_null() && !drawn {
                let unknown = instruments::readout(scale).justify_center().child("—");
                return locked_field(placed(unknown), cx);
            }
            return locked_field(element, cx);
        }
        element.on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                this.selected_wire = None;
                this.select_card(&id, e.modifiers.shift);
                cx.stop_propagation();
                cx.notify();
            }),
        )
    }
}
