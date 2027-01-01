use super::{
    board::{band, edge, square, title_line, write},
    plan::{Grid, UNDER},
    *,
};
use crate::editor::{
    catalog::{Library, NodeKind},
    sources::{home_of, split},
    stash::nodes::SHELF,
};
use gemma::{Interface, Role, Shape};
use std::ops::Range;

const AHEAD: f32 = 0.5;
const NEAR: f32 = 40.;
const CANVAS: &str = "On the canvas";
const PORT: f32 = 16.;

const PORTS: &str = "Ports";
const TROUBLE: &str = "Trouble";
const READY: &str = "Ready-made";
const CHANNELS: &str = "Channels";
const SIMILAR: &str = "Similar";

struct Spread {
    preview: f32,
    margin: f32,
    width: f32,
}

pub(super) fn stacked(space: &Space) -> bool {
    space.width < 660. || space.height < 360.
}

fn spread(space: &Space) -> Spread {
    let margin = if space.small() {
        INSET
    } else if space.large() {
        PAGE_MARGIN
    } else {
        SECTION
    };
    let wide = space.width.min(2160.);
    let preview = if stacked(space) {
        0.
    } else {
        (wide * 0.4).round()
    };
    let width = (wide - preview - 2. * margin).max(1.);
    Spread {
        preview,
        margin,
        width,
    }
}

fn package_width(space: &Space) -> f32 {
    (space.width - 2. * spread(space).margin).max(1.)
}

pub(super) fn hero(space: &Space) -> gpui::Size<Pixels> {
    let Spread {
        preview, margin, ..
    } = spread(space);
    let (preview, tall) = if preview == 0. {
        (space.width - 2. * margin, 300.)
    } else {
        (preview, (space.height - 128.).max(1.) * 0.72)
    };
    let width = (preview - 2. * margin).min(tall).max(1.);
    let scale = space.pixels.max(0.1);
    let width = (width * scale).floor();
    let height = (width * 2. / 3.).round();
    size(px(width / scale), px(height / scale))
}

fn saying(space: &Space) -> Text {
    if space.small() {
        Text::BODY
    } else if space.large() {
        Text::LARGE_LEAD
    } else {
        Text::LEAD
    }
}

pub(super) fn told(words: impl Into<String>, Text { size, line }: Text) -> Div {
    let words = div().child(words.into());
    words.text_size(px(size)).line_height(px(line))
}

fn ended(words: &str) -> String {
    let words = words.trim();
    match words.ends_with(['.', '!', '?']) || words.is_empty() {
        true => words.to_owned(),
        false => format!("{words}."),
    }
}

fn plus(color: u32) -> Div {
    let bar = || div().absolute().rounded_full().bg(rgb(color));
    div()
        .relative()
        .flex_none()
        .size(px(14.))
        .child(bar().left_0().right_0().top(px(5.75)).h(px(2.5)))
        .child(bar().top_0().bottom_0().left(px(5.75)).w(px(2.5)))
}

fn circle(color: u32, size: f32) -> Div {
    div()
        .flex_none()
        .size(px(size))
        .rounded_full()
        .border(px(size * 0.2))
        .border_color(rgb(color))
        .bg(rgb(palette::SOCKET))
}

fn tone(ring: Ring) -> u32 {
    ring.color().unwrap_or(palette::OPTIONAL)
}

struct Port {
    color: u32,
    name: String,
    kind: Option<String>,
    words: Option<String>,
}

fn sockets(interface: &Interface, input: bool, sent: Option<&Shape>, saved: bool) -> Vec<Port> {
    let ports = if input {
        &interface.inputs
    } else {
        &interface.outputs
    };
    let ports = ports.iter();
    let mut ports: Vec<_> = ports
        .filter(|(name, _)| interface.owner(input, name).is_none())
        .collect();
    for (name, group) in interface.groups.iter().filter(|_| input) {
        ports.insert(group.row.min(ports.len()), (name, &group.shape));
    }
    let port = |(name, shape): (&String, &Shape)| {
        let shape = sent.filter(|_| !input).unwrap_or(shape);
        let ring = match input {
            true => Ring::input(interface.role(name), false),
            false => Ring::output(false),
        };
        let label = interface.label(input, name);
        Port {
            color: tone(ring),
            name: label.to_owned(),
            kind: gemma::words::kind_of(label, shape),
            words: interface.words(input, name).map(ended),
        }
    };
    ports
        .into_iter()
        .filter(|(name, _)| !saved || !interface.covers(input, name))
        .map(port)
        .collect()
}

pub fn facts(library: &Library, labels: &stock::Labels) -> serde_json::Value {
    let id = |key: &str| split(key).1.to_owned();
    let side = |node: &NodeKind, input| -> Vec<_> {
        let ports = sockets(&node.interface, input, None, false).into_iter();
        let port = |port: Port| {
            let color = format!("#{:06x}", port.color);
            serde_json::json!({
                "name": port.name, "color": color, "kind": port.kind, "words": port.words,
            })
        };
        ports.map(port).collect()
    };
    let node = |(key, node): (&String, &Arc<NodeKind>)| {
        let about = &node.metadata;
        let similar = stock::kin(library, labels, Wish::Any, key).into_iter();
        let similar: Vec<_> = similar.take(8).map(|item| id(&item.kind)).collect();
        let told = serde_json::json!({
            "name": about.name,
            "about": ended(&about.description),
            "tags": about.tags,
            "inputs": side(node, true),
            "outputs": side(node, false),
            "similar": similar,
        });
        (id(&node.stem), told)
    };
    let nodes = library.iter().filter(|(_, node)| node.listed);
    serde_json::Value::Object(nodes.map(node).collect())
}

fn port_list(ports: Vec<Port>, width: f32, large: bool) -> Div {
    let size = if large {
        Text::LEAD.size
    } else {
        Text::BODY.size
    };
    let line = size + 7.;
    let labels = (width * 0.39).min(320.);
    let entry = |port: Port| {
        let name = write(port.name, text(size, line));
        let kind = port.kind.map(|kind| {
            told(kind, text(size - 1., line))
                .max_w_full()
                .text_color(rgb(FADED))
        });
        let label = row()
            .items_start()
            .gap(px(FORM_GAP))
            .child(circle(port.color, PORT).mt(px((line - PORT) / 2.)))
            .child(
                row()
                    .flex_1()
                    .min_w_0()
                    .flex_wrap()
                    .items_baseline()
                    .gap_x(px(8.))
                    .child(name)
                    .children(kind),
            );
        let description = port.words.map(|words| {
            let words = told(words, text(size, line)).min_w_0();
            if width < 480. {
                words.ml(px(PORT + 10.))
            } else {
                words.flex_1()
            }
        });
        let entry = if width < 480. {
            column().child(label)
        } else {
            row()
                .items_start()
                .gap(px(INSET))
                .child(label.w(px(labels)).flex_none())
        };
        entry
            .flex_none()
            .py(px(FORM_GAP))
            .border_b_1()
            .border_color(rgb(RULE))
            .children(description)
    };
    column().children(ports.into_iter().map(entry))
}

fn legend(interface: &Interface, saved: bool) -> Div {
    let roles = [
        (Role::Required, "has to be wired"),
        (Role::Override, "can also be set on the node"),
        (Role::Optional, "can stay free"),
    ];
    let mut roles: Vec<_> = roles.into_iter().collect();
    roles.retain(|(known, _)| {
        let mut names = interface.inputs.keys().chain(interface.groups.keys());
        names
            .any(|name| (!saved || !interface.covers(true, name)) && interface.role(name) == *known)
    });
    let entry = |(role, words): (Role, &str)| {
        let color = tone(Ring::input(role, false));
        let words = told(words, Text::CAPTION);
        row()
            .gap(px(SMALL_GAP))
            .child(circle(color, 12.))
            .child(words)
    };
    row()
        .flex_wrap()
        .gap_x(px(INSET))
        .gap_y(px(4.))
        .mt(px(FORM_GAP))
        .text_color(rgb(FADED))
        .children(roles.into_iter().map(entry))
}

impl Showroom {
    fn warn(&mut self, key: &str, wrong: bool) {
        let before = self.sound.replace((key.to_owned(), !wrong));
        self.alarm |= wrong && before == Some((key.to_owned(), true));
    }

    pub(super) fn show_trouble(&mut self) -> bool {
        let Some(at) = self.seen.get(TROUBLE).filter(|_| self.alarm) else {
            return self.alarm;
        };
        let room = f32::from(self.leaf.bounds().size.height);
        if !(self.leafed..self.leafed + room).contains(at) {
            self.travel
                .go(at - NEAR, f32::from(self.leaf.max_offset().y));
        }
        self.alarm = false;
        true
    }

    fn near(&self) -> Range<f32> {
        let room = f32::from(self.leaf.bounds().size.height).max(self.space.height);
        self.leafed - room * AHEAD..self.leafed + room * (1. + AHEAD)
    }

    fn near_rows(&self, part: &str, rows: usize, down: f32) -> Range<usize> {
        let near = self.near();
        let top = self.seen.get(part).copied();
        let from = top.map_or(0., |top| (near.start - top) / down);
        let to = (near.end - top.unwrap_or(0.)) / down;
        let to = (to.max(1.).ceil() as usize).min(rows);
        (from.max(0.) as usize).min(to)..to
    }

    pub(super) fn reach_variants(&mut self) -> bool {
        if self.ahead == 0 || self.unread || self.reading.is_some() {
            return false;
        }
        self.ahead -= 1;
        if self.ahead == 0
            && let Some(at) = self.seen.get(READY).or(self.seen.get(CHANNELS))
        {
            let most = f32::from(self.leaf.max_offset().y);
            self.travel.go(at - NEAR, most);
        }
        true
    }
}

impl Editor {
    pub(super) fn sheet(&mut self, now: Instant, cx: &mut Context<Self>) -> Div {
        let space = self.showroom.space;
        let offset = (self.showroom.travel.at(now) * space.pixels).round() / space.pixels;
        self.showroom.leaf.set_offset(pos(0., -offset));
        self.showroom.leafed = offset;
        let page = self.showroom.read.clone();
        let left = self.showroom.pages.sheet;
        let turned = self.showroom.turned.at(now);

        let sheet = div()
            .absolute()
            .top(px(BAR))
            .bottom_0()
            .left(px(left))
            .w(px(space.width))
            .bg(rgb(CREAM))
            .text_color(rgb(INK))
            .flex()
            .justify_center();
        if let Page::Node(key) = &page
            && let Some(item) = self.item(key)
        {
            let sheet = sheet.child(self.node_page(&item, cx));
            let Some(previous) = self.showroom.previous.clone() else {
                return sheet;
            };
            let x = left - space.width * turned;
            let old = self.frozen(previous, x, left);
            return old.child(sheet.left(px(x + space.width)));
        }
        if let Some(gone) = self.showroom.gone.clone() {
            return self.frozen(gone, left, left);
        }
        let inner = matches!(page, Page::Package(_));
        let (name, face, actions, content) = match page {
            Page::Package(name) => {
                let (actions, content) = self.package_page(&name, cx);
                (self.package_name(&name), tint(&name), actions, content)
            }
            Page::Packages => {
                let (actions, content) = self.package_list(cx);
                ("Packages".into(), None, actions, content)
            }
            _ => return sheet,
        };
        let nav = row()
            .justify_between()
            .child(self.back_button(inner, cx))
            .child(actions);
        let header = self.page_heading(nav, &name, face);
        let body = self.article(header, content, package_width(&space));
        sheet.child(passage::fading(body, turned))
    }

    fn page_heading(&self, nav: Div, name: &str, face: Option<u32>) -> (Div, Div) {
        let space = &self.showroom.space;
        let title = band(name, face.unwrap_or(CREASE), space.title());
        (nav, title)
    }

    fn article(&self, (header, title): (Div, Div), page: Div, width: f32) -> Div {
        let room = &self.showroom;
        let margin = spread(&room.space).margin;
        let most = f32::from(room.leaf.max_offset().y);
        let article = div()
            .id("library-sheet")
            .absolute()
            .inset_0()
            .px(px(margin))
            .overflow_hidden()
            .track_scroll(&room.leaf)
            .child(
                column()
                    .pt(px(INSET))
                    .child(title.flex_none())
                    .child(page.flex_none().pt(px(PAD)).pb(px(margin))),
            );
        column()
            .h_full()
            .w(px(width + 2. * margin))
            .min_w_0()
            .child(header.flex_none().mx(px(margin)).pt(px(margin)))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(article)
                    .children(room.travel.bar(most)),
            )
    }

    fn frozen(&self, kept: Rc<gpui::FrozenPaint>, x: f32, left: f32) -> Div {
        let space = self.showroom.space;
        let clip = Bounds::new(pos(left, BAR), size(px(space.width), px(space.height)));
        let old = canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                window.with_placing(1., pos(x, 0.), clip, |window| {
                    window.paint_frozen(&kept, |_| ());
                });
            },
        );
        let old = old.absolute().inset_0();
        div().absolute().inset_0().child(old)
    }

    fn back_button(&self, inner: bool, cx: &Context<Self>) -> Div {
        let text = if inner { "Packages" } else { "Library" };
        row()
            .flex_none()
            .h(px(palette::FIELD))
            .px(px(PAD))
            .gap(px(SPACE))
            .rounded(px(CONTROL_RADIUS))
            .text_color(rgb(INK))
            .bg(rgb(IVORY))
            .child(outline(CONTROL_RADIUS, RULE))
            .hover(|s| s.bg(rgb(CREASE)))
            .cursor_pointer()
            .relative()
            .child(bar::measured(self.aimed.leave.clone()))
            .child(symbol("back.svg", px(16.), INK))
            .child(bold(text, palette::HEADING))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    this.focus_search(window, cx);
                    this.page_back();
                    this.redraw(cx);
                }),
            )
    }

    fn node_heading(&self, item: &Item, cx: &Context<Self>) -> (Div, Div) {
        let project = &self.worker.snapshot.project;
        let node = self.worker.library.get(&item.kind);
        let package = node
            .map(|node| split(&node.stem).0)
            .or_else(|| item.ware.as_ref()?.saved.package.as_deref())
            .unwrap_or(SHELF);
        let face = tint(package);
        let base = node.filter(|node| item.ware.is_some() && node.listed);
        let name = match base {
            Some(node) => node.metadata.name.clone(),
            None if item.kind.is_empty() => "Group".into(),
            None => Sign::new(package, &project.labels).name,
        };
        let (package, kind) = (package.to_owned(), item.kind.clone());
        let to_node = base.is_some();
        let chip = row()
            .h(px(palette::FIELD))
            .min_w_0()
            .px(px(PAD))
            .gap(px(SPACE))
            .rounded(px(CONTROL_RADIUS))
            .text_color(rgb(FADED))
            .cursor_pointer()
            .hover(|s| s.bg(rgb(CREASE)).text_color(rgb(INK)))
            .child(square(tint(&package), FADED))
            .child(one_line(bold(name, palette::HEADING)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    if to_node {
                        this.focus_search(window, cx);
                        this.showroom.turn_to(Page::Node(kind.clone()));
                        this.redraw(cx);
                    } else {
                        this.jump_to_package(&package, window, cx);
                    }
                }),
            );
        let nav = row()
            .child(self.back_button(false, cx))
            .child(row().flex_1().min_w_0().child(chip))
            .child(self.act(item, cx));
        self.page_heading(nav, &item.name, face)
    }

    pub(super) fn mark(&self, on: On, key: &str) -> gpui::Canvas<()> {
        let (drawn, spot) = (self.showroom.drawn.clone(), (on, key.into()));
        let note = move |bounds, _: &mut Window, _: &mut App| {
            drawn.borrow_mut().insert(spot.clone(), bounds);
        };
        canvas(note, |_, (), _, _| {}).absolute().size_full()
    }

    fn section_title(&self, name: &str) -> Div {
        row()
            .flex_none()
            .gap(px(INSET))
            .child(title_line(name, self.showroom.space.row()))
            .child(div().flex_1().h(px(1.)).bg(rgb(RULE)))
    }

    pub(super) fn block(&self, name: &str) -> Div {
        column()
            .relative()
            .flex_none()
            .mt(px(SECTION))
            .gap(px(PAD))
            .child(self.mark(On::Part, name))
            .child(self.section_title(name))
    }

    fn preview(&mut self, item: &Item, parts: Vec<&'static str>, cx: &mut Context<Self>) -> Div {
        let space = self.showroom.space;
        let Spread {
            preview,
            margin,
            width,
        } = spread(&space);
        let extent = hero(&space);
        let stacked = preview == 0.;
        let preview = if stacked { width } else { preview };
        let links = !stacked && parts.len() > 1 && self.showroom.leaf.max_offset().y > px(0.);
        let picture = self.demo_of(item).is_some()
            || item
                .ware
                .as_ref()
                .is_some_and(|ware| ware.saved.cards.len() > 1 || ware.trouble.is_some());
        let grab = self.placement_issue(item).is_none();
        let demo = picture.then(|| {
            let spot = (On::Hero, item.key.clone());
            let action = self.example_of(item).cloned().map(|example| {
                let over = self
                    .showroom
                    .over
                    .as_ref()
                    .is_some_and(|(at, _)| *at == spot);
                if over {
                    self.ask_cast(&example, cx);
                }
                row()
                    .absolute()
                    .bottom(px(10.))
                    .right(px(10.))
                    .h(px(34.))
                    .px(px(10.))
                    .gap(px(7.))
                    .rounded_full()
                    .bg(rgb(if over { YELLOW } else { CREAM }))
                    .cursor_pointer()
                    .child(self.mark(On::Example, &item.key))
                    .child(plus(INK))
                    .when(over, |s| s.child(bold("Place example", 14.)))
            });
            self.demo_picture(&spot, item, extent, cx)
                .rounded(px(SHEET_RADIUS))
                .when(grab, |s| s.cursor_grab())
                .child(self.mark(On::Hero, &item.key))
                .child(edge(RULE))
                .children(action)
        });
        let top = if picture {
            margin + f32::from(extent.height) + margin
        } else {
            margin
        };
        let above = top + space.row().line;
        let bottom = if parts.len() > 1 { 56. } else { margin };
        let height = if stacked { above + 240. } else { space.height };
        let room = size(px(preview), px((height - above - bottom).max(1.)));
        let card = self.stand((On::Card, item), room, margin.min(space.height * 0.03), cx);
        let card = card.map(|(node, bounds)| {
            let hit = cards::place(div(), bounds)
                .when(grab, |s| s.cursor_grab())
                .child(self.mark(On::Card, &item.key));
            div()
                .absolute()
                .top(px(above))
                .w_full()
                .h(room.height)
                .child(node)
                .child(hit)
        });
        column()
            .relative()
            .h(px(height))
            .w(px(preview))
            .flex_none()
            .overflow_hidden()
            .when(!stacked, |s| {
                s.child(div().absolute().left_0().h_full().w(px(1.)).bg(rgb(RULE)))
            })
            .child(column().items_center().pt(px(margin)).children(demo))
            .when(card.is_some(), |s| {
                s.child(
                    self.section_title(CANVAS)
                        .absolute()
                        .left(px(margin))
                        .right(px(margin))
                        .top(px(top)),
                )
            })
            .children(card)
            .when(links, |s| s.child(self.contents(parts, cx)))
    }

    fn node_page(&mut self, item: &Item, cx: &mut Context<Self>) -> Div {
        let mut parts = vec![];
        let space = self.showroom.space;
        let width = spread(&space).width;
        let node = self.worker.library.get(&item.kind).cloned();
        let ware = item.ware.as_ref();
        let trouble = ware.and_then(|ware| ware.trouble.clone().or(ware.broken.clone()));
        let trouble = trouble.or_else(|| {
            let node = node.as_ref()?;
            self.fault_of(node)
        });
        self.showroom.warn(&item.key, trouble.is_some());
        let about = match (&item.ware, &node) {
            (Some(ware), _) => self.saved_words(&ware.saved),
            (None, Some(node)) => ended(&node.metadata.description),
            _ => String::new(),
        };
        let ports = self.page_ports(item, node.as_deref(), width);
        parts.extend(ports.is_some().then_some(PORTS));
        let mut page = column()
            .flex_none()
            .when(!about.is_empty(), |s| {
                s.child(
                    told(about, saying(&space))
                        .flex_none()
                        .max_w(px(saying(&space).size * 42.)),
                )
            })
            .children(trouble.map(|error| {
                warning(ended(&error))
                    .relative()
                    .items_start()
                    .flex_none()
                    .pt(px(PAD))
                    .text_size(px(Text::BODY.size))
                    .child(self.mark(On::Part, TROUBLE))
            }))
            .when(stacked(&space), |s| s.child(self.preview(item, vec![], cx)))
            .children(ports);
        let made = self.showroom.rack.kinds.get(&item.kind);
        let made = made.map_or(&[][..], Vec::as_slice);
        let grid = space.grid(width, if space.large() { 218. } else { 158. }, 2);
        let ready = made.iter().filter(|ware| ware.saved.channel.is_none());
        let (ready, all) = (ready.count(), made.len());
        for (name, made) in [(READY, 0..ready), (CHANNELS, ready..all)] {
            if made.is_empty() || item.kind.is_empty() {
                continue;
            }
            parts.push(name);
            let ware = |this: &Self, at: usize| {
                let ware = this.showroom.rack.kinds.get(&item.kind)?;
                Some(Item::saved(ware.get(made.start + at)?, &item.kind))
            };
            let tiles = self.sheet_tiles((name, made.len()), ware, grid, cx);
            page = page.child(self.block(name).child(tiles));
        }
        let kin = self.similar(item, 2 * grid.columns);
        if !kin.is_empty() {
            parts.push(SIMILAR);
            let nodes = self.related_nodes(kin, cx);
            page = page.child(self.block(SIMILAR).child(nodes));
        }
        let preview = (!stacked(&space)).then(|| self.preview(item, parts, cx));
        let body = self.article(self.node_heading(item, cx), page, width);
        row().h_full().child(body).children(preview)
    }

    pub(super) fn fault_of(&self, node: &NodeKind) -> Option<String> {
        let home = home_of(&self.worker.snapshot.project, &node.stem);
        Some(trace::brief(&node.rejected.as_ref()?.trace, &home))
    }

    pub(super) fn sheet_grid(&self) -> Grid {
        let space = &self.showroom.space;
        space.grid(
            package_width(space),
            if space.large() { 210. } else { 150. },
            3,
        )
    }

    fn page_ports(&self, item: &Item, node: Option<&NodeKind>, width: f32) -> Option<Div> {
        let cast = self.showroom.rack.state(item).and_then(|saved| {
            let alone = matches!(self.picker, Some(Picker::Swap(_)));
            Some(self.cast(saved)?.interface(alone))
        });
        let interface = cast.or(node.map(|node| &node.interface))?;
        let sent = item.ware.as_ref();
        let sent = sent.and_then(|ware| self.sent_to(&ware.saved));
        let saved = item.ware.is_some();
        let [ins, outs] =
            [true, false].map(|input| sockets(interface, input, sent.as_ref(), saved));
        if ins.is_empty() && outs.is_empty() {
            return None;
        }
        let large = self.showroom.space.large();
        let across = width >= 536. && !ins.is_empty() && !outs.is_empty();
        let width = if across {
            (width - SECTION) / 2.
        } else {
            width
        };
        let side = |name: &str, ports: Vec<Port>| {
            (!ports.is_empty()).then(|| {
                column()
                    .flex_none()
                    .w(px(width))
                    .child(self.section_title(name))
                    .child(port_list(ports, width, large))
            })
        };
        let inputs = if ins.len() == 1 { "Input" } else { "Inputs" };
        let outputs = if outs.len() == 1 { "Output" } else { "Outputs" };
        let ins = side(inputs, ins).map(|list| list.child(legend(interface, saved)));
        let outs = side(outputs, outs);
        let lists = if across {
            row().items_start()
        } else {
            column()
        };
        Some(
            lists
                .relative()
                .flex_none()
                .mt(px(SECTION))
                .gap(px(SECTION))
                .child(self.mark(On::Part, PORTS))
                .children(ins)
                .children(outs),
        )
    }

    fn similar(&mut self, item: &Item, most: usize) -> Vec<Item> {
        let known = self.showroom.kin.as_ref();
        if known.is_none_or(|(kind, _)| *kind != item.kind) {
            let want = self.wanted().filter(|_| self.laid.is_some());
            let wish = want.as_ref().map_or(Wish::Any, Wish::Seat);
            let labels = &self.worker.snapshot.project.labels;
            let mut kin = stock::kin(&self.worker.library, labels, wish, &item.kind);
            kin.truncate(24);
            self.showroom.kin = Some((item.kind.clone(), kin));
        }
        let kin = self.showroom.kin.as_ref().map(|(_, kin)| kin.iter());
        kin.into_iter().flatten().take(most).cloned().collect()
    }

    fn sheet_picture(
        &mut self,
        item: &Item,
        extent: gpui::Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> Div {
        let spot = (On::Sheet, item.key.clone());
        let over = self
            .showroom
            .over
            .as_ref()
            .is_some_and(|(at, _)| *at == spot);
        let edge = edge(RULE).when(over, |s| s.border_2().border_color(rgb(FOCUS)));
        self.demo_picture(&spot, item, extent, cx)
            .rounded(px(SHEET_RADIUS))
            .child(self.mark(On::Sheet, &item.key))
            .child(edge)
    }

    fn related_nodes(&mut self, items: Vec<Item>, cx: &mut Context<Self>) -> Div {
        let space = &self.showroom.space;
        let size = if space.large() {
            Text::LEAD.size
        } else {
            Text::BODY.size
        };
        let high = (space.height * 0.086).round().clamp(54., 112.);
        let extent = gpui::size(px(high * 1.5), px(high));
        let near = self.showroom.near();
        let entry = |item: Item| {
            let known = self.showroom.rows.get(&item.key).cloned();
            let far = known.filter(|row| row.end < near.start || row.start > near.end);
            if let Some(far) = far {
                let blank = div().relative().flex_none().h(px(far.end - far.start));
                return blank.child(self.mark(On::Entry, &item.key));
            }
            let picture = self.sheet_picture(&item, extent, cx);
            let description = self
                .worker
                .library
                .get(&item.kind)
                .map(|node| ended(&node.metadata.description))
                .filter(|text| !text.is_empty());
            let label = column()
                .min_w_0()
                .flex_1()
                .gap(px(2.))
                .child(one_line(write(
                    item.name.clone(),
                    text(size + 1., size + 7.),
                )))
                .children(description.map(|words| {
                    told(words, text(size, size + 6.))
                        .text_color(rgb(FADED))
                        .line_clamp(2)
                }));
            row()
                .relative()
                .flex_none()
                .gap(px(INSET))
                .rounded(px(CONTROL_RADIUS))
                .mx(px(-SPACE))
                .p(px(SPACE))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(palette::HOVER)))
                .child(self.mark(On::Entry, &item.key))
                .child(picture)
                .child(label)
        };
        column()
            .mt(px(-SPACE))
            .children(items.into_iter().map(entry))
    }

    pub(super) fn sheet_tiles(
        &mut self,
        (part, count): (&str, usize),
        item: impl Fn(&Self, usize) -> Option<Item>,
        grid: Grid,
        cx: &mut Context<Self>,
    ) -> Div {
        let rows = count.div_ceil(grid.columns);
        let near = self.showroom.near_rows(part, rows, grid.down);
        let blank = |rows: usize| div().flex_none().h(px(rows as f32 * grid.down));
        let shown = near.start * grid.columns..count.min(near.end * grid.columns);
        let items: Vec<_> = shown.filter_map(|at| item(self, at)).collect();
        let extent = grid.picture;
        let name = self.showroom.space.name();
        let tile = |item: Item| {
            let picture = self.sheet_picture(&item, extent, cx);
            column()
                .relative()
                .flex_none()
                .w(extent.width)
                .cursor_pointer()
                .child(self.mark(On::Entry, &item.key))
                .child(picture)
                .child(self.item_name(&item, name).mt(px(UNDER)))
        };
        let tiles = row()
            .items_start()
            .flex_wrap()
            .gap_x(px(plan::GAP))
            .gap_y(px(plan::LINE))
            .children(items.into_iter().map(tile));
        column()
            .flex_none()
            .child(blank(near.start))
            .child(tiles.flex_none())
            .child(blank(rows - near.end))
    }

    fn act(&self, item: &Item, cx: &Context<Self>) -> Div {
        match self.placement_issue(item) {
            Some(words) => {
                told(words, text(Text::BODY.size, palette::FIELD)).text_color(rgb(FADED))
            }
            None => self.place_button(&item.key, matches!(self.picker, Some(Picker::Swap(_))), cx),
        }
    }

    fn contents(&self, parts: Vec<&'static str>, cx: &Context<Self>) -> Div {
        let room = &self.showroom;
        let most = f32::from(room.leaf.max_offset().y);
        let current = if room.leafed > 0. && room.leafed >= most - 4. {
            parts.last().copied()
        } else {
            let above = |name: &&&str| {
                room.seen
                    .get(**name)
                    .is_some_and(|at| *at <= room.leafed + 100.)
            };
            parts
                .iter()
                .rfind(above)
                .copied()
                .or_else(|| parts.first().copied())
        };
        let part = |name: &'static str| {
            let on = current == Some(name);
            row()
                .h(px(ENTRY_HEIGHT))
                .px(px(PAD))
                .rounded(px(CONTROL_RADIUS))
                .cursor_pointer()
                .text_color(rgb(FADED))
                .when(!on, |s| s.hover(|s| s.bg(rgb(CREASE))))
                .when(on, |s| s.bg(rgb(CREASE)).text_color(rgb(INK)))
                .child(one_line(bold(name, palette::HEADING)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.focus_search(window, cx);
                        let room = &mut this.showroom;
                        let most = f32::from(room.leaf.max_offset().y);
                        if let Some(at) = room.parts().get(name) {
                            let near = *at < f32::from(room.leaf.bounds().size.height) * 0.5;
                            let goal = if name == PORTS && near { 0. } else { at - 12. };
                            room.travel.go(goal, most);
                        }
                        this.redraw(cx);
                    }),
                )
        };
        row()
            .absolute()
            .bottom(px(PAD))
            .left_0()
            .right_0()
            .justify_center()
            .gap(px(SMALL_GAP))
            .children(parts.into_iter().map(part))
    }

    fn place_button(&self, key: &str, swaps: bool, cx: &Context<Self>) -> Div {
        let key = key.to_owned();
        let (text, sign) = if swaps {
            (
                "Replace",
                symbol("swap.svg", px(17.), INK).into_any_element(),
            )
        } else {
            ("Place", plus(INK).into_any_element())
        };
        action(YELLOW)
            .child(sign)
            .child(bold(text, palette::HEADING))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.place_node(&key, window, cx);
                }),
            )
    }

    fn saved_words(&self, saved: &Saved) -> String {
        if !saved.about.is_empty() {
            return ended(&saved.about);
        }
        if saved.channel.is_some() {
            return "Tuned to this channel.".into();
        }
        if saved.is_group() {
            let insides = self.insides(saved);
            return insides.map_or("An empty group.".into(), |names| format!("With {names}."));
        }
        let mut cards = saved.cards.iter();
        let grouped = cards.any(|card| card.main && card.kind.is_none());
        match (self.company(saved), grouped) {
            (Some(names), false) => format!("Comes with {names}, connected as they were."),
            (Some(names), true) => {
                format!("Comes in its group and with {names}, connected as they were.")
            }
            (None, true) => "Comes in its group, with everything in it.".into(),
            (None, false) => "Settings of this node, without other nodes.".into(),
        }
    }
}
