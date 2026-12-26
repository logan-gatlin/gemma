use gemma::{Flaw, Zone as Written};
use std::collections::HashSet;

pub(super) const COLUMN: f32 = 264.;
pub(super) const PITCH: f32 = 308.;
pub(super) const UNIT: f32 = 40.;
pub(super) const GAP: f32 = 12.;
pub(super) const TOP: f32 = 18.;
const SIDE: f32 = 2.;
const MARGIN: f32 = 22.;
const FOOT: f32 = 22.;
const BEND: f32 = 9.;
const NEARLY: f32 = 0.001;
const WIDEST: u16 = 8;
const SHAPE: f32 = 1.6;
const EVEN: u32 = 2;
const TOGETHER: u16 = 4;
const EMPTY: [u16; 2] = [2, 12];
const SIZES: [[u16; 2]; 8] = [
    EMPTY,
    [3, 12],
    [4, 14],
    [4, 18],
    [5, 20],
    [6, 21],
    [7, 25],
    [WIDEST, 30],
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Cell {
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
}

impl From<[u16; 4]> for Cell {
    fn from([x, y, w, h]: [u16; 4]) -> Self {
        Self { x, y, w, h }
    }
}

impl From<Cell> for [u16; 4] {
    fn from(Cell { x, y, w, h }: Cell) -> Self {
        [x, y, w, h]
    }
}

impl Cell {
    fn span(self) -> u16 {
        self.w.div_ceil(2)
    }

    fn right(self) -> u32 {
        u32::from(self.x) + u32::from(self.w)
    }

    fn end(self) -> u32 {
        u32::from(self.y) + u32::from(self.h)
    }

    fn over(self, other: Self) -> bool {
        u32::from(self.x) < other.right() && u32::from(other.x) < self.right()
    }

    fn hits(self, other: Self) -> bool {
        self.over(other) && u32::from(self.y) < other.end() && u32::from(other.y) < self.end()
    }

    pub fn spot(self) -> [f32; 2] {
        let half = if self.x % 2 == 0 { 0. } else { 138. };
        let x = SIDE + MARGIN + f32::from(self.x / 2) * PITCH + half;
        [x, TOP + f32::from(self.y) * UNIT]
    }

    pub fn extent(self) -> [f32; 2] {
        let width = match self.w {
            1 => 126.,
            w => f32::from(w / 2) * PITCH - PITCH + COLUMN,
        };
        [width, f32::from(self.h) * UNIT - GAP]
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Control {
    pub node: String,
    pub key: String,
    pub name: Option<String>,
    pub cell: Cell,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Zone {
    pub name: Option<String>,
    pub titles: Vec<Cell>,
    pub controls: Vec<Control>,
}

impl Control {
    fn named(&self) -> String {
        format!("{}.{}", self.node, self.key)
    }
}

impl Zone {
    fn holds(&self, node: &str) -> bool {
        self.controls.iter().any(|control| control.node == node)
    }

    fn head(&self) -> u16 {
        u16::from(self.name.is_some())
    }

    fn cells(&self) -> impl Iterator<Item = Cell> {
        let controls = self.controls.iter().map(|control| control.cell);
        self.titles.iter().copied().chain(controls)
    }
}

#[derive(Clone, Copy)]
pub(super) enum Stroke {
    Line([f32; 2], [f32; 2]),
    Bend([f32; 2], [f32; 2], [f32; 2]),
}

struct Fit {
    cell: Cell,
    title: Option<Cell>,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Landing {
    pub cell: Cell,
    change: Change,
}

#[derive(Clone, Copy, PartialEq)]
enum Change {
    Swap(usize, usize),
    Begin,
    Join(usize),
}

struct Block {
    zone: usize,
    wide: u16,
    high: u16,
    cells: Vec<Cell>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Panel {
    pub zones: Vec<Zone>,
    spare: [u16; 2],
}

impl From<Vec<Written>> for Panel {
    fn from(zones: Vec<Written>) -> Self {
        let zones = zones.into_iter().map(|zone| {
            let mut labels = zone.labels;
            let controls = zone.controls.into_iter().filter_map(|(name, cell)| {
                let (node, key) = name.split_once('.')?;
                Some(Control {
                    node: node.to_owned(),
                    key: key.to_owned(),
                    name: labels.swap_remove(&name),
                    cell: cell.into(),
                })
            });
            Zone {
                controls: controls.collect(),
                titles: zone.title.into_iter().map(Cell::from).collect(),
                name: zone.name,
            }
        });
        let mut panel = Self {
            zones: zones.collect(),
            ..Self::default()
        };
        for zone in 0..panel.zones.len() {
            panel.head(zone);
        }
        panel
    }
}

impl From<&Panel> for Vec<Written> {
    fn from(panel: &Panel) -> Self {
        let zones = panel.zones.iter().map(|zone| {
            let controls = zone.controls.iter();
            let labels = controls.clone();
            let labels = labels.filter_map(|own| Some((own.named(), own.name.clone()?)));
            Written {
                name: zone.name.clone(),
                title: zone.titles.first().map(|cell| (*cell).into()),
                controls: controls.map(|own| (own.named(), own.cell.into())).collect(),
                labels: labels.collect(),
            }
        });
        zones.collect()
    }
}

fn room(step: usize) -> [u16; 2] {
    let [columns, rows] = SIZES[step.min(SIZES.len() - 1)];
    let more = step.saturating_sub(SIZES.len() - 1);
    [columns, rows.saturating_add(more.min(9999) as u16 * 4)]
}

fn extent(frame: [u16; 2]) -> [f32; 2] {
    let [columns, rows] = frame.map(f32::from);
    [columns * PITCH + 2. * SIDE, TOP + rows * UNIT - GAP + FOOT]
}

fn highest(ends: &[u16]) -> u16 {
    ends.iter().copied().max().unwrap_or(0)
}

fn shared(base: &[u16], blocks: &[Block]) -> Vec<Vec<usize>> {
    let count = blocks.len();
    let mut costs = vec![vec![u64::MAX; count + 1]; base.len() + 1];
    let mut starts = vec![vec![0; count + 1]; base.len() + 1];
    costs[0][0] = 0;
    for (column, base) in base.iter().enumerate() {
        for start in 0..=count {
            let before = costs[column][start];
            let mut high = u64::from(*base);
            for end in start..=count {
                let cost = before.saturating_add(high * high);
                if cost < costs[column + 1][end] {
                    costs[column + 1][end] = cost;
                    starts[column + 1][end] = start;
                }
                high += blocks.get(end).map_or(0, |block| u64::from(block.high));
            }
        }
    }
    let mut end = count;
    let mut shares: Vec<Vec<usize>> = (1..=base.len())
        .rev()
        .map(|column| {
            let start = starts[column][end];
            (start..std::mem::replace(&mut end, start)).collect()
        })
        .collect();
    shares.reverse();
    shares
}

fn evened(shares: &mut [Vec<usize>], base: &[u16], blocks: &[Block]) {
    let high = |at: usize| i64::from(blocks[at].high);
    let ends = shares.iter().zip(base).map(|(share, base)| {
        let blocks = share.iter().map(|at| high(*at));
        i64::from(*base) + blocks.sum::<i64>()
    });
    let mut ends: Vec<_> = ends.collect();
    loop {
        let (Some(most), Some(least)) = (ends.iter().max(), ends.iter().min()) else {
            return;
        };
        if most - least <= i64::from(EVEN) {
            return;
        }
        let (mut most, mut best) = (0, None);
        for (from, share) in shares.iter().enumerate() {
            for (to, other) in shares.iter().enumerate().filter(|(to, _)| *to != from) {
                let back = std::iter::once(None).chain((0..other.len()).map(Some));
                for (at, back) in back.flat_map(|back| (0..share.len()).map(move |at| (at, back))) {
                    let way = high(share[at]) - back.map_or(0, |back| high(other[back]));
                    let gain = way * (ends[from] - ends[to] - way);
                    if gain > most {
                        (most, best) = (gain, Some((way, [from, to], at, back)));
                    }
                }
            }
        }
        let Some((way, [from, to], at, back)) = best else {
            return;
        };
        let moved = shares[from].remove(at);
        if let Some(back) = back {
            let other = std::mem::replace(&mut shares[to][back], moved);
            shares[from].push(other);
        } else {
            shares[to].push(moved);
        }
        ends[from] -= way;
        ends[to] += way;
    }
}

impl Panel {
    fn reach(&self) -> [u16; 2] {
        self.blocks().fold([0, 0], |[columns, rows], (_, cell)| {
            let right = cell.right().div_ceil(2) as u16;
            [columns.max(right), rows.max(cell.end() as u16)]
        })
    }

    fn frame(&self) -> [u16; 2] {
        if self.is_empty() {
            return EMPTY;
        }
        let ([columns, rows], [wide, high]) = (self.reach(), self.spare);
        [columns.max(wide), rows.max(high)]
    }

    pub fn flowed(&self, columns: u16, tall: &[u16]) -> Self {
        let mut panel = self.clone();
        if columns < 2 {
            let controls = panel.zones.iter_mut().flat_map(|zone| &mut zone.controls);
            let wide = controls.filter(|control| control.cell.w > 2);
            for (control, tall) in wide.zip(tall) {
                (control.cell.w, control.cell.h) = (2, *tall);
            }
        }
        panel.arranged(columns).unwrap_or(panel)
    }

    pub fn is_empty(&self) -> bool {
        self.zones.is_empty()
    }

    pub fn controls(&self) -> impl Iterator<Item = &Control> {
        self.zones.iter().flat_map(|zone| &zone.controls)
    }

    pub fn has(&self, node: &str, key: &str) -> bool {
        self.controls()
            .any(|control| control.node == node && control.key == key)
    }

    pub fn find(&self, node: &str, key: &str) -> Option<(usize, usize)> {
        let mut zones = self.zones.iter().enumerate();
        zones.find_map(|(i, zone)| {
            let mut controls = zone.controls.iter();
            let at = controls.position(|control| control.node == node && control.key == key);
            Some((i, at?))
        })
    }

    pub fn get(&self, node: &str, key: &str) -> Option<(&Zone, &Control)> {
        let (zone, at) = self.find(node, key)?;
        Some((&self.zones[zone], &self.zones[zone].controls[at]))
    }

    pub fn weight(&self) -> usize {
        let long = |name: &Option<String>| name.as_ref().map_or(0, String::len);
        let control = |control: &Control| {
            let texts = control.node.len() + control.key.len() + long(&control.name);
            size_of::<Control>() + texts
        };
        self.controls().map(control).sum::<usize>()
            + (self.zones.iter())
                .map(|zone| size_of::<Zone>() + long(&zone.name))
                .sum::<usize>()
    }

    pub fn validate(&self) -> Result<(), Flaw> {
        let fits = |cell: Cell| {
            matches!(cell.w, 1 | 2 | 4) && cell.h > 0 && cell.right() <= 2 * u32::from(WIDEST)
        };
        let (mut cells, mut seen) = (Vec::<Cell>::new(), HashSet::new());
        for (at, zone) in self.zones.iter().enumerate() {
            let at = at.to_string();
            if zone.controls.is_empty() {
                return Err(Flaw::new(&["panel", &at], "a zone without controls"));
            }
            let titles = zone.titles.iter().map(|cell| (None, *cell));
            let controls = zone.controls.iter();
            let controls = controls.map(|control| (Some(control.named()), control.cell));
            for (name, cell) in titles.chain(controls) {
                let place = match &name {
                    Some(name) => &["panel", &*at, "controls", name][..],
                    None => &["panel", &at, "title"],
                };
                let why = if !fits(cell) {
                    "it does not fit the panel"
                } else if cells.iter().any(|other| other.hits(cell)) {
                    "it lies over another part of the panel"
                } else if name.as_ref().is_some_and(|name| seen.contains(name)) {
                    "a second time the same control"
                } else {
                    cells.push(cell);
                    seen.extend(name);
                    continue;
                };
                return Err(Flaw::new(place, why));
            }
        }
        Ok(())
    }

    pub fn keep(&mut self, known: impl Fn(&str) -> bool) {
        if self.controls().all(|control| known(&control.node)) {
            return;
        }
        for zone in &mut self.zones {
            zone.controls.retain(|control| known(&control.node));
        }
        self.settle();
    }

    pub fn take(&mut self, node: &str, key: &str) {
        for zone in &mut self.zones {
            zone.controls
                .retain(|control| control.node != node || control.key != key);
        }
        self.settle();
    }

    fn sorted(&mut self) -> Vec<&mut Cell> {
        let cells = self.zones.iter_mut().flat_map(|zone| {
            let controls = zone.controls.iter_mut().map(|control| &mut control.cell);
            zone.titles.iter_mut().chain(controls)
        });
        let mut cells: Vec<_> = cells.collect();
        cells.sort_by_key(|cell| cell.y);
        cells
    }

    fn push(&mut self, place: Cell) {
        let mut fixed = vec![place];
        for cell in self.sorted() {
            while let Some(hit) = fixed.iter().find(|fixed| fixed.hits(*cell)) {
                cell.y = hit.y + hit.h;
            }
            fixed.push(*cell);
        }
    }

    fn pull(&mut self, mut hole: Cell) {
        while hole.y > 0 {
            let above = Cell {
                y: hole.y - 1,
                h: 1,
                ..hole
            };
            if !self.free(above) {
                break;
            }
            (hole.y, hole.h) = (above.y, hole.h + 1);
        }
        let mut cells = self.sorted();
        for at in 0..cells.len() {
            let mut cell = *cells[at];
            if cell.y < hole.y + hole.h || !cell.over(hole) {
                continue;
            }
            for _ in 0..hole.h {
                let up = Cell {
                    y: cell.y - 1,
                    ..cell
                };
                let mut others = cells.iter().enumerate().filter(|(other, _)| *other != at);
                if others.any(|(_, other)| other.hits(up)) {
                    break;
                }
                cell = up;
            }
            *cells[at] = cell;
        }
    }

    fn tops(&self, zone: usize) -> Vec<(usize, bool)> {
        let mut seen = HashSet::new();
        let controls = self.zones[zone].controls.iter().enumerate();
        let tops = controls.filter_map(|(at, control)| {
            let Cell { x, y, .. } = control.cell;
            let begins = y == 0 || self.above(x / 2, y - 1) != Some(zone);
            let beside = x > 1 && self.owner(x / 2 - 1, y) == Some(zone);
            (begins && seen.insert((x / 2, y))).then_some((at, beside))
        });
        tops.collect()
    }

    fn head(&mut self, zone: usize) {
        if self.zones[zone].name.is_none() {
            return;
        }
        for (at, beside) in self.tops(zone) {
            let Cell { x, y, w, .. } = self.zones[zone].controls[at].cell;
            let title = Cell {
                x: x - x % 2,
                y: y.wrapping_sub(1),
                w: w.max(2),
                h: 1,
            };
            if y > 0 && !beside && self.free(title) {
                self.zones[zone].titles.push(title);
            }
        }
    }

    pub fn entitle(&mut self, zone: usize, name: Option<String>) {
        let named = self.zones[zone].name.is_some();
        self.zones[zone].name = name;
        if !named && self.zones[zone].name.is_some() {
            for (at, beside) in self.tops(zone) {
                let Cell { x, y, w, .. } = self.zones[zone].controls[at].cell;
                let place = Cell {
                    x: x - x % 2,
                    y,
                    w: w.max(2),
                    h: 1,
                };
                self.push(place);
                if !beside {
                    self.zones[zone].titles.push(place);
                }
            }
        }
        self.settle();
    }

    pub fn raise(&mut self, node: &str, key: &str, h: u16) {
        let Some((zone, at)) = self.find(node, key) else {
            return;
        };
        let cell = self.zones[zone].controls[at].cell;
        self.push(Cell {
            y: cell.y + cell.h,
            h: h - cell.h,
            ..cell
        });
        self.zones[zone].controls[at].cell.h = h;
    }

    pub fn clear(&mut self, zone: usize) {
        self.zones.remove(zone);
        self.settle();
    }

    fn settle(&mut self) {
        self.zones.retain(|zone| !zone.controls.is_empty());
        let titles = self.zones.iter().flat_map(|zone| &zone.titles);
        let titles: Vec<_> = titles.copied().collect();
        for zone in &mut self.zones {
            let controls = &zone.controls;
            let heads = |title: &Cell| {
                let below = |cell: Cell| cell.y > title.y && cell.over(*title);
                let next = titles.iter().filter(|next| below(**next));
                let next = next.map(|next| next.y).min().unwrap_or(u16::MAX);
                let mut cells = controls.iter().map(|control| control.cell);
                cells.any(|cell| below(cell) && cell.y < next)
            };
            if zone.name.is_none() {
                zone.titles.clear();
            } else if zone.titles.iter().any(heads) {
                zone.titles.retain(heads);
            } else {
                zone.titles.truncate(1);
            }
        }
    }

    pub fn put(&mut self, node: &str, key: &str, [w, h]: [u16; 2]) {
        let zone = self.zones.iter().position(|zone| zone.holds(node));
        let zone = zone.unwrap_or_else(|| {
            self.zones.push(Zone::default());
            self.zones.len() - 1
        });
        let [columns, rows] = self.reach();
        let sizes = (0..).map(room);
        let mut sizes = sizes.skip_while(|size| size[0] < columns || size[1] < rows);
        let cell = sizes.find_map(|size| self.place(zone, w, h, size, TOGETHER));
        let Some(cell) = cell else {
            return;
        };
        self.zones[zone].controls.push(Control {
            node: node.into(),
            key: key.into(),
            name: None,
            cell,
        });
    }

    fn place(&mut self, zone: usize, w: u16, h: u16, most: [u16; 2], more: u16) -> Option<Cell> {
        if let Some(cell) = self.pair(zone, w, h) {
            return Some(cell);
        }
        let fit = self.fit(zone, w, h, most, more)?;
        self.zones[zone].titles.extend(fit.title);
        Some(fit.cell)
    }

    pub fn resized(&self, node: &str, key: &str, [w, h]: [u16; 2], most: [u16; 2]) -> Option<Self> {
        let (own, at) = self.find(node, key)?;
        let mut panel = self.clone();
        let mut control = panel.zones[own].controls.remove(at);
        let old = control.cell;
        let last = 2 * most[0].checked_sub(w.div_ceil(2))?;
        let x = if w == 1 {
            old.x
        } else {
            last.min(old.x - old.x % 2)
        };
        control.cell = Cell { x, y: old.y, w, h };
        panel.push(control.cell);
        let mut fallen = vec![];
        for (at, zone) in panel.zones.iter_mut().enumerate() {
            let low = |cell: Cell| cell.end() > u32::from(most[1]);
            if zone.controls.iter().any(|control| low(control.cell)) {
                let falls = zone
                    .controls
                    .extract_if(.., |control| at != own || low(control.cell));
                fallen.extend(falls.map(|control| (at, control)));
                if at != own {
                    zone.titles.clear();
                }
            }
        }
        panel.zones[own].controls.push(control);
        let wide = w.max(2);
        if old.w > wide {
            panel.pull(Cell {
                x: x + wide,
                w: old.w - wide,
                ..old
            });
        }
        if old.h > h {
            panel.pull(Cell {
                x,
                y: old.y + h,
                w: wide,
                h: old.h - h,
            });
        }
        fallen.sort_by_key(|(_, Control { cell, .. })| (cell.x / 2, cell.y, cell.x));
        for (zone, mut control) in fallen {
            control.cell = panel.place(zone, control.cell.w, control.cell.h, most, 0)?;
            panel.zones[zone].controls.push(control);
        }
        for (zone, old) in panel.zones.iter_mut().zip(&self.zones) {
            zone.controls.sort_by_key(|control| {
                let mut old = old.controls.iter();
                old.position(|old| old.node == control.node && old.key == control.key)
            });
        }
        panel.settle();
        let [columns, rows] = panel.reach();
        (columns <= most[0] && rows <= most[1]).then_some(panel)
    }

    fn berth(&self, cell: Cell, most: [u16; 2]) -> [u16; 2] {
        let [columns, rows] = self.reach();
        let wide = most[0].min(columns + cell.span()).max(columns);
        [wide, most[1].min(rows + cell.h).max(rows)]
    }

    pub fn roomy(&self, node: &str, key: &str, most: [u16; 2]) -> Self {
        let cell = self.get(node, key).map(|(_, control)| control.cell);
        Self {
            spare: cell.map_or([0; 2], |cell| self.berth(cell, most)),
            ..self.clone()
        }
    }

    pub fn landing(
        &self,
        node: &str,
        key: &str,
        [x, y]: [f32; 2],
        most: [u16; 2],
    ) -> Option<Landing> {
        let (zone, at) = self.find(node, key)?;
        let mut rest = self.clone();
        let Cell { w, h, .. } = rest.zones[zone].controls.remove(at).cell;
        let own = Cell { x: 0, y: 0, w, h };
        let column = (x - own.extent()[0] / 2. - SIDE - MARGIN) / PITCH;
        let x = match w {
            1 => (2. * column).round(),
            _ => 2. * column.round(),
        };
        let x = x.max(0.) as u16;
        let wanted = (y - UNIT / 2. - TOP) / UNIT;
        let reach = f32::from(h.max(4)) / 2. + 0.5;
        let lone = rest.lowest(x - x % 2, w.max(2)).is_none();
        let [columns, rows] = self.berth(own, most);
        let head = if rest.zones[zone].controls.is_empty() {
            rest.zones[zone].head()
        } else {
            0
        };
        let first = if lone { head } else { 0 };
        let places = (first..=rows.checked_sub(h)?).filter_map(|y| {
            let cell = Cell { x, y, ..own };
            let far = (f32::from(y) - wanted).abs();
            if far > reach || cell.right() > 2 * u32::from(columns) {
                return None;
            }
            let change = if lone {
                Change::Begin
            } else if rest.free(cell) {
                let owner = |column| rest.owner(column, y);
                Change::Join(owner(x / 2).or_else(|| owner(x / 2 + 1))?)
            } else {
                let other = rest.controls().find(|control| control.cell == cell)?;
                let (zone, at) = self.find(&other.node, &other.key)?;
                Change::Swap(zone, at)
            };
            Some((far, Landing { cell, change }))
        });
        let nearest = places.min_by(|(a, _), (b, _)| a.total_cmp(b));
        nearest.map(|(_, landing)| landing)
    }

    pub fn land(&mut self, node: &str, key: &str, landing: Landing) {
        let Some((from, at)) = self.find(node, key) else {
            return;
        };
        let mut control = self.zones[from].controls.remove(at);
        let own = std::mem::replace(&mut control.cell, landing.cell);
        let (zone, at) = match landing.change {
            Change::Swap(zone, other) => {
                let other = if zone == from && other > at {
                    other - 1
                } else {
                    other
                };
                let there = &mut self.zones[zone].controls[other];
                let mut moved = std::mem::replace(there, control);
                moved.cell = own;
                self.zones[from].controls.insert(at, moved);
                return self.settle();
            }
            Change::Begin => {
                let zone = if self.zones[from].controls.is_empty() {
                    self.zones[from].titles.clear();
                    from
                } else {
                    self.zones.push(Zone::default());
                    self.zones.len() - 1
                };
                let Cell { x, y, w, .. } = landing.cell;
                if self.zones[zone].name.is_some() {
                    self.zones[zone].titles.push(Cell {
                        x: x - x % 2,
                        y: y - 1,
                        w: w.max(2),
                        h: 1,
                    });
                }
                (zone, 0)
            }
            Change::Join(zone) if zone == from => (zone, at),
            Change::Join(zone) => (zone, self.zones[zone].controls.len()),
        };
        self.zones[zone].controls.insert(at, control);
        self.settle();
    }

    fn order(&self) -> Vec<usize> {
        let first = |zone: &usize| {
            let cells = self.zones[*zone].cells();
            cells.map(|cell| (cell.x / 2, cell.y)).min()
        };
        let mut order: Vec<_> = (0..self.zones.len()).collect();
        order.sort_by_key(first);
        order
    }

    fn halves(&self) -> u32 {
        let cells = self.blocks().map(|(_, cell)| cell);
        cells
            .map(|cell| u32::from(cell.w) * u32::from(cell.h))
            .sum()
    }

    pub fn tidy(&mut self) {
        let cost = |panel: &Self| {
            let ([columns, rows], [width, height]) = (panel.frame(), panel.size());
            let whole = 2 * u32::from(columns) * u32::from(rows);
            let empty = 1. - panel.halves() as f32 / whole as f32;
            (width / height / SHAPE).ln().abs() + empty
        };
        let panels = (1..=WIDEST).filter_map(|columns| self.arranged(columns));
        let panels = panels.map(|panel| (cost(&panel), panel));
        if let Some((_, panel)) = panels.min_by(|(a, _), (b, _)| a.total_cmp(b)) {
            *self = panel;
        }
    }

    fn block(&self, zone: usize, wide: u16) -> Block {
        let Zone { controls, .. } = &self.zones[zone];
        let mut order: Vec<_> = (0..controls.len()).collect();
        order.sort_by_key(|at| {
            let Cell { x, y, .. } = controls[*at].cell;
            (x / 2, y, x)
        });
        let mut ends = vec![self.zones[zone].head(); usize::from(wide)];
        let mut cells = vec![Cell::default(); controls.len()];
        let mut half: Option<Cell> = None;
        for at in order {
            let Cell { w, h, .. } = controls[at].cell;
            if let Some(left) = half.take_if(|left| w == 1 && left.h >= h) {
                let x = left.x + 1;
                cells[at] = Cell { x, h, ..left };
                continue;
            }
            let span = usize::from(controls[at].cell.span());
            let low = |start: usize| highest(&ends[start..start + span]);
            let start = (0..=usize::from(wide) - span).min_by_key(|start| low(*start));
            let start = start.unwrap_or(0);
            let (x, y) = (2 * start as u16, low(start));
            ends[start..start + span].fill(y + h);
            cells[at] = Cell { x, y, w, h };
            if w == 1 {
                half = Some(cells[at]);
            }
        }
        let high = highest(&ends);
        Block {
            zone,
            wide,
            high,
            cells,
        }
    }

    fn arranged(&self, columns: u16) -> Option<Self> {
        let even = self.halves().div_ceil(2 * u32::from(columns));
        let blocks = self.order().into_iter().map(|zone| {
            let controls = self.zones[zone].controls.iter();
            let least = controls.map(|control| control.cell.span()).max()?;
            let mut tries = (least..=columns).map(|wide| self.block(zone, wide));
            let fits = |block: &Block| 2 * u32::from(block.high) <= 3 * even;
            let last = || (least <= columns).then(|| self.block(zone, columns));
            tries.find(fits).or_else(last)
        });
        let blocks: Vec<_> = blocks.collect::<Option<_>>()?;
        let (wide, narrow): (Vec<_>, Vec<_>) = blocks.into_iter().partition(|block| block.wide > 1);
        let mut panel = self.clone();
        let mut ends = vec![0; usize::from(columns)];
        for block in &wide {
            let span = usize::from(block.wide);
            let low = |start: usize| highest(&ends[start..start + span]);
            let start = (0..=ends.len() - span).min_by_key(|start| low(*start));
            let start = start.unwrap_or(0);
            let y = low(start);
            ends[start..start + span].fill(y + block.high);
            panel.set(block, start as u16, y);
        }
        let mut shares = shared(&ends, &narrow);
        evened(&mut shares, &ends, &narrow);
        for (column, (mut share, end)) in shares.into_iter().zip(&mut ends).enumerate() {
            share.sort_unstable();
            for block in share.into_iter().map(|at| &narrow[at]) {
                panel.set(block, column as u16, *end);
                *end += block.high;
            }
        }
        Some(panel)
    }

    fn set(&mut self, block: &Block, column: u16, row: u16) {
        let zone = &mut self.zones[block.zone];
        for (control, cell) in zone.controls.iter_mut().zip(&block.cells) {
            let (x, y) = (cell.x + 2 * column, cell.y + row);
            control.cell = Cell { x, y, ..*cell };
        }
        let title = Cell {
            x: 2 * column,
            y: row,
            w: 2 * block.wide.min(2),
            h: 1,
        };
        zone.titles.clear();
        zone.titles.extend(zone.name.is_some().then_some(title));
    }

    fn blocks(&self) -> impl Iterator<Item = (usize, Cell)> {
        let zones = self.zones.iter().enumerate();
        zones.flat_map(|(i, zone)| zone.cells().map(move |cell| (i, cell)))
    }

    fn free(&self, cell: Cell) -> bool {
        !self.blocks().any(|(_, other)| other.hits(cell))
    }

    fn pair(&self, zone: usize, w: u16, h: u16) -> Option<Cell> {
        let beside = self.zones[zone].controls.iter().map(|control| Cell {
            x: control.cell.x + 1,
            ..control.cell
        });
        let mut beside = beside.filter(|cell| w == 1 && cell.w == 1 && cell.x % 2 == 1);
        let cell = beside.find(|cell| cell.h >= h && self.free(*cell))?;
        Some(Cell { h, ..cell })
    }

    fn lowest(&self, x: u16, w: u16) -> Option<(usize, Cell)> {
        let column = Cell {
            x,
            y: 0,
            w,
            h: u16::MAX,
        };
        let blocks = self.blocks().filter(|(_, cell)| cell.hits(column));
        blocks.max_by_key(|(_, cell)| cell.end())
    }

    fn column(&self, column: u16) -> impl Iterator<Item = (usize, Cell)> {
        let place = Cell {
            x: 2 * column,
            y: 0,
            w: 2,
            h: u16::MAX,
        };
        self.blocks().filter(move |(_, cell)| cell.hits(place))
    }

    fn above(&self, column: u16, row: u16) -> Option<usize> {
        let above = self.column(column).filter(|(_, cell)| cell.y <= row);
        let nearest = above.max_by_key(|(_, cell)| cell.y);
        nearest.map(|(zone, _)| zone)
    }

    fn owner(&self, column: u16, row: u16) -> Option<usize> {
        let first = || self.column(column).min_by_key(|(_, cell)| cell.y);
        let first = || first().map(|(zone, _)| zone);
        self.above(column, row).or_else(first)
    }

    fn fit(
        &self,
        zone: usize,
        w: u16,
        h: u16,
        [columns, rows]: [u16; 2],
        more: u16,
    ) -> Option<Fit> {
        let head = self.zones[zone].head();
        let begun = !self.zones[zone].controls.is_empty();
        let [used, _] = self.reach();
        let wide = w.div_ceil(2);
        let fits = (0..=columns.checked_sub(wide)?).filter_map(|column| {
            let low = self.lowest(2 * column, 2 * wide);
            let row = low.map_or(0, |(_, cell)| cell.end() as u16);
            let below = low.is_some_and(|(owner, _)| owner == zone);
            let left = column.checked_sub(1);
            let right = Some(column + wide).filter(|column| *column < columns);
            let mut sides = [left, right].into_iter().flatten();
            let beside = low.is_none() && sides.any(|side| self.owner(side, 0) == Some(zone));
            let y = if below { row } else { row + head };
            let rows = if below { rows + more } else { rows };
            if u32::from(y) + u32::from(h) > u32::from(rows) {
                return None;
            }
            let cost = match (below, beside, begun, low) {
                (true, ..) => 0.,
                (_, true, ..) => 0.5,
                (_, _, true, _) => 1.,
                (_, _, _, Some(_)) => 0.,
                _ => 0.3,
            };
            let cost = cost + f32::from(y) / 12. + 0.02 * f32::from(column);
            let cost = cost + if column > used { 5. } else { 0. };
            let x = 2 * column;
            let title = Cell {
                x,
                y: row,
                w: 2 * wide,
                h: 1,
            };
            let fit = Fit {
                cell: Cell { x, y, w, h },
                title: (head > 0 && !below && !beside).then_some(title),
            };
            Some((cost, fit))
        });
        let best = fits.min_by(|(a, _), (b, _)| a.total_cmp(b));
        best.map(|(_, fit)| fit)
    }

    pub fn sizes() -> impl Iterator<Item = [f32; 2]> {
        SIZES.into_iter().map(extent)
    }

    pub fn most([width, height]: [f32; 2]) -> [u16; 2] {
        let columns = (width - 2. * SIDE) / PITCH + NEARLY;
        let rows = (height - TOP + GAP - FOOT) / UNIT + NEARLY;
        [columns.min(f32::from(WIDEST)) as u16, rows as u16]
    }

    pub fn size(&self) -> [f32; 2] {
        extent(self.frame())
    }

    pub fn lines(&self) -> Vec<Stroke> {
        let [columns, rows] = self.frame();
        let [_, height] = self.size();
        let owners: Vec<Vec<_>> = (0..columns)
            .map(|c| (0..rows).map(|u| self.owner(c, u)).collect())
            .collect();
        let owner = |c: i32, u: i32| {
            let column = usize::try_from(c).ok().and_then(|c| owners.get(c));
            column?.get(usize::try_from(u).ok()?).copied()
        };
        let apart = |one, other| matches!((one, other), (Some(a), Some(b)) if a != b);
        let down = |c: i32, u: i32| apart(owner(c - 1, u), owner(c, u));
        let over = |c: i32, u: i32| apart(owner(c, u - 1), owner(c, u));
        let bent = |c: i32, u: i32| {
            let [n, s, w, e] = [down(c, u - 1), down(c, u), over(c - 1, u), over(c, u)];
            n != s && w != e
        };
        let (columns, rows) = (i32::from(columns), i32::from(rows));
        let x = |c: i32| SIDE + c as f32 * PITCH;
        let y = |u: i32| match u {
            0 => TOP - 1.,
            u if u == rows => height - 16.,
            u => TOP + u as f32 * UNIT - GAP / 2.,
        };
        let mut lines = Vec::new();
        for (c, u) in (0..=columns).flat_map(|c| (0..=rows).map(move |u| (c, u))) {
            let (bend, at) = (bent(c, u), [x(c), y(u)]);
            let turn = |bent: bool| if bent { BEND } else { 0. };
            if down(c, u) {
                let end = y(u + 1) - turn(bent(c, u + 1));
                lines.push(Stroke::Line([at[0], at[1] + turn(bend)], [at[0], end]));
            }
            if over(c, u) {
                let start = if c == 0 { MARGIN } else { turn(bend) };
                let last = c + 1 == columns;
                let end = if last { MARGIN } else { turn(bent(c + 1, u)) };
                lines.push(Stroke::Line(
                    [at[0] + start, at[1]],
                    [x(c + 1) - end, at[1]],
                ));
            }
            if bend {
                let v = if down(c, u) { BEND } else { -BEND };
                let h = if over(c, u) { BEND } else { -BEND };
                lines.push(Stroke::Bend([at[0], at[1] + v], at, [at[0] + h, at[1]]));
            }
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moved_sized_and_tidied_controls_stay_whole() {
        const MOST: [u16; 2] = [8, 40];
        let mut panel = Panel::default();
        for i in 0..14_u16 {
            let size = [[1, 3], [2, 1], [4, 5], [1, 3]][usize::from(i) % 4];
            panel.put(&format!("n{}", i / 3), &i.to_string(), size);
        }
        let (mut moved, mut sized) = (0, 0);
        for i in 0..400_u16 {
            let (node, key) = (format!("n{}", i % 14 / 3), (i % 14).to_string());
            if i % 7 == 0 {
                let name = (i % 3 > 0).then(|| "Wobble".to_owned());
                panel.entitle(usize::from(i) % panel.zones.len(), name);
            }
            let titled = |zone: &Zone| zone.name.is_some() != zone.titles.is_empty();
            assert!(panel.zones.iter().all(titled));
            let cell = panel.get(&node, &key).unwrap().1.cell;
            if i % 11 == 0 {
                panel.raise(&node, &key, cell.h + 1 + i % 2);
            }
            match i % 5 {
                0 => {
                    let size = [[1, 3], [2, 2], [4, 4]][usize::from(i) % 3];
                    if let Some(next) = panel.resized(&node, &key, size, MOST) {
                        let now = next.get(&node, &key).unwrap().1.cell;
                        assert_eq!((now.x / 2, now.y), (cell.x.min(16 - size[0]) / 2, cell.y));
                        panel = next;
                        sized += 1;
                    }
                }
                1 if i % 9 == 0 => panel.tidy(),
                _ => {
                    let [width, height] = panel.size();
                    let at = [f32::from(i * 97) % width, f32::from(i * 61) % height];
                    if let Some(landing) = panel.landing(&node, &key, at, MOST) {
                        panel.land(&node, &key, landing);
                        assert_eq!(panel.get(&node, &key).unwrap().1.cell, landing.cell);
                        moved += 1;
                    }
                }
            }
            panel.validate().unwrap();
            assert_eq!(panel.controls().count(), 14);
            let flowed = panel.flowed(1 + i % 3, &[3; 14]);
            flowed.validate().unwrap();
            assert_eq!(flowed.controls().count(), 14);
        }
        assert!(moved > 40 && sized > 40, "{moved} {sized}");
    }

    #[test]
    fn smaller_takes_back_what_bigger_did_and_tidy_ends_evenly() {
        let mut panel = Panel::default();
        for (node, high) in [8, 3, 3, 4, 3, 5, 3, 8, 4, 5].into_iter().enumerate() {
            panel.put(&node.to_string(), "a", [2, high]);
        }
        for (key, high) in [("a", 2), ("b", 2), ("c", 2)] {
            panel.put("n", key, [2, high]);
        }
        for node in ["0", "1", "4", "7"] {
            let large = panel.resized(node, "a", [4, 9], [8, 40]).unwrap();
            let high = panel.get(node, "a").unwrap().1.cell.h;
            let small = large.resized(node, "a", [2, high], [8, 40]).unwrap();
            assert_eq!(small, panel);
        }
        panel.tidy();
        let [columns, rows] = panel.reach();
        let ends = (0..columns).map(|column| panel.column(column).map(|(_, cell)| cell.end()));
        let ends: Vec<_> = ends.map(|ends| ends.max().unwrap()).collect();
        assert!(
            ends.iter().all(|end| end + EVEN >= u32::from(rows)),
            "{ends:?}"
        );
        assert_eq!(panel.tops(panel.find("n", "a").unwrap().0).len(), 1);
        let again = panel.clone();
        panel.tidy();
        assert_eq!(again, panel);
    }

    #[test]
    fn controls_never_move_and_never_overlap() {
        let mut panel = Panel::default();
        let mut placed: Vec<Control> = vec![];
        for i in 0..60_u16 {
            let node = format!("n{}", i * 7 % 11);
            panel.put(
                &node,
                &i.to_string(),
                [[1, 2, 4, 2][i as usize % 4], 1 + i % 5],
            );
            panel.validate().unwrap();
            for control in &placed {
                assert!(panel.controls().any(|other| other == control));
            }
            placed = panel.controls().cloned().collect();
        }
        panel.keep(|node| node != "n3");
        assert!(panel.controls().all(|control| placed.contains(control)));
        assert!(!panel.controls().any(|control| control.node == "n3"));
        for control in placed {
            panel.take(&control.node, &control.key);
        }
        assert_eq!(panel, Panel::default());
    }
}
