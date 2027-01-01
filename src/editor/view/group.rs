use super::{
    diagnostics::Issue,
    palette::{CREASE, FADED, INK},
    *,
};
use crate::editor::{
    controls::{Input, Target},
    display::{Surface, single_line},
    groups::Sight,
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

pub(super) struct Inks {
    pub grids: Vec<bool>,
    pub lines: Vec<Option<Surface>>,
}

struct Trouble<'a> {
    id: &'a str,
    issues: Vec<Issue<'a>>,
}

impl Editor {
    fn troubles(&self, group: &NodeGroup) -> Vec<Trouble<'_>> {
        let snapshot = &self.worker.snapshot;
        let nodes = snapshot.insides[&group.id].nodes.iter();
        let troubles = nodes.filter_map(|&number| {
            let node = &snapshot.graph.nodes[number];
            let issues = self.issues(&node.id, self.worker.library.get(&node.kind)?);
            let id = &node.id;
            (!issues.is_empty()).then_some(Trouble { id, issues })
        });
        let mut troubles: Vec<_> = troubles.collect();
        troubles.sort_by_key(|trouble| trouble.issues[0].rank());
        troubles
    }

    pub(super) fn flows(&self, wire: &Connection) -> bool {
        let snapshot = &self.worker.snapshot;
        let source = snapshot.routes.source(&wire.from);
        let source = source.filter(|_| snapshot.misfit(&wire.to).is_none());
        source.is_some_and(|source| self.worker.previews.flowing.contains(source))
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
        let register = row()
            .bg(rgb(palette::CREAM))
            .overflow_hidden()
            .px(u(VALUE_PAD))
            .text_size(u(text))
            .text_color(rgb(INK));
        Some(self.editing_register(register, written, scale, cx))
    }

    fn paper_lift(&self, id: &str) -> f32 {
        if !printing()
            && self.drag.is_none()
            && self.wire_source.is_none()
            && self.popup.is_none()
            && self.card_bounds(id).contains(&self.pointer)
        {
            10.
        } else {
            0.
        }
    }

    pub(super) fn group_inks(&self, group: &NodeGroup) -> Inks {
        let mut inks = Inks {
            lines: Vec::new(),
            grids: Vec::new(),
        };
        self.envelope(group).inks(&mut inks);
        if let Some(layout) = self.layouts.get(&group.id) {
            inks.lines.extend(layout.lines().map(|(end, _)| {
                self.worker
                    .previews
                    .displays
                    .get(&end.node)?
                    .line(&end.port)
                    .cloned()
            }));
        }
        let Sight {
            values, picture, ..
        } = self.window_shows(group);
        inks.lines.extend(
            values
                .into_iter()
                .chain([picture])
                .map(|value| value.map(|(_, line)| line.clone())),
        );
        inks
    }

    pub(super) fn group_card(
        &self,
        data: CardData<'_>,
        group: &NodeGroup,
        cx: &mut Context<Self>,
    ) -> Div {
        let scale = data.scale;
        let u = |n| px(n * scale);
        let mut paper = self.fill_envelope(group, 0, data.still);
        paper.comparing = data.marked.is_some();
        let id = &group.id;
        let rim = if self.chosen(data) || self.hauls_to(id) {
            Some(paper::chosen(scale))
        } else {
            self.trouble(id, &[])
                .or_else(|| self.canvas.beams.lights(id).map(|c| rgb(c).into()))
        };
        let lift = if paper.comparing {
            0.
        } else {
            self.paper_lift(id)
        };
        let small = envelope::small(print::scale(scale));
        let behind = drawing(scale, move |bounds, scale, pen| {
            paper.draw(bounds, scale, rim, lift, small, pen)
        })
        .absolute()
        .inset_0()
        .size_full();
        let field = self.name_field(&Input::Name(Target::new(id, "")), 20., scale, cx);
        let high = f32::from(data.layout.bounds.size.height);
        let link = self.worker.fleet.link(id);
        let room = f32::from(data.layout.header.size.width)
            - if link.is_some() {
                145.
            } else if group.independent {
                80.
            } else {
                0.
            };
        let name = field.unwrap_or_else(|| {
            let name = single_line(self.film_waits(id).unwrap_or(&group.name));
            let mut font = gpui::font(fonts::SLAB);
            font.weight = fonts::NAME;
            let caption = layout::caption(&name, [33., 22.], [room; 3], |text, size| {
                self.typography.line(text, size, font.clone()).into()
            });
            let hint = caption.clipped.then(|| self.hint(id, &name)).flatten();
            let line = if caption.lines.len() == 1 { 51. } else { 25. };
            let title = column()
                .relative()
                .items_center()
                .justify_center()
                .font_family(fonts::SLAB)
                .font_weight(fonts::NAME)
                .text_size(u(caption.size))
                .line_height(u(line))
                .text_color(rgb(INK))
                .children(
                    caption
                        .lines
                        .into_iter()
                        .map(|line| one_line(div()).child(line)),
                )
                .children(hint);
            Self::renames(title, id, cx)
        });
        let mut center = data.layout.header.center();
        if link.is_some() {
            center.x += px(16.);
        }
        let title = Bounds::centered_at(center, size(px(room), px(51.)));
        let mut card = self
            .grabbable(column().relative().size_full(), cx)
            .child(behind)
            .child(cards::place(name, scaled(title, scale)))
            .children(self.port_labels(data, false, cx));
        if let Some(film) = self.film_lamp(id, cx) {
            card = card.child(film.absolute().left(u(56.)).bottom(u(41.)));
        }
        if let Some(trouble) = self.troubles(group).first() {
            let node = trouble.id.to_owned();
            let hint = self.hover_tip(
                format!("bookmark:{}", self.spot(id)),
                trouble.issues[0].trace,
            );
            let mark = div()
                .absolute()
                .right(u(35.))
                .top_0()
                .w(u(46.))
                .h(u(76.))
                .cursor_pointer()
                .child(drawing(scale, envelope::bookmark).size_full())
                .children(hint)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.go_to(&node, window.viewport_size());
                        this.inspector = Some(node.clone());
                        cx.notify();
                    }),
                );
            card = card.child(mark);
        }
        if group.independent {
            if let Some((url, _)) = link {
                let hint = self.hover_tip(format!("browser:{}", self.spot(id)), "Open in browser");
                card = card.child(
                    column()
                        .absolute()
                        .left(u(42.))
                        .w(u(102.))
                        .items_center()
                        .justify_center()
                        .top(u(high - 68.))
                        .h(u(48.))
                        .text_size(u(17.).max(px(11.)))
                        .line_height(u(19.).max(px(12.)))
                        .text_color(rgb(INK))
                        .underline()
                        .cursor_pointer()
                        .children(if scale < 0.5 {
                            vec!["↗"]
                        } else {
                            vec!["Open in", "browser"]
                        })
                        .children(hint)
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |_, _, _, cx| {
                                cx.stop_propagation();
                                cx.open_url(&url);
                            }),
                        ),
                );
            }
            let sticker = self.machine_sticker(id, scale, cx);
            card = card.child(
                sticker
                    .absolute()
                    .right(u(37.))
                    .top(u(high - 73.))
                    .w(u(80.))
                    .h(u(58.)),
            );
        }
        if let Some(options) = &group.variants {
            let mut names: Vec<_> = options.names().collect();
            names.sort_unstable();
            let width = (312. / names.len() as f32).clamp(28., 100.);
            let first = names
                .iter()
                .position(|s| **s == options.active)
                .unwrap_or_default();
            let first = first.saturating_sub(5).min(names.len().saturating_sub(11));
            for (i, name) in names.into_iter().skip(first).take(11).enumerate() {
                let selected = name == &options.active;
                let wide = self.typography.line(name, 12., gpui::font(fonts::TEXT));
                let tip = (wide > px(width - 10.))
                    .then(|| self.hover_tip(format!("variant:{}:{name}", self.spot(id)), name));
                let id = id.clone();
                let name = name.clone();
                let tab = row()
                    .absolute()
                    .justify_center()
                    .top(u(86.))
                    .left(u(53. + i as f32 * width))
                    .w(u(width - 2.))
                    .h(u(24.))
                    .px(u(4.))
                    .rounded_t(u(4.))
                    .bg(rgb(if selected {
                        palette::paper(group.paper)
                    } else {
                        palette::CREAM
                    }))
                    .text_color(rgb(INK))
                    .text_size(u(12.))
                    .cursor_pointer()
                    .child(one_line(div()).child(name.clone()))
                    .children(tip.flatten())
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            if !selected {
                                this.change_variant(
                                    Some(id.clone()),
                                    gemma::Change::Pick(name.clone()),
                                );
                                cx.notify();
                            }
                        }),
                    );
                card = card.child(tab);
            }
        }
        card
    }

    pub(super) fn moving_doors(&self, shown: &[&Placed]) -> Vec<String> {
        let snapshot = &self.worker.snapshot;
        if snapshot.graph.groups.is_empty() {
            return vec![];
        }
        let popup = self.plain_popup().and_then(Popup::opened);
        let arrives = |end: &gemma::Endpoint| {
            let Some(inside) = snapshot
                .routes
                .home(&end.node)
                .and_then(|home| snapshot.insides.get(home))
            else {
                return false;
            };
            let mut wires = inside.wires.iter().map(|&i| &snapshot.graph.connections[i]);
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
        let Some(group) = self.worker.snapshot.graph.group(data.id) else {
            return div();
        };
        let slips = self.envelope(group).results(data, self.paper_lift(data.id));
        let lines = data.layout.lines().enumerate();
        let lines = lines.filter_map(|(i, (end, item))| {
            if data.pick.is_some_and(|p| !p.takes()) {
                return None;
            }
            let sign = data.sign;
            let own = self.card_data(&end.node);
            let surface = own.display?.line(&end.port)?;
            let strip = cards::place(div(), scaled(*item, data.scale))
                .bg(rgb(palette::CREAM))
                .rounded(px(1.3 * data.scale));
            let part = self.surface_part(
                CardData { sign, ..own },
                surface,
                item,
                &format!("{spot}.{i}"),
                cx,
            );
            Some(div().absolute().inset_0().child(strip).child(part))
        });
        let lines = div().absolute().inset_0().children(slips).children(lines);
        let lines = lines.children(self.prints(data, cx));
        written(lines, data.scale)
    }

    fn print(
        &self,
        data: CardData<'_>,
        (node, surface): (&str, &Surface),
        share: f32,
        corner: Pos,
        cx: &mut Context<Self>,
    ) -> Div {
        let whole = Bounds::new(
            corner.map(|at| at / share),
            size(px(surface.width), px(surface.height)),
        );
        let own = CardData {
            sign: data.sign,
            scale: data.scale * share,
            ..self.card_data(node)
        };
        let path = format!(
            "{}.window{}.{}",
            self.spot(data.id),
            f32::from(corner.x),
            f32::from(corner.y)
        );
        self.surface_part(own, surface, &whole, &path, cx)
    }

    fn prints(&self, data: CardData<'_>, cx: &mut Context<Self>) -> Vec<Div> {
        let Some(group) = self.worker.snapshot.graph.group(data.id) else {
            return vec![];
        };
        let room = data.layout.result_area();
        let Sight {
            picture,
            mut values,
            output,
        } = self.window_shows(group);
        values.truncate(data.layout.ports.outputs.len());
        let mut image = room;
        if let Some((_, surface)) = picture.filter(|_| output) {
            let rows = values
                .iter()
                .enumerate()
                .filter_map(|(i, value)| value.map(|_| i));
            let sides = size(px(surface.width), px(surface.height));
            image = data.layout.picture_area(sides, rows, group.independent);
        } else if let Some(last) = values.iter().rposition(Option::is_some) {
            let low = data.layout.ports.offset(false, last).y + px(layout::PORT_STEP * 0.5);
            if picture.is_some() && room.bottom() - low < px(55.) {
                image.size.width *= 0.52;
            } else {
                image.size.height = room.bottom() - low;
                image.origin.y = low;
            }
        }
        let mut prints = vec![];
        let mut fit = |(node, surface): (&str, &Surface), space: Bounds<Pixels>, limit: f32| {
            let sides = size(px(surface.width), px(surface.height));
            let share = (space.size.height / sides.height)
                .min(space.size.width / sides.width)
                .min(limit);
            let shown = Bounds::centered_at(space.center(), sides.map(|side| side * share));
            prints.push(self.print(data, (node, surface), share, shown.origin, cx));
        };
        for (i, value) in values.into_iter().enumerate() {
            if data.pick.is_none_or(Pick::takes)
                && let Some(value) = value
            {
                let y = data.layout.ports.offset(false, i).y;
                let mut slot = Bounds::new(
                    point(room.left(), y - px(layout::PORT_STEP * 0.5)),
                    size(room.size.width, px(layout::PORT_STEP)),
                );
                if picture.is_some() && image.intersects(&slot) {
                    let left = image.right() + if output { px(layout::GAP) } else { px(0.) };
                    slot.size.width = room.right() - left;
                    slot.origin.x = left;
                }
                fit(value, slot, 1.25);
            }
        }
        if data.pick.is_none_or(Pick::takes)
            && let Some(value) = picture
        {
            fit(value, image, if output { f32::INFINITY } else { 1.25 });
        }
        prints
    }

    pub(super) fn end_card(&self, data: CardData<'_>, cx: &mut Context<Self>) -> Div {
        let scale = data.scale;
        let (group, input) = match self.place_of(data.id) {
            Some(Place::Inlet(group)) => (group, false),
            Some(Place::Outlet(group)) => (group, true),
            _ => return div(),
        };
        let slot = if input {
            data.spec.inputs.len()
        } else {
            data.spec.outputs.len()
        };
        if slot == 0 && self.visit.is_some() {
            return div();
        }
        let color = palette::paper(group.paper);
        let rim = self
            .chosen(data)
            .then(|| paper::chosen(scale))
            .or_else(|| self.trouble(data.id, &[]));
        self.grabbable(column().size_full(), cx)
            .child(
                drawing(scale, move |bounds, scale, pen| {
                    envelope::terminal(bounds, scale, !input, color, rim, pen);
                })
                .absolute()
                .size_full(),
            )
            .children(self.port_labels(data, true, cx))
            .when(self.visit.is_none(), |card| {
                card.child(self.spare_row(data, input, slot))
            })
    }

    pub(super) fn chosen(&self, data: CardData<'_>) -> bool {
        self.marks(data.id, || self.card_bounds(data.id))
    }

    pub(super) fn trail(&self, broad: bool, cx: &mut Context<Self>) -> Option<Div> {
        let open: Vec<_> = self.levels.groups().map(str::to_owned).collect();
        let current = open.last()?;
        let graph = &self.worker.snapshot.graph;
        let paper = palette::paper(graph.group(current).map_or(0, |group| group.paper));
        let [passed, last] = if broad { [140., 180.] } else { [64., 120.] };
        let name = |id: &str| graph.group(id).map_or("", |group| group.name.as_str());
        let clock = |id: &str| {
            graph
                .group(id)
                .filter(|group| group.independent)
                .map(|_| super::art::picture(self.beside(id), 17.))
        };
        let slash = || div().flex_none().text_color(rgb(FADED)).child("/");
        let mut trail = row().min_w_0().gap(px(2.)).text_size(px(14.)).child(
            row()
                .relative()
                .size(px(32.))
                .flex_none()
                .justify_center()
                .rounded_full()
                .cursor_pointer()
                .hover(|s| s.bg(rgb(CREASE)))
                .child(symbol("back.svg", px(15.), INK))
                .children(self.hover_tip("back".into(), "Back (Esc)"))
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
                .h(px(32.))
                .px(px(8.))
                .rounded_full()
                .cursor_pointer()
                .text_color(rgb(FADED))
                .hover(|s| s.bg(rgb(CREASE)).text_color(rgb(INK)))
                .child(
                    one_line(div())
                        .max_w(px(passed))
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
        let field = self.name_field(&Input::Name(Target::new(current, "")), 14., 1., cx);
        let rename = current.clone();
        let field = field.map(|field| {
            field
                .w(px(last))
                .h(px(32.))
                .px(px(9.))
                .border_color(rgb(INK))
                .rounded_full()
        });
        let here = field.unwrap_or_else(|| {
            row()
                .min_w_0()
                .h(px(32.))
                .ml(px(4.))
                .px(px(12.))
                .rounded_full()
                .cursor(CursorStyle::IBeam)
                .font_weight(FontWeight::MEDIUM)
                .gap(px(4.))
                .children(clock(current))
                .bg(rgb(paper))
                .hover(move |s| s.bg(rgb(palette::blend(paper, 0xffffff, 0.3))))
                .child(
                    one_line(div())
                        .max_w(px(last))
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
