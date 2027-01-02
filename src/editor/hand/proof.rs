use super::{
    grasp::same,
    play::GLIDES,
    project::{Job, Project},
    scene::{Facts, changes},
    step::{Deed, Fact, Menu, Spot, told, whole},
};
use crate::editor::{Editor, history::Way, tabs::Tabs};
use gemma::{Connection, Endpoint, Interfaces, SharedList, words};
use gpui::{Context, Entity};
use serde_json::Value;
use std::{
    collections::HashSet,
    time::{Duration, Instant},
};

const STAYS: Duration = Duration::from_millis(1500);
const QUIET: Duration = Duration::from_millis(50);
const LANDS: Duration = Duration::from_millis(250);
const WRITES: Duration = Duration::from_secs(2);

#[derive(Clone, Debug)]
pub enum Sign {
    Creating,
    Placed(HashSet<String>, String),
    Joined(SharedList<Connection>),
    Dropped(Option<String>),
    Moved(Option<super::Pos>),
    Set(Value, Value),
    Touched(String, Vec<(String, Fact)>),
    Broken(String, Vec<(String, Fact)>),
    Chosen(Facts, bool),
    Untangled(Vec<(String, super::Pos)>),
    File(Facts, std::path::PathBuf),
    Writing(Facts, String, crate::editor::view::files::Writing),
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
    pub fn creating(&self) -> bool {
        matches!(self.sign, Sign::Creating)
    }

    pub fn writing(&self) -> Option<&str> {
        match &self.sign {
            Sign::Writing(_, text, writing) if writing.get().is_none() => Some(text),
            _ => None,
        }
    }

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
    Written(std::path::PathBuf),
    Travelled,
}

type Verdict = Option<Result<Shown, String>>;

impl Spot {
    fn matches(&self, end: &Endpoint, input: bool, specs: &Interfaces) -> bool {
        if self.card.id.as_ref() != Some(&end.node) {
            return false;
        }
        if self.key() == end.port {
            return true;
        }
        let Some(spec) = specs.get(&end.node) else {
            return false;
        };
        let groups = if input {
            &spec.groups
        } else {
            &spec.output_groups
        };
        groups
            .get(self.key())
            .is_some_and(|group| group.members.contains(&end.port))
    }
}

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

    pub(super) fn setting(&self, what: &Spot) -> Option<Value> {
        let id = what.card.id.as_deref()?;
        if what.key() == super::step::CODE {
            return Some(Value::String(self.node_code(id)?.into()));
        }
        self.value_of(id, what.key()).cloned()
    }

    fn news(&self, id: &str, old: &[(String, Fact)]) -> Vec<String> {
        let new = self.settings(id).into_iter();
        new.filter_map(|(name, new)| {
            let old = old.iter().find(|(own, _)| *own == name);
            old.map_or_else(|| Some(name.clone()), |(_, old)| new.since(&name, old))
        })
        .collect()
    }

    fn proven(&self, deed: &Deed, proof: &Proof, plays: bool, cx: &gpui::App) -> Verdict {
        let (worker, spent) = (&self.worker, proof.since.elapsed());
        if proof.creating() {
            if worker.publishing() {
                return None;
            }
            let Some(id) = &self.authoring.created else {
                return Some(Err("No node file or card was created.".into()));
            };
            if worker.snapshot.node(id).is_none() {
                return Some(Err("The node was written, but its card is gone.".into()));
            }
            return Some(Ok(Shown::Card(id.clone())));
        }
        if let Sign::Writing(_, _, writing) = &proof.sign {
            if let Some(result) = writing.get() {
                return Some(result.clone().map(Shown::Written));
            }
            if spent > LANDS && self.file_bar.read(cx).still_choosing(writing) {
                return Some(Err("Gemma didn't start writing the file.".into()));
            }
            return None;
        }
        if let (Sign::Broken(why, old), Deed::Drag { what, .. }) = (&proof.sign, deed) {
            let id = what.card.id.as_deref()?;
            if !worker.snapshot.interfaces.contains_key(id) {
                return Some(Err(format!("{} is gone.", what.card.name)));
            }
            if spent <= QUIET || !worker.confirmed(id) {
                return None;
            }
            return Some(Err(match words::list(self.news(id, old), 6) {
                Some(news) => format!("{why} It stays as it was let go: {news}."),
                None => format!("{why} No settings changed."),
            }));
        }
        let refusal = self.remark.as_ref().and_then(|remark| remark.refusal());
        if let Some(why) = refusal.filter(|_| plays) {
            return Some(Err(why.into()));
        }
        let found = match (deed, &proof.sign) {
            (Deed::Place { .. } | Deed::Menu(_), Sign::Placed(before, kind)) => {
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
                if let Deed::Place {
                    into: Some(slot), ..
                } = deed
                    && !slot.holds(&worker.snapshot.graph, &new.id)
                {
                    return Some(Err(format!("The new card missed {}.", slot.name())));
                }
                Shown::Card(new.id.clone())
            }
            (Deed::Move { card, into, beside }, Sign::Moved(before)) => {
                let id = card.id.as_deref()?;
                let graph = &worker.snapshot.graph;
                let landed = match into {
                    Some(slot) => slot.holds(graph, id),
                    None => {
                        graph.mounted(id).is_none() && self.positions.get(id) != before.as_ref()
                    }
                };
                if !landed {
                    return (worker.caught_up() && spent > STAYS)
                        .then_some(Err("The card didn't land where I dropped it.".into()));
                }
                if plays && self.floats(id) && spent < STAYS {
                    return None;
                }
                Shown::Told(match into {
                    Some(slot) => format!("{} is in {}.", card.name, slot.name()),
                    None if beside.is_some() => format!("Moved {}.", card.name),
                    None => format!("{} is out of its slot.", card.name),
                })
            }
            (Deed::Drop { card, into }, Sign::Dropped(home)) => {
                let here = worker.snapshot.routes.home(card.id.as_deref()?);
                if here != home.as_deref() {
                    return (worker.caught_up() && spent > STAYS)
                        .then_some(Err("The card did not change groups.".into()));
                }
                Shown::Told(match into {
                    Some(group) => format!("{} is inside {}.", card.name, group.name),
                    None => format!("{} is outside the group.", card.name),
                })
            }
            (Deed::Connect { from, to }, Sign::Joined(before)) => {
                let wires = &worker.snapshot.graph.connections;
                let specs = &worker.snapshot.interfaces;
                let joined = |wire: &Connection| {
                    from.matches(&wire.from, false, specs)
                        && to.matches(&wire.to, true, specs)
                        && !before
                            .iter()
                            .any(|old| old.from == wire.from && old.to == wire.to)
                };
                if wires.shares_storage(before) || !wires.iter().rev().any(joined) {
                    return worker
                        .pending_connections()
                        .next()
                        .is_none()
                        .then(|| Err(format!("The cable didn't reach {}.", to.name())));
                }
                Shown::Told(format!("{} -> {}", from.name(), to.name()))
            }
            (Deed::Set { what, .. }, Sign::Set(old, to)) => {
                let Some(new) = self.setting(what) else {
                    return Some(Err(format!("{} is gone.", what.name())));
                };
                let id = what.card.id.as_deref()?;
                let name = what.name();
                if !same(&new, to) {
                    if spent <= STAYS || !worker.confirmed(id) {
                        return None;
                    }
                    return Some(Err(if new == *old {
                        format!("{name} stayed {}.", told(old))
                    } else {
                        let show = if new.is_number() || new.is_array() {
                            whole
                        } else {
                            told
                        };
                        format!("{name} reached {} instead of {}.", show(&new), show(to))
                    }));
                }
                if !worker.confirmed(id) {
                    return None;
                }
                let line = if what.key() == super::step::CODE {
                    format!("Saved {name} for all cards of this kind.")
                } else if let Some(text) = new.as_str()
                    && (text.len() > 100 || self.grasps(id).is_some_and(|grasps| grasps.iter().any(|grasp| matches!(grasp, super::Grasp::Page(key, _) if key == what.key()))))
                {
                    format!("Saved {name} ({} bytes).", text.len())
                } else {
                    format!("{name} = {}, it was {}", whole(&new), told(old))
                };
                Shown::Told(line)
            }
            (
                Deed::Press { card, .. }
                | Deed::Drag {
                    what: Spot { card, .. },
                    ..
                },
                Sign::Touched(line, old),
            ) => {
                let id = card.id.as_deref()?;
                if !worker.snapshot.interfaces.contains_key(id) {
                    return Some(Err(format!("{} is gone.", card.name)));
                }
                if !worker.confirmed(id) {
                    return None;
                }
                match words::list(self.news(id, old), 6) {
                    Some(news) => Shown::Told(format!("{line}: {news}")),
                    None if spent <= QUIET || !worker.shows_every_edit() => return None,
                    None if matches!(deed, Deed::Drag { .. }) => {
                        Shown::Told(format!("{line}. No settings changed."))
                    }
                    None => Shown::Told(line.clone()),
                }
            }
            (Deed::Menu(_), Sign::File(..)) => {
                let files = self.file_bar.read(cx);
                if files.busy() || spent < LANDS {
                    return None;
                }
                if files.filing() {
                    return Some(Err(self.open_things(cx)?));
                }
                Shown::Chosen
            }
            (Deed::Menu(menu), Sign::Untangled(before)) => {
                if spent < LANDS
                    || self.untangling.is_some()
                    || plays && (!self.afloat.is_empty() || !self.view_rests())
                {
                    return None;
                }
                let count = before
                    .iter()
                    .filter(|(id, at)| self.positions.get(id) != Some(at))
                    .count();
                let what = menu.of.name();
                Shown::Told(match count {
                    0 => format!("Untangle on {what} moved no cards."),
                    1 => format!("Untangle on {what} moved one card."),
                    _ => format!("Untangle on {what} moved {count} cards."),
                })
            }
            (Deed::Menu(menu), Sign::Chosen(_, writes)) => {
                if let Some(card) = menu.copying() {
                    let id = card.id.as_deref()?;
                    if self.editable_code(id).is_none() || (plays && !self.authoring.editing()) {
                        return None;
                    }
                }
                let still = self.glides.rest() || spent > LANDS + GLIDES;
                let there = self.view_rests() && still;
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
        let editor = if matches!(own.deed, Deed::Project(_)) {
            Some(self.front.clone())
        } else {
            self.editor_of(desk)
        };
        let Some(editor) = editor else {
            return self.unprove(step);
        };
        let shown = match editor.read(cx).proven(&own.deed, &proof, plays, cx) {
            Some(Ok(shown)) => shown,
            Some(Err(why))
                if !plays
                    && matches!(
                        proof.sign,
                        Sign::Writing(..) | Sign::Broken(..) | Sign::Creating
                    ) =>
            {
                self.hand.queue.fail(step, &why);
                self.update_work();
                cx.notify();
                return Some(Ok(()));
            }
            Some(Err(_)) if !plays => return self.unprove(step),
            Some(Err(why)) => return Some(Err(why)),
            None if proof.writing().is_some() || proof.creating() => return None,
            None => {
                let still = editor.read(cx).worker.caught_up() && proof.since.elapsed() > STAYS;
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
            (
                Shown::Card(id),
                Deed::Menu(Menu {
                    made: Some(super::step::Made { name, .. }),
                    ..
                }),
                _,
            )
            | (Shown::Card(id), Deed::Place { name, .. }, _) => {
                format!("Placed {}", self.arrived(guest, &editor, &id, &name, cx))
            }
            (Shown::Chosen, Deed::Menu(menu), Sign::File(before, path)) => {
                let told = self.chosen(guest, &editor, &menu, &before, plays, cx);
                format!("{told} File “{}”.", path.display())
            }
            (Shown::Written(file), Deed::Project(Project::Chosen(target, job)), _) => {
                let name = &target.name;
                let result = match job {
                    Job::Trash => format!("Moved {name} to the computer’s trash."),
                    Job::Duplicate => format!(
                        "Duplicated {name} as “{}”.",
                        crate::editor::projects::title(&file)
                    ),
                    _ => format!("Wrote “{}”.", file.display()),
                };
                format!("{result}\n{}", self.tab_list(cx))
            }
            (Shown::Written(file), Deed::Menu(menu), Sign::Writing(before, ..)) => {
                let told = self.chosen(guest, &editor, &menu, &before, plays, cx);
                format!("{told}\nWrote “{}”.", file.display())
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
                let open = open.trim_end_matches('.');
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
