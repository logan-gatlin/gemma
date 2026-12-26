use super::palette::ORANGE;
use super::writing::Writing;
use super::*;
use crate::editor::controls::{
    ControlDrag, Entry, Field, Gesture, Input, Laid, Move, Sweep, Target,
};
use crate::editor::digits::Digits;
use crate::editor::display::{Widget, legible};
use crate::editor::layout::WidgetLayout;
use crate::editor::pull::{Draw, Flick, Scrub};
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
            gesture: gesture.clone(),
            bounds,
        };
        match &mut drag.gesture {
            Gesture::Scrub { scrub, .. } => {
                *scrub = Scrub::at(e.position);
                drag.travel = this.cursor.begin(window, cx);
            }
            Gesture::Flick { flick, .. } => *flick = Flick::at(e.position),
            _ => this.update_control(&mut drag, e.position, e.modifiers.shift),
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
                    .is_some_and(|entry| entry.dial().is_some())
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
                let plain = busy || this.authoring.editing() || this.panel_up();
                if plain || window.default_prevented() {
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
                        gesture: Gesture::Draw {
                            field: field.clone(),
                            draw: Draw::at(e.position),
                            text: text.clone(),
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

pub(super) fn locked(element: Div) -> Div {
    element
        .cursor(CursorStyle::OperationNotAllowed)
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
}

impl Editor {
    pub(super) fn body(&self, card: CardData<'_>, cx: &mut Context<Self>) -> Div {
        let Some(display) = card.display else {
            return div();
        };
        let spot = card.pick.is_none().then(|| self.spot(card.id));
        let spot = spot.unwrap_or_default();
        div()
            .absolute()
            .inset_0()
            .children(
                display
                    .widgets
                    .iter()
                    .zip(&card.layout.widgets)
                    .enumerate()
                    .filter_map(|(i, (widget, layout))| {
                        self.widget(card, widget, layout, &format!("{spot}.{i}"), cx)
                    }),
            )
            .when(card.pick.is_none_or(Pick::last), |s| {
                s.children(self.chosen_marks(card))
            })
    }

    fn blank(&self, card: CardData<'_>, widget: &Widget, layout: &WidgetLayout) -> Div {
        use Widget::*;
        let scale = card.scale;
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
                let word = key.map(|key| {
                    widget
                        .label()
                        .map_or_else(|| words::capital(key), str::to_owned)
                });
                area.child(instruments::blank(word, scale))
            }
        }
    }

    pub(super) fn widget(
        &self,
        card: CardData<'_>,
        widget: &Widget,
        layout: &WidgetLayout,
        path: &str,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        use Widget::*;
        let unused = widget.unused(card.spec);
        let whole = unused || matches!(widget, Surface(_) | TextEditor { .. });
        if whole && card.pick.is_some_and(|pick| !pick.takes()) {
            return None;
        }
        if unused {
            return Some(self.blank(card, widget.content(), layout));
        }
        let display = card.display.expect("widget has a display");
        let scale = card.scale;
        let bounds = Bounds::new(
            layout.bounds.origin * scale,
            layout.bounds.size.map(|n| n * scale),
        );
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
                sign: card.sign.cloned().or_else(|| self.sign(card.id, card.spec)),
                controls: Some(&self.controls),
                frame: Default::default(),
            }
            .root(&s.root, path, cx),
            Row { children, .. } | Column { children, .. } => div().relative().children(
                children
                    .iter()
                    .zip(&layout.children)
                    .enumerate()
                    .filter_map(|(i, (child, rect))| {
                        self.widget(card, child, rect, &format!("{path}.{i}"), cx)
                    }),
            ),
            TextEditor { binding, .. } if display.driven.contains_key(binding) => {
                let text = display.driven[binding].as_str().unwrap_or("—").to_owned();
                let print = instruments::readout(scale).items_start().p(px(8. * scale));
                locked(print.child(div().flex_1().min_w_0().child(text)))
            }
            TextEditor {
                binding,
                label,
                language,
                page,
                ..
            } => self.text_field(
                (Target::new(card.id, binding), scale),
                label.as_deref(),
                (
                    card.spec.written(binding).and_then(|value| value.as_str()),
                    card.spec.refused.get(binding),
                ),
                *language,
                page,
                cx,
            ),
        };
        let element = super::cards::place(column(), bounds).child(content.size_full().flex_none());
        let interactive = match widget {
            Surface(s) => s.root.interactive(),
            Row { .. } | Column { .. } => false,
            _ => true,
        };
        if !interactive {
            return Some(element);
        }
        let id = card.id.to_string();
        let element = element.on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                if !this.panel_up() {
                    this.selected_wire = None;
                    let card = this.holder(&id).to_owned();
                    this.select_card(&card, e.modifiers.shift);
                    cx.notify();
                }
            }),
        );
        Some(element)
    }
}
