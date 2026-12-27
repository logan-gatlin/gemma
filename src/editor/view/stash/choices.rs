use super::*;
use crate::editor::{
    stash::nodes::{self, Own, Twins},
    view::{
        art::Art,
        files::{Errand, Laid, SAVE},
        flower::TOP,
        menu::{Asked, Choice, Item, Page},
        palette::PINK,
    },
};

impl Editor {
    pub(in crate::editor::view) fn thing_choices(
        &self,
        thing: &Thing,
        asked: Asked,
    ) -> Vec<Choice> {
        let place = match &self.picker {
            Some(Picker::Swap(_)) => "Replace",
            _ => "Place",
        };
        let place = Choice::new(Item::Place(thing.clone()), place);
        let mut list = vec![];
        match thing {
            Thing::Node(kind) => {
                list.extend([place, self.code_choice(kind, None)]);
                let variants = Choice::new(Item::Browse(kind.clone()), "Variants");
                list.push(variants.sometimes(self.has_variants(kind)));
                if let Some(own) = self.worker.library.get(kind).filter(|_| self.owns(kind)) {
                    list.extend(self.bond_choices(kind));
                    list.extend(self.move_choices(kind, &own.stem));
                }
            }
            Thing::Saved(saved) => {
                let whole = self.kinds().trouble(saved).is_none();
                list.extend(whole.then_some(place));
            }
            Thing::Project(project) => {
                let copy = Choice::new(Item::Copy(project.clone()), "Duplicate");
                list.extend(asked.owned.then_some(copy));
                let export = Choice::new(Item::Export(project.clone()), "Export");
                list.push(export.sometimes(asked.ships));
            }
        }
        let path = self.named_thing(thing).map(|(_, path)| path);
        let folder = path.map(|path| Choice::new(Item::Folder(path), "Show its folder"));
        let project = matches!(thing, Thing::Project(_));
        if !asked.owned {
            list.extend(folder.filter(|_| project));
            return list;
        }
        list.extend(folder);
        let rename = Choice::new(Item::Rename(thing.clone()), "Rename").keys("F2");
        let rename = if project { rename.seat(TOP) } else { rename };
        list.extend(asked.renames.then_some(rename));
        let remove = Choice::new(Item::Remove(thing.clone()), "Delete");
        list.push(match thing {
            Thing::Project(_) => remove.sometimes(asked.removes),
            Thing::Node(kind) => remove.keys("Del").sometimes(!self.used_here(kind)),
            Thing::Saved(_) => remove.keys("Del"),
        });
        list
    }

    fn code_choice(&self, kind: &str, card: Option<&String>) -> Choice {
        let text = match self.owns(kind) {
            true => "Edit code",
            false => "Show code",
        };
        Choice::new(Item::Edit(kind.to_owned(), card.cloned()), text)
    }

    fn has_variants(&self, kind: &str) -> bool {
        let kinds = self.kinds();
        let tile = kinds.tile(kind);
        let home = |saved: &Arc<Saved>| kinds.home(saved).map(|key| kinds.tile(key)) == Some(tile);
        self.stash.list.iter().any(home)
    }

    fn bond_choices(&self, kind: &str) -> Vec<Choice> {
        let own = self.worker.library.get(kind);
        let Some(own) = own.filter(|own| own.listed && !own.stem.contains('#')) else {
            return vec![];
        };
        let name = &own.metadata.name;
        let put = Choice::new(Item::Put(kind.to_owned()), "Put in library");
        match Twins::of(&self.worker.library).of_kind(own) {
            None => {
                let only = format!("{name} is only in this project");
                vec![put.under(only).sometimes(true)]
            }
            Some(twin) => {
                let other = format!("The library has another {name}");
                let take = Choice::new(Item::Take(kind.to_owned()), "Take from library");
                let choices = [put.under(other.clone()), take.under(other)];
                choices.map(|way| way.sometimes(!twin.same)).into()
            }
        }
    }

    pub(in crate::editor::view) fn export_choices(
        &self,
        cards: &[String],
        at: Pos,
        hit: Option<&str>,
    ) -> Vec<Choice> {
        let [card] = cards else {
            return vec![];
        };
        let save = self.node_kind(card) == Some(SAVE);
        let drawing = || self.drawing_given(card);
        let given = self
            .picture_given(card, at, hit)
            .or_else(|| Some((self.sheet_of(&drawing()?)?, None)));
        let order = |errand, text: &str| {
            if let Some((from, name)) = given.clone() {
                return Some(Choice::new(Item::Order(errand, from), text).side(name));
            }
            let lay = Choice::new(Item::Lay(Laid::Picture(errand), drawing()?), text);
            Some(lay.side(Some("Adds a Cel".into())))
        };
        let film = match self.saving_film() {
            None if save => self
                .take_for(card)
                .map(|(title, _)| Choice::new(Item::Record(card.clone()), title)),
            None => order(Errand::Film, "Save silent film"),
            Some(shoot) => {
                let drawn = !save && (given.is_some() || drawing().is_some());
                let here = self.stops_film(card, drawn);
                let state = if shoot.waits {
                    "Waits for free graphics memory".to_owned()
                } else {
                    crate::export::name(&shoot.file)
                };
                let stop = Choice::new(Item::StopFilm, "Stop saving").under(state);
                here.then_some(stop)
            }
        };
        if save {
            return film.into_iter().collect();
        }
        let page = order(Errand::Page, "Web page");
        let free = self.saving_film().is_none();
        let sound = || self.sound_choice(card, at, hit).map(|sound| sound.seat(4));
        let sound = free.then(sound).flatten();
        let orders = [order(Errand::Picture, "Save picture"), film, page, sound];
        orders.into_iter().flatten().collect()
    }

    fn card_node<'a>(&'a self, cards: &'a [String]) -> Option<(&'a String, &'a str)> {
        let [card] = cards else {
            return None;
        };
        Some((card, self.node_kind(card)?))
    }

    pub(in crate::editor::view) fn card_choices(&self, cards: &[String], at: Pos) -> Vec<Choice> {
        let there = |id: &String| self.place_of(id).is_some();
        if !cards.iter().any(there) {
            return vec![];
        }
        let graph = &self.worker.snapshot.graph;
        let mut list = vec![
            Choice::new(Item::Transfer(Transfer::Cut), "Cut").keys("Ctrl+X"),
            Choice::new(Item::Transfer(Transfer::Copy), "Copy").keys("Ctrl+C"),
            Choice::new(Item::Duplicate, "Duplicate").keys("Ctrl+D"),
            Choice::new(Item::Delete, "Delete").keys("Del"),
        ];
        let settings = Choice::new(Item::Turn(Page::Settings), "Settings");
        list.push(match cards {
            [_] => settings,
            _ => settings.sometimes(true),
        });
        let export = Choice::new(Item::Turn(Page::Export), "Export").sometimes(true);
        let groups = cards.iter().any(|id| graph.group(id).is_some());
        let ungroup = Choice::new(Item::Ungroup, "Ungroup").keys("Ctrl+Shift+G");
        if let Some((card, kind)) = self.card_node(cards) {
            let kept = self.worker.library.get(kind);
            let kept = kept.is_some_and(|kept| kept.listed);
            list.extend(kept.then(|| self.code_choice(kind, Some(card))));
            list.push(Choice::new(Item::Replace, "Replace").keys("Shift+Tab"));
            list.push(export);
        } else if let [group] = cards {
            list.push(Choice::new(Item::Open(group.clone()), "Open").keys("Enter"));
            list.push(export.placed(Art::Export, PINK, 2));
            let independent = graph.group(group).is_some_and(|group| group.independent);
            let text = if independent {
                "Run with parent"
            } else {
                "Run independently"
            };
            list.push(Choice::new(Item::Independent(group.clone()), text));
        } else {
            list.push(Choice::new(Item::Group, "Group").keys("Ctrl+G"));
            if let Some((id, _)) = self.node_at(at) {
                let out = Choice::new(Item::Deselect(id.to_owned()), "Deselect");
                list.push(
                    out.keys("Middle click")
                        .sometimes(self.selected.contains(id)),
                );
            }
            list.push(ungroup.sometimes(groups));
        }
        list
    }

    pub(in crate::editor::view) fn setting_choices(&self, cards: &[String]) -> Vec<Choice> {
        let mut list = vec![];
        let graph = &self.worker.snapshot.graph;
        let nodes = graph.nodes.iter().filter(|node| cards.contains(&node.id));
        let set = nodes
            .filter(|node| !node.config.is_empty() || !node.open.is_empty() || node.name.is_some());
        let set: Vec<_> = set.map(|node| node.id.clone()).collect();
        let changed = !set.is_empty();
        list.push(Choice::new(Item::Factory(set), "Factory settings").sometimes(changed));
        let node = self.card_node(cards);
        if !self.mains(cards).is_empty() {
            let group = cards.len() == 1 && node.is_none();
            let text = if group {
                "Save group"
            } else {
                "Save as variant"
            };
            list.push(Choice::new(Item::Save(cards.to_vec()), text));
        }
        if let [card] = cards {
            list.push(Choice::new(Item::Name(card.clone()), "Rename").keys("F2"));
            if graph.group(card).is_some() {
                list.push(Choice::new(Item::Ungroup, "Ungroup").keys("Ctrl+Shift+G"));
            }
        }
        let Some((id, kind)) = node else {
            return list;
        };
        list.extend(self.bond_choices(kind));
        let kinds = self.kinds();
        let saved = self.stash.list.iter();
        let saved = saved.filter(|saved| kinds.home(saved) == Some(kind));
        let saved = saved.filter(|saved| kinds.trouble(saved).is_none());
        let before = list.len();
        list.extend(saved.map(|saved| {
            let guests = (saved.guests > 0).then(|| format!("+{}", saved.guests));
            let wear = Choice::new(Item::Wear(id.clone(), saved.clone()), &*saved.name);
            wear.side(guests)
        }));
        if list.len() > before {
            list.push(Choice::new(
                Item::Browse(kind.to_owned()),
                "Show in library",
            ));
        }
        list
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
            Ok(Some(Note {
                trashed,
                ..text.into()
            }))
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
            Ok(Some(Note {
                trashed,
                ..text.into()
            }))
        });
    }
}
