use super::{
    card::{self, Card, Look},
    ink::{Area, Ink, Side, Type, ramp, width},
    surface::{Glass, Reading},
};
use crate::editor::{
    Pos, WirePath, cable,
    catalog::NodeKind,
    controls::Target,
    display::Display,
    layout::{CardLayout, Print},
    placement::{Spot, part},
};
use gemma::{Endpoint, Graph, Housing, Interface, Node, NodeGroup, Shape};
use gpui::RenderImage;
use resvg::tiny_skia::{PathBuilder, Pixmap};
use std::{
    borrow::Cow,
    collections::{BTreeMap, HashMap, HashSet},
    sync::Arc,
};

pub const WIDTH: u32 = 1280;
pub const HEIGHT: u32 = 800;
const MOST: usize = 300;
const MOST_INSIDE: usize = 60;
const MOST_CABLES: usize = 3000;
const LEAST_SCALE: f32 = 0.3;
const MOST_SCALE: f32 = 1.2;
const MARGIN: f32 = 44.;
const GROUND: u32 = 0x101216;
const DOTS: u32 = 0x2c3039;

pub struct Canvas<'a> {
    pub graph: &'a Graph,
    pub positions: &'a HashMap<String, Pos>,
    pub order: &'a [String],
    pub expanded: &'a HashSet<Target>,
    pub kinds: &'a dyn Fn(&Node) -> Option<Arc<NodeKind>>,
    pub live: Option<Live<'a>>,
}

#[derive(Clone, Copy)]
pub struct Live<'a> {
    pub interfaces: &'a BTreeMap<String, Interface>,
    pub displays: &'a BTreeMap<String, Arc<Display>>,
}

struct Item<'a> {
    id: &'a str,
    at: Pos,
    title: Cow<'a, str>,
    spec: Cow<'a, Interface>,
    display: Arc<Display>,
    live: bool,
    icon: Option<Arc<RenderImage>>,
    accent: u32,
    housing: Housing,
    layout: CardLayout,
    group: Option<&'a NodeGroup>,
}

impl Item<'_> {
    fn area(&self) -> Area {
        card::area(self.layout.bounds).moved(self.at.x.into(), self.at.y.into())
    }

    fn card(&self) -> Card<'_> {
        Card {
            spec: &self.spec,
            reading: Reading {
                display: &self.display,
                config: &self.spec.config,
                live: self.live,
            },
            layout: &self.layout,
            look: Look {
                title: &self.title,
                icon: self.icon.as_deref(),
                housing: self.housing,
            },
        }
    }

    fn socket(&self, input: bool, port: &str) -> Option<Pos> {
        let ports = if input {
            &self.spec.inputs
        } else {
            &self.spec.outputs
        };
        Some(self.at + self.layout.ports.offset(input, ports.get_index_of(port)?))
    }

    fn weight(&self) -> f32 {
        let picture = self
            .spec
            .outputs
            .values()
            .any(|s| matches!(s, Shape::Texture { .. }));
        1. + f32::from(u8::from(picture)) + f32::from(u8::from(self.group.is_some()))
    }
}

fn spoken(kind: &str) -> String {
    let name = kind.rsplit(['#', '/']).next().unwrap_or(kind);
    let words = name.split(['-', '_', ' ']).filter(|word| !word.is_empty());
    let words = words.map(|word| {
        let mut letters = word.chars();
        let first = letters.next().into_iter().flat_map(char::to_uppercase);
        first.chain(letters).collect::<String>()
    });
    words.collect::<Vec<_>>().join(" ")
}

fn wired<'a>(graph: &'a Graph, id: &'a str, input: bool) -> impl Iterator<Item = &'a String> {
    let ends = graph.connections.iter();
    let ends = ends.map(move |wire| if input { &wire.to } else { &wire.from });
    ends.filter(move |end| end.node == id).map(|end| &end.port)
}

fn fitted(kind: &NodeKind, node: &Node, graph: &Graph) -> Interface {
    let mut spec = kind.interface.clone();
    spec.config.extend(node.config.clone());
    let mut members: Vec<(String, Vec<String>, Shape)> = vec![];
    for (key, group) in &mut spec.variadic {
        let own = |name: &String| {
            let number = name.strip_prefix(key.as_str());
            number.is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        };
        let mut names = vec![];
        if let Some(saved) = node.input_groups.get(key) {
            names.extend(saved.members.iter().map(|n| format!("{key}{n}")));
        } else {
            let known = wired(graph, &node.id, true).chain(&node.pinned_inputs);
            let known = known.filter(|name| own(name));
            names.extend(known.cloned());
            if group.items.is_some() || names.is_empty() {
                names.extend(group.members.iter().cloned());
            }
            names.sort_by_key(|name| {
                let number = name.trim_start_matches(|c: char| !c.is_ascii_digit());
                number.parse::<u64>().unwrap_or(u64::MAX)
            });
            names.dedup();
        }
        let old = std::mem::replace(&mut group.members, names.clone());
        group.pinned.clear();
        members.push((key.clone(), old, group.shape.clone()));
    }
    for (key, old, shape) in members {
        for name in old {
            spec.inputs.shift_remove(&name);
        }
        for name in &spec.variadic[&key].members {
            spec.inputs.insert(name.clone(), shape.clone());
        }
    }
    for (input, ports) in [(true, &mut spec.inputs), (false, &mut spec.outputs)] {
        for name in wired(graph, &node.id, input) {
            if !ports.contains_key(name) && !name.contains('.') {
                ports.insert(name.clone(), Shape::Any);
            }
        }
    }
    spec
}

fn unknown(node: &Node, graph: &Graph) -> Interface {
    let ports = |input| wired(graph, &node.id, input).map(|name| (name.clone(), Shape::Any));
    Interface {
        config: node.config.clone(),
        inputs: ports(true).collect(),
        outputs: ports(false).collect(),
        ..Interface::default()
    }
}

fn apart(cards: &[Item]) -> Vec<Pos> {
    let spots = cards.iter().map(|card| Spot::of(&card.layout, card.at));
    part(&spots.collect::<Vec<_>>())
}

impl<'a> Canvas<'a> {
    fn place(&self, id: &str) -> Option<Pos> {
        let at = *self.positions.get(id)?;
        let far = f32::from(at.x).abs().max(f32::from(at.y).abs());
        (far < 1e6).then_some(at)
    }

    fn node(&self, node: &'a Node) -> Option<Item<'a>> {
        let at = self.place(&node.id)?;
        let kind = (self.kinds)(node);
        let live = self.live.and_then(|live| {
            let displays = live.displays.get(&node.id)?;
            Some((live.interfaces.get(&node.id)?, displays))
        });
        let (spec, display) = match (live, &kind) {
            (Some((spec, display)), _) => (Cow::Borrowed(spec), display.clone()),
            (None, Some(kind)) => (
                Cow::Owned(fitted(kind, node, self.graph)),
                kind.display.clone(),
            ),
            (None, None) => {
                let spec = unknown(node, self.graph);
                let display = card::plain(&spec);
                (Cow::Owned(spec), display)
            }
        };
        let title = kind.as_ref().map(|kind| kind.metadata.name.clone());
        let title = title.unwrap_or_else(|| spoken(&node.kind));
        let mut item = Item {
            id: &node.id,
            at,
            title: title.into(),
            spec,
            display,
            live: live.is_some(),
            icon: kind.as_ref().map(|kind| kind.icon.clone()),
            accent: kind.as_ref().map_or(0xb8bdb8, |kind| kind.metadata.accent),
            housing: kind
                .as_ref()
                .map(|k| k.metadata.housing)
                .unwrap_or_default(),
            layout: card::terminals(&Interface::default(), "", &Print::default()),
            group: None,
        };
        let card = item.card();
        item.layout = card::measure(&node.id, card.spec, card.reading, self.expanded, &card.look);
        Some(item)
    }

    fn print(&self) -> Print {
        let mut nodes = self.graph.nodes.iter();
        let print = nodes.find_map(|node| (self.kinds)(node)?.display.port_label);
        print.unwrap_or_default()
    }

    fn group(&self, group: &'a NodeGroup) -> Option<Item<'a>> {
        let ports = |names: &[String]| names.iter().map(|n| (n.clone(), Shape::Any)).collect();
        let spec = Interface {
            inputs: ports(&group.inputs),
            outputs: ports(&group.outputs),
            ..Interface::default()
        };
        Some(Item {
            id: &group.id,
            at: self.place(&group.id)?,
            title: group.name.as_str().into(),
            layout: card::terminals(&spec, &group.name, &self.print()),
            spec: Cow::Owned(spec),
            display: Arc::default(),
            live: false,
            icon: None,
            accent: 0xf5f4ec,
            housing: Housing::Panel,
            group: Some(group),
        })
    }

    fn cards(&self, home: Option<&str>, most: usize) -> Vec<Item<'a>> {
        let mut homes: HashMap<&str, &str> = HashMap::new();
        for group in &self.graph.groups {
            homes.extend(group.members.iter().map(|id| (&**id, &*group.id)));
        }
        let here = |id: &str| homes.get(id).copied() == home;
        let level: HashMap<&str, usize> = self.order.iter().map(String::as_str).zip(0..).collect();
        let mut places: Vec<(&str, Pos)> = vec![];
        let nodes = self.graph.nodes.iter().map(|node| &*node.id);
        let groups = self.graph.groups.iter().map(|group| &*group.id);
        for id in nodes.chain(groups).filter(|id| here(id)) {
            places.extend(self.place(id).map(|at| (id, at)));
        }
        if places.len() > most {
            let middle = |axis: fn(&Pos) -> f32| {
                let mut all: Vec<_> = places.iter().map(|(_, at)| axis(at)).collect();
                all.sort_by(f32::total_cmp);
                all[all.len() / 2]
            };
            let (x, y) = (middle(|p| p.x.into()), middle(|p| p.y.into()));
            let far = |at: Pos| (f32::from(at.x) - x).hypot(1.6 * (f32::from(at.y) - y));
            places.sort_by(|a, b| far(a.1).total_cmp(&far(b.1)));
            places.truncate(most);
        }
        places.sort_by_key(|(id, _)| level.get(id).copied().unwrap_or(usize::MAX));
        let nodes: HashMap<_, _> = self.graph.nodes.iter().map(|n| (&*n.id, n)).collect();
        let cards = places
            .into_iter()
            .filter_map(|(id, _)| match nodes.get(id) {
                Some(node) => self.node(node),
                None => self.group(self.graph.group(id)?),
            });
        let mut cards: Vec<_> = cards.collect();
        if self.live.is_none() {
            let ways = apart(&cards);
            for (card, way) in cards.iter_mut().zip(ways) {
                card.at += way;
            }
        }
        cards
    }

    #[cfg(test)]
    pub fn crowded(&self) -> Vec<(String, [f32; 4], Pos)> {
        let homes = self.graph.groups.iter().map(|group| Some(&*group.id));
        let canvases = homes.chain([None]).map(|home| self.cards(home, usize::MAX));
        let moves = canvases.flat_map(|cards| {
            let ways = apart(&cards);
            let place = |card: &Item| {
                let size = card.layout.bounds.size;
                [card.at.x, card.at.y, size.width, size.height].map(f32::from)
            };
            let cards = cards.iter().map(|card| (card.id.to_owned(), place(card)));
            let cards = cards.zip(ways).map(|((id, at), way)| (id, at, way));
            cards.collect::<Vec<_>>()
        });
        moves.collect()
    }

    fn scene(&self) -> Vec<Item<'a>> {
        let mut cards = self.cards(None, MOST);
        for _ in 0..8 {
            let [
                Item {
                    group: Some(group), ..
                },
            ] = &cards[..]
            else {
                break;
            };
            let inside = self.cards(Some(&group.id), MOST);
            if inside.is_empty() {
                break;
            }
            cards = inside;
        }
        cards
    }

    pub fn draw(&self) -> Option<Pixmap> {
        self.drawing(false)
    }

    pub fn close_up(&self) -> Option<Pixmap> {
        self.drawing(true)
    }

    fn drawing(&self, close: bool) -> Option<Pixmap> {
        let cards = self.scene();
        let all = cards.iter().map(|card| card.area().inset(-16.));
        let all = all.reduce(Area::union)?;
        let (w, h) = (WIDTH as f32, HEIGHT as f32);
        let margin = if close { 0. } else { MARGIN };
        let room = (w - 2. * margin, h - 2. * margin);
        let fit = (room.0 / all.w).min(room.1 / all.h);
        let scale = fit.clamp(LEAST_SCALE, MOST_SCALE);
        let (w, h) = if close {
            let cut = |room: f32, side: f32| (side * scale).ceil().min(room);
            (cut(w, all.w), cut(h, all.h))
        } else {
            (w, h)
        };
        let (x, y) = middle(&cards, all, (w / scale, h / scale));
        let mut ink = Ink::new(
            w as u32,
            h as u32,
            scale,
            (w / 2. - x * scale, h / 2. - y * scale),
        )?;
        ink.wash(GROUND);
        dots(&mut ink);
        self.paint(&mut ink, &cards);
        Some(ink.map)
    }

    fn paint(&self, ink: &mut Ink, cards: &[Item]) {
        let view = ink.view();
        let numbers: HashMap<&str, usize> = cards.iter().map(|card| card.id).zip(0..).collect();
        let mut plugs: HashSet<(bool, &str, &str)> = HashSet::new();
        for wire in &self.graph.connections {
            plugs.insert((true, &wire.to.node, &wire.to.port));
            plugs.insert((false, &wire.from.node, &wire.from.port));
        }
        for card in cards {
            let area = card.area();
            if area.inset(-30.).meet(view).is_empty() {
                continue;
            }
            let face = card.card();
            face.paint(ink, area.x, area.y);
            if let Some(group) = card.group {
                let window = card::area(card.layout.window()).moved(area.x, area.y);
                self.look_into(ink, group, window);
            }
            if card.icon.is_none() && card.group.is_none() {
                caption(ink, &card.title, area);
            }
            face.jacks(ink, area.x, area.y, |input, port| {
                plugs.contains(&(input, card.id, port))
            });
        }
        let end = |end: &Endpoint, input| {
            let card = &cards[*numbers.get(&*end.node)?];
            Some((card.area(), card.socket(input, &end.port)?))
        };
        let mut routes = vec![];
        for wire in &self.graph.connections {
            let (Some((a, from)), Some((b, to))) = (end(&wire.from, false), end(&wire.to, true))
            else {
                continue;
            };
            let clear = f32::from(to.x) - cable::TAIL > f32::from(from.x) + cable::BEZEL_EDGE;
            let lane = (!clear).then(|| {
                gpui::px(if a.bottom() < b.y || b.bottom() < a.y {
                    (a.bottom().min(b.bottom()) + a.y.max(b.y)) / 2.
                } else {
                    a.y.min(b.y) - 28.
                })
            });
            routes.push((from, to, WirePath::seated(from, to, lane)));
            if routes.len() == MOST_CABLES {
                break;
            }
        }
        for (_, _, route) in &routes {
            cord(ink, route);
        }
        for (from, to, route) in &routes {
            plug(ink, *from, route.outlet);
            plug(ink, *to, route.plug + std::f32::consts::PI);
        }
    }

    fn look_into(&self, ink: &mut Ink, group: &NodeGroup, window: Area) {
        let cards = self.cards(Some(&group.id), MOST_INSIDE);
        let plates: Vec<_> = cards
            .iter()
            .map(|card| (card.area(), Some(card.accent)))
            .collect();
        let numbers: HashMap<&str, usize> = cards.iter().map(|card| card.id).zip(0..).collect();
        let end = |end: &Endpoint, input| cards[*numbers.get(&*end.node)?].socket(input, &end.port);
        let threads = self.graph.connections.iter().filter_map(|wire| {
            let (from, to) = (end(&wire.from, false)?, end(&wire.to, true)?);
            Some([from.x, from.y, to.x, to.y].map(f32::from))
        });
        card::inside(ink, window, &plates, &threads.collect::<Vec<_>>());
    }

    pub fn has_pictures(&self) -> bool {
        let specs = self.live.iter().flat_map(|live| live.interfaces.values());
        let mut ports = specs.flat_map(|spec| spec.outputs.values());
        ports.any(|shape| matches!(shape, Shape::Texture { .. }))
    }

    pub fn hero(&self) -> Option<Pixmap> {
        let mut depth: HashMap<&str, usize> = HashMap::new();
        for _ in 0..64 {
            let mut changed = false;
            for wire in &self.graph.connections {
                let next = depth.get(&*wire.from.node).copied().unwrap_or(0) + 1;
                let old = depth.entry(&wire.to.node).or_insert(0);
                if next > *old && next < 64 {
                    (*old, changed) = (next, true);
                }
            }
            if !changed {
                break;
            }
        }
        let live = self.live?;
        let nodes = self.graph.nodes.iter().filter(|node| {
            let spec = live.interfaces.get(&node.id);
            spec.is_some_and(|spec| {
                spec.outputs
                    .values()
                    .any(|s| matches!(s, Shape::Texture { .. }))
            })
        });
        let mut nodes: Vec<_> = nodes.collect();
        nodes.sort_by_key(|node| std::cmp::Reverse(depth.get(&*node.id)));
        self.on_screen(nodes)
    }

    fn on_screen(&self, nodes: impl IntoIterator<Item = &'a Node>) -> Option<Pixmap> {
        nodes.into_iter().take(12).find_map(|node| {
            let item = self.node(node)?;
            let card = item.card();
            let Glass { area } = card.glass()?;
            closeup(&card, area)
        })
    }

    pub fn beyond(&self, id: &str) -> Option<Pixmap> {
        let mut found: Vec<&str> = vec![id];
        let mut at = 0;
        while let Some(&id) = found.get(at) {
            let mut groups = self.graph.groups.iter();
            let through = groups.find_map(|group| {
                let same = |panel: String| panel == id;
                if group.id == id {
                    self.panel(&group.inlet())
                } else {
                    same(group.outlet()).then_some(&*group.id)
                }
            });
            let wires = self.graph.connections.iter();
            let next = wires.filter(|wire| wire.from.node == id);
            for id in next.map(|wire| &*wire.to.node).chain(through) {
                if !found.contains(&id) {
                    found.push(id);
                }
            }
            at += 1;
        }
        let nodes = self.graph.nodes.iter();
        let nodes: HashMap<&str, _> = nodes.map(|node| (&*node.id, node)).collect();
        self.on_screen(found.iter().filter_map(|id| nodes.get(id).copied()))
    }

    fn panel(&self, id: &str) -> Option<&str> {
        let wires = self.graph.connections.iter();
        let mut ends = wires.map(|wire| &*wire.from.node);
        ends.find(|end| *end == id)
    }
}

fn closeup(card: &Card, area: Area) -> Option<Pixmap> {
    let shape = area.w / area.h;
    if area.w < 80. || area.h < 60. || !shape.is_finite() {
        return None;
    }
    let (w, h) = if shape > 1.6 {
        (WIDTH as f32, WIDTH as f32 / shape)
    } else {
        (HEIGHT as f32 * shape, HEIGHT as f32)
    };
    let scale = w / area.w;
    let origin = (-area.x * scale, -area.y * scale);
    let mut ink = Ink::new(w.round() as u32, h.round() as u32, scale, origin)?;
    ink.bare = true;
    card.paint_glass(&mut ink);
    telling(&ink.map).then_some(ink.map)
}

fn telling(map: &Pixmap) -> bool {
    let pixels = map.pixels();
    let step = (pixels.len() / 40_000).max(1);
    let mut colors: HashMap<[u8; 4], usize> = HashMap::new();
    for pixel in pixels.iter().step_by(step) {
        let [r, g, b, a] = [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()];
        *colors.entry([r, g, b, a].map(|v| v >> 4)).or_default() += 1;
    }
    let count: usize = colors.values().sum();
    let most = colors.values().copied().max().unwrap_or(0);
    colors.len() > 1 && most as f32 <= count as f32 * 0.985
}

fn middle(cards: &[Item], all: Area, (w, h): (f32, f32)) -> (f32, f32) {
    let within = |at: f32, start: f32, size: f32, room: f32| {
        if size <= room {
            start + size / 2.
        } else {
            at.clamp(start + room / 2., start + size - room / 2.)
        }
    };
    let views = cards.iter().map(|card| {
        let area = card.area();
        let x = within(area.x + area.w / 2., all.x, all.w, w);
        let y = within(area.y + area.h / 2., all.y, all.h, h);
        let view = Area::new(x - w / 2., y - h / 2., w, h);
        let seen = cards.iter().map(|card| {
            let area = card.area();
            let part = area.meet(view);
            let share = (part.w * part.h / (area.w * area.h)).powi(2);
            card.weight() * share
        });
        (seen.sum::<f32>(), (x, y))
    });
    let best = views.max_by(|a, b| a.0.total_cmp(&b.0));
    best.map_or((all.x + all.w / 2., all.y + all.h / 2.), |(_, at)| at)
}

fn dots(ink: &mut Ink) {
    let mut step = crate::editor::GRID;
    while step * ink.scale < 16. {
        step *= 2.;
    }
    let view = ink.view();
    let size = 2. / ink.scale;
    let mut path = PathBuilder::new();
    let first = |v: f32| (v / step).floor() as i64;
    for i in first(view.x)..=first(view.right()) {
        for j in first(view.y)..=first(view.bottom()) {
            let (x, y) = (i as f32 * step, j as f32 * step);
            if let Some(dot) = resvg::tiny_skia::Rect::from_xywh(x, y, size, size) {
                path.push_rect(dot);
            }
        }
    }
    if let Some(path) = path.finish() {
        ink.path(&path, DOTS, true);
    }
}

fn caption(ink: &mut Ink, title: &str, card: Area) {
    if ink.scale > 0.45 {
        return;
    }
    let room = Area::new(card.x + 34., card.y + 24., card.w - 68., card.h - 34.);
    let fit = room.w / width(title, 1., 700.).max(1.);
    let size = (15. / ink.scale).min(fit).min(room.h);
    let style = Type::new(size, 700., 0x424b50).side(Side::Middle);
    ink.label(title, room, style);
}

fn cord(ink: &mut Ink, route: &WirePath) {
    let mut path = PathBuilder::new();
    let mut shade = PathBuilder::new();
    for (i, at) in route.trace().enumerate() {
        let (x, y) = (f32::from(at.x), f32::from(at.y));
        if i == 0 {
            path.move_to(x, y);
            shade.move_to(x, y + 1.7);
        } else {
            path.line_to(x, y);
            shade.line_to(x, y + 1.7);
        }
    }
    let (Some(path), Some(shade)) = (path.finish(), shade.finish()) else {
        return;
    };
    let width = (2. * cable::RADIUS).max(3.4 / ink.scale);
    ink.line(&shade, gpui::rgba(0x00000070), width + 0.6, false);
    for (color, part) in [
        (0x1b222c, 1.),
        (0x343c47, 0.86),
        (0x4b5561, 0.68),
        (0x5b6672, 0.45),
        (0x717d89, 0.24),
    ] {
        ink.line(&path, color, width * part, false);
    }
}

fn plug(ink: &mut Ink, at: Pos, angle: f32) {
    let (x, y) = (f32::from(at.x), f32::from(at.y));
    let along = cable::axis(angle);
    let (dx, dy) = (f32::from(along.x), f32::from(along.y));
    let sleeve = [
        (0., -8.),
        (cable::BODY - 2., -5.),
        (cable::BODY, -4.5),
        (cable::BODY, 4.5),
        (cable::BODY - 2., 5.),
        (0., 8.),
    ];
    let mut path = PathBuilder::new();
    for (i, (a, b)) in sleeve.into_iter().enumerate() {
        let (x, y) = (x + dx * a - dy * b, y + dy * a + dx * b);
        if i == 0 {
            path.move_to(x, y);
        } else {
            path.line_to(x, y);
        }
    }
    path.close();
    if let Some(path) = path.finish() {
        ink.path(&path, ramp(0x5b636a, 0x0d1217), true);
    }
    ink.disk(x, y, cable::CAP, ramp(0x182434, 0x0a101b));
    ink.disk(x, y, 9.4, ramp(0x8bbaf7, 0x285caa));
    ink.disk(x, y, 7.6, ramp(0x7d8893, 0x1a2229));
}
