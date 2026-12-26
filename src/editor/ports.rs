use super::*;

pub(super) const HEADER: f32 = 32.;
pub(super) const BODY_MARGIN: f32 = 17.;
pub(super) const BODY_TOP: f32 = HEADER + BODY_MARGIN;
pub(super) const FACE_INSET: f32 = 3.;
pub(super) const RAIL: f32 = 68.;
pub(super) const BARE_RAIL: f32 = 38.;
pub(super) const PORT_INSET: f32 = (RAIL + FACE_INSET) * 0.5;

#[derive(Clone)]
pub(super) struct PortLayout {
    pub width: f32,
    pub inputs: Vec<Option<f32>>,
    pub outputs: Vec<Option<f32>>,
    feet: [Vec<f32>; 2],
    absent: Vec<usize>,
}

const FOOT_EDGE: f32 = BODY_MARGIN - layout::GAP;

impl PortLayout {
    pub fn new(width: f32, feet: [Vec<f32>; 2]) -> Self {
        Self {
            width,
            inputs: vec![None; feet[0].len()],
            outputs: vec![None; feet[1].len()],
            feet,
            absent: vec![],
        }
    }

    pub fn without(mut self, absent: Vec<usize>) -> Self {
        self.absent = absent;
        self
    }

    pub fn is_bare(&self, input: bool) -> bool {
        if input {
            self.inputs.len() == self.absent.len()
        } else {
            self.outputs.is_empty()
        }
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
            let present = (0..side.len()).filter(|index| !input || !self.absent.contains(index));
            for index in present {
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

    pub fn place(&self, input: bool, index: usize) -> Option<Pos> {
        let side = if input { &self.inputs } else { &self.outputs };
        let x = if input {
            PORT_INSET
        } else {
            self.width - PORT_INSET
        };
        Some(pos(x, side[index]?))
    }

    pub fn offset(&self, input: bool, index: usize) -> Pos {
        self.place(input, index).expect("finished port layout")
    }
}
