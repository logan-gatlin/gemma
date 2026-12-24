use super::*;
use unicode_segmentation::UnicodeSegmentation;

pub(in crate::editor) const LINE: f32 = 18.;
const MAX_LINES: usize = 3;

impl WidgetLayout {
    pub fn caption_height(&self) -> Pixels {
        self.caption.as_ref().map_or(px(0.), |text| {
            px(COMPACT_LABEL + LINE * text.matches('\n').count() as f32)
        })
    }

    pub(super) fn fit_caption(&mut self, measure: &Measure<'_>) {
        let Some(label) = self.caption.take() else {
            return;
        };
        let (text, clipped) = wrap(&label, self.bounds.size.width, |s| {
            (measure.width)(s, Type::Legend)
        });
        self.caption = Some(text);
        self.clipped_label = clipped;
        let height = self.caption_height();
        self.axis = Some(height + self.axis());
        self.bounds.size.height += height;
    }
}

fn prefix(text: &str, mut fits: impl FnMut(&str) -> bool) -> usize {
    let breaks: Vec<_> = text.grapheme_indices(true).map(|(i, _)| i).collect();
    let count = breaks.partition_point(|&i| fits(&text[..i]));
    breaks.get(count.saturating_sub(1)).copied().unwrap_or(0)
}

fn omit(
    text: &str,
    start: usize,
    end: usize,
    width: Pixels,
    mut measure: impl FnMut(&str) -> Pixels,
) -> String {
    let join = |a, b| format!("{}…{}", text[..a].trim_end(), text[b..].trim_start());
    let edges = || text.split_word_bound_indices().map(|(i, _)| i);
    let a = edges().take_while(|&i| i <= start).last().unwrap_or(0);
    let b = edges()
        .rev()
        .take_while(|&i| i >= end)
        .last()
        .unwrap_or(text.len());
    if a > 0 && (end == text.len() || b < text.len()) {
        let words = join(a, b);
        if (width * 0.75..=width).contains(&measure(&words)) {
            return words;
        }
    }
    join(start, end)
}

pub(in crate::editor) fn ellipsize(
    text: &str,
    width: Pixels,
    mut measure: impl FnMut(&str) -> Pixels,
) -> String {
    if measure("…") > width {
        return String::new();
    }
    let truncated = |s: &str| format!("{}…", s.trim_end());
    let end = prefix(text, |s| measure(&truncated(s)) <= width);
    omit(text, end, text.len(), width, measure)
}

fn short_key(text: &str, width: Pixels, measure: impl Fn(&str) -> Pixels) -> String {
    let breaks: Vec<_> = text
        .grapheme_indices(true)
        .map(|(i, _)| i)
        .chain([text.len()])
        .collect();
    let last = breaks.len() - 1;
    let show = |n: usize| {
        let head = text[..breaks[n.div_ceil(2)]].trim_end();
        let tail = text[breaks[last - n / 2]..].trim_start();
        format!("{head}…{tail}")
    };
    let (mut lo, mut hi) = (0, last);
    while lo + 1 < hi {
        let mid = (lo + hi) / 2;
        if measure(&show(mid)) <= width {
            lo = mid
        } else {
            hi = mid
        }
    }
    omit(
        text,
        breaks[lo.div_ceil(2)],
        breaks[last - lo / 2],
        width,
        measure,
    )
}

pub(super) fn short_keys(
    labels: Vec<String>,
    width: Pixels,
    measure: impl Fn(&str) -> Pixels,
) -> HashMap<String, String> {
    let mut groups = HashMap::<String, Vec<String>>::new();
    for label in labels {
        if measure(&label) > width {
            groups
                .entry(short_key(&label, width, &measure))
                .or_default()
                .push(label);
        }
    }
    let mut result = HashMap::new();
    for (short, mut names) in groups {
        names.sort_unstable();
        names.dedup();
        if let [name] = names.as_slice() {
            result.insert(name.clone(), short);
            continue;
        }
        let mut shared = vec![0; names.len()];
        for (i, pair) in names.windows(2).enumerate() {
            let count = pair[0]
                .graphemes(true)
                .zip(pair[1].graphemes(true))
                .take_while(|(a, b)| a == b)
                .map(|(a, _)| a.len())
                .sum();
            shared[i] = shared[i].max(count);
            shared[i + 1] = count;
        }
        for (label, split) in names.into_iter().zip(shared) {
            let start = label[..split]
                .split_word_bound_indices()
                .rev()
                .take_while(|&(i, _)| measure(&label[i..split]) <= width * 0.25)
                .last()
                .map_or(split, |(i, _)| i);
            let mut caption = format!("…{}", label[start..].trim_start());
            if measure(&caption) > width {
                caption = ellipsize(&caption, width, &measure);
            }
            result.insert(label, caption);
        }
    }
    result
}

fn wrap(text: &str, width: Pixels, measure: impl Fn(&str) -> Pixels) -> (String, bool) {
    let mut tail = text.trim();
    let mut result = String::new();
    for line in 1..=MAX_LINES {
        if line > 1 {
            result.push('\n');
        }
        if measure(tail) <= width {
            result.push_str(tail);
            return (result, false);
        }
        if line == MAX_LINES {
            result.push_str(&ellipsize(tail, width, measure));
            return (result, true);
        }
        let fit = prefix(tail, |s| measure(s) <= width);
        if fit == 0 {
            result.push('…');
            return (result, true);
        }
        let mut split = tail
            .split_word_bound_indices()
            .map(|(i, _)| i)
            .take_while(|&i| i <= fit)
            .last()
            .filter(|&i| i > 0)
            .unwrap_or(fit);
        let mut difference = px(f32::INFINITY);
        let earlier = tail[..split]
            .split_word_bound_indices()
            .rev()
            .map(|(i, _)| i);
        for i in std::iter::once(split).chain(earlier) {
            let right = measure(tail[i..].trim_start());
            if right > width {
                break;
            }
            let delta = (measure(tail[..i].trim_end()) - right).abs();
            if delta > difference {
                break;
            }
            difference = delta;
            split = i;
        }
        result.push_str(tail[..split].trim_end());
        tail = tail[split..].trim_start();
    }
    unreachable!()
}

impl Measure<'_> {
    pub(super) fn shortened(&self, text: &str, width: Pixels, role: Type) -> Option<String> {
        let advance = |s: &str| (self.width)(s, role);
        (advance(text) > width).then(|| ellipsize(text, width, advance))
    }

    pub(super) fn label(&self, field: &mut WidgetLayout, text: &str, compact: bool, limit: f32) {
        if text.is_empty() {
            return;
        }
        let width = (self.width)(text, Type::Legend);
        if compact || width > px(limit) {
            field.caption = Some(single_line(text).into_owned());
            field.center_caption = compact;
            field.bounds.size.width = field.bounds.size.width.max(width.min(px(FIELD)));
        } else {
            let width = width.max(px(MIN_LABEL));
            field.label_width = Some(width);
            field.bounds.size.width = field
                .bounds
                .size
                .width
                .max(width + px(TIGHT_GAP) + field.min_value);
        }
    }
}

impl WidgetLayout {
    pub fn value_left(&self) -> Pixels {
        self.label_width
            .map_or(px(0.), |width| width + px(TIGHT_GAP))
    }

    pub fn value_width(&self) -> Pixels {
        self.bounds.size.width - self.value_left()
    }

    pub fn surface_bounds(
        &self,
        origin: Pos,
        s: &crate::editor::surface::Surface,
    ) -> Bounds<Pixels> {
        let top = self.caption_height();
        let width = if s.grow {
            self.value_width()
        } else {
            px(s.width)
        };
        Bounds::new(
            origin + point(self.value_left(), top),
            size(width, self.bounds.size.height - top),
        )
    }
}

impl Measure<'_> {
    pub(super) fn align_columns(&self, widgets: &[Widget], cells: &mut [WidgetLayout]) {
        type Columns<'a> = HashMap<Pixels, Vec<(Option<&'a str>, &'a mut WidgetLayout)>>;
        fn collect<'a>(
            measure: &Measure<'_>,
            widgets: &'a [Widget],
            cells: &'a mut [WidgetLayout],
            left: Pixels,
            columns: &mut Columns<'a>,
        ) {
            for (widget, cell) in widgets.iter().zip(cells) {
                let x = left + cell.bounds.left();
                let width = cell.bounds.size.width;
                cell.short_label = match widget.content() {
                    Widget::Details {
                        label: Some(text), ..
                    } => measure.shortened(text, width - px(DRAWER_TRIM), Type::Drawer),
                    Widget::Text { legend: true, text } => {
                        measure.shortened(text, width, Type::Legend)
                    }
                    Widget::VectorEditor { control, .. } if control.resizable => {
                        control.label.as_ref().and_then(|text| {
                            measure.shortened(text, cell.label_width.unwrap_or(width), Type::Legend)
                        })
                    }
                    _ => None,
                };
                cell.clipped_label = cell.short_label.is_some();
                match widget.content() {
                    Widget::Column { children, .. }
                    | Widget::Row { children, .. }
                    | Widget::Details { children, .. }
                    | Widget::Grid { children, .. } => {
                        collect(measure, children, &mut cell.children, x, columns);
                    }
                    field if cell.label_width.is_some_and(|w| w <= px(MAX_INLINE)) => {
                        columns
                            .entry(x)
                            .or_default()
                            .push((field_label(field), cell));
                    }
                    _ => {}
                }
            }
        }
        let mut columns = Columns::new();
        collect(self, widgets, cells, px(0.), &mut columns);
        for mut column in columns.into_values() {
            let room = column.iter().fold(px(MAX_INLINE), |room, (_, cell)| {
                room.min(cell.bounds.size.width - cell.min_value - px(TIGHT_GAP))
            });
            for (label, cell) in &mut column {
                if let Some(text) = label
                    && cell.label_width.is_some_and(|w| w > room)
                {
                    cell.caption = Some(single_line(text).into_owned());
                    cell.label_width = None;
                }
            }
            let fits = |w: &Pixels| *w <= room;
            let width = column
                .iter()
                .filter_map(|(_, cell)| cell.label_width.filter(fits))
                .max();
            for (_, cell) in column {
                if cell.label_width.as_ref().is_some_and(fits) {
                    cell.label_width = width;
                }
            }
        }
    }
}
