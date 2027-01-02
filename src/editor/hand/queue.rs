use super::{
    meant::Meant,
    names::Names,
    proof::{Proof, Sign},
    step::{Deed, Fact, coming},
};
use crate::mcp::Answer;
use futures::channel::oneshot;
use gemma::words;
use gpui::EntityId;
use std::{cell::RefCell, collections::VecDeque, rc::Rc};

const KEPT: usize = 50;

#[derive(Clone, Debug)]
pub struct Step {
    pub id: String,
    pub deed: Deed,
    pub trouble: Option<String>,
    pub news: Option<String>,
    pub proof: Option<Proof>,
    pub question: Option<super::permission::Question>,
    pub once: bool,
    pub parts: Vec<String>,
    pub stroke: Option<Vec<(String, Fact)>>,
    meant: Option<Meant>,
    now: Option<Meant>,
}

impl Step {
    pub(super) fn writing(&self) -> Option<&str> {
        self.proof.as_ref()?.writing()
    }

    pub fn weigh(&mut self, now: Meant, trouble: Option<String>, own: bool) {
        let meant = self.meant.get_or_insert_with(|| now.clone());
        meant.adopt(&now, &self.deed.ids());
        if own && self.news.is_none() {
            meant.clone_from(&now);
        }
        let news = now.since(meant);
        self.news = news.map(|news| format!("changed since you queued this: {news}"));
        self.now = Some(now);
        self.trouble = trouble;
    }

    pub fn travelled(&mut self, entry: u64) {
        if let Some(meant) = &mut self.meant {
            meant.travelled(entry);
        }
    }

    fn fits(&self) -> bool {
        self.trouble.is_none() && self.news.is_none()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Owner {
    pub guest: usize,
    pub desk: EntityId,
}

#[derive(Clone, Debug)]
pub struct Batch {
    pub id: String,
    pub owner: Owner,
    pub task: String,
    pub steps: Vec<Step>,
    pub done: Vec<String>,
    pub count: usize,
}

#[derive(Clone)]
struct Ended {
    batch: String,
    guest: usize,
    answer: Answer,
    told: bool,
}

impl Batch {
    fn writing(&self) -> Option<&str> {
        self.steps.iter().find_map(Step::writing)
    }

    pub fn add(&mut self, at: usize, deed: Deed) {
        self.count += 1;
        let step = Step {
            id: format!("{}.{}", self.id, self.count),
            deed,
            trouble: None,
            news: None,
            proof: None,
            question: None,
            once: false,
            parts: vec![],
            stroke: None,
            meant: None,
            now: None,
        };
        self.steps.insert(at, step);
    }

    pub fn drop(&mut self, at: usize) {
        let step = self.steps.remove(at);
        self.done.extend(step.parts);
    }

    pub fn finishing_creation(&mut self) -> bool {
        let proof = self.steps.first().and_then(|step| step.proof.as_ref());
        if !proof.is_some_and(Proof::creating) {
            return false;
        }
        self.steps.truncate(1);
        true
    }

    fn landed(&self) -> String {
        let parts = self.steps.iter().flat_map(|step| &step.parts);
        let done: Vec<_> = self.done.iter().chain(parts).cloned().collect();
        match done.is_empty() {
            true if self
                .steps
                .iter()
                .any(|s| s.proof.is_some() || matches!(s.deed, Deed::Project(_))) =>
            {
                "Use `look` to check what changed.".into()
            }
            true => "Nothing was changed.".into(),
            false => done.join("\n"),
        }
    }
}

#[derive(Clone, Default)]
pub struct Queue {
    pub batches: Vec<Batch>,
    ended: VecDeque<Ended>,
    listeners: Rc<RefCell<Vec<oneshot::Sender<()>>>>,
}

fn said(text: String) -> Answer {
    Ok(vec![crate::mcp::Content::Text(text)])
}

impl Queue {
    pub fn listen(&self) -> oneshot::Receiver<()> {
        let (send, receive) = oneshot::channel();
        let mut listeners = self.listeners.borrow_mut();
        listeners.retain(|s| !s.is_canceled());
        listeners.push(send);
        receive
    }

    pub fn wake(&self) {
        for send in self.listeners.take() {
            let _ = send.send(());
        }
    }

    pub fn all(&self, guest: usize) -> impl Iterator<Item = &Batch> {
        self.batches
            .iter()
            .filter(move |batch| batch.owner.guest == guest)
    }

    pub fn of(&self, owner: Owner) -> impl Iterator<Item = &Batch> {
        self.batches
            .iter()
            .filter(move |batch| batch.owner == owner)
    }

    pub fn steps(&self, owner: Owner) -> impl Iterator<Item = &Step> {
        self.of(owner).flat_map(|batch| &batch.steps)
    }

    pub fn seat(&self, step: &str) -> Option<(usize, usize)> {
        let mut batches = self.batches.iter().enumerate();
        batches.find_map(|(at, batch)| {
            let place = batch.steps.iter().position(|own| own.id == step)?;
            Some((at, place))
        })
    }

    pub fn next(&self, owner: Owner) -> Option<&Step> {
        self.steps(owner).next()
    }

    pub fn step_mut(&mut self, step: &str) -> Option<&mut Step> {
        let (batch, at) = self.seat(step)?;
        Some(&mut self.batches[batch].steps[at])
    }

    fn own(&mut self, owner: Owner) -> impl Iterator<Item = &mut Step> {
        let own = self.batches.iter_mut();
        let own = own.filter(move |batch| batch.owner == owner);
        own.flat_map(|batch| &mut batch.steps)
    }

    pub fn alias(&self, owner: Owner, name: &str) -> Option<String> {
        let mut new = self.steps(owner).filter_map(|step| coming(&step.deed));
        let own = new.find(|own| own.id.is_none() && own.name == name)?;
        Some(own.alias?.to_owned())
    }

    pub fn arrive(&mut self, owner: Owner, name: &str, id: &str) {
        self.own(owner).for_each(|step| step.deed.arrive(name, id));
    }

    pub fn renew(&mut self, owner: Owner, names: &Names, editor: &super::Editor) {
        self.own(owner)
            .for_each(|step| step.deed.renew(names, editor));
        let steps = self.own(owner).filter(|step| step.proof.is_none());
        let made = steps.filter_map(|step| {
            let (base, name) = step.deed.makes()?;
            Some((base.to_owned(), name.clone()))
        });
        let made: Vec<_> = made.collect();
        let mut taken: Vec<_> = made.iter().map(|(_, name)| name.clone()).collect();
        for (base, old) in made.iter().filter(|(_, name)| names.find(name).is_some()) {
            let others: Vec<_> = taken.iter().map(String::as_str).collect();
            let new = names.free(base, &others);
            for step in self.own(owner) {
                step.deed.rename(old, &new);
                if let Some((_, name)) = step.deed.makes().filter(|(_, name)| *name == old) {
                    name.clone_from(&new);
                }
            }
            taken.push(new);
        }
    }

    pub fn pass(&mut self, step: &str, sign: Sign) {
        if let Some(step) = self.step_mut(step) {
            step.proof = Some(Proof::new(sign));
        }
    }

    pub fn passed(&self, owner: Owner) -> bool {
        self.steps(owner).any(|step| step.proof.is_some())
    }

    pub fn fits(&self, owner: Owner) -> bool {
        self.steps(owner).all(Step::fits)
    }

    pub fn land(&mut self, step: &str, told: String) {
        if let Some((batch, at)) = self.seat(step) {
            self.batches[batch].steps.remove(at);
            self.batches[batch].done.push(told);
        }
        self.sweep();
    }

    pub fn refuse(&mut self, step: &str, why: &str) {
        if let Some((at, _)) = self.seat(step) {
            let batch = self.batches.remove(at);
            self.end(&batch, Err(why.into()));
        }
    }

    pub fn reject(&mut self, step: &str, why: &str) {
        if let Some((at, _)) = self.seat(step) {
            let batch = self.batches.remove(at);
            self.end(&batch, Err(format!("{why}\n{}", batch.landed())));
        }
    }

    pub fn fail(&mut self, step: &str, why: &str) {
        self.fall(step, why, false);
    }

    pub fn fall(&mut self, step: &str, why: &str, late: bool) {
        let Some((at, own)) = self.seat(step) else {
            return;
        };
        let batch = self.batches.remove(at);
        let unsure = late && batch.steps[own].proof.is_some();
        let mut lines = batch.steps.iter().map(|step| step.deed.line());
        let first = lines.next().unwrap_or_default();
        let left: Vec<_> = lines.collect();
        let left = match left.is_empty() {
            true => String::new(),
            false => format!("\nNot played: {}.", left.join("; ")),
        };
        let told = match unsure {
            true => format!(
                "I couldn't tell whether “{first}” worked: {why} `look` before you send it again."
            ),
            false => format!("“{first}” didn't work: {why}"),
        };
        let told = format!("{told}\n{}{left}", batch.landed());
        self.end(&batch, Err(told));
    }

    pub fn sweep(&mut self) {
        while let Some(at) = self.batches.iter().position(|batch| batch.steps.is_empty()) {
            let batch = self.batches.remove(at);
            let told = batch.landed();
            self.end(&batch, said(told));
        }
    }

    pub fn stop(&mut self, matches: impl Fn(&mut Batch) -> bool, why: &str) {
        let stopped = self.batches.extract_if(.., |batch| matches(batch));
        for batch in stopped.collect::<Vec<_>>() {
            let left = batch
                .steps
                .iter()
                .map(|step| step.deed.line())
                .collect::<Vec<_>>();
            self.end(
                &batch,
                Err(format!(
                    "{why} {}\nUnfinished: {}.",
                    batch.landed(),
                    left.join("; ")
                )),
            );
        }
    }

    pub fn recall(&mut self, batch: &str) {
        let Some(at) = self.batches.iter().position(|own| own.id == batch) else {
            return;
        };
        let own = &mut self.batches[at];
        for step in (0..own.steps.len()).rev() {
            if own.steps[step].proof.is_none() {
                own.drop(step);
            }
        }
        if own.steps.is_empty() {
            let batch = self.batches.remove(at);
            let told = format!(
                "The request was cancelled, so Gemma took back the waiting steps. {}",
                batch.landed()
            );
            self.end(&batch, Err(told));
        }
    }

    fn end(&mut self, batch: &Batch, answer: Answer) {
        self.wake();
        self.ended.push_back(Ended {
            batch: batch.id.clone(),
            guest: batch.owner.guest,
            answer,
            told: false,
        });
        if self.ended.len() > KEPT {
            self.ended.pop_front();
        }
    }

    pub fn failure(&self, batch: &str) -> Option<String> {
        self.ended
            .iter()
            .find(|own| own.batch == batch)?
            .answer
            .as_ref()
            .err()
            .cloned()
    }

    pub fn ended(&mut self, batch: &str) -> Option<Answer> {
        let found = self.ended.iter_mut().find(|own| own.batch == batch)?;
        found.told = true;
        Some(found.answer.clone())
    }

    pub fn untold(&self, guest: usize) -> bool {
        let mut own = self.ended.iter().filter(|own| own.guest == guest);
        own.any(|own| !own.told)
    }

    pub fn results(&mut self, guest: usize) -> Vec<String> {
        let own = self.ended.iter_mut();
        own.filter(|own| own.guest == guest && !own.told)
            .map(|own| {
                own.told = true;
                match &own.answer {
                    Ok(parts) => {
                        let texts = parts.iter().filter_map(|part| match part {
                            crate::mcp::Content::Text(text) => Some(text.as_str()),
                            _ => None,
                        });
                        format!("{} is done:\n{}", own.batch, texts.collect::<String>())
                    }
                    Err(why) => format!("{} stopped. {why}", own.batch),
                }
            })
            .collect()
    }

    pub fn progress(&self, batch: &str) -> Option<String> {
        let batch = self.batches.iter().find(|own| own.id == batch)?;
        if let Some(text) = batch.writing() {
            return Some(text.into());
        }
        let done = batch.done.len();
        Some(format!(
            "Step {} of {}.",
            done + 1,
            done + batch.steps.len()
        ))
    }

    pub fn show(&self, owner: Owner) -> String {
        let mut text = String::new();
        for batch in self.all(owner.guest) {
            let elsewhere = if batch.owner == owner {
                ""
            } else {
                " (another project)"
            };
            text += &format!("{} to {}{elsewhere}:\n", batch.id, batch.task);
            for step in &batch.steps {
                text += &format!("  {} {}", step.id, step.deed.line());
                if !step.parts.is_empty() {
                    text += &format!("  (so far: {})", step.parts.join(" "));
                }
                if step.stroke.is_some() {
                    text += "  (so far: Started a drag.)";
                }
                if step.proof.is_some() {
                    text += "  (being played)";
                } else if let Some(trouble) = &step.trouble {
                    text += &format!("  <- no longer fits: {trouble}");
                } else if let Some(news) = &step.news {
                    text += &format!("  <- {news}");
                }
                text.push('\n');
            }
        }
        match text.is_empty() {
            true => "Your queue is empty.".into(),
            false => format!("Your queue:\n{}", text.trim_end()),
        }
    }

    pub fn size(&self, guest: usize) -> String {
        let mut size = match self
            .all(guest)
            .map(|batch| batch.steps.len())
            .sum::<usize>()
        {
            0 => "Your queue is empty.".into(),
            1 => "1 step of yours is queued.".into(),
            count => format!("{} of yours are queued.", words::count(count, "step")),
        };
        if let Some(text) = self.all(guest).find_map(Batch::writing) {
            size.push(' ');
            size += text;
        }
        size
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::{
            names::Side,
            scene::Card,
            step::{Fact, Spot, Whom},
        },
        *,
    };
    use crate::editor::history::Way;

    fn owner(guest: usize) -> Owner {
        Owner {
            guest,
            desk: EntityId::from(1),
        }
    }

    fn queue(batches: &[(usize, &[Deed])]) -> Queue {
        let mut queue = Queue::default();
        for (index, (guest, deeds)) in batches.iter().enumerate() {
            let mut batch = Batch {
                id: format!("q{}", index + 1),
                owner: owner(*guest),
                task: "count".into(),
                steps: vec![],
                done: vec![],
                count: 0,
            };
            for (at, deed) in deeds.iter().enumerate() {
                batch.add(at, deed.clone());
            }
            queue.batches.push(batch);
        }
        queue
    }

    #[test]
    fn a_step_keeps_what_it_was_meant_for_across_checks() {
        let place = Deed::Place {
            kind: "number".into(),
            stem: "number".into(),
            base: "Number".into(),
            name: "Number".into(),
            alias: None,
            beside: None,
            into: None,
        };
        let card = Whom {
            name: "Number".into(),
            id: None,
        };
        let part = Some((Side::Setting, "value".into(), "Value".into()));
        let what = Spot { card, part };
        let set = Deed::Set { what, to: 5.into() };
        let both = [place, set];
        let mut queue = queue(&[(1, &both), (2, &both)]);
        queue.arrive(owner(1), "Number", "a");
        let mut meant = queue.batches.iter().map(|own| own.steps[1].deed.clone());
        assert_eq!(meant.next().unwrap().ids(), ["a"]);
        assert!(meant.next().unwrap().ids().is_empty());

        let there = |value: &str| {
            let mut now = Meant::default();
            let part = (("Value".into(), Side::Setting), Fact::new(value, value));
            let card = Card {
                name: "Number".into(),
                parts: [part].into(),
                ..Card::default()
            };
            now.facts.cards.insert("a".into(), card);
            now
        };
        let weigh = |queue: &mut Queue, value: &str| {
            let step = queue.step_mut("q1.2").unwrap();
            step.weigh(there(value), None, false);
        };
        weigh(&mut queue, "0");
        assert!(queue.fits(owner(1)));
        weigh(&mut queue, "7");
        assert!(!queue.fits(owner(1)));
        assert!(queue.show(owner(1)).contains("Number.Value is 7, it was 0"));
        weigh(&mut queue, "7");
        assert!(!queue.fits(owner(1)));
        weigh(&mut queue, "8");
        assert!(!queue.fits(owner(1)));
        weigh(&mut queue, "0");
        assert!(queue.fits(owner(1)));
    }

    #[test]
    fn closing_a_project_only_keeps_the_step_that_closed_it() {
        let steps = [Deed::Project(super::super::project::Project::Chosen(
            super::super::project::Choice {
                tab: Some(1),
                path: "Untitled/workspace.json".into(),
                real: "Untitled/workspace.json".into(),
                stamp: None,
                name: "Untitled".into(),
            },
            super::super::project::Job::Close,
        ))];
        let mut hand = super::super::Hand {
            queue: queue(&[(1, &steps), (2, &steps)]),
            under: Some("q1.1".into()),
            ..Default::default()
        };
        hand.closed(owner(1).desk);
        assert_eq!(hand.queue.next(owner(1)).unwrap().id, "q1.1");
        assert!(hand.queue.next(owner(2)).is_none());
        assert!(matches!(hand.queue.ended("q2"), Some(Err(_))));
    }

    #[test]
    fn the_same_name_can_wait_in_two_projects() {
        let card = Whom {
            name: "Number".into(),
            id: None,
        };
        let deed = Deed::Point {
            at: Spot { card, part: None },
            say: None,
        };
        let steps = [deed];
        let mut queue = queue(&[(1, &steps), (1, &steps)]);
        queue.batches[1].owner.desk = EntityId::from(2);
        queue.batches[1].steps[0].trouble = Some("gone".into());
        queue.arrive(owner(1), "Number", "a");
        assert!(queue.batches[1].steps[0].deed.ids().is_empty());
        assert!(queue.fits(owner(1)));
        queue.batches[0].done.push("Added Number.".into());
        queue.batches[0].steps[0].parts.push("Pointed.".into());
        queue.pass("q1.1", Sign::Joined(Default::default()));
        let desk = owner(1).desk;
        queue.stop(|batch| batch.owner.desk == desk, "The project closed.");
        assert!(queue.next(owner(1)).is_none());
        assert_eq!(queue.all(1).next().unwrap().id, "q2");
        assert!(
            matches!(queue.ended("q1"), Some(Err(why)) if why.contains("Added Number.\nPointed."))
        );
    }

    #[test]
    fn what_a_step_has_done_stays_with_it_when_the_turn_ends() {
        let undo = Deed::Travel {
            way: Way::Undo,
            times: 2,
        };
        let mut queue = queue(&[(1, &[undo.clone(), undo])]);
        let there = |entries: &[u64]| Meant {
            entries: entries.iter().map(|id| (*id, "add")).collect(),
            ..Meant::default()
        };
        let step = queue.step_mut("q1.1").unwrap();
        step.weigh(there(&[2, 1]), None, false);
        step.parts.push("Undone: add.".into());
        step.travelled(2);
        step.weigh(there(&[1]), None, false);
        assert!(queue.fits(owner(1)));
        queue
            .step_mut("q1.1")
            .unwrap()
            .weigh(there(&[3]), None, false);
        assert!(!queue.fits(owner(1)));

        queue.pass("q1.2", Sign::Joined(Default::default()));
        queue.recall("q1");
        assert_eq!(queue.steps(owner(1)).count(), 1);
        assert!(queue.passed(owner(1)));
        let undo = queue.next(owner(1)).unwrap().deed.clone();
        queue.batches[0].add(1, undo);
        assert_eq!(queue.batches[0].steps[1].id, "q1.3");
        queue.land("q1.2", "Done.".into());
        queue.recall("q1");
        let Some(Err(told)) = queue.ended("q1") else {
            panic!("it is still queued");
        };
        assert!(told.contains("Undone: add.\nDone."));
    }
}
