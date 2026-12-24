use super::*;
use crate::editor::surface::KeyBank;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Role {
    Field,
    Display,
    Selector,
    Drawer,
    Section,
    Legend,
}

#[derive(Clone, Copy)]
pub(super) enum Flow {
    Row,
    Column,
    Grid(usize),
}

#[derive(Default)]
struct Track {
    width: Pixels,
    grow: bool,
    label: Pixels,
    value: Pixels,
}

pub(super) struct Tracks {
    columns: Vec<Track>,
    packing: Packing,
    stack: bool,
}

impl Tracks {
    pub fn measure(children: &[WidgetLayout], flow: Flow, packing: Packing) -> Self {
        let n = match flow {
            Flow::Row => children.len(),
            Flow::Column => 1,
            Flow::Grid(n) => n.min(children.len()),
        }
        .max(1);
        let n = Sockets::columns(children, n);
        let mut columns: Vec<_> = (0..n).map(|_| Track::default()).collect();
        for (i, item) in children.iter().enumerate() {
            let column = &mut columns[i % n];
            column.width = column.width.max(item.bounds.size.width);
            column.grow |= item.stretch && item.bounds.size.width > px(0.);
            if let Some(label) = item.label_width.filter(|&w| w <= px(MAX_INLINE)) {
                column.label = column.label.max(label);
                column.value = column.value.max(item.min_value);
                column.width = column
                    .width
                    .max(column.label + px(TIGHT_GAP) + column.value);
            }
        }
        if packing.balanced
            && let [left, _, right] = &mut columns[..]
        {
            let width = left.width.max(right.width);
            left.width = width;
            right.width = width;
        }
        Self {
            columns,
            packing,
            stack: matches!(flow, Flow::Column) || (n == 1 && children.len() > 1),
        }
    }

    pub fn grows(&self) -> bool {
        self.columns.iter().any(|column| column.grow)
    }

    pub fn role(&self, children: &[WidgetLayout]) -> Role {
        let visible = |item: &&WidgetLayout| item.bounds.size.width > px(0.);
        let mut roles = children
            .iter()
            .filter(visible)
            .map(|child| child.role)
            .filter(|role| *role != Role::Legend);
        let Some(first) = roles.next() else {
            return Role::Legend;
        };
        let mut rows = children
            .chunks(self.columns.len())
            .filter(|row| row.iter().any(|c| c.bounds.size.width > px(0.)));
        if rows.nth(1).is_some() {
            Role::Section
        } else if roles.all(|role| role == first) {
            first
        } else {
            Role::Display
        }
    }

    pub fn fills_cell(&self) -> bool {
        self.packing.justify.is_some() || (self.stack && self.packing.align.is_some())
    }

    fn column_gap(&self) -> Pixels {
        px(self
            .packing
            .column_gap
            .or(self.packing.gap)
            .map_or(GAP, f32::from))
    }

    fn visible_columns(&self) -> usize {
        self.columns.iter().filter(|col| col.width > px(0.)).count()
    }

    pub fn width(&self) -> Pixels {
        self.columns.iter().fold(px(0.), |sum, col| sum + col.width)
            + self.column_gap() * self.visible_columns().saturating_sub(1) as f32
    }

    fn row_gap(&self, before: Role, after: Role) -> Pixels {
        if let Some(gap) = self.packing.row_gap.or(self.packing.gap) {
            return px(gap.into());
        }
        let section = self.stack
            && (before != after || before == Role::Section)
            && !matches!(before, Role::Legend | Role::Drawer)
            && after != Role::Legend;
        px(if section { SECTION_GAP } else { GAP })
    }

    pub fn assign(&self, children: &mut [WidgetLayout], width: Pixels) {
        let grow = self.columns.iter().filter(|c| c.grow).count();
        let extra = (width - self.width()).max(px(0.));
        let horizontal = if self.stack {
            self.packing.align.unwrap_or(Align::Center)
        } else if self.packing.balanced {
            Align::Center
        } else {
            Align::Start
        };
        let gap = self.column_gap();
        let (start, gap) = match self.packing.justify.unwrap_or(Justify::Start) {
            _ if grow > 0 => (px(0.), gap),
            Justify::Start => (offset(horizontal, extra), gap),
            Justify::Center => (extra * 0.5, gap),
            Justify::End => (extra, gap),
            Justify::Between => (
                px(0.),
                gap + extra / self.visible_columns().saturating_sub(1).max(1) as f32,
            ),
        };
        for row in children.chunks_mut(self.columns.len()) {
            let mut left = start;
            for (item, col) in row.iter_mut().zip(&self.columns) {
                let width = col.width
                    + if col.grow {
                        extra / grow as f32
                    } else {
                        px(0.)
                    };
                item.bounds.origin.x = left;
                item.assign(width, horizontal);
                if width > px(0.) {
                    left += width + gap;
                }
            }
        }
    }

    pub fn place(self, group: &mut WidgetLayout, measure: &Measure<'_>) {
        let vertical = if self.stack {
            Some(Align::Start)
        } else {
            self.packing.align
        };
        let mut top = group.bounds.size.height;
        let mut last = None;
        let mut ports = Span::default();
        let mut first_axis = None;
        for row in group.children.chunks_mut(self.columns.len()) {
            let mut above = px(0.);
            let mut below = px(0.);
            for item in row.iter_mut() {
                item.place(measure);
                let axis = if vertical.is_some() {
                    px(0.)
                } else {
                    item.axis()
                };
                above = above.max(axis);
                below = below.max(item.bounds.size.height - axis);
            }
            let height = above + below;
            if height == px(0.) {
                continue;
            }
            let role = row[0].role;
            if let Some(previous) = last {
                top += self.row_gap(previous, role);
            }
            let mut span = Span::default();
            for item in row.iter_mut() {
                let dy = match vertical {
                    Some(align) => offset(align, height - item.bounds.size.height),
                    None => above - item.axis(),
                };
                item.bounds.origin.y = dy;
                span.include(item, dy);
            }
            top = ports.place_after(span, top);
            first_axis = match (last, row.len(), vertical) {
                (None, 1, _) => Some(top + row[0].axis()),
                (None, _, None) => Some(top + above),
                _ => None,
            };
            for item in row {
                item.bounds.origin.y += top;
            }
            top += height;
            last = Some(role);
        }
        group.axis = group.axis.or(first_axis);
        group.bounds.size.height = top;
    }
}

fn offset(align: Align, spare: Pixels) -> Pixels {
    match align {
        Align::Start => px(0.),
        Align::Center => spare * 0.5,
        Align::End => spare,
    }
}

impl WidgetLayout {
    pub(super) fn axis(&self) -> Pixels {
        self.axis.unwrap_or(self.bounds.size.height * 0.5)
    }

    pub(super) fn assign(&mut self, width: Pixels, align: Align) {
        if self.stretch
            || self
                .tracks
                .as_ref()
                .is_some_and(|tracks| tracks.fills_cell())
        {
            self.bounds.size.width = width;
        } else {
            self.bounds.origin.x += offset(align, width - self.bounds.size.width);
        }
        if let Some(tracks) = &self.tracks {
            tracks.assign(&mut self.children, self.bounds.size.width);
        }
    }

    pub(super) fn place(&mut self, measure: &Measure<'_>) {
        if let Some(keys) = self.keys.take() {
            keys.place(self, measure);
        }
        self.fit_caption(measure);
        let Some(tracks) = self.tracks.take() else {
            return;
        };
        let Some(mut tray) = self.tray else {
            return tracks.place(self, measure);
        };
        let strip = self.bounds.size.height;
        self.bounds.size.height = px(TRAY_MARGIN - SEAM);
        tracks.place(self, measure);
        tray.height = self.bounds.size.height + px(TRAY_MARGIN + SEAM);
        self.tray = Some(tray);
        self.axis = Some(tray.lip() + px(CONTROL_HEIGHT * 0.5));
        self.bounds.size.height = tray.lip() + strip;
    }
}

pub(super) struct KeyFit {
    count: usize,
    min_width: Pixels,
    inset: Pixels,
    gap: Pixels,
    long_labels: Vec<String>,
}

const KEY_TEXT_PAD: f32 = 8.;

impl KeyFit {
    pub fn measure(keys: &KeyBank, measure: &Measure<'_>) -> Self {
        let inset = px(f32::from(keys.inset));
        let mut min_width = px(32.);
        let mut long_labels = vec![];
        for label in &keys.labels {
            let width = (measure.width)(label, Type::Key) + px(2. * KEY_TEXT_PAD);
            min_width = min_width.max(width);
            if width + inset * 2. > px(MAX_CAPTION) {
                long_labels.push(label.clone());
            }
        }
        Self {
            count: keys.labels.len(),
            min_width,
            inset,
            gap: px(f32::from(keys.gap)),
            long_labels,
        }
    }

    pub fn width(&self) -> Pixels {
        (self.min_width + self.inset * 2.).min(px(MAX_CAPTION))
    }

    fn place(self, item: &mut WidgetLayout, measure: &Measure<'_>) {
        let inside = item.value_width() - self.inset * 2.;
        let fit = ((inside + self.gap) / (self.min_width + self.gap)).floor() as usize;
        let rows = self.count.div_ceil(fit.max(1));
        if rows == 1 && fit > 0 {
            return;
        }
        let rows = if !self.count.is_multiple_of(rows)
            && self.count.is_multiple_of(rows + 1)
            && self.count / (rows + 1) >= 2
        {
            rows + 1
        } else {
            rows
        };
        let columns = self.count.div_ceil(rows);
        let short_labels = if fit == 0 {
            let room = inside - px(2. * KEY_TEXT_PAD);
            labels::short_keys(self.long_labels, room, |s| (measure.width)(s, Type::Key))
        } else {
            HashMap::new()
        };
        let keys = KeyRows {
            count: self.count,
            columns,
            gap: self.gap,
            pitch: (inside + self.gap) / columns as f32,
            height: item.bounds.size.height,
            inset: self.inset,
            short_labels,
        };
        item.bounds.size.height = keys
            .beds()
            .fold(-self.gap, |total, bed| total + self.gap + bed.height);
        item.key_rows = Some(Box::new(keys));
    }
}

pub(in crate::editor) struct KeyRows {
    count: usize,
    columns: usize,
    pub gap: Pixels,
    pitch: Pixels,
    height: Pixels,
    inset: Pixels,
    pub short_labels: HashMap<String, String>,
}

pub(in crate::editor) struct KeyBed {
    pub keys: std::ops::Range<usize>,
    pub columns: usize,
    pub width: Pixels,
    pub height: Pixels,
}

impl KeyRows {
    pub fn beds(&self) -> impl Iterator<Item = KeyBed> {
        let complete = self.count / self.columns * self.columns;
        [0..complete, complete..self.count]
            .into_iter()
            .filter(|r| !r.is_empty())
            .map(move |keys| {
                let columns = self.columns.min(keys.len());
                let rows = keys.len() / columns;
                let inner = self.height - self.inset * 2.;
                let width = self.pitch * columns as f32 - self.gap + self.inset * 2.;
                let height = self.height + (inner + self.gap) * (rows - 1) as f32;
                KeyBed {
                    keys,
                    columns,
                    width,
                    height,
                }
            })
    }
}
