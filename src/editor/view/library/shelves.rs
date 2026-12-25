use crate::editor::{
    Pos,
    catalog::{Library, NodeKind, Search, SearchRank},
    plugs::{Grade, Seat, Want},
    pos,
    sources::split,
    stash::{Kinds, Saved, nodes::SHELF},
    view::wall::Way,
};
use gemma::{RECEIVES, TRANSMITS, project::Label};
use gpui::{Bounds, Pixels, Size, px, size};
use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

const ORDER: [&str; 9] = [
    "@gemma/basics",
    "@gemma/data",
    "@gemma/math",
    "@gemma/signals",
    "@gemma/motion",
    "@gemma/devices",
    "@gemma/graphics",
    "@gemma/scene",
    "@gemma/sound",
];

const TOP: f32 = 8.;
const END: f32 = 6.;
pub const HEADING: f32 = 31.;
pub const EDGE: f32 = 27.;
pub const FOOT: f32 = 8.;
const ROW_GAP: f32 = 16.;
const BARE: f32 = 72.;
const GAP: f32 = 16.;
const GROUP_GAP: f32 = 38.;
const POST: f32 = 10.;
const MIN_SLOT: f32 = 84.;
const MIN_DESCRIPTION: f32 = 150.;
pub const PILE: f32 = 32.;
const LOST: &str = "?";
const LIKELY: &str = "!";
const FEW: usize = 8;
pub const OWN: &str = "Own";
pub const PROJECT: &str = "Project";

#[derive(Clone)]
pub struct Sign {
    pub package: String,
    pub name: String,
    pub description: String,
    twin: bool,
}

#[derive(Clone, Copy)]
pub struct Plate {
    pub least: f32,
    pub full: f32,
}

impl Plate {
    fn fit(self, room: f32) -> f32 {
        if self.full.min(self.least + MIN_DESCRIPTION) > room {
            self.least.min(room)
        } else {
            self.full.min(room)
        }
    }
}

#[derive(Clone)]
pub struct Ware {
    pub saved: Arc<Saved>,
    pub trouble: Option<String>,
}

#[derive(Default)]
pub struct Rack {
    pub kinds: HashMap<String, Vec<Ware>>,
    pub groups: Vec<Ware>,
    pub lost: Vec<Ware>,
    pub open: Option<String>,
    pub tile: Size<Pixels>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pile {
    pub count: usize,
    pub open: bool,
}

pub struct Stock {
    pub key: String,
    pub kind: String,
    pub name: String,
    pub ware: Option<Ware>,
    pub pile: Option<Pile>,
    pub origin: Option<String>,
    pub size: Size<Pixels>,
    slot: f32,
    rank: SearchRank,
}

pub struct Shelf {
    pub sign: Sign,
    pub stock: Vec<Stock>,
}

impl Sign {
    fn new(package: &str, labels: &BTreeMap<String, Label>) -> Self {
        let label = labels.get(package).cloned().unwrap_or_else(|| {
            let (name, description) = match package {
                SHELF => (OWN, "In every project"),
                "" => (PROJECT, "Only in this project"),
                LOST => ("Not here", "What this project cannot use"),
                LIKELY => ("Likely", ""),
                _ => (package, ""),
            };
            Label {
                name: name.into(),
                description: description.into(),
            }
        });
        Self {
            package: package.into(),
            name: label.name,
            description: label.description,
            twin: false,
        }
    }

    pub fn origin(&self) -> Option<&str> {
        let more = !self.package.is_empty() && self.package != self.name;
        (self.twin && more).then_some(self.package.as_str())
    }

    pub fn lines(&self) -> (&str, Option<&str>) {
        match self.package.split_once('/') {
            Some((scope, name)) if self.name == self.package => (name, Some(scope)),
            _ => (&self.name, self.origin()),
        }
    }

    fn place(&self) -> (usize, String, String) {
        let mut order = [LIKELY].iter().chain(&ORDER);
        let place = order.position(|package| *package == self.package);
        let after = match &*self.package {
            SHELF => 1,
            "" => 2,
            LOST => 3,
            _ => 0,
        };
        let after = ORDER.len() + 1 + after;
        (
            place.unwrap_or(after),
            self.name.to_lowercase(),
            self.package.clone(),
        )
    }
}

pub fn brief(id: &str, room: f32, width: impl Fn(&str) -> f32) -> String {
    if width(id) <= room {
        return id.into();
    }
    let letters: Vec<_> = id.chars().collect();
    let cut = |kept: usize| -> String {
        let start = &letters[..kept.div_ceil(2)];
        let end = &letters[letters.len() - kept / 2..];
        start.iter().chain(&['…']).chain(end).collect()
    };
    let counts: Vec<_> = (0..letters.len()).collect();
    let fit = counts.partition_point(|&kept| width(&cut(kept)) <= room);
    fit.checked_sub(1).map(cut).unwrap_or_default()
}

type Place = (String, String, usize);

struct Row {
    sign: Sign,
    lasts: bool,
    stock: Vec<(Place, Stock)>,
}

fn ware(
    ware: &Ware,
    kind: &str,
    tile: Size<Pixels>,
    node: Option<&str>,
    rank: SearchRank,
) -> Stock {
    let saved = &ware.saved;
    Stock {
        key: format!("{kind}\n{}", saved.path.display()),
        kind: kind.to_owned(),
        name: saved.name.clone(),
        ware: Some(ware.clone()),
        pile: None,
        origin: node.map(str::to_owned),
        size: tile,
        slot: MIN_SLOT,
        rank,
    }
}

#[derive(Clone, Copy)]
pub enum Wish<'a> {
    Any,
    Instead(&'a str),
    Seat(&'a Want),
}

impl Wish<'_> {
    fn seat(&self, node: &NodeKind) -> Option<Seat> {
        match self {
            Self::Seat(want) => want.seats(&node.interface).first().map(|(seat, _)| *seat),
            _ => Some((Grade::Any, 0)),
        }
    }

    fn likely<'a>(&self, library: &'a Library) -> Vec<&'a str> {
        let listed = library.iter().filter(|(_, node)| node.listed);
        let mut nodes: Vec<_> = listed
            .filter_map(|(key, node)| {
                let seat = self.seat(node).filter(|(grade, _)| grade.likely())?;
                Some((seat, node.metadata.name.to_lowercase(), &**key))
            })
            .collect();
        nodes.sort();
        let sure = nodes.partition_point(|((grade, _), ..)| grade.sure());
        nodes.truncate(sure.max(FEW));
        let radio = library.iter().filter(|(_, node)| {
            let config = &node.interface.config;
            let tuned = config.contains_key(TRANSMITS) || config.contains_key(RECEIVES);
            node.listed && tuned && matches!(self, Self::Seat(_)) && self.seat(node).is_some()
        });
        let mut nodes: Vec<_> = nodes.into_iter().map(|(.., key)| key).collect();
        let second = nodes.len().min(1);
        nodes.splice(second..second, radio.map(|(key, _)| &**key));
        nodes
    }
}

pub fn stock(
    library: &Library,
    labels: &BTreeMap<String, Label>,
    rack: &Rack,
    wish: Wish,
    query: &str,
    size: impl Fn(&str) -> Size<Pixels>,
    ticket: impl Fn(&str, Option<&str>) -> f32,
) -> Vec<Shelf> {
    let query = Search::new(query);
    let kinds = Kinds::of(library);
    let current = match wish {
        Wish::Instead(key) => Some(kinds.tile(key)),
        _ => None,
    };
    let likely = if query.blank() {
        wish.likely(library)
    } else {
        vec![]
    };
    let row = |package: &str| Row {
        sign: Sign::new(package, labels),
        lasts: false,
        stock: vec![],
    };
    let mut rows = BTreeMap::new();
    for (key, definition) in library {
        let swapped = Some(key.as_str()) == current;
        if wish.seat(definition).is_none() {
            continue;
        }
        let first = likely.iter().position(|likely| likely == key);
        let package = first.map_or(split(&definition.stem).0, |_| LIKELY);
        let row = rows.entry(package).or_insert_with(|| row(package));
        let listed = definition.listed && !swapped && kinds.tile(key) == key;
        row.lasts |= listed;
        let node = &definition.metadata.name;
        let rank = query.rank(definition, &row.sign.name);
        let name = first.map_or_else(|| node.to_lowercase(), |at| format!("{at:04}"));
        let place = |i| (name.clone(), definition.stem.clone(), i);
        let own = rack.kinds.get(key).map_or(&[][..], Vec::as_slice);
        let open = swapped || rack.open.as_ref() == Some(key);
        if let Some(rank) = rank.filter(|_| listed) {
            row.stock.push((
                place(0),
                Stock {
                    key: key.clone(),
                    kind: key.clone(),
                    name: node.clone(),
                    ware: None,
                    pile: (!own.is_empty()).then_some(Pile {
                        count: own.len(),
                        open,
                    }),
                    origin: None,
                    size: size(key),
                    slot: MIN_SLOT,
                    rank,
                },
            ));
        }
        let all = rank.filter(|_| open).map(|rank| {
            let mut last = [true; 10];
            last[..2].copy_from_slice(&rank[..2]);
            last
        });
        for (i, item) in own.iter().enumerate() {
            let rank = if query.blank() {
                None
            } else {
                query.rank_saved(&item.saved, node, false)
            };
            let Some(rank) = rank.or(all) else {
                continue;
            };
            let node = all.is_none().then_some(&**node);
            let item = ware(item, key, rack.tile, node, rank);
            row.stock.push((place(i + 1), item));
        }
    }
    if matches!(wish, Wish::Any) && !rack.groups.is_empty() {
        let row = rows.entry(SHELF).or_insert_with(|| row(SHELF));
        row.lasts = true;
        let sort = format!("{} group", row.sign.name);
        for item in &rack.groups {
            let saved = &item.saved;
            if let Some(rank) = query.rank_saved(saved, &sort, true) {
                let place = (saved.name.to_lowercase(), String::new(), 0);
                row.stock
                    .push((place, ware(item, "", rack.tile, None, rank)));
            }
        }
    }
    let found = rack.lost.iter().enumerate().filter_map(|(i, item)| {
        let saved = &item.saved;
        let node = saved.node.as_deref();
        let rank = query.rank_saved(saved, node.unwrap_or_default(), true);
        let item = ware(item, "", rack.tile, node, rank?);
        Some(((String::new(), String::new(), i), item))
    });
    let lost = Row {
        stock: found
            .filter(|_| !query.blank() && !matches!(wish, Wish::Seat(_)))
            .collect(),
        ..row(LOST)
    };
    let mut rows: Vec<_> = rows.into_values().chain([lost]).collect();
    let near = |item: &Stock| [item.rank[0], item.rank[1]];
    let found = rows.iter().flat_map(|row| &row.stock);
    if let Some(nearest) = found.map(|(_, item)| near(item)).min() {
        for row in &mut rows {
            row.stock.retain(|(_, item)| near(item) == nearest);
        }
    }
    let mut rows: Vec<_> = rows
        .into_iter()
        .filter(|row| row.lasts || !row.stock.is_empty())
        .collect();
    rows.sort_by_cached_key(|row| row.sign.place());
    let names: Vec<_> = rows
        .iter()
        .map(|row| row.sign.name.to_lowercase())
        .collect();
    for (i, row) in rows.iter_mut().enumerate() {
        row.sign.twin = names.iter().filter(|name| **name == names[i]).count() > 1;
    }
    let shelf = |Row {
                     sign, mut stock, ..
                 }: Row| {
        stock.sort_by(|a, b| a.0.cmp(&b.0));
        let nodes = stock.iter().filter(|(_, item)| item.ware.is_none());
        let mut names: HashMap<String, usize> = HashMap::new();
        for (_, item) in nodes {
            *names.entry(item.name.clone()).or_default() += 1;
        }
        let stock = stock.into_iter().map(|((_, stem, _), mut item)| {
            if item.ware.is_none() && names[&item.name] > 1 {
                item.origin = Some(split(&stem).1.to_owned());
            }
            let ticket = ticket(&item.name, item.origin.as_deref());
            let ticket = ticket + item.pile.map_or(0., |_| PILE);
            item.slot = item.slot.max(item.size.width.into()).max(ticket);
            item
        });
        Shelf {
            sign,
            stock: stock.collect(),
        }
    };
    rows.into_iter().map(shelf).collect()
}

pub fn pack(widths: &[f32], gap: f32, room: f32, lines: usize, rest: f32) -> (usize, usize) {
    let (mut line, mut x) = (1, 0.);
    let mut fit = (0, 1);
    for (i, width) in widths.iter().enumerate() {
        if x > 0. && x + width > room {
            (line, x) = (line + 1, 0.);
        }
        if line > lines {
            return fit;
        }
        x += width + gap;
        if line < lines || x + rest <= room {
            fit = (i + 1, line);
        }
    }
    (widths.len(), line)
}

pub fn share(ins: usize, outs: usize, lines: usize) -> (usize, usize) {
    let outs = outs.min(lines.saturating_sub(ins).max(1));
    (ins.min(lines - outs), outs)
}

#[derive(Clone)]
pub struct Spot {
    pub key: String,
    pub kind: String,
    pub name: String,
    pub ware: Option<Ware>,
    pub pile: Option<Pile>,
    pub origin: Option<String>,
    pub group: usize,
    row: usize,
    pub device: Bounds<Pixels>,
    pub slot: Bounds<Pixels>,
}

pub struct Group {
    pub sign: Sign,
    pub count: usize,
    first: usize,
    plate: Plate,
    pub heading: Bounds<Pixels>,
    pub post: Option<Bounds<Pixels>>,
}

#[derive(Default)]
pub struct Arrangement {
    pub spots: Vec<Spot>,
    pub groups: Vec<Group>,
    pub edges: Vec<Bounds<Pixels>>,
    pub height: f32,
    pub best: usize,
}

impl Arrangement {
    pub fn new(shelves: Vec<Shelf>, width: f32, plate: impl Fn(&Sign) -> Plate) -> Self {
        let mut new = Self::default();
        let mut best = None;
        let mut line: Vec<(usize, f32, Vec<Stock>)> = vec![];
        let mut used = 0.;
        for (group, shelf) in shelves.into_iter().enumerate() {
            let plate = plate(&shelf.sign);
            new.groups.push(Group {
                sign: shelf.sign,
                count: shelf.stock.len(),
                first: 0,
                plate,
                heading: Bounds::default(),
                post: None,
            });
            if shelf.stock.is_empty() {
                continue;
            }
            let own = shelf.stock.iter().map(|item| item.slot).sum::<f32>()
                + GAP * (shelf.stock.len() - 1) as f32;
            let own = own.max(plate.least);
            if !line.is_empty() && used + GROUP_GAP + own > width {
                new.add_line(std::mem::take(&mut line), width, &mut best);
                used = 0.;
            }
            used += own + if line.is_empty() { 0. } else { GROUP_GAP };
            line.push((group, own, shelf.stock));
        }
        if line.is_empty() {
            let rail = Bounds::new(pos(0., BARE), size(px(width), px(EDGE)));
            new.height = rail.bottom().into();
            new.edges.push(rail);
        } else {
            new.add_line(line, width, &mut best);
        }
        new.best = best.map_or(0, |(_, at)| at);
        new
    }

    fn add_line(
        &mut self,
        line: Vec<(usize, f32, Vec<Stock>)>,
        width: f32,
        best: &mut Option<(SearchRank, usize)>,
    ) {
        let above = self.height;
        let top = above + TOP;
        let mut row: Vec<(usize, f32, Stock)> = vec![];
        let mut rows = vec![];
        let mut posts = vec![];
        let mut start = 0.;
        let last = line.len() - 1;
        for (i, (group, own, stock)) in line.into_iter().enumerate() {
            if start > 0. {
                posts.push((group, start - (GROUP_GAP + POST) * 0.5));
            }
            let room = if i == last { width - start } else { own };
            let sign = size(px(self.groups[group].plate.fit(room)), px(HEADING));
            self.groups[group].heading = Bounds::new(pos(start, top), sign);
            self.groups[group].first = usize::MAX;
            let mut x = start;
            for item in stock {
                let slot = item.slot;
                if !row.is_empty() && x + slot > width + 0.5 {
                    rows.push(std::mem::take(&mut row));
                    x = 0.;
                }
                row.push((group, x, item));
                x += slot + GAP;
            }
            start += own + GROUP_GAP;
        }
        rows.push(row);
        self.height = top + HEADING;
        for (i, row) in rows.into_iter().enumerate() {
            if i > 0 {
                self.height += ROW_GAP;
            }
            let tallest = row.iter().map(|(.., item)| item.size.height);
            self.height += f32::from(tallest.fold(px(0.), Pixels::max));
            let foot = self.height;
            self.height += FOOT + EDGE;
            for (group, x, item) in row {
                let index = self.spots.len();
                let first = &mut self.groups[group].first;
                *first = index.min(*first);
                if best.is_none_or(|(rank, _)| item.rank < rank) {
                    *best = Some((item.rank, index));
                }
                let device =
                    Bounds::new(pos(x, foot) - pos(0., item.size.height.into()), item.size);
                let slot = size(px(item.slot), item.size.height + px(FOOT + EDGE));
                self.spots.push(Spot {
                    key: item.key,
                    kind: item.kind,
                    name: item.name,
                    ware: item.ware,
                    pile: item.pile,
                    origin: item.origin,
                    group,
                    row: self.edges.len(),
                    slot: Bounds::new(device.origin, slot),
                    device,
                });
            }
            let edge = size(px(width), px(EDGE));
            self.edges.push(Bounds::new(pos(0., foot + FOOT), edge));
            for (group, x) in posts.drain(..) {
                let extent = size(px(POST), px(foot + FOOT - above));
                self.groups[group].post = Some(Bounds::new(pos(x, above), extent));
            }
        }
    }

    pub fn find(&self, key: &str) -> Option<usize> {
        self.spots.iter().position(|spot| spot.key == key)
    }

    pub fn step(&self, at: usize, way: Way) -> usize {
        let last = self.spots.len().saturating_sub(1);
        match way {
            Way::Back => at.saturating_sub(1),
            Way::On => (at + 1).min(last),
            Way::First => 0,
            Way::Last => last,
            Way::Up => self.across(at, true),
            Way::Down => self.across(at, false),
            Way::PageUp => self.leap(at, true),
            Way::PageDown => self.leap(at, false),
        }
    }

    fn across(&self, at: usize, up: bool) -> usize {
        let Some(from) = self.spots.get(at) else {
            return 0;
        };
        let row = if up {
            from.row.checked_sub(1)
        } else {
            Some(from.row + 1)
        };
        let away = |spot: &Spot| f32::from(spot.device.center().x - from.device.center().x).abs();
        (0..self.spots.len())
            .filter(|i| Some(self.spots[*i].row) == row)
            .min_by(|a, b| away(&self.spots[*a]).total_cmp(&away(&self.spots[*b])))
            .unwrap_or(at)
    }

    pub fn first_of(&self, group: usize) -> Option<usize> {
        let group = self.groups.get(group)?;
        (group.count > 0).then_some(group.first)
    }

    fn leap(&self, at: usize, back: bool) -> usize {
        let Some(group) = self.spots.get(at).map(|spot| spot.group) else {
            return 0;
        };
        let next = if back {
            (0..group).rev().find_map(|g| self.first_of(g))
        } else {
            (group + 1..self.groups.len()).find_map(|g| self.first_of(g))
        };
        next.or_else(|| self.first_of(group)).unwrap_or(at)
    }

    pub fn band(&self, at: usize) -> (f32, f32) {
        let Some(spot) = self.spots.get(at) else {
            return (0., 0.);
        };
        let row = self.spots.iter().filter(|other| other.row == spot.row);
        let mut top = f32::from(spot.device.top());
        for other in row {
            let first = self.first_of(other.group).map(|i| self.spots[i].row);
            top = top.min(if first == Some(spot.row) {
                f32::from(self.groups[other.group].heading.top()) - TOP
            } else {
                f32::from(other.device.top()) - ROW_GAP * 0.5
            });
        }
        (top, f32::from(self.edges[spot.row].bottom()))
    }

    pub fn at(&self, point: Pos) -> Option<usize> {
        self.spots
            .iter()
            .position(|spot| spot.slot.contains(&point))
    }

    pub fn reveal(&self, at: usize, offset: f32, view: f32) -> f32 {
        let (top, bottom) = self.band(at);
        self.limit(offset.max(bottom + END - view).min(top), view)
    }

    pub fn limit(&self, offset: f32, view: f32) -> f32 {
        offset.clamp(0., (self.height + END - view).max(0.))
    }

    pub fn in_view(&self, at: usize, offset: f32, view: f32) -> usize {
        let shown = |i: &usize| {
            let (top, bottom) = (
                self.spots[*i].device.top(),
                self.edges[self.spots[*i].row].bottom(),
            );
            f32::from(top) >= offset - 1. && f32::from(bottom) <= offset + view + 1.
        };
        if self.spots.get(at).is_none() || shown(&at) {
            return at;
        }
        let row = self.spots[at].row;
        let x = self.spots[at].device.center().x;
        let away = |i: &usize| {
            let spot = &self.spots[*i];
            (
                spot.row.abs_diff(row),
                f32::from(spot.device.center().x - x).abs(),
            )
        };
        (0..self.spots.len())
            .filter(shown)
            .min_by(|a, b| {
                let (a, b) = (away(a), away(b));
                a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
            })
            .unwrap_or(at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::{catalog::Catalog, sources::Paths};
    use serde_json::{Value, json};
    use std::{fs, sync::Arc};

    type Labels = BTreeMap<String, Label>;

    fn stock(
        library: &Library,
        labels: &Labels,
        current: Option<&str>,
        query: &str,
        size: impl Fn(&str) -> Size<Pixels>,
        ticket: impl Fn(&str, Option<&str>) -> f32,
    ) -> Vec<Shelf> {
        let rack = Rack::default();
        let wish = current.map_or(Wish::Any, Wish::Instead);
        super::stock(library, labels, &rack, wish, query, size, ticket)
    }

    const SHIPPED: [(&str, &str, &str, &str); 9] = [
        (
            "@gemma/basics",
            "Basics",
            "Create and assemble values",
            "Button button, Chain chain, Filter filter, Find find, Item item, Join Text join-text, List list, \
             Number number, Repeat repeat, Sort sort, Split Text split-text, Text text, Toggle toggle, Total total",
        ),
        (
            "@gemma/data",
            "Data",
            "Read and write files, and take values out of them",
            "Folder folder, Load load, Parse parse, Pick pick, Record record, Save save, Table table",
        ),
        (
            "@gemma/math",
            "Math",
            "Calculate and compare values",
            "Clamp clamp, Compare compare, Equals equals, Linear Interpolate linear-interpolate, Logic logic, \
             Math math, Range range, Trig trig",
        ),
        (
            "@gemma/signals",
            "Signals",
            "Route signals, detect events and remember state",
            "Changed changed, Counter counter, Delay delay, Hold hold, \
             Previous previous, Rising Edge rising-edge, Sample sample, Switch switch",
        ),
        (
            "@gemma/motion",
            "Motion",
            "Drive animation and timing",
            "Accumulate accumulate, Alarm alarm, Clock clock, Curve curve, Falloff falloff, \
             History history, Noise noise, Oscillator oscillator, Progress progress, Smooth smooth, Spring spring, \
             Stagger stagger",
        ),
        (
            "@gemma/devices",
            "Devices",
            "Keys, controllers, lights and other programs",
            "Control control, Control Out control-out, Lights lights, Notes notes, Notes Out notes-out, OSC osc, \
             OSC Out osc-out, Pointer pointer, Serial serial",
        ),
        (
            "@gemma/graphics",
            "Graphics",
            "Draw paths, mix colors and composite images",
            "Cel cel, Color color, Composite composite, Image image, \
             Mask mask, Mix mix, Paint paint, Path path, Pick Text pick-text, Point on Path point-on-path, \
             Remove Background remove-background, Shader shader, Shape shape, \
             Text Layout text-layout, Trim Path trim-path",
        ),
        (
            "@gemma/scene",
            "Scene",
            "Transform geometry and project it through a camera",
            "Ambient Light ambient-light, Apply Transform apply-transform, Attach to Surface attach-to-surface, Camera camera, \
             Deform deform, Distribute distribute, Extrude extrude, Instance instance, Lamp lamp, Lens lens, \
             Material material, Mesh mesh, Motion Map motion-map, Object object, Parent parent, Pose pose, \
             Project Point project-point, Render render, Sun sun, Surface Shader surface-shader, Sweep sweep, \
             Transform transform, Transform 3D transform-3d, Wrap Drawing wrap-drawing",
        ),
        (
            "@gemma/sound",
            "Sound",
            "Play, mix and measure sound",
            "Echo echo, Pan pan, Room room, Sound sound, Sound Filter sound-filter, Sound Input sound-input, \
             Sound Level sound-level, Sound Mix sound-mix, Speaker speaker, Spectrum spectrum, Tone tone, Waveform waveform",
        ),
    ];

    fn nodes(list: &str) -> impl Iterator<Item = (&str, &str)> {
        list.split(", ").map(|node| node.rsplit_once(' ').unwrap())
    }

    fn open(root: std::path::PathBuf) -> (Library, Labels) {
        let (_, catalog) = Catalog::open(Paths { root }.read().unwrap()).unwrap();
        (catalog.entries, catalog.sources.project.labels.clone())
    }

    fn project() -> (Library, Labels) {
        let folder = tempfile::tempdir_in("target").unwrap();
        let root = folder.path().canonicalize().unwrap();
        let write = |path: String, text: String| {
            let path = root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        let node = |name: &str| format!("export default {{ name: {name:?} }}");
        let mut dependencies = json!({});
        let mut package = |key: &str, range: &str, dir: &str, mut manifest: Value, list: &str| {
            dependencies[key] = range.into();
            for (name, id) in nodes(list) {
                manifest["gemma"]["nodes"][id] = format!("./{id}.js").into();
                write(format!("{dir}/{id}.js"), node(name));
            }
            write(format!("{dir}/package.json"), manifest.to_string());
        };
        for (key, name, description, list) in SHIPPED {
            let label = json!({ "displayName": name, "description": description });
            let manifest = json!({ "name": key, "gemma": label });
            let dir = format!("libraries/{}", name.to_lowercase());
            package(key, "workspace:*", &dir, manifest, list);
        }
        package(
            "@studio/prints",
            "workspace:*",
            "libraries/prints",
            json!({
                "name": "@studio/prints",
                "description": "Not for the shelf",
                "gemma": { "displayName": "Colors", "description": "Palettes for print" },
            }),
            "Palette palette, Shade shade, Shade shade-soft",
        );
        package(
            "colors-old",
            "npm:colors@1",
            "node_modules/colors-old",
            json!({ "name": "colors", "gemma": { "displayName": "colors" } }),
            "Palette palette",
        );
        package(
            "@studio/plain",
            "workspace:*",
            "libraries/plain",
            json!({ "name": "@studio/plain", "description": "Shapes for print" }),
            "Square square",
        );
        for (key, manifest) in [
            ("@gemma/core", json!({ "gemma": { "displayName": "Core" } })),
            ("helpers", json!({ "gemma": { "nodes": {} } })),
        ] {
            dependencies[key] = "1".into();
            write(
                format!("node_modules/{key}/package.json"),
                manifest.to_string(),
            );
        }
        write("nodes/own.js".into(), node("Own"));
        let manifest = json!({ "workspaces": ["libraries/*"], "dependencies": dependencies });
        write("package.json".into(), manifest.to_string());
        open(root)
    }

    fn device(key: &str) -> Size<Pixels> {
        let even = key.len().is_multiple_of(2);
        size(
            px(if even { 88. } else { 127. }),
            px(if even { 143. } else { 62. }),
        )
    }

    fn ticket(name: &str, origin: Option<&str>) -> f32 {
        (name.len() + origin.map_or(0, str::len)) as f32 * 7. + 30.
    }

    fn plate(sign: &Sign) -> Plate {
        let name = sign.name.len() + sign.origin().map_or(0, str::len);
        let least = name as f32 * 9. + 44.;
        Plate {
            least,
            full: least + sign.description.len() as f32 * 7.,
        }
    }

    fn names(shelf: &Shelf) -> Vec<&str> {
        shelf.stock.iter().map(|item| item.name.as_str()).collect()
    }

    fn assert_shipped(shelves: &[Shelf]) {
        assert_eq!(shelves.len(), SHIPPED.len());
        for (shelf, (key, name, description, list)) in shelves.iter().zip(SHIPPED) {
            let sign = &shelf.sign;
            assert_eq!(
                (&*sign.package, &*sign.name, &*sign.description),
                (key, name, description)
            );
            let stock = shelf.stock.iter();
            let found: Vec<_> = stock
                .map(|item| (item.name.clone(), item.key.clone()))
                .collect();
            let expected = nodes(list).map(|(name, id)| (name.into(), format!("{key}#{id}")));
            assert_eq!(found, expected.collect::<Vec<_>>());
        }
    }

    #[test]
    fn other_packages_follow_the_shipped_ones_and_the_project_comes_last() {
        let (library, labels) = project();
        let shelves = stock(&library, &labels, None, "", device, ticket);
        let (shipped, others) = shelves.split_at(SHIPPED.len());
        assert_shipped(shipped);
        let others: Vec<_> = others
            .iter()
            .map(|shelf| {
                let sign = &shelf.sign;
                let label = (&*sign.package, &*sign.name, &*sign.description);
                (label, names(shelf))
            })
            .collect();
        assert_eq!(
            others,
            [
                (
                    ("@studio/plain", "@studio/plain", "Shapes for print"),
                    vec!["Square"]
                ),
                (
                    ("@studio/prints", "Colors", "Palettes for print"),
                    vec!["Palette", "Shade", "Shade"]
                ),
                (("colors-old", "colors", ""), vec!["Palette"]),
                (("", "Project", "Only in this project"), vec!["Own"]),
            ]
        );
    }

    #[test]
    fn equal_names_tell_their_origin() {
        let (mut library, labels) = project();
        let shelves = stock(&library, &labels, None, "", device, ticket);
        let sign = |shelves: &[Shelf], package: &str| {
            let mut signs = shelves.iter().map(|shelf| shelf.sign.clone());
            signs.find(|sign| sign.package == package).unwrap()
        };
        let origins = shelves.iter().filter_map(|shelf| shelf.sign.origin());
        assert_eq!(
            origins.collect::<Vec<_>>(),
            ["@studio/prints", "colors-old"]
        );
        let lines = |package: &str| {
            let sign = sign(&shelves, package);
            let (name, origin) = sign.lines();
            (name.to_owned(), origin.map(str::to_owned))
        };
        assert_eq!(lines("@gemma/basics"), ("Basics".into(), None));
        assert_eq!(
            lines("@studio/prints"),
            ("Colors".into(), Some("@studio/prints".into()))
        );
        assert_eq!(
            lines("@studio/plain"),
            ("plain".into(), Some("@studio".into()))
        );

        let mut stocks = shelves.iter();
        let prints = stocks.find(|shelf| shelf.sign.package == "@studio/prints");
        let prints = &prints.unwrap().stock;
        let origins: Vec<_> = prints.iter().map(|item| item.origin.as_deref()).collect();
        assert_eq!(origins, [None, Some("shade"), Some("shade-soft")]);
        assert_eq!(
            prints[0].slot,
            MIN_SLOT.max(device("@studio/prints#palette").width.into())
        );
        assert!(prints[2].slot >= ticket("Shade", Some("shade-soft")));

        Arc::make_mut(library.get_mut("colors-old#palette").unwrap()).listed = false;
        let shelves = stock(&library, &labels, None, "", device, ticket);
        assert_eq!(sign(&shelves, "@studio/prints").origin(), None);
        assert!(
            shelves
                .iter()
                .all(|shelf| shelf.sign.package != "colors-old")
        );
        let bare = stock(&library, &Labels::new(), None, "", device, ticket);
        assert_eq!(sign(&bare, "@gemma/math").name, "@gemma/math");
        let packages: Vec<_> = bare.iter().map(|shelf| &shelf.sign.package).collect();
        assert!(packages.is_sorted_by_key(|package| {
            ORDER
                .iter()
                .position(|name| name == package)
                .unwrap_or(ORDER.len())
        }));
    }

    #[test]
    fn a_search_keeps_the_order_and_lifts_the_best_answer() {
        let (mut library, labels) = project();
        for key in ["graphics#color", "graphics#mix", "basics#repeat"] {
            let entry = library.get_mut(&format!("@gemma/{key}")).unwrap();
            Arc::make_mut(entry).metadata.tags.push("list".into());
        }
        let shelves = stock(&library, &labels, None, "  LiSt  ", device, ticket);
        let all = stock(&library, &labels, None, "", device, ticket);
        let count = |shelves: &[Shelf]| -> Vec<_> {
            let packages = |shelves: &[Shelf]| -> Vec<_> {
                let packages = shelves.iter().map(|shelf| shelf.sign.package.clone());
                packages.collect()
            };
            assert_eq!(packages(shelves), packages(&all));
            let filled = shelves.iter().filter(|s| !s.stock.is_empty());
            filled
                .map(|s| (s.sign.name.clone(), s.stock.len()))
                .collect()
        };
        let [basics, graphics, colors, other] =
            ["Basics", "Graphics", "Colors", "colors"].map(String::from);
        assert_eq!(
            count(&shelves),
            [(basics.clone(), 2), (graphics.clone(), 2)]
        );
        let found = Arrangement::new(shelves, 800., plate);
        let keys: Vec<_> = found.spots.iter().map(|spot| spot.name.as_str()).collect();
        assert_eq!(keys, ["List", "Repeat", "Color", "Mix"]);
        assert_eq!(found.spots[found.best].name, "List");
        let place = |package: &str| ORDER.iter().position(|name| *name == package).unwrap();
        assert_eq!(found.first_of(place("@gemma/math")), None);
        assert_eq!(found.first_of(place("@gemma/graphics")), Some(2));

        let search = |query: &str| count(&stock(&library, &labels, None, query, device, ticket));
        assert_eq!(search("colors"), [(colors.clone(), 3), (other.clone(), 1)]);
        assert_eq!(search("prints soft"), [(colors.clone(), 1)]);
        assert_eq!(search("colors palette"), [(colors, 1), (other, 1)]);
        assert_eq!(search("sources"), []);
        for (query, name) in [("al", "Alarm"), ("ota", "Total")] {
            let found = stock(&library, &labels, None, query, device, ticket);
            let found = Arrangement::new(found, 800., plate);
            let names: Vec<_> = found.spots.iter().map(|spot| spot.name.as_str()).collect();
            assert_eq!(names, [name]);
        }
        let mut tag = |key: &str, tag: &str, description: &str| {
            let entry = Arc::make_mut(library.get_mut(&format!("@gemma/{key}")).unwrap());
            entry.metadata.tags.push(tag.into());
            entry.metadata.description = description.into();
        };
        tag("math#math", "times", "");
        tag("signals#sample", "Time", "Keep a value");
        tag("motion#clock", "time", "Read the time");
        tag("basics#list", "colors", "Join colors");
        let time = stock(&library, &labels, None, "time", device, ticket);
        let time = Arrangement::new(time, 800., plate);
        let names: Vec<_> = time.spots.iter().map(|spot| spot.name.as_str()).collect();
        assert_eq!(names, ["Math", "Sample", "Clock"]);
        assert_eq!(time.spots[time.best].name, "Clock");
        for query in ["Colors", "@studio/prints"] {
            let whole = stock(&library, &labels, None, query, device, ticket);
            let whole = Arrangement::new(whole, 800., plate);
            assert_eq!(whole.spots[whole.best].key, "@studio/prints#palette");
        }

        Arc::make_mut(library.get_mut("@gemma/basics#repeat").unwrap()).listed = false;
        let swap = stock(
            &library,
            &labels,
            Some("@gemma/basics#list"),
            "list",
            device,
            ticket,
        );
        assert_eq!(count(&swap), [(graphics, 2)]);
        let none = Arrangement::new(
            stock(&library, &labels, None, "no such node", device, ticket),
            800.,
            plate,
        );
        assert!(none.spots.is_empty());
        assert_eq!(none.edges.len(), 1);
        assert_eq!(none.edges[0].bottom(), px(none.height));
        assert_eq!(none.groups.len(), all.len());
        let ways = [Way::On, Way::Last, Way::Down, Way::PageDown];
        assert_eq!(ways.map(|way| none.step(0, way)), [0; 4]);
    }

    #[test]
    fn variants_stand_behind_their_node_when_someone_asks_for_them() {
        let (library, labels) = project();
        let ware = |name: &str, node: &str, kind: Option<&str>| Ware {
            saved: Arc::new(Saved::sample(name, Some(node), kind)),
            trouble: kind.is_none().then(|| "It is damaged.".into()),
        };
        let [mix, shader] = ["@gemma/graphics#mix", "@gemma/scene#surface-shader"];
        let mut rack = Rack {
            tile: size(px(160.), px(100.)),
            ..Default::default()
        };
        let mut soft = [ware("Dusk", "Mix", Some(mix)), ware("Torn", "Mix", None)];
        let dusk = Arc::get_mut(&mut soft[0].saved).unwrap();
        (dusk.about, dusk.tags) = ("Evening light".into(), vec!["Sun set".into()]);
        rack.kinds.insert(mix.into(), soft.into());
        let glow = ware("Dusk glow", "Surface Shader", Some(shader));
        rack.kinds.insert(shader.into(), vec![glow]);
        rack.lost = vec![ware("Dusk far", "Elsewhere", Some("@else/where#node"))];
        let wish = |current: Option<&'static str>| current.map_or(Wish::Any, Wish::Instead);
        let find = |rack: &Rack, current, query| {
            let shelves = super::stock(
                &library,
                &labels,
                rack,
                wish(current),
                query,
                device,
                ticket,
            );
            Arrangement::new(shelves, 800., plate)
        };
        let names = |tray: &Arrangement| -> Vec<String> {
            tray.spots.iter().map(|spot| spot.name.clone()).collect()
        };
        let shut = find(&rack, None, "");
        assert!(shut.spots.iter().all(|spot| spot.ware.is_none()));
        assert!(shut.groups.iter().all(|group| group.sign.package != LOST));
        let pile = |tray: &Arrangement, key: &str| {
            let mut spots = tray.spots.iter();
            spots.find(|spot| spot.key == key).unwrap().pile
        };
        let closed = Pile {
            count: 2,
            open: false,
        };
        assert_eq!(pile(&shut, mix), Some(closed));
        assert_eq!(pile(&shut, "@gemma/graphics#cel"), None);

        rack.open = Some(mix.into());
        let open = find(&rack, None, "");
        let at = open.spots.iter().position(|spot| spot.key == mix).unwrap();
        assert_eq!(names(&open)[at..at + 4], ["Mix", "Dusk", "Torn", "Paint"]);
        let spot = &open.spots[at + 1];
        assert_eq!((&*spot.kind, spot.device.size), (mix, rack.tile));
        assert_eq!(spot.key, format!("{mix}\nMix/Dusk"));
        assert!(pile(&open, mix).unwrap().open);
        assert_eq!(open.spots.len(), shut.spots.len() + 2);

        rack.open = None;
        let found = find(&rack, None, "dusk");
        assert_eq!(names(&found), ["Dusk", "Dusk glow", "Dusk far"]);
        assert_eq!(found.best, 0);
        let origins = found.spots.iter().map(|spot| spot.origin.as_deref());
        let nodes = [Some("Mix"), Some("Surface Shader"), Some("Elsewhere")];
        assert!(origins.eq(nodes));
        assert_eq!(found.groups[found.spots[2].group].sign.name, "Not here");
        assert_eq!(names(&find(&rack, None, "shader glow")), ["Dusk glow"]);
        assert_eq!(names(&find(&rack, None, "elsewhere")), ["Dusk far"]);
        assert_eq!(names(&find(&rack, None, "mix")), ["Mix", "Sound Mix"]);
        assert_eq!(names(&find(&rack, None, "evening")), ["Dusk"]);
        assert_eq!(names(&find(&rack, None, "sunset")), ["Dusk"]);

        let swap = find(&rack, Some(mix), "");
        assert!(!swap.spots.iter().any(|spot| spot.key == mix));
        let own = swap.spots.iter().filter(|spot| spot.ware.is_some());
        let own: Vec<_> = own.map(|spot| &*spot.name).collect();
        assert_eq!(own, ["Dusk", "Torn"]);
    }

    #[test]
    fn devices_stand_on_their_edge_inside_the_tray_without_overlap() {
        let (library, labels) = project();
        for width in [540., 836., 1010.] {
            let shelves = stock(&library, &labels, None, "", device, ticket);
            let tray = Arrangement::new(shelves, width, plate);
            assert_eq!(tray.spots.len(), library.len());
            for (i, spot) in tray.spots.iter().enumerate() {
                let edge = tray.edges[spot.row];
                assert_eq!(spot.device.bottom() + px(FOOT), edge.top());
                assert_eq!(spot.slot.bottom(), edge.bottom());
                assert!(spot.slot.right() <= px(width + 0.5));
                assert!(spot.slot.top() >= tray.groups[spot.group].heading.bottom());
                for other in &tray.spots[i + 1..] {
                    assert!(
                        !spot.slot.intersects(&other.slot),
                        "{} {}",
                        spot.key,
                        other.key
                    );
                }
            }
            assert!(f32::from(tray.edges.last().unwrap().bottom()) <= tray.height);
            for pair in tray.groups.windows(2) {
                assert!(pair[1].heading.top() >= pair[0].heading.top());
            }
        }
        let pair = |width| {
            let fixed = |_: &str| size(px(140.), px(96.));
            let mut shelves = stock(&library, &labels, None, "", fixed, ticket);
            shelves.truncate(2);
            for shelf in &mut shelves {
                shelf.stock.truncate(2);
            }
            Arrangement::new(shelves, width, plate)
        };
        let wide = pair(836.);
        let narrow = pair(540.);
        assert_eq!(wide.groups[0].heading.top(), wide.groups[1].heading.top());
        assert!(narrow.groups[0].heading.top() < narrow.groups[1].heading.top());
    }

    #[test]
    fn a_sign_and_a_post_belong_to_one_shelf() {
        let (library, labels) = project();
        let small = |_: &str| size(px(40.), px(62.));
        let two = stock(&library, &labels, None, "palette", small, ticket);
        let narrow = Arrangement::new(two, 540., plate);
        assert_eq!(narrow.spots.len(), 2);
        let mut posts = 0;
        for tray in [540., 836., 1010.]
            .map(|width| {
                let shelves = stock(&library, &labels, None, "", device, ticket);
                Arrangement::new(shelves, width, plate)
            })
            .iter()
            .chain([&narrow])
        {
            let shown: Vec<_> = tray.groups.iter().filter(|g| g.count > 0).collect();
            for (i, group) in shown.iter().enumerate() {
                let first = &tray.spots[group.first];
                assert_eq!(group.heading.left(), first.device.left());
                assert!(group.heading.size.width >= px(plate(&group.sign).least));
                assert!(group.heading.right() <= tray.edges[first.row].right());
                let before = i.checked_sub(1).map(|i| shown[i]);
                let shared = before.filter(|b| b.heading.top() == group.heading.top());
                assert_eq!(group.post.is_some(), shared.is_some());
                let (Some(before), Some(post)) = (shared, group.post) else {
                    continue;
                };
                posts += 1;
                let above = first.row.checked_sub(1).map(|row| tray.edges[row].bottom());
                assert_eq!(post.top(), above.unwrap_or_default());
                assert_eq!(post.bottom(), tray.edges[first.row].top());
                assert!(post.left() > before.heading.right());
                assert!(post.left() > tray.spots[group.first - 1].slot.right());
                assert!(post.right() < group.heading.left());
            }
        }
        assert!(posts > 2);
    }

    #[test]
    fn a_sign_shows_its_description_where_its_shelf_has_room() {
        let long = Plate {
            least: 100.,
            full: 400.,
        };
        let fits = [500., 400., 260., 240., 80.].map(|room| long.fit(room));
        assert_eq!(fits, [400., 400., 260., 100., 80.]);
        let short = Plate {
            least: 100.,
            full: 160.,
        };
        assert_eq!(
            [200., 160., 150.].map(|room| short.fit(room)),
            [160., 160., 100.]
        );

        let (library, labels) = project();
        let tray = |query: &str| {
            let shelves = stock(&library, &labels, None, query, device, ticket);
            Arrangement::new(shelves, 836., plate)
        };
        let groups = tray("").groups;
        for group in &groups[..SHIPPED.len()] {
            let full = px(plate(&group.sign).full);
            assert_eq!(group.heading.size.width, full, "{}", group.sign.name);
        }
        let found = tray("project");
        let mut shown = found.groups.iter().filter(|group| group.count > 0);
        let (scene, project) = (shown.next().unwrap(), shown.next().unwrap());
        assert!(shown.next().is_none());
        assert_eq!(scene.heading.top(), project.heading.top());
        assert_eq!(scene.heading.size.width, px(plate(&scene.sign).least));
        assert_eq!(project.heading.size.width, px(plate(&project.sign).full));
    }

    #[test]
    fn a_long_package_loses_its_middle() {
        let width = |text: &str| text.chars().count() as f32;
        let short = |id: &str, room: f32| brief(id, room, width);
        assert_eq!(short("@studio/colors", 14.), "@studio/colors");
        assert_eq!(short("@studio/lower-thirds-a", 13.), "@studi…irds-a");
        assert_eq!(short("@studio/lower-thirds-b", 13.), "@studi…irds-b");
        assert_eq!(short("ångström-ångström", 6.), "ång…öm");
        assert_eq!(short("colors", 1.), "…");
        assert_eq!(short("colors", 0.), "");
        assert_eq!(short("", 0.), "");
    }

    #[test]
    fn keys_reach_every_device_and_stay_in_the_tray() {
        let (library, labels) = project();
        let shelves = stock(&library, &labels, None, "", device, ticket);
        let tray = Arrangement::new(shelves, 836., plate);
        let end = library.len() - 1;
        let ends = [
            (0, Way::Back),
            (end, Way::On),
            (end, Way::First),
            (0, Way::Last),
        ];
        assert_eq!(ends.map(|(at, way)| tray.step(at, way)), [0, end, 0, end]);
        for at in 0..tray.spots.len() {
            let (up, down) = (tray.across(at, true), tray.across(at, false));
            let row = tray.spots[at].row;
            assert_eq!(tray.spots[up].row, row.saturating_sub(1));
            assert_eq!(tray.spots[down].row, (row + 1).min(tray.edges.len() - 1));
        }
        let mut at = 2;
        let mut shelves = vec![];
        let last = tray.groups.len() - 1;
        for _ in 0..last + 2 {
            at = tray.leap(at, false);
            shelves.push(tray.spots[at].group);
        }
        assert_eq!(shelves, (1..=last).chain([last, last]).collect::<Vec<_>>());
        assert_eq!(tray.spots[tray.leap(at, true)].group, last - 1);
        assert_eq!(tray.leap(2, true), 0);
    }

    #[test]
    fn a_caption_counts_the_sockets_that_do_not_fit() {
        let six = [40.; 6];
        assert_eq!(pack(&six, 10., 100., 3, 30.), (6, 3));
        assert_eq!(pack(&six, 10., 100., 2, 30.), (3, 2));
        assert_eq!(pack(&six, 10., 100., 1, 30.), (1, 1));
        assert_eq!(pack(&six, 10., 100., usize::MAX, 0.), (6, 3));
        assert_eq!(pack(&[], 10., 100., 2, 30.), (0, 1));
        assert_eq!(share(1, 1, 3), (1, 1));
        assert_eq!(share(5, 1, 3), (2, 1));
        assert_eq!(share(1, 5, 3), (1, 2));
        assert_eq!(share(5, 5, 3), (2, 1));
    }

    #[test]
    fn scrolling_shows_whole_rows_and_no_more_than_needed() {
        let (library, labels) = project();
        let shelves = stock(&library, &labels, None, "", device, ticket);
        let tray = Arrangement::new(shelves, 540., plate);
        let view = 420.;
        let last = tray.spots.len() - 1;
        assert_eq!(tray.reveal(0, 0., view), 0.);
        let down = tray.reveal(last, 0., view);
        assert_eq!(down, tray.height + END - view);
        assert_eq!(tray.reveal(last, down, view), down);
        assert_eq!(tray.reveal(0, down, view), 0.);
        for at in 0..=last {
            for from in [0., down] {
                let offset = tray.reveal(at, from, view);
                let (top, bottom) = tray.band(at);
                assert!(
                    top >= offset - 0.01 && bottom <= offset + view,
                    "{at} {from}"
                );
                assert_eq!(tray.in_view(at, offset, view), at);
            }
        }
        let near = tray.in_view(0, down, view);
        assert!(tray.spots[near].row > 0);
        assert!(f32::from(tray.spots[near].device.top()) >= down - 1.);
        assert_eq!(tray.limit(300., tray.height * 2.), 0.);
    }
}
