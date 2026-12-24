mod authoring;
mod backdrop;
mod cables;
mod cards;
mod controls;
mod device;
mod diagnostics;
mod files;
mod glimpse;
mod group;
mod hands;
mod instruments;
mod library;
mod marks;
mod menu;
mod pictures;
mod popup;
mod print;
pub(super) use instruments::picker::{
    CHANNEL_HEIGHT, HEIGHT as COLOR_HEIGHT, SAMPLE_Y, WIDTH as COLOR_WIDTH,
};
mod remark;
mod stash;
mod strip;
mod surface;
mod wall;
use super::{
    display::single_line,
    typing::Typing,
    wires::{Flow, Look, Trail},
    *,
};
use crate::fonts;
pub(super) use authoring::Authoring;
use cables::{Connections, Face, Jack, Ports, Ring};
use cards::Wire;
pub(super) use cards::{Canvas, Change};
pub(super) use files::{Browser, Exit, FileBar, Gallery};
use gemma::Place;
pub(super) use glimpse::{Faces, Glimpse};
use gpui::{
    AnyElement, CursorStyle, FontWeight, KeyDownEvent, KeyUpEvent, ModifiersChangedEvent,
    MouseButton, ScrollEvent, canvas, fill, linear_color_stop, linear_gradient, prelude::*, rgb,
    rgba,
};
use group::scaled;
pub(super) use group::{ADD_INPUT, ADD_OUTPUT, clear_area};
pub(super) use hands::Hands;
pub(super) use library::Tray;
use marks::Dim;
pub(super) use marks::{Pen, plate};
pub(super) use popup::Popup;
use print::{Div, Part, div, drawing, image, printing, scene, symbol};
pub(super) use remark::Remark;
pub(super) use stash::Stash;
use std::{
    rc::Rc,
    time::{Duration, Instant},
};

const BG: u32 = 0x101216;
const PANEL: u32 = 0x191c22;
const MUTED: u32 = 0xa1a9b9;
const TEXT: u32 = 0xf1f4fa;
const BLUE: u32 = 0x75baff;

#[derive(Clone, Copy)]
struct ButtonStyle {
    fill: u32,
    hover: u32,
    ink: u32,
}

impl ButtonStyle {
    const PRIMARY: Self = Self {
        fill: BLUE,
        hover: 0x98ccff,
        ink: BG,
    };
    const SECONDARY: Self = Self {
        fill: 0x2d333e,
        hover: 0x404957,
        ink: TEXT,
    };

    fn apply(self, button: Div) -> Div {
        button
            .bg(rgb(self.fill))
            .text_color(rgb(self.ink))
            .hover(move |s| s.bg(rgb(self.hover)))
    }
}

fn row() -> Div {
    div().flex().items_center()
}
fn column() -> Div {
    div().flex().flex_col()
}
fn label(text: impl Into<String>) -> Div {
    div().font_weight(FontWeight::SEMIBOLD).child(text.into())
}
fn muted(text: impl Into<String>) -> Div {
    div()
        .text_size(px(12.))
        .text_color(rgb(MUTED))
        .child(text.into())
}

type Light = (Flow, Rc<Trail>);

fn outlines(scale: f32, colors: [Option<gpui::Hsla>; 2]) -> impl Iterator<Item = Div> {
    const LINE: f32 = 2.5;
    let lines = colors.into_iter().flatten().enumerate();
    lines.map(move |(place, color)| {
        let inset = -1.5 - LINE * place as f32;
        let line = div().absolute().inset(px(inset * scale));
        instruments::shape(line, inset, scale)
            .border(px(LINE * scale))
            .border_color(color)
            .dims(Dim::Glow)
    })
}

#[derive(Clone, Copy)]
enum Guise {
    Live,
    Preview,
    Stocked(f32),
}

impl Editor {
    fn card(&self, id: &str, cx: &mut Context<Self>) -> Div {
        let data = self.card_data(id);
        match self.place_of(id).expect("a card of the graph") {
            Place::Node(node) => self.render_card(data, &node.kind, Guise::Live, cx),
            Place::Group(group) => self.group_card(data, group, cx),
            Place::Inlet(_) | Place::Outlet(_) => self.panel_card(data, cx),
        }
    }

    fn render_card(
        &self,
        data: CardData<'_>,
        kind: &str,
        guise: Guise,
        cx: &mut Context<Self>,
    ) -> Div {
        let preview = !matches!(guise, Guise::Live);
        let definition = &self.worker.library[kind];
        let id = data.id;
        let spec = data.spec;
        let scale = self.camera.scale();
        let unit = |n| px(n * scale);
        let chosen = match guise {
            Guise::Live => f32::from(u8::from(self.chosen(data))),
            Guise::Preview => 1.,
            Guise::Stocked(lift) => lift,
        };
        let layout = &data.layout.ports;
        let issues = if preview {
            vec![]
        } else {
            self.issues(id, definition)
        };
        let name = &definition.metadata.name;
        let title = data.layout.short_title.as_ref();
        let header = instruments::header(
            image(&definition.icon).size(unit(16.)),
            instruments::title(title.unwrap_or(name), scale),
            data.layout.header.size.height,
            scale,
            layout.inset,
        )
        .when(title.is_some() && !preview, |s| {
            s.relative().children(self.full_title(id, name))
        })
        .children(self.item_counters(data, preview, cx))
        .when(issues.is_empty(), |s| {
            let busy = data.display.is_some_and(|display| display.busy);
            s.child(if busy {
                instruments::busy_lamp(scale)
            } else {
                instruments::grip(scale)
            })
        })
        .when(!issues.is_empty(), |s| {
            s.child(
                self.issue_button(id, &issues, cx)
                    .min_w(unit(2. * PORT_RADIUS))
                    .justify_center(),
            )
        });
        let housing = definition.metadata.housing;
        let mut items = data.display.iter().flat_map(|display| &display.item);
        let piled = items.any(|(_, count)| *count > 1);
        let mut card = self
            .shell(housing, data.layout, cx)
            .when(piled, |s| instruments::pile(s, scale))
            .child(header)
            .child(
                self.body(data, definition, cx)
                    .id(gpui::SharedString::from(if preview {
                        format!("preview:{kind}")
                    } else {
                        format!("card:{id}")
                    })),
            )
            .children(outlines(
                scale,
                [
                    self.trouble(id, &issues),
                    (chosen > 0.).then(|| gpui::Hsla::from(rgb(BLUE)).opacity(chosen)),
                ],
            ))
            .children(self.port_labels(data, !preview, false, cx));
        for (i, group) in spec.variadic.values().enumerate() {
            let row = self.spare_row(data, true, spec.inputs.len() + i);
            card = card.child(row.when(!group.pinned.is_empty(), |s| {
                s.child(
                    muted(format!("{} pinned", group.pinned.len()))
                        .text_color(rgb(instruments::LEGEND))
                        .text_size(unit(12.))
                        .flex_none(),
                )
            }));
        }
        if preview {
            let jacks = self.sockets(data, None).into_iter();
            let jacks = jacks.chain(self.spares(data, None));
            card = card.children(jacks.map(|jack| jack.draw(scale)));
        }
        card.when(matches!(guise, Guise::Preview), |card| {
            let cover = div().absolute().inset_0();
            card.child(
                cover
                    .block_mouse_except_scroll()
                    .cursor(CursorStyle::ClosedHand),
            )
        })
    }

    fn item_counters(&self, data: CardData<'_>, still: bool, cx: &mut Context<Self>) -> Vec<Div> {
        let scale = self.camera.scale();
        let items = data.display.iter().flat_map(|display| &display.item);
        let levels = items.enumerate().filter(|(_, (_, count))| *count > 1);
        let counters = levels.map(|(level, &(first, count))| {
            let counter = instruments::counter(first, count, scale);
            if still {
                return counter;
            }
            let key = |forward: bool| {
                let next = first.checked_add_signed(if forward { 1 } else { -1 });
                let next = next.filter(|next| *next < count);
                instruments::pager(forward, next.is_some(), scale).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        if this.drag.is_none() && this.wire_source.is_none() {
                            if let Some(next) = next {
                                this.pick(level, next);
                                this.ask(window, cx);
                            }
                            cx.stop_propagation();
                        }
                    }),
                )
            };
            let (back, forth) = (key(false), key(true));
            let counter = counter.cursor(CursorStyle::ResizeLeftRight).on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    if this.drag.is_none() && this.wire_source.is_none() {
                        this.drag = Some(Drag::Item {
                            level,
                            first,
                            count,
                            press: e.position.x,
                        });
                        cx.stop_propagation();
                    }
                }),
            );
            row()
                .flex_none()
                .gap(px(2. * scale))
                .children([back, counter, forth])
        });
        counters.collect()
    }

    pub(super) fn pick(&mut self, level: usize, item: usize) {
        let picks = &mut self.worker.picks;
        if picks.len() <= level {
            picks.resize(level + 1, 0);
        }
        picks[level] = item;
    }

    fn shell(&self, housing: gemma::Housing, layout: &CardLayout, cx: &mut Context<Self>) -> Div {
        let scale = self.camera.scale();
        let seams: Vec<_> = layout.seams().collect();
        let height = layout.bounds.size.height;
        Self::part_of_canvas(instruments::case(housing, scale, height, &seams), cx)
            .text_size(px(13. * scale))
            .text_color(rgb(instruments::INK))
            .capture_any_mouse_down(cx.listener(|this, e: &MouseDownEvent, window, cx| {
                if e.button == MouseButton::Left && this.wire_source.is_some() {
                    this.start(e, window, cx);
                    cx.stop_propagation();
                }
            }))
            .children(instruments::separators(
                scale,
                layout.ports.inset,
                layout.grooves(),
                height,
                &seams,
            ))
    }

    fn part_of_canvas(element: Div, cx: &mut Context<Self>) -> Div {
        element
            .block_mouse_except_scroll()
            .on_mouse_down(MouseButton::Left, cx.listener(Self::start))
            .on_mouse_down(MouseButton::Middle, cx.listener(Self::start))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::right_click))
            .on_mouse_move(cx.listener(Self::hover))
    }

    fn full_title(&self, id: &str, name: &str) -> Option<impl IntoElement + use<>> {
        let inset = px(INSET * self.camera.scale());
        let area = div().absolute().top_0().bottom_0().left(inset).right(inset);
        (self.drag.is_none() && self.wire_source.is_none())
            .then(|| controls::full_label(area, format!("title:{}", self.spot(id)), name))
    }

    fn spot(&self, id: &str) -> String {
        let at = self.positions.get(id).map(|at| self.camera.project(*at));
        format!("{id}:{at:?}:{}", self.camera.log_zoom)
    }

    fn hovers(&self, id: &str, name: &str, input: bool) -> bool {
        self.hovered_port.as_ref().is_some_and(|port| {
            port.input == input && port.endpoint.node == id && port.endpoint.port == name
        })
    }

    fn jacks(&self, id: &str, held: &Ports) -> Vec<Jack> {
        let data = self.card_data(id);
        let mut jacks = self.sockets(data, Some(held));
        match self.place_of(id) {
            Some(Place::Node(_)) => jacks.extend(self.spares(data, Some(held))),
            Some(Place::Inlet(_)) => {
                let slot = data.spec.outputs.len();
                jacks.push(self.spare(data, (false, NEW_PORT), slot, Some(held)));
            }
            Some(Place::Outlet(_)) => {
                let slot = data.spec.inputs.len();
                jacks.push(self.spare(data, (true, NEW_PORT), slot, Some(held)));
            }
            _ => {}
        }
        jacks
    }

    fn sockets(&self, data: CardData<'_>, held: Option<&Ports>) -> Vec<Jack> {
        let mut jacks = Vec::new();
        for (input, ports) in [(true, &data.spec.inputs), (false, &data.spec.outputs)] {
            for (i, name) in ports.keys().enumerate() {
                if data.layout.hidden.contains(&(input, i)) {
                    continue;
                }
                let mount = held
                    .and_then(|held| held.get(input, name))
                    .unwrap_or_else(|| cable::Port::new(input, false).into());
                let lit = held.is_some() && self.hovers(data.id, name, input);
                let marked = |s: &Socket| s.matches(data.id, name, input);
                let idle = input && data.spec.unused.contains(name) && mount.open();
                let closed = idle || held.is_some() && self.controls.closed.iter().any(marked);
                let ring = if closed {
                    Ring::add(lit)
                } else if input {
                    Ring::input(data.role(name), lit)
                } else {
                    Ring::output(lit)
                };
                jacks.push(Jack {
                    mount,
                    center: data.layout.ports.offset(input, i),
                    ring,
                    face: if closed {
                        Face::Cap(self.worker.snapshot.port_cap.clone())
                    } else {
                        Face::Port
                    },
                });
            }
        }
        jacks
    }

    fn spares(&self, data: CardData<'_>, held: Option<&Ports>) -> impl Iterator<Item = Jack> {
        let names = data.spec.variadic.keys().enumerate();
        let slot = data.spec.inputs.len();
        names.map(move |(i, name)| self.spare(data, (true, name), slot + i, held))
    }

    fn spare(
        &self,
        data: CardData<'_>,
        (input, name): (bool, &str),
        slot: usize,
        held: Option<&Ports>,
    ) -> Jack {
        let mount = held.and_then(|held| held.get(input, name));
        let hovered = held.is_some() && self.hovers(data.id, name, input);
        let tint = if hovered || self.offers(input) {
            BLUE
        } else {
            0x95adc6
        };
        Jack {
            face: Face::Spare(mount.is_none().then_some(tint)),
            mount: mount.unwrap_or_else(|| cable::Port::Open.into()),
            center: data.layout.ports.offset(input, slot),
            ring: Ring::add(hovered),
        }
    }

    fn offers(&self, input: bool) -> bool {
        let wire = self.wire_source.as_ref();
        wire.is_some_and(|wire| wire.from_input() != input)
    }

    fn beckons(&self, id: &str) -> bool {
        let spec = &self.worker.snapshot.interfaces[id];
        let spare = |legend: &layout::Legend| {
            let ports = if legend.input {
                &spec.inputs
            } else {
                &spec.outputs
            };
            legend.index >= ports.len() && self.offers(legend.input)
        };
        self.wire_source.is_some() && self.layouts[id].shown().any(spare)
    }

    fn spare_row(&self, data: CardData<'_>, input: bool, slot: usize) -> Div {
        let layout = &data.layout.ports;
        let unit = |n| px(n * self.camera.scale());
        let center = layout.offset(input, slot) * self.camera.scale();
        row()
            .absolute()
            .top(center.y - unit(PORT_RADIUS))
            .h(unit(2. * PORT_RADIUS))
            .map(|s| {
                if input {
                    s.left(center.x - unit(PORT_RADIUS)).right(unit(INSET))
                } else {
                    s.left(unit(INSET))
                        .right(unit(layout.inset - PORT_RADIUS))
                        .flex_row_reverse()
                }
            })
            .cursor_pointer()
            .when(self.offers(input), |s| s.cursor(CursorStyle::Crosshair))
            .justify_end()
    }

    fn port_labels(
        &self,
        data: CardData<'_>,
        live: bool,
        editable: bool,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        let scale = self.camera.scale();
        let print = &layout::PRINT;
        let opacity = print.opacity(scale);
        let dims = live && print::printing();
        if opacity == 0. && !dims {
            return vec![];
        }
        let quiet = self.drag.is_none() && self.wire_source.is_none();
        let lists = live.then_some(&self.worker.snapshot.lists);
        let items = data.display.map(|display| &display.item);
        let each = items.and_then(|items| Some(items.first()?.1));
        let each = each.filter(|_| live && !data.spec.spread.is_empty());
        let jack = |legend: &layout::Legend| data.layout.ports.offset(false, legend.index);
        let shown = data.layout.shown().filter(|l| each.is_some() && !l.input);
        let mut outputs: Vec<_> = shown.collect();
        outputs.sort_by(|a, b| jack(a).y.partial_cmp(&jack(b).y).unwrap());
        let alone = outputs.len() == 1;
        let line = |text: String| div().whitespace_nowrap().child(text);
        let tally = |count: Option<usize>, ink| {
            let list = symbol("list.svg", px(print.sign() * scale), ink);
            let number = count.map(|count| line(words::short(count)));
            let gap = px(layout::SIGN_GAP * scale);
            row().gap_x(gap).child(list).children(number)
        };
        let printed = |ink| {
            div()
                .map(|s| {
                    if dims {
                        s.dims(Dim::Legend)
                    } else {
                        s.opacity(opacity)
                    }
                })
                .text_size(px(print.size * scale))
                .line_height(px(print.line * scale))
                .font_weight(FontWeight(print.weight))
                .text_color(rgb(ink))
        };
        let label = |legend: &layout::Legend| {
            let ports = if legend.input {
                &data.spec.inputs
            } else {
                &data.spec.outputs
            };
            let name = ports.get_index(legend.index).map(|(name, _)| name);
            let more = legend.index.checked_sub(ports.len());
            let more = more.filter(|_| legend.input);
            let more = more.and_then(|i| data.spec.variadic.get_index(i));
            let port = name
                .or(more.map(|(name, _)| name))
                .map_or(NEW_PORT, String::as_str);
            let bounds = data.layout.legend_bounds(legend);
            if let Some(name) = name.filter(|_| editable)
                && let target = super::controls::Target::new(data.id, name)
                && let Some(field) = self.name_field(&target, print.size, scale, cx)
            {
                let height = px(layout::CONTROL_HEIGHT);
                let bounds = Bounds::centered_at(bounds.center(), size(bounds.size.width, height));
                return cards::place(div(), scaled(bounds, scale)).child(field.size_full());
            }
            let lit = live && self.hovers(data.id, port, legend.input)
                || live && name.is_none() && self.offers(legend.input);
            let count = lists
                .and_then(|lists| lists.length(data.id, legend.input, port, data.display))
                .or(each.filter(|_| alone && !legend.input).map(Some));
            let ink = if lit { print.lit } else { print.ink };
            let (last, first) = legend.lines.split_last().expect("a line of text");
            let end = row()
                .w_full()
                .flex_wrap()
                .gap_x(px(3. * scale))
                .when(!legend.input, |s| s.justify_end())
                .child(line(last.clone()))
                .children(count.map(|count| tally(count, ink)));
            let bounds = Bounds::new(
                bounds.origin - pos(0., print.line),
                bounds.size + size(px(0.), px(2. * print.line)),
            );
            let label = printed(ink)
                .flex()
                .flex_col()
                .relative()
                .w_full()
                .when(!legend.input, |s| s.items_end())
                .children(first.iter().cloned().map(line))
                .child(end)
                .when(legend.clipped && live && quiet, |s| {
                    let area = div().absolute().inset_0();
                    let id = format!("legend:{}:{}:{port}", self.spot(data.id), legend.input);
                    let whole = data.spec.label(legend.input, port).to_owned();
                    s.child(controls::full_label(area, id, &whole))
                })
                .when_some(name.filter(|_| editable && quiet), |s, name| {
                    let port = Endpoint {
                        node: data.id.to_owned(),
                        port: name.clone(),
                    };
                    s.cursor(CursorStyle::IBeam)
                        .hover(|s| s.text_color(rgb(print.lit)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.begin_port_name(&port);
                                cx.notify();
                            }),
                        )
                });
            cards::place(column(), scaled(bounds, scale))
                .justify_center()
                .child(label)
        };
        let shared = each
            .filter(|_| !alone)
            .zip(outputs.first().zip(outputs.last()));
        let bus = shared.map(|(count, (top, end))| {
            let groove = data.layout.legend_bounds(top).left() - px(print.gap);
            let half = px(0.5 * print.line);
            let room = (half * top.lines.len() as f32).max(px(PORT_RADIUS));
            let start = point(groove, jack(top).y - room - px(7.) - half);
            let reach = point(px(0.), px(PORT_RADIUS + 4.));
            let bounds = Bounds::from_corners(start, jack(end) + reach);
            let sign = tally(Some(count), print.ink).flex_none();
            let line = || div().border_color(rgb(print.ink));
            let edge = || line().border_t(px(scale)).mt(half * scale);
            let corner = px(4. * scale);
            let upper = edge().flex_1().h(corner);
            let lower = line().w_full().flex_1().border_b(px(scale));
            cards::place(printed(print.ink), scaled(bounds, scale))
                .flex()
                .flex_col()
                .child(
                    row()
                        .flex_none()
                        .items_start()
                        .h(half * scale + corner)
                        .gap(px(3. * scale))
                        .child(edge().w(px(5. * scale)).flex_none())
                        .child(sign)
                        .child(upper.border_r(px(scale)).rounded_tr(corner)),
                )
                .child(lower.border_r(px(scale)).rounded_br(corner))
        });
        data.layout.shown().map(label).chain(bus).collect()
    }

    fn port_tooltip(&self, view: gpui::Size<Pixels>) -> Option<impl IntoElement> {
        let socket = self.hovered_port.as_ref()?;
        let port = &socket.endpoint;
        let interface = self.worker.snapshot.interfaces.get(&port.node)?;
        let side = if socket.input {
            &interface.inputs
        } else {
            &interface.outputs
        };
        let shape = side.get(&port.port)?;
        let pinned = socket.input && interface.pinned_input(&port.port).is_some();
        let open = !socket.input && self.worker.snapshot.routes.source(port).is_none();
        let name = interface.name(socket.input, &port.port);
        let kind = if open {
            Some("Nothing connected".into())
        } else {
            words::kind_of(&name, shape)
        };
        let point = self
            .camera
            .project(self.try_socket_point(port, socket.input)?);
        let scale = self.camera.scale();
        let above = point.y > px(48. + PORT_RADIUS * scale);
        let inset = self.layouts[&port.node].ports.inset;
        let x = px(6. + inset * scale);
        let y = px(5. + PORT_RADIUS * scale);
        let corner = match (socket.input, above) {
            (true, true) => gpui::Anchor::BottomRight,
            (true, false) => gpui::Anchor::TopRight,
            (false, true) => gpui::Anchor::BottomLeft,
            (false, false) => gpui::Anchor::TopLeft,
        };
        Some(
            gpui::anchored()
                .position(
                    point
                        + gpui::point(
                            if socket.input { -x } else { x },
                            if above { -y } else { y },
                        ),
                )
                .anchor(corner)
                .snap_to_window_with_margin(px(8.))
                .child(
                    row()
                        .max_w(px(420.).min(view.width - px(16.)))
                        .px(px(9.))
                        .py(px(5.))
                        .gap(px(6.))
                        .rounded(px(6.))
                        .border_1()
                        .border_color(rgb(0x41546a))
                        .bg(rgb(PANEL))
                        .shadow_md()
                        .text_size(px(12.))
                        .child(label(name).text_color(rgb(BLUE)).truncate())
                        .children(kind.map(|kind| muted(kind).min_w_0().truncate()))
                        .when(
                            !self.capped(socket) && socket.can_close(&self.worker.snapshot),
                            |s| {
                                s.child(if self.controls.closed.contains(socket) {
                                    "· Right-click to reopen"
                                } else {
                                    "· Right-click to close"
                                })
                            },
                        )
                        .when(self.unused(socket), |s| s.child("· Not in use"))
                        .when(
                            socket.input
                                && !self.unused(socket)
                                && !self.is_panel(&port.node)
                                && !self.controls.closed.contains(socket),
                            |s| {
                                s.child(match self.card_data(&port.node).role(&port.port) {
                                    gemma::Role::Required => "· Required",
                                    gemma::Role::Override => "· Overrides setting",
                                    gemma::Role::Optional => "· Optional",
                                })
                            },
                        )
                        .when(pinned, |s| s.child("· Pinned"))
                        .when(socket.input && interface.removable_item(&port.port), |s| {
                            s.child("· Right-click to remove input")
                        })
                        .when(self.unused_port(socket), |s| {
                            s.child("· Right-click to remove")
                        }),
                ),
        )
    }

    fn wire_tooltip(&self, wire: &Connection, view: gpui::Size<Pixels>) -> impl IntoElement {
        let output = &wire.from;
        let interface = &self.worker.snapshot.interfaces[&output.node];
        let shape = &interface.outputs[&output.port];
        let name = interface.name(false, &output.port);
        let kind = words::kind_of(&name, shape);
        let source = self.worker.snapshot.routes.source(output);
        let sample = self.worker.previews.sample.as_ref();
        let sample = sample.filter(|(sampled, _)| Some(sampled) == source);
        let sample = match source {
            Some(_) => sample.map_or("…", |(_, value)| value.as_str()),
            None => "Nothing connected",
        };
        let above = self.pointer.y > px(100.);
        gpui::anchored()
            .position(self.pointer + pos(14., if above { -14. } else { 18. }))
            .anchor(if above {
                gpui::Anchor::BottomLeft
            } else {
                gpui::Anchor::TopLeft
            })
            .snap_to_window_with_margin(px(8.))
            .child(
                column()
                    .max_w(px(370.).min(view.width - px(16.)))
                    .px(px(11.))
                    .py(px(7.))
                    .gap(px(3.))
                    .rounded(px(7.))
                    .border_1()
                    .border_color(rgb(0x41546a))
                    .bg(rgb(PANEL))
                    .shadow_md()
                    .child(
                        row()
                            .gap(px(8.))
                            .child(
                                label(name)
                                    .text_color(rgb(BLUE))
                                    .text_size(px(12.))
                                    .truncate(),
                            )
                            .children(kind.map(|kind| muted(kind).truncate())),
                    )
                    .child(
                        div()
                            .text_size(px(14.))
                            .truncate()
                            .child(sample.to_string()),
                    ),
            )
    }

    fn lights(&self, lights: Vec<Light>, cx: &Context<Self>) -> impl IntoElement {
        let editor = cx.weak_entity();
        let pressed = editor.clone();
        let Camera { pan, .. } = self.camera;
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                    if phase.capture() {
                        let _ = editor.update(cx, |this, cx| this.motion(e, window, cx));
                    }
                });
                window.on_mouse_event(move |e: &MouseDownEvent, phase, _, cx| {
                    if phase.capture() {
                        let _ = pressed.update(cx, |this, cx| {
                            this.act_at(e.position);
                            this.files.pressed();
                            this.controls.claims_press = false;
                            this.begin_step();
                            this.dismiss_remark(cx);
                        });
                    }
                });
                window.paint_layer(|window| {
                    for (flow, trail) in &lights {
                        flow.paint(trail, bounds.origin + pan, window);
                    }
                });
            },
        )
        .absolute()
        .size_full()
    }

    fn workspace(
        &self,
        backdrop: Vec<AnyElement>,
        lights: Vec<Light>,
        cards: Vec<Div>,
        moving: cables::Moving,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .relative()
            .flex_1()
            .h_full()
            .bg(rgb(if self.open_group().is_some() {
                group::INSIDE
            } else {
                BG
            }))
            .overflow_hidden()
            .child(div().absolute().size_full().children(backdrop))
            .child(self.lights(lights, cx))
            .children(cards)
            .child(self.pulse())
            .child(self.held_layer(moving))
            .when_some(self.marquee(), |s, rect| {
                s.child(
                    div()
                        .absolute()
                        .left(rect.origin.x)
                        .top(rect.origin.y)
                        .w(rect.size.width)
                        .h(rect.size.height)
                        .bg(rgba((BLUE << 8) | 0x20))
                        .border_1()
                        .border_color(rgb(BLUE)),
                )
            })
            .children(
                self.worker
                    .pending_adds(self.open_group())
                    .filter(|(kind, position)| !self.shows_pending(kind, *position))
                    .filter_map(|(kind, position)| {
                        let data = self.library_card(kind)?;
                        let card = self.render_card(data, kind, Guise::Preview, cx);
                        Some(cards::place(card, self.card_bounds_at(data, position)))
                    }),
            )
            .on_mouse_down(MouseButton::Left, cx.listener(Self::start))
            .on_mouse_down(MouseButton::Middle, cx.listener(Self::start))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::right_click))
            .on_scroll(cx.listener(|this, e: &ScrollEvent, window, cx| {
                if this.authoring.editing() || this.turn_wheel(e) {
                    return;
                }
                this.settle_view();
                this.pointer = e.position;
                let least = Camera::least_zoom(&this.canvas_bounds(), window.viewport_size());
                let held = [e.modifiers.shift, e.modifiers.secondary(cx)];
                if this.camera.scroll(this.pointer, e.delta, held, least) {
                    this.save_workspace();
                }
                this.move_selection();
                this.update_hover();
                this.redraw(cx);
            }))
    }
}

impl Editor {
    fn canvas_focused(&self, cx: &gpui::App) -> bool {
        let files = self.file_bar.read(cx);
        self.picker.is_none()
            && !self.authoring.editing()
            && self.popup.is_none()
            && !files.filing()
            && !files.gallery()
    }

    fn raised(&self, now: Instant, cx: &gpui::App) -> f32 {
        let gallery = self.gallery.read(cx).travel(now);
        gallery.max(self.browser.read(cx).travel(now))
    }

    fn canvas_free(&self) -> bool {
        self.controls.entry.is_none()
            && self.drag.is_none()
            && self.wire_source.is_none()
            && self.film.is_none()
    }
}

impl Render for Editor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut phases = profiling::Phases::begin();
        self.restore_focus(window, cx);
        let now = Instant::now();
        self.advance_animation(now);
        let sliding = self.advance_section(now);
        let (mechanical, relayout) = self.cables.advance(now);
        if relayout {
            self.relayout();
            self.update_hover();
        }
        self.resolve_layout(window, cx);
        if self.part_cards() {
            let groups: Vec<_> = self.group_cards().map(str::to_owned).collect();
            self.canvas.owe(groups);
            self.update_hover();
        }
        self.sync_files(window, cx);
        let view = window.viewport_size();
        self.advance_library(view, now, window, cx);
        let gallery = self.gallery_layer(view, now, window, cx);
        let browser = self.browser_layer(view, now, window, cx);
        let files = self.browser.read(cx).travel(now) > 0.;
        let raised = self.raised(now, cx);
        let covered = raised >= 1.;
        let diving = self.advance_dive(view, now);
        let opening = if self.viewport.size().is_none() {
            self.canvas_bounds()
        } else {
            Vec::new()
        };
        if self.viewport.update(&mut self.camera, view, &opening) {
            self.update_hover();
        }
        let viewport = Bounds::new(Pos::default(), view);
        let graph = &self.worker.snapshot.graph;
        let shown =
            |id: &str| !covered && self.here(id) && self.card_bounds(id).intersects(&viewport);
        let inspecting = self.inspector.as_ref().is_some_and(|id| {
            let definition = self.node_definition(id);
            shown(id) && definition.is_some_and(|t| !self.issues(id, t).is_empty())
        });
        let nodes = graph.nodes.iter().map(|node| node.id.as_str());
        let groups = graph.groups.iter().filter(|group| shown(&group.id));
        let nodes = nodes.filter(|id| shown(id));
        let insides = &self.worker.snapshot.insides;
        let ends = groups.flat_map(|group| &insides[&group.id].ends);
        let nodes = nodes.chain(ends.map(String::as_str));
        let mut visible: Vec<_> = nodes.map(str::to_owned).collect();
        let mut requested: HashSet<_> = visible.iter().cloned().collect();
        let time = self.animation_time();
        let mut wires = Vec::new();
        let aim = self.target_port();
        let guiding = self.guide_head(aim.as_ref().map(|s| &s.endpoint));
        let mut connections = Connections::new(&self.cables);
        for wire in &self.worker.snapshot.graph.connections {
            if covered || !self.here(&wire.to.node) || self.lifted(wire) {
                continue;
            }
            let path = self.wire_path(wire);
            connections.outlet(&wire.from, path.outlet);
            connections.join(&wire.to, self.cables.joint(&wire.to), path.plug);
            let seen = path.visible_in(viewport - self.camera.pan);
            let source = self.worker.snapshot.routes.source(&wire.from);
            wires.push(Wire {
                to: wire.to.clone(),
                path,
                look: Look {
                    live: self.flows(wire),
                    selected: self.selected_wire.as_ref() == Some(wire),
                    hovered: self.hovered_wire.as_ref() == Some(wire),
                    strands: self.worker.snapshot.lists.carried(&wire.to),
                },
                flow: Flow::new(source.unwrap_or(&wire.from), time),
                seen,
            });
            if seen
                && !requested.contains(&wire.to.node)
                && let Some(source) = source
                && requested.insert(source.node.clone())
            {
                visible.push(source.node.clone());
            }
        }
        self.canvas
            .routes()
            .forget(self.worker.snapshot.graph.connections.len());
        let moving = self.moving(&mut connections, aim.as_ref());
        let ports = connections.by_card();
        if mechanical || sliding || guiding || diving {
            cx.on_next_frame(window, |this, _, cx| this.redraw(cx));
        }
        let label_due = self
            .hovered_port
            .as_ref()
            .and_then(|_| Duration::from_millis(250).checked_sub(self.port_entered.elapsed()));
        self.await_label(label_due, cx);
        if wires.iter().any(Wire::shines) {
            self.animate_lights(cx);
        }
        let backdrop = self.backdrop(&wires, cx);
        let lights = self.painted(&wires);
        let cards = self.cards(viewport, ports, window, cx);
        let workspace = self.workspace(backdrop, lights, cards, moving, cx);
        self.sample(visible);
        if !inspecting {
            self.inspector = None;
        }
        let library = self.library(now, window, cx);
        let flying = self.flying(now, cx);
        let shut = 1. - self.library_travel(now).max(raised);
        let file_panel = self.file_bar.update(cx, |bar, cx| bar.panel(cx));
        let popup = self.popup(view, window, cx);
        let above = self.authoring.editing() || raised > 0.;
        let (cover, file_panel) = if above {
            (file_panel, None)
        } else {
            (None, file_panel)
        };
        let (first, last) = phases.elements().unzip();
        row()
            .relative()
            .size_full()
            .track_focus(&self.focus)
            .when(self.controls.entry.is_some(), |s| {
                let (focus, typing) = (self.focus.clone(), Typing(cx.entity()));
                let paint = move |_, (), window: &mut Window, cx: &mut gpui::App| {
                    window.handle_input(&focus, typing, cx);
                };
                s.child(canvas(|_, _, _| (), paint).absolute().size_0())
            })
            .when(self.canvas_focused(cx) && self.canvas_free(), |s| {
                Self::library_shortcuts(s, cx)
            })
            .when(self.popup.is_some(), |s| Self::popup_shortcuts(s, cx))
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            .text_size(px(14.))
            .on_mouse_move(cx.listener(Self::hover))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::finish))
            .on_mouse_up(MouseButton::Middle, cx.listener(Self::finish))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::finish))
            .on_mouse_up_out(MouseButton::Middle, cx.listener(Self::finish))
            .child(Self::hands(cx))
            .capture_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| {
                this.press_key(&e.keystroke, cx);
            }))
            .capture_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| {
                this.held_key.press(&e.keystroke, e.is_held, Instant::now());
                this.act_at(this.pointer);
                this.begin_step();
                if e.keystroke.key != "escape" {
                    this.dismiss_remark(cx);
                }
            }))
            .capture_key_up(cx.listener(|this, e: &KeyUpEvent, _, cx| {
                this.release_key(&e.keystroke, cx);
                this.held_key.release(&e.keystroke, Instant::now());
            }))
            .on_modifiers_changed(cx.listener(|this, e: &ModifiersChangedEvent, _, _| {
                this.held_key.modify(e.modifiers);
            }))
            .capture_key_down(cx.listener(Self::authoring_key))
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                if !this.canvas_focused(cx) {
                    return;
                }
                if this.edit_key(e, cx)
                    || this.history_key(&e.keystroke, cx)
                    || this.canvas_key(&e.keystroke, window, cx)
                    || this.group_key(&e.keystroke, window.viewport_size())
                {
                    cx.notify();
                    return;
                }
                match e.keystroke.key.as_str() {
                    "right"
                        if !this.worker.will_run()
                            && this.worker.status.fault.is_none()
                            && !this.held_key.repeats
                            && !e.keystroke.modifiers.modified() =>
                    {
                        this.worker.queue(Edit::Transport(playback::Command::Step));
                    }
                    "space" if !this.held_key.repeats && !e.keystroke.modifiers.modified() => {
                        this.worker.play_or_pause();
                    }
                    "backspace" | "delete" => this.delete(),
                    "escape" => this.escape(),
                    "w" if e.keystroke.modifiers.control || e.keystroke.modifiers.platform => {
                        this.close(Exit::default(), window, cx)
                    }
                    _ => return,
                }
                cx.notify();
            }))
            .children(first)
            .child(workspace)
            .when(!self.refused(), |s| {
                let wire = self.hovered_wire.as_ref();
                let port = !mechanical && label_due.is_none();
                s.children(port.then(|| self.port_tooltip(view)).flatten())
                    .children(wire.map(|wire| self.wire_tooltip(wire, view)))
            })
            .when_some(self.issue_panel(view, cx), |s, panel| s.child(panel))
            .when(
                shut > 0. && !self.authoring.editing() && self.film.is_none(),
                |s| {
                    s.child(self.top_bar(cx).opacity(shut))
                        .children(file_panel.map(|panel| panel.opacity(shut)))
                },
            )
            .children(library)
            .children(gallery)
            .children(browser)
            .when(self.file().is_some() || files, |s| {
                s.child(self.add_button(now, cx))
            })
            .children(flying)
            .children(self.remark(cx))
            .children(popup)
            .when_some(self.film.as_ref(), |s, film| {
                s.child(
                    row()
                        .absolute()
                        .left_0()
                        .top_0()
                        .children(film.mark().map(|lit| {
                            div()
                                .size(px(film::MARK))
                                .bg(rgb(if lit { 0xffffff } else { 0 }))
                        })),
                )
            })
            .when_some(self.draft_panel().filter(|_| !files), |s, panel| {
                s.child(panel)
            })
            .children(cover)
            .children(last)
            .map(|s| {
                phases.built();
                s
            })
    }
}
