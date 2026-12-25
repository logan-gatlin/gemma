use serde::{Deserialize, Serialize};

pub(super) const COLUMN: f32 = 264.;
pub(super) const PITCH: f32 = 308.;
pub(super) const UNIT: f32 = 40.;
pub(super) const GAP: f32 = 12.;
pub(super) const TOP: f32 = 14.;
const SIDE: f32 = 2.;
const MARGIN: f32 = 22.;
const FOOT: f32 = 22.;
const BEND: f32 = 9.;
const SIZES: [[u16; 2]; 7] = [
    [2, 12],
    [3, 12],
    [4, 14],
    [5, 20],
    [6, 21],
    [7, 25],
    [8, 30],
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "[u16; 4]", into = "[u16; 4]")]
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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Control {
    pub node: String,
    pub key: String,
    pub cell: Cell,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Zone {
    pub titles: Vec<Cell>,
    pub controls: Vec<Control>,
}

impl Zone {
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

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Plate {
    step: usize,
    pub zones: Vec<Zone>,
}

fn frame(step: usize) -> [u16; 2] {
    let [columns, rows] = SIZES[step.min(SIZES.len() - 1)];
    let more = (step + 1).saturating_sub(SIZES.len());
    [columns, rows.saturating_add(more.min(9999) as u16 * 4)]
}

impl Plate {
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

    pub fn weight(&self) -> usize {
        let controls = self.controls();
        controls
            .map(|control| size_of::<Control>() + control.node.len() + control.key.len())
            .sum::<usize>()
            + self.zones.len() * size_of::<Zone>()
    }

    pub fn validate(&self) -> Result<(), String> {
        let [columns, rows] = frame(self.step);
        let cells: Vec<_> = self.zones.iter().flat_map(Zone::cells).collect();
        let fits = |cell: &Cell| {
            matches!((cell.w, cell.x % 2), (1, _) | (2 | 4, 0))
                && cell.h > 0
                && cell.right() <= 2 * u32::from(columns)
                && cell.end() <= u32::from(rows)
        };
        let apart = |(i, cell): (usize, &Cell)| !cells[..i].iter().any(|other| other.hits(*cell));
        if !cells.iter().all(fits) || !cells.iter().enumerate().all(apart) {
            return Err("Controls on the panel must fit its size and lie apart".into());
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
            if zone.titles.iter().any(heads) {
                zone.titles.retain(heads);
            } else {
                zone.titles.truncate(1);
            }
        }
        if self.zones.is_empty() {
            self.step = 0;
        }
    }

    pub fn put(&mut self, node: &str, key: &str, [w, h]: [u16; 2]) {
        let zone = self.zones.iter().position(|zone| {
            let mut controls = zone.controls.iter();
            controls.any(|control| control.node == node)
        });
        let zone = zone.unwrap_or_else(|| {
            self.zones.push(Zone::default());
            self.zones.len() - 1
        });
        let cell = self.pair(zone, w, h).unwrap_or_else(|| {
            let fit = loop {
                match self.fit(zone, w, h) {
                    Some(fit) => break fit,
                    None => self.step += 1,
                }
            };
            self.zones[zone].titles.extend(fit.title);
            fit.cell
        });
        self.zones[zone].controls.push(Control {
            node: node.into(),
            key: key.into(),
            cell,
        });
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

    fn owner(&self, column: u16, row: u16) -> Option<usize> {
        let place = Cell {
            x: 2 * column,
            y: 0,
            w: 2,
            h: u16::MAX,
        };
        let blocks = || self.blocks().filter(|(_, cell)| cell.hits(place));
        let above = blocks().filter(|(_, cell)| cell.y <= row);
        let nearest = above.max_by_key(|(_, cell)| cell.y);
        let nearest = nearest.or_else(|| blocks().min_by_key(|(_, cell)| cell.y));
        nearest.map(|(zone, _)| zone)
    }

    fn fit(&self, zone: usize, w: u16, h: u16) -> Option<Fit> {
        let [columns, rows] = frame(self.step);
        let begun = !self.zones[zone].controls.is_empty();
        let used = self.blocks().map(|(_, cell)| cell.right()).max();
        let used = used.unwrap_or(0).div_ceil(2) as u16;
        let wide = w.div_ceil(2);
        let fits = (0..=columns.checked_sub(wide)?).filter_map(|column| {
            let low = self.lowest(2 * column, 2 * wide);
            let row = low.map_or(0, |(_, cell)| cell.end() as u16);
            let below = low.is_some_and(|(owner, _)| owner == zone);
            let left = column.checked_sub(1);
            let right = Some(column + wide).filter(|column| *column < columns);
            let mut sides = [left, right].into_iter().flatten();
            let beside = low.is_none() && sides.any(|side| self.owner(side, 1) == Some(zone));
            let y = if below { row } else { row + 1 };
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
            let cost = cost + 0.02 * f32::from(column) + if column > used { 5. } else { 0. };
            let x = 2 * column;
            let title = Cell {
                x,
                y: row,
                w: 2 * wide,
                h: 1,
            };
            let fit = Fit {
                cell: Cell { x, y, w, h },
                title: (!below && !beside).then_some(title),
            };
            Some((cost, fit))
        });
        let best = fits.min_by(|(a, _), (b, _)| a.total_cmp(b));
        best.map(|(_, fit)| fit)
    }

    pub fn size(&self) -> [f32; 2] {
        let [columns, rows] = frame(self.step).map(f32::from);
        [columns * PITCH + 2. * SIDE, TOP + rows * UNIT - GAP + FOOT]
    }

    pub fn lines(&self) -> Vec<Stroke> {
        let [columns, rows] = frame(self.step);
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
    fn controls_never_move_and_never_overlap() {
        let mut plate = Plate::default();
        let mut placed: Vec<Control> = vec![];
        for i in 0..60_u16 {
            let node = format!("n{}", i * 7 % 11);
            plate.put(
                &node,
                &i.to_string(),
                [[1, 2, 4, 2][i as usize % 4], 1 + i % 5],
            );
            plate.validate().unwrap();
            for control in &placed {
                assert!(plate.controls().any(|other| other == control));
            }
            placed = plate.controls().cloned().collect();
        }
        plate.keep(|node| node != "n3");
        assert!(plate.controls().all(|control| placed.contains(control)));
        assert!(!plate.controls().any(|control| control.node == "n3"));
        for control in placed {
            plate.take(&control.node, &control.key);
        }
        assert_eq!(plate, Plate::default());
    }
}
