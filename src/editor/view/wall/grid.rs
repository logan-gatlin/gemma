use gpui::{Bounds, Pixels, point, px, size};
use std::ops::Range;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shape {
    pub gap: f32,
    pub least: f32,
    pub columns: usize,
    pub caption: f32,
    pub rows: f32,
    pub short: f32,
}

const TOP: f32 = 12.;
const BOTTOM: f32 = 32.;
const APART: f32 = 22.;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Grid {
    pub columns: usize,
    pub width: f32,
    pub height: f32,
    pub early: usize,
    pub foot: f32,
    shape: Shape,
}

impl Grid {
    pub fn new(shape: Shape, room: f32, early: usize) -> Self {
        let gap = shape.gap;
        let inner = room.max(200.);
        let fit = ((inner + gap) / (shape.least + gap)) as usize;
        let columns = fit.clamp(2, shape.columns);
        let width = ((inner + gap) / columns as f32 - gap).floor();
        Self {
            columns,
            width,
            height: (width / 1.6).round(),
            early,
            foot: 0.,
            shape,
        }
    }

    fn pitch(&self) -> f32 {
        self.height + self.shape.caption + self.shape.rows
    }

    fn lines(&self) -> usize {
        self.early.div_ceil(self.columns.max(1))
    }

    pub fn begin(&self) -> f32 {
        match self.lines() {
            0 => TOP,
            lines => TOP + lines as f32 * self.shape.short + APART,
        }
    }

    fn cell(&self, at: usize) -> (usize, usize) {
        match at.checked_sub(self.early) {
            None => (at / self.columns, at % self.columns),
            Some(at) => (self.lines() + at / self.columns, at % self.columns),
        }
    }

    fn first(&self, row: usize) -> usize {
        match row.checked_sub(self.lines()) {
            None => row * self.columns,
            Some(row) => self.early + row * self.columns,
        }
    }

    fn top(&self, row: usize) -> f32 {
        match row.checked_sub(self.lines()) {
            None => TOP + row as f32 * self.shape.short,
            Some(row) => self.begin() + row as f32 * self.pitch(),
        }
    }

    fn row(&self, y: f32) -> usize {
        let rows = |far: f32, high: f32| (far / high).floor().max(0.) as usize;
        let begin = self.begin();
        if y < begin {
            rows(y - TOP, self.shape.short.max(1.)).min(self.lines())
        } else {
            self.lines() + rows(y - begin, self.pitch())
        }
    }

    pub fn picture(&self, at: usize) -> Bounds<Pixels> {
        let (row, column) = self.cell(at);
        let x = column as f32 * (self.width + self.shape.gap);
        let high = if at < self.early {
            self.shape.short
        } else {
            self.height
        };
        let corner = point(px(x), px(self.top(row)));
        Bounds::new(corner, size(px(self.width), px(high)))
    }

    pub fn tile(&self, at: usize) -> Bounds<Pixels> {
        let mut tile = self.picture(at);
        if at >= self.early {
            tile.size.height += px(self.shape.caption);
        }
        tile
    }

    pub fn total(&self, count: usize) -> f32 {
        let last = count.checked_sub(1).map(|last| self.tile(last).bottom());
        last.map_or(TOP, f32::from) + self.foot + BOTTOM
    }

    pub fn limit(&self, offset: f32, count: usize, room: f32) -> f32 {
        offset.clamp(0., (self.total(count) - room).max(0.))
    }

    pub fn visible(&self, offset: f32, room: f32, count: usize) -> Range<usize> {
        let at = |row: usize| self.first(row).min(count);
        at(self.row(offset))..at(self.row(offset + room) + 1)
    }

    pub fn reveal(&self, at: usize, offset: f32, room: f32, count: usize) -> f32 {
        let tile = self.tile(at);
        let [top, bottom] = [tile.top(), tile.bottom()].map(f32::from);
        let (top, bottom) = (top - TOP, bottom + BOTTOM);
        self.limit(offset.max(bottom - room).min(top), count, room)
    }

    pub fn step(&self, at: usize, way: Way, room: f32, count: usize) -> usize {
        let last = count.saturating_sub(1);
        let (row, column) = self.cell(at);
        let end = self.cell(last).0;
        let page = ((room / self.pitch()) as usize).max(1);
        let to = |row: usize| {
            let next = self.first(row + 1).min(count).saturating_sub(1);
            (self.first(row) + column).min(next)
        };
        let up = |rows: usize| {
            if row == 0 {
                at
            } else {
                to(row.saturating_sub(rows))
            }
        };
        let down = |rows: usize| match row == end {
            true => last,
            false => to((row + rows).min(end)),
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
        gap: 28.,
        least: 340.,
        columns: 4,
        caption: 48.,
        rows: 24.,
        short: 40.,
    };

    #[test]
    fn pictures_stay_large_and_inside_every_window() {
        for (room, columns) in [(740., 2), (1100., 3), (1420., 3), (1840., 4), (3760., 4)] {
            let grid = Grid::new(SHAPE, room, 0);
            assert_eq!(grid.columns, columns, "{room}");
            assert!(grid.width >= SHAPE.least, "{room}: {grid:?}");
            let left = f32::from(grid.picture(0).left());
            let right = room - f32::from(grid.picture(columns - 1).right());
            assert!(left == 0. && (0. ..4.).contains(&right), "{room}");
        }
    }

    #[test]
    fn arrows_reach_every_picture_and_stop_at_the_ends() {
        let grid = Grid::new(SHAPE, 1100., 0);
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
    fn folders_stand_in_short_rows_above_the_pictures() {
        let grid = Grid::new(SHAPE, 1100., 5);
        let [last, first] = [4, 5].map(|at| grid.tile(at));
        assert_eq!(f32::from(last.size.height), SHAPE.short);
        assert!(last.bottom() < first.top() && first.left() == px(0.));
        let go = |at, way| grid.step(at, way, 640., 9);
        assert_eq!([go(2, Way::Down), go(4, Way::Down)], [4, 6]);
        assert_eq!([go(7, Way::Up), go(6, Way::Up)], [4, 4]);
        for offset in [0., 60., 200., 400.] {
            let shown = grid.visible(offset, 300., 9);
            let seen = |at: &usize| {
                let tile = grid.tile(*at);
                f32::from(tile.bottom()) > offset && f32::from(tile.top()) < offset + 300.
            };
            assert!(
                (0..9).filter(seen).all(|at| shown.contains(&at)),
                "{offset}"
            );
        }
    }

    #[test]
    fn a_step_scrolls_no_further_than_it_must() {
        let (grid, room) = (Grid::new(SHAPE, 1100., 0), 640.);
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
