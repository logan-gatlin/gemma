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

pub(in crate::editor) struct Caption {
    pub lines: Vec<String>,
    pub size: f32,
    pub clipped: bool,
}

pub(in crate::editor) fn caption(
    text: &str,
    [full, small]: [f32; 2],
    [single, top, bottom]: [f32; 3],
    measure: impl Fn(&str, f32) -> f32,
) -> Caption {
    for size in [full, small] {
        if measure(text, size) <= single {
            return Caption {
                lines: vec![text.into()],
                size,
                clipped: false,
            };
        }
    }
    let width = |line: &str| px(measure(line, small));
    let breaks = text.match_indices(char::is_whitespace).map(|(at, _)| at);
    let split = breaks
        .take_while(|&at| width(&text[..at]) <= px(top))
        .last();
    let mut lines = Vec::new();
    let (last, room) = match split {
        Some(at) => {
            lines.push(text[..at].trim_end().to_owned());
            (text[at..].trim_start(), bottom)
        }
        None => (text, single),
    };
    let clipped = width(last) > px(room);
    lines.push(if clipped {
        ellipsize(last, px(room), width)
    } else {
        last.into()
    });
    Caption {
        lines,
        size: small,
        clipped,
    }
}
