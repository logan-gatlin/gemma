use super::*;
use gpui::{EntityInputHandler, UTF16Selection};

impl Draft {
    fn utf16(&self, range: Range<usize>) -> Range<usize> {
        let to_utf16 = |i| self.buffer.text.offset_to_offset_utf16(i);
        to_utf16(range.start)..to_utf16(range.end)
    }

    fn bytes(&self, range: Range<usize>) -> Range<usize> {
        let to_byte = |i| self.buffer.text.offset_utf16_to_offset(i);
        to_byte(range.start)..to_byte(range.end)
    }

    fn replacement(&self, range: Option<Range<usize>>) -> Range<usize> {
        range
            .map(|r| self.bytes(r))
            .or_else(|| self.marked.clone())
            .unwrap_or_else(|| self.buffer.selection.range())
    }
}

impl EntityInputHandler for Draft {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.bytes(range);
        *actual = Some(self.utf16(range.clone()));
        Some(self.buffer.text.slice(range).to_string())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let selection = self.buffer.selection;
        Some(UTF16Selection {
            range: self.utf16(selection.range()),
            reversed: selection.anchor > selection.head,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.clone().map(|r| self.utf16(r))
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.can_edit() || !self.writable() {
            return;
        }
        if self.marked.is_some() {
            self.buffer.compose(self.replacement(range), text, true);
            self.marked = None;
        } else if let Some(range) = range {
            self.buffer.replace(self.bytes(range), text);
        } else {
            self.buffer.type_text(text);
        }
        self.changed(cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.can_edit() || !self.writable() {
            return;
        }
        let range = self.replacement(range);
        let start = range.start;
        self.buffer.compose(range, text, false);
        self.marked = (!text.is_empty()).then_some(start..start + text.len());
        if let Some(selection) = selected {
            let base = self.buffer.text.offset_to_offset_utf16(start);
            let offset = |i: usize| {
                self.buffer
                    .text
                    .offset_utf16_to_offset(base.saturating_add(i))
                    .min(start + text.len())
            };
            self.buffer.selection = (offset(selection.start)..offset(selection.end)).into();
        }
        self.changed(cx);
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        self.surface.caret_bounds(&self.buffer, self.bytes(range))
    }

    fn character_index_for_point(
        &mut self,
        point: Pos,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        if !self.surface.bounds.contains(&point) {
            return None;
        }
        Some(
            self.buffer
                .text
                .offset_to_offset_utf16(self.surface.hit(&self.buffer, point, false)),
        )
    }
}
