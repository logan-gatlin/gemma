use super::{
    layout::WidgetLayout,
    panel::{Cell, PITCH},
};

pub(super) const LEAST_SMALL: f32 = 0.72;
pub(super) const HEADING: f32 = 20.;
pub(super) const NAME: f32 = 15.;
pub(super) const NAME_TOP: f32 = 3.;
pub(super) const NAME_HIGH: f32 = 20.;
pub(super) const HEAD: f32 = 28.;
const DENSE: f32 = 0.8;
const LOOSE: f32 = 0.9;
const GROWTH: f32 = 2.;

pub(super) fn columns(across: f32) -> u16 {
    (across / (PITCH * DENSE)).max(1.) as u16
}

pub(super) fn room(wide: u16) -> f32 {
    let cell = Cell {
        x: 0,
        y: 0,
        w: wide.min(2),
        h: 1,
    };
    cell.extent()[0]
}

pub(super) struct Fit {
    pub whole: f32,
    pub high: f32,
}

impl Fit {
    pub fn of(layout: &WidgetLayout) -> Self {
        Self {
            whole: f32::from(layout.bounds.size.width).max(1.),
            high: f32::from(layout.bounds.size.height).max(1.),
        }
    }

    fn full(&self, cell: Cell) -> f32 {
        let most = GROWTH * f32::from(cell.w.max(2)) / 2.;
        (cell.extent()[0] / self.whole).min(most)
    }

    pub fn scale(&self, cell: Cell) -> f32 {
        let high = (cell.extent()[1] - HEAD) / self.high;
        self.full(cell).min(high).max(0.1)
    }

    pub fn fills(&self, cell: Cell) -> bool {
        self.scale(cell) >= LOOSE * self.full(cell)
    }

    pub fn rows(&self, wide: u16) -> u16 {
        let cell = |h| Cell {
            x: 0,
            y: 0,
            w: wide,
            h,
        };
        (2..=200).find(|h| self.fills(cell(*h))).unwrap_or(200)
    }
}
