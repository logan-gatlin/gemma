use super::{
    inspection::Study,
    palette::{CREASE, FADED, INK, YELLOW},
    wall::Way,
    *,
};
use gpui::{Entity, ScrollStrategy, UniformListScrollHandle, uniform_list};
use gpui_component::{input::InputState, scroll::Scrollbar};
use icu_normalizer::ComposingNormalizer;
use serde_json::Value;
use unicase::UniCase;
use unicode_segmentation::UnicodeSegmentation;

const HEIGHT: f32 = 48.;

struct Card {
    id: String,
    name: String,
    path: String,
    location: String,
    kind: String,
    terms: String,
    fields: Vec<String>,
    settings: gemma::Settings,
}

pub(super) struct Find {
    input: Entity<InputState>,
    cards: Vec<Card>,
    hits: Vec<(usize, String)>,
    cursor: usize,
    scroll: UniformListScrollHandle,
    visited: Option<Instant>,
    pub(super) stale: bool,
}

fn fold(text: &str) -> String {
    if text.is_ascii() {
        return text.to_ascii_lowercase();
    }
    let text = ComposingNormalizer::new_nfc().normalize(text);
    UniCase::new(text.as_ref()).to_folded_case()
}

fn excerpt(text: &str, word: &str) -> Option<String> {
    let mut offset = fold(text).find(word)?;
    if text.graphemes(true).nth(48).is_none() {
        return Some(text.replace(['\r', '\n'], " "));
    }
    if !text.get(..offset).is_some_and(str::is_ascii) {
        offset = text.grapheme_indices(true).find_map(|(i, part)| {
            let size = if part.is_ascii() {
                part.len()
            } else {
                fold(part).len()
            };
            if offset < size {
                return Some(i);
            }
            offset -= size;
            None
        })?;
    }
    let start = text[..offset]
        .grapheme_indices(true)
        .rev()
        .nth(11)
        .map_or(0, |(i, _)| i);
    let mut shown = text[start..].graphemes(true).take(80).collect::<String>();
    if start + shown.len() < text.len() {
        shown.push('…');
    }
    if start > 0 {
        shown.insert(0, '…');
    }
    Some(shown.replace(['\r', '\n'], " "))
}

fn literal(value: &Value, word: &str) -> Option<String> {
    match value {
        Value::String(text) => excerpt(text, word),
        Value::Array(items) => items.iter().find_map(|v| literal(v, word)),
        Value::Object(items) => items.values().find_map(|v| literal(v, word)),
        _ => None,
    }
}

impl Card {
    fn new(editor: &Editor, id: String, path: String) -> Option<Self> {
        let snapshot = &editor.worker.snapshot;
        let spec = snapshot.interfaces.get(&id)?;
        let (name, kind, stem, settings) = match editor.place_of(&id)? {
            Place::Node(node) => {
                let title = editor.worker.title(node);
                let entry = editor.worker.library.get(&node.kind);
                let kind = entry.map_or(title, |kind| &kind.metadata.name);
                let stem = entry.map_or(&node.kind, |kind| &kind.stem);
                let mut saved = node.config.clone();
                if !node.args.is_empty() {
                    saved.extend(node.args.iter().map(|(k, v)| (k.clone(), v.clone())));
                }
                (title, kind, format!("{stem}\n{title}"), saved)
            }
            Place::Group(group) => (
                group.name.as_str(),
                "Group",
                String::new(),
                Default::default(),
            ),
            _ => return None,
        };
        let terms = fold(&format!("{path}\n{kind}\n{stem}"));
        let inputs = spec.inputs.keys().chain(spec.groups.keys());
        let mut fields: Vec<_> = inputs
            .flat_map(|key| [key.clone(), spec.name(true, key)])
            .chain(
                spec.outputs
                    .keys()
                    .flat_map(|key| [key.clone(), spec.name(false, key)]),
            )
            .chain(settings.keys().cloned())
            .collect();
        fields.sort();
        fields.dedup();
        let location = path
            .rsplit_once("  ›  ")
            .map_or("Canvas", |(home, _)| home)
            .to_owned();
        Some(Self {
            location,
            id,
            name: name.into(),
            kind: kind.into(),
            path,
            terms,
            fields,
            settings,
        })
    }

    fn matches(&self, words: &[&str]) -> Option<String> {
        let mut detail = String::new();
        for word in words {
            if self.terms.contains(word) {
                continue;
            }
            detail = self
                .fields
                .iter()
                .find_map(|key| excerpt(key, word))
                .or_else(|| self.settings.values().find_map(|v| literal(v, word)))?;
        }
        Some(detail)
    }
}

impl Find {
    fn refresh(&mut self, editor: &Editor, window: &mut Window, cx: &mut Context<Editor>) {
        self.stale = false;
        self.cards = editor
            .card_paths(false)
            .into_iter()
            .filter_map(|(id, path)| Card::new(editor, id, path))
            .collect();
        self.cards
            .sort_by_cached_key(|card| (fold(&card.path), card.id.clone()));
        self.filter(&self.input.read(cx).value());
        self.input.update(cx, |line, cx| line.focus(window, cx));
    }

    fn filter(&mut self, query: &str) {
        let query = fold(query.trim());
        let words: Vec<_> = query.split_whitespace().collect();
        self.hits = self
            .cards
            .iter()
            .enumerate()
            .filter_map(|(i, card)| Some((i, card.matches(&words)?)))
            .collect();
        if !words.is_empty() {
            self.hits.sort_by_cached_key(|(i, detail)| {
                let card = &self.cards[*i];
                (
                    fold(&card.name) != query,
                    fold(&card.kind) != query,
                    !detail.is_empty(),
                )
            });
        }
        self.cursor = 0;
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
    }

    fn card(&self, index: usize) -> Option<&Card> {
        self.cards.get(self.hits.get(index)?.0)
    }

    fn result(&self, index: usize, cx: &Context<Editor>) -> Div {
        let (at, detail) = &self.hits[index];
        let card = &self.cards[*at];
        let id = card.id.clone();
        let heading = row()
            .gap(px(12.))
            .child(one_line(bold(&card.name, 15.)))
            .when(card.kind != card.name, |s| {
                s.child(
                    one_line(div())
                        .text_color(rgb(FADED))
                        .child(card.kind.clone()),
                )
            })
            .when(!detail.is_empty(), |s| {
                s.child(
                    one_line(div())
                        .flex_1()
                        .min_w(gpui::relative(0.5))
                        .child(detail.clone()),
                )
            });
        column()
            .w_full()
            .h(px(HEIGHT))
            .justify_center()
            .px(px(12.))
            .rounded(px(CONTROL_RADIUS))
            .cursor_pointer()
            .when(self.cursor == index, |s| s.bg(rgb(YELLOW)))
            .hover(|s| s.bg(rgb(CREASE)))
            .child(heading)
            .child(
                one_line(div())
                    .text_size(px(12.))
                    .text_color(rgb(FADED))
                    .child(card.location.clone()),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.visit_match(&id, window, cx);
                }),
            )
    }
}

impl Editor {
    fn find_mut(&mut self) -> Option<&mut Find> {
        match &mut self.inspection.as_mut()?.study {
            Study::Find(find) => Some(find),
            _ => None,
        }
    }

    pub(super) fn find_in_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = cx.new(|cx| line_input(window, cx));
        on_change(&input, window, cx, |this, _, cx| {
            if let Some(find) = this.find_mut() {
                find.filter(&find.input.read(cx).value());
                cx.notify();
            }
        });
        let mut find = Find {
            input,
            cards: vec![],
            hits: vec![],
            cursor: 0,
            scroll: UniformListScrollHandle::new(),
            visited: None,
            stale: false,
        };
        find.refresh(self, window, cx);
        self.inspect(Study::Find(Box::new(find)), cx);
    }

    fn step_find(&mut self, way: Way, _: &mut Context<Self>) {
        let Some(find) = self.find_mut() else { return };
        let last = find.hits.len().saturating_sub(1);
        find.cursor = match way {
            Way::First => 0,
            Way::Last => last,
            Way::Down | Way::On => find.cursor + 1,
            Way::Up | Way::Back => find.cursor.saturating_sub(1),
            Way::PageDown => find.cursor + 6,
            Way::PageUp => find.cursor.saturating_sub(6),
        }
        .min(last);
        find.scroll
            .scroll_to_item(find.cursor, ScrollStrategy::Nearest);
    }

    fn visit_match(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.place_of(id).is_none() || self.card_extent(id).is_none() {
            self.leave_find(window, cx);
            return;
        }
        let Some(find) = self.find_mut() else { return };
        find.visited = Some(Instant::now());
        self.focus.focus(window, cx);
        self.visit_card(id, window.viewport_size(), 74., |_, card, area| {
            Camera::framing(card, area, 1.25)
        });
        self.selected.insert(id.to_owned());
        cx.notify();
    }

    fn leave_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_inspection();
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub(super) fn find_input(&self, root: Div, find: &Find, cx: &Context<Self>) -> Div {
        let root = if find.visited.is_none() {
            wall::keys(root, false, Self::step_find, cx)
        } else {
            root
        };
        root.capture_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
            let Some(find) = this.find_mut() else { return };
            match e.keystroke.key.as_str() {
                "escape" => this.leave_find(window, cx),
                "enter" | "return" if find.visited.is_none() => {
                    if let Some(card) = find.card(find.cursor) {
                        let id = card.id.clone();
                        this.visit_match(&id, window, cx);
                    }
                }
                _ => return,
            }
            cx.stop_propagation();
            window.prevent_default();
        }))
    }

    pub(super) fn show_find(
        &self,
        find: &mut Find,
        overlay: Div,
        view: gpui::Size<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Div, Div) {
        if find.stale {
            find.refresh(self, window, cx);
        }
        let width = (view.width - px(32.)).min(px(560.));
        if let Some(since) = find.visited {
            let mut overlay =
                overlay.on_any_mouse_down(cx.listener(|this, e: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    if matches!(
                        e.button,
                        MouseButton::Navigate(gpui::NavigationDirection::Back)
                    ) {
                        this.leave_find(window, cx);
                    } else {
                        this.inspection = None;
                        cx.notify();
                    }
                }));
            let id = self.selected.iter().next();
            let fade = (1.5 - since.elapsed().as_secs_f32()) * 2.;
            if fade > 0.
                && let Some(card) = id.and_then(|id| self.card_extent(id))
            {
                let bounds = self.seat(card).dilate(px(6.));
                overlay = overlay.child(
                    cards::place(div(), bounds)
                        .rounded(px(14.))
                        .border(px(3.))
                        .border_color(rgb(YELLOW))
                        .opacity(fade.min(1.)),
                );
                cx.on_next_frame(window, |this, _, cx| this.redraw(cx));
            }
            let path = find
                .cards
                .iter()
                .find(|card| Some(&card.id) == id)
                .map(|card| card.path.as_str())
                .unwrap_or_default();
            let bar = slip().max_w(width).p(px(8.)).child(
                row()
                    .gap(px(12.))
                    .child(button("Back", YELLOW, cx, Self::leave_find))
                    .child(one_line(bold(path, 14.)))
                    .child(cross(INK, cx, |this: &mut Self, _, _| {
                        this.inspection = None
                    })),
            );
            return (overlay, bar);
        }
        let overlay = overlay.on_any_mouse_down(cx.listener(|this, _, window, cx| {
            cx.stop_propagation();
            this.leave_find(window, cx);
        }));
        let field = search(
            &find.input,
            "Find in project",
            true,
            |this: &mut Self, window, cx| {
                if let Some(find) = this.find_mut() {
                    find.input.update(cx, |line, cx| {
                        line.set_value("", window, cx);
                        line.focus(window, cx);
                    });
                }
            },
            cx,
        );
        let heading = row()
            .gap(px(12.))
            .child(field)
            .child(bold(find.hits.len().to_string(), 14.).text_color(rgb(FADED)))
            .child(cross(INK, cx, Self::leave_find));
        let slip = slip().w(width).gap(px(10.)).p(px(12.)).child(heading);
        if find.hits.is_empty() {
            return (
                overlay,
                slip.child(
                    div()
                        .px(px(10.))
                        .py(px(12.))
                        .text_color(rgb(FADED))
                        .child("No matches"),
                ),
            );
        }
        let height = (view.height - px(170.))
            .max(px(HEIGHT))
            .min(px(HEIGHT * find.hits.len().min(8) as f32));
        let list = uniform_list(
            "find-results",
            find.hits.len(),
            cx.processor(|this, range: std::ops::Range<usize>, _, cx| {
                let Some(find) = this.find_mut() else {
                    return vec![];
                };
                range
                    .filter(|i| *i < find.hits.len())
                    .map(|i| find.result(i, cx))
                    .collect()
            }),
        )
        .track_scroll(&find.scroll)
        .h(height)
        .w_full();
        let list = div()
            .relative()
            .h(height)
            .child(list)
            .when(find.hits.len() as f32 * HEIGHT > f32::from(height), |s| {
                s.child(Scrollbar::vertical(&find.scroll))
            });
        (overlay, slip.child(list))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_match_keeps_the_original_text_across_accents_and_case_folds() {
        let text = format!("{}Cafe\u{301} Straße 東京", "x".repeat(1_000_000));
        let shown = excerpt(&text, &fold("CAFÉ STRASSE")).unwrap();
        assert!(shown.ends_with("Cafe\u{301} Straße 東京"));
        assert!(shown.starts_with('…'));
        let text = format!("{}Straße!", "e\u{301}".repeat(80));
        let shown = excerpt(&text, "strasse").unwrap();
        assert_eq!(shown, format!("…{}Straße!", "e\u{301}".repeat(12)));
    }
}
