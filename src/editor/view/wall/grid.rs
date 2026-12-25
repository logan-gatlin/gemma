use gpui::{Bounds, Pixels, point, px, size};
use std::ops::Range;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shape {
    pub edge: f32,
    pub gap: f32,
    pub least: f32,
    pub columns: usize,
    pub caption: f32,
    pub rows: f32,
}

const MOST: f32 = 1840.;
const TOP: f32 = 24.;
const BOTTOM: f32 = 24.;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Grid {
    pub columns: usize,
    left: f32,
    pub width: f32,
    pub height: f32,
    shape: Shape,
}

impl Grid {
    pub fn new(shape: Shape, room: f32) -> Self {
        let gap = shape.gap;
        let inner = (room - 2. * shape.edge).clamp(200., MOST);
        let fit = ((inner + gap) / (shape.least + gap)) as usize;
        let columns = fit.clamp(2, shape.columns);
        let width = ((inner + gap) / columns as f32 - gap).floor();
        let used = columns as f32 * (width + gap) - gap;
        Self {
            columns,
            left: ((room - used) / 2.).floor(),
            width,
            height: (width / 1.6).round(),
            shape,
        }
    }

    fn pitch(&self) -> f32 {
        self.height + self.shape.caption + self.shape.rows
    }

    pub fn picture(&self, at: usize) -> Bounds<Pixels> {
        let (row, column) = (at / self.columns, at % self.columns);
        let x = self.left + column as f32 * (self.width + self.shape.gap);
        let y = TOP + row as f32 * self.pitch();
        Bounds::new(point(px(x), px(y)), size(px(self.width), px(self.height)))
    }

    pub fn edges(&self) -> (Pixels, Pixels) {
        (
            self.picture(0).left(),
            self.picture(self.columns - 1).right(),
        )
    }

    pub fn tile(&self, at: usize) -> Bounds<Pixels> {
        let mut tile = self.picture(at);
        tile.size.height += px(self.shape.caption);
        tile
    }

    pub fn total(&self, count: usize) -> f32 {
        let rows = count.div_ceil(self.columns.max(1));
        TOP + rows as f32 * self.pitch() - self.shape.rows + BOTTOM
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
        let bottom = top + TOP + self.height + self.shape.caption + BOTTOM;
        self.limit(offset.max(bottom - room).min(top), count, room)
    }

    pub fn step(&self, at: usize, way: Way, room: f32, count: usize) -> usize {
        let last = count.saturating_sub(1);
        let page = ((room / self.pitch()) as usize).max(1);
        let up = |rows: usize| at - rows.min(at / self.columns) * self.columns;
        let down = |rows: usize| {
            let rows = rows.min(last / self.columns - at / self.columns);
            (at + rows * self.columns).min(last)
        };
        match way {
            Way::Back => at.saturating_sub(1),
            Way::On => (at + 1).min(last),
            Way::First => 0,
            Way::Last => last,
            Way::Up => up(1),
            Way::Down => down(1),
            Way::PageUp => up(page),
            Way::PageDown => down(page),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    Back,
    On,
    First,
    Last,
    Up,
    Down,
    PageUp,
    PageDown,
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHAPE: Shape = Shape {
        edge: 40.,
        gap: 28.,
        least: 340.,
        columns: 4,
        caption: 48.,
        rows: 24.,
    };

    #[test]
    fn pictures_stay_large_and_inside_every_window() {
        for (room, columns) in [(820., 2), (1180., 3), (1500., 3), (1920., 4), (3840., 4)] {
            let grid = Grid::new(SHAPE, room);
            assert_eq!(grid.columns, columns, "{room}");
            assert!(grid.width >= SHAPE.least, "{room}: {grid:?}");
            let left = f32::from(grid.picture(0).left());
            let right = room - f32::from(grid.picture(columns - 1).right());
            assert!(left >= SHAPE.edge && (left - right).abs() <= 1., "{room}");
        }
    }

    #[test]
    fn arrows_reach_every_picture_and_stop_at_the_ends() {
        let grid = Grid::new(SHAPE, 1180.);
        let go = |at, way| grid.step(at, way, 2000., 8);
        assert_eq!(
            [go(0, Way::Back), go(2, Way::On), go(7, Way::On)],
            [0, 3, 7]
        );
        assert_eq!(
            [go(1, Way::Up), go(4, Way::Up), go(7, Way::PageUp)],
            [1, 1, 1]
        );
        assert_eq!([go(4, Way::First), go(1, Way::Last)], [0, 7]);
        assert_eq!(grid.step(1, Way::Last, 0., 9), 8);
        assert_eq!(
            [go(5, Way::Down), go(7, Way::Down), go(0, Way::PageDown)],
            [7, 7, 6]
        );
        assert_eq!(grid.step(0, Way::Down, 0., 0), 0);
        assert_eq!(grid.step(0, Way::Last, 0., 0), 0);
    }

    #[test]
    fn a_step_scrolls_no_further_than_it_must() {
        let (grid, room) = (Grid::new(SHAPE, 1180.), 640.);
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
