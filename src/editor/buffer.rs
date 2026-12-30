use super::display::Language;
use gpui_component::{
    highlighter::SyntaxHighlighter,
    input::{Rope, RopeExt},
};
use std::{
    ops::Range,
    time::{Duration, Instant},
};
use tree_sitter::InputEdit;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct Selection {
    pub anchor: usize,
    pub head: usize,
}

impl Selection {
    pub fn at(offset: usize) -> Self {
        Self {
            anchor: offset,
            head: offset,
        }
    }

    pub fn range(self) -> Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }

    pub fn empty(self) -> bool {
        self.anchor == self.head
    }
}

impl From<Range<usize>> for Selection {
    fn from(range: Range<usize>) -> Self {
        Self {
            anchor: range.start,
            head: range.end,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Group {
    Typing,
    Backspace,
    Delete,
    Composition,
    Single,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum LineEdit {
    Indent,
    Outdent,
    Comment,
    Duplicate,
    MoveUp,
    MoveDown,
    Delete,
}

struct HistoryEntry {
    text: Rope,
    selection: Selection,
    closers: Vec<usize>,
}

pub(super) struct Buffer {
    pub language: Language,
    pub text: Rope,
    pub selection: Selection,
    pub marked: Option<Range<usize>>,
    pub syntax: Option<Box<SyntaxHighlighter>>,
    pub revision: usize,
    original: Rope,
    undo: Vec<HistoryEntry>,
    redo: Vec<HistoryEntry>,
    group: Option<(Group, Instant)>,
    closers: Vec<usize>,
}

fn matching(c: char) -> Option<char> {
    Some(match c {
        '(' => ')',
        '[' => ']',
        '{' => '}',
        '"' | '\'' | '\x60' => c,
        _ => return None,
    })
}

fn words(value: &str, code: bool) -> impl Iterator<Item = (usize, &str)> {
    let mut prose = value.split_word_bound_indices();
    let mut clusters = value.grapheme_indices(true).peekable();
    let class = |g: &str| {
        let c = g.chars().next().unwrap();
        if c.is_whitespace() {
            Some(false)
        } else if c.is_alphanumeric() || matches!(c, '_' | '$') {
            Some(true)
        } else {
            None
        }
    };
    std::iter::from_fn(move || {
        if !code {
            return prose.next();
        }
        let (start, first) = clusters.next()?;
        let kind = class(first);
        if kind.is_some() {
            while clusters.next_if(|(_, g)| class(g) == kind).is_some() {}
        }
        let end = clusters.peek().map_or(value.len(), |(i, _)| *i);
        Some((start, &value[start..end]))
    })
}

impl Buffer {
    pub fn new(value: &str, language: Language) -> Self {
        let text = Rope::from(value);
        let syntax = language.code().then(|| {
            let mut parser = Box::new(SyntaxHighlighter::new(&language.name().to_lowercase()));
            parser.update(None, &text, None);
            parser
        });
        Self {
            original: text.clone(),
            text,
            language,
            syntax,
            selection: Selection::at(if language.code() { 0 } else { value.len() }),
            marked: None,
            revision: 0,
            undo: vec![],
            redo: vec![],
            group: None,
            closers: vec![],
        }
    }

    pub fn load(&mut self, new: &str) {
        let old = self.text.to_string();
        let start = (old.char_indices().zip(new.chars()))
            .find(|((_, a), b)| a != b)
            .map_or(old.len().min(new.len()), |((at, _), _)| at);
        let ends = (old[start..].chars().rev()).zip(new[start..].chars().rev());
        let same = ends.take_while(|(a, b)| a == b);
        let tail: usize = same.map(|(c, _)| c.len_utf8()).sum();
        let range = start..old.len() - tail;
        let end = new.len() - tail;
        let Selection { anchor, head } = self.selection;
        self.edit(range.clone(), &new[start..end], Group::Single);
        let [anchor, head] = [anchor, head].map(|at| match at {
            at if at <= range.start => at,
            at if at >= range.end => at - range.end + end,
            _ => end,
        });
        self.select(Selection { anchor, head });
        self.start_from(new);
    }

    pub fn start_from(&mut self, text: &str) {
        self.original = Rope::from(text);
    }

    pub fn dirty(&self) -> bool {
        self.text != self.original
    }

    pub fn row(&self, offset: usize) -> usize {
        self.text.offset_to_point(offset).row
    }

    pub fn line(&self, row: usize) -> Range<usize> {
        let start = self.text.line_start_offset(row);
        let end = self.text.line_end_offset(row);
        let crlf = end < self.text.len() && end > start && self.text.char_at(end - 1) == Some('\r');
        start..end - usize::from(crlf)
    }

    pub fn line_with_break(&self, row: usize) -> Range<usize> {
        self.text.line_start_offset(row)..self.text.line_start_offset(row + 1)
    }

    fn eol(&self, row: usize) -> &'static str {
        let row = row.min(self.text.lines_len().saturating_sub(2));
        if self.text.char_at(self.line(row).end) == Some('\r') {
            "\r\n"
        } else {
            "\n"
        }
    }

    pub fn position(&self, offset: usize) -> (usize, usize) {
        let row = self.row(offset);
        let before = self.text.slice(self.text.line_start_offset(row)..offset);
        (row + 1, before.to_string().graphemes(true).count() + 1)
    }

    pub fn go_to(&self, query: &str) -> Option<usize> {
        let query = query.trim();
        let (line, col) = query.split_once(':').unwrap_or((query, "1"));
        let row = line.parse::<usize>().ok()?.checked_sub(1)?;
        let col = col.parse::<usize>().ok()?.checked_sub(1)?;
        if row >= self.text.lines_len() {
            return None;
        }
        let range = self.line(row);
        let value = self.text.slice(range.clone()).to_string();
        Some(
            range.start
                + value
                    .grapheme_indices(true)
                    .nth(col)
                    .map_or(value.len(), |(i, _)| i),
        )
    }

    pub fn selected(&self) -> String {
        self.text.slice(self.selection.range()).to_string()
    }

    pub fn select(&mut self, selection: impl Into<Selection>) {
        self.selection = selection.into();
        self.marked = None;
        self.group = None;
    }

    pub fn move_to(&mut self, offset: usize, extend: bool) {
        let anchor = if extend {
            self.selection.anchor
        } else {
            offset
        };
        self.select(Selection {
            anchor,
            head: offset,
        });
    }

    pub fn boundary(&self, offset: usize, right: bool, word: bool) -> usize {
        let row = self.row(offset);
        let line = self.line(row);
        if right {
            if offset >= line.end {
                return self.text.line_start_offset(row + 1);
            }
            let rest = self.text.slice(offset..line.end).to_string();
            if word {
                return words(&rest, self.language.code())
                    .find(|(_, s)| !s.trim().is_empty())
                    .map_or(line.end, |(i, s)| offset + i + s.len());
            }
            offset + rest.graphemes(true).next().map_or(0, str::len)
        } else {
            if offset <= line.start {
                return if row == 0 { 0 } else { self.line(row - 1).end };
            }
            let before = self.text.slice(line.start..offset).to_string();
            if word {
                return words(&before, self.language.code())
                    .filter(|(_, s)| !s.trim().is_empty())
                    .last()
                    .map_or(line.start, |(i, _)| line.start + i);
            }
            offset - before.graphemes(true).next_back().map_or(0, str::len)
        }
    }

    pub fn word(&self, offset: usize) -> Range<usize> {
        let line = self.line(self.row(offset));
        let value = self.text.slice(line.clone()).to_string();
        let mut words = words(&value, self.language.code()).peekable();
        while let Some((i, word)) = words.next() {
            let start = line.start + i;
            if offset < start + word.len() || words.peek().is_none() {
                return start..start + word.len();
            }
        }
        offset..offset
    }

    pub fn unit(&self, offset: usize, clicks: usize) -> Selection {
        match clicks {
            1 => Selection::at(offset),
            2 => self.word(offset).into(),
            _ => self.line_with_break(self.row(offset)).into(),
        }
    }

    pub fn drag(&mut self, from: Selection, offset: usize, clicks: usize) -> bool {
        let to = self.unit(offset, clicks);
        let selection = if to.anchor < from.anchor && clicks > 1 {
            Selection {
                anchor: from.head,
                head: to.anchor,
            }
        } else {
            Selection {
                anchor: from.anchor,
                head: to.head,
            }
        };
        let changed = selection != self.selection;
        if changed {
            self.select(selection);
        }
        changed
    }

    pub fn point(&mut self, offset: usize) -> bool {
        let marked = self.selection.range();
        let beside = offset < marked.start || offset > marked.end;
        if beside {
            self.select(offset..offset);
        }
        beside
    }

    pub fn horizontal(&mut self, right: bool, extend: bool, word: bool) {
        let selection = self.selection;
        let target = if !extend && !word && !selection.empty() {
            if right {
                selection.range().end
            } else {
                selection.range().start
            }
        } else {
            self.boundary(selection.head, right, word)
        };
        self.move_to(target, extend);
    }

    fn changed(&mut self, previous: &Rope, range: Range<usize>, end: usize) {
        if let Some(parser) = &mut self.syntax {
            let point = |text: &Rope, offset| {
                let at = text.offset_to_point(offset);
                tree_sitter::Point::new(at.row, at.column)
            };
            let edit = InputEdit {
                start_byte: range.start,
                old_end_byte: range.end,
                new_end_byte: end,
                start_position: point(previous, range.start),
                old_end_position: point(previous, range.end),
                new_end_position: point(&self.text, end),
            };
            parser.update(Some(edit), &self.text, None);
        }
        self.revision += 1;
    }

    fn edit(&mut self, range: Range<usize>, replacement: &str, group: Group) {
        let end = range.start + replacement.len();
        self.marked = None;
        if range.is_empty() && replacement.is_empty() {
            return;
        }
        let previous = self.text.clone();
        let join = group != Group::Single
            && self.group.is_some_and(|(old, time)| {
                group == old
                    && (old == Group::Composition || time.elapsed() < Duration::from_millis(750))
            });
        if !join {
            self.undo.push(HistoryEntry {
                text: previous.clone(),
                selection: self.selection,
                closers: self.closers.clone(),
            });
        }
        self.redo.clear();
        self.group = Some((group, Instant::now()));
        self.closers.retain_mut(|pos| {
            if range.contains(pos) {
                return false;
            }
            if *pos >= range.end {
                *pos = *pos - range.end + end;
            }
            true
        });
        self.text.replace(range.clone(), replacement);
        self.selection = Selection::at(end);
        self.changed(&previous, range, end);
    }

    pub fn undoes(&self, redo: bool) -> bool {
        !if redo { &self.redo } else { &self.undo }.is_empty()
    }

    pub fn undo(&mut self, redo: bool) {
        let (src, dst) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        let Some(entry) = src.pop() else {
            return;
        };
        let previous = std::mem::replace(&mut self.text, entry.text);
        dst.push(HistoryEntry {
            text: previous.clone(),
            selection: self.selection,
            closers: std::mem::replace(&mut self.closers, entry.closers),
        });
        self.select(entry.selection);
        self.changed(&previous, 0..previous.len(), self.text.len());
    }

    pub fn replace(&mut self, range: Range<usize>, text: &str) {
        self.edit(range, text, Group::Single);
    }

    pub fn paste(&mut self, value: &str, whole_line: bool) {
        if !whole_line || !self.language.code() || !self.selection.empty() || self.text.len() == 0 {
            return self.replace(self.selection.range(), value);
        }
        let head = self.selection.head;
        let row = self.row(head);
        let line = self.line(row);
        if !value.ends_with('\n') && head == self.text.len() {
            let prefix = if line.is_empty() { "" } else { self.eol(row) };
            return self.replace(head..head, &format!("{prefix}{value}"));
        }
        let suffix = if value.ends_with('\n') {
            ""
        } else {
            self.eol(row)
        };
        let insertion = format!("{value}{suffix}");
        self.replace(line.start..line.start, &insertion);
        self.move_to(head + insertion.len(), false);
    }

    pub fn replace_all(&mut self, matches: &[Range<usize>], value: &str) {
        let Some(first) = matches.first() else { return };
        let text = self.text.to_string();
        let mut result = String::with_capacity(text.len());
        let mut from = 0;
        for m in matches {
            result.push_str(&text[from..m.start]);
            result.push_str(value);
            from = m.end;
        }
        result.push_str(&text[from..]);
        self.replace(0..text.len(), &result);
        self.select(first.start..first.start + value.len());
    }

    pub fn utf16(&self, range: Range<usize>) -> Range<usize> {
        let place = |at| self.text.offset_to_offset_utf16(at);
        place(range.start)..place(range.end)
    }

    pub fn bytes(&self, range: Range<usize>) -> Range<usize> {
        let place = |at| self.text.offset_utf16_to_offset(at);
        place(range.start)..place(range.end)
    }

    fn target(&self, range: Option<Range<usize>>) -> Range<usize> {
        let range = range.map(|range| self.bytes(range));
        let range = range.or_else(|| self.marked.clone());
        range.unwrap_or_else(|| self.selection.range())
    }

    pub fn write(&mut self, range: Option<Range<usize>>, text: &str) {
        if self.marked.is_some() {
            self.edit(self.target(range), text, Group::Composition);
            self.group = None;
        } else if range.is_some() {
            self.replace(self.target(range), text);
        } else {
            self.type_text(text);
        }
    }

    pub fn mark(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
    ) {
        if text.is_empty() && self.marked.is_none() {
            return;
        }
        let range = self.target(range);
        let (start, end) = (range.start, range.start + text.len());
        self.edit(range, text, Group::Composition);
        self.marked = (start < end).then_some(start..end);
        if let Some(selected) = selected {
            let base = self.utf16(start..start).start;
            let place = |at| self.text.offset_utf16_to_offset(base.saturating_add(at));
            let place = |at| place(at).min(end);
            self.selection = (place(selected.start)..place(selected.end)).into();
        }
    }

    pub fn type_text(&mut self, text: &str) {
        let range = self.selection.range();
        if text.len() != 1 || !self.language.code() {
            let group = if text.chars().count() == 1 {
                Group::Typing
            } else {
                Group::Single
            };
            return self.edit(range, text, group);
        }
        let c = text.as_bytes()[0] as char;
        let next = self.text.char_at(range.end);
        if range.is_empty() && next == Some(c) && self.closers.contains(&range.end) {
            self.closers.retain(|p| *p != range.end);
            self.move_to(range.end + 1, false);
            return;
        }
        if let Some(close) = matching(c) {
            let quotes = c == close;
            let before = self.text.chars_at(range.start).reversed().next();
            let pair = next.is_none_or(|n| n.is_whitespace() || ",;:)]}".contains(n))
                && !(quotes && before.is_some_and(|p| p.is_alphanumeric() || p == '\\'));
            if !range.is_empty() || pair {
                let selected = self.selected();
                let old = self.selection;
                let end = range.end + 1;
                self.replace(range, &format!("{c}{selected}{close}"));
                self.selection = Selection {
                    anchor: old.anchor + 1,
                    head: old.head + 1,
                };
                self.closers.push(end);
                return;
            }
        }
        if range.is_empty() && ")]}".contains(c) {
            let row = self.row(range.start);
            let start = self.text.line_start_offset(row);
            let indent = self.text.slice(start..range.start).to_string();
            if indent.trim().is_empty() {
                if let Some(&pos) = self.closers.iter().find(|&&pos| {
                    self.text.char_at(pos) == Some(c)
                        && self.row(pos) == row + 1
                        && self
                            .text
                            .slice(range.start..pos)
                            .chars()
                            .all(char::is_whitespace)
                }) {
                    let close = self
                        .text
                        .slice(self.text.line_start_offset(row + 1)..pos + 1)
                        .to_string();
                    return self.replace(start..pos + 1, &close);
                }
                if indent.ends_with("  ") {
                    return self.replace(range.start - 2..range.end, text);
                }
            }
        }
        self.edit(range, text, Group::Typing);
    }

    pub fn delete(&mut self, right: bool, word: bool) {
        let mut range = self.selection.range();
        if !range.is_empty() {
            return self.replace(range, "");
        }
        if right {
            range.end = self.boundary(range.end, true, word);
        } else {
            let caret = range.start;
            range.start = self.boundary(caret, false, word);
            if self.language.code() && !word {
                if self.closers.contains(&caret)
                    && self.text.char_at(range.start).and_then(matching) == self.text.char_at(caret)
                {
                    return self.replace(range.start..caret + 1, "");
                }
                let start = self.text.line_start_offset(self.row(caret));
                let column = caret - start;
                if column >= 2
                    && column.is_multiple_of(2)
                    && self.text.slice(start..caret).chars().all(|c| c == ' ')
                {
                    range.start = caret - 2;
                }
            }
        }
        self.edit(
            range,
            "",
            if right {
                Group::Delete
            } else {
                Group::Backspace
            },
        );
    }

    pub fn newline(&mut self) {
        let range = self.selection.range();
        let row = self.row(range.start);
        let line = self.line(row);
        let eol = self.eol(row);
        if !self.language.code() {
            return self.replace(range, eol);
        }
        let before = self.text.slice(line.start..range.start).to_string();
        let indent = &before[..before.len() - before.trim_start_matches([' ', '\t']).len()];
        let open = before
            .trim_end()
            .chars()
            .next_back()
            .filter(|c| "{[(".contains(*c));
        let mut insertion = format!("{eol}{indent}");
        if let Some(open) = open {
            insertion.push_str(if indent.ends_with('\t') { "\t" } else { "  " });
            if self.text.char_at(range.end) == matching(open) {
                let head = range.start + insertion.len();
                insertion.push_str(eol);
                insertion.push_str(indent);
                self.replace(range, &insertion);
                self.selection = Selection::at(head);
                return;
            }
        }
        self.replace(range, &insertion);
    }

    pub fn tab(&mut self, reverse: bool) {
        if reverse || !self.selection.empty() {
            self.lines(if reverse {
                LineEdit::Outdent
            } else {
                LineEdit::Indent
            });
        } else {
            let col = self.position(self.selection.head).1 - 1;
            self.replace(
                self.selection.range(),
                if col.is_multiple_of(2) { "  " } else { " " },
            );
        }
    }

    fn block(&self) -> Range<usize> {
        let range = self.selection.range();
        let first = self.row(range.start);
        let mut last = self.row(range.end);
        if last > first && self.text.line_start_offset(last) == range.end {
            last -= 1;
        }
        first..last + 1
    }

    pub fn lines(&mut self, action: LineEdit) {
        let rows = self.block();
        let start = self.text.line_start_offset(rows.start);
        let end = self.line(rows.end - 1).end;
        let original = self.text.slice(start..end).to_string();
        let old = self.selection;
        let mut new = old;
        match action {
            LineEdit::Duplicate => {
                let duplicate = format!("{}{original}", self.eol(rows.end - 1));
                self.replace(end..end, &duplicate);
                new.head += duplicate.len();
                new.anchor += duplicate.len();
            }
            LineEdit::Delete => {
                let after = self.text.line_start_offset(rows.end);
                let from = if after == end && rows.start > 0 {
                    self.line(rows.start - 1).end
                } else {
                    start
                };
                return self.replace(from..after, "");
            }
            LineEdit::MoveUp | LineEdit::MoveDown => {
                let up = matches!(action, LineEdit::MoveUp);
                if (up && rows.start == 0) || (!up && rows.end == self.text.lines_len()) {
                    return;
                }
                let other = self.line(if up { rows.start - 1 } else { rows.end });
                let adjacent = self.text.slice(other.clone()).to_string();
                let eol = self.eol(if up { rows.start - 1 } else { rows.end - 1 });
                let shift = if up {
                    self.replace(other.start..end, &format!("{original}{eol}{adjacent}"));
                    other.start as isize - start as isize
                } else {
                    self.replace(start..other.end, &format!("{adjacent}{eol}{original}"));
                    other.end as isize - end as isize
                };
                let moved = |offset: usize| {
                    if offset > end {
                        self.text
                            .line_start_offset(if up { rows.end - 1 } else { rows.end + 1 })
                    } else {
                        offset.saturating_add_signed(shift)
                    }
                };
                new.head = moved(old.head);
                new.anchor = moved(old.anchor);
            }
            LineEdit::Indent | LineEdit::Outdent | LineEdit::Comment => {
                let uncomment = original
                    .lines()
                    .filter(|s| !s.trim().is_empty())
                    .all(|s| s.trim_start().starts_with("//"))
                    && !original.trim().is_empty();
                let mut replacement = String::new();
                let mut pos = start;
                for line in original.split('\n') {
                    let trim = line.trim_start();
                    let indent = line.len() - trim.len();
                    let (at, remove, insert) = match action {
                        LineEdit::Indent => (0, 0, "  "),
                        LineEdit::Outdent => (
                            0,
                            if line.starts_with('\t') {
                                1
                            } else {
                                line.bytes().take(2).take_while(|&c| c == b' ').count()
                            },
                            "",
                        ),
                        _ if trim.is_empty() && rows.len() > 1 => (0, 0, ""),
                        _ if uncomment => (indent, if trim.starts_with("// ") { 3 } else { 2 }, ""),
                        _ => (indent, 0, "// "),
                    };
                    let adjust = |from: usize, to: &mut usize| {
                        if from >= pos + at && (old.empty() || from != start) {
                            *to += insert.len();
                            *to -= (from - pos - at).min(remove);
                        }
                    };
                    adjust(old.anchor, &mut new.anchor);
                    adjust(old.head, &mut new.head);
                    if pos != start {
                        replacement.push('\n');
                    }
                    replacement.push_str(&line[..at]);
                    replacement.push_str(insert);
                    replacement.push_str(&line[at + remove..]);
                    pos += line.len() + 1;
                }
                if replacement == original {
                    return;
                }
                self.replace(start..end, &replacement);
            }
        }
        self.select(new);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn type_keys(buffer: &mut Buffer, keys: &str) {
        for key in keys.chars() {
            if key == '\n' {
                buffer.newline();
            } else {
                buffer.type_text(&key.to_string());
            }
            assert!(buffer.text.is_char_boundary(buffer.selection.head));
            assert!(buffer.text.is_char_boundary(buffer.selection.anchor));
        }
    }

    #[test]
    fn plain_text_appends_and_keeps_punctuation_and_newlines_literal() {
        let mut b = Buffer::new("First\n", Language::Text);
        type_keys(&mut b, "   (Caption'\n{");
        assert_eq!(b.text.to_string(), "First\n   (Caption'\n{");
        b.horizontal(false, true, false);
        b.type_text("🌧️");
        assert!(b.text.to_string().ends_with("\n🌧️"));
        b.delete(false, false);
        assert!(b.text.to_string().ends_with("'\n"));
        b.undo(false);
        assert!(b.text.to_string().ends_with("\n🌧️"));
    }

    #[test]
    fn graphemes_crlf_selection_and_history_round_trip() {
        let mut b = Buffer::new("João 👩🏽‍💻\r\ncafe\u{301}", Language::Text);
        b.horizontal(false, true, false);
        assert_eq!(b.selected(), "e\u{301}");
        let backward = b.selection;
        b.replace(b.selection.range(), "é");
        b.undo(false);
        assert_eq!(b.selection, backward);
        b.undo(true);
        assert!(b.text.to_string().ends_with("café"));
        b.move_to(b.text.line_start_offset(1), false);
        b.horizontal(false, true, false);
        assert_eq!(b.selected(), "\r\n");
        b.horizontal(false, true, false);
        assert_eq!(b.selected(), "👩🏽‍💻\r\n");
        b.delete(false, false);
        assert_eq!(b.text.to_string(), "João café");
        b.horizontal(false, false, true);
        assert_eq!(b.selection, Selection::at(0));
        b.horizontal(true, true, true);
        assert_eq!(b.selected(), "João");
    }

    #[test]
    fn navigating_breaks_undo_groups_and_new_input_invalidates_redo() {
        let mut b = Buffer::new("", Language::Text);
        type_keys(&mut b, "frame");
        b.move_to(0, false);
        type_keys(&mut b, "Key ");
        b.undo(false);
        assert_eq!(b.text.to_string(), "frame");
        b.undo(false);
        assert!(!b.dirty());
        b.undo(true);
        assert_eq!(b.selection, Selection::at(0));
        type_keys(&mut b, "First ");
        b.undo(true);
        assert_eq!(b.text.to_string(), "First frame");
    }

    #[test]
    fn undo_and_redo_keep_generated_closing_delimiters() {
        let mut js = Buffer::new("", Language::JavaScript);
        type_keys(&mut js, "vector(2");
        js.undo(false);
        type_keys(&mut js, "3)");
        assert_eq!(js.text.to_string(), "vector(3)");
        assert_eq!(js.selection.head, js.text.len());

        let mut json = Buffer::new("", Language::Json);
        json.type_text("[");
        json.undo(false);
        json.undo(true);
        json.delete(false, false);
        assert!(!json.dirty());
    }

    #[test]
    fn paired_delimiters_and_indentation_put_the_caret_inside_a_block() {
        let mut b = Buffer::new("", Language::JavaScript);
        type_keys(&mut b, "export default class {\ntitle = \"A\";");
        assert_eq!(
            b.text.to_string(),
            "export default class {\n  title = \"A\";\n}"
        );
        assert_eq!(
            b.selection.head,
            "export default class {\n  title = \"A\";".len()
        );
        b.newline();
        b.delete(false, false);
        assert_eq!(
            b.text.to_string(),
            "export default class {\n  title = \"A\";\n\n}"
        );
        b.type_text("[");
        b.delete(false, false);
        assert!(!b.text.to_string().contains(']'));
        b.move_to(b.text.len() - 1, false);
        b.type_text("}");
        assert!(!b.text.to_string().ends_with("}}"));
        let mut json = Buffer::new("", Language::Json);
        type_keys(&mut json, "{\n\"color\": [1, 2, 3]");
        assert_eq!(json.text.to_string(), "{\n  \"color\": [1, 2, 3]\n}");
    }

    #[test]
    fn typing_a_complete_nested_module_consumes_generated_closing_lines() {
        let mut b = Buffer::new("", Language::JavaScript);
        type_keys(
            &mut b,
            r#"export default class {
static meta = { name: "Scene" };
};"#,
        );
        assert_eq!(
            b.text.to_string(),
            r#"export default class {
  static meta = { name: "Scene" };
};"#
        );
        assert_eq!(b.selection.head, b.text.len());
    }

    #[test]
    fn block_commands_exclude_a_selection_ending_at_the_next_line_start() {
        let mut b = Buffer::new("α\n  two\nthree", Language::JavaScript);
        let selection = Selection {
            anchor: "α\n  two\n".len(),
            head: 0,
        };
        b.select(selection);
        b.tab(false);
        assert_eq!(b.text.to_string(), "  α\n    two\nthree");
        assert_eq!(b.selected(), "  α\n    two\n");
        assert!(b.selection.head < b.selection.anchor);
        b.tab(true);
        assert!(!b.dirty());
        assert_eq!(b.selection, selection);
        b.lines(LineEdit::Comment);
        assert_eq!(b.text.to_string(), "// α\n  // two\nthree");
        b.lines(LineEdit::Comment);
        assert!(!b.dirty());
        b.undo(false);
        assert_eq!(b.text.to_string(), "// α\n  // two\nthree");
        b.undo(false);
        assert!(!b.dirty());
        assert_eq!(b.selection, selection);
    }

    #[test]
    fn go_to_and_the_status_line_agree_on_user_visible_columns() {
        let b = Buffer::new("αβ\n👩🏽‍💻e\u{301}日本語\r\nlast", Language::Text);
        for (col, next) in [(1, '👩'), (2, 'e'), (3, '日'), (4, '本'), (5, '語')] {
            let offset = b.go_to(&format!("2:{col}")).unwrap();
            assert_eq!(b.text.char_at(offset), Some(next));
            assert_eq!(b.position(offset), (2, col));
        }
        assert_eq!(b.go_to("2:50"), Some(b.line(1).end));
        assert_eq!(b.go_to(" 3 "), Some(b.line(2).start));
        for query in ["", "0", "2:0", "4", "-1", "2:word"] {
            assert_eq!(b.go_to(query), None);
        }
    }

    #[test]
    fn source_selects_identifiers_and_individual_array_items_but_prose_keeps_words() {
        let mut b = Buffer::new("obj.$unit_2 = [10,22,30]", Language::JavaScript);
        b.select(b.word(6));
        assert_eq!(b.selected(), "$unit_2");
        b.select(b.word(19));
        assert_eq!(b.selected(), "22");
        b.move_to(0, false);
        b.horizontal(true, true, true);
        assert_eq!(b.selected(), "obj");
        b.move_to("obj.$unit_2".len(), false);
        b.horizontal(false, true, true);
        assert_eq!(b.selected(), "$unit_2");
        let mut b = Buffer::new("We'll see.", Language::Text);
        b.select(b.word(3));
        assert_eq!(b.selected(), "We'll");
    }

    #[test]
    fn comment_and_outdent_respect_multibyte_whitespace() {
        let mut b = Buffer::new("\u{2003}// 世界\n  // title", Language::JavaScript);
        b.select(0..b.text.len());
        b.lines(LineEdit::Comment);
        assert_eq!(b.selected(), "\u{2003}世界\n  title");
        b.lines(LineEdit::Comment);
        assert!(!b.dirty());
        b.lines(LineEdit::Outdent);
        assert_eq!(b.selected(), "\u{2003}// 世界\n// title");
    }

    #[test]
    fn line_edits_keep_crlf_and_include_the_correct_break_when_moved() {
        let mut b = Buffer::new("first\r\n\r\n東京\r\nlast", Language::JavaScript);
        b.select(b.line_with_break(2));
        b.lines(LineEdit::Duplicate);
        assert_eq!(b.text.to_string(), "first\r\n\r\n東京\r\n東京\r\nlast");
        assert_eq!(b.selected(), "東京\r\n");
        b.lines(LineEdit::MoveDown);
        assert_eq!(b.text.to_string(), "first\r\n\r\n東京\r\nlast\r\n東京");
        assert_eq!(b.selected(), "東京");
        b.move_to(b.text.len(), false);
        b.newline();
        assert!(b.text.to_string().ends_with("東京\r\n"));
        b.select(0..b.text.len());
        b.lines(LineEdit::Comment);
        b.lines(LineEdit::Comment);
        assert_eq!(b.text.to_string(), "first\r\n\r\n東京\r\nlast\r\n東京\r\n");
    }

    #[test]
    fn line_clipboard_preserves_the_column_and_normal_paste_replaces_the_selection() {
        let mut b = Buffer::new("ab\ncdef", Language::JavaScript);
        b.move_to(5, false);
        b.paste("ab\n", true);
        assert_eq!(b.text.to_string(), "ab\nab\ncdef");
        assert_eq!(b.position(b.selection.head), (3, 3));
        b.undo(false);
        assert!(!b.dirty());
        b.select(3..7);
        b.paste("X", true);
        assert_eq!(b.text.to_string(), "ab\nX");
        b.lines(LineEdit::Delete);
        b.paste("X", true);
        assert_eq!(b.text.to_string(), "ab\nX");
        let mut prose = Buffer::new("Title ", Language::Text);
        prose.paste("ab\n", true);
        assert_eq!(prose.text.to_string(), "Title ab\n");
    }

    #[test]
    fn moving_duplicating_and_deleting_lines_preserve_text_and_caret() {
        let mut b = Buffer::new("α\nbeta\nγ", Language::JavaScript);
        b.move_to("α\nbe".len(), false);
        b.lines(LineEdit::MoveUp);
        assert_eq!(b.text.to_string(), "beta\nα\nγ");
        assert_eq!(b.selection.head, 2);
        b.lines(LineEdit::MoveDown);
        assert!(!b.dirty());
        b.lines(LineEdit::Duplicate);
        assert_eq!(b.text.to_string(), "α\nbeta\nbeta\nγ");
        assert_eq!(b.selection.head, "α\nbeta\nbe".len());
        b.lines(LineEdit::Delete);
        assert!(!b.dirty());
        b.lines(LineEdit::Delete);
        assert_eq!(b.text.to_string(), "α\nbeta");
        b.undo(false);
        assert!(!b.dirty());
    }

    #[test]
    fn a_composition_is_one_undo_even_when_it_replaces_a_selection() {
        let mut b = Buffer::new("a placeholder", Language::Text);
        b.select(2..b.text.len());
        b.mark(None, "", None);
        assert_eq!(b.selected(), "placeholder");
        b.mark(None, "に", None);
        b.mark(None, "日本", Some(1..2));
        assert_eq!(b.selected(), "本");
        b.write(None, "日本語");
        assert_eq!(b.text.to_string(), "a 日本語");
        b.undo(false);
        assert!(!b.dirty());
        assert_eq!(b.selected(), "placeholder");
    }
}
