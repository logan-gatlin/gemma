use super::*;

#[derive(Clone, Copy)]
struct End {
    first: Pixels,
    last: Pixels,
    foot: Pixels,
}

impl End {
    fn join(&mut self, other: Self) {
        self.first = self.first.min(other.first);
        if other.last + other.foot > self.last + self.foot {
            (self.last, self.foot) = (other.last, other.foot);
        }
    }

    fn moved(self, by: Pixels) -> Self {
        Self {
            first: self.first + by,
            last: self.last + by,
            ..self
        }
    }
}

#[derive(Default)]
pub(super) struct Span {
    ends: [Option<End>; 2],
}

impl Span {
    fn join(&mut self, side: usize, end: End) {
        self.ends[side].get_or_insert(end).join(end);
    }

    pub fn add(&mut self, side: usize, y: Pixels, foot: Pixels) {
        let (first, last) = (y, y);
        self.join(side, End { first, last, foot });
    }

    pub fn merge(&mut self, other: Self) {
        for (side, end) in other.ends.into_iter().enumerate() {
            if let Some(end) = end {
                self.join(side, end);
            }
        }
    }

    pub fn abreast(spans: &[Self]) -> Self {
        let ends = [0, 1].map(|side| {
            let ends = spans.iter().filter_map(|span| span.ends[side]);
            let mut whole = ends.clone().reduce(|mut whole, end| {
                whole.join(end);
                whole
            })?;
            let high = ends.map(|end| end.last - end.first + end.foot + px(PORT_RADIUS));
            let high = high.fold(px(0.), |sum, high| sum + high) - whole.foot - px(PORT_RADIUS);
            let more = (high - (whole.last - whole.first)).max(px(0.)) * 0.5;
            whole.first -= more;
            whole.last += more;
            Some(whole)
        });
        Self { ends }
    }

    pub fn place_after(&mut self, row: Self, mut top: Pixels) -> Pixels {
        for (above, next) in self.ends.iter().zip(row.ends) {
            if let (Some(above), Some(next)) = (above, next) {
                top = top.max(above.last + above.foot + px(PORT_RADIUS) - next.first);
            }
        }
        self.merge(Self {
            ends: row.ends.map(|end| end.map(|end| end.moved(top))),
        });
        top
    }
}
