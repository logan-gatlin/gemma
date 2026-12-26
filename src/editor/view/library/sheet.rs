use super::{
    board::{edge, square, write, write_line},
    plan::{Grid, Text, UNDER},
    *,
};
use crate::editor::{
    catalog::{Destination, Library, NodeKind},
    sources::{home_of, split},
    stash::nodes::SHELF,
};
use gemma::{Interface, Role, Shape};
use gpui::Hsla;

const TOP: f32 = 18.;
const EDGE: f32 = 2.;
const SLIM: f32 = 40.;
const PAPER: f32 = 26.;
const TALLEST: f32 = 520.;
const WHOLE: u32 = 720;
const FOG: f32 = 30.;
const PORT: f32 = 16.;
const APART: f32 = 28.;
const ACROSS: usize = 3;
const LAST: usize = 2 * ACROSS;
const WELL: u32 = 0x1b222c;

const PORTS: &str = "Ports";
const CARD: &str = "On the canvas";
const READY: &str = "Ready-made";
const CHANNELS: &str = "Channels";
const SIMILAR: &str = "Similar";

const fn text(size: f32, line: f32) -> Text {
    Text { size, line }
}

fn sides(space: &Space) -> [f32; 3] {
    if space.small() {
        [0., 14., 20.]
    } else {
        [8., 24., 32.]
    }
}

pub(super) fn room(space: &Space) -> f32 {
    let [left, right, pad] = sides(space);
    (space.side - left - right - 2. * pad).max(80.)
}

pub(super) fn hero(space: &Space) -> gpui::Size<Pixels> {
    let width = (room(space) * space.pixels).floor();
    let height = (width * 2. / 3.).round();
    size(px(width / space.pixels), px(height / space.pixels))
}

fn saying(space: &Space) -> Text {
    if space.small() {
        text(16., 23.)
    } else if space.large() {
        text(19., 27.)
    } else {
        text(17., 24.)
    }
}

pub(super) fn told(words: impl Into<String>, Text { size, line }: Text) -> Div {
    let words = div().child(words.into());
    words.text_size(px(size)).line_height(px(line))
}

pub(super) fn thin(alpha: f32) -> Hsla {
    Hsla::from(rgb(INK)).opacity(alpha)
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

fn outlined(
    cx: &Context<Editor>,
    press: impl Fn(&mut Editor, &mut Window, &mut Context<Editor>) + 'static,
) -> Div {
    row()
        .flex_none()
        .h(px(44.))
        .px(px(18.))
        .gap(px(10.))
        .rounded_full()
        .border_2()
        .border_color(rgb(INK))
        .hover(|s| s.bg(thin(0.06)))
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                press(this, window, cx);
                cx.notify();
            }),
        )
}

fn circle(color: u32, size: f32) -> Div {
    div()
        .flex_none()
        .size(px(size))
        .rounded_full()
        .border(px(size * 0.2))
        .border_color(rgb(color))
        .bg(rgb(WELL))
}

fn tone(ring: Ring) -> u32 {
    ring.color().unwrap_or(0x8b97a3)
}

struct Port {
    color: u32,
    name: String,
    kind: Option<String>,
    words: Option<String>,
}

fn sockets(interface: &Interface, input: bool, sent: Option<&Shape>) -> Vec<Port> {
    let ports = if input {
        &interface.inputs
    } else {
        &interface.outputs
    };
    let ports = ports.iter();
    let mut ports: Vec<_> = ports
        .filter(|(name, _)| interface.owner(input, name).is_none())
        .collect();
    for (name, group) in interface.variadic.iter().filter(|_| input) {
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
    ports.into_iter().map(port).collect()
}

pub fn facts(library: &Library, labels: &stock::Labels) -> serde_json::Value {
    let id = |key: &str| split(key).1.to_owned();
    let side = |node: &NodeKind, input| -> Vec<_> {
        let ports = sockets(&node.interface, input, None).into_iter();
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
    let columns = if ports.len() > 4 { 2 } else { 1 };
    let each = (width - APART * (columns - 1) as f32) / columns as f32;
    let wordy = ports.iter().any(|port| port.words.is_some());
    let (name, words) = if large { (16., 23.) } else { (15., 21.) };
    let small = name - 0.5;
    let line = |port: Port| {
        let kind = port.kind.map(|kind| {
            let kind = told(kind, text(small - 0.5, words));
            kind.max_w_full().text_color(rgb(FADED))
        });
        let more = port.words.map(|told_words| {
            let more = told(told_words, text(small, words - 1.));
            more.text_color(rgb(FADED))
        });
        row()
            .items_start()
            .w(px(each))
            .gap(px(9.))
            .child(circle(port.color, PORT).mt(px((words - PORT) / 2.)))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .child(
                        row()
                            .items_baseline()
                            .flex_wrap()
                            .gap_x(px(7.))
                            .child(write(port.name, text(name, words)))
                            .children(kind),
                    )
                    .children(more),
            )
    };
    let rows = ports.len().div_ceil(columns);
    let mut ports = ports.into_iter();
    let list = (0..columns).map(|_| {
        let list = column().gap(px(if wordy { 10. } else { 5. }));
        list.children(ports.by_ref().take(rows).map(line))
    });
    let list: Vec<_> = list.collect();
    row().items_start().gap(px(APART)).children(list)
}

fn legend(interface: &Interface) -> Div {
    let roles = [
        (Role::Required, "has to be wired"),
        (Role::Override, "can also be set on the node"),
        (Role::Optional, "can stay free"),
    ];
    let mut roles: Vec<_> = roles.into_iter().collect();
    roles.retain(|(known, _)| {
        let mut names = interface.inputs.keys().chain(interface.variadic.keys());
        names.any(|name| interface.role(name) == *known)
    });
    let entry = |(role, words): (Role, &str)| {
        let color = tone(Ring::input(role, false));
        let words = told(words, text(13., 18.));
        row().gap(px(6.)).child(circle(color, 12.)).child(words)
    };
    row()
        .flex_wrap()
        .gap_x(px(18.))
        .gap_y(px(4.))
        .mt(px(14.))
        .text_color(rgb(FADED))
        .children(roles.into_iter().map(entry))
}

impl Showroom {
    pub(super) fn reach_variants(&mut self) -> bool {
        if self.ahead == 0 || self.unread || self.reading.is_some() {
            return false;
        }
        self.ahead -= 1;
        if self.ahead == 0
            && let Some(at) = self.seen.get(READY).or(self.seen.get(CHANNELS))
        {
            let most = f32::from(self.leaf.max_offset().y);
            self.travel.go(at - 80., most);
        }
        true
    }
}

impl Editor {
    pub(super) fn sheet(&mut self, live: bool, now: Instant, cx: &mut Context<Self>) -> Div {
        let space = self.showroom.space;
        let [left, right, _] = sides(&space);
        let offset = (self.showroom.travel.at(now) * space.pixels).round() / space.pixels;
        self.showroom.leaf.set_offset(pos(0., -offset));
        self.showroom.leafed = offset;
        let (mut foot, mut slim) = (None, None);
        let item = self.chosen_item();
        let content = match (self.showroom.page.clone(), item) {
            (Page::Node(_), Some(item)) => {
                let (page, parts) = self.node_page(&item, cx);
                foot = Some(self.foot(&item, parts, live, cx));
                slim = Some((item.name.clone(), self.home_chip(&item, cx)));
                page
            }
            (Page::Package(name), _) => {
                slim = Some((self.package_name(&name), div()));
                self.package_page(&name, cx)
            }
            (Page::Packages, _) => self.package_list(cx),
            (Page::Lost, _) => self.nothing_found(cx),
            _ => self.first_page(cx),
        };
        let slim = slim.filter(|_| offset > SLIM).map(|(name, chip)| {
            let shown = ((offset - SLIM) / 16.).min(1.);
            let size = if space.large() {
                text(30., 36.)
            } else {
                text(26., 32.)
            };
            self.band(&name, chip, size)
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .pt(px(14.))
                .pb(px(12.))
                .bg(rgb(CREAM))
                .border_b_2()
                .border_color(rgb(INK))
                .opacity(shown)
        });
        let fade = self.showroom.turned.at(now);
        let body = div()
            .id("library-sheet")
            .size_full()
            .overflow_hidden()
            .track_scroll(&self.showroom.leaf)
            .child(content.flex_none().opacity(fade));
        column()
            .absolute()
            .top(px(BAR + TOP))
            .bottom_0()
            .left(px(space.wall() + left))
            .right(px(right))
            .overflow_hidden()
            .rounded_t(px(CORNER))
            .bg(rgb(CREAM))
            .text_color(rgb(INK))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(body)
                    .children(slim),
            )
            .children(foot)
    }

    fn band(&self, name: &str, beside: Div, size: Text) -> Div {
        let [.., pad] = sides(&self.showroom.space);
        row()
            .px(px(pad))
            .gap(px(20.))
            .justify_between()
            .child(write_line(name, size))
            .child(beside.flex_none())
    }

    pub(super) fn page_top(&self, name: &str, beside: Option<Div>) -> Div {
        let space = &self.showroom.space;
        let wish = if space.small() {
            text(36., 42.)
        } else if space.large() {
            text(60., 68.)
        } else {
            text(46., 54.)
        };
        let mut font = gpui::font(fonts::TITLE);
        font.weight = FontWeight::BOLD;
        let width = f32::from(self.typography.line(name, wish.size, font));
        let taken = if beside.is_some() { 160. } else { 0. };
        let size = wish.size * ((room(space) - taken) / width.max(1.)).clamp(0.45, 1.);
        let beside = beside.unwrap_or_else(div);
        let band = self.band(name, beside, text(size, wish.line));
        band.pt(px(if space.small() { 18. } else { 24. }))
    }

    fn home_chip(&self, item: &Item, cx: &Context<Self>) -> Div {
        let project = &self.worker.snapshot.project;
        let node = self.worker.library.get(&item.kind);
        let package = node.map_or(SHELF, |node| split(&node.stem).0);
        let base = node.filter(|_| item.ware.is_some());
        let name = match base {
            Some(node) => node.metadata.name.clone(),
            None if item.kind.is_empty() => "Group".into(),
            None => Sign::new(package, &project.labels).name,
        };
        let (package, kind) = (package.to_owned(), item.kind.clone());
        let to_node = base.is_some();
        row()
            .h(px(30.))
            .max_w(px(180.))
            .pl(px(11.))
            .pr(px(13.))
            .gap(px(8.))
            .rounded_full()
            .border_2()
            .border_color(thin(0.14))
            .text_color(rgb(FADED))
            .cursor_pointer()
            .hover(|s| s.border_color(rgb(INK)).text_color(rgb(INK)))
            .child(square(tint(&package), FADED))
            .child(one_line(bold(name, 13.5)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.focus_search(window, cx);
                    let room = &mut this.showroom;
                    if to_node {
                        room.turn_to(Page::Node(kind.clone()));
                    } else if let Some(top) = room.plan.start(&package) {
                        room.scroll.go(top, room.most());
                    }
                    this.redraw(cx);
                }),
            )
    }

    fn mark(&self, on: On, key: &str) -> gpui::Canvas<()> {
        let (drawn, spot) = (self.showroom.drawn.clone(), (on, key.into()));
        let note = move |bounds, _: &mut Window, _: &mut App| {
            drawn.borrow_mut().insert(spot.clone(), bounds);
        };
        canvas(note, |_, (), _, _| {}).absolute().size_full()
    }

    pub(super) fn block(&self, name: &str) -> Div {
        let part = self.mark(On::Part, name);
        column()
            .relative()
            .mt(px(48.))
            .child(part)
            .child(write(name, text(21., 28.)).mb(px(14.)))
    }

    pub(super) fn hero_shown(&self, item: &Item) -> bool {
        let demo = self.demo_of(item);
        demo.is_some_and(|demo| demo.size.0 >= WHOLE) || item.ware.is_some()
    }

    fn page_hero(&mut self, item: &Item, cx: &mut Context<Self>) -> Div {
        let extent = hero(&self.showroom.space);
        let shown = self.hero_shown(item);
        let picture = if shown {
            let spot = (On::Hero, item.key.clone());
            self.demo_picture(&spot, item, extent, cx)
        } else {
            let card = self.stand((On::Hero, &item.kind), extent, PAPER, cx);
            let paper = div().relative().overflow_hidden();
            paper.child(paper::scrap()).children(card)
        };
        picture
            .relative()
            .w(extent.width)
            .h(extent.height)
            .rounded(px(ROUND))
            .cursor_grab()
            .child(self.mark(On::Hero, &item.key))
            .when(shown, |s| s.child(edge(INK).border(px(EDGE))))
    }

    fn node_page(&mut self, item: &Item, cx: &mut Context<Self>) -> (Div, Vec<&'static str>) {
        let mut parts = vec![];
        let space = self.showroom.space;
        let [.., pad] = sides(&space);
        let width = room(&space);
        let node = self.worker.library.get(&item.kind).cloned();
        let trouble = match (&item.ware, &node) {
            (Some(ware), _) => ware.trouble.clone(),
            (None, Some(node)) => node.rejected.as_ref().map(|rejected| {
                let home = home_of(&self.worker.snapshot.project, &node.stem);
                trace::brief(&rejected.trace, &home)
            }),
            _ => None,
        };
        let about = match (&item.ware, &node) {
            (Some(ware), _) => self.saved_words(&ware.saved),
            (None, Some(node)) => ended(&node.metadata.description),
            _ => String::new(),
        };
        let chip = self.home_chip(item, cx);
        let say = saying(&space);
        let head = column()
            .child(self.page_top(&item.name, Some(chip)))
            .when(!about.is_empty(), |s| {
                s.child(told(about, say).pt(px(2.)).px(px(pad)))
            })
            .children(trouble.map(|trouble| {
                let trouble = warning(ended(&trouble)).items_start();
                trouble.pt(px(10.)).px(px(pad)).text_size(px(15.))
            }));
        let hero = self.page_hero(item, cx);
        let ports = self.page_ports(item, node.as_deref(), width);
        parts.extend(ports.is_some().then_some(PORTS));
        let mut page = column()
            .px(px(pad))
            .pt(px(if space.small() { 16. } else { 22. }))
            .child(hero)
            .children(ports);
        if item.ware.is_none() && self.hero_shown(item) {
            let card = self.page_card(&item.kind, width, cx);
            parts.extend(card.is_some().then_some(CARD));
            page = page.children(card);
        }
        let made = self.showroom.rack.kinds.get(&item.kind);
        let made = made.into_iter().flatten();
        let made = made.map(|ware| Item::saved(ware, &item.kind));
        let made: Vec<_> = made.collect();
        let grid = self.sheet_grid();
        if !made.is_empty() && !item.kind.is_empty() {
            let tuned = |item: &Item| {
                let ware = item.ware.as_ref();
                ware.is_some_and(|ware| ware.saved.channel.is_some())
            };
            let name = if made.iter().any(tuned) {
                CHANNELS
            } else {
                READY
            };
            let tiles = self.sheet_tiles(made, grid, cx);
            parts.push(name);
            page = page.child(self.block(name).child(tiles));
        }
        let kin = self.similar(item, 2 * grid.columns);
        if !kin.is_empty() {
            let tiles = self.sheet_tiles(kin, grid, cx);
            parts.push(SIMILAR);
            page = page.child(self.block(SIMILAR).child(tiles));
        }
        (column().pb(px(44.)).child(head).child(page), parts)
    }

    pub(super) fn sheet_grid(&self) -> Grid {
        let space = &self.showroom.space;
        space.grid(room(space), if space.large() { 130. } else { 104. }, 3)
    }

    fn page_ports(&self, item: &Item, node: Option<&NodeKind>, width: f32) -> Option<Div> {
        let cast = self.showroom.rack.state(item).and_then(|saved| {
            let alone = matches!(self.picker, Some(Picker::Swap(_)));
            Some(self.cast(saved)?.interface(alone))
        });
        let interface = cast.or(node.map(|node| &node.interface))?;
        let sent = item.ware.as_ref();
        let sent = sent.and_then(|ware| self.sent_to(&ware.saved));
        let [ins, outs] = [true, false].map(|input| sockets(interface, input, sent));
        if ins.is_empty() && outs.is_empty() {
            return None;
        }
        let whole = width - APART;
        let share = match (ins.len(), outs.len()) {
            (0, _) => 0.,
            (_, 0) => 1.,
            (_, 5..) => 1. / 3.,
            (5.., _) => 2. / 3.,
            _ => 0.5,
        };
        let large = self.showroom.space.large();
        let side = |name: &str, ports: Vec<Port>, share: f32| {
            let width = if share == 1. { width } else { whole * share };
            (!ports.is_empty()).then(|| {
                let name = write(name, text(14., 20.)).text_color(rgb(FADED));
                let ports = port_list(ports, width, large);
                column().w(px(width)).gap(px(8.)).child(name).child(ports)
            })
        };
        let sides = row()
            .items_start()
            .gap(px(APART))
            .children(side("Input", ins, share))
            .children(side("Output", outs, 1. - share));
        let part = self.mark(On::Part, PORTS);
        let ports = column().relative().mt(px(22.)).child(part);
        Some(ports.child(sides).child(legend(interface)))
    }

    fn page_card(&mut self, kind: &str, width: f32, cx: &mut Context<Self>) -> Option<Div> {
        const AROUND: f32 = 14.;
        let natural = self.library_layouts.get(kind)?.bounds.size;
        let (across, down) = (f32::from(natural.width), f32::from(natural.height));
        let scale = ((width - 2. * AROUND) / across).min(TALLEST / down).min(1.);
        let extent = size(px(width), px((down * scale + 2. * AROUND).ceil()));
        let card = self.stand((On::Card, kind), extent, AROUND, cx)?;
        let place = Bounds::centered_at(
            point(extent.width / 2., extent.height / 2.),
            natural.map(|v| v * scale),
        );
        let hand = cards::place(div(), place).cursor_grab();
        let card = div()
            .relative()
            .w(extent.width)
            .h(extent.height)
            .child(card)
            .child(hand.child(self.mark(On::Card, kind)));
        Some(self.block(CARD).child(card))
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

    pub(super) fn sheet_tiles(
        &mut self,
        items: Vec<Item>,
        grid: Grid,
        cx: &mut Context<Self>,
    ) -> Div {
        let extent = grid.picture;
        let name = self.showroom.space.name();
        let mut tiles = vec![];
        for item in items {
            let spot = (On::Sheet, item.key.clone());
            let picture = self.demo_picture(&spot, &item, extent, cx);
            let tile = column()
                .relative()
                .flex_none()
                .w(extent.width)
                .cursor_pointer()
                .child(
                    picture
                        .rounded(px(ROUND))
                        .child(self.mark(On::Sheet, &item.key))
                        .child(edge(INK)),
                )
                .child(self.item_name(&item, name).mt(px(UNDER)));
            tiles.push(tile);
        }
        row()
            .items_start()
            .flex_wrap()
            .gap_x(px(plan::GAP))
            .gap_y(px(plan::LINE))
            .children(tiles)
    }

    fn foot(&self, item: &Item, parts: Vec<&'static str>, live: bool, cx: &Context<Self>) -> Div {
        let space = &self.showroom.space;
        let small = space.small();
        let swaps = matches!(self.picker, Some(Picker::Swap(_)));
        let broken = item
            .ware
            .as_ref()
            .is_some_and(|ware| ware.trouble.is_some());
        let act = if broken {
            told("It cannot be placed here.", text(14., 20.)).text_color(rgb(FADED))
        } else if swaps && self.is_itself(item) && self.showroom.rack.state(item).is_none() {
            told("Choose what replaces it.", text(14., 20.)).text_color(rgb(FADED))
        } else {
            self.place_button(&item.key, swaps, cx)
        };
        let room = &self.showroom;
        let most = f32::from(room.leaf.max_offset().y);
        let current = if room.leafed <= SLIM {
            None
        } else if room.leafed >= most - 4. {
            parts.last().copied()
        } else {
            let at = |name: &&str| room.seen.get(*name).copied();
            let above = |name: &&&str| at(name).is_some_and(|at| at <= room.leafed + 200.);
            parts.iter().rfind(above).copied()
        };
        let part = |name: &'static str| {
            let on = current == Some(name);
            let line = div().absolute().left_0().right_0().bottom(px(-3.));
            div()
                .relative()
                .cursor_pointer()
                .whitespace_nowrap()
                .text_color(rgb(if on { INK } else { FADED }))
                .hover(|s| s.text_color(rgb(INK)))
                .child(bold(name, if small { 13. } else { 14. }))
                .when(on, |s| s.child(line.h(px(3.)).bg(rgb(INK))))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.focus_search(window, cx);
                        let room = &mut this.showroom;
                        let most = f32::from(room.leaf.max_offset().y);
                        if let Some(at) = room.parts().get(name) {
                            room.travel.go(at - 80., most);
                        }
                        this.redraw(cx);
                    }),
                )
        };
        let clear = Hsla::from(rgb(CREAM)).opacity(0.);
        let fog = linear_gradient(
            180.,
            linear_color_stop(clear, 0.),
            linear_color_stop(rgb(CREAM), 1.),
        );
        row()
            .relative()
            .flex_none()
            .h(px(if small { 64. } else { 72. }))
            .pl(px(if small { 12. } else { 24. }))
            .pr(px(if small { 20. } else { 32. }))
            .gap(px(16.))
            .justify_between()
            .border_t_2()
            .border_color(rgb(INK))
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .top(px(-FOG - EDGE))
                    .h(px(FOG))
                    .bg(fog),
            )
            .child(act)
            .child(
                row()
                    .gap(px(if small { 14. } else { 20. }))
                    .when(live, |s| s.children(parts.into_iter().map(part))),
            )
    }

    fn place_button(&self, key: &str, swaps: bool, cx: &Context<Self>) -> Div {
        let key = key.to_owned();
        let (text, sign) = if swaps {
            (
                "Replace",
                symbol("swap.svg", px(16.), CREAM).into_any_element(),
            )
        } else {
            ("Place", plus(CREAM).into_any_element())
        };
        let dot = row()
            .flex_none()
            .justify_center()
            .size(px(30.))
            .rounded_full()
            .bg(rgb(RED))
            .child(sign);
        row()
            .flex_none()
            .h(px(44.))
            .pl(px(7.))
            .pr(px(20.))
            .gap(px(10.))
            .rounded_full()
            .bg(rgb(INK))
            .hover(|s| s.bg(rgb(SHADE)))
            .text_color(rgb(CREAM))
            .cursor_pointer()
            .child(dot)
            .child(bold(text, 15.))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.place(&key, None, window, cx);
                }),
            )
    }

    fn first_page(&mut self, cx: &mut Context<Self>) -> Div {
        let space = self.showroom.space;
        let count = self.showroom.count;
        let title = match self.laid.is_some() {
            true => format!("{} fit", gemma::words::count(count, "node")),
            false => gemma::words::count(count, "node"),
        };
        let lines = [
            "Point at a picture to see it move.",
            "Click it to read about it here.",
            "Drag it onto the canvas to place it.",
        ];
        let line = |words: &'static str| {
            div()
                .py(px(11.))
                .border_t_2()
                .border_color(thin(0.15))
                .text_size(px(if space.small() { 16. } else { 18. }))
                .line_height(px(25.))
                .child(words)
        };
        let mut last = self.used_last();
        last.truncate((last.len() / ACROSS * ACROSS).max(ACROSS));
        let page = self.plain_page().child(write(title, text(56., 60.)));
        let page = page.child(column().mt(px(18.)).children(lines.map(line)));
        if last.is_empty() {
            return page;
        }
        let grid = Grid::new(self.plain_room(), ACROSS, &space);
        let tiles = self.sheet_tiles(last, grid, cx);
        page.child(write("Used last", text(22., 30.)).mt(px(44.)).mb(px(16.)))
            .child(tiles)
    }

    pub(super) fn plain_page(&self) -> Div {
        let small = self.showroom.space.small();
        let page = column().pb(px(44.));
        if small {
            page.pt(px(28.)).px(px(22.))
        } else {
            page.pt(px(40.)).px(px(32.))
        }
    }

    fn plain_room(&self) -> f32 {
        let space = &self.showroom.space;
        room(space) - if space.small() { 4. } else { 0. }
    }

    fn used_last(&self) -> Vec<Item> {
        let kinds = self.kinds();
        let mut last: Vec<Item> = vec![];
        for node in self.worker.snapshot.graph.nodes.iter().rev() {
            let key = kinds.tile(&node.kind);
            if last.len() < LAST
                && last.iter().all(|item| item.key != key)
                && stock::listed(&self.worker.library, &kinds, key)
            {
                last.push(Item::node(key, &self.worker.library[key]));
            }
        }
        last
    }

    fn nothing_found(&self, cx: &Context<Self>) -> Div {
        let query = self.showroom.search.read(cx).value();
        let near = self.showroom.plan.tiles.iter();
        let near = near.map(|tile| tile.item.name.clone()).collect::<Vec<_>>();
        let [matches, are] = match near.len() {
            1 => ["matches", "It is"],
            _ => ["match", "They are"],
        };
        let help = match gemma::words::all(near, 3) {
            Some(names) if self.showroom.misfits => {
                format!("{names} {matches} what you typed, but not the cable.")
            }
            Some(names) => format!("Closest: {names}. {are} on the wall."),
            None => "Try a word for what it should do, like glow or random.".into(),
        };
        let title = if self.showroom.misfits {
            format!("No “{}” fits here", query.trim())
        } else {
            format!("No node for “{}”", query.trim())
        };
        let write_one = outlined(cx, |this, window, cx| {
            this.new_node(Destination::New, window, cx);
        });
        self.plain_page()
            .child(write(title, text(34., 40.)))
            .child(told(help, text(17., 25.)).mt(px(14.)).mb(px(20.)))
            .child(
                row().child(
                    write_one
                        .child(plus(INK))
                        .child(bold("Write this node", 15.)),
                ),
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
