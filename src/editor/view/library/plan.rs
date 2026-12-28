use super::stock::{Item, Shelf, Sign, kind_of};
use super::{Text, films, kit};
use crate::editor::{BAR, Pos, pos, sources::split, view::wall::Way};
use gpui::{Bounds, Pixels, point, px, size};

pub const TOP: f32 = kit::PAD;
pub const SEARCH: f32 = TOP + kit::INSET + super::palette::FIELD + kit::SPACE;
pub const HEAD: f32 = SEARCH + kit::SPACE;
pub const GAP: f32 = kit::INSET;
pub const LINE: f32 = 20.;
pub const UNDER: f32 = 6.;
const END: f32 = 60.;
const APART: f32 = kit::PAGE_MARGIN;
const LEAD: f32 = kit::INSET;
const ROW_ABOVE: f32 = kit::SECTION;
const ROW_BELOW: f32 = kit::PAD;
const SEEN: f32 = 84.;

#[derive(Clone, Copy, Default, PartialEq)]
pub struct Space {
    pub width: f32,
    pub height: f32,
    pub pixels: f32,
    columns: usize,
    step: f32,
}

impl Space {
    pub fn new(view: gpui::Size<Pixels>, pixels: f32) -> Self {
        let (width, height) = (f32::from(view.width), f32::from(view.height));
        let mut space = Self {
            width,
            height: (height - BAR).max(0.),
            pixels,
            ..Self::default()
        };
        let wish = if space.large() { 236. } else { 124. };
        let whole = space.room() + GAP;
        let left = (whole / (wish + GAP) / 2.).round().max(1.);
        space.step = whole / left / 2.;
        space.columns = left as usize * 2;
        space
    }

    pub fn still_pixels(&self) -> f32 {
        films::sharpness(size(px(self.width), px(self.height)), self.pixels)
    }

    pub fn large(&self) -> bool {
        self.width >= 1900.
    }

    pub fn preview_scale(&self) -> f32 {
        (self.width / 1180.).clamp(1., 1.6)
    }

    pub fn small(&self) -> bool {
        self.width < 1200.
    }

    pub fn search_width(&self) -> f32 {
        ((self.room() - GAP) / 2.).max(self.room().min(300.))
    }

    pub fn left(&self) -> f32 {
        if self.small() { 140. } else { 148. }
    }

    pub fn margin(&self) -> f32 {
        if self.small() { kit::SPACE } else { kit::PAD }
    }

    pub fn right(&self) -> f32 {
        self.margin() + kit::INSET
    }

    pub fn room(&self) -> f32 {
        (self.width - self.left() - self.right()).max(80.)
    }

    pub fn title(&self) -> Text {
        if self.large() {
            Text::LARGE_TITLE
        } else {
            Text::TITLE
        }
    }

    pub fn about(&self) -> Text {
        if self.large() {
            Text::LARGE_INTRO
        } else {
            Text::INTRO
        }
    }

    pub fn row(&self) -> Text {
        if self.large() {
            Text::LARGE_SECTION
        } else {
            Text::SECTION
        }
    }

    pub fn name(&self) -> Text {
        if self.large() {
            Text::LARGE_NAME
        } else {
            Text::NAME
        }
    }

    pub fn grid(&self, room: f32, wish: f32, least: usize) -> Grid {
        let columns = ((room + GAP) / (wish + GAP)).round() as usize;
        Grid::new(room, columns.max(least), self)
    }

    pub fn wall_grid(&self) -> Grid {
        Grid::of(self.step, self.columns, self)
    }
}

#[derive(Clone, Copy, Default)]
pub struct Grid {
    pub columns: usize,
    pub picture: gpui::Size<Pixels>,
    step: f32,
    pixels: f32,
    pub down: f32,
}

impl Grid {
    pub fn new(room: f32, columns: usize, space: &Space) -> Self {
        Self::of((room + GAP) / columns as f32, columns, space)
    }

    fn of(step: f32, columns: usize, space: &Space) -> Self {
        let pixels = space.pixels.max(0.1);
        let width = ((step - GAP) * pixels).floor().max(1.);
        let height = (width * 2. / 3.).round();
        let picture = size(px(width / pixels), px(height / pixels));
        Self {
            columns,
            picture,
            step,
            pixels,
            down: f32::from(picture.height) + UNDER + space.name().line + LINE,
        }
    }

    pub fn left(&self, column: usize) -> f32 {
        (column as f32 * self.step * self.pixels).round() / self.pixels
    }
}

#[derive(Clone, Copy)]
pub enum Mark {
    Sign(usize),
    Row(usize, usize),
}

pub struct Head {
    pub left: f32,
    pub width: f32,
    pub mark: Mark,
    pub top: f32,
    pub bottom: f32,
}

pub struct Tile {
    pub item: Item,
    pub picture: Bounds<Pixels>,
    line: usize,
    shelf: usize,
}

struct Stretch {
    package: String,
    top: f32,
}

#[derive(Default)]
pub struct Plan {
    pub shelves: Vec<Shelf>,
    pub heads: Vec<Head>,
    pub tiles: Vec<Tile>,
    stretches: Vec<Stretch>,
    height: f32,
}

impl Plan {
    pub fn new(shelves: Vec<Shelf>, space: &Space) -> Self {
        let grid = space.wall_grid();
        let mut new = Self::default();
        let (mut y, mut line) = (0., 0);
        for (shelf, stands) in shelves.iter().enumerate() {
            if shelf > 0 {
                y += APART;
            }
            if let Some(sign) = &stands.sign {
                let top = y;
                y += space.title().line;
                if !sign.about.is_empty() || sign.twin {
                    y += space.about().line;
                }
                new.heads.push(Head {
                    mark: Mark::Sign(shelf),
                    left: 0.,
                    width: space.room(),
                    top,
                    bottom: y,
                });
                let package = sign.package.clone();
                new.stretches.push(Stretch { package, top });
            }
            let mut at = 0;
            while let Some(row) = stands.rows.get(at) {
                let mut end = at + 1;
                if row.name.is_some() {
                    if stands.sign.is_some() || at > 0 {
                        y += ROW_ABOVE;
                    }
                    let top = y;
                    y += space.row().line;
                    let mut used = 0;
                    loop {
                        let count = stands.rows[end - 1].items.len();
                        let more = stands.rows.get(end).is_some_and(|next| {
                            next.name.is_some() && used + count + next.items.len() <= grid.columns
                        });
                        let left = grid.left(used);
                        let right = if more {
                            grid.left(used + count) - GAP
                        } else {
                            space.room()
                        };
                        new.heads.push(Head {
                            mark: Mark::Row(shelf, end - 1),
                            left,
                            width: right - left,
                            top,
                            bottom: y,
                        });
                        used += count;
                        if !more {
                            break;
                        }
                        end += 1;
                    }
                    y += ROW_BELOW;
                } else {
                    y += LEAD;
                }
                let items = stands.rows[at..end].iter().flat_map(|row| &row.items);
                for (slot, item) in items.enumerate() {
                    if slot > 0 && slot % grid.columns == 0 {
                        y += grid.down;
                        line += 1;
                    }
                    new.tiles.push(Tile {
                        item: item.clone(),
                        picture: Bounds::new(pos(grid.left(slot % grid.columns), y), grid.picture),
                        line,
                        shelf,
                    });
                }
                at = end;
                y += grid.down - LINE;
                line += 1;
            }
        }
        new.height = y;
        new.shelves = shelves;
        new
    }

    pub fn sign(&self, shelf: usize) -> Option<&Sign> {
        self.shelves.get(shelf)?.sign.as_ref()
    }

    pub fn most(&self, space: &Space) -> f32 {
        let last = self.stretches.last().map_or(0., |it| it.top);
        (HEAD + self.height + END - space.height).max(last)
    }

    pub fn find(&self, key: &str) -> Option<usize> {
        self.tiles.iter().position(|tile| tile.item.key == key)
    }

    pub fn ring(&self, key: &str) -> Option<&str> {
        let tile = self.find(key).or_else(|| self.find(kind_of(key)))?;
        Some(&self.tiles[tile].item.key)
    }

    pub fn under(&self, at: Pos, space: &Space) -> Option<usize> {
        let below = px(UNDER + space.name().line);
        let start = self
            .tiles
            .partition_point(|tile| tile.picture.bottom() + below <= at.y);
        self.tiles[start..]
            .iter()
            .take_while(|tile| tile.picture.top() <= at.y)
            .position(|tile| {
                let mut slot = tile.picture;
                slot.size.height += below;
                slot.contains(&at)
            })
            .map(|slot| start + slot)
    }

    pub fn first_seen(&self, offset: f32) -> usize {
        self.tiles
            .partition_point(|tile| f32::from(tile.picture.top()) < offset)
            .min(self.tiles.len().saturating_sub(1))
    }

    pub fn sign_at(&self, y: f32) -> Option<&str> {
        let mut heads = self.heads.iter();
        let head = heads.find(|head| (head.top..head.bottom).contains(&y))?;
        let Mark::Sign(shelf) = head.mark else {
            return None;
        };
        Some(&self.sign(shelf)?.package)
    }

    pub fn has(&self, package: &str) -> bool {
        self.start(package).is_some()
    }

    pub fn first_in(&self, package: &str) -> Option<&str> {
        let tile = self.tiles.iter().find(|tile| {
            self.sign(tile.shelf).map_or_else(
                || split(&tile.item.kind).0 == package,
                |sign| sign.package == package,
            )
        })?;
        Some(&tile.item.key)
    }

    pub fn start(&self, package: &str) -> Option<f32> {
        let stretch = self.stretches.iter().find(|it| it.package == package);
        let moved = |tile: &&Tile| {
            let (home, _) = split(&tile.item.kind);
            !home.is_empty() && home == package
        };
        let tile = || {
            let tile = self.tiles.iter().find(moved)?;
            Some((f32::from(tile.picture.top()) - SEEN).max(0.))
        };
        stretch.map(|it| it.top).or_else(tile)
    }

    pub fn standing(&self, offset: f32) -> Option<&str> {
        let line = offset + SEEN;
        let before = self.stretches.iter().rfind(|it| it.top <= line);
        let stretch = before.or(self.stretches.first())?;
        Some(&stretch.package)
    }

    pub fn reveal(&self, at: usize, offset: f32, space: &Space) -> f32 {
        let Some(tile) = self.tiles.get(at) else {
            return offset;
        };
        let (top, bottom) = (
            f32::from(tile.picture.top()),
            f32::from(tile.picture.bottom()),
        );
        let least = HEAD + bottom + space.name().line + LINE - space.height;
        if top - LINE < offset || least > offset {
            return (top + HEAD - space.height * 0.35).clamp(0., self.most(space));
        }
        offset
    }

    pub fn step(&self, at: usize, way: Way) -> usize {
        let last = self.tiles.len().saturating_sub(1);
        match way {
            Way::Back => at.saturating_sub(1),
            Way::On => (at + 1).min(last),
            Way::First => 0,
            Way::Last => last,
            Way::Up => self.across(at, -1),
            Way::Down => self.across(at, 1),
            Way::PageUp => self.leap(at, true),
            Way::PageDown => self.leap(at, false),
        }
    }

    fn across(&self, at: usize, lines: isize) -> usize {
        let Some(from) = self.tiles.get(at) else {
            return 0;
        };
        let line = from.line.checked_add_signed(lines);
        let away = |tile: &Tile| f32::from(tile.picture.left() - from.picture.left()).abs();
        let tiles = self.tiles.iter().enumerate();
        let tiles = tiles.filter(|(_, tile)| Some(tile.line) == line);
        let near = tiles.min_by(|(_, a), (_, b)| away(a).total_cmp(&away(b)));
        near.map_or(at, |(at, _)| at)
    }

    fn leap(&self, at: usize, back: bool) -> usize {
        let Some(shelf) = self.tiles.get(at).map(|tile| tile.shelf) else {
            return 0;
        };
        let first = |shelf: usize| self.tiles.iter().position(|tile| tile.shelf == shelf);
        let next = match back {
            true => (0..shelf).rev().find_map(first),
            false => (shelf + 1..self.shelves.len()).find_map(first),
        };
        next.unwrap_or(at)
    }
}

pub fn inside(
    whole: Bounds<Pixels>,
    extent: gpui::Size<Pixels>,
    pad: f32,
    limit: f32,
) -> (Bounds<Pixels>, f32) {
    let room = whole.dilate(px(-pad));
    let across = room.size.width / extent.width.max(px(1.));
    let down = room.size.height / extent.height.max(px(1.));
    let scale = across.min(down).clamp(0.02, limit);
    let extent = extent.map(|v| v * scale);
    let corner: Pos = whole.center() - pos(extent.width.into(), extent.height.into()) * 0.5;
    (Bounds::new(corner, extent), scale)
}

pub fn from_top(
    whole: Bounds<Pixels>,
    extent: gpui::Size<Pixels>,
    pad: f32,
) -> (Bounds<Pixels>, f32) {
    let (row, scale) = inside(whole, size(extent.width, px(1.)), pad, 1.);
    let tall = extent.height * scale;
    let top = (row.center().y - tall / 2.).max(whole.top() + px(pad));
    let extent = size(row.size.width, tall);
    (Bounds::new(point(row.left(), top), extent), scale)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::view::library::stock::Row;

    fn item(key: String) -> Item {
        Item {
            kind: key.clone(),
            name: key.clone(),
            key,
            ware: None,
            origin: None,
        }
    }

    #[test]
    fn tiles_stand_in_lines_and_the_keys_reach_them_all() {
        let row = |name: &str, count: usize| Row {
            name: Some(name.into()),
            items: (0..count).map(|n| item(format!("{name}{n}"))).collect(),
        };
        let shelf = |rows| Shelf { sign: None, rows };
        let views = [
            (1440., 900., 1.),
            (2560., 1440., 2.),
            (900., 600., 1.25),
            (3840., 2160., 1.),
        ];
        for (width, height, pixels) in views {
            let space = Space::new(size(px(width), px(height)), pixels);
            let shelves = vec![
                shelf(vec![row("a", 7), row("b", 2)]),
                shelf(vec![row("c", 9)]),
            ];
            let plan = Plan::new(shelves, &space);
            if space.wall_grid().columns >= 9 {
                assert_eq!(plan.heads[0].top, plan.heads[1].top);
                assert!(plan.heads[0].width < plan.heads[1].left);
                assert_eq!(plan.heads[1].left, f32::from(plan.tiles[7].picture.left()));
            }
            for (i, tile) in plan.tiles.iter().enumerate() {
                let spot = tile.picture;
                assert!(f32::from(spot.right()) <= space.room() + 0.01);
                let mut before = plan.tiles[..i].iter();
                assert!(before.all(|other| !other.picture.intersects(&spot)));
                let offset = plan.reveal(i, 0., &space);
                assert!(HEAD + f32::from(spot.bottom()) > offset);
                assert!(HEAD + f32::from(spot.top()) < offset + space.height);
            }
            let mut at = 0;
            for _ in 0..40 {
                at = plan.step(at, Way::Down);
            }
            assert_eq!(plan.tiles[at].line, plan.tiles.last().unwrap().line);
            assert_eq!(plan.step(plan.step(0, Way::PageDown), Way::PageUp), 0);
        }
    }
}
