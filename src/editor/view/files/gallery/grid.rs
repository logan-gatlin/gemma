use gpui::{Bounds, Pixels, point, px, size};
use std::ops::Range;

const EDGE: f32 = 40.;
const GAP: f32 = 28.;
const LEAST: f32 = 340.;
const COLUMNS: usize = 4;
const MOST: f32 = 1840.;
pub const CAPTION: f32 = 48.;
const ROWS: f32 = 24.;
const TOP: f32 = 10.;
const BOTTOM: f32 = 24.;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Grid {
    pub columns: usize,
    left: f32,
    pub width: f32,
    pub height: f32,
}

impl Grid {
    pub fn new(room: f32) -> Self {
        let inner = (room - 2. * EDGE).clamp(200., MOST);
        let fit = ((inner + GAP) / (LEAST + GAP)) as usize;
        let columns = fit.clamp(2, COLUMNS);
        let width = ((inner + GAP) / columns as f32 - GAP).floor();
        let used = columns as f32 * (width + GAP) - GAP;
        Self {
            columns,
            left: ((room - used) / 2.).floor(),
            width,
            height: (width / 1.6).round(),
        }
    }

    fn pitch(&self) -> f32 {
        self.height + CAPTION + ROWS
    }

    pub fn picture(&self, at: usize) -> Bounds<Pixels> {
        let (row, column) = (at / self.columns, at % self.columns);
        let x = self.left + column as f32 * (self.width + GAP);
        let y = TOP + row as f32 * self.pitch();
        Bounds::new(point(px(x), px(y)), size(px(self.width), px(self.height)))
    }

    pub fn total(&self, count: usize) -> f32 {
        let rows = count.div_ceil(self.columns.max(1));
        TOP + rows as f32 * self.pitch() - ROWS + BOTTOM
    }

    pub fn limit(&self, offset: f32, count: usize, room: f32) -> f32 {
        offset.clamp(0., (self.total(count) - room).max(0.))
    }

    pub fn visible(&self, offset: f32, room: f32, count: usize) -> Range<usize> {
        let first = ((offset - TOP) / self.pitch()).floor().max(0.) as usize;
        let last = ((offset + room - TOP) / self.pitch()).ceil().max(0.) as usize;
        let at = |row: usize| (row * self.columns).min(count);
        at(first)..at(last)
    }

    pub fn reveal(&self, at: usize, offset: f32, room: f32, count: usize) -> f32 {
        let top = f32::from(self.picture(at).top()) - TOP;
        let bottom = top + TOP + self.height + CAPTION + BOTTOM;
        self.limit(offset.max(bottom - room).min(top), count, room)
    }

    pub fn step(&self, at: usize, way: Way, count: usize) -> usize {
        let last = count.saturating_sub(1);
        match way {
            Way::Back => at.saturating_sub(1),
            Way::On => (at + 1).min(last),
            Way::First => 0,
            Way::Last => last,
            Way::Up(rows) => {
                let rows = rows.min(at / self.columns);
                at - rows * self.columns
            }
            Way::Down(rows) => {
                let rows = rows.min(last / self.columns - at / self.columns);
                (at + rows * self.columns).min(last)
            }
        }
    }

    pub fn page(&self, room: f32) -> usize {
        ((room / self.pitch()) as usize).max(1)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    Back,
    On,
    First,
    Last,
    Up(usize),
    Down(usize),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_stay_large_and_inside_every_window() {
        for (room, columns) in [(820., 2), (1180., 3), (1500., 3), (1920., 4), (3840., 4)] {
            let grid = Grid::new(room);
            assert_eq!(grid.columns, columns, "{room}");
            assert!(grid.width >= LEAST, "{room}: {grid:?}");
            let left = f32::from(grid.picture(0).left());
            let right = room - f32::from(grid.picture(columns - 1).right());
            assert!(left >= EDGE && (left - right).abs() <= 1., "{room}");
        }
    }

    #[test]
    fn arrows_reach_every_picture_and_stop_at_the_ends() {
        let grid = Grid::new(1180.);
        let go = |at, way| grid.step(at, way, 8);
        assert_eq!(
            [go(0, Way::Back), go(2, Way::On), go(7, Way::On)],
            [0, 3, 7]
        );
        assert_eq!(
            [go(1, Way::Up(1)), go(4, Way::Up(1)), go(7, Way::Up(9))],
            [1, 1, 1]
        );
        assert_eq!([go(4, Way::First), go(1, Way::Last)], [0, 7]);
        assert_eq!(grid.step(1, Way::Last, 9), 8);
        assert_eq!(
            [
                go(5, Way::Down(1)),
                go(7, Way::Down(1)),
                go(0, Way::Down(9))
            ],
            [7, 7, 6]
        );
        assert_eq!(grid.step(0, Way::Down(1), 0), 0);
        assert_eq!(grid.step(0, Way::Last, 0), 0);
    }

    #[test]
    fn a_step_scrolls_no_further_than_it_must() {
        let (grid, room) = (Grid::new(1180.), 640.);
        let shown = |at, offset| grid.visible(offset, room, 20).contains(&at);
        assert_eq!(grid.reveal(0, 0., room, 20), 0.);
        let down = grid.reveal(7, 0., room, 20);
        assert!(down > 0. && shown(7, down) && !shown(12, down));
        assert_eq!(grid.reveal(7, down, room, 20), down);
        assert_eq!(grid.reveal(2, down, room, 20), 0.);
        let end = grid.reveal(19, 0., room, 20);
        assert_eq!(end, grid.limit(f32::MAX, 20, room));
        assert_eq!(grid.limit(50., 3, room), 0.);
        assert_eq!(grid.visible(0., room, 0), 0..0);
    }
}
