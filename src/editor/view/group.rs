use super::{
    diagnostics::{Issue, badges},
    glimpse::{Glimpse, Plate, Thread},
    instruments::{CONTROL_RADIUS, IVORY, MINT, RED, ramp},
    palette::{CREASE, FADED, INK, INSIDE},
    *,
};
use crate::editor::{
    controls::{Input, Target},
    layout::VALUE_PAD,
    plan::Placed,
};
use gemma::{NodeGroup, Place};

pub(in crate::editor) const ADD_INPUT: &str = "Add input";
pub(in crate::editor) const ADD_OUTPUT: &str = "Add output";

pub(in crate::editor) fn clear_area(view: gpui::Size<Pixels>) -> Bounds<Pixels> {
    let corner = pos(56., ADD_TOP + ADD_SIZE + 32.);
    let end = point(view.width, view.height) - pos(56., 48.);
    Bounds::from_corners(
        corner,
        point(end.x.max(corner.x + px(1.)), end.y.max(corner.y + px(1.))),
    )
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
            let icon = kind.map(|kind| kind.icon.clone());
            plate(id, Some(accent), icon.or_else(|| glimpse::BRACKETS.clone()))
        });
        let ends = [group.inlet(), group.outlet()];
        let wires = snapshot.insides[&group.id].wires.iter();
        let threads = wires.filter_map(|&number| {
            let wire = &snapshot.graph.connections[number];
            let from = self.socket_point(&wire.from, false)?;
            let to = self.socket_point(&wire.to, true)?;
            Some(Thread {
                from: view.project(from),
                to: view.project(to),
                ink: match snapshot.misfit(&wire.to) {
                    Some(_) => RED,
                    None if self.flows(wire) => MINT,
                    None => glimpse::DULL,
                },
                strands: self.worker.snapshot.lists.carried(&wire.to),
            })
        });
        let ends = ends.iter().filter_map(|id| plate(id, None, None));
        Some(Glimpse {
            plates: ends.chain(members).collect(),
            threads: threads.collect(),
        })
    }

    pub(in crate::editor) fn plates(&self, group: &NodeGroup) -> Option<Plates> {
        let mut glimpse = self.look_into(group, &self.troubles(group))?;
        glimpse.plates.retain(|plate| plate.band.is_some());
        glimpse.threads.clear();
        Some(Plates::new(glimpse, self.glimpse(group)?))
    }

    pub(super) fn flows(&self, wire: &Connection) -> bool {
        let snapshot = &self.worker.snapshot;
        let source = snapshot.routes.source(&wire.from);
        let source = source.filter(|_| snapshot.misfit(&wire.to).is_none());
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
        let faint = if self.window_shows(group).is_some() {
            0.3
        } else {
            1.
        };
        let quiet = self.drag.is_none() && self.wire_source.is_none() && self.popup.is_none();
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
                    .child(
                        div().absolute().size_full().opacity(faint).child(
                            drawing(scale, move |bounds, scale, pen| {
                                let origin = bounds.origin - shift - point(u(1.), u(1.));
                                if let Some(glimpse) = &glimpse {
                                    glimpse.paint(origin, scale, glimpse::LEAST_BADGE, pen);
                                }
                            })
                            .absolute()
                            .size_full(),
                        ),
                    ),
            )
            .children(lip(scale))
            .when(quiet, |s| {
                let hint = format!("inside:{}", self.spot(&group.id));
                let area = div().absolute().inset_0();
                s.child(tipped(area, hint, "Double-click to open"))
            })
    }

    pub(super) fn name_field(
        &self,
        input: &Input,
        text: f32,
        scale: f32,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let written = self.controls.written(input)?;
        let u = |n| px(n * scale);
        let register = instruments::readout(scale)
            .overflow_hidden()
            .px(u(VALUE_PAD))
            .text_size(u(text))
            .text_color(rgb(IVORY));
        Some(self.editing_register(register, written, scale, cx))
    }

    pub(super) fn group_card(
        &self,
        data: CardData<'_>,
        group: &NodeGroup,
        cx: &mut Context<Self>,
    ) -> Div {
        let scale = self.camera.scale();
        let u = |n| px(n * scale);
        let troubles = self.troubles(group);
        let title = data.layout.short_title.as_ref();
        let named = self.name_field(&Input::Name(Target::new(&group.id, "")), 16., scale, cx);
        let name = named.map(|field| field.flex_1().h(u(23.)));
        let header = instruments::header(
            if group.independent {
                super::art::picture(super::art::Art::Clock, 26. * scale).into_any_element()
            } else {
                symbol("group.svg", u(16.), IVORY).into_any_element()
            },
            name.unwrap_or_else(|| {
                let shown = title.map_or(&*group.name, |title| title);
                let shown = self.film_waits(&group.id).unwrap_or(shown);
                let hint = title.and_then(|_| self.hint(&group.id, &group.name));
                let title = instruments::title(shown, scale).relative();
                Self::renames(title.children(hint), &group.id, cx)
            }),
            data.layout,
            scale,
        );
        let issues = troubles.iter().flat_map(|trouble| &trouble.issues);
        let issues: Vec<_> = issues.copied().collect();
        let film = self.film_lamp(&group.id, cx);
        let filmed = film.is_some();
        let header = header.children(film);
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
            header.when(!filmed, |s| s.child(instruments::grip(scale)))
        };
        let lines = [
            self.trouble(&group.id, &issues).map(Rim::Of),
            self.chosen(data).then_some(Rim::Chosen),
        ];
        self.shell(data.layout, cx)
            .child(self.rails(data.layout))
            .child(header)
            .child(self.window_inside(data, group, &troubles))
            .children(self.port_labels(data, false, cx))
            .children(outlines(scale, data.layout.corner, lines))
    }

    pub(super) fn moving_doors(&self, shown: &[&Placed]) -> Vec<String> {
        let snapshot = &self.worker.snapshot;
        let popup = self.plain_popup().and_then(Popup::opened);
        let arrives = |end: &gemma::Endpoint| {
            let mut wires = snapshot.graph.connections.iter();
            let wire = wires.find(|wire| wire.to == *end);
            wire.is_some_and(|wire| snapshot.routes.source(&wire.from).is_some())
        };
        let doors = shown.iter().flat_map(|card| {
            let doors = &self.layouts[&self.order[card.card]].doors;
            let touched = !doors.is_empty() && self.touches(card);
            let doors = doors.iter();
            doors.filter(move |end| {
                touched || popup.is_some_and(|popup| popup.node == end.node) || arrives(end)
            })
        });
        let groups = shown.iter().filter_map(|card| {
            let groups = &snapshot.graph;
            groups.group(&self.order[card.card])
        });
        let sources = groups.flat_map(|group| self.sources(group));
        doors
            .map(|end| &*end.node)
            .chain(sources)
            .map(str::to_owned)
            .collect()
    }

    pub(super) fn door_lines(&self, data: CardData<'_>, cx: &mut Context<Self>) -> Div {
        let spot = self.spot(data.id);
        let lines = data.layout.lines().enumerate();
        let lines = lines.filter_map(|(i, (end, item))| {
            let sign = data.sign;
            let own = self.card_data(&end.node);
            let surface = own.display?.line(&end.port)?;
            Some(self.surface_part(
                CardData { sign, ..own },
                surface,
                item,
                &format!("{spot}.{i}"),
                cx,
            ))
        });
        let lines = div().absolute().inset_0().children(lines);
        let lines = lines.children(self.print(data, cx));
        written(lines, data.scale)
    }

    fn print(&self, data: CardData<'_>, cx: &mut Context<Self>) -> Option<Div> {
        let group = self.worker.snapshot.graph.group(data.id)?;
        let (node, surface) = self.window_shows(group)?;
        let room = data.layout.window().inset(px(6.));
        let sides = size(px(surface.width), px(surface.height));
        let share = (room.size.width / sides.width).min(room.size.height / sides.height);
        let share = share.min(1.);
        let bounds = Bounds::centered_at(room.center(), sides.map(|side| side * share));
        let whole = Bounds::new(bounds.origin.map(|at| at / share), sides);
        let own = CardData {
            sign: data.sign,
            scale: data.scale * share,
            ..self.card_data(node)
        };
        let path = format!("{}.window", self.spot(data.id));
        Some(self.surface_part(own, surface, &whole, &path, cx))
    }

    pub(super) fn end_card(&self, data: CardData<'_>, cx: &mut Context<Self>) -> Div {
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
            data.layout,
            scale,
        );
        self.shell(data.layout, cx)
            .child(header.child(instruments::grip(scale)))
            .children(self.port_labels(data, true, cx))
            .children(outlines(
                scale,
                data.layout.corner,
                [
                    self.trouble(data.id, &[]).map(Rim::Of),
                    self.chosen(data).then_some(Rim::Chosen),
                ],
            ))
            .child(self.spare_row(data, input, slot))
    }

    pub(super) fn chosen(&self, data: CardData<'_>) -> bool {
        self.marks(data.id, || self.card_bounds(data.id))
    }

    pub(super) fn trail(&self, cx: &mut Context<Self>) -> Option<Div> {
        let open: Vec<_> = self.levels.groups().map(str::to_owned).collect();
        let current = open.last()?;
        let graph = &self.worker.snapshot.graph;
        let name = |id: &str| graph.group(id).map_or("", |group| group.name.as_str());
        let clock = |id: &str| {
            graph
                .group(id)
                .filter(|group| group.independent)
                .map(|_| super::art::picture(super::art::Art::Clock, 17.))
        };
        let slash = || div().flex_none().text_color(rgb(FADED)).child("/");
        let mut trail = row().min_w_0().gap(px(2.)).text_size(px(13.)).child(
            row()
                .relative()
                .size(px(26.))
                .flex_none()
                .justify_center()
                .rounded_full()
                .cursor_pointer()
                .hover(|s| s.bg(rgb(CREASE)))
                .child(symbol("back.svg", px(13.), INK))
                .child(tipped(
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
                .id(("crumb", depth))
                .gap(px(4.))
                .children(depth.checked_sub(1).and_then(|i| clock(&open[i])))
                .min_w_0()
                .h(px(26.))
                .px(px(8.))
                .rounded_full()
                .cursor_pointer()
                .text_color(rgb(FADED))
                .hover(|s| s.bg(rgb(CREASE)).text_color(rgb(INK)))
                .child(
                    one_line(div())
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
        let field = self.name_field(&Input::Name(Target::new(current, "")), 13., 1., cx);
        let rename = current.clone();
        let field = field.map(|field| {
            field
                .w(px(180.))
                .h(px(26.))
                .px(px(9.))
                .bg(rgb(INK))
                .border_color(rgb(INK))
                .rounded_full()
        });
        let here = field.unwrap_or_else(|| {
            row()
                .min_w_0()
                .h(px(26.))
                .px(px(8.))
                .rounded_full()
                .cursor(CursorStyle::IBeam)
                .font_weight(FontWeight::MEDIUM)
                .gap(px(4.))
                .children(clock(current))
                .hover(|s| s.bg(rgb(CREASE)))
                .child(
                    one_line(div())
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

pub(super) fn scaled(bounds: Bounds<Pixels>, scale: f32) -> Bounds<Pixels> {
    Bounds::new(bounds.origin * scale, bounds.size.map(|v| v * scale))
}
