use super::{
    diagnostics::{Issue, badges},
    glimpse::{Glimpse, Plate, Thread},
    instruments::{CONTROL_RADIUS, DETAIL_RADIUS, IVORY, ramp},
    menu::action,
    *,
};
use crate::editor::{
    controls::{Input, Target},
    layout::{LEGEND_SIZE, VALUE_PAD},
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

struct Trouble<'a> {
    number: usize,
    id: &'a str,
    issues: Vec<Issue<'a>>,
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
        let mut troubles: Vec<_> = troubles.collect();
        troubles.sort_by_key(|trouble| trouble.issues[0].rank());
        troubles
    }

    fn look_into(&self, group: &NodeGroup, troubles: &[Trouble<'_>]) -> Option<Glimpse> {
        let view = self.glimpse(group)?;
        let snapshot = &self.worker.snapshot;
        let plate = |id: &str, band, icon| {
            let bounds = self.layouts.get(id)?.bounds + *self.positions.get(id)?;
            let inside = snapshot.insides.get(id);
            let trouble = troubles.iter().find(|trouble| {
                trouble.id == id || inside.is_some_and(|i| i.nodes.contains(&trouble.number))
            });
            Some(Plate {
                bounds: Bounds::new(view.project(bounds.origin), view.project_size(bounds.size)),
                band,
                icon,
                trouble: trouble.and_then(|trouble| Some(trouble.issues.first()?.badge.color)),
            })
        };
        let members = group.members.iter().filter_map(|id| {
            let kind = self.node_definition(id);
            let accent = kind.map_or(IVORY, |kind| kind.metadata.accent);
            plate(id, Some(accent), kind.map(|kind| kind.icon.clone()))
        });
        let panels = [group.inlet(), group.outlet()];
        let wires = snapshot.insides[&group.id].wires.iter();
        let threads = wires.filter_map(|&number| {
            let wire = &snapshot.graph.connections[number];
            let from = self.try_socket_point(&wire.from, false)?;
            let to = self.try_socket_point(&wire.to, true)?;
            Some(Thread {
                from: view.project(from),
                to: view.project(to),
                lit: self.flows(wire),
                strands: self.stranded(wire),
            })
        });
        let panels = panels.iter().filter_map(|id| plate(id, None, None));
        Some(Glimpse {
            plates: panels.chain(members).collect(),
            threads: threads.collect(),
        })
    }

    pub(super) fn flows(&self, wire: &Connection) -> bool {
        let source = self.worker.snapshot.routes.source(&wire.from);
        source.is_some_and(|source| self.worker.previews.flowing.contains(source))
    }

    pub(super) fn counts(&self, data: CardData<'_>) -> HashMap<(bool, String), usize> {
        let snapshot = &self.worker.snapshot;
        let shown = data.display.map_or(&[][..], |display| &display.item);
        let known = |wire: &Connection| {
            let source = snapshot.routes.source(&wire.from)?;
            let spec = snapshot.interfaces.get(&source.node)?;
            spec.outputs.get(&source.port)?.count()
        };
        let wires = snapshot.graph.connections.iter();
        let inputs = wires.filter(|wire| wire.to.node == data.id).map(|wire| {
            let port = &wire.to.port;
            let level = data
                .spec
                .spread
                .iter()
                .position(|ports| ports.contains(port));
            let count = level.and_then(|level| Some(shown.get(level)?.1));
            ((true, port.clone()), count.or_else(|| known(wire)))
        });
        let outputs = data.spec.outputs.iter().map(|(port, shape)| {
            let count = shape.count().or_else(|| Some(shown.first()?.1));
            ((false, port.clone()), count)
        });
        let counts = inputs.chain(outputs);
        counts
            .filter_map(|(port, count)| Some((port, count?)))
            .collect()
    }

    pub(super) fn stranded(&self, wire: &Connection) -> bool {
        let snapshot = &self.worker.snapshot;
        let spreads = snapshot.interfaces.get(&wire.to.node).is_some_and(|spec| {
            let mut ports = spec.spread.iter().flatten();
            ports.any(|port| *port == wire.to.port)
        });
        let list = || {
            let source = snapshot.routes.source(&wire.from)?;
            let spec = snapshot.interfaces.get(&source.node)?;
            Some(spec.outputs.get(&source.port)?.is_list())
        };
        spreads || list() == Some(true)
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
            .when(!group.members.is_empty(), |s| {
                let count = group.members.len();
                let nodes = words::count(count, "node");
                s.child(
                    div()
                        .absolute()
                        .left(u(6.))
                        .bottom(u(5.))
                        .px(u(4.))
                        .rounded(u(DETAIL_RADIUS))
                        .bg(rgba((INSIDE << 8) | 0xd8))
                        .text_size(u(11.))
                        .text_color(rgb(0x9fadb2))
                        .child(format!("Group of {nodes}")),
                )
            })
            .when(quiet, |s| {
                let hint = format!("inside:{}", self.spot(&group.id));
                let area = div().absolute().inset_0();
                s.child(controls::full_label(area, hint, "Double-click to open"))
            })
    }

    pub(super) fn name_field(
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
            self.trouble(&group.id, &issues),
            self.chosen(data).then(|| rgb(BLUE).into()),
        ];
        self.shell(Housing::Panel, data.layout, cx)
            .child(header)
            .child(self.window_inside(data, group, &troubles))
            .children(self.port_labels(data, true, false, cx))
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
        let (icon, title, input) = match self.place_of(data.id) {
            Some(Place::Inlet(_)) => ("inlet.svg", "Inputs", false),
            _ => ("outlet.svg", "Outputs", true),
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
        let ghost = self.ghost(data, (input, NEW_PORT), slot, Some(ports));
        self.shell(Housing::Panel, data.layout, cx)
            .child(header.child(instruments::grip(scale)))
            .children(self.port_labels(data, true, true, cx))
            .children(outlines(
                scale,
                [
                    self.trouble(data.id, &[]),
                    self.chosen(data).then(|| rgb(BLUE).into()),
                ],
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

pub(super) fn scaled(bounds: Bounds<Pixels>, scale: f32) -> Bounds<Pixels> {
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
}
