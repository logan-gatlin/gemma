use super::*;
use crate::editor::{
    variants::{Fit, Goal},
    view::menu,
};
use std::path::PathBuf;

const PHOTO: gpui::Size<f32> = gpui::Size {
    width: 40.,
    height: 25.,
};

#[derive(Clone)]
enum Whose {
    Cards {
        cards: Vec<String>,
        pointed: Option<String>,
    },
    Variant(Arc<Variant>),
}

#[derive(Default)]
pub(super) struct Choices {
    whose: Option<Whose>,
    mark: Option<usize>,
    reveal: bool,
    scroll: ScrollHandle,
}

#[derive(Clone)]
enum Item {
    Factory(Vec<String>),
    Wear(String, Arc<Variant>),
    Save(Vec<String>),
    Browse(String),
    Rename(Arc<Variant>),
    Folder(PathBuf),
    Remove(Arc<Variant>),
}

struct Choice {
    item: Item,
    text: String,
    side: Option<String>,
    trouble: Option<String>,
    able: bool,
}

enum Line {
    Rule,
    Title(String),
    Choice(Choice),
}

impl From<Choice> for Line {
    fn from(choice: Choice) -> Self {
        Self::Choice(choice)
    }
}

impl Choice {
    fn new(item: Item, text: impl Into<String>, able: bool) -> Self {
        Self {
            item,
            text: text.into(),
            side: None,
            trouble: None,
            able,
        }
    }
}

impl Editor {
    pub(in crate::editor) fn open_card_menu(
        &mut self,
        id: &str,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_panel(id) || self.film.is_some() {
            return;
        }
        if !self.selected.contains(id) {
            self.select_card(id, false);
        }
        self.selected_wire = None;
        let whose = Whose::Cards {
            cards: self.groupable(),
            pointed: Some(id.to_owned()),
        };
        self.open_choices(whose, at, window, cx);
    }

    pub(in crate::editor::view) fn open_selection_menu(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let cards = self.groupable();
        let Some(extent) = self.extent(cards.iter().map(String::as_str)) else {
            return false;
        };
        let corner = self.camera.project(extent.origin) + pos(24., 24.);
        let view = window.viewport_size();
        let corner = corner.clamp(&Pos::default(), &point(view.width, view.height));
        let whose = Whose::Cards {
            pointed: cards.first().filter(|_| cards.len() == 1).cloned(),
            cards,
        };
        self.open_choices(whose, corner, window, cx);
        true
    }

    pub(in crate::editor::view) fn open_variant_menu(
        &mut self,
        variant: Arc<Variant>,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_choices(Whose::Variant(variant), at, window, cx);
    }

    fn open_choices(&mut self, whose: Whose, at: Pos, window: &mut Window, cx: &mut Context<Self>) {
        self.drop_all();
        let choices = Choices {
            whose: Some(whose),
            ..Choices::default()
        };
        self.open_popup(at, Face::Choices(choices));
        self.focus.focus(window);
        self.rescan_variants(cx);
        cx.notify();
    }

    fn lines(&self, choices: &Choices) -> Vec<Line> {
        match &choices.whose {
            Some(Whose::Cards { cards, pointed }) => self.card_lines(cards, pointed.as_ref()),
            Some(Whose::Variant(variant)) => vec![
                Choice::new(Item::Rename(variant.clone()), "Rename…", true).into(),
                Choice::new(Item::Folder(variant.path.clone()), "Show its folder", true).into(),
                Choice::new(Item::Remove(variant.clone()), "Delete…", true).into(),
            ],
            None => vec![],
        }
    }

    fn card_lines(&self, cards: &[String], pointed: Option<&String>) -> Vec<Line> {
        let cards = cards.iter().filter(|id| self.place_of(id).is_some());
        let cards: Vec<_> = cards.cloned().collect();
        let nodes = cards.iter().filter(|id| self.definition(id).is_some());
        let nodes: Vec<_> = nodes.cloned().collect();
        let mut lines = vec![];
        if !nodes.is_empty() {
            let graph = &self.worker.snapshot.graph;
            let mut own = graph.nodes.iter().filter(|node| nodes.contains(&node.id));
            let set = own.any(|node| {
                !node.config.is_empty()
                    || !node.pinned_inputs.is_empty()
                    || !node.input_groups.is_empty()
            });
            let text = match nodes.len() {
                1 => "Factory settings".into(),
                n => format!("Factory settings for {n} nodes"),
            };
            lines.push(Choice::new(Item::Factory(nodes.clone()), text, set).into());
        }
        let one = pointed.filter(|id| nodes.contains(id));
        let one = one.and_then(|id| Some((id, self.node_kind(id)?)));
        let mut found = false;
        if let Some((id, kind)) = one {
            let kinds = self.kinds();
            let all = self.variants.list.iter();
            for variant in all.filter(|variant| kinds.home(variant) == Some(kind)) {
                if !found {
                    let title = match cards.len() {
                        1 => "Variants".into(),
                        _ => format!("Variants of {}", variant.node),
                    };
                    lines.extend([Line::Rule, Line::Title(title)]);
                    found = true;
                }
                let trouble = kinds.trouble(variant);
                let item = Item::Wear(id.clone(), variant.clone());
                let choice = Choice::new(item, &*variant.name, trouble.is_none());
                lines.push(Line::Choice(Choice {
                    side: (variant.guests > 0).then(|| format!("+{}", variant.guests)),
                    trouble,
                    ..choice
                }));
            }
        }
        if !lines.is_empty() {
            lines.push(Line::Rule);
        }
        let able = !self.mains(&cards).is_empty();
        lines.push(Choice::new(Item::Save(cards), "Save as variant…", able).into());
        if let Some((_, kind)) = one.filter(|_| found) {
            lines.push(Choice::new(Item::Browse(kind.to_owned()), "Show in library", true).into());
        }
        lines
    }

    fn choices(&mut self) -> Option<&mut Choices> {
        match &mut self.variants.popup.as_mut()?.face {
            Face::Choices(choices) => Some(choices),
            _ => None,
        }
    }

    pub(super) fn choices_key(
        &mut self,
        key: &str,
        first: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(Popup {
            face: Face::Choices(choices),
            ..
        }) = &self.variants.popup
        else {
            return;
        };
        let lines = self.lines(choices);
        let all: Vec<_> = lines
            .into_iter()
            .filter_map(|line| match line {
                Line::Choice(choice) => Some(choice),
                _ => None,
            })
            .collect();
        let mark = choices.mark;
        match key {
            "up" | "down" => {
                let order: Vec<_> = (0..all.len()).map(|i| vec![i]).collect();
                let mark = menu::next(&order, mark, key, |i| all[i].able, |_| true);
                if let Some(choices) = self.choices() {
                    choices.mark = mark;
                    choices.reveal = true;
                }
            }
            "enter" | "return" | "space" if first => {
                if let Some(choice) = mark.and_then(|at| all.into_iter().nth(at)) {
                    self.take_choice(choice.item, choice.able, window, cx);
                }
            }
            "f10" | "menu" if first => self.shut_popup(window, cx),
            _ => {}
        }
    }

    fn take_choice(&mut self, item: Item, able: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !able {
            return;
        }
        let Some(at) = self.variants.popup.as_ref().map(|popup| popup.at) else {
            return;
        };
        self.shut_popup(window, cx);
        match item {
            Item::Factory(nodes) => {
                for id in &nodes {
                    self.variants.worn.remove(id);
                }
                self.worker.queue(Edit::Reset(nodes));
            }
            Item::Wear(id, variant) => {
                let goal = Goal::Apply(id);
                self.worker
                    .queue(Edit::Fit(Box::new(Fit { variant, goal })));
            }
            Item::Save(cards) => self.name_variant(cards, at, window, cx),
            Item::Browse(kind) => self.browse_variants(kind, window, cx),
            Item::Rename(variant) => self.rename_variant(variant, at, window, cx),
            Item::Folder(path) => cx.reveal_path(&path),
            Item::Remove(variant) => self.remove_variant(variant, at, window, cx),
        }
    }

    pub(super) fn choices_panel(
        &mut self,
        most: Pixels,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        let reveal = std::mem::take(&mut self.choices()?.reveal);
        let Face::Choices(choices) = &self.variants.popup.as_ref()?.face else {
            return None;
        };
        let lines = self.lines(choices);
        let worn = lines.iter().filter_map(|line| match line {
            Line::Choice(Choice {
                item: Item::Wear(_, variant),
                ..
            }) => Some(variant.clone()),
            _ => None,
        });
        let worn: Vec<_> = worn.collect();
        let mut at = 0;
        let mut rows = vec![];
        for (row, line) in lines.into_iter().enumerate() {
            rows.push(match line {
                Line::Rule => menu::line(),
                Line::Title(text) => muted(text)
                    .flex_none()
                    .px(px(9.))
                    .pb(px(4.))
                    .text_size(px(12.)),
                Line::Choice(choice) => {
                    let marked = choices.mark == Some(at);
                    if marked && reveal {
                        choices.scroll.scroll_to_item(row);
                    }
                    let part = self.choice(choice, at, marked, cx);
                    at += 1;
                    part
                }
            });
        }
        let panel = popup_panel()
            .id("choices")
            .w(px(WIDTH))
            .max_h(most)
            .overflow_y_scroll()
            .track_scroll(&choices.scroll)
            .children(rows)
            .into_any_element();
        self.develop_photos(&worn, self.photo_room(window), cx);
        Some(panel)
    }

    fn choice(&self, choice: Choice, at: usize, marked: bool, cx: &mut Context<Self>) -> Div {
        let Choice {
            item,
            text,
            side,
            trouble,
            able,
        } = choice;
        let ink = |s: Div| s.when(!able, |s| s.text_color(rgb(DIM)));
        let photo = match &item {
            Item::Wear(_, variant) => {
                let photo = self.photo(variant, PHOTO.map(px));
                Some(photo.rounded(px(3.)).when(!able, |s| s.opacity(0.4)))
            }
            _ => None,
        };
        let words = column()
            .flex_1()
            .min_w_0()
            .child(ink(one_line(div())).child(text))
            .children(trouble.map(|trouble| muted(trouble).text_size(px(12.))));
        row()
            .flex_none()
            .min_h(px(LINE))
            .px(px(if photo.is_some() { 5. } else { 9. }))
            .py(px(3.))
            .gap(px(10.))
            .rounded(px(6.))
            .when(able && marked, |s| s.bg(rgb(LIT)))
            .when(able, |s| s.cursor_pointer())
            .children(photo)
            .child(words)
            .children(side.map(|side| ink(muted(side)).flex_none().pr(px(4.))))
            .on_mouse_move(cx.listener(move |this, _, _, cx| {
                let mark = able.then_some(at);
                if let Some(choices) = this.choices()
                    && choices.mark != mark
                {
                    choices.mark = mark;
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.take_choice(item.clone(), able, window, cx);
                    cx.notify();
                }),
            )
    }
}
