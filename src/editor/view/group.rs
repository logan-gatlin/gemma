use super::{
    diagnostics::{Issue, badges},
    instruments::{CONTROL_RADIUS, DETAIL_RADIUS, IVORY, LEGEND, MINT, ramp},
    menu::action,
    *,
};
use crate::editor::{
    controls::{Input, Target},
    layout::{LEGEND_SIZE, VALUE_PAD},
    mesh::Mesh,
};
use gemma::{Housing, NodeGroup, Place};

pub(in crate::editor) const ADD_INPUT: &str = "Add input";
pub(in crate::editor) const ADD_OUTPUT: &str = "Add output";

const BARS: f32 = ADD_INSET + ADD_SIZE;
const EDGE: u32 = 0x38404d;
pub(super) const INSIDE: u32 = 0x1a2226;
pub(super) const DOTS: u32 = 0x35424a;

pub(in crate::editor) fn clear_area(view: gpui::Size<Pixels>) -> Bounds<Pixels> {
    let corner = pos(56., BARS + 32.);
    let end = point(view.width, view.height) - pos(56., 48.);
    Bounds::from_corners(
        corner,
        point(end.x.max(corner.x + px(1.)), end.y.max(corner.y + px(1.))),
    )
}

fn beside(cards: Bounds<Pixels>, bar: gpui::Size<Pixels>, view: gpui::Size<Pixels>) -> Pos {
    let (gap, margin) = (px(12.), px(12.));
    let first = px(BARS) + margin;
    let last = (view.height - margin - bar.height).max(first);
    let above = cards.top() - gap - bar.height;
    let below = cards.bottom() + gap;
    let y = if above >= first || below > last {
        above
    } else {
        below
    };
    let widest = (view.width - margin - bar.width).max(margin);
    let x = cards.center().x - bar.width * 0.5;
    point(x.clamp(margin, widest), y.clamp(first, last))
}

fn thread(from: Pos, to: Pos) -> impl Iterator<Item = Pos> {
    const STEPS: usize = 14;
    let reach = ((to.x - from.x) * 0.5).max(px(5.));
    let (a, b) = (from + point(reach, px(0.)), to - point(reach, px(0.)));
    (0..=STEPS).map(move |i| {
        let t = i as f32 / STEPS as f32;
        let s = 1. - t;
        from * (s * s * s) + a * (3. * s * s * t) + b * (3. * s * t * t) + to * (t * t * t)
    })
}

struct Trouble<'a> {
    number: usize,
    id: &'a str,
    issues: Vec<Issue<'a>>,
}

struct Plate {
    bounds: Bounds<Pixels>,
    band: Option<u32>,
    trouble: Option<u32>,
}

struct Glimpse {
    plates: Vec<Plate>,
    threads: Vec<(Pos, Pos, bool)>,
}

impl Glimpse {
    fn paint(&self, origin: Pos, scale: f32, window: &mut Window) {
        let opening = window.content_mask().bounds;
        window.paint_layer(opening, |window| self.paint_threads(origin, scale, window));
        window.paint_layer(opening, |window| self.paint_plates(origin, scale, window));
    }

    fn paint_threads(&self, origin: Pos, scale: f32, window: &mut Window) {
        for (live, width, color) in [(false, 1.5, 0x71828a), (true, 1.7, MINT)] {
            let threads = self.threads.iter().filter(|(.., on)| *on == live);
            for threads in threads.collect::<Vec<_>>().chunks(500) {
                let lines = threads.iter().map(|(from, to, _)| thread(*from, *to));
                let lines = lines.map(|points| points.map(|p| p * scale));
                Mesh::polylines(lines, width * scale).paint(origin, rgb(color), window);
            }
        }
    }

    fn paint_plates(&self, origin: Pos, scale: f32, window: &mut Window) {
        for plate in &self.plates {
            let at = |bounds: Bounds<Pixels>| {
                Bounds::new(
                    origin + bounds.origin * scale,
                    bounds.size.map(|v| v * scale),
                )
            };
            let short = plate.bounds.size.width.min(plate.bounds.size.height);
            let radius = px(DETAIL_RADIUS).min(short * 0.25) * scale;
            if let Some(color) = plate.trouble {
                let ring = at(plate.bounds.dilate(px(1.6)));
                window.paint_quad(fill(ring, rgb(color)).corner_radii(radius + px(1.6 * scale)));
            }
            let shade = plate.bounds + pos(0., 1.);
            window.paint_quad(fill(at(shade), rgba(0x070b0da0)).corner_radii(radius));
            let face = if plate.band.is_some() {
                ramp(0xf0f1ee, 0xb3babb)
            } else {
                ramp(0x8f9a9e, 0x6c777b)
            };
            window.paint_quad(fill(at(plate.bounds), face).corner_radii(radius));
            if let Some(color) = plate.band {
                let mut band = plate.bounds;
                band.size.height = (band.size.height * 0.28).max(px(1.8)).min(px(4.));
                let corners = gpui::Corners {
                    top_left: radius,
                    top_right: radius,
                    ..Default::default()
                };
                window.paint_quad(fill(at(band), rgb(color)).corner_radii(corners));
            }
        }
    }
}

fn lip(scale: f32) -> [Div; 3] {
    let u = |n| px(n * scale);
    let shade = |angle, from, to| {
        linear_gradient(
            angle,
            linear_color_stop(rgba(from), 0.),
            linear_color_stop(rgba(to), 1.),
        )
    };
    let part = || div().absolute().top(u(1.));
    let side = || part().bottom(u(1.)).w(u(4.));
    let corner = u(CONTROL_RADIUS - 1.);
    [
        part()
            .left(u(1.))
            .right(u(1.))
            .h(u(9.))
            .rounded_t(corner)
            .bg(shade(180., 0x060b0db0, 0x060b0d00)),
        side()
            .left(u(1.))
            .rounded_l(corner)
            .bg(shade(90., 0x060b0dc0, 0x060b0d00)),
        side()
            .right(u(1.))
            .rounded_r(corner)
            .bg(shade(90., 0x060b0d00, 0x060b0dc0)),
    ]
}

impl Editor {
    fn troubles(&self, group: &NodeGroup) -> Vec<Trouble<'_>> {
        let snapshot = &self.worker.snapshot;
        let nodes = snapshot.insides[&group.id].nodes.iter();
        let troubles = nodes.filter_map(|&number| {
            let node = &snapshot.graph.nodes[number];
            let issues = self.issues(&node.id, self.worker.library.get(&node.kind)?);
            let id = &node.id;
            (!issues.is_empty()).then_some(Trouble { number, id, issues })
        });
        troubles.collect()
    }

    fn look_into(&self, group: &NodeGroup, troubles: &[Trouble<'_>]) -> Option<Glimpse> {
        let view = self.glimpse(group)?;
        let snapshot = &self.worker.snapshot;
        let plate = |id: &str, band| {
            let bounds = self.layouts.get(id)?.bounds + *self.positions.get(id)?;
            let inside = snapshot.insides.get(id);
            let trouble = troubles.iter().find(|trouble| {
                trouble.id == id || inside.is_some_and(|i| i.nodes.contains(&trouble.number))
            });
            Some(Plate {
                bounds: Bounds::new(view.project(bounds.origin), view.project_size(bounds.size)),
                band,
                trouble: trouble.and_then(|trouble| Some(trouble.issues.last()?.badge.color)),
            })
        };
        let members = group.members.iter().filter_map(|id| {
            let accent = self.node_definition(id).map(|kind| kind.metadata.accent);
            plate(id, Some(accent.unwrap_or(IVORY)))
        });
        let panels = [group.inlet(), group.outlet()];
        let wires = snapshot.insides[&group.id].wires.iter();
        let threads = wires.filter_map(|&number| {
            let wire = &snapshot.graph.connections[number];
            let from = self.try_socket_point(&wire.from, false)?;
            let to = self.try_socket_point(&wire.to, true)?;
            Some((view.project(from), view.project(to), self.flows(wire)))
        });
        Some(Glimpse {
            plates: panels
                .iter()
                .filter_map(|id| plate(id, None))
                .chain(members)
                .collect(),
            threads: threads.collect(),
        })
    }

    pub(super) fn flows(&self, wire: &Connection) -> bool {
        let source = self.worker.snapshot.routes.source(&wire.from);
        source.is_some_and(|source| self.worker.previews.flowing.contains(source))
    }

    fn window_inside(
        &self,
        data: CardData<'_>,
        group: &NodeGroup,
        troubles: &[Trouble<'_>],
    ) -> Div {
        let scale = self.camera.scale();
        let u = move |n| px(n * scale);
        let opening = data.layout.window();
        let glimpse = self.look_into(group, troubles);
        let shift = opening.origin * scale;
        let quiet = self.drag.is_none() && self.wire_source.is_none();
        cards::place(div(), scaled(opening, scale))
            .rounded(u(CONTROL_RADIUS))
            .bg(ramp(0x5e686b, 0xffffff))
            .child(
                div()
                    .absolute()
                    .inset(u(1.))
                    .rounded(u(CONTROL_RADIUS - 1.))
                    .overflow_hidden()
                    .bg(rgb(INSIDE))
                    .when(group.members.is_empty(), |s| {
                        s.flex()
                            .items_center()
                            .justify_center()
                            .text_size(u(12.))
                            .text_color(rgb(0x9fadb2))
                            .child("Empty")
                    })
                    .when(!group.members.is_empty(), |s| {
                        s.child(
                            canvas(
                                |_, _, _| (),
                                move |bounds, _, window, _| {
                                    let origin = bounds.origin - shift - point(u(1.), u(1.));
                                    if let Some(glimpse) = &glimpse {
                                        glimpse.paint(origin, scale, window);
                                    }
                                },
                            )
                            .absolute()
                            .size_full(),
                        )
                    }),
            )
            .children(lip(scale))
            .when(quiet, |s| {
                let hint = format!("inside:{}", self.spot(&group.id));
                let area = div().absolute().inset_0();
                s.child(controls::full_label(area, hint, "Double-click to open"))
            })
    }

    fn name_field(
        &self,
        target: &Target,
        text: f32,
        scale: f32,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let entry = self.controls.entry.as_ref()?;
        if !matches!(&entry.target, Input::Name(at) if at == target) {
            return None;
        }
        let u = |n| px(n * scale);
        let register = instruments::readout(scale)
            .overflow_hidden()
            .px(u(VALUE_PAD))
            .text_size(u(text))
            .text_color(rgb(IVORY));
        Some(self.editing_register(register, entry, false, "", scale, cx))
    }

    pub(super) fn group_card(
        &self,
        data: CardData<'_>,
        group: &NodeGroup,
        ports: &Ports,
        cx: &mut Context<Self>,
    ) -> Div {
        let scale = self.camera.scale();
        let u = |n| px(n * scale);
        let troubles = self.troubles(group);
        let title = data.layout.short_title.as_ref();
        let named = self.name_field(&Target::new(&group.id, ""), 16., scale, cx);
        let typing = named.is_some();
        let name = named.map(|field| field.flex_1().h(u(23.)));
        let header = instruments::header(
            symbol("group.svg", u(16.), IVORY),
            name.unwrap_or_else(|| instruments::title(title.unwrap_or(&group.name), scale)),
            data.layout.header.size.height,
            scale,
            data.layout.ports.inset,
        )
        .when(title.is_some() && !typing, |s| {
            s.relative()
                .children(self.full_title(&group.id, &group.name))
        });
        let issues = troubles.iter().flat_map(|trouble| &trouble.issues);
        let issues: Vec<_> = issues.copied().collect();
        let header = if let Some(trouble) = troubles.first() {
            let node = trouble.id.to_owned();
            header.child(
                badges(&issues, scale)
                    .min_w(u(2. * PORT_RADIUS))
                    .justify_center()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.go_to(&node, window.viewport_size());
                            this.inspector = Some(node.clone());
                            cx.notify();
                        }),
                    ),
            )
        } else {
            header.child(instruments::grip(scale))
        };
        let lines = [
            issues.last().map(|issue| rgb(issue.badge.color).into()),
            self.chosen(data).then(|| rgb(BLUE).into()),
        ];
        self.shell(Housing::Panel, data.layout, !troubles.is_empty(), cx)
            .child(header)
            .child(self.window_inside(data, group, &troubles))
            .children(self.legends(data, false, cx))
            .children(outlines(scale, lines))
            .children(self.jacks(data, Some(ports)))
    }

    pub(super) fn panel_card(
        &self,
        data: CardData<'_>,
        ports: &Ports,
        cx: &mut Context<Self>,
    ) -> Div {
        let scale = self.camera.scale();
        let (icon, title, input, caption) = match self.place_of(data.id) {
            Some(Place::Inlet(_)) => ("inlet.svg", "Inputs", false, ADD_INPUT),
            _ => ("outlet.svg", "Outputs", true, ADD_OUTPUT),
        };
        let slot = if input {
            data.spec.inputs.len()
        } else {
            data.spec.outputs.len()
        };
        let header = instruments::header(
            symbol(icon, px(16. * scale), IVORY),
            instruments::title(title, scale),
            data.layout.header.size.height,
            scale,
            data.layout.ports.inset,
        );
        let ghost = self.ghost(data, (input, NEW_PORT), slot, caption, Some(ports));
        self.shell(Housing::Panel, data.layout, false, cx)
            .child(header.child(instruments::grip(scale)))
            .children(self.legends(data, true, cx))
            .children(outlines(
                scale,
                [None, self.chosen(data).then(|| rgb(BLUE).into())],
            ))
            .children(self.jacks(data, Some(ports)))
            .children(ghost.jack)
            .child(ghost.row)
            .children(ghost.plug)
    }

    pub(super) fn chosen(&self, data: CardData<'_>) -> bool {
        self.marks(data.id, || {
            self.card_bounds_at(data, self.positions[data.id])
        })
    }

    fn legends(&self, data: CardData<'_>, editable: bool, cx: &mut Context<Self>) -> Vec<Div> {
        let scale = self.camera.scale();
        let quiet = self.drag.is_none() && self.wire_source.is_none();
        let line = |legend: &layout::Legend| {
            let port = Endpoint {
                node: data.id.to_owned(),
                port: legend.port.clone(),
            };
            let target = Target::new(&port.node, &port.port);
            if editable && let Some(field) = self.name_field(&target, LEGEND_SIZE, scale, cx) {
                let mut bounds = legend.bounds;
                bounds.origin.x = px(INSET);
                bounds.size.width = data.layout.bounds.size.width - px(2. * INSET);
                return cards::place(div(), scaled(bounds, scale)).child(field.size_full());
            }
            let text = legend.short.as_ref().unwrap_or(&legend.port);
            cards::place(row(), scaled(legend.bounds, scale))
                .when(!legend.input, |s| s.justify_end())
                .text_size(px(LEGEND_SIZE * scale))
                .text_color(rgb(LEGEND))
                .child(label(single_line(text)).whitespace_nowrap())
                .when(legend.short.is_some() && quiet, |s| {
                    let area = div().absolute().inset_0();
                    let spot = self.spot(data.id);
                    let id = format!("legend:{spot}:{}:{}", legend.input, legend.port);
                    s.child(controls::full_label(area, id, &legend.port))
                })
                .when(editable && quiet, |s| {
                    s.cursor(CursorStyle::IBeam)
                        .hover(|s| s.text_color(rgb(0x105ea2)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.begin_port_name(&port);
                                cx.notify();
                            }),
                        )
                })
        };
        data.layout.legends.iter().map(line).collect()
    }

    pub(super) fn selection_bar(
        &self,
        view: gpui::Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        const HEIGHT: f32 = 40.;
        let busy = self.drag.is_some()
            || self.wire_source.is_some()
            || self.picker.is_some()
            || self.controls.entry.is_some()
            || self.inspector.is_some()
            || self.authoring.editing()
            || self.levels.diving()
            || self.film.is_some();
        let group = self.selected_group();
        let cards = self.groupable();
        if busy || group.is_none() && cards.len() < 2 {
            return None;
        }
        let extent = self.extent(cards.iter().map(String::as_str))?;
        let extent = Bounds::new(
            self.camera.project(extent.origin),
            self.camera.project_size(extent.size),
        );
        if !extent.intersects(&Bounds::new(Pos::default(), view)) {
            return None;
        }
        let key = |action: Div, keys: &str| {
            let keys = if cfg!(target_os = "macos") {
                keys.replace("Ctrl+Shift+", "⇧⌘").replace("Ctrl+", "⌘")
            } else {
                keys.to_owned()
            };
            action
                .gap(px(8.))
                .child(div().text_color(rgb(MUTED)).child(keys))
        };
        let (width, actions) = if let Some(group) = group {
            let (id, name) = (group.id.clone(), group.id.clone());
            let open = action("Open", false, cx, move |this, window, _| {
                this.enter_group(&id, window.viewport_size());
            });
            let rename = action("Rename", false, cx, move |this, _, _| {
                this.begin_rename(&name);
            });
            let ungroup = action("Ungroup", false, cx, |this, _, _| this.ungroup_selection());
            let actions = vec![
                key(open, "Enter"),
                key(rename, "F2"),
                key(ungroup, "Ctrl+Shift+G"),
            ];
            (346., actions)
        } else {
            let group = action("Group", false, cx, |this, _, _| this.group_selection());
            (118., vec![key(group, "Ctrl+G")])
        };
        let at = beside(extent, size(px(width), px(HEIGHT)), view);
        Some(
            row()
                .absolute()
                .left(at.x - px(100.))
                .top(at.y)
                .w(px(width + 200.))
                .justify_center()
                .child(bar().children(actions)),
        )
    }

    pub(super) fn trail(&self, cx: &mut Context<Self>) -> Option<Div> {
        let open: Vec<_> = self.levels.groups().map(str::to_owned).collect();
        let current = open.last()?;
        let graph = &self.worker.snapshot.graph;
        let name = |id: &str| graph.group(id).map_or("", |group| group.name.as_str());
        let slash = || div().flex_none().text_color(rgb(0x697384)).child("/");
        let mut trail = row().min_w_0().gap(px(2.)).text_size(px(13.)).child(
            row()
                .relative()
                .size(px(28.))
                .flex_none()
                .justify_center()
                .rounded_full()
                .cursor_pointer()
                .hover(|s| s.bg(rgb(0x2d333e)))
                .child(symbol("back.svg", px(13.), 0xc6cedb))
                .child(controls::full_label(
                    div().absolute().inset_0(),
                    "back".into(),
                    "Back (Esc)",
                ))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.leave_group();
                        cx.notify();
                    }),
                ),
        );
        let around = std::iter::once("Canvas").chain(open.iter().map(|id| name(id)));
        for (depth, text) in around.take(open.len()).enumerate() {
            let mut crumb = row()
                .min_w_0()
                .h(px(28.))
                .px(px(6.))
                .rounded(px(6.))
                .cursor_pointer()
                .text_color(rgb(MUTED))
                .hover(|s| s.bg(rgb(0x2d333e)).text_color(rgb(TEXT)))
                .child(
                    library::one_line(div())
                        .max_w(px(140.))
                        .child(single_line(text).into_owned()),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.leave_to(depth);
                        cx.notify();
                    }),
                );
            crumb.style().flex_shrink = Some(if depth == 0 { 0. } else { 20. });
            trail = trail.child(crumb).child(slash());
        }
        let field = self.name_field(&Target::new(current, ""), LEGEND_SIZE, 1., cx);
        let rename = current.clone();
        let here = field.map(|field| field.w(px(180.))).unwrap_or_else(|| {
            row()
                .min_w_0()
                .h(px(28.))
                .px(px(6.))
                .rounded(px(6.))
                .cursor(CursorStyle::IBeam)
                .font_weight(FontWeight::MEDIUM)
                .hover(|s| s.bg(rgb(0x2d333e)))
                .child(
                    library::one_line(div())
                        .max_w(px(180.))
                        .child(single_line(name(current)).into_owned()),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.begin_rename(&rename);
                        cx.notify();
                    }),
                )
        });
        Some(trail.child(here))
    }
}

fn bar() -> Div {
    row()
        .gap(px(5.))
        .p(px(5.))
        .bg(rgb(PANEL))
        .border_1()
        .border_color(rgb(EDGE))
        .rounded(px(10.))
        .shadow_lg()
        .occlude()
}

fn scaled(bounds: Bounds<Pixels>, scale: f32) -> Bounds<Pixels> {
    Bounds::new(bounds.origin * scale, bounds.size.map(|v| v * scale))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_keeps_clear_of_the_cards_and_of_the_edges() {
        let view = size(px(900.), px(600.));
        let bar = size(px(120.), px(40.));
        let window = Bounds::new(Pos::default(), view);
        let place = |x, y, w, h| {
            let cards = Bounds::new(pos(x, y), size(px(w), px(h)));
            let bar = Bounds::new(beside(cards, bar, view), bar);
            assert!(window.intersect(&bar) == bar, "{bar:?}");
            assert!(bar.top() >= px(BARS));
            (cards, bar)
        };
        let (cards, bar_above) = place(200., 300., 300., 150.);
        assert!(bar_above.bottom() < cards.top());
        assert_eq!(bar_above.center().x, cards.center().x);
        let (cards, below) = place(200., 60., 300., 150.);
        assert!(below.top() > cards.bottom());
        place(-200., -100., 1200., 900.);
        place(-280., 300., 300., 150.);
        place(870., 300., 300., 150.);
        place(300., 590., 300., 150.);
    }

    #[test]
    fn threads_run_level_out_of_a_jack_even_when_they_turn_back() {
        for to in [pos(60., 30.), pos(-40., 12.), pos(3., 0.)] {
            let points: Vec<_> = thread(Pos::default(), to).collect();
            assert_eq!(points.first(), Some(&Pos::default()));
            let end = *points.last().unwrap() - to;
            assert!(end.x.abs() < px(1e-3) && end.y.abs() < px(1e-3));
            assert!(points[1].x > px(0.));
        }
    }
}
