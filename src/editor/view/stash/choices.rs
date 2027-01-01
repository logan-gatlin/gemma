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
        key: Option<&str>,
        asked: Asked,
    ) -> Vec<Choice> {
        let mut list = vec![];
        if let Some(key) = key {
            let place = Item::Place(key.to_owned());
            list.push(match self.picker {
                Some(Picker::Swap(_)) => {
                    Choice::new(place, "Replace").placed(Art::Replace, PINK, TOP)
                }
                _ => Choice::new(place, "Place"),
            });
        }
        match thing {
            Thing::Node(kind) => {
                list.push(self.code_choice(kind, None));
                let variants = Choice::new(Item::Browse(kind.clone()), "Variants");
                list.push(variants.sometimes(self.has_variants(kind)));
                if self.owns(kind) {
                    let moves = self.home_choices(kind);
                    list.push(Choice::joined(moves, Page::Move, "Move"));
                }
            }
            Thing::Saved(_) => {}
            Thing::Project(project) => {
                let copy = Choice::new(Item::Copy(project.clone()), "Duplicate").seat(TOP);
                list.extend(asked.owned.then_some(copy));
                list.push(Choice::new(Item::Export(project.clone()), "Export"));
            }
        }
        let path = self.named_thing(thing).map(|(_, path)| path);
        let folder = path.map(|path| Choice::new(Item::Folder(path), "Show its folder"));
        let project = matches!(thing, Thing::Project(_));
        if !asked.owned {
            list.extend(folder.filter(|_| project));
            return list;
        }
        list.extend(folder.map(|folder| if project { folder.seat(3) } else { folder }));
        let rename = Choice::new(Item::Rename(thing.clone()), "Rename").keys(keys::Things::Rename);
        list.push(match project {
            true => rename.seat(0).sometimes(asked.renames),
            false => rename,
        });
        let remove = Choice::new(Item::Remove(thing.clone()), "Delete");
        list.push(match thing {
            Thing::Project(_) => remove.sometimes(asked.removes),
            Thing::Node(kind) => remove
                .keys(keys::Canvas::Delete)
                .sometimes(!self.used_here(kind)),
            Thing::Saved(_) => remove.keys(keys::Canvas::Delete),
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
        let twin = Twins::of(&self.worker.library).of_kind(own);
        let differs = twin.as_ref().is_some_and(|twin| !twin.same);
        let state = match &twin {
            None => format!("{name} is only in this project"),
            Some(_) => format!("The library has another {name}"),
        };
        let take = Choice::new(Item::Take(kind.to_owned()), "Take from library");
        let put = put.under(state.clone());
        let puts = (twin.is_none() || differs).then_some(put);
        let take = differs.then(|| take.under(state));
        puts.into_iter().chain(take).collect()
    }

    pub(in crate::editor::view) fn home_choices(&self, kind: &str) -> Vec<Choice> {
        let Some(own) = self.worker.library.get(kind) else {
            return vec![];
        };
        let moves = self.move_choices(kind, &own.stem);
        self.bond_choices(kind).into_iter().chain(moves).collect()
    }

    pub(in crate::editor::view) fn ungroups(&self, cards: &[String]) -> bool {
        let graph = &self.worker.snapshot.graph;
        let mut groups = cards.iter().filter_map(|id| graph.group(id)).peekable();
        groups.peek().is_some() && groups.all(|group| group.variants.is_none())
    }

    fn set_cards(&self, cards: &[String]) -> Vec<&gemma::Node> {
        let nodes = self.worker.snapshot.graph.nodes.iter();
        let nodes = nodes.filter(|node| cards.contains(&node.id));
        let set = nodes.filter(|node| {
            !node.args.is_empty()
                || !node.config.is_empty()
                || !node.open.is_empty()
                || node.name.is_some()
        });
        set.collect()
    }

    pub(in crate::editor::view) fn reset_choices(&self, cards: &[String]) -> Vec<Choice> {
        let set = self.set_cards(cards);
        if set.is_empty() {
            return vec![];
        }
        let ids = set.iter().map(|node| node.id.clone()).collect();
        let all = Choice::new(Item::Factory(ids), "Factory settings").seat(TOP);
        let parts = match (cards, &set[..]) {
            ([_], [node]) => {
                let rest = !node.config.is_empty() || !node.open.is_empty() || node.name.is_some();
                Some(*node).filter(|node| node.args.len() + usize::from(rest) > 1)
            }
            _ => None,
        };
        let parts = parts.into_iter().flat_map(|node| {
            node.args.keys().map(|key| {
                let target = crate::editor::controls::Target::new(&node.id, key);
                let text = format!("Reset {}", gemma::words::capital(key));
                Choice::new(Item::ResetArgument(target), text)
            })
        });
        [all].into_iter().chain(parts).collect()
    }

    pub(in crate::editor::view) fn library_choices(&self, cards: &[String]) -> Vec<Choice> {
        let Some((id, kind)) = self.card_node(cards) else {
            return vec![];
        };
        let kinds = self.kinds();
        let saved = self.stash.list.iter();
        let saved = saved.filter(|saved| kinds.home(saved) == Some(kind));
        let saved = saved.filter(|saved| kinds.trouble(saved).is_none());
        let mut list: Vec<_> = saved
            .map(|saved| {
                let guests = (saved.guests > 0).then(|| format!("+{}", saved.guests));
                Choice::new(Item::Wear(id.clone(), saved.clone()), &*saved.name).side(guests)
            })
            .collect();
        if !list.is_empty() {
            list.push(Choice::new(
                Item::Browse(kind.to_owned()),
                "Show in library",
            ));
        }
        list.extend(self.bond_choices(kind));
        list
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
        let snapshot = &self.worker.snapshot;
        let image = if save {
            snapshot
                .graph
                .connections
                .iter()
                .find(|wire| wire.to.node == *card && wire.to.port == "image")
                .and_then(|wire| snapshot.routes.source(&wire.from))
        } else {
            None
        };
        let drawing = || self.drawing_given(card);
        let given = self
            .picture_given(card, at, hit)
            .or_else(|| Some((self.sheet_of(&drawing()?)?, None)));
        let order = |errand, text: &str| {
            if let Some((from, name)) = given.clone() {
                return Some(Choice::new(Item::Order(errand, from), text).side(name));
            }
            let lay = Choice::new(Item::Lay(Laid::Picture(errand), drawing()?), text);
            Some(lay.side(Some("Adds Rasterize".into())))
        };
        let drawn = !save && (given.is_some() || drawing().is_some());
        let here = self.saving_film().filter(|_| {
            self.stops_film(card, drawn)
                || image.is_some_and(|source| self.stops_film(&source.node, true))
        });
        let silent = "Silent film or sequence";
        let film = match here {
            Some(shoot) => {
                let state = if shoot.waits {
                    "Waits for free graphics memory".to_owned()
                } else {
                    crate::export::name(&shoot.file)
                };
                Some(Choice::new(Item::StopFilm, "Stop saving").under(state))
            }
            None if save => self
                .take_for(card)
                .map(|(title, _)| Choice::new(Item::Record(card.clone(), title), title)),
            None => order(Errand::Film, silent),
        };
        if save {
            let extra = image.filter(|_| here.is_none()).map(|from| {
                Choice::new(Item::Order(Errand::Film, from.clone()), silent).placed(
                    Art::Picture,
                    PINK,
                    TOP,
                )
            });
            return film.into_iter().chain(extra).collect();
        }
        let page = order(Errand::Page, "Web page");
        let sound = self.sound_choice(card, at, hit);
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
            Choice::new(Item::Transfer(Transfer::Copy), "Copy").keys(keys::Edit::Copy),
            Choice::new(Item::Duplicate, "Duplicate").keys(keys::Canvas::Duplicate),
            Choice::new(Item::Delete, "Delete").keys(keys::Canvas::Delete),
        ];
        if !matches!(cards, [id] if graph.group(id).is_some()) {
            list.insert(
                0,
                Choice::new(Item::Transfer(Transfer::Cut), "Cut").keys(keys::Edit::Cut),
            );
        }
        list.push(Choice::new(Item::Turn(Page::Settings), "Settings"));
        let export = Choice::new(Item::Turn(Page::Export), "Export").sometimes(true);
        if let Some((card, kind)) = self.card_node(cards) {
            list.push(self.code_choice(kind, Some(card)));
            list.push(Choice::new(Item::Replace, "Replace").keys(keys::Canvas::Replace));
            list.push(export);
        } else if let [group] = cards {
            list.push(Choice::new(Item::Open(group.clone()), "Open").keys(keys::Canvas::Open));
            if let Some(group) = graph.group(group) {
                list.push(Choice {
                    color: palette::paper(group.paper),
                    ..Choice::new(Item::Turn(Page::Paper), "Paper")
                });
            }
            let active = graph.group(group).and_then(|g| {
                self.group_update(g)
                    .map(|_| "Update".to_owned())
                    .or_else(|| g.variants.as_ref().map(|v| v.active.clone()))
            });
            list.push(Choice::new(Item::Turn(Page::Variants), "Variants").side(active));
            let independent = graph.group(group).is_some_and(|group| group.independent);
            list.push(match independent {
                true => self.machine_choice(group),
                false => Choice::new(Item::Independent(group.clone()), "Run independently"),
            });
        } else {
            list.push(match self.ungroups(cards) {
                true => Choice::new(Item::Turn(Page::Groups), "Groups"),
                false => Choice::new(Item::Group, "Group").keys(keys::Canvas::Group),
            });
            list.push(Choice::new(
                Item::Untangle(Some(cards.to_vec())),
                "Untangle",
            ));
            let under = self.node_at(at).map(|(id, _)| id);
            let under = under.filter(|id| self.selected.contains(*id));
            let out = Item::Deselect(under.unwrap_or_default().to_owned());
            let out = Choice::new(out, "Deselect").keys("Middle click");
            list.push(out.sometimes(under.is_some()));
        }
        list
    }

    pub(in crate::editor::view) fn setting_choices(&self, cards: &[String]) -> Vec<Choice> {
        let graph = &self.worker.snapshot.graph;
        let node = self.card_node(cards).is_some();
        let text = match cards {
            [_] if !node => "Save group",
            _ => "Save as variant",
        };
        let mut list = vec![
            Choice::joined(self.reset_choices(cards), Page::Reset, "Reset"),
            Choice::new(Item::Save(cards.to_vec()), text),
        ];
        let [card] = cards else {
            return list;
        };
        list.push(Choice::new(Item::Name(card.clone()), "Rename").keys(keys::Things::Rename));
        if node {
            let library = self.library_choices(cards);
            list.push(Choice::joined(library, Page::Library, "Library"));
        }
        if graph.group(card).is_some() {
            let cut = Choice::new(Item::Transfer(Transfer::Cut), "Cut");
            list.push(cut.keys(keys::Edit::Cut).seat(5));
            list.push(Choice::ungroup().sometimes(self.ungroups(cards)));
            list.push(Choice::new(Item::Turn(Page::Export), "Export").sometimes(true));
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
