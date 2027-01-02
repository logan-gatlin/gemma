use super::{
    Batch, Beside, Editor, Pos,
    names::{alike, spelled},
    step::{Deed, Sight, Spot, Whom},
};
use crate::editor::{document, surface::MountMode};
use gemma::{Binding, Connection, Endpoint, Graph, Interfaces};
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    pub host: Whom,
    pub field: String,
}

impl Slot {
    pub fn name(&self) -> String {
        format!("{}.{}", self.host.name, spelled(&self.field))
    }

    pub fn holds(&self, graph: &Graph, child: &str) -> bool {
        graph.mounted(child).is_some_and(|(host, field, _)| {
            Some(host) == self.host.id.as_deref() && field == self.field
        })
    }

    pub fn matches(&self, editor: &Editor, dock: &crate::editor::slots::Dock) -> bool {
        let place = &dock.place;
        Some(place.host.as_str()) == self.host.id.as_deref()
            && place.field == self.field
            && editor
                .worker
                .snapshot
                .interfaces
                .get(&place.host)
                .and_then(|spec| spec.slots.get(&place.field))
                .is_some_and(|slot| place.index == slot.items.len())
    }

    pub fn seat(&self, editor: &Editor) -> Option<Pos> {
        let host = self.host.id.as_deref()?;
        let pose = editor.screen_pose(host)?;
        let bay = editor
            .shown(host)?
            .bays
            .iter()
            .find(|bay| bay.mount.field == self.field && bay.mount.child.is_none())?;
        Some(pose.bounds(bay.seat).center())
    }
}

struct Trial {
    graph: Graph,
    specs: Interfaces,
    added: HashMap<String, String>,
}

impl Trial {
    fn id(&self, card: &Whom) -> Option<String> {
        card.id
            .clone()
            .or_else(|| self.added.get(&card.name).cloned())
    }

    fn end(&self, spot: &Spot) -> Option<Endpoint> {
        Some(Endpoint {
            node: self.id(&spot.card)?,
            port: spot.port()?.into(),
        })
    }

    fn apply(&mut self, editor: &Editor, deed: &Deed) -> Result<(), String> {
        let (child, into) = match deed {
            Deed::Place {
                name, kind, into, ..
            } => {
                let child = document::fresh_id(&self.graph, kind, &mut 0);
                editor
                    .offer_node(&mut self.graph, &mut self.specs, &child, kind, None)
                    .ok_or_else(|| format!("I can't place {name}."))?;
                self.added.insert(name.clone(), child.clone());
                (child, into)
            }
            Deed::Move { card, into, beside } => {
                let Some(child) = self.id(card) else {
                    return Ok(());
                };
                if beside.is_none() && editor.is_end(&child) {
                    return Err("The end cards stay in the group.".into());
                }
                if into.is_none() && self.graph.unmount(&child).is_none() && beside.is_none() {
                    return Err(format!("{} isn't in a slot.", card.name));
                }
                (child, into)
            }
            Deed::Connect { from, to } => {
                if let Some(to) = self.end(to)
                    && let Some(from) = self.end(from)
                {
                    self.graph.connections.push(Connection::new(from, to));
                }
                return Ok(());
            }
            _ => return Ok(()),
        };
        let Some(slot) = into else { return Ok(()) };
        let Some(host) = self.id(&slot.host) else {
            return Ok(());
        };
        if self
            .graph
            .mounted(&child)
            .is_some_and(|(id, key, _)| id == host && key == slot.field)
        {
            return Err(format!("The card is already in {}.", slot.name()));
        }
        if child == host || self.graph.contents(&child).contains(&host.as_str()) {
            return Err("A card cannot go inside itself.".into());
        }
        editor.offer_ports(&mut self.specs, &child);
        let count = self
            .graph
            .nodes
            .iter()
            .find(|n| n.id == host)
            .and_then(|n| n.slots.get(&slot.field))
            .map_or(0, |slot| slot.items().len());
        let binding = Binding {
            node: child,
            ..Default::default()
        };
        self.graph
            .mount(&self.specs, &host, &slot.field, count, binding)
            .map_err(|why| format!("{}: {why}", slot.name()))
    }
}

impl Sight<'_> {
    pub fn slot(&self, name: &str) -> Result<Slot, String> {
        let (host, field) = self.split(name)?;
        let Some(field) = field else {
            return Err("Name a slot, like Map.Step.".into());
        };
        let slots = self
            .spec(&host)
            .ok_or_else(|| format!("Send this step after {} is on the canvas.", host.name))?;
        let field = slots
            .slots
            .keys()
            .find(|key| alike(key, field))
            .ok_or_else(|| {
                let names = slots
                    .slots
                    .keys()
                    .map(|key| format!("{}.{}", host.name, spelled(key)));
                match gemma::words::list(names, 12) {
                    Some(all) => format!("There is no slot {name}. Try {all}."),
                    None => format!("{} has no slots.", host.name),
                }
            })?;
        Ok(Slot {
            host,
            field: field.clone(),
        })
    }

    fn planned_slot<'a>(card: &Whom, before: &[&'a Deed]) -> Option<&'a Option<Slot>> {
        before.iter().rev().find_map(|deed| match deed {
            Deed::Place { name, into, .. } if card.id.is_none() && card.name == *name => Some(into),
            Deed::Move {
                card: own, into, ..
            } if own == card => Some(into),
            _ => None,
        })
    }

    fn mounted(&self, card: &Whom, before: &[&Deed]) -> bool {
        if let Some(into) = Self::planned_slot(card, before) {
            return into.is_some();
        }
        card.id
            .as_ref()
            .is_some_and(|id| self.editor.worker.snapshot.parents.contains_key(id))
    }

    pub fn in_slot(&self, card: &Whom) -> bool {
        self.mounted(card, self.before)
    }

    pub(super) fn hidden_setting(&self, deed: &Deed) -> Option<HiddenSetting> {
        let Deed::Set { what, .. } = deed else {
            return None;
        };
        let card = &what.card;
        let slot = Self::planned_slot(card, self.before)?.as_ref()?;
        let layout = match &slot.host.id {
            Some(id) => self.editor.shown(id),
            None => self
                .coming
                .iter()
                .find(|made| made.name == slot.host.name)
                .and_then(|made| self.editor.library_layouts.get(made.kind)),
        };
        let visible = layout.is_some_and(|layout| {
            layout.bays.iter().any(|bay| {
                bay.mount.field == slot.field
                    && bay.mount.child.is_none()
                    && bay.mount.mode != MountMode::Grip
            })
        });
        if visible {
            return None;
        }
        let (_, prior) = self.before.split_last()?;
        Some(HiddenSetting {
            slot: slot.clone(),
            lift: self.mounted(card, prior),
        })
    }

    pub fn check_slots(&self, deed: &Deed) -> Result<(), String> {
        let face = match deed {
            Deed::Set { what, .. } | Deed::Drag { what, .. } => Some(&what.card),
            Deed::Press { card, .. } => Some(card),
            Deed::Place { into, .. } | Deed::Move { into, .. } => {
                into.as_ref().map(|slot| &slot.host)
            }
            _ => None,
        };
        if self.first
            && let Some(card) = face
            && let Some(id) = &card.id
            && self.editor.pose(id).is_some_and(|pose| !pose.visible)
        {
            return Err(format!(
                "The slot hides the face of {}. Lift it out with `drop` first.",
                card.name
            ));
        }
        if self.first
            && let Deed::Connect { from, to } = deed
        {
            for (spot, input) in [(from, false), (to, true)] {
                if let Some(end) = spot.end()
                    && self
                        .editor
                        .pose(&end.node)
                        .is_some_and(|pose| !pose.visible)
                    && self.editor.rail_port(&end, input).is_none()
                {
                    return Err(format!(
                        "The slot hides {}. Lift {} out with `drop` first.",
                        spot.name(),
                        spot.card.name
                    ));
                }
            }
        }
        let port = match deed {
            Deed::Move {
                beside: Some(_), ..
            } => return Ok(()),
            Deed::Move { .. } | Deed::Place { into: Some(_), .. } => None,
            Deed::Connect { to, .. } | Deed::Set { what: to, .. } if self.in_slot(&to.card) => {
                Some(to)
            }
            _ => return Ok(()),
        };
        let snapshot = &self.editor.worker.snapshot;
        let mut trial = Trial {
            graph: snapshot.graph.clone(),
            specs: snapshot.interfaces.clone(),
            added: HashMap::new(),
        };
        for prior in self.before {
            trial.apply(self.editor, prior)?;
        }
        if let Some(port) = port {
            if let Some(id) = trial.id(&port.card)
                && let Some((host, field, binding)) = trial.graph.mounted(&id)
                && let Some(spec) = trial.specs.get(host)
                && let Some((clip, _)) =
                    spec.slot_clips(field, binding, true)
                        .iter()
                        .find(|(_, key)| {
                            *key == port.key()
                                || matches!(deed, Deed::Set { .. })
                                    && self.editor.fed_by(&id, port.key(), key)
                        })
            {
                return Err(format!(
                    "{} is fed by the {} clip. Lift {} out of the slot first.",
                    port.name(),
                    spelled(clip),
                    port.card.name
                ));
            }
            return Ok(());
        }
        trial.apply(self.editor, deed)
    }
}

pub(super) struct HiddenSetting {
    slot: Slot,
    lift: bool,
}

impl Batch {
    pub(super) fn stage(
        &mut self,
        after: usize,
        at: usize,
        deed: Deed,
        setting: Option<HiddenSetting>,
    ) -> usize {
        let (Deed::Set { what, .. }, Some(HiddenSetting { slot, lift })) = (&deed, setting) else {
            self.add(at, deed);
            return at + 1;
        };
        let card = what.card.clone();
        let movement = |into| Deed::Move {
            card: card.clone(),
            into,
            beside: None,
        };
        let mut next = at;
        match self.steps[after..at].last_mut().map(|step| &mut step.deed) {
            Some(Deed::Place {
                name, into, beside, ..
            }) if card.id.is_none() && *name == card.name => {
                *into = None;
                *beside = Some((Beside::Right, slot.host.clone()));
            }
            Some(Deed::Move {
                card: own, into, ..
            }) if *own == card => {
                if lift {
                    *into = None;
                } else {
                    self.steps[at - 1].deed = deed;
                    self.add(at, movement(Some(slot)));
                    return at + 1;
                }
            }
            _ => {
                self.add(at, movement(None));
                next += 1;
            }
        }
        self.add(next, deed);
        self.add(next + 1, movement(Some(slot)));
        next + 2
    }
}
