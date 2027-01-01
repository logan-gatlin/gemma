use super::{
    super::palette::{CHALK, CREAM, RED, SKY},
    buffer::Buffer,
    *,
};
use gpui::{
    App, ContentMask, Font, IndentAdjustment, LineFragment, ShapedLine, TextAlign, TextRun,
};
use gpui_component::{RopeExt, highlighter::HighlightTheme};
use std::{cell::Cell, rc::Rc, sync::LazyLock};
use unicode_segmentation::UnicodeSegmentation;

const INSET_Y: Pixels = px(8.);
const RIGHT: Pixels = px(22.);
const MARGIN: Pixels = px(18.);
const ACTIVE: u32 = 0x1b2532;
const NUMBER: u32 = 0x5d6675;

static SYNTAX: LazyLock<HighlightTheme> = LazyLock::new(|| {
    let mut theme = HighlightTheme::default_dark().as_ref().clone();
    theme.style.syntax = serde_json::from_value(serde_json::json!({
        "keyword": {"color": "#c5abff"},
        "constant": {"color": "#ffbd90"},
        "number": {"color": "#ffbd90"},
        "property": {"color": "#97caff"},
        "function": {"color": "#83d8e3"},
        "constructor": {"color": "#f6d28e"},
        "string": {"color": "#a4d9a9"},
        "comment": {"color": "#909db1"},
        "operator": {"color": "#c5abff"},
        "punctuation": {"color": "#bdc8da"}
    }))
    .expect("editor syntax palette");
    theme
});

#[derive(Clone, Default)]
pub(super) struct Scroll {
    offset: Rc<Cell<Pos>>,
    size: Rc<Cell<gpui::Size<Pixels>>>,
}

impl ScrollbarHandle for Scroll {
    fn viewport_bounds(&self) -> Bounds<Pixels> {
        Bounds::default()
    }
    fn offset(&self) -> Pos {
        self.offset.get()
    }
    fn set_offset(&self, offset: Pos) {
        self.offset.set(offset);
    }
    fn content_size(&self) -> gpui::Size<Pixels> {
        self.size.get()
    }
}

struct Line {
    range: Range<usize>,
    width: Pixels,
    spans: Vec<Span>,
}

struct Span {
    start: usize,
    left: Pixels,
    tabs: Vec<usize>,
    shaped: ShapedLine,
    runs: Vec<TextRun>,
}

fn spans(mut text: &str) -> impl Iterator<Item = &str> {
    std::iter::from_fn(move || {
        const MAX: usize = 1024;
        if text.is_empty() {
            return None;
        }
        let end = if text.len() <= MAX {
            text.len()
        } else if text.as_bytes()[..=MAX].is_ascii() {
            MAX
        } else {
            text.grapheme_indices(true)
                .find(|(i, _)| *i >= MAX)
                .map_or(text.len(), |(i, _)| i)
        };
        let (span, rest) = text.split_at(end);
        text = rest;
        Some(span)
    })
}

impl Line {
    fn x(&self, offset: usize) -> Pixels {
        if offset <= self.range.start {
            return px(0.);
        }
        if offset >= self.range.end {
            return self.width;
        }
        let part = &self.spans[self.spans.partition_point(|s| s.start <= offset) - 1];
        let index = offset - part.start + part.tabs.partition_point(|&i| i < offset);
        part.left + part.shaped.x_for_index(index)
    }

    fn offset(&self, x: Pixels, word: bool) -> usize {
        let Some(part) = self.spans.iter().rev().find(|s| s.left <= x) else {
            return self.range.start;
        };
        let x = x - part.left;
        let shaped = &part.shaped;
        let mut index = if word {
            shaped.index_for_x(x).unwrap_or(shaped.len())
        } else {
            shaped.closest_index_for_x(x)
        };
        if index == shaped.len()
            && let Some((last, _)) = shaped.text.grapheme_indices(true).next_back()
            && x < (shaped.x_for_index(last) + shaped.width) * 0.5
        {
            index = last;
        }
        source_offset(part.start, &part.tabs, index)
    }

    fn paint(&self, origin: Pos, height: Pixels, window: &mut Window, cx: &mut App) {
        let clip = window.content_mask().bounds;
        for part in &self.spans {
            let x = origin.x + part.left;
            if x >= clip.right() {
                break;
            }
            if x + part.shaped.width >= clip.left() {
                let _ = part.shaped.paint(
                    point(x, origin.y),
                    height,
                    TextAlign::Left,
                    None,
                    window,
                    cx,
                );
            }
        }
    }
}

fn source_offset(start: usize, tabs: &[usize], index: usize) -> usize {
    let mut offset = start + index;
    for &tab in tabs {
        if tab >= offset {
            break;
        }
        offset -= 1;
    }
    offset
}

#[derive(Clone, Copy)]
struct Inks {
    text: gpui::Hsla,
    chosen: gpui::Hsla,
    marked: gpui::Hsla,
    caret: gpui::Hsla,
}

pub(super) struct Shown<'a> {
    pub buffer: &'a Buffer,
    pub matches: &'a [Range<usize>],
    pub fault: Option<usize>,
    pub caret: bool,
}

pub(in crate::editor) struct Surface {
    pub(super) scroll: Scroll,
    pub bounds: Bounds<Pixels>,
    pub wrap: bool,
    pub reveal: bool,
    pub gutter: Pixels,
    pub preferred_x: Option<Pixels>,
    room: [Pixels; 3],
    inks: Inks,
    font: Font,
    font_size: Pixels,
    height: Pixels,
    revision: Option<usize>,
    wrapped: Vec<Range<usize>>,
    wrap_end: Option<usize>,
    visible: BTreeMap<usize, Line>,
    widest: Pixels,
    page: Option<bool>,
}

fn font_size(code: bool) -> Pixels {
    px(settings::font_size() as f32 + if code { 0. } else { 1. })
}

pub(in crate::editor::view) fn change_font_size(delta: i32, cx: &mut gpui::App) {
    let next = match delta {
        0 => serde_json::Value::Null,
        _ => settings::bounded("font_size", settings::font_size() + f64::from(delta)),
    };
    settings::set("font_size", next, cx);
}

fn line_of(size: Pixels) -> Pixels {
    (size * 1.47).round()
}

impl Surface {
    pub fn new(code: bool) -> Self {
        Self {
            scroll: Scroll::default(),
            bounds: Bounds::default(),
            wrap: !code || settings::wrap_lines(),
            reveal: true,
            gutter: px(0.),
            preferred_x: None,
            room: [MARGIN, RIGHT, INSET_Y],
            inks: Inks {
                text: rgb(CHALK).into(),
                chosen: rgb(0x284f79).into(),
                marked: rgb(SKY).into(),
                caret: rgb(CREAM).into(),
            },
            font: gpui::font(if code { fonts::CODE } else { fonts::TEXT }),
            font_size: font_size(code),
            height: line_of(font_size(code)),
            revision: None,
            wrapped: vec![],
            wrap_end: None,
            visible: BTreeMap::new(),
            widest: px(0.),
            page: Some(code),
        }
    }

    pub fn on_card() -> Self {
        let ink = gpui::Hsla::from(rgb(instruments::INK));
        Self {
            room: [px(0.); 3],
            inks: Inks {
                text: ink,
                chosen: ink.opacity(0.3),
                marked: ink,
                caret: ink,
            },
            page: None,
            ..Self::new(false)
        }
    }

    pub fn fit(&mut self, size: f32, scale: f32) {
        let (size, height) = (px(size), px(PREVIEW_LINE_HEIGHT * scale));
        if (self.font_size, self.height) != (size, height) {
            (self.font_size, self.height) = (size, height);
            self.revision = None;
            self.visible.clear();
        }
    }

    pub fn overflows(&self, buffer: &Buffer) -> bool {
        self.count(buffer) > self.page_rows()
    }

    fn run(&self, len: usize, color: impl Into<gpui::Hsla>) -> TextRun {
        TextRun {
            len,
            font: self.font.clone(),
            color: color.into(),
            underline: None,
            strikethrough: None,
            background_color: None,
        }
    }

    fn reflow(&mut self, buffer: &Buffer, window: &Window) {
        self.widest = px(0.);
        self.revision = Some(buffer.revision);
        self.wrapped.clear();
        self.wrap_end = None;
        if !self.wrap {
            return;
        }

        let width = (self.bounds.size.width - self.gutter - self.room[1]).max(px(40.));
        let mut wrapper = window
            .text_system()
            .line_wrapper(self.font.clone(), self.font_size);
        let mut base = 0;
        for raw in buffer.text.to_string().split('\n') {
            let text = if base + raw.len() < buffer.text.len() {
                raw.strip_suffix('\r').unwrap_or(raw)
            } else {
                raw
            };
            let expanded = text.replace('\t', "  ");
            let tabs: Vec<_> = text.match_indices('\t').map(|(i, _)| base + i).collect();
            let mut start = base;
            for boundary in wrapper.wrap_line(
                &[LineFragment::text(&expanded)],
                width,
                IndentAdjustment::SameIndent,
            ) {
                let end = source_offset(base, &tabs, boundary.ix);
                if end > start && end < base + text.len() {
                    self.wrapped.push(start..end);
                    start = end;
                }
            }
            self.wrapped.push(start..base + text.len());
            base += raw.len() + 1;
        }
    }

    fn count(&self, buffer: &Buffer) -> usize {
        if self.wrap {
            self.wrapped.len()
        } else {
            buffer.text.lines_len()
        }
    }

    fn row(&self, buffer: &Buffer, offset: usize) -> usize {
        if self.wrap {
            let row = self
                .wrapped
                .partition_point(|range| range.start <= offset)
                .saturating_sub(1);
            if self.wrap_end == Some(offset) {
                row.saturating_sub(1)
            } else {
                row
            }
        } else {
            buffer.row(offset)
        }
    }

    fn range(&self, buffer: &Buffer, row: usize) -> Range<usize> {
        if self.wrap {
            self.wrapped[row].clone()
        } else {
            buffer.line(row)
        }
    }

    fn shape(&self, buffer: &Buffer, row: usize, window: &Window) -> Line {
        let range = self.range(buffer, row);
        let text = buffer.text.slice(range.clone()).to_string();
        let mut start = range.start;
        let mut line = Line {
            range,
            spans: vec![],
            width: px(0.),
        };
        for (index, part) in spans(&text).enumerate() {
            let end = start + part.len();
            let tabs: Vec<_> = part.match_indices('\t').map(|(i, _)| start + i).collect();
            let value = part.replace('\t', "  ");
            let mut runs = vec![];
            if let Some(syntax) = &buffer.syntax {
                for (part, style) in syntax.styles(&(start..end), &*SYNTAX) {
                    let len = part.len() + tabs.partition_point(|&i| i < part.end)
                        - tabs.partition_point(|&i| i < part.start);
                    let mut run = self.run(len, self.inks.text);
                    if let Some(color) = style.color {
                        run.color = color;
                    }
                    runs.push(run);
                }
            } else {
                runs.push(self.run(value.len(), self.inks.text));
            }
            let old = self.visible.get(&row).and_then(|l| l.spans.get(index));
            let shaped = match old {
                Some(old)
                    if old.shaped.text == value
                        && old.runs == runs
                        && old.shaped.font_size == self.font_size =>
                {
                    old.shaped.clone()
                }
                _ => window
                    .text_system()
                    .shape_line(value.into(), self.font_size, &runs, None),
            };
            let left = line.width;
            line.width += shaped.width;
            line.spans.push(Span {
                start,
                left,
                tabs,
                shaped,
                runs,
            });
            start = end;
        }
        line
    }

    fn adjust(&mut self) {
        let Some(code) = self.page else { return };
        let (size, wrap) = (font_size(code), !code || settings::wrap_lines());
        if (self.font_size, self.wrap) != (size, wrap) {
            (self.font_size, self.height, self.wrap) = (size, line_of(size), wrap);
            self.revision = None;
            self.reveal = true;
        }
    }

    fn page_rows(&self) -> usize {
        ((self.bounds.size.height - self.room[2] * 2.) / self.height + 0.01)
            .floor()
            .max(1.) as usize
    }

    fn viewport(&self) -> Bounds<Pixels> {
        let height = (self.height * self.page_rows()).min(self.bounds.size.height);
        let inset = ((self.bounds.size.height - height) * 0.5).floor();
        Bounds::new(
            self.bounds.origin + point(px(0.), inset),
            size(self.bounds.size.width, height),
        )
    }

    pub fn layout(&mut self, bounds: Bounds<Pixels>, buffer: &Buffer, window: &Window) {
        self.adjust();
        let resized = self.bounds.size != bounds.size;
        self.bounds = bounds;
        self.gutter = if buffer.language.code() {
            let digits = buffer.text.lines_len().to_string().len().max(2);
            (px(34.) + self.font_size * (digits as f32 * 0.6)).ceil()
        } else {
            self.room[0]
        };
        let changed = self.revision != Some(buffer.revision) || (resized && self.wrap);
        if changed {
            self.reflow(buffer, window);
        }
        let count = self.count(buffer);
        let caret = buffer.selection.head;
        if self.wrap_end != Some(caret) {
            self.wrap_end = None;
        }
        let height = self.height;
        let mut offset = self.scroll.offset();
        let reveal = std::mem::take(&mut self.reveal) || resized;
        let cursor_row = self.row(buffer, caret);
        let page = self.page_rows();
        let total = bounds.size.height + height * count.saturating_sub(page);
        if reveal {
            let y = height * cursor_row;
            let padding = height * (page / 5).min(2);
            offset.y = offset
                .y
                .min(padding - y)
                .max(height * page - padding - height - y);
        }
        offset.y = offset
            .y
            .clamp((bounds.size.height - total).min(px(0.)), px(0.));
        let first = (-offset.y / height).floor() as usize;
        let last = (first + page + 1).min(count);
        self.visible.retain(|i, _| (first..last).contains(i));
        for i in first..last {
            if changed || !self.visible.contains_key(&i) {
                let line = self.shape(buffer, i, window);
                self.widest = self.widest.max(line.width);
                self.visible.insert(i, line);
            }
        }
        if reveal && let Some(line) = self.visible.get(&cursor_row) {
            let x = line.x(caret);
            offset.x = offset
                .x
                .min(px(10.) - x)
                .max(bounds.size.width - self.gutter - self.room[1] - x);
        }
        let width = if self.wrap {
            bounds.size.width
        } else {
            self.widest + self.gutter + self.room[1]
        };
        offset.x = offset
            .x
            .clamp((bounds.size.width - width).min(px(0.)), px(0.));
        self.scroll.size.set(size(width, total));
        self.scroll.set_offset(offset);
    }

    pub fn ensure_layout(&mut self, buffer: &Buffer, window: &Window) {
        if self.revision != Some(buffer.revision) {
            self.layout(self.bounds, buffer, window);
        }
    }

    pub fn wheel(&mut self, event: &ScrollEvent) {
        let mut delta = event.delta.pixel_delta(self.height);
        if event.modifiers.shift && delta.x == px(0.) {
            delta = point(delta.y, px(0.));
        }
        self.scroll.set_offset(self.scroll.offset() + delta);
    }

    fn origin(&self, row: usize) -> Pos {
        self.viewport().origin + self.scroll.offset() + point(self.gutter, self.height * row)
    }

    pub fn caret_bounds(&self, buffer: &Buffer, range: Range<usize>) -> Option<Bounds<Pixels>> {
        let row = self.row(buffer, range.start);
        let line = self.visible.get(&row)?;
        let start = line.x(range.start);
        Some(Bounds::new(
            self.origin(row) + point(start, px(0.)),
            size((line.x(range.end) - start).max(px(2.)), self.height),
        ))
    }

    pub fn hit(&mut self, buffer: &Buffer, position: Pos, word: bool) -> usize {
        self.wrap_end = None;
        let viewport = self.viewport();
        let y = position
            .y
            .max(viewport.top())
            .min(viewport.bottom() - px(1.))
            - self.origin(0).y;
        if y < px(0.) {
            return 0;
        }
        let row = (y / self.height) as usize;
        if row >= self.count(buffer) {
            return buffer.text.len();
        }
        let Some(line) = self.visible.get(&row) else {
            return self.range(buffer, row).start;
        };
        if position.x < self.bounds.left() + self.gutter {
            return line.range.start;
        }
        let x = position.x - self.origin(row).x;
        self.on_row(row, line.offset(x, word))
    }

    pub fn drag_scroll(&mut self, position: Pos, buffer: &Buffer, window: &Window) -> bool {
        let viewport = self.viewport();
        let step = |value: Pixels, low: Pixels, high: Pixels| {
            let distance = value.clamp(low, high) - value;
            (distance / self.height).clamp(-4., 4.).round()
        };
        let dx = step(position.x, viewport.left(), viewport.right());
        let dy = step(position.y, viewport.top(), viewport.bottom());
        let before = self.scroll.offset();
        if dx == 0. && dy == 0. {
            return false;
        }
        self.scroll
            .set_offset(before + point(self.height * dx, self.height * dy));
        self.layout(self.bounds, buffer, window);
        self.scroll.offset() != before
    }

    fn on_row(&mut self, row: usize, offset: usize) -> usize {
        self.wrap_end = self
            .wrapped
            .get(row + 1)
            .filter(|next| next.start == offset)
            .map(|next| next.start);
        offset
    }

    pub fn vertical(
        &mut self,
        buffer: &mut Buffer,
        down: bool,
        page: bool,
        extend: bool,
        window: &Window,
    ) {
        let head = buffer.selection.head;
        let row = self.row(buffer, head);
        let distance = if page {
            self.page_rows().saturating_sub(1).max(1)
        } else {
            1
        };
        let target = if down {
            (row + distance).min(self.count(buffer) - 1)
        } else {
            row.saturating_sub(distance)
        };
        let x = self.preferred_x.unwrap_or_else(|| {
            self.visible.get(&row).map_or_else(
                || self.shape(buffer, row, window).x(head),
                |line| line.x(head),
            )
        });
        self.preferred_x = Some(x);
        let offset = if target == row {
            if down { buffer.text.len() } else { 0 }
        } else {
            self.visible.get(&target).map_or_else(
                || self.shape(buffer, target, window).offset(x, false),
                |line| line.offset(x, false),
            )
        };
        buffer.move_to(self.on_row(target, offset), extend);
    }

    pub fn line_edge(&mut self, buffer: &mut Buffer, end: bool, extend: bool) {
        let head = buffer.selection.head;
        let row = self.row(buffer, head);
        let range = self.range(buffer, row);
        let mut offset = if end { range.end } else { range.start };
        if !end && buffer.language.code() {
            let text = buffer.text.slice(range).to_string();
            let first = offset + text.len() - text.trim_start().len();
            if first != head {
                offset = first;
            }
        }
        buffer.move_to(self.on_row(row, offset), extend);
    }

    pub(super) fn paint(&self, shown: &Shown, window: &mut Window, cx: &mut App) {
        let mut bounds = self.viewport();
        bounds.size.width += self.caret_width();
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            self.paint_rows(shown, window, cx);
        });
    }

    fn caret_width(&self) -> Pixels {
        (self.height / 12.).round().max(px(1.))
    }

    fn paint_rows(&self, shown: &Shown, window: &mut Window, cx: &mut App) {
        let buffer = shown.buffer;
        let selection = buffer.selection;
        let range = selection.range();
        let current = self.row(buffer, selection.head);
        let code = buffer.language.code();
        let left = self.bounds.left() + self.gutter;
        let beyond = if self.room[1] > px(0.) {
            px(-14.)
        } else {
            self.caret_width()
        };
        let content = Bounds::from_corners(
            point(left - px(3.), self.bounds.top()),
            self.bounds.bottom_right() + point(beyond, px(0.)),
        );
        let diagnostic = shown.fault;
        for (&row, line) in &self.visible {
            let origin = self.origin(row);
            let active = row == current;
            let source_row = buffer.row(line.range.start);
            let error = diagnostic.is_some_and(|offset| self.row(buffer, offset) == row);
            if code {
                if error || (active && selection.empty()) {
                    let color = if error { 0x38272d } else { ACTIVE };
                    window.paint_quad(fill(
                        Bounds::new(
                            point(self.bounds.left(), origin.y),
                            size(self.bounds.size.width, self.height),
                        ),
                        rgb(color),
                    ));
                }
                if line.range.start == buffer.text.line_start_offset(source_row) {
                    let number = (source_row + 1).to_string();
                    let color = if error {
                        RED
                    } else if active {
                        SKY
                    } else {
                        NUMBER
                    };
                    let run = self.run(number.len(), rgb(color));
                    let label = window.text_system().shape_line(
                        number.into(),
                        self.font_size - px(2.),
                        &[run],
                        None,
                    );
                    let _ = label.paint(
                        point(left - px(17.) - label.width, origin.y),
                        self.height,
                        TextAlign::Left,
                        None,
                        window,
                        cx,
                    );
                }
            }
            window.with_content_mask(Some(ContentMask { bounds: content }), |window| {
                let soft_break = self
                    .wrapped
                    .get(row + 1)
                    .is_some_and(|r| r.start == line.range.end);
                let mark = |range: &Range<usize>,
                            color: gpui::Hsla,
                            underline: bool,
                            window: &mut Window| {
                    if range.is_empty()
                        || range.end <= line.range.start
                        || range.start > line.range.end
                        || (soft_break && range.start == line.range.end)
                    {
                        return;
                    }
                    let x = line.x(range.start);
                    let extra = if !soft_break && range.end > line.range.end {
                        px(6.)
                    } else {
                        px(0.)
                    };
                    let width = (line.x(range.end) + extra - x).max(px(2.));
                    let (y, height) = if underline {
                        (self.height - px(3.), px(2.))
                    } else {
                        (px(0.), self.height)
                    };
                    window.paint_quad(fill(
                        Bounds::new(origin + point(x, y), size(width, height)),
                        color,
                    ));
                };
                let matches = shown.matches;
                let first = matches.partition_point(|m| m.end <= line.range.start);
                for m in matches[first..]
                    .iter()
                    .take_while(|m| m.start < line.range.end)
                {
                    mark(m, rgb(0x52442b).into(), false, window);
                }
                mark(&range, self.inks.chosen, false, window);
                if let Some(marked) = &buffer.marked {
                    mark(marked, self.inks.marked, true, window);
                }
                line.paint(origin, self.height, window, cx);
                if error && let Some(offset) = diagnostic {
                    let pos = origin + point(line.x(offset), self.height - px(3.));
                    window.paint_quad(fill(
                        Bounds::new(pos, size(self.font_size * 0.6, px(2.))),
                        rgb(RED),
                    ));
                }
                if active && shown.caret {
                    let pos = origin + point(line.x(selection.head).round(), px(2.));
                    window.paint_quad(fill(
                        Bounds::new(pos, size(self.caret_width(), self.height - px(4.))),
                        self.inks.caret,
                    ));
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_rows_are_split_without_breaking_graphemes_or_losing_bytes() {
        let text = format!("{}👩🏽‍💻{}e\u{301}a", "x".repeat(1023), "y".repeat(1023));
        let pieces = spans(&text).collect::<Vec<_>>();
        assert!(pieces[0].ends_with("👩🏽‍💻"));
        assert!(pieces[1].ends_with("e\u{301}"));
        assert_eq!(pieces.concat(), text);
    }

    #[test]
    fn expanded_tabs_preserve_source_offsets_for_hit_testing() {
        let tabs = [7, 10];
        for (glyph_index, source) in [(0, 7), (2, 8), (4, 10), (6, 11), (8, 13)] {
            assert_eq!(source_offset(7, &tabs, glyph_index), source);
        }
    }
}
