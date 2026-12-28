use super::{
    grasp::{pushed, same},
    scene::{Facts, changes},
    step::{Deed, Fact, Menu, Spot, told, whole},
};
use crate::editor::{Editor, history::Way, tabs::Tabs};
use gemma::words;
use gpui::{Context, Entity};
use serde_json::Value;
use std::{
    collections::HashSet,
    time::{Duration, Instant},
};

const STAYS: Duration = Duration::from_millis(1500);
const QUIET: Duration = Duration::from_millis(600);
const LANDS: Duration = Duration::from_millis(250);
const WRITES: Duration = Duration::from_secs(2);

#[derive(Clone, Debug)]
pub enum Sign {
    Placed(HashSet<String>),
    Joined,
    Dropped(Option<String>),
    Set(Value, Value),
    Pushed(String, Vec<(String, Fact)>),
    Chosen(Facts, bool),
    Travelled((u64, &'static str), Facts),
}

#[derive(Clone, Debug)]
pub struct Proof {
    sign: Sign,
    since: Instant,
    pub interrupted: Option<Handover>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Handover {
    deeds: u64,
    history: [Option<u64>; 2],
    group: Option<String>,
}

impl Proof {
    pub fn new(sign: Sign) -> Self {
        Self {
            sign,
            since: Instant::now(),
            interrupted: None,
        }
    }
}

enum Shown {
    Card(String),
    Told(String),
    Chosen,
    Travelled,
}

type Verdict = Option<Result<Shown, String>>;

impl Editor {
    pub(super) fn hand_checkpoint(&self) -> Handover {
        Handover {
            deeds: self.worker.deeds(),
            history: self.history.position(),
            group: self.open_group().map(str::to_owned),
        }
    }

    pub(super) fn cards_there(&self) -> HashSet<String> {
        let nodes = self.worker.snapshot.graph.nodes.iter();
        nodes.map(|node| node.id.clone()).collect()
    }

    pub(super) fn joined(&self, from: &Spot, to: &Spot) -> bool {
        let mut wires = self.worker.snapshot.graph.connections.iter();
        wires.any(|wire| {
            Some(&wire.from) == from.end().as_ref() && Some(&wire.to) == to.end().as_ref()
        })
    }

    pub(super) fn setting(&self, what: &Spot) -> Option<Value> {
        self.value_of(what.card.id.as_deref()?, what.key()).cloned()
    }

    fn proven(&self, deed: &Deed, proof: &Proof, plays: bool) -> Verdict {
        let (worker, spent) = (&self.worker, proof.since.elapsed());
        let refusal = self.remark.as_ref().and_then(|remark| remark.refusal());
        if let Some(why) = refusal.filter(|_| plays) {
            return Some(Err(why.into()));
        }
        let found = match (deed, &proof.sign) {
            (Deed::Place { kind, .. }, Sign::Placed(before)) => {
                let mut nodes = worker.snapshot.graph.nodes.iter();
                let new = nodes.find(|node| !before.contains(&node.id) && node.kind == *kind)?;
                if spent < STAYS
                    && !worker
                        .previews
                        .displays
                        .get(&new.id)
                        .is_some_and(|display| display.limits.is_some() || display.error.is_some())
                {
                    return None;
                }
                Shown::Card(new.id.clone())
            }
            (Deed::Drop { card, into }, Sign::Dropped(home)) => {
                let here = worker.snapshot.routes.home(card.id.as_deref()?);
                if here != home.as_deref() {
                    return (worker.settled() && spent > STAYS)
                        .then_some(Err("The card did not change groups.".into()));
                }
                Shown::Told(match into {
                    Some(group) => format!("{} is inside {}.", card.name, group.name),
                    None => format!("{} is outside the group.", card.name),
                })
            }
            (Deed::Connect { from, to }, Sign::Joined) => {
                if !worker.confirmed_setting(to.card.id.as_deref()?) {
                    return None;
                }
                let line = format!("{} -> {}", from.name(), to.name());
                self.joined(from, to).then_some(Shown::Told(line))?
            }
            (Deed::Set { what, .. }, Sign::Set(old, to)) => {
                let Some(new) = self.setting(what) else {
                    return Some(Err(format!("{} is gone.", what.name())));
                };
                let landed = worker.confirmed_setting(what.card.id.as_deref()?);
                let name = what.name();
                if new == *old {
                    let stays = landed && spent > STAYS;
                    let why = format!("{name} stayed {}.", told(old));
                    return stays.then_some(Err(why));
                }
                if !same(&new, to) {
                    let why = format!("{name} reached {} instead of {}.", told(&new), told(to));
                    return (landed && spent > STAYS).then_some(Err(why));
                }
                let line = format!("{name} = {}, it was {}", whole(&new), told(old));
                landed.then_some(Shown::Told(line))?
            }
            (Deed::Press { card, .. }, Sign::Pushed(label, old)) => {
                let id = card.id.as_deref()?;
                if !worker.shows_edits(id) {
                    return None;
                }
                let new = self.settings(id);
                let news = new.iter().filter_map(|(name, new)| {
                    let old = old.iter().find(|(own, _)| own == name);
                    old.map_or_else(|| Some(name.clone()), |(_, old)| new.since(name, old))
                });
                let line = format!("Pressed {}", pushed(&card.name, label));
                match words::list(news, 6) {
                    Some(news) => Shown::Told(format!("{line}: {news}")),
                    None => (spent > QUIET).then_some(Shown::Told(line))?,
                }
            }
            (Deed::Menu(_), Sign::Chosen(_, writes)) => {
                let there = self.camera == self.destination() && self.glides.rest();
                let told = !writes || self.remark.is_some() || spent > WRITES;
                let done = spent > LANDS && worker.shows_every_edit();
                ((there && told || !plays) && done).then_some(Shown::Chosen)?
            }
            (Deed::Travel { way, .. }, Sign::Travelled(entry, _)) => {
                if worker.will_travel() || !worker.shows_every_edit() {
                    return None;
                }
                if self.history.entries(*way, 1).first() == Some(entry) {
                    let why = format!("{} did nothing.", way.name());
                    return (spent > STAYS).then_some(Err(why));
                }
                Shown::Travelled
            }
            _ => return Some(Err("It is another step now.".into())),
        };
        Some(Ok(found))
    }
}

impl Tabs {
    pub(super) fn prove(
        &mut self,
        step: &str,
        cx: &mut Context<Self>,
    ) -> Option<Result<(), String>> {
        let plays = self.hand.under.as_deref() == Some(step);
        let (batch, at) = self.hand.queue.seat(step)?;
        let batch = &self.hand.queue.batches[batch];
        let (guest, desk, own) = (batch.owner.guest, batch.owner.desk, batch.steps[at].clone());
        let proof = own.proof?;
        let Some(editor) = self.editor_of(desk) else {
            return self.unprove(step);
        };
        let shown = match editor.read(cx).proven(&own.deed, &proof, plays) {
            Some(Ok(shown)) => shown,
            Some(Err(_)) if !plays => return self.unprove(step),
            Some(Err(why)) => return Some(Err(why)),
            None => {
                let still = editor.read(cx).worker.settled() && proof.since.elapsed() > STAYS;
                return (still && !plays).then(|| self.unprove(step))?;
            }
        };
        if matches!(proof.sign, Sign::Set(..)) {
            editor.update(cx, |editor, cx| {
                editor.worker.finish_setting(true);
                if editor.settle_drags() {
                    editor.save_as_it_is(cx);
                }
            });
        }
        let told = match (shown, own.deed, proof.sign) {
            (Shown::Card(id), Deed::Place { name, .. }, _) => {
                format!("Placed {}", self.arrived(guest, &editor, &id, &name, cx))
            }
            (Shown::Chosen, Deed::Menu(menu), Sign::Chosen(before, _)) => {
                self.chosen(guest, &editor, &menu, &before, plays, cx)
            }
            (Shown::Travelled, Deed::Travel { way, times }, Sign::Travelled(entry, before)) => {
                let news = changes(&before, &self.facts(&editor, cx));
                let done = match way {
                    Way::Undo => "Undone",
                    Way::Redo => "Done again",
                };
                let mut told = format!("{done}: {}.", entry.1);
                if !news.is_empty() {
                    told += &format!(" {}.", words::capital(&news.join("; ")));
                }
                let more = !editor.read(cx).history.entries(way, 1).is_empty();
                let step = self.hand.queue.step_mut(step)?;
                step.parts.push(told);
                step.proof = None;
                step.travelled(entry.0);
                if step.parts.len() < times && more {
                    return Some(Ok(()));
                }
                let mut told = std::mem::take(&mut step.parts);
                if told.len() < times {
                    let way = way.name().to_lowercase();
                    told.push(format!("There was nothing more to {way}."));
                }
                told.join(" ")
            }
            (Shown::Told(told), ..) => told,
            _ => return Some(Err("It is another step now.".into())),
        };
        self.landed(step, told, cx);
        Some(Ok(()))
    }

    fn unprove(&mut self, step: &str) -> Option<Result<(), String>> {
        self.hand.queue.step_mut(step)?.proof = None;
        Some(Ok(()))
    }

    fn chosen(
        &mut self,
        guest: usize,
        editor: &Entity<Editor>,
        menu: &Menu,
        before: &Facts,
        plays: bool,
        cx: &mut Context<Self>,
    ) -> String {
        let now = self.facts(editor, cx);
        let mut told = format!("Chose {} on {}.", menu.petal(), menu.of.name());
        let mut made = None;
        if let Some(own) = &menu.made {
            let mut new = now.arrivals(before);
            let only = new.next().filter(|_| new.next().is_none());
            let only = only.or_else(|| now.renamed(before).next());
            if let Some(id) = only {
                made = Some(self.arrived(guest, editor, id, &own.name, cx));
            }
        }
        let now = self.facts(editor, cx);
        let news = changes(before, &now);
        if !news.is_empty() {
            told += &format!(" {}.", words::capital(&news.join("; ")));
        }
        if plays {
            if let Some(open) = self.open_things(cx) {
                if menu.leave.is_some() {
                    told += &format!(" Left open for the user: {open}. Your next step closes it.");
                } else {
                    told += &format!(" Open now: {open}.");
                }
            }
            if let Some(slip) = &self.front.read(cx).remark {
                told += &format!(" A slip says: {}", slip.note.text);
            }
        }
        if let Some(made) = made {
            told += &format!("\n{made}");
        }
        told
    }
}
