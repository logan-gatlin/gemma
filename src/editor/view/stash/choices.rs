use super::*;
use crate::editor::{
    catalog::IN_USE,
    stash::nodes::{self, Own, Twins},
    view::{
        files::Errand,
        menu::{Choice, Item, Line, paragraphs, title},
    },
};

impl Editor {
    pub(in crate::editor::view) fn thing_lines(&self, thing: &Thing, cx: &gpui::App) -> Vec<Line> {
        let place = match &self.picker {
            Some(Picker::Swap(_)) => "Replace",
            _ => "Place",
        };
        let place = Choice::new(Item::Place(thing.clone()), place);
        let (mut use_it, mut more, mut kept, mut fixed) = (vec![], vec![], None, None);
        match thing {
            Thing::Node(kind) => {
                use_it.push(place.into());
                use_it.push(self.code_choice(kind).into());
                if self.has_variants(kind) {
                    use_it.push(Choice::new(Item::Browse(kind.clone()), "Show variants").into());
                }
                if let Some(own) = self.worker.library.get(kind).filter(|_| self.owns(kind)) {
                    more.extend(self.bond_lines(kind).into_iter().skip(1));
                    more.extend(self.move_lines(kind, &own.stem));
                }
                kept = self.used_here(kind).then_some(IN_USE);
            }
            Thing::Saved(saved) => {
                let trouble = self.kinds().trouble(saved);
                use_it.push(place.unless(trouble).into());
            }
            Thing::Project(project) => {
                more.push(Choice::new(Item::Copy(project.clone()), "Duplicate").into());
                fixed = self.project_lock(project, false, cx);
                kept = self.project_lock(project, true, cx);
            }
        }
        let path = self.named_thing(thing).map(|(_, path)| path);
        let folder = path.map(|path| Choice::new(Item::Folder(path), "Show its folder"));
        let folder: Vec<Line> = folder.map(Line::from).into_iter().collect();
        if !self.owns_thing(thing) {
            let own = !matches!(thing, Thing::Project(_));
            return if own { use_it } else { folder };
        }
        let rename = Choice::new(Item::Rename(thing.clone()), "Rename…").keys("F2");
        let remove = Choice::new(Item::Remove(thing.clone()), "Delete");
        let remove = match thing {
            Thing::Project(_) => remove,
            _ => remove.keys("Del"),
        };
        let mut own = vec![rename.unless(fixed.map(str::to_owned)).into()];
        own.extend(folder);
        own.push(remove.unless(kept.map(str::to_owned)).into());
        paragraphs([use_it, more, own])
    }

    fn code_choice(&self, kind: &str) -> Choice {
        let text = match self.owns(kind) {
            true => "Edit code",
            false => "Show code",
        };
        Choice::new(Item::Edit(kind.to_owned()), text)
    }

    fn has_variants(&self, kind: &str) -> bool {
        let kinds = self.kinds();
        let tile = kinds.tile(kind);
        let home = |saved: &Arc<Saved>| kinds.home(saved).map(|key| kinds.tile(key)) == Some(tile);
        self.stash.list.iter().any(home)
    }

    fn bond_lines(&self, kind: &str) -> Vec<Line> {
        let own = self.worker.library.get(kind);
        let Some(own) = own.filter(|own| own.listed && !own.stem.contains('#')) else {
            return vec![];
        };
        let twin = Twins::of(&self.worker.library).of_kind(own);
        let put = Choice::new(Item::Put(kind.to_owned()), "Put in library");
        match twin {
            None => vec![
                title(format!("{} is only in this project", own.metadata.name)),
                put.into(),
            ],
            Some(twin) if twin.same => vec![],
            Some(_) => vec![
                title(format!("The library has another {}", own.metadata.name)),
                put.into(),
                Choice::new(Item::Take(kind.to_owned()), "Take from library").into(),
            ],
        }
    }

    fn order_lines(&self, card: &str, at: Pos) -> Vec<Line> {
        let given = self.picture_given(card, at);
        let order = |errand, text: &str| {
            let (from, name) = given.clone()?;
            Some(Choice::new(Item::Order(errand, from), text).side(name))
        };
        let film = match &self.reel {
            None => order(Errand::Film, "Save film…"),
            Some(reel) => {
                let here = self.film_share(card).is_some() || given.is_some() && self.films_afar();
                let stop = || Choice::new(Item::StopFilm, format!("Stop saving {}", reel.name()));
                let wait = || {
                    let film = order(Errand::Film, "Save film…")?.able(false);
                    Some(film.side(Some("One at a time".into())))
                };
                if here { Some(stop()) } else { wait() }
            }
        };
        let orders = [order(Errand::Picture, "Save picture…"), film];
        orders.into_iter().flatten().map(Line::from).collect()
    }

    pub(in crate::editor::view) fn card_lines(&self, cards: &[String], at: Pos) -> Vec<Line> {
        let cards = cards.iter().filter(|id| self.place_of(id).is_some());
        let cards: Vec<_> = cards.cloned().collect();
        if cards.is_empty() {
            return vec![];
        }
        let graph = &self.worker.snapshot.graph;
        let groups = cards.iter().any(|id| graph.group(id).is_some());
        let one = cards.first().filter(|_| cards.len() == 1);
        let node = one.and_then(|id| Some((id, self.node_kind(id)?)));
        let mut own: Vec<Line> = vec![];
        if let Some((_, kind)) = node {
            let kept = self.worker.library.get(kind);
            if kept.is_some_and(|kept| kept.listed) {
                own.push(self.code_choice(kind).into());
            }
            let replace = Choice::new(Item::Replace, "Replace…");
            own.push(replace.keys("Shift+Tab").into());
        } else if let Some(group) = one {
            let open = Choice::new(Item::Open(group.clone()), "Open").keys("Enter");
            let rename = Choice::new(Item::Name(group.clone()), "Rename").keys("F2");
            own.extend([open.into(), rename.into()]);
        } else {
            own.push(Choice::new(Item::Group, "Group").keys("Ctrl+G").into());
        }
        if groups {
            let ungroup = Choice::new(Item::Ungroup, "Ungroup");
            own.push(ungroup.keys("Ctrl+Shift+G").into());
        }
        let edits = [
            (Item::Transfer(Transfer::Cut), "Cut", "Ctrl+X"),
            (Item::Transfer(Transfer::Copy), "Copy", "Ctrl+C"),
            (Item::Duplicate, "Duplicate", "Ctrl+D"),
            (Item::Frame(true), "Frame", "F"),
            (Item::Delete, "Delete", "Del"),
        ];
        let edits = edits.map(|(item, text, keys)| Choice::new(item, text).keys(keys).into());
        let bond = node.map_or(vec![], |(_, kind)| self.bond_lines(kind));
        let settings = self.setting_lines(&cards, node);
        let orders = one.map_or(vec![], |card| self.order_lines(card, at));
        paragraphs([own, edits.into(), orders, settings, bond])
    }

    fn setting_lines(&self, cards: &[String], node: Option<(&String, &str)>) -> Vec<Line> {
        let mut lines = vec![];
        let graph = &self.worker.snapshot.graph;
        let nodes = graph.nodes.iter().filter(|node| cards.contains(&node.id));
        let set = nodes.filter(|node| {
            !node.config.is_empty()
                || !node.pinned_inputs.is_empty()
                || !node.input_groups.is_empty()
        });
        let set: Vec<_> = set.map(|node| node.id.clone()).collect();
        if !set.is_empty() {
            lines.push(Choice::new(Item::Factory(set), "Factory settings").into());
        }
        if !self.mains(cards).is_empty() {
            let group = cards.len() == 1 && node.is_none();
            let text = if group {
                "Save group…"
            } else {
                "Save as variant…"
            };
            lines.push(Choice::new(Item::Save(cards.to_vec()), text).into());
        }
        let Some((id, kind)) = node else {
            return lines;
        };
        let kinds = self.kinds();
        let saved = self.stash.list.iter();
        let mut saved = saved
            .filter(|saved| kinds.home(saved) == Some(kind))
            .peekable();
        if saved.peek().is_none() {
            return lines;
        }
        lines.push(title("Variants"));
        lines.extend(saved.map(|saved| {
            let guests = (saved.guests > 0).then(|| format!("+{}", saved.guests));
            let wear = Choice::new(Item::Wear(id.clone(), saved.clone()), &*saved.name);
            wear.side(guests).unless(kinds.trouble(saved)).into()
        }));
        lines.push(Choice::new(Item::Browse(kind.to_owned()), "Show in library").into());
        lines
    }

    pub(in crate::editor::view) fn put_in_library(
        &mut self,
        kind: &str,
        at: Pos,
        cx: &mut Context<Self>,
    ) {
        let project = self.worker.snapshot.project.clone();
        let library = &self.worker.library;
        let Some(node) = library.get(kind) else {
            return;
        };
        let known = Twins::of(library).of_kind(node).is_some();
        let Some((own, folder)) = Own::of(node, &project).zip(folder(&project.root)) else {
            return;
        };
        self.work(at, cx, move || {
            own.check(&project).map_err(Refusal::Other)?;
            let trashed = own.put(&folder)?;
            let text = if known {
                format!("Replaced {} in the library.", own.name)
            } else {
                format!("{} is in the library now, for every project.", own.name)
            };
            Ok(Some(Note { text, trashed }))
        });
    }

    pub(in crate::editor::view) fn take_from_library(
        &mut self,
        kind: &str,
        at: Pos,
        cx: &mut Context<Self>,
    ) {
        let twin = self.worker.library.get(kind);
        let twin = twin.and_then(|kind| Twins::of(&self.worker.library).of_kind(kind));
        let own = twin.map(|twin| Thing::Node(twin.key.to_owned()));
        let files = own.and_then(|own| {
            let here = Thing::Node(kind.to_owned());
            Some((self.named_thing(&own)?, self.named_thing(&here)?.1))
        });
        let Some(((name, from), to)) = files else {
            return;
        };
        self.work(at, cx, move || {
            let trashed = nodes::take(&from, &to)?;
            let text = format!("This project has the {name} of the library now.");
            Ok(Some(Note { text, trashed }))
        });
    }
}
