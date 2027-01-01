use super::*;
use serde::Deserialize;
use std::f32::consts::{FRAC_PI_2, PI};

pub(super) const HEADER: f32 = 32.;
pub(super) const BODY_MARGIN: f32 = 17.;
pub(super) const BODY_TOP: f32 = HEADER + BODY_MARGIN;
pub(super) const FACE_INSET: f32 = 3.;
pub(super) const RAIL: f32 = 68.;
pub(super) const BARE_RAIL: f32 = 38.;
pub(super) const PORT_INSET: f32 = (RAIL + FACE_INSET) * 0.5;
pub(super) const NEW_PORT: &str = "";

pub(super) fn row_of(spec: &gemma::Interface, port: &str, input: bool) -> Option<usize> {
    let ports = if input { &spec.inputs } else { &spec.outputs };
    ports.get_index_of(port).or_else(|| match port {
        NEW_PORT => Some(ports.len()),
        _ if input => Some(ports.len() + spec.groups.get_index_of(port)?),
        _ => None,
    })
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(super) enum Way {
    Left,
    Right,
    Up,
    Down,
}

impl Way {
    pub fn of(input: bool) -> Self {
        if input { Self::Left } else { Self::Right }
    }

    pub fn back(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
            Self::Up => Self::Down,
            Self::Down => Self::Up,
        }
    }

    pub fn angle(self) -> f32 {
        match self {
            Self::Left => PI,
            Self::Right => 0.,
            Self::Up => -FRAC_PI_2,
            Self::Down => FRAC_PI_2,
        }
    }

    pub fn place(self, at: Pos) -> Pos {
        match self {
            Self::Left => at * -1.,
            Self::Right => at,
            Self::Up => point(at.y, -at.x),
            Self::Down => point(-at.y, at.x),
        }
    }

    pub fn ahead(self, at: Pos) -> Pos {
        match self {
            Self::Up => Self::Down.place(at),
            Self::Down => Self::Up.place(at),
            _ => self.place(at),
        }
    }

    pub fn out(self, by: f32) -> Pos {
        self.place(pos(by, 0.))
    }

    pub fn span(self, (near, far): (f32, f32), side: f32) -> Bounds<Pixels> {
        let ends = [pos(near, -side), pos(far, side)].map(|at| self.place(at));
        Bounds::from_corners(ends[0].min(&ends[1]), ends[0].max(&ends[1]))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Berth {
    pub at: Pos,
    pub way: Way,
    pub bare: bool,
}

impl Berth {
    pub fn out(self, by: f32) -> Self {
        Self {
            at: self.at + self.way.out(by),
            ..self
        }
    }

    pub fn moved(self, by: Pos) -> Self {
        Self {
            at: self.at + by,
            ..self
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Placed {
    rect: Bounds<Pixels>,
    way: Way,
}

#[derive(Clone, PartialEq)]
pub(super) struct PortLayout {
    pub width: f32,
    pub inputs: Vec<Option<f32>>,
    pub outputs: Vec<Option<f32>>,
    pub additions: Vec<(usize, Bounds<Pixels>)>,
    placed: [Vec<Option<Placed>>; 2],
    feet: [Vec<f32>; 2],
    hubs: [Option<f32>; 2],
    absent: Vec<(bool, usize)>,
    trailing: Vec<usize>,
    pub dimmed: [HashMap<String, f32>; 2],
    left_out: Vec<(bool, usize)>,
}

const FOOT_EDGE: f32 = BODY_MARGIN - layout::GAP;

impl PortLayout {
    pub fn new(width: f32, feet: [Vec<f32>; 2]) -> Self {
        Self {
            width,
            inputs: vec![None; feet[0].len()],
            outputs: vec![None; feet[1].len()],
            additions: vec![],
            placed: [0, 1].map(|side| vec![None; feet[side].len()]),
            feet,
            hubs: [None; 2],
            absent: vec![],
            trailing: vec![],
            dimmed: Default::default(),
            left_out: vec![],
        }
    }

    pub fn rows(mut self, absent: Vec<(bool, usize)>, trailing: Vec<usize>) -> Self {
        self.absent = absent;
        self.trailing = trailing;
        self
    }

    pub fn dim(&self, input: bool, name: &str) -> f32 {
        self.dimmed[usize::from(!input)]
            .get(name)
            .copied()
            .unwrap_or_default()
    }

    fn is_absent(&self, input: bool, index: usize) -> bool {
        index >= self.placed[usize::from(!input)].len() || self.absent.contains(&(input, index))
    }

    pub fn put(&mut self, input: bool, index: usize, rect: Bounds<Pixels>, way: Way) {
        self.placed[usize::from(!input)][index] = Some(Placed { rect, way });
    }

    pub fn shift(&mut self, input: bool, index: usize, by: f32) {
        if let Some(placed) = &mut self.placed[usize::from(!input)][index] {
            placed.rect.origin.y += px(by);
        }
    }

    pub fn area(&self, input: bool, index: usize) -> Option<Bounds<Pixels>> {
        let placed = self.placed(input, index)?;
        (!self.is_left_out(input, index)).then_some(placed.rect)
    }

    pub fn put_rest(&mut self, room: gpui::Size<Pixels>) {
        for input in [true, false] {
            let count = self.placed[usize::from(!input)].len();
            let left = (0..count).filter(|index| self.on_rail(input, *index));
            let left: Vec<_> = left.collect();
            let share = 1. / (left.len() as f32 + 1.);
            for (i, index) in left.into_iter().enumerate() {
                let x = if input { px(0.) } else { room.width };
                let at = point(x, room.height * ((i as f32 + 1.) * share));
                self.put(
                    input,
                    index,
                    Bounds::new(at, Default::default()),
                    Way::of(input),
                );
                self.left_out.push((input, index));
            }
        }
    }

    pub fn is_left_out(&self, input: bool, index: usize) -> bool {
        self.left_out.contains(&(input, index))
    }

    pub fn is_placed(&self, input: bool, index: usize) -> bool {
        self.placed(input, index).is_some()
    }

    fn placed(&self, input: bool, index: usize) -> Option<Placed> {
        *self.placed[usize::from(!input)].get(index)?
    }

    pub(super) fn on_rail(&self, input: bool, index: usize) -> bool {
        !self.is_placed(input, index) && !self.is_absent(input, index)
    }

    pub fn has_rail(&self, input: bool) -> bool {
        let count = self.placed[usize::from(!input)].len();
        (0..count).any(|index| self.on_rail(input, index))
    }

    pub fn feet(&self) -> &[Vec<f32>; 2] {
        &self.feet
    }

    pub fn set_foot(&mut self, input: bool, index: usize, foot: f32) {
        self.feet[usize::from(!input)][index] = foot;
    }

    pub fn wish(&mut self, input: bool, index: usize, y: f32) {
        let side = if input {
            &mut self.inputs
        } else {
            &mut self.outputs
        };
        side[index] = Some(y);
    }

    pub fn wish_all(&mut self, rows: &[(bool, usize, f32)]) {
        for &(input, index, y) in rows {
            let level = rows
                .iter()
                .filter(|row| row.0 == input && (row.2 - y).abs() < 1.);
            let level: Vec<_> = level.map(|row| row.1).collect();
            let stack = self.stack(input, &level);
            let least = HEADER + PORT_RADIUS - stack[0];
            let place = level.iter().position(|other| *other == index).unwrap_or(0);
            let y = if level.len() > 1 { y.max(least) } else { y };
            self.wish(input, index, y + stack[place]);
        }
    }

    pub fn hang(&mut self, input: bool, x: f32) {
        self.hubs[usize::from(!input)] = Some(x);
    }

    pub fn foot(&self, input: bool, index: usize) -> f32 {
        self.feet[usize::from(!input)][index]
    }

    fn row(&self, input: bool, index: usize) -> f32 {
        PORT_RADIUS + self.foot(input, index)
    }

    pub fn fill(&mut self, input: bool, ports: &[usize], mut top: f32) -> f32 {
        for &index in ports {
            let side = if input {
                &mut self.inputs
            } else {
                &mut self.outputs
            };
            side[index] = Some(top + PORT_RADIUS);
            top += self.row(input, index);
        }
        top
    }

    fn stack(&self, input: bool, shown: &[usize]) -> Vec<f32> {
        let mut at = 0.;
        let mut stack = vec![];
        for &index in shown {
            stack.push(at);
            at += self.row(input, index);
        }
        let middle = stack.last().map_or(0., |last| last * 0.5);
        stack.iter().map(|y| y - middle).collect()
    }

    pub fn finish(&mut self, mut height: f32) -> f32 {
        let first = HEADER + PORT_RADIUS;
        let placed = self.inputs.iter().any(Option::is_some);
        for input in [placed, !placed] {
            let side = if input { &self.inputs } else { &self.outputs };
            let feet = &self.feet[usize::from(!input)];
            let mut taken: Vec<(f32, f32)> = vec![];
            let mut slots = vec![None; side.len()];
            let mut left = vec![];
            for index in (0..side.len()).filter(|index| self.on_rail(input, *index)) {
                if !input && self.trailing.contains(&index) {
                    continue;
                }
                let (y, foot) = (side[index], feet[index]);
                let fits = y.filter(|y| {
                    taken.iter().all(|&(other, below)| {
                        let apart = if other < *y { below } else { foot };
                        (y - other).abs() >= apart + PORT_RADIUS - 0.01
                    })
                });
                slots[index] = fits;
                match fits {
                    Some(y) => taken.push((y, foot)),
                    None => left.push(index),
                }
            }
            taken.sort_by(|a, b| a.0.total_cmp(&b.0));
            let stack = self.stack(input, &left);
            let top = stack.first().map_or(0., |top| first - top);
            let middle = (height * 0.5).max(top);
            for (index, offset) in left.into_iter().zip(stack) {
                let foot = feet[index];
                let wish = side[index].unwrap_or(middle + offset);
                let starts = taken.iter().map(|(y, below)| y + below + PORT_RADIUS);
                let ends = taken.iter().map(|(y, _)| y - PORT_RADIUS - foot);
                let (j, y) = std::iter::once(first)
                    .chain(starts)
                    .zip(ends.chain([f32::MAX]))
                    .enumerate()
                    .filter(|(_, (low, high))| low <= high)
                    .map(|(j, (low, high))| (j, wish.clamp(low, high)))
                    .min_by(|(_, a), (_, b)| (a - wish).abs().total_cmp(&(b - wish).abs()))
                    .expect("room below the last port");
                slots[index] = Some(y);
                taken.insert(j, (y, foot));
            }
            if !input {
                for &index in &self.trailing {
                    if self.on_rail(false, index) {
                        let y = taken
                            .last()
                            .map_or(first, |(y, foot)| y + foot + PORT_RADIUS);
                        slots[index] = Some(y);
                        taken.push((y, feet[index]));
                    }
                }
            }
            if let Some((y, foot)) = taken.last() {
                height = height.max(y + foot + FOOT_EDGE);
            }
            *if input {
                &mut self.inputs
            } else {
                &mut self.outputs
            } = slots;
        }
        height
    }

    pub fn seat(&self, input: bool, index: usize) -> Option<Berth> {
        if self.is_absent(input, index) {
            return None;
        }
        let on_rail = || {
            let side = if input { &self.inputs } else { &self.outputs };
            let x = if input {
                PORT_INSET
            } else {
                self.width - PORT_INSET
            };
            let hub = self.hubs[usize::from(!input)];
            Some(Berth {
                at: pos(hub.unwrap_or(x), side[index]?),
                way: Way::of(input),
                bare: hub.is_some(),
            })
        };
        self.placed(input, index)
            .map(|placed| Berth {
                at: placed.rect.center(),
                way: placed.way,
                bare: true,
            })
            .or_else(on_rail)
    }

    pub fn shown(&self, input: bool, index: usize) -> Berth {
        self.seat(input, index).expect("finished port layout")
    }

    pub fn offset(&self, input: bool, index: usize) -> Pos {
        self.shown(input, index).at
    }
}
