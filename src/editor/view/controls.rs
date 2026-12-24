use super::*;
use crate::editor::controls::{
    ControlDrag, Entry, Field, FieldPart, Gesture, Hsv, Input, Target, Weights as InputWeights,
    direction_angle, hex_color, packed, rgb_values,
};
use crate::editor::display::{AlphaBindings, Control, Language, Page, Widget};
use crate::editor::layout::{
    CAPTION_LINE, COMPACT_STEP, CONTROL_HEIGHT, GAP, KEY_GAP, KEY_INSET, LEGEND_SIZE, SEAM,
    STEP_WIDTH, SWATCH, TIGHT_GAP, TRACK, UNIT_GAP, UNIT_SIZE, VALUE_PAD, WidgetLayout,
    component_name, details_target, field_label,
};
use crate::editor::surface::Drawing;
use gpui::{Axis, ContentMask, ShapedLine};
use serde_json::{Value, json};
use std::{
    cell::{Cell, RefCell},
    ops::Range,
    rc::Rc,
    sync::Arc,
};
use unicode_segmentation::UnicodeSegmentation;

use instruments::{AXES, CONTROL_RADIUS, DETAIL_RADIUS, DISPLAY_RADIUS, INK, LEGEND, picker};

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
        if matches!(gesture, Gesture::Wheel(..))
            && !picker::on_dial(e.position - bounds.center(), this.camera.scale())
        {
            return;
        }
        window.prevent_default();
        let mut drag = ControlDrag {
            travel: Default::default(),
            press: Instant::now(),
            gesture: gesture.clone(),
            bounds,
        };
        if let Gesture::Rotary {
            field,
            start,
            initial,
        } = &mut drag.gesture
        {
            let Some(spec) = this.worker.snapshot.interfaces.get(&field.target.node) else {
                return;
            };
            let Some(value) = field.value(&spec.config) else {
                return;
            };
            *start = e.position;
            *initial = value;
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

impl Control {
    fn button_style(&self, default: ButtonStyle) -> ButtonStyle {
        match self.color {
            None => default,
            Some(ButtonColor::Primary) => ButtonStyle::PRIMARY,
            Some(ButtonColor::Secondary) => ButtonStyle::SECONDARY,
            Some(ButtonColor::Custom(fill)) => {
                let ink = contrast_ink(fill);
                let tint = |overlay| u32::from(rgb(fill).blend(rgba(overlay))) >> 8;
                let lighter = tint(0xffffff30);
                let hover = if contrast_ink(lighter) != ink || luminance(fill) > 0.75 {
                    tint(0x00000020)
                } else {
                    lighter
                };
                ButtonStyle { fill, hover, ink }
            }
        }
    }

    fn choice_style(&self, selected: bool) -> ButtonStyle {
        if selected {
            self.button_style(ButtonStyle::PRIMARY)
        } else {
            ButtonStyle::IDLE
        }
    }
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
    style: ButtonStyle,
    file: &'static str,
    action: impl Fn(&mut Editor) + 'static,
    cx: &mut Context<Editor>,
) -> Div {
    let u = |n| px(n * scale);
    claimed(instruments::key(scale, style), cx)
        .w(u(STEP_WIDTH))
        .flex_none()
        .justify_center()
        .cursor_pointer()
        .child(symbol(
            file,
            u(10.),
            if style.fill == ButtonStyle::SECONDARY.fill {
                INK
            } else {
                style.ink
            },
        ))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, _, cx| {
                action(this);
                cx.notify();
            }),
        )
}

impl Editor {
    pub(super) fn editing_register(
        &self,
        register: Div,
        entry: &Entry,
        numeric: bool,
        unit: &str,
        scale: f32,
        cx: &mut Context<Self>,
    ) -> Div {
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
        let whole = entry.selected();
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
                let width = (bounds.size.width - cursor).max(px(0.));
                let head = line.x_for_index(selection.head);
                let left = if line.width <= width {
                    bounds.left() + if numeric { width - line.width } else { px(0.) }
                } else {
                    bounds.left() - (head + font - width).clamp(px(0.), line.width - width)
                };
                painted.replace(Some((line.clone(), left)));
                (line, left, font, cursor)
            },
            move |bounds, (line, left, font, cursor), window, cx| {
                window.with_content_mask(Some(ContentMask { bounds }), |window| {
                    let height = (font * 1.3).min(bounds.size.height);
                    let top = bounds.center().y - height * 0.5;
                    let bar = |range: Range<usize>, y, height| {
                        let from = line.x_for_index(range.start);
                        let to = line.x_for_index(range.end);
                        let origin = point(left + from.min(to), y);
                        Bounds::new(origin, size((to - from).abs().max(cursor), height))
                    };
                    caret.set(Some(bar(selection.head..selection.head, top, height)));
                    if !whole {
                        let range = selection.range();
                        let ink = if range.is_empty() { TEXT } else { 0x284f79 };
                        window.paint_quad(fill(bar(range, top, height), rgb(ink)));
                    }
                    if let Some(marked) = marked {
                        let line = bar(marked, top + height - cursor, cursor);
                        window.paint_quad(fill(line, rgb(BLUE)));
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
        let register = register
            .border_color(rgb(BLUE))
            .when(whole, |s| s.bg(rgb(0x254874)).text_color(rgb(TEXT)))
            .child(line.flex_1().min_w_0().h_full());
        Self::select_register(register, entry, numeric, offset, cx)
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

    fn input(
        &self,
        target: Input,
        value: String,
        unit: &str,
        scale: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        self.input_token(target, value, None, unit, scale, cx)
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
        let numeric = matches!(target, Input::Number(_) | Input::Weight(..))
            || matches!(target, Input::Item(..)) && edit.is_some();
        let register = instruments::readout(scale)
            .flex_1()
            .text_color(rgb(instruments::IVORY))
            .px(u(VALUE_PAD))
            .when(numeric, |s| s.justify_end())
            .text_size(u(13.));
        if let Some(entry) = entry {
            let suffix = match &target {
                Input::Number(Field {
                    profile: Some(_), ..
                }) => unit,
                _ => "",
            };
            return self.editing_register(register, entry, numeric, suffix, scale, cx);
        }
        let empty_item = matches!(target, Input::Item(_, _, true)) && value == "null";
        let shown = match &target {
            _ if empty_item => "—".into(),
            Input::Item(..) if value.is_empty() => "\"\"".into(),
            _ => single_line(&value).into_owned(),
        };
        let register = register
            .when(empty_item, |s| s.text_color(rgb(0x597074)))
            .when(!numeric, |s| s.justify_center())
            .hover(|s| s.border_color(rgb(0x6085aa)))
            .cursor(if matches!(target, Input::Number(_)) {
                CursorStyle::ResizeLeftRight
            } else {
                CursorStyle::IBeam
            })
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .when(numeric, |s| s.text_right())
                    .child(shown),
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
        self.editable_register(register, target, edit.unwrap_or(value), false, cx)
    }

    fn editable_register(
        &self,
        register: Div,
        target: Input,
        text: String,
        defer_entry: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        claimed(register, cx).on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                let mut initial_number = None;
                let mut token = text.clone();
                if let Input::Number(field) = &target
                    && let Some(spec) = this.worker.snapshot.interfaces.get(&field.target.node)
                {
                    let initial = this
                        .worker
                        .scrub_readout(field)
                        .map(|r| r.value)
                        .or_else(|| field.value(&spec.config))
                        .unwrap_or_default();
                    if field.profile.is_none() {
                        token = exact_number(initial);
                    }
                    if field.profile.is_some() {
                        initial_number = Some(initial);
                        this.worker.start_scrub();
                    }
                    this.drag = Some(Drag::Control(Box::new(ControlDrag {
                        travel: this.cursor.begin(window, cx),
                        press: Instant::now(),
                        gesture: Gesture::Scrub {
                            field: field.clone(),
                            initial,
                            start: e.position.x,
                            click: defer_entry.then(|| token.clone()),
                        },
                        bounds: Bounds::new(e.position, size(px(1.), px(1.))),
                    })));
                }
                this.controls.entry = (!defer_entry).then(|| Entry {
                    press: Some(e.position.x),
                    ..Entry::new(target.clone(), initial_number, token)
                });
                cx.notify();
            }),
        )
    }

    fn slider(
        &self,
        field: Field,
        fraction: Option<f64>,
        editable: bool,
        scale: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let u = |n| px(n * scale);
        let slot = div()
            .rounded_full()
            .bg(instruments::ramp(0x0a1011, 0x444e50))
            .child(
                div()
                    .h_full()
                    .rounded_full()
                    .bg(rgb(instruments::MINT))
                    .w(gpui::relative(fraction.unwrap_or(0.) as f32)),
            );
        let track = div().flex_1().h(u(TRACK)).child(
            slot.absolute()
                .top(u(5.))
                .w_full()
                .h(u(8.))
                .border(u(0.8))
                .border_color(rgba(0x11171b9a)),
        );
        let cap = fraction.map(|fraction| {
            instruments::slider_cap(Axis::Horizontal, scale * 0.6, fraction, instruments::IVORY)
                .top_0()
        });
        if !editable {
            return track.children(cap);
        }
        drag_with_handle(
            track.cursor_pointer(),
            cap.map(|part| part.cursor_pointer()),
            Gesture::Slider(field),
            size(px(0.), px(0.)),
            cx,
        )
    }

    fn wheel(&self, target: Target, hsv: Hsv, cx: &mut Context<Self>) -> Div {
        let scale = self.camera.scale();
        let rim = px(picker::RIM * scale);
        row()
            .h(px(picker::WHEEL * scale))
            .flex_none()
            .gap(px(picker::GAP * scale))
            .child(drag_area(
                picker::wheel(hsv, scale),
                Gesture::Wheel(target.clone(), hsv.value),
                size(rim, rim),
                cx,
            ))
            .child(drag_area(
                picker::value(hsv, scale),
                Gesture::Brightness(target, hsv),
                size(px(0.), rim),
                cx,
            ))
    }

    fn color_editor(
        &self,
        card: CardData<'_>,
        control: &Control,
        alpha: Option<&AlphaBindings>,
        cx: &mut Context<Self>,
    ) -> Div {
        let scale = self.camera.scale();
        let display = card.display.unwrap();
        let key = Target::new(card.id, &control.binding);
        let sample = display.color_input(&key.key, &card.spec.config);
        let Some(color) = rgb_values(sample) else {
            return locked_field(instruments::readout(scale).justify_center().child("—"), cx);
        };
        let opacity = alpha.and_then(|_| sample.get(3)?.as_f64());
        let swatch = packed(color);
        let mut hsv = Hsv::from_rgb(color);
        if hsv.value == 0.
            && let Some(last) = self.controls.dark.get(&key)
        {
            hsv = *last;
        }
        column()
            .gap(px(picker::GAP * scale))
            .text_color(rgb(INK))
            .text_size(px(13. * scale))
            .child(self.wheel(key.clone(), hsv, cx))
            .child(picker::sample(
                swatch,
                opacity,
                alpha.is_some(),
                self.input(
                    Input::Hex(key, alpha.cloned()),
                    hex_color(swatch, opacity),
                    "",
                    scale,
                    cx,
                ),
                scale,
            ))
    }

    fn number_row(
        &self,
        field: Field,
        n: f64,
        control: &Control,
        layout: &WidgetLayout,
        cx: &mut Context<Self>,
    ) -> Div {
        let scale = self.camera.scale();
        let adjust = |sign: f64, cx: &mut Context<Self>| {
            let field = field.clone();
            step_button(
                scale,
                control.button_style(ButtonStyle::SECONDARY),
                if sign < 0. { "minus.svg" } else { "plus.svg" },
                move |this| {
                    if field.profile.is_some() {
                        this.worker
                            .edit_number(&field, json!({"kind":"step","direction":sign}));
                    } else {
                        this.worker
                            .set_number(&field, n + sign * field.step(), None);
                    }
                },
                cx,
            )
            .when(control.compact, |key| key.w(px(COMPACT_STEP * scale)))
        };
        let feedback = self.worker.scrub_readout(&field);
        let text = if let Some(readout) = feedback {
            readout.text.clone()
        } else if let FieldPart::Component(i) = field.part {
            number_at(&control.numbers, i, n)
        } else if let Some(text) = &control.formatted {
            text.clone()
        } else {
            exact_number(n)
        };
        let unit = feedback
            .map(|r| r.unit.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(&control.unit);
        let edit = feedback
            .and_then(|r| r.edit.clone())
            .or_else(|| control.edit_text.clone());
        let target = Input::Number(field.clone());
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
                    control_group(scale, [adjust(-1., cx), value, adjust(1., cx)])
                }
                None => self.editable_register(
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
        control_group(scale, [adjust(-1., cx), value, adjust(1., cx)])
    }

    fn weight_row(
        &self,
        target: Target,
        index: usize,
        weights: Arc<InputWeights>,
        labels: &[String],
        color: Option<u32>,
        cx: &mut Context<Self>,
    ) -> Div {
        let scale = self.camera.scale();
        let u = |n| px(n * scale);
        let share = weights.share(index);
        let track = instruments::fader(scale, share, color);
        let track = if share.is_some() && weights.editable() {
            drag_area(
                track.cursor(CursorStyle::ResizeLeftRight),
                Gesture::Weight(target, index, weights),
                size(u(instruments::FADER_END), px(0.)),
                cx,
            )
        } else {
            track
        };
        row().h(u(ROW)).flex_none().gap(u(8.)).child(track).child(
            instruments::readout(scale)
                .justify_end()
                .pr(u(5.))
                .w(u(46.))
                .text_size(u(12.))
                .child(labels.get(index).cloned().unwrap_or_else(|| "—".into())),
        )
    }

    fn rgb_row(
        &self,
        field: Field,
        i: usize,
        color: [f64; 3],
        text: String,
        cx: &mut Context<Self>,
    ) -> Div {
        let scale = self.camera.scale();
        let u = |n| px(n * scale);
        let track = drag_area(
            picker::fader(color[i], i, scale),
            Gesture::Slider(field.clone()),
            size(u(picker::END), u(0.)),
            cx,
        );
        let input = self.input(Input::Number(field), text, "", scale, cx);
        row()
            .h(u(picker::CHANNEL_HEIGHT))
            .gap(u(6.))
            .child(
                label(["R", "G", "B"][i])
                    .text_center()
                    .w(u(15.))
                    .text_color(rgb(AXES[i])),
            )
            .child(track)
            .child(row().w(u(picker::REGISTER)).child(input))
    }

    fn length_row(
        &self,
        target: Target,
        count: usize,
        control: &Control,
        cx: &mut Context<Self>,
    ) -> Div {
        let u = |n| px(n * self.camera.scale());
        let (min, max, fill) = if control.resizable {
            let zero = 0_f64.clamp(
                control.min.unwrap_or(f64::MIN),
                control.max.unwrap_or(f64::MAX),
            );
            (0, u32::MAX as usize, Some(zero))
        } else {
            (
                control.min.unwrap_or_default() as usize,
                control.max.unwrap_or(u32::MAX as f64) as usize,
                None,
            )
        };
        let resize = |grow: bool, cx: &mut Context<Self>| {
            let Target { node: id, key } = target.clone();
            step_button(
                self.camera.scale(),
                control.button_style(ButtonStyle::SECONDARY),
                if grow { "plus.svg" } else { "minus.svg" },
                move |this| {
                    let current = &this.worker.snapshot.interfaces[&id].config[&key];
                    let Some(next) = resized(current, grow, min, max, fill) else {
                        return;
                    };
                    this.worker.set_field(&id, &key, next);
                    this.relayout();
                },
                cx,
            )
            .when(control.compact, |key| key.w(u(COMPACT_STEP)))
        };
        control_group(
            self.camera.scale(),
            [
                resize(false, cx),
                instruments::readout(self.camera.scale())
                    .flex_1()
                    .justify_center()
                    .child(label(count.to_string()).text_size(u(13.))),
                resize(true, cx),
            ],
        )
    }
}

fn resized(value: &Value, grow: bool, min: usize, max: usize, fill: Option<f64>) -> Option<Value> {
    let items = value.as_array()?;
    if (grow && items.len() >= max) || (!grow && items.len() <= min) {
        return None;
    }
    let mut next = items.clone();
    if grow {
        next.push(fill.map_or_else(|| json!(items.len()), Value::from));
    } else {
        next.pop();
    }
    Some(Value::Array(next))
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
            .border_color(rgb(0x41546a))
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

fn item_text(value: &Value, nullable: bool) -> String {
    match value.as_str() {
        Some("null" | "—") if nullable => value.to_string(),
        Some(text) => text.to_owned(),
        None => value.to_string(),
    }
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

fn exact_number(value: f64) -> String {
    format!("{value:?}").trim_end_matches(".0").to_owned()
}

fn number_at(numbers: &[String], i: usize, value: f64) -> String {
    numbers
        .get(i)
        .cloned()
        .unwrap_or_else(|| exact_number(value))
}

impl Editor {
    pub(super) fn body(
        &self,
        card: CardData<'_>,
        definition: &catalog::NodeKind,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(display) = card.display else {
            return div();
        };
        let scale = self.camera.scale();
        let mut body = div().absolute().inset_0();
        for (prefix, group) in &card.spec.variadic {
            if card.layout.placed.contains(prefix) {
                continue;
            }
            let weights = group.weights.as_ref().map(|key| {
                let weights = InputWeights::variadic(
                    display.driven.get(key).unwrap_or(&card.spec.config[key]),
                    &group.members,
                    &display.active,
                );
                (Target::new(card.id, key), Arc::new(weights))
            });
            for (i, name) in group.members.iter().enumerate() {
                let index = card.spec.inputs.get_index_of(name).unwrap();
                let center = card.layout.ports.offset(true, index);
                let item = if group.pinned.get(name) == Some(&gemma::PinnedInput::Open) {
                    row().child(
                        label("Drop a cable here")
                            .text_color(rgb(LEGEND))
                            .text_size(px(12. * scale)),
                    )
                } else if let Some((target, weights)) = &weights {
                    self.weight_row(
                        target.clone(),
                        i,
                        weights.clone(),
                        display
                            .shares
                            .get(&target.key)
                            .map(Vec::as_slice)
                            .unwrap_or_default(),
                        display.input.get(name).and_then(rgb_values).map(packed),
                        cx,
                    )
                    .when(display.driven.contains_key(&target.key), |s| {
                        locked_field(s.opacity(0.75), cx)
                    })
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
                    self.widget(card, definition, widget, layout, &format!("{spot}.{i}"), cx)
                }),
        )
    }

    fn blank(
        &self,
        card: CardData<'_>,
        definition: &catalog::NodeKind,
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
            Row { children, .. } | Column { children, .. } | Grid { children, .. } => area
                .children(children.iter().zip(&layout.children).enumerate().map(
                    |(i, (child, rect))| {
                        let path = format!("{path}.{i}");
                        self.blank(card, definition, child.content(), rect, &path, cx)
                    },
                )),
            Text { .. } | Details { .. } => self.widget(card, definition, widget, layout, path, cx),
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
        definition: &catalog::NodeKind,
        widget: &Widget,
        layout: &WidgetLayout,
        path: &str,
        cx: &mut Context<Self>,
    ) -> Div {
        use Widget::*;
        if widget.unused(card.spec) {
            return self.blank(card, definition, widget.content(), layout, path, cx);
        }
        let display = card.display.expect("widget has a display");
        let scale = self.camera.scale();
        let u = |n| px(n * scale);
        let config = &card.spec.config;
        let bounds = layout.bounds;
        let stack = || column().gap(u(GAP));
        let bound = |c: &Control| display.effective(&c.binding, config);
        let driven = widget.binding().and_then(|key| display.driven.get(key));
        let target = |c: &Control| Target::new(card.id, &c.binding);
        let surface = || {
            div()
                .rounded(u(DISPLAY_RADIUS))
                .bg(rgb(0x14181f))
                .text_color(rgb(TEXT))
                .overflow_hidden()
        };
        let swatch = |value: &Value, show_hex: bool, face: &Option<Arc<Drawing>>| {
            if let Some(drawing) = face {
                return drawn_face(drawing);
            }
            surface()
                .flex()
                .items_center()
                .px(u(12.))
                .h(u(SWATCH))
                .flex_none()
                .when_some(rgb_values(value), |s, channels| {
                    let color = packed(channels);
                    s.bg(rgb(color)).when(show_hex, |s| {
                        s.child(
                            label(format!("#{color:06X}"))
                                .text_size(u(14.))
                                .text_color(rgb(contrast_ink(color))),
                        )
                    })
                })
        };
        let content = match widget {
            Ports { widget, .. } => {
                return self.widget(card, definition, widget, layout, path, cx);
            }
            Surface(s) => super::surface::content(
                card.id,
                display,
                &s.root,
                layout.key_rows.as_deref(),
                path,
                scale,
                cx,
            ),
            Row { children, .. } | Column { children, .. } | Grid { children, .. } => div()
                .relative()
                .children(children.iter().zip(&layout.children).enumerate().map(
                    |(i, (child, rect))| {
                        self.widget(card, definition, child, rect, &format!("{path}.{i}"), cx)
                    },
                )),
            Weight {
                formatted,
                binding,
                name,
                wired,
                ..
            } => {
                let amount = if *wired {
                    display
                        .driven
                        .get(binding)
                        .and_then(|values| values.get(name))
                        .and_then(Value::as_f64)
                } else {
                    Some(
                        config[binding]
                            .get(name)
                            .and_then(Value::as_f64)
                            .unwrap_or(1.),
                    )
                };
                let text = formatted
                    .clone()
                    .or_else(|| amount.map(exact_number))
                    .unwrap_or_else(|| "—".into());
                if *wired {
                    numeric_register(text, "", scale)
                } else {
                    self.input_token(
                        Input::Weight(Target::new(card.id, binding), name.clone()),
                        text,
                        amount.map(exact_number),
                        "",
                        scale,
                        cx,
                    )
                }
            }
            Item {
                formatted,
                nullable,
                binding,
                index,
                ..
            } => {
                let list = display.effective(binding, config);
                let text = item_text(list.pointer(index).unwrap_or(&Value::Null), *nullable);
                if driven.is_some() {
                    match formatted {
                        Some(number) => numeric_register(number.clone(), "", scale),
                        None => {
                            let (text, empty) = readout_text(Some(&text));
                            register(text, empty, scale)
                        }
                    }
                } else {
                    self.input_token(
                        Input::Item(Target::new(card.id, binding), index.clone(), *nullable),
                        formatted.clone().unwrap_or_else(|| text.clone()),
                        formatted.as_ref().map(|_| text),
                        "",
                        scale,
                        cx,
                    )
                }
            }
            Length(c) => self.length_row(target(c), bound(c).as_array().map_or(0, Vec::len), c, cx),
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
            Channel {
                formatted,
                key,
                index,
                rgb: color,
                editable,
                step,
                ..
            } => {
                let locked = !editable || display.channel_locked(key, *index);
                let value = if *editable && *color {
                    display.color_input(key, config)
                } else if *editable {
                    display.effective(key, config)
                } else {
                    display
                        .output
                        .get(key)
                        .or_else(|| display.input.get(key))
                        .unwrap_or(&Value::Null)
                };
                let text = value
                    .get(*index)
                    .and_then(Value::as_f64)
                    .map(|n| formatted.clone().unwrap_or_else(|| exact_number(n)))
                    .unwrap_or_else(|| "—".into());
                let control = Control {
                    binding: key.clone(),
                    min: color.then_some(0.),
                    max: color.then_some(1.),
                    step: *step,
                    ..Default::default()
                };
                let field = Field::new(card.id, &control, false, FieldPart::Component(*index));
                if *editable
                    && *color
                    && let Some(channels) = rgb_values(value)
                {
                    let row = self.rgb_row(field, *index, channels, text, cx);
                    if locked {
                        locked_field(row.relative().opacity(0.65), cx)
                    } else {
                        row
                    }
                } else if locked {
                    numeric_register(text, "", scale)
                } else {
                    self.input(Input::Number(field), text, "", scale, cx)
                }
            }
            Details {
                children,
                id,
                label,
                components,
            } => {
                let key = details_target(card.id, id, label);
                let held = *components && self.patched(card.id, children);
                let tray = layout.tray.unwrap_or_default();
                let lip = tray.lip();
                let name = layout.short_label.as_ref().or(label.as_ref()).cloned();
                let bar = instruments::pull_bar(
                    name.unwrap_or_else(|| "Details".into()),
                    held,
                    self.controls.expanded.contains(&key),
                    scale,
                );
                let parked = if tray.open == 0. {
                    layout.folded.as_slice()
                } else {
                    &[]
                };
                let strip = column()
                    .absolute()
                    .left_0()
                    .right_0()
                    .top(lip * scale)
                    .child(bar)
                    .children(parked.iter().skip(1).map(|ports| {
                        let caption = |s: &Option<String>| {
                            super::label(s.as_deref().unwrap_or_default())
                                .text_color(rgb(LEGEND))
                                .text_size(u(11.))
                                .min_w_0()
                                .truncate()
                        };
                        row()
                            .h(u(CONTROL_HEIGHT))
                            .gap(u(6.))
                            .justify_between()
                            .child(caption(&ports.input))
                            .child(caption(&ports.output))
                    }));
                let strip = if held {
                    strip.cursor(CursorStyle::OperationNotAllowed)
                } else {
                    claimed(strip, cx).cursor_pointer().on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.toggle_section(key.clone());
                            cx.notify();
                        }),
                    )
                };
                let rows = (lip > px(0.)).then(|| {
                    div()
                        .absolute()
                        .left(u(-6.))
                        .right(u(-6.))
                        .top(u(-SEAM))
                        .h(lip * scale)
                        .overflow_hidden()
                        .child(
                            div()
                                .absolute()
                                .left(u(6.))
                                .right(u(6.))
                                .top(u(SEAM))
                                .children(children.iter().zip(&layout.children).enumerate().map(
                                    |(i, (child, rect))| {
                                        let path = format!("{path}.{i}");
                                        self.widget(card, definition, child, rect, &path, cx)
                                    },
                                )),
                        )
                });
                div()
                    .relative()
                    .when(path.contains('.'), |s| {
                        s.child(instruments::recess(lip, scale))
                    })
                    .children(rows)
                    .child(strip)
            }
            TextEditor {
                binding,
                label,
                language,
                page,
                ..
            } => self.text_field(
                Target::new(card.id, binding),
                label.as_deref().or_else(|| {
                    let redundant =
                        !language.code() && binding.eq_ignore_ascii_case(&definition.metadata.name);
                    (!redundant).then_some(binding.as_str())
                }),
                display.effective(binding, config).as_str(),
                *language,
                page,
                cx,
            ),
            Text { text, legend: true } => row().justify_center().child(
                field_name(layout.short_label.as_deref().unwrap_or(text), scale)
                    .min_w_0()
                    .truncate(),
            ),
            Text { text, .. } => row().child(div().truncate().child(text.clone())),
            AngleEditor(c) => {
                let field = Field::new(card.id, c, false, FieldPart::Angle);
                let degrees = direction_angle(bound(c)).map(|angle| {
                    let degrees = angle.to_degrees().rem_euclid(360.);
                    let hundredths = (degrees * 100.).round() as u32 % 36_000;
                    c.formatted
                        .clone()
                        .unwrap_or_else(|| exact_number(f64::from(hundredths) / 100.))
                });
                let unit = if degrees.is_some() { "°" } else { "" };
                self.input(
                    Input::Number(field),
                    degrees.unwrap_or_else(|| "—".into()),
                    unit,
                    scale,
                    cx,
                )
            }
            Color {
                source,
                hide_hex,
                face,
            } => swatch(source.read(display, config), !hide_hex, face),
            Vector {
                source,
                numbers,
                compact: true,
                large: true,
                label,
            } => {
                let number = source
                    .read(display, config)
                    .as_f64()
                    .map(|value| number_at(numbers, 0, value))
                    .unwrap_or_else(|| "—".into());
                let width = f32::from(bounds.size.width) - 8.;
                let font_size = (width / (0.63 * 9.)).clamp(11., 27.);
                surface()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .when_some(label.as_ref(), |s, name| {
                        s.child(muted(name).text_size(u(13.)))
                    })
                    .child(
                        div()
                            .w_full()
                            .px(u(4.))
                            .text_right()
                            .truncate()
                            .text_size(u(font_size))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(definition.metadata.accent))
                            .child(number),
                    )
            }
            Vector {
                source,
                numbers,
                compact: true,
                large: false,
                label,
            } => {
                let values = samples(source.read(display, config));
                row()
                    .gap(u(6.))
                    .text_size(u(12.))
                    .when_some(label.as_ref(), |s, name| {
                        s.child(muted(name).text_size(u(12.)))
                    })
                    .when(values.is_empty(), |s| s.child(muted("—").text_size(u(12.))))
                    .children(values.iter().take(6).enumerate().map(|(i, &v)| {
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_right()
                            .child(number_at(numbers, i, v))
                    }))
                    .when(values.len() > 6, |s| s.child("…"))
            }
            Vector {
                source, numbers, ..
            } => vector_bars(source.read(display, config), numbers, scale),
            Weights {
                binding,
                inputs,
                labels,
            } => {
                let target = Target::new(card.id, binding);
                let weights = Arc::new(InputWeights::new(
                    display.effective(binding, config),
                    inputs,
                    &display.active,
                ));
                column().children(
                    (0..inputs.len()).map(|i| {
                        self.weight_row(target.clone(), i, weights.clone(), labels, None, cx)
                    }),
                )
            }
            Svg(face) => div().child(image(&face.texture).size_full()),
            ColorEditor { control, alpha } => self.color_editor(card, control, alpha.as_ref(), cx),
            VectorEditor { control: c, .. } => {
                let values = bound(c).as_array().map(Vec::as_slice).unwrap_or_default();
                let mut fields = stack();
                if c.resizable {
                    let name = field_name(
                        layout
                            .short_label
                            .as_deref()
                            .or(c.label.as_deref())
                            .unwrap_or("Length"),
                        scale,
                    );
                    let value = self.length_row(target(c), values.len(), c, cx);
                    fields =
                        fields.child(field_row(layout, name, value, px(CONTROL_HEIGHT), scale));
                }
                for (i, n) in values.iter().enumerate() {
                    let axis = field_name(&component_name(i), scale)
                        .text_color(rgb(*AXES.get(i).unwrap_or(&LEGEND)));
                    let value = self.number_row(
                        Field::new(card.id, c, false, FieldPart::Component(i)),
                        n.as_f64().unwrap_or_default(),
                        c,
                        layout,
                        cx,
                    );
                    let item = field_row(layout, axis, value, px(CONTROL_HEIGHT), scale);
                    fields = fields.child(if display.channel_locked(&c.binding, i) {
                        locked_field(item.relative().opacity(0.7), cx)
                    } else {
                        item
                    });
                }
                fields
            }
            Number(c) | Integer(c) | Slider(c) if driven.is_some() => {
                let n = bound(c);
                let text = if let Some(text) = &c.formatted {
                    text.clone()
                } else if let Some(bit) = n.as_bool() {
                    if bit { "True · 1" } else { "False · 0" }.to_owned()
                } else {
                    n.as_f64().map_or_else(|| "—".to_owned(), exact_number)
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
            Number(c) | Slider(c) | Integer(c) => {
                let integer = matches!(widget, Integer(_));
                let n = bound(c).pointer(&c.path).and_then(Value::as_f64);
                let n = n.unwrap_or_default();
                let field = Field::new(card.id, c, integer, FieldPart::Scalar);
                if let Some(options) = layout.integer_keys.clone() {
                    control_group(
                        scale,
                        options.map(|v| {
                            choice(
                                target(c),
                                v.to_string(),
                                json!(v),
                                c.choice_style(n == v as f64),
                                scale,
                                cx,
                            )
                            .pl_0()
                            .justify_center()
                        }),
                    )
                } else {
                    self.number_row(field, n, c, layout, cx)
                }
            }
        };
        let label = field_label(widget).or(matches!(widget, Slider(_)).then_some(""));
        let content = if let Some(label) = label {
            let mut name = field_name(layout.caption.as_deref().unwrap_or(label), scale);
            if let Channel { index, .. } = widget {
                name = name.text_color(rgb(*AXES.get(*index).unwrap_or(&LEGEND)));
            }
            let (content, height) = if let Surface(s) = widget {
                let size = layout.surface_bounds(Pos::default(), s).size;
                (
                    content.w(size.width * scale).h_full().flex_none(),
                    size.height,
                )
            } else {
                (content, px(CONTROL_HEIGHT))
            };
            let field = field_row(layout, name, content, height, scale);
            let controls = stack().child(field);
            if let Slider(c) = widget {
                let field = Field::new(card.id, c, false, FieldPart::Scalar);
                let fraction = field.range().and_then(|(min, max)| {
                    bound(c)
                        .as_f64()
                        .map(|n| ((n - min) / (max - min)).clamp(0., 1.))
                });
                controls.child(row().px(u(6.)).child(self.slider(
                    field,
                    fraction,
                    driven.is_none(),
                    scale,
                    cx,
                )))
            } else {
                controls
            }
        } else {
            content
        };
        let interactive = !matches!(widget,Surface(s) if !s.root.interactive())
            && !matches!(
                widget,
                Row { .. }
                    | Column { .. }
                    | Grid { .. }
                    | Text { .. }
                    | Readout { .. }
                    | LabelValue { .. }
                    | Color { .. }
                    | Vector { .. }
                    | Svg(_)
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
                Text { text, legend: true } => Some(text.as_str()),
                Details { label, .. } => label.as_deref(),
                VectorEditor { control, .. } => control.label.as_deref(),
                _ => field_label(widget),
            })
        {
            let width = layout.label_width.unwrap_or(bounds.size.width);
            let area = div()
                .absolute()
                .top(layout.tray.unwrap_or_default().lip() * scale)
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
                    | ColorEditor { .. }
                    | TextEditor {
                        page: Page { sheet: true, .. },
                        language: Language::Text,
                        ..
                    }
                    | Integer(_)
                    | Number(_)
                    | Slider(_)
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

fn choice(
    target: Target,
    name: String,
    value: Value,
    style: ButtonStyle,
    scale: f32,
    cx: &mut Context<Editor>,
) -> Div {
    style
        .apply(choice_area(target, value, cx))
        .h(px(CONTROL_HEIGHT * scale))
        .pl(px(8. * scale))
        .rounded(px(CONTROL_RADIUS * scale))
        .font_weight(FontWeight::MEDIUM)
        .child(div().truncate().child(name))
}

fn choice_area(target: Target, value: Value, cx: &mut Context<Editor>) -> Div {
    let area = row().flex_1().min_w_0().cursor_pointer();
    claimed(area, cx).on_mouse_down(
        MouseButton::Left,
        cx.listener(move |this, _, _, cx| {
            this.worker
                .set_field(&target.node, &target.key, value.clone());
            cx.notify();
        }),
    )
}

fn luminance(color: u32) -> f32 {
    let [_, r, g, b] = color.to_be_bytes();
    let [r, g, b] = [r, g, b].map(|channel| {
        let v = channel as f32 / 255.;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn contrast_ink(color: u32) -> u32 {
    if luminance(color) > 0.179 {
        0
    } else {
        0xffffff
    }
}

fn samples(value: &Value) -> Vec<f64> {
    if let Some(n) = value.as_f64() {
        return vec![n];
    }
    value
        .as_array()
        .into_iter()
        .flatten()
        .take(128)
        .filter_map(Value::as_f64)
        .collect()
}

fn vector_bars(value: &Value, numbers: &[String], scale: f32) -> Div {
    let u = |n| px(n * scale);
    let values = samples(value);
    let max = values.iter().map(|v| v.abs()).fold(1., f64::max);
    let signed = values.iter().any(|v| *v < 0.);
    let mut bars = row()
        .gap(u(6.))
        .rounded(u(DISPLAY_RADIUS))
        .px(u(9.))
        .bg(rgb(0x14181f))
        .overflow_hidden();
    for (i, &v) in values.iter().take(6).enumerate() {
        let amount = (v.abs() / max) as f32;
        let height = if signed { 22. } else { 44. };
        let zero = if signed { 22. } else { 44. };
        let y = if v < 0. { zero } else { zero - height * amount };
        bars = bars.child(
            column()
                .gap(u(4.))
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .relative()
                        .w_full()
                        .h(u(44.))
                        .rounded(u(DETAIL_RADIUS))
                        .bg(rgb(0x242a35))
                        .child(
                            div()
                                .absolute()
                                .w_full()
                                .top(u(y))
                                .h(u(amount * height))
                                .rounded(u(DETAIL_RADIUS.min(amount * height * 0.5)))
                                .bg(rgb(if v < 0. { 0xe79385 } else { 0x80b7ec })),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .truncate()
                        .text_right()
                        .text_size(u(11.))
                        .child(number_at(numbers, i, v)),
                ),
        );
    }
    if values.len() > 6 {
        bars = bars.child("…");
    }
    bars
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn precise_number_fields_round_trip() {
        for n in [1e-200, 9007199254740991., 1.2345678901234567e200, f64::MAX] {
            assert_eq!(exact_number(n).parse::<f64>().unwrap(), n);
        }
        assert_eq!(exact_number(8.), "8");
    }

    #[test]
    fn empty_registers_are_quiet_but_a_literal_null_string_is_a_reading() {
        assert_eq!(item_text(&Value::Null, true), "null");
        assert_eq!(item_text(&json!("null"), true), r#""null""#);
        assert_eq!(item_text(&json!("—"), true), r#""—""#);
        assert_eq!(item_text(&json!("null"), false), "null");
        for reading in [None, Some("null")] {
            assert_eq!(readout_text(reading), ("—".to_owned(), true));
        }
        for reading in ["0", "false", r#""null""#, "[null, 0]"] {
            assert_eq!(readout_text(Some(reading)), (reading.to_owned(), false));
        }
    }

    #[test]
    fn list_bounds_do_not_select_the_next_value() {
        let list = json!(["a", "b"]);
        assert_eq!(resized(&list, false, 2, 4, None), None);
        assert_eq!(resized(&list, true, 0, 2, None), None);
        for min in [0, 2] {
            assert_eq!(
                resized(&list, true, min, 4, None),
                Some(json!(["a", "b", 2]))
            );
        }
        assert_eq!(
            resized(&json!([4]), true, 0, 4, Some(-1.)),
            Some(json!([4, -1.]))
        );
    }

    #[test]
    fn button_labels_remain_readable_at_rest_and_on_hover() {
        let check = |style: ButtonStyle| {
            assert_ne!(style.fill, style.hover);
            let ink = luminance(style.ink);
            for color in [style.fill, style.hover] {
                let bg = luminance(color);
                let contrast = (ink.max(bg) + 0.05) / (ink.min(bg) + 0.05);
                assert!(contrast >= 4.5, "{color:06x} contrast {contrast}");
            }
        };
        for style in [
            ButtonStyle::PRIMARY,
            ButtonStyle::SECONDARY,
            ButtonStyle::IDLE,
        ] {
            check(style);
        }
        for fill in (0..=255)
            .map(|c| c * 0x010101)
            .chain([0xff0000, 0x00ff00, 0x0000ff, 0x633582, 0xfdb675])
        {
            let control = Control {
                color: Some(ButtonColor::Custom(fill)),
                ..Default::default()
            };
            let selected = control.choice_style(true);
            assert_eq!(selected.fill, fill);
            check(selected);
        }
    }
}
