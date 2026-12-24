use super::*;
use crate::editor::{
    catalog::IN_USE,
    stash::{
        Fit, Goal,
        nodes::{self, Own, Twins},
    },
    view::menu,
};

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
    Thing(Thing),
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
    Wear(String, Arc<Saved>),
    Save(Vec<String>),
    Browse(String),
    Edit(String),
    Put(String),
    Take(String),
    Rename(Thing),
    Folder(PathBuf),
    Remove(Thing),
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

    pub(in crate::editor::view) fn open_thing_menu(
        &mut self,
        thing: Thing,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_choices(Whose::Thing(thing), at, window, cx);
    }

    fn open_choices(&mut self, whose: Whose, at: Pos, window: &mut Window, cx: &mut Context<Self>) {
        self.drop_all();
        let choices = Choices {
            whose: Some(whose),
            ..Choices::default()
        };
        self.open_popup(at, Face::Choices(choices));
        self.focus.focus(window, cx);
        self.rescan_stash(cx);
        cx.notify();
    }

    fn lines(&self, choices: &Choices) -> Vec<Line> {
        match &choices.whose {
            Some(Whose::Cards { cards, pointed }) => self.card_lines(cards, pointed.as_ref()),
            Some(Whose::Thing(thing)) => self.thing_lines(thing),
            None => vec![],
        }
    }

    fn thing_lines(&self, thing: &Thing) -> Vec<Line> {
        let Some((_, path)) = self.named_thing(thing) else {
            return vec![];
        };
        let mut lines = vec![];
        let used = self.used_here(thing);
        if let Thing::Node(kind) = thing {
            lines.push(Choice::new(Item::Edit(kind.clone()), "Edit code", true).into());
            lines.extend(self.bond_lines(kind).into_iter().skip(1));
            lines.push(Line::Rule);
        }
        let remove = Choice {
            trouble: used.then(|| IN_USE.into()),
            ..Choice::new(Item::Remove(thing.clone()), "Delete", !used)
        };
        lines.extend([
            Choice::new(Item::Rename(thing.clone()), "Rename…", true).into(),
            Choice::new(Item::Folder(path), "Show its folder", true).into(),
            remove.into(),
        ]);
        lines
    }

    fn bond_lines(&self, kind: &str) -> Vec<Line> {
        let own = self.worker.library.get(kind);
        let Some(own) = own.filter(|own| own.listed && !own.stem.contains('#')) else {
            return vec![];
        };
        let twin = Twins::of(&self.worker.library).of_kind(own);
        let put = Choice::new(Item::Put(kind.to_owned()), "Put in library", true);
        match twin {
            None => vec![
                Line::Title(format!("{} is only in this project", own.metadata.name)),
                put.into(),
            ],
            Some(twin) if twin.same => vec![],
            Some(_) => vec![
                Line::Title(format!("The library has another {}", own.metadata.name)),
                put.into(),
                Choice::new(Item::Take(kind.to_owned()), "Take from library", true).into(),
            ],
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
            let all = self.stash.list.iter();
            for saved in all.filter(|saved| kinds.home(saved) == Some(kind)) {
                if !found {
                    let title = match cards.len() {
                        1 => "Variants".into(),
                        _ => format!("Variants of {}", saved.node.as_deref().unwrap_or_default()),
                    };
                    lines.extend([Line::Rule, Line::Title(title)]);
                    found = true;
                }
                let trouble = kinds.trouble(saved);
                let item = Item::Wear(id.clone(), saved.clone());
                let choice = Choice::new(item, &*saved.name, trouble.is_none());
                lines.push(Line::Choice(Choice {
                    side: (saved.guests > 0).then(|| format!("+{}", saved.guests)),
                    trouble,
                    ..choice
                }));
            }
        }
        if !lines.is_empty() {
            lines.push(Line::Rule);
        }
        let able = !self.mains(&cards).is_empty();
        let text = match nodes.is_empty() && cards.len() == 1 {
            true => "Save group…",
            false => "Save as variant…",
        };
        lines.push(Choice::new(Item::Save(cards), text, able).into());
        if let Some((_, kind)) = one.filter(|_| found) {
            lines.push(Choice::new(Item::Browse(kind.to_owned()), "Show in library", true).into());
        }
        if let Some((_, kind)) = one {
            lines.push(Choice::new(Item::Edit(kind.to_owned()), "Edit code", true).into());
        }
        let bond = one.map(|(_, kind)| self.bond_lines(kind));
        if let Some(bond) = bond.filter(|bond| !bond.is_empty()) {
            lines.push(Line::Rule);
            lines.extend(bond);
        }
        lines
    }

    fn choices(&mut self) -> Option<&mut Choices> {
        match &mut self.stash.popup.as_mut()?.face {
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
        }) = &self.stash.popup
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
        let Some(at) = self.stash.popup.as_ref().map(|popup| popup.at) else {
            return;
        };
        self.shut_popup(window, cx);
        match item {
            Item::Factory(nodes) => {
                for id in &nodes {
                    self.stash.worn.remove(id);
                }
                self.worker.queue(Edit::Reset(nodes));
            }
            Item::Wear(id, saved) => {
                let goal = Goal::Apply(id);
                self.worker.queue(Edit::Fit(Box::new(Fit { saved, goal })));
            }
            Item::Save(cards) => self.name_saved(cards, at, window, cx),
            Item::Browse(kind) => self.browse_variants(kind, window, cx),
            Item::Edit(kind) => self.edit_node(&kind, window, cx),
            Item::Put(kind) => self.put_in_library(&kind, at, cx),
            Item::Take(kind) => self.take_from_library(&kind, at, cx),
            Item::Rename(thing) => self.rename_thing(thing, at, window, cx),
            Item::Folder(path) => cx.reveal_path(&path),
            Item::Remove(thing) => self.throw_away(thing, at, cx),
        }
    }

    fn put_in_library(&mut self, kind: &str, at: Pos, cx: &mut Context<Self>) {
        let project = self.worker.snapshot.project.clone();
        let kind = self.worker.library.get(kind);
        let own = kind.and_then(|kind| Own::of(kind, &project));
        let Some((own, folder)) = own.zip(folder(&project.root)) else {
            return;
        };
        let done = format!("{} is in the library now, for every project.", own.name);
        let work = move || {
            own.check(&project).map_err(io::Error::other)?;
            own.put(&folder)
        };
        self.do_with_library(work, done, at, cx);
    }

    fn take_from_library(&mut self, kind: &str, at: Pos, cx: &mut Context<Self>) {
        let twin = self.worker.library.get(kind);
        let twin = twin.and_then(|kind| Twins::of(&self.worker.library).of_kind(kind));
        let own = twin.map(|twin| Thing::Node(twin.key.to_owned()));
        let files = own.and_then(|own| {
            let here = Thing::Node(kind.to_owned());
            Some((self.named_thing(&own)?, self.named_thing(&here)?))
        });
        let Some(((name, from), (_, to))) = files else {
            return;
        };
        let done = format!("This project has the {name} of the library now.");
        self.do_with_library(move || nodes::take(&from, &to), done, at, cx);
    }

    pub(super) fn choices_panel(
        &mut self,
        most: Pixels,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        let reveal = std::mem::take(&mut self.choices()?.reveal);
        let Face::Choices(choices) = &self.stash.popup.as_ref()?.face else {
            return None;
        };
        let lines = self.lines(choices);
        let worn = lines.iter().filter_map(|line| match line {
            Line::Choice(Choice {
                item: Item::Wear(_, saved),
                ..
            }) => Some(saved.clone()),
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
            Item::Wear(_, saved) => {
                let photo = self.photo(saved, PHOTO.map(px));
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
