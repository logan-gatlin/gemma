use super::{
    names::{Side, parts, shown},
    scene::{Facts, changes},
    step::{Deed, Fact, Menu, Of, Sight, Spot, Whom},
};
use crate::editor::projects;
use gemma::words;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Meant {
    pub facts: Facts,
    pub whole: bool,
    pub place: Option<Fact>,
    pub entries: Vec<(u64, &'static str)>,
}

impl Meant {
    pub fn adopt(&mut self, now: &Self, ids: &[String]) {
        let known = |id: &String| self.facts.cards.contains_key(id);
        if ids.iter().all(known) {
            return;
        }
        for (id, card) in &now.facts.cards {
            let cards = &mut self.facts.cards;
            cards.entry(id.clone()).or_insert_with(|| card.clone());
        }
    }

    pub fn travelled(&mut self, entry: u64) {
        self.entries.retain(|(id, _)| *id != entry);
    }

    pub fn since(&self, old: &Self) -> Option<String> {
        let mut before = old.facts.clone();
        if !self.whole {
            for (id, card) in &mut before.cards {
                if let Some(now) = self.facts.cards.get(id) {
                    card.name.clone_from(&now.name);
                    card.home.clone_from(&now.home);
                }
            }
        }
        let mut lines = changes(&before, &self.facts);
        if let (Some(old), Some(now)) = (&old.place, &self.place) {
            lines.extend(now.since("the place", old));
        }
        if self.entries != old.entries {
            let named = |entries: &[(u64, &str)]| {
                let names = entries.iter().map(|(_, name)| format!("“{name}”"));
                words::list(names, 6).unwrap_or_else(|| "nothing".into())
            };
            lines.push(format!(
                "it would change {} instead of {}",
                named(&self.entries),
                named(&old.entries)
            ));
        }
        (!lines.is_empty()).then(|| lines.join("; "))
    }
}

impl Sight<'_> {
    fn note(&self, meant: &mut Meant, card: &Whom, keep: impl Fn(Side, &str) -> bool) {
        let Some(id) = card.id.as_deref() else {
            return;
        };
        let mut own = self.editor.card_told(id, &card.name);
        let code = super::step::CODE;
        if keep(Side::Setting, code)
            && let Some(fact) = self.fact(id, &(Side::Setting, code.into(), code.into()))
        {
            own.parts.insert((code.into(), Side::Setting), fact);
        }
        if let Some(spec) = self.editor.worker.snapshot.interfaces.get(id) {
            for side in [Side::Setting, Side::Input, Side::Output] {
                for key in parts(spec, side).into_iter().filter(|key| keep(side, key)) {
                    let shown = shown(spec, side, key);
                    let part = (side, key.to_owned(), shown.clone());
                    if let Some(fact) = self.fact(id, &part) {
                        own.parts.insert((shown, side), fact);
                    }
                }
            }
        }
        meant.facts.cards.insert(id.into(), own);
    }

    fn note_part(&self, meant: &mut Meant, spot: &Spot) {
        let part = spot.part.as_ref().map(|(side, key, _)| (*side, &**key));
        self.note(meant, &spot.card, |side, key| part == Some((side, key)));
    }

    fn note_whole(&self, meant: &mut Meant, card: &Whom) {
        self.note(meant, card, |_, _| true);
        let id = card.id.as_deref();
        let group = id.and_then(|id| self.editor.worker.snapshot.graph.group(id));
        for id in group.iter().flat_map(|group| &group.members) {
            let name = self.names.of(id).unwrap_or(id).into();
            let id = Some(id.clone());
            self.note_whole(meant, &Whom { name, id });
        }
    }

    pub fn meant(&self, deed: &Deed, done: usize) -> Meant {
        let mut meant = Meant::default();
        let place = || {
            let open = self.editor.open_group();
            let told = open.map(|id| format!("inside {}", self.names.of(id).unwrap_or("a group")));
            let told = told.unwrap_or_else(|| "the canvas".into());
            Some(Fact::new(open.unwrap_or_default(), &told))
        };
        match deed {
            Deed::Place { into, .. } | Deed::Move { into, .. } => {
                meant.place = place();
                if let Some(slot) = into {
                    self.note(&mut meant, &slot.host, |_, _| false);
                }
                if let Deed::Move { card, .. } = deed {
                    meant.whole = true;
                    self.note_whole(&mut meant, card);
                }
            }
            Deed::Drop { card, into } => {
                meant.place = place();
                meant.whole = true;
                self.note_whole(&mut meant, card);
                if let Some(group) = into {
                    self.note(&mut meant, group, |_, _| false);
                }
            }
            Deed::Connect { from, to } => {
                self.note(&mut meant, &from.card, |_, _| false);
                self.note_part(&mut meant, to);
            }
            Deed::Set { what, .. } => self.note_part(&mut meant, what),
            Deed::Press { card, .. }
            | Deed::Drag {
                what: Spot { card, .. },
                ..
            } => {
                self.note(&mut meant, card, |side, _| side == Side::Setting);
            }
            Deed::Project(_)
            | Deed::Go(_)
            | Deed::View(_)
            | Deed::Point { .. }
            | Deed::Menu(Menu { say: Some(_), .. }) => {}
            Deed::Menu(menu) => match &menu.of {
                Of::Paper | Of::Library => meant.place = place(),
                Of::Cards(cards) => {
                    meant.whole = true;
                    cards
                        .iter()
                        .for_each(|card| self.note_whole(&mut meant, card));
                }
                Of::Socket(spot) => self.note_part(&mut meant, spot),
                Of::Cable(from, to) => {
                    self.note(&mut meant, &from.card, |_, _| false);
                    self.note_part(&mut meant, to);
                }
                Of::Project => meant.facts.title = self.editor.file().map(projects::title),
                Of::Gemma => {}
            },
            Deed::Travel { way, times } => {
                meant.entries = self.editor.history.entries(*way, times - done);
            }
        }
        meant
    }
}
