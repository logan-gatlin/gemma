mod cards;
mod flow;
mod menu;
mod path;

use super::{
    Deed, Hand, Owner, Sight, Step, Tabs,
    project::{Job, Project},
    step::CODE,
};
use crate::editor::{
    display::Language, hand::Grasp, projects::home, sources::Paths, view::files::Errand,
};
use cards::unknown;
use flow::end;
use gemma::trust;
use gpui::{App, Context, EntityId, Window};
use path::{address, file, inside};
use std::path::{Path, PathBuf};

const REFUSED: &str =
    "The user refused this step, so continue without it until they send a new message in Gemma.";

#[derive(Clone, Debug)]
pub(in crate::editor) struct Question {
    pub step: String,
    pub guest: usize,
    pub text: String,
    project: Option<(PathBuf, String)>,
}

impl Question {
    pub fn once(&self) -> bool {
        self.project.is_none()
    }

    fn current(&self, root: Option<&Path>) -> bool {
        match (&self.project, root) {
            (None, None) => true,
            (Some((folder, id)), Some(root)) => {
                folder == root && trust::identity(root).as_ref() == Some(id)
            }
            _ => false,
        }
    }
}

impl Hand {
    pub fn question(&self, desk: EntityId) -> Option<&Question> {
        let first = self.queue.batches.iter().find(|b| b.owner.desk == desk)?;
        first.steps.first()?.question.as_ref()
    }

    fn ask(&mut self, owner: Owner, step: &str, root: Option<&Path>, text: String) {
        let project = root.and_then(|root| Some((root.to_owned(), trust::identity(root)?)));
        if root.is_some() && project.is_none() {
            self.queue.reject(step, "The project folder is missing.");
            return;
        }
        if let Some(own) = self.queue.step_mut(step) {
            own.question = Some(Question {
                step: step.into(),
                guest: owner.guest,
                text,
                project,
            });
            self.queue.wake();
        }
    }

    fn written(&mut self, desk: EntityId) {
        self.queue.stop(
            |batch| batch.owner.desk == desk && batch.steps.iter().any(|s| s.question.is_some()),
            "The user wrote a message instead of answering. You can ask again.",
        );
    }

    fn decide(&mut self, desk: EntityId, root: Option<&Path>, step: &str, yes: bool) {
        if crate::touch::guest() {
            return;
        }
        let Some(question) = self.question(desk).filter(|q| q.step == step) else {
            return;
        };
        if !question.current(root) {
            self.queue
                .reject(step, "The project changed before the user answered.");
            return;
        }
        let project = question.project.clone();
        if let Some(root) = root {
            trust::answer_ai(root, Some(yes));
        } else {
            self.home_refused = !yes;
        }
        let mut refused = vec![];
        for batch in &mut self.queue.batches {
            for own in &mut batch.steps {
                let Some(q) = &own.question else { continue };
                let same = project.is_some() && q.project == project;
                if own.id == step || same || (!yes && project.is_none() && q.once()) {
                    if yes {
                        own.question = None;
                        own.once = root.is_none();
                    } else {
                        refused.push(own.id.clone());
                        break;
                    }
                }
            }
        }
        for id in refused {
            self.queue.refuse(&id, REFUSED);
        }
        self.queue.wake();
    }
}

impl Tabs {
    fn permission_root<'a>(&self, cx: &'a App) -> Option<&'a Path> {
        let worker = &self.front.read(cx).worker;
        (!self.at_home() && !worker.waiting()).then_some(worker.snapshot.project.root.as_path())
    }

    pub(in crate::editor) fn answer_permission(
        &mut self,
        step: &str,
        yes: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let root = self.permission_root(cx);
        self.hand.decide(self.front.entity_id(), root, step, yes);
        self.resume(window, cx);
        cx.notify();
    }

    pub(super) fn new_message(&mut self, cx: &App) {
        self.hand.written(self.front.entity_id());
        if let Some(root) = self.permission_root(cx) {
            if trust::ai(root) == Some(false) {
                trust::answer_ai(root, None);
            }
        } else {
            self.hand.home_refused = false;
        }
    }

    pub(crate) fn waiting_for_permission(&self, guest: usize) -> Option<String> {
        let batch = self.hand.queue.all(guest).next()?;
        let q = self.hand.question(batch.owner.desk)?;
        let room = self.hand.running.get(&batch.id)?.0;
        let where_to = self
            .title_of(room)
            .map_or_else(|| "the start page".into(), |n| format!("“{n}”"));
        Some(format!(
            "{} Waiting for the user to answer in the Gemma chat for {where_to}. Only they can.",
            q.text
        ))
    }

    pub(super) fn permitted(&mut self, owner: Owner, step: &Step, cx: &App) -> bool {
        if step.once {
            return true;
        }
        let root = self.permission_root(cx);
        let answer = root.map_or(self.hand.home_refused.then_some(false), trust::ai);
        if answer == Some(true) {
            return true;
        }
        let Some(action) = self.sight(owner, &[], cx).permission(&step.deed, self) else {
            return true;
        };
        if answer == Some(false) {
            self.hand.queue.refuse(&step.id, REFUSED);
            return false;
        }
        let Some(seat) = self.hand.seat(owner.guest) else {
            return false;
        };
        let text = format!("{} wants to {action}.", label(&seat.name));
        self.hand.ask(owner, &step.id, root, text);
        false
    }
}

fn code(what: &super::Spot, controls: &[Grasp]) -> Option<String> {
    let page = controls.iter().any(|control| {
        matches!(control,
        Grasp::Page(key, Language::JavaScript | Language::TypeScript) if key == what.key())
    });
    (what.key() == CODE || page).then(|| format!("write code for {}", label(&what.card.name)))
}

fn label(name: &str) -> String {
    let name = name.replace(
        |c: char| c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'),
        " ",
    );
    super::limited(name, 72)
}

impl Sight<'_> {
    fn root(&self) -> &Path {
        &self.editor.worker.snapshot.project.root
    }

    fn project_path(&self, source: &Path, path: &Path, writing: bool) -> Option<String> {
        let path = source.join(path);
        if writing {
            let path = Errand::Save.finish(path);
            if home::portable(source) && home::claimed(&path).is_ok_and(|target| target.is_some()) {
                return source
                    .join("bun.lock")
                    .is_file()
                    .then(|| "install packages in a new copy of this project".into());
            }
            return file(self.root(), &path, true);
        }
        if !home::known().is_some_and(|home| inside(&home, &path)) {
            if self.editor.at_home() {
                return Some(format!(
                    "open “{}” outside your projects folder",
                    label(&path.to_string_lossy())
                ));
            }
            if let Some(why) = file(self.root(), &path, false) {
                return Some(why);
            }
        }
        let root = Paths::of(&path, None).root;
        (trust::opens(&path, &root) && gemma::Project::needs_packages(&root))
            .then(|| "install packages when opening a project".into())
    }

    fn project_permission(&self, project: &Project, tabs: &Tabs) -> Option<String> {
        match project {
            Project::File(path) => self.project_path(self.root(), path, false),
            Project::Chosen(target, Job::Open) if target.tab.is_none() => {
                self.project_path(self.root(), &target.path, false)
            }
            Project::Chosen(target, Job::SaveAs(path)) => {
                let tab = tabs.open.iter().find(|tab| Some(tab.id) == target.tab);
                let editor = tab.and_then(|tab| tab.editor.as_ref());
                let source = editor.map_or_else(
                    || Paths::of(&target.path, None).root,
                    |editor| editor.read(self.cx).worker.snapshot.project.root.clone(),
                );
                self.project_path(&source, path, true)
            }
            Project::New(_)
            | Project::Start
            | Project::Chosen(
                _,
                Job::Open | Job::Close | Job::Rename(_) | Job::Duplicate | Job::Trash,
            ) => None,
        }
    }

    fn permission(&self, deed: &Deed, tabs: &Tabs) -> Option<String> {
        let slot = |slot: &super::slots::Slot| match slot.host.id.as_deref() {
            Some(host) => self.input(host, &slot.field, None),
            None => unknown(),
        };
        let current = || self.browser(self.editor.open_group().unwrap_or(""));
        match deed {
            Deed::Project(project) => self.project_permission(project, tabs),
            Deed::Set { what, to } => {
                let key = what.key();
                let Some(id) = what.card.id.as_deref() else {
                    return unknown();
                };
                let Some(controls) = self.editor.grasps(id) else {
                    return unknown();
                };
                if self.editor.setting(what).as_ref() == Some(to) {
                    return None;
                }
                if let Some(why) = code(what, &controls) {
                    return Some(why);
                }
                let owns = || controls.iter().filter(|g| g.sets(key));
                if owns().any(|g| matches!(g, Grasp::Page(_, Language::Wgsl))) {
                    return None;
                }
                let Ok(value) = self.editor.goal(id, key, to) else {
                    return unknown();
                };
                if owns().any(|g| matches!(g, Grasp::File { .. }))
                    && !self
                        .spec(&what.card)
                        .is_some_and(|spec| spec.files.iter().any(|slot| slot.key == key))
                    && let Some(why) = address(self.root(), &value, false)
                {
                    return Some(why);
                }
                self.input(id, key, Some(&value))
            }
            Deed::Place { kind, into, .. } => self
                .kind_permission(kind)
                .or_else(|| into.as_ref().and_then(slot))
                .or_else(current),
            Deed::Move { into, .. } => into.as_ref().and_then(slot),
            Deed::Drop { into, .. } => into
                .as_ref()
                .and_then(|card| self.browser(card.id.as_deref()?))
                .or_else(current),
            Deed::Connect { to, .. } => match to.end() {
                Some(to) => self.inputs(vec![(to, None)]),
                None => unknown(),
            },
            Deed::Drag { what, .. } => match what.card.id.as_deref() {
                Some(id) => self.input(id, what.key(), None),
                None => unknown(),
            },
            Deed::Press { card, button } => {
                let Some(id) = card.id.as_deref() else {
                    return unknown();
                };
                let Ok((_, grasp)) = self.editor.button(id, &card.name, button) else {
                    return unknown();
                };
                match grasp {
                    Grasp::Button {
                        resize: Some(_), ..
                    } => None,
                    Grasp::Button { sets, .. } if !sets.is_empty() => {
                        self.inputs(sets.iter().map(|key| (end(id, key), None)).collect())
                    }
                    _ => self.input(id, "", None),
                }
            }
            Deed::Menu(menu) => self.menu_permission(menu),
            Deed::Travel { way, times } => self.history_permission(*way, *times),
            Deed::Go(_) | Deed::View(_) | Deed::Point { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::hand::{Batch, Of, Side, Spot, step::Whom};

    fn writing(root: &Path) -> (Hand, Owner) {
        let owner = Owner {
            desk: EntityId::from(1),
            guest: 1,
        };
        let mut batch = Batch {
            id: "q1".into(),
            owner,
            task: "Write code".into(),
            steps: vec![],
            done: vec![],
            count: 0,
        };
        let what = Spot {
            card: Whom {
                name: "Clouds".into(),
                id: Some("clouds".into()),
            },
            part: Some((Side::Setting, CODE.into(), CODE.into())),
        };
        let deed = Deed::Set {
            what,
            to: "export default class {}".into(),
        };
        batch.add(0, deed);
        batch.add(1, Deed::View(Of::Paper));
        let mut hand = Hand::default();
        hand.queue.batches.push(batch);
        let step = hand.queue.next(owner).unwrap().clone();
        let Deed::Set { what, .. } = step.deed else {
            unreachable!()
        };
        let action = code(&what, &[]).unwrap();
        hand.ask(owner, &step.id, Some(root), action);
        (hand, owner)
    }

    #[test]
    fn code_and_the_rest_of_its_batch_wait_for_the_person() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let (mut hand, owner) = writing(root);
        assert_eq!(hand.next(owner.desk), None);
        assert_eq!(hand.queue.steps(owner).count(), 2);
        assert_eq!(trust::ai(root), None);
        hand.decide(owner.desk, Some(root), "q1.1", true);
        assert_eq!(hand.next(owner.desk), Some(owner.guest));
        assert_eq!(hand.queue.next(owner).unwrap().id, "q1.1");
        assert_eq!(trust::ai(root), Some(true));
    }

    #[test]
    fn one_answer_settles_every_guest_in_the_project() {
        for answer in [Some(true), Some(false), None] {
            let dir = tempfile::tempdir().unwrap();
            let root = dir.path();
            let (mut hand, owner) = writing(root);
            for (id, guest) in [("q2", 2), ("q3", 1)] {
                let mut batch = hand.queue.batches[0].clone();
                batch.id = id.into();
                batch.owner.guest = guest;
                for (index, step) in batch.steps.iter_mut().enumerate() {
                    step.id = format!("{id}.{}", index + 1);
                }
                let step = batch.steps[0].id.clone();
                let other = batch.owner;
                hand.queue.batches.push(batch);
                hand.ask(other, &step, Some(root), "Write code".into());
            }
            match answer {
                Some(yes) => hand.decide(owner.desk, Some(root), "q1.1", yes),
                None => hand.written(owner.desk),
            }
            assert_eq!(trust::ai(root), answer);
            assert!(hand.question(owner.desk).is_none());
            if answer == Some(true) {
                assert_eq!(hand.queue.batches.len(), 3);
                for batch in &hand.queue.batches {
                    assert!(batch.steps.iter().all(|s| s.question.is_none()));
                }
            } else {
                assert!(hand.queue.batches.is_empty());
                for id in ["q1", "q2", "q3"] {
                    let why = hand.queue.failure(id).unwrap();
                    assert!(why.contains(if answer.is_some() {
                        "refused"
                    } else {
                        "wrote a message"
                    }));
                }
            }
        }
    }

    #[test]
    fn a_guest_cannot_answer_either_way() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let (mut hand, owner) = writing(root);
        crate::touch::by_guest(|| {
            for answer in [true, false] {
                hand.decide(owner.desk, Some(root), "q1.1", answer);
            }
        });
        assert!(hand.question(owner.desk).is_some());
        assert_eq!(trust::ai(root), None);
        assert_eq!(hand.next(owner.desk), None);
    }
}
