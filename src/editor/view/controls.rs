use super::*;
use crate::editor::controls::{ControlDrag, Entry, Field, Gesture, Input, Move, Target};
use crate::editor::display::{Control, Language, Page, Widget};
use crate::editor::layout::{
    CAPTION_LINE, COMPACT_STEP, CONTROL_HEIGHT, GAP, KEY_GAP, KEY_INSET, LEGEND_SIZE, STEP_WIDTH,
    TIGHT_GAP, UNIT_GAP, UNIT_SIZE, VALUE_PAD, WidgetLayout, field_label,
};
use crate::editor::surface::Drawing;
use gpui::{ContentMask, ShapedLine};
use serde_json::{Value, json};
use std::{
    cell::{Cell, RefCell},
    ops::Range,
    rc::Rc,
    sync::Arc,
};
use unicode_segmentation::UnicodeSegmentation;

use instruments::{CONTROL_RADIUS, DISPLAY_RADIUS, INK, LEGEND};

gpui::actions!(gemma, [NextField, PreviousField]);
pub(super) const TYPING_CONTEXT: &str = "GemmaTyping";

fn drawn_face(drawing: &Arc<Drawing>) -> Div {
    div().child(scene(drawing).size_full())
}

pub(super) fn draggable(element: Div, gesture: Gesture, cx: &mut Context<Editor>) -> Div {
    drag_area(element, gesture, size(px(0.), px(0.)), cx)
}

pub(super) fn claimed(element: Div, cx: &mut Context<Editor>) -> Div {
    element.on_mouse_down(
        MouseButton::Right,
        cx.listener(|this, _, _, _| this.controls.claims_press = true),
    )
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
        .when(button == MouseButton::Left, |s| claimed(s, cx))
}

fn control_group(scale: f32, controls: impl IntoIterator<Item = Div>) -> Div {
    let u = |n| px(n * scale);
    let padding = KEY_INSET;
    row()
        .flex_1()
        .min_w_0()
        .h(u(CONTROL_HEIGHT))
        .gap(u(KEY_GAP))
        .rounded(u(CONTROL_RADIUS + padding))
        .p(u(padding))
        .bg(rgb(0x242a2c))
        .children(controls.into_iter().map(|control| control.h_full()))
}

fn field_row(layout: &WidgetLayout, name: Div, value: Div, height: Pixels, scale: f32) -> Div {
    let field = row().h(height * scale).flex_none();
    if layout.caption.is_some() {
        column()
            .child(
                row()
                    .h(layout.caption_height() * scale)
                    .justify_center()
                    .child(
                        name.w_full()
                            .when(layout.center_caption, |name| name.text_center())
                            .line_height(px(CAPTION_LINE * scale))
                            .whitespace_nowrap(),
                    ),
            )
            .child(field.child(value))
    } else {
        field
            .when_some(layout.label_width, |row, width| {
                row.gap(px(TIGHT_GAP * scale))
                    .child(name.w(width * scale).flex_none().truncate())
            })
            .child(value)
    }
}

fn step_button(
    scale: f32,
    file: &'static str,
    action: impl Fn(&mut Editor) + 'static,
    cx: &mut Context<Editor>,
) -> Div {
    let u = |n| px(n * scale);
    claimed(instruments::key(scale), cx)
        .w(u(STEP_WIDTH))
        .flex_none()
        .justify_center()
        .cursor_pointer()
        .child(symbol(file, u(10.), INK))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, _, cx| {
                action(this);
                cx.notify();
            }),
        )
}

fn typed_line(
    entry: &Entry,
    unit: &str,
    align: f32,
    scale: f32,
) -> (
    impl IntoElement + Styled + use<>,
    impl Fn(Pixels) -> Option<usize> + Clone + use<>,
) {
    let original = entry.buffer.text.to_string();
    let length = original.len();
    let mut text = single_line(&original).into_owned();
    if !unit.is_empty() && !text.ends_with(char::is_alphabetic) && !text.ends_with(unit) {
        text.push(' ');
        text.push_str(&single_line(unit));
    }
    let selection = entry.buffer.selection;
    let marked = entry.buffer.marked.clone();
    let caret = entry.caret.clone();
    let layout = Rc::new(RefCell::new(None::<(ShapedLine, Pixels)>));
    let painted = layout.clone();
    let offset = move |x: Pixels| {
        let layout = layout.borrow();
        let (line, left) = layout.as_ref()?;
        let x = x - *left;
        let index = line.index_for_x(x).unwrap_or(length);
        for (start, grapheme) in original.grapheme_indices(true) {
            let end = start + grapheme.len();
            if index < end {
                let center = (line.x_for_index(start) + line.x_for_index(end)) * 0.5;
                return Some(if x < center { start } else { end });
            }
        }
        Some(length)
    };
    let line = canvas(
        move |bounds, window, _| {
            let style = window.text_style();
            let font = style.font_size.to_pixels(window.rem_size());
            let run = style.to_run(text.len());
            let line = window
                .text_system()
                .shape_line(text.into(), font, &[run], None);
            let cursor = px(1.5 * scale).max(px(1.));
            let width = bounds.size.width;
            let head = line.x_for_index(selection.head);
            let left = if line.width <= width {
                bounds.left() + (width - line.width) * align
            } else {
                bounds.left() - (head + font - width).clamp(px(0.), line.width - width)
            };
            painted.replace(Some((line.clone(), left)));
            (line, left, font, cursor)
        },
        move |bounds, (line, left, font, cursor), window, cx| {
            let mut mask = ContentMask { bounds };
            mask.bounds.size.width += cursor;
            let color = window.text_style().color;
            window.with_content_mask(Some(mask), |window| {
                let height = (font * 1.3).min(bounds.size.height);
                let top = bounds.center().y - height * 0.5;
                let bar = |range: Range<usize>, y, height| {
                    let from = line.x_for_index(range.start);
                    let to = line.x_for_index(range.end);
                    let origin = point(left + from.min(to), y);
                    Bounds::new(origin, size((to - from).abs().max(cursor), height))
                };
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
                let _ = line.paint(
                    point(left, top),
                    height,
                    gpui::TextAlign::Left,
                    None,
                    window,
                    cx,
                );
            });
        },
    );
    (line, offset)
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
        entry: &Entry,
        numeric: bool,
        unit: &str,
        scale: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let (line, offset) = typed_line(entry, unit, f32::from(numeric), scale);
        let register = register.child(line.flex_1().min_w_0().h_full());
        Self::select_register(register, entry, numeric, offset, cx)
    }

    pub(super) fn typed(
        element: Div,
        entry: &Entry,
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
        let (line, offset) = typed_line(entry, "", align, scale);
        let shown = if shown.is_empty() { "0" } else { shown };
        let line = div()
            .relative()
            .whitespace_nowrap()
            .child(div().opacity(0.).child(shown.to_owned()))
            .child(line.absolute().inset_0());
        let element = element.child(div().flex_1().min_w_0().child(line));
        Self::select_register(element, entry, entry.target.numeric(), offset, cx)
    }

    fn select_register(
        register: Div,
        entry: &Entry,
        numeric: bool,
        offset: impl Fn(Pixels) -> Option<usize> + Clone + 'static,
        cx: &mut Context<Self>,
    ) -> Div {
        let target = entry.target.clone();
        let active = move |entry: &Entry| entry.target == target;
        let down = active.clone();
        let pressed = offset.clone();
        let moving = active.clone();
        claimed(register, cx)
            .cursor(CursorStyle::IBeam)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    if let Some(entry) = &mut this.controls.entry
                        && down(entry)
                    {
                        let buffer = &mut entry.buffer;
                        entry.press = None;
                        let index = pressed(e.position.x).filter(|&index| {
                            index <= buffer.text.len() && buffer.text.is_char_boundary(index)
                        });
                        match (e.click_count, index) {
                            (1, Some(index)) => buffer.move_to(index, e.modifiers.shift),
                            (2, Some(index)) if !numeric => buffer.select(buffer.word(index)),
                            _ => buffer.select(0..buffer.text.len()),
                        }
                        cx.notify();
                    }
                    cx.stop_propagation();
                }),
            )
            .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _, cx| {
                if e.dragging()
                    && this.drag.is_none()
                    && let Some(entry) = &mut this.controls.entry
                    && moving(entry)
                {
                    entry.select_to(e.position.x, &offset);
                    cx.notify();
                }
            }))
            .on_mouse_down_out(cx.listener(move |this, _, _, cx| {
                if this.controls.entry.as_ref().is_some_and(&active) {
                    this.commit_entry();
                    cx.notify();
                }
            }))
    }

    fn inline_register(
        entry: &Entry,
        control: &Control,
        scale: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let origin = Rc::new(Cell::new(px(0.)));
        let left = origin.clone();
        let caret = entry.caret.clone();
        let stops: Vec<_> = control
            .entry_stops
            .iter()
            .filter(|(index, _)| *index <= entry.buffer.text.len_utf16())
            .map(|&(index, x)| (entry.buffer.text.utf16_to_byte_idx(index), px(x * scale)))
            .collect();
        let hit = div().child(
            canvas(
                move |bounds, _, _| {
                    left.set(bounds.left() - px(CONTROL_RADIUS * scale));
                    caret.set(Some(bounds));
                },
                |_, _, _, _| {},
            )
            .size_full(),
        );
        Self::select_register(
            hit,
            entry,
            true,
            move |x| {
                let local = x - origin.get();
                stops
                    .iter()
                    .min_by_key(|(_, stop)| (*stop - local).abs())
                    .map(|(index, _)| *index)
            },
            cx,
        )
    }

    fn input_token(
        &self,
        target: Input,
        value: String,
        edit: Option<String>,
        unit: &str,
        scale: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let u = |n| px(n * scale);
        let entry = self
            .controls
            .entry
            .as_ref()
            .filter(|entry| entry.target == target);
        let numeric = target.numeric();
        let register = instruments::readout(scale)
            .flex_1()
            .text_color(rgb(instruments::IVORY))
            .px(u(VALUE_PAD))
            .when(numeric, |s| s.justify_end())
            .text_size(u(13.));
        if let Some(entry) = entry {
            return self.editing_register(register, entry, numeric, unit, scale, cx);
        }
        let register = register
            .when(!numeric, |s| s.justify_center())
            .hover(|s| s.border_color(rgb(0x6085aa)))
            .cursor(if numeric && matches!(target, Input::Field(_)) {
                CursorStyle::ResizeLeftRight
            } else {
                CursorStyle::IBeam
            })
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .when(numeric, |s| s.text_right())
                    .child(single_line(&value).into_owned()),
            )
            .when(!unit.is_empty(), |s| {
                s.child(
                    div()
                        .flex_none()
                        .ml(u(UNIT_GAP))
                        .text_size(u(UNIT_SIZE))
                        .child(single_line(unit).into_owned()),
                )
            });
        Self::editable_register(register, target, edit.unwrap_or(value), false, cx)
    }

    pub(super) fn editable_register(
        register: Div,
        target: Input,
        text: String,
        defer_entry: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        claimed(register, cx).on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                if let Input::Field(field) = &target
                    && target.numeric()
                {
                    this.drag = Some(Drag::Control(Box::new(ControlDrag {
                        travel: this.cursor.begin(window, cx),
                        sent: None,
                        gesture: Gesture::Scrub {
                            field: field.clone(),
                            turn: false,
                            start: e.position,
                            pull: Default::default(),
                            click: defer_entry.then(|| text.clone()),
                        },
                        bounds: Bounds::new(e.position, size(px(1.), px(1.))),
                    })));
                }
                this.controls.entry = (!defer_entry).then(|| Entry {
                    press: Some(e.position.x),
                    ..Entry::new(target.clone(), text.clone())
                });
                cx.notify();
            }),
        )
    }

    fn number_row(
        &self,
        field: Field,
        control: &Control,
        layout: &WidgetLayout,
        cx: &mut Context<Self>,
    ) -> Div {
        let scale = self.camera.scale();
        let adjust = |way: i32, cx: &mut Context<Self>| {
            let field = field.clone();
            step_button(
                scale,
                if way < 0 { "minus.svg" } else { "plus.svg" },
                move |this| {
                    let step = json!({"gesture": "step", "begin": true, "way": way});
                    this.worker.edit_value(&field, step);
                },
                cx,
            )
            .when(control.compact, |key| key.w(px(COMPACT_STEP * scale)))
        };
        let text = control.formatted.clone().unwrap_or_default();
        let unit = &control.unit;
        let edit = control.edit_text.clone();
        let target = Input::Field(field.clone());
        if control.standalone
            && let Some(face) = &control.face
        {
            let editing = self.controls.entry.as_ref().filter(|e| e.target == target);
            let digits = match editing {
                Some(entry) if control.inline_entry => {
                    Self::inline_register(entry, control, scale, cx)
                }
                Some(_) => {
                    let value = self
                        .input_token(target, text, edit, unit, scale, cx)
                        .text_size(px(15. * scale));
                    control_group(scale, [adjust(-1, cx), value, adjust(1, cx)])
                }
                None => Self::editable_register(
                    div().cursor(CursorStyle::ResizeLeftRight),
                    target,
                    edit.unwrap_or(text),
                    true,
                    cx,
                ),
            };
            let inset = px(CONTROL_RADIUS * scale);
            let top = px(control.face_header.min(face.height) * scale).max(inset);
            return drawn_face(face).relative().overflow_hidden().child(
                div()
                    .absolute()
                    .inset(inset)
                    .top(top)
                    .child(digits.size_full()),
            );
        }
        let display_size = control.standalone.then(|| {
            self.typography
                .encoder_size(&text, unit, layout.value_width())
        });
        let value = self.input_token(target, text, edit, unit, scale, cx);
        if let Some(display_size) = display_size {
            let u = |n| px(n * scale);
            return column().justify_center().child(
                row().h(u(43.)).child(
                    value
                        .h_full()
                        .rounded(u(DISPLAY_RADIUS))
                        .text_size(u(display_size)),
                ),
            );
        }
        control_group(scale, [adjust(-1, cx), value, adjust(1, cx)])
    }
}

pub(super) fn full_label(area: Div, id: String, text: &str) -> impl IntoElement + use<> {
    let text = gpui::SharedString::from(text.to_owned());
    area.id(gpui::SharedString::from(id))
        .on_hover(|inside, window, _| {
            if !inside {
                window.refresh();
            }
        })
        .tooltip(move |window, cx| {
            let text = text.clone();
            gpui_component::tooltip::Tooltip::element(move |window, _| {
                let width = (window.viewport_size().width - px(60.)).clamp(px(64.), px(300.));
                div().max_w(width).child(text.clone())
            })
            .bg(rgb(PANEL))
            .border_color(rgb(EDGE))
            .text_color(rgb(TEXT))
            .text_size(px(12.))
            .build(window, cx)
        })
}

fn field_name(text: &str, scale: f32) -> Div {
    label(text)
        .text_color(rgb(LEGEND))
        .text_size(px(LEGEND_SIZE * scale))
}

fn register(text: String, empty: bool, scale: f32) -> Div {
    instruments::readout(scale)
        .flex_1()
        .justify_center()
        .px(px(5. * scale))
        .when(empty, |s| s.text_color(rgb(0x839796)))
        .child(div().w_full().text_center().truncate().child(text))
}

fn readout_text(reading: Option<&str>) -> (String, bool) {
    let Some(text) = reading.filter(|s| *s != "null") else {
        return ("—".to_owned(), true);
    };
    (text.to_owned(), false)
}

fn numeric_register(text: String, unit: &str, scale: f32) -> Div {
    instruments::readout(scale)
        .flex_1()
        .justify_end()
        .px(px(VALUE_PAD * scale))
        .child(div().min_w_0().truncate().text_right().child(text))
        .when(!unit.is_empty(), |s| {
            s.child(
                div()
                    .flex_none()
                    .ml(px(UNIT_GAP * scale))
                    .text_size(px(UNIT_SIZE * scale))
                    .child(unit.to_owned()),
            )
        })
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
        let scale = self.camera.scale();
        let mut body = div().absolute().inset_0();
        for (prefix, group) in &card.spec.variadic {
            if card.layout.placed.contains(prefix) {
                continue;
            }
            for name in &group.members {
                let index = card.spec.inputs.get_index_of(name).unwrap();
                let center = card.layout.ports.offset(true, index);
                let item = if group.pinned.get(name) == Some(&gemma::PinnedInput::Open) {
                    row().child(
                        label("Drop a cable here")
                            .text_color(rgb(LEGEND))
                            .text_size(px(12. * scale)),
                    )
                } else {
                    let id = format!("input:{name}");
                    let reading = display.readouts.get(&id).map(String::as_str);
                    let (text, empty) = readout_text(reading);
                    row().child(match display.numeric.get(&id) {
                        Some(number) => numeric_register(number.clone(), "", scale),
                        None => register(text, empty, scale),
                    })
                };
                body = body.child(
                    item.absolute()
                        .left(card.layout.inner(true) * scale)
                        .right(card.layout.inner(false) * scale)
                        .top((center.y - px(ROW * 0.5)) * scale)
                        .h(px(ROW * scale)),
                );
            }
        }
        let spot = self.spot(card.id);
        body.children(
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

    fn blank(
        &self,
        card: CardData<'_>,
        widget: &Widget,
        layout: &WidgetLayout,
        path: &str,
        cx: &mut Context<Self>,
    ) -> Div {
        use Widget::*;
        let scale = self.camera.scale();
        let bounds = Bounds::new(
            layout.bounds.origin * scale,
            layout.bounds.size.map(|n| n * scale),
        );
        let area = super::cards::place(div(), bounds);
        match widget {
            Row { children, .. } | Column { children, .. } => {
                area.children(children.iter().zip(&layout.children).enumerate().map(
                    |(i, (child, rect))| {
                        let path = format!("{path}.{i}");
                        self.blank(card, child.content(), rect, &path, cx)
                    },
                ))
            }
            Legend { .. } => self.widget(card, widget, layout, path, cx),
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
            return self.blank(card, widget.content(), layout, path, cx);
        }
        let display = card.display.expect("widget has a display");
        let scale = self.camera.scale();
        let u = |n| px(n * scale);
        let config = &card.spec.config;
        let bounds = layout.bounds;
        let stack = || column().gap(u(GAP));
        let bound = |c: &Control| display.effective(&c.binding, config);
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
                key_rows: layout.key_rows.as_deref(),
                armed: self
                    .controls
                    .learning
                    .as_ref()
                    .is_some_and(|target| target.node == card.id),
                sent: Some(&self.canvas.sent),
                entry: self.controls.entry.as_ref().filter(|entry| !entry.ahead),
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
            TextLine { binding, hint } => {
                let text = display.effective(binding, config);
                let text = text.as_str().unwrap_or("—").to_owned();
                let target = Target::new(card.id, binding);
                let target = Input::Field(Field::new(target, String::new(), None));
                let entry = self.controls.entry.as_ref();
                let blank = text.is_empty() && entry.is_none_or(|entry| entry.target != target);
                if driven.is_some() {
                    register(text, blank, scale)
                } else {
                    let shown = if blank { hint.clone() } else { text.clone() };
                    self.input_token(target, shown, Some(text), "", scale, cx)
                        .when(blank, |s| s.text_color(rgb(0x839796)))
                }
            }
            LabelValue {
                value, formatted, ..
            } => match formatted {
                Some(n) => numeric_register(n.clone(), "", scale),
                None => register(value.clone(), value == "—", scale),
            },
            Readout {
                formatted,
                unit,
                source,
                ..
            } => {
                let reading = display.readouts.get(&source.id()).map(String::as_str);
                let (text, empty) = readout_text(reading);
                if let Some(number) = formatted {
                    numeric_register(number.clone(), unit, scale)
                } else {
                    register(text, empty, scale)
                }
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
            Legend { text } => row().justify_center().child(
                field_name(layout.short_label.as_deref().unwrap_or(text), scale)
                    .min_w_0()
                    .truncate(),
            ),
            Number(c) if driven.is_some() => {
                let n = bound(c).pointer(&c.path).unwrap_or(&Value::Null);
                let text = if let Some(text) = &c.formatted {
                    text.clone()
                } else if let Some(bit) = n.as_bool() {
                    if bit { "True · 1" } else { "False · 0" }.to_owned()
                } else {
                    "—".to_owned()
                };
                let unit = if n.is_number() { c.unit.as_str() } else { "" };
                let display_size = c.standalone.then(|| {
                    self.typography
                        .encoder_size(&text, unit, layout.value_width())
                });
                let value = numeric_register(text, unit, scale);
                if c.standalone
                    && let Some(face) = &c.face
                {
                    drawn_face(face).overflow_hidden()
                } else if let Some(display_size) = display_size {
                    column().justify_center().child(
                        row().h(u(43.)).child(
                            value
                                .h_full()
                                .rounded(u(DISPLAY_RADIUS))
                                .text_size(u(display_size)),
                        ),
                    )
                } else {
                    value
                }
            }
            Number(c) => self.number_row(Field::number(card.id, c), c, layout, cx),
        };
        let label = field_label(widget);
        let content = if let Some(label) = label {
            let name = field_name(layout.caption.as_deref().unwrap_or(label), scale);
            let (content, height) = if let Surface(s) = widget {
                let size = layout.surface_bounds(Pos::default(), s).size;
                (
                    content.w(size.width * scale).h_full().flex_none(),
                    size.height,
                )
            } else {
                (content, px(CONTROL_HEIGHT))
            };
            stack().child(field_row(layout, name, content, height, scale))
        } else {
            content
        };
        let interactive = !matches!(widget,Surface(s) if !s.root.interactive())
            && !matches!(
                widget,
                Row { .. } | Column { .. } | Legend { .. } | Readout { .. } | LabelValue { .. }
            );
        let id = card.id.to_string();
        let mut element = column()
            .absolute()
            .left(bounds.origin.x * scale)
            .top(bounds.origin.y * scale)
            .w(bounds.size.width * scale)
            .h(bounds.size.height * scale)
            .child(content.size_full().flex_none());
        if layout.clipped_label
            && self.drag.is_none()
            && self.wire_source.is_none()
            && let Some(text) = (match widget {
                Legend { text } => Some(text.as_str()),
                _ => field_label(widget),
            })
        {
            let width = layout.label_width.unwrap_or(bounds.size.width);
            let area =
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .w(width * scale)
                    .h(if layout.caption.is_some() {
                        layout.caption_height() * scale
                    } else {
                        u(CONTROL_HEIGHT)
                    });
            element = element.child(full_label(area, format!("legend:{path}"), text));
        }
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
                    | Number(_)
            );
            if value.is_null() && !drawn {
                return locked_field(
                    column()
                        .absolute()
                        .left(bounds.origin.x * scale)
                        .top(bounds.origin.y * scale)
                        .w(bounds.size.width * scale)
                        .h(bounds.size.height * scale)
                        .child(
                            instruments::readout(scale)
                                .size_full()
                                .justify_center()
                                .child("—"),
                        ),
                    cx,
                );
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_registers_are_quiet_but_a_literal_null_string_is_a_reading() {
        for reading in [None, Some("null")] {
            assert_eq!(readout_text(reading), ("—".to_owned(), true));
        }
        for reading in ["0", "false", r#""null""#, "[null, 0]"] {
            assert_eq!(readout_text(Some(reading)), (reading.to_owned(), false));
        }
    }
}
