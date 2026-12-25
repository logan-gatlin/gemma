use super::*;
use unicode_segmentation::UnicodeSegmentation;

pub(in crate::editor) fn ellipsize(
    text: &str,
    width: Pixels,
    mut measure: impl FnMut(&str) -> Pixels,
) -> String {
    if measure("…") > width {
        return String::new();
    }
    let shown = |end: usize| format!("{}…", text[..end].trim_end());
    let breaks: Vec<_> = text.grapheme_indices(true).map(|(i, _)| i).collect();
    let count = breaks.partition_point(|&i| measure(&shown(i)) <= width);
    let end = breaks.get(count.saturating_sub(1)).copied().unwrap_or(0);
    let words = text.split_word_bound_indices().map(|(i, _)| i);
    let words = words.take_while(|&i| i <= end).last().unwrap_or(0);
    let near = words > 0 && measure(&shown(words)) >= width * 0.75;
    shown(if near { words } else { end })
}

pub(super) fn short_title(
    title: &str,
    room: Pixels,
    width: &dyn Fn(&str, Type) -> Pixels,
) -> Option<String> {
    let advance = |text: &str| width(text, Type::Title);
    (advance(title) > room).then(|| ellipsize(title, room, advance))
}
