use super::palette::ORANGE;
use super::surface::Tree;
use super::writing::Writing;
use super::*;
use crate::editor::controls::{ControlDrag, Entry, Field, Gesture, Laid, Move, Sweep, Target};
use crate::editor::digits::Digits;
use crate::editor::display::{CodeError, Display, LongText, Surface, legible};
use crate::editor::hand::Grasp;
use crate::editor::pull::{Draw, Scrub};
use crate::editor::surface::Area;
use gpui::ContentMask;
use std::{cell::Cell, ops::Range, rc::Rc};
use unicode_segmentation::UnicodeSegmentation;

gpui::actions!(gemma, [NextField, PreviousField]);
pub(super) const TYPING_CONTEXT: &str = "GemmaTyping";
const BEYOND: f32 = 60.;

pub(super) fn draggable(
    element: Div,
    gesture: Gesture,
    area: Option<&Area>,
    pressed: Option<Grasp>,
    scale: f32,
    cx: &mut Context<Editor>,
) -> Div {
    if printing() {
        return element;
    }
    let button = gesture.button().unwrap_or(MouseButton::Left);
    let rect = Rc::new(Cell::new(Bounds::default()));
    let layout = rect.clone();
    let place = canvas(move |bounds, _, _| layout.set(bounds), |_, _, _, _| {}).absolute();
    let place = match area {
        Some(area) => place
            .left(px(-area.at()[0] * scale))
            .top(px(-area.at()[1] * scale))
            .w(px(area.size[0] * scale))
            .h(px(area.size[1] * scale)),
        None => place.inset_0(),
    };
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
        if this.aimed.is(&gesture.target().node) {
            this.aimed.pressed = pressed.clone();
        }
        window.prevent_default();
        if let Gesture::Slide { field, .. } = &gesture
            && this.press_slide(field, e.click_count == 2)
        {
            cx.notify();
            return;
        }
        let mut drag = ControlDrag {
            travel: Default::default(),
            shown: Default::default(),
            gesture: gesture.clone(),
            last: (e.position, e.modifiers.shift),
            bounds,
        };
        let held = drag.gesture.button().is_none();
        if held {
            this.worker.begin_drag(&drag.gesture.target().node);
        }
        let turns = held && this.turn_of(drag.gesture.target()).is_some();
        let hold =
            (turns && settings::wrap_pointer()).then(|| this.cursor.hold(e.position, window, cx));
        let hold = hold.flatten();
        if hold.is_some() {
            this.feel(window, cx);
        }
        if let Gesture::Scrub { scrub, .. } = &mut drag.gesture {
            *scrub = Scrub::at(e.position);
            drag.travel = hold.unwrap_or_else(|| this.sets_out(window, cx));
        } else {
            drag.travel = hold.unwrap_or_default();
            this.update_control(&mut drag, e.position, e.modifiers.shift);
        }
        if held {
            this.drag = Some(Drag::Control(Box::new(drag)));
        }
        cx.notify();
    };
    element
        .child(place)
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
    fn sets_out(&mut self, window: &Window, cx: &gpui::App) -> wrap::Travel {
        if settings::wrap_pointer() {
            self.cursor.begin(window, cx)
        } else {
            Default::default()
        }
    }

    pub(super) fn typing_shortcuts(surface: Div, cx: &Context<Self>) -> Div {
        surface
            .key_context(TYPING_CONTEXT)
            .on_action(cx.listener(|this, _: &NextField, _, cx| {
                this.move_entry(Move::Next, cx);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &PreviousField, _, cx| {
                this.move_entry(Move::Previous, cx);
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

    pub(super) fn sweep_entry(&mut self, e: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(entry) = &mut self.controls.entry else {
            return;
        };
        if !e.dragging() {
            entry.sweep = None;
        } else if entry.sweep(e.position) {
            cx.notify();
        }
    }

    pub(super) fn follow_sweep(&mut self, window: &Window, cx: &mut Context<Self>) {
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
                    let at = window.mouse_position();
                    if let Some(leaf) = &entry.leaf {
                        let turns = leaf.borrow_mut().drag_scroll(at, &entry.buffer, window);
                        if turns {
                            entry.sweep(at);
                            cx.notify();
                        }
                        return Some(());
                    }
                    let field = entry.laid.borrow().as_ref()?.field;
                    let x = at.x;
                    let near = x.clamp(field.left() - px(BEYOND), field.right() + px(BEYOND));
                    let beyond = x < field.left() || x > field.right();
                    if beyond && entry.sweep(point(near, at.y)) {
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

    pub(super) fn select_register(register: Div, entry: &Entry, cx: &mut Context<Self>) -> Div {
        let target = entry.target.clone();
        let active = move |entry: &Entry| entry.target == target;
        let (left, right) = (active.clone(), active.clone());
        register
            .cursor(CursorStyle::IBeam)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                    if let Some(entry) = this.controls.entry.as_mut().filter(|e| left(e)) {
                        entry.press(e.position, e.click_count, e.modifiers.shift);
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
                        if let Some(at) = entry.place(e.position, false) {
                            entry.buffer.point(at);
                        }
                        this.open_writing(Writing::Entry, e.position, window, cx);
                    }
                    cx.stop_propagation();
                }),
            )
            .on_scroll(cx.listener(|this, e: &ScrollEvent, _, cx| {
                if let Some(entry) = &this.controls.entry
                    && let Some(leaf) = &entry.leaf
                    && leaf.borrow().overflows(&entry.buffer)
                {
                    leaf.borrow_mut().wheel(e);
                    cx.stop_propagation();
                    cx.notify();
                }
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
                let plain = busy || this.authoring.editing();
                if plain || window.default_prevented() {
                    return;
                }
                cx.stop_propagation();
                let (field, text) = whole.clone();
                this.controls.entry = Some(this.entry_of(field, text));
                this.open_writing(Writing::Entry, e.position, window, cx);
            }),
        );
        element.on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                if window.default_prevented() {
                    return;
                }
                let numeric = field.dial_rules().is_some();
                if numeric {
                    this.worker.begin_drag(&field.target.node);
                    this.drag = Some(Drag::Control(Box::new(ControlDrag {
                        shown: Default::default(),
                        last: (e.position, e.modifiers.shift),
                        travel: this.sets_out(window, cx),
                        gesture: Gesture::Draw {
                            field: field.clone(),
                            draw: Draw::at(e.position),
                            text: text.clone(),
                        },
                        bounds: rect.get(),
                    })));
                }
                this.controls.entry = (!numeric).then(|| Entry {
                    sweep: Some(Sweep::new(None, e.position, 1)),
                    ..this.entry_of(field.clone(), text.clone())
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
        let spot = if card.pick.is_none() {
            self.spot(card.id)
        } else {
            String::new()
        };
        let path = format!("{spot}.0");
        let mut tree = self.tree(card, display);
        tree.base = path.len();
        let mut parts = vec![];
        let mut places = card.layout.pieces.iter();
        if let Some(face) = display.card.as_ref().and_then(|card| card.face.as_ref()) {
            face.parts("~", &mut |part, place| {
                let bounds = places.next();
                if card.pick.is_none_or(Pick::takes)
                    && let Some(bounds) = bounds
                {
                    let part = tree.root(part, &format!("{path}{place}"), cx);
                    parts.push(super::cards::place(part, scaled(*bounds, card.scale)));
                }
            });
        }
        div().absolute().inset_0().children(parts)
    }

    pub(super) fn surface_part(
        &self,
        card: CardData<'_>,
        surface: &Surface,
        bounds: &Bounds<Pixels>,
        path: &str,
        cx: &mut Context<Self>,
    ) -> Div {
        let display = card.display.expect("a surface has a display");
        let content = self.tree(card, display).root(&surface.root, path, cx);
        super::cards::place(column(), scaled(*bounds, card.scale))
            .child(content.size_full().flex_none())
    }

    pub(super) fn long_text(
        &self,
        card: CardData<'_>,
        sheet: &LongText,
        cx: &mut Context<Self>,
    ) -> Div {
        let display = card.display.expect("a sheet has a display");
        let scale = card.scale;
        if let Some(text) = display.driven.get(&sheet.binding) {
            let text = text.as_str().unwrap_or("—").to_owned();
            let print = instruments::readout(scale).items_start().p(px(8. * scale));
            let words = div()
                .flex_1()
                .min_w_0()
                .h_full()
                .overflow_hidden()
                .line_height(px(19. * scale))
                .line_clamp(sheet.page.rows)
                .child(text);
            let field = locked(print.child(words));
            return Self::chooses(field, card.id, cx);
        }
        let refused = card
            .spec
            .refused
            .get(&sheet.binding)
            .map(|fault| CodeError {
                message: fault.message.clone(),
                place: None,
            });
        self.text_field(
            (Target::new(card.id, &sheet.binding), scale),
            sheet,
            (
                card.spec.written(&sheet.binding).and_then(|v| v.as_str()),
                refused.as_ref().or(display
                    .code_error
                    .as_ref()
                    .filter(|_| sheet.language.code())),
            ),
            cx,
        )
    }

    pub(super) fn tree<'a>(&'a self, card: CardData<'a>, display: &'a Display) -> Tree<'a> {
        let learning = self.controls.learning.as_ref();
        Tree {
            armed: learning.is_some_and(|target| target.node == card.id),
            sent: Some(&self.canvas.sent),
            sign: card.sign.cloned().or_else(|| self.sign(card.id, card.spec)),
            controls: Some(&self.controls),
            near: self.hovered_port.as_ref(),
            card: Some((self, card)),
            ..Tree::plain(card.id, display, card.scale)
        }
    }

    pub(super) fn chooses(element: Div, id: &str, cx: &mut Context<Self>) -> Div {
        let id = id.to_owned();
        element.on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                this.selected_wire = None;
                let card = this.holder(&id).to_owned();
                this.select_card(&card, e.modifiers.shift);
                cx.notify();
            }),
        )
    }
}
