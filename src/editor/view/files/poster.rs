use super::{
    lettering::{FALL, Name, RISE, Word},
    look::Said,
    *,
};

pub(super) const TIGHT: f32 = 640.;
const LARGE: usize = 4;

pub(super) struct Sheet {
    pub wide: f32,
    pub high: f32,
    pub need: f32,
}

pub(super) struct Entry {
    pub name: Name,
    pub ratio: f32,
}

#[derive(Clone)]
pub(super) struct Spot {
    pub row: usize,
    pub level: usize,
    pub cell: Bounds<Pixels>,
    pub picture: Bounds<Pixels>,
    pub patch: Bounds<Pixels>,
    pub line: Bounds<Pixels>,
    pub size: f32,
    pub step: f32,
    pub said: Vec<Said>,
    pub below: bool,
}

#[derive(Default)]
pub(super) struct Poster {
    pub spots: Vec<Spot>,
    pub cuts: Vec<f32>,
    pub high: f32,
}

struct Band {
    from: usize,
    till: usize,
    level: usize,
    top: f32,
    room: f32,
    high: f32,
    below: f32,
    cut: f32,
}

struct Type {
    size: f32,
    lines: usize,
    line: f32,
    space: f32,
    picture: f32,
    room: f32,
}

pub(in crate::editor) fn margin(wide: f32) -> f32 {
    if wide < TIGHT {
        18.
    } else {
        (wide * 0.025).clamp(24., 56.).round()
    }
}

pub(super) fn rows(count: usize, tight: bool) -> Vec<(usize, usize)> {
    let mut rows = vec![];
    let mut from = 0;
    while from < count {
        let many = match rows.len() {
            row @ 0..=1 => row + 1,
            _ if tight => 2,
            _ => LARGE,
        };
        rows.push((from, count.min(from + many)));
        from += many;
    }
    rows
}

pub(super) fn seated<T: PartialEq + Clone>(before: &[T], wanted: &[T], tight: bool) -> Vec<T> {
    let mut seats = wanted.to_vec();
    for (from, till) in rows(wanted.len(), tight) {
        let row = &wanted[from..till];
        let kept = |at: usize| before.get(at).filter(|one| row.contains(one));
        let moved = row
            .iter()
            .filter(|one| !(from..till).any(|at| kept(at) == Some(*one)));
        let mut moved = moved.cloned();
        for (at, seat) in seats.iter_mut().enumerate().take(till).skip(from) {
            *seat = kept(at)
                .cloned()
                .or_else(|| moved.next())
                .expect("a seat for each");
        }
    }
    seats
}

fn largest(name: &Name, mut size: f32, room: f32, lines: usize) -> f32 {
    while size > 14. && name.lines(room / size).is_none_or(|own| own > lines) {
        size -= (size * 0.01).max(0.5);
    }
    size.floor()
}

fn within(name: &Name, mut size: f32, room: f32, high: f32) -> (f32, usize) {
    let least = (size * 0.62).max(14.);
    let lines = |size: f32| 1 + ((high * 1.06 - 0.74 * size) / (1.05 * size)).max(0.) as usize;
    while size > least && name.lines(room / size).is_none_or(|own| own > lines(size)) {
        size -= 0.5;
    }
    (size, lines(size))
}

fn headline(entry: &Entry, full: f32, high: f32, below: f32) -> Type {
    let space = (high * 0.1).max(20.).round();
    let least = (high * entry.ratio.clamp(1., 1.25)).round();
    let room = full - space - least;
    let mut best = (0., 0);
    for (at, share) in [1.36, 0.55, 0.355_f32].into_iter().enumerate() {
        let hung = below / high / 0.27;
        let share = if entry.name.hangs() {
            share.min(hung)
        } else {
            share
        };
        let size = (largest(&entry.name, high * share, room, at + 1) * 0.985).floor();
        if size > best.0 * 1.08 {
            best = (size, at + 1);
        }
    }
    let (size, lines) = best;
    let text = (entry.name.slim(room / size) * size).ceil().min(room);
    Type {
        size,
        lines,
        line: (size * 1.02).round(),
        space,
        picture: (high * 3.3).min(full - space - text).max(least).round(),
        room: text + 1.,
    }
}

impl Entry {
    fn stands(&self, level: usize, room: f32, high: f32, below: f32, gap: f32) -> Type {
        if level == 0 {
            return headline(self, room, high, below);
        }
        let tight = room < 240.;
        let (space, shape) = match level {
            1 => ((gap * 0.75).round(), self.ratio.clamp(0.72, 2.)),
            _ if tight => (12., 1.),
            _ => (16., 1.5),
        };
        let picture = (high * shape).round();
        let left = room - picture - space;
        let size = match level {
            1 => (high * 0.44).round(),
            _ => (high * 0.33).min(34.).min(left / 7.65).floor(),
        };
        let (size, lines) = within(&self.name, size, left, high);
        let line = (size * if level == 1 { 1.02 } else { 1.08 }).round();
        Type {
            size,
            lines,
            line,
            space,
            picture,
            room: left,
        }
    }

    fn tight(&self, first: bool, room: f32) -> Type {
        let single = largest(&self.name, 64., room, 1);
        let pair = largest(&self.name, 44., room, 2);
        let (size, lines) = match first {
            false => (18., 2),
            true if pair > single => (pair, 2),
            true => (single, 1),
        };
        Type {
            size,
            lines,
            line: (size * if first { 1.04 } else { 1.16 }).round(),
            space: 8.,
            picture: room,
            room,
        }
    }

    fn spot(
        &self,
        kind: &Type,
        (row, level): (usize, usize),
        cell: Bounds<Pixels>,
        below: bool,
        window: &Window,
    ) -> Spot {
        let Type {
            size, line, room, ..
        } = *kind;
        let rows = self.name.set(room / size, kind.lines, window);
        let count = rows.len().max(1) as f32;
        let end = |(word, at): &(Rc<Word>, f32)| (at + word.width) * size;
        let ends = rows.iter().filter_map(|row| row.last().map(end));
        let long = ends.fold(0., f32::max).min(room);
        let picture = size_of(kind.picture, cell.size.height.into());
        let picture = Bounds::new(cell.origin, picture);
        let foot = (line - (RISE + FALL) * size) / 2. + FALL * size;
        let (left, base) = if below {
            let first = f32::from(cell.bottom()) + kind.space + line - foot;
            (cell.left(), first)
        } else {
            let left = picture.right() + px(kind.space);
            (left, f32::from(cell.bottom()) - (count - 1.) * line)
        };
        let said = rows.iter().enumerate().flat_map(|(at, row)| {
            let base = px(base + at as f32 * line);
            row.iter()
                .map(move |(word, x)| (word.clone(), point(left + px(x * size), base), size))
        });
        let said = said.collect();
        let top = base - line + foot;
        let (side, up, down) = if below {
            (8., 4., 4.)
        } else {
            let most = (kind.space - 10.).max(8.);
            let side = (size * 0.14).round().clamp(8., most);
            (
                side,
                (size * 0.04).round().max(3.),
                (size * 0.13).round().max(4.),
            )
        };
        let words = Bounds::new(point(left, px(top)), size_of(long, count * line));
        let patch = Bounds::from_corners(
            pos(left.into(), (top - up).max(10.)) - pos(side, 0.),
            words.bottom_right() + pos(side, down),
        );
        Spot {
            row,
            level,
            cell,
            picture,
            patch,
            line: Bounds::new(words.origin, size_of(room, count * line)),
            size,
            step: line,
            said,
            below,
        }
    }
}

fn size_of(width: f32, height: f32) -> gpui::Size<Pixels> {
    size(px(width), px(height))
}

impl Poster {
    fn bands(count: usize, sheet: &Sheet, big: f32, first: f32) -> (Vec<Band>, f32) {
        let tight = sheet.wide < TIGHT;
        let edge = margin(sheet.wide);
        let (full, gap) = (sheet.wide - 2. * edge, (edge * 0.8).round());
        let mut top = (edge * 0.7).round();
        let mut bands = vec![];
        for (row, (from, till)) in rows(count, tight).into_iter().enumerate() {
            let level = row.min(2);
            let many = match row {
                0 => 1.,
                1 => 2.,
                _ if tight => 2.,
                _ => LARGE as f32,
            };
            let room = (full - (many - 1.) * gap) / many;
            let high = match level {
                0 if tight => (room * 0.62).round(),
                _ if tight => (room * 0.66).round(),
                2 => (big / 4.).round().max(56.),
                _ => (big / (level + 1) as f32).round(),
            };
            let below = (high * 0.22).max(gap * 1.5).round();
            let after = match level {
                0 if tight => first,
                _ if tight => 58.,
                0 => below,
                1 => (gap * 1.25).round(),
                _ => (gap * 0.85).round(),
            };
            let less = match level {
                _ if tight => 6.,
                0 => (gap * 0.3).min(after * 0.2),
                _ => gap * 0.34,
            };
            bands.push(Band {
                from,
                till,
                level,
                top,
                room,
                high,
                below,
                cut: top + high + after - less,
            });
            top += high + after;
        }
        let end = if tight { 0. } else { (gap * 0.35).round() };
        (bands, top + end)
    }

    fn under(entry: Option<&Entry>, sheet: &Sheet, window: &Window) -> f32 {
        let Some(entry) = entry.filter(|_| sheet.wide < TIGHT) else {
            return 0.;
        };
        let room = sheet.wide - 2. * margin(sheet.wide);
        let cell = Bounds::new(Pos::default(), size_of(room, 0.));
        let spot = entry.spot(&entry.tight(true, room), (0, 0), cell, true, window);
        f32::from(spot.line.size.height) + 28.
    }

    pub fn new(
        (count, first): (usize, Option<&Entry>),
        shown: &[Entry],
        sheet: &Sheet,
        window: &Window,
    ) -> (Self, f32) {
        let tight = sheet.wide < TIGHT;
        let edge = margin(sheet.wide);
        let (full, gap) = (sheet.wide - 2. * edge, (edge * 0.8).round());
        let most = (full * 0.24).min(sheet.high * 0.34).min(540.);
        let least = most.min(sheet.high * 0.27).max(200.);
        let mut big = most.max(least);
        let under = Self::under(first, sheet, window);
        let mut whole = Self::bands(count, sheet, big, under).1;
        while !tight && big > least && whole > sheet.high - sheet.need {
            big = (big - 6.).max(least);
            whole = Self::bands(count, sheet, big, under).1;
        }
        let under = Self::under(shown.first(), sheet, window);
        let (bands, high) = Self::bands(shown.len(), sheet, big, under);
        let mut poster = Self {
            high,
            ..Self::default()
        };
        for (row, band) in bands.iter().enumerate() {
            for (at, entry) in shown[band.from..band.till].iter().enumerate() {
                let x = edge + at as f32 * (band.room + gap);
                let cell = Bounds::new(pos(x, band.top), size_of(band.room, band.high));
                let kind = if tight {
                    entry.tight(row == 0, band.room)
                } else {
                    entry.stands(band.level, band.room, band.high, band.below, gap)
                };
                let spot = entry.spot(&kind, (row, band.level), cell, tight, window);
                poster.spots.push(spot);
            }
            poster.cuts.push(band.cut);
        }
        (poster, whole)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_moves_up_and_the_others_keep_their_seats() {
        let before: Vec<u32> = (0..9).collect();
        let raised = [8, 0, 1, 2, 3, 4, 5, 6, 7];
        assert_eq!(seated(&before, &raised, false), [8, 1, 0, 3, 4, 5, 2, 7, 6]);
        assert_eq!(seated(&before, &before, false), before);
        assert_eq!(seated(&[], &raised, false), raised);
    }
}
