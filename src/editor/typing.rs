use super::buffer::Buffer;
use gpui::{App, Bounds, Context, Entity, InputHandler, Pixels, Point, UTF16Selection, Window};
use std::ops::Range;

pub(super) trait Typist: Sized + 'static {
    fn page(&mut self) -> Option<&mut Buffer>;
    fn enter(&mut self, text: &str, put: impl FnOnce(&mut Buffer, &str), cx: &mut Context<Self>);
    fn caret(&mut self, range: Range<usize>) -> Option<Bounds<Pixels>>;
    fn index(&mut self, at: Point<Pixels>) -> Option<usize>;
}

pub(super) struct Typing<T>(pub Entity<T>);

impl<T: Typist> Typing<T> {
    fn read<R>(&self, cx: &mut App, read: impl FnOnce(&Buffer) -> Option<R>) -> Option<R> {
        self.0.update(cx, |typist, _| read(typist.page()?))
    }
}

impl<T: Typist> InputHandler for Typing<T> {
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        cx: &mut App,
    ) -> Option<UTF16Selection> {
        self.read(cx, |page| {
            let selection = page.selection;
            Some(UTF16Selection {
                range: page.utf16(selection.range()),
                reversed: selection.anchor > selection.head,
            })
        })
    }

    fn marked_text_range(&mut self, _: &mut Window, cx: &mut App) -> Option<Range<usize>> {
        self.read(cx, |page| Some(page.utf16(page.marked.clone()?)))
    }

    fn text_for_range(
        &mut self,
        range: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        cx: &mut App,
    ) -> Option<String> {
        self.read(cx, |page| {
            let range = page.bytes(range);
            *actual = Some(page.utf16(range.clone()));
            Some(page.text.slice(range).to_string())
        })
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut App,
    ) {
        self.0.update(cx, |typist, cx| {
            typist.enter(text, |page, text| page.write(range, text), cx);
        });
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut App,
    ) {
        self.0.update(cx, |typist, cx| {
            typist.enter(text, |page, text| page.mark(range, text, selected), cx);
        });
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut App) {
        self.0.update(cx, |typist, cx| {
            if let Some(page) = typist.page() {
                page.marked = None;
            }
            cx.notify();
        });
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        _: &mut Window,
        cx: &mut App,
    ) -> Option<Bounds<Pixels>> {
        self.0.update(cx, |typist, _| {
            let range = typist.page()?.bytes(range);
            typist.caret(range)
        })
    }

    fn character_index_for_point(
        &mut self,
        at: Point<Pixels>,
        _: &mut Window,
        cx: &mut App,
    ) -> Option<usize> {
        self.0.update(cx, |typist, _| {
            let index = typist.index(at)?;
            Some(typist.page()?.utf16(index..index).start)
        })
    }

    fn prefers_ime_for_printable_keys(&mut self, _: &mut Window, _: &mut App) -> bool {
        true
    }
}
