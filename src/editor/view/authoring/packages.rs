use super::{
    palette::{CREASE, YELLOW},
    *,
};
use crate::editor::{
    packages::{Action, module_path, module_stands},
    sources::{editable, split},
    view::{
        menu::{Choice, Item},
        popup::Face,
    },
};

const REVIEW: f32 = 180.;

#[derive(Clone, Copy, PartialEq)]
pub(in crate::editor::view) enum Want {
    Package,
    Copy,
    Dependency,
    Version,
    File,
}

impl Want {
    pub fn hint(self) -> &'static str {
        match self {
            Self::Package => "@studio/filters",
            Self::Copy => "Name of your copy",
            Self::Dependency => "npm name, folder or .tgz",
            Self::Version => "1.0.0",
            Self::File => "trig.ts",
        }
    }

    pub fn title(self, owner: &str) -> String {
        match self {
            Self::Package => "New package".into(),
            Self::Copy => format!("Copy {owner}"),
            Self::Dependency if owner.is_empty() => "Add a package".into(),
            Self::Dependency => format!("Add a package to {owner}"),
            Self::Version => format!("Version of {owner}"),
            Self::File => "New file".into(),
        }
    }

    pub fn verb(self) -> &'static str {
        match self {
            Self::Package | Self::File => "Make",
            Self::Copy => "Copy",
            Self::Dependency => "Add",
            Self::Version => "Set",
        }
    }
}

struct Heir {
    card: String,
    stem: String,
    made: bool,
}

#[derive(Default)]
pub(super) struct State {
    running: Option<Action>,
    heir: Option<Heir>,
    review: Option<String>,
    pub report: Option<String>,
}

impl Editor {
    pub(in crate::editor::view) fn manage(&mut self, action: Action) {
        if !self.worker.managing() {
            self.authoring.packages.running = Some(action.clone());
            self.worker.queue(Edit::Package(action));
        }
    }

    pub(in crate::editor::view) fn ask_package(&mut self, action: Action, at: Pos) {
        self.authoring.packages.review = None;
        if let Action::Publish(name) = &action {
            self.manage(Action::Review(name.clone()));
        }
        self.open_popup(at, Face::Question(action, 0));
    }

    pub(in crate::editor::view) fn package_answers(&self, action: &Action) -> usize {
        let ready = self.authoring.packages.review.is_some();
        if ready || !matches!(action, Action::Publish(_)) {
            2
        } else {
            1
        }
    }

    pub(in crate::editor::view) fn answer_package(
        &mut self,
        answer: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(Face::Question(action, _)) = self.popup.as_ref().map(|popup| &popup.face)
            && answer == 1
        {
            self.manage(action.clone());
        }
        self.shut_popup(window, cx);
    }

    pub(in crate::editor::view) fn package_question(
        &self,
        action: &Action,
        at: usize,
        cx: &Context<Self>,
    ) -> Div {
        let (title, note, verb) = match action {
            Action::Publish(name) => (
                format!("Publish {name}?"),
                "Everyone who can read the npm registry gets these files.",
                "Publish",
            ),
            Action::Remove { dependency, .. } => (
                format!("Remove {dependency}?"),
                "Its nodes stay on the canvas and work again when it is back.",
                "Remove",
            ),
            _ => return div(),
        };
        let ready = self.package_answers(action) > 1;
        let press = |answer| {
            move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                this.answer_package(answer, window, cx);
            }
        };
        let loses = matches!(action, Action::Remove { .. });
        let face = if loses { palette::RED } else { YELLOW };
        let cancel = answer(button("Cancel", CREASE, cx, press(0)), at == 0);
        let agree = answer(button(verb, face, cx, press(1)), at == 1);
        let agree = agree.when(loses, |s| s.ml_auto());
        let review = match &self.authoring.packages.review {
            Some(text) if matches!(action, Action::Publish(_)) => Some(text.clone()),
            _ => (!ready).then(|| "Collecting the files".into()),
        };
        let answers = std::iter::once(cancel).chain(ready.then_some(agree));
        wide_slip(QUESTION)
            .child(headline(title))
            .child(said(note))
            .children(review.map(|text| {
                said(text)
                    .id("review")
                    .max_h(px(REVIEW))
                    .overflow_y_scroll()
            }))
            .child(buttons().children(answers))
    }

    pub(in crate::editor::view) fn package_named(
        &mut self,
        want: Want,
        owner: String,
        card: Option<String>,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let action = match want {
            Want::Package => Action::Create(name),
            Want::Version => Action::Version {
                owner,
                version: name,
            },
            Want::Dependency => Action::Install { owner, spec: name },
            Want::Copy => Action::Fork {
                package: owner,
                name,
            },
            Want::File => {
                let project = &self.worker.snapshot.project;
                match module_path(project, &owner, &name) {
                    Ok(path) if !module_stands(project, &path) => {
                        self.shut_popup(window, cx);
                        self.edit_file(path, window, cx);
                    }
                    Ok(_) => self.refuse(format!("There is already a file {name}.")),
                    Err(error) => self.refuse(error),
                }
                return cx.notify();
            }
        };
        self.shut_popup(window, cx);
        if !self.worker.managing() {
            self.authoring.packages.heir = card.and_then(|card| self.heir(card, &action));
            if let Action::Fork { package, .. } = &action
                && self.authoring.draft.take().is_some()
            {
                self.open_packages(window, cx);
                self.show_package(Some(package.clone()), cx);
            }
        }
        self.manage(action);
        cx.notify();
    }

    pub(in crate::editor::view) fn package_choices(&self, owner: &str, name: &str) -> Vec<Choice> {
        let project = &self.worker.snapshot.project;
        let package = project.packages.get(name);
        let (root, own) = (name.is_empty(), editable(project, name));
        let free = !self.worker.managing();
        let ask = |want, text: &str| {
            Choice::new(Item::Ask(want, name.to_owned()), text).able(free || want == Want::File)
        };
        let run = |action, text: &str| Choice::new(Item::Package(action), text).able(free);
        let sure = |action, text: &str| Choice::new(Item::Sure(action), text).able(free);
        let begun = (project.manifests).contains_key(&project.root.join("package.json"));
        let (mut new, mut ways, mut last) = (vec![], vec![], vec![]);
        if own {
            let home = match root {
                true => Destination::New,
                false => Destination::NewIn(name.to_owned()),
            };
            new.push(Choice::new(Item::NewNode(home), "New node"));
            new.push(ask(Want::File, "New file"));
            new.push(ask(Want::Dependency, "Add package"));
        }
        if root {
            new.push(ask(Want::Package, "New package"));
            if begun {
                ways.push(run(Action::Tree, "Show all uses"));
                ways.push(run(Action::Restore, "Restore packages"));
            }
        } else if let Some(package) = package {
            if own {
                let version = ask(Want::Version, "Version").side(Some(package.version.clone()));
                ways.push(version);
                ways.push(run(Action::Pack(name.to_owned()), "Export"));
                ways.push(sure(Action::Publish(name.to_owned()), "Publish"));
            } else {
                ways.push(ask(Want::Copy, "Make a copy"));
            }
            if begun && package.dir.starts_with(&project.root) {
                ways.push(run(Action::Why(name.to_owned()), "Show uses"));
            }
        } else {
            ways.push(run(Action::Restore, "Restore"));
        }
        let needs = match owner {
            "" => Some(&project.dependencies),
            owner => project.packages.get(owner).map(|owner| &owner.dependencies),
        };
        let version = needs.and_then(|needs| needs.get(name));
        if let Some(version) = version.filter(|_| editable(project, owner)) {
            let (owner, dependency) = (owner.to_owned(), name.to_owned());
            let update = Action::Update {
                owner: owner.clone(),
                dependency: dependency.clone(),
            };
            if !version.starts_with("workspace:") {
                last.push(run(update, "Update"));
            }
            last.push(sure(Action::Remove { owner, dependency }, "Remove"));
        } else if owner.is_empty() && project.workspaces.contains_key(name) {
            let add = Action::Install {
                owner: String::new(),
                spec: name.to_owned(),
            };
            last.push(run(add, "Add to project"));
        }
        [new, ways, last].into_iter().flatten().collect()
    }

    pub(in crate::editor::view) fn move_choices(&self, kind: &str, stem: &str) -> Vec<Choice> {
        let packages = self.worker.snapshot.project.packages.iter();
        let others = packages.filter(|(name, package)| package.editable && **name != split(stem).0);
        let choices = others.map(|(name, _)| {
            let action = Action::Move {
                kind: kind.to_owned(),
                target: name.clone(),
            };
            let choice = Choice::new(Item::Package(action), format!("Move to {name}"));
            choice.able(!self.worker.managing())
        });
        choices.collect()
    }
}

impl Editor {
    pub(super) fn draft_origin(&self, dest: &Destination) -> Option<draft::Origin> {
        let project = &self.worker.snapshot.project;
        let root = project.root.clone();
        let mut known = true;
        let (path, owner) = match dest {
            Destination::New => (root.join("nodes/draft.ts"), ""),
            Destination::NewIn(name) => (project.packages.get(name)?.dir.join("draft.ts"), &**name),
            Destination::File { path, expected } => {
                let node = node_at(&self.worker.library, project, path);
                let mut packages = project.packages.iter();
                let package = packages.find(|(_, package)| path.starts_with(&package.dir));
                let owner = match (node, package) {
                    (Some((_, node)), _) => split(&node.stem).0,
                    (None, Some((owner, _))) => owner,
                    (None, None) => "",
                };
                known = node.is_some()
                    || expected.is_none()
                    || match package {
                        Some((_, package)) => package.modules.contains(path),
                        None => {
                            path.starts_with(root.join("modules")) && project.modules.contains(path)
                        }
                    };
                (path.clone(), owner)
            }
            _ => return None,
        };
        Some(draft::Origin {
            path,
            root,
            owner: owner.to_owned(),
            editable: editable(project, owner) && known,
        })
    }

    pub(super) fn open_import(
        &mut self,
        path: &std::path::Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let error = if self
            .authoring
            .draft
            .iter()
            .chain(&self.authoring.history)
            .any(|d| d.read(cx).origin.as_ref().is_some_and(|o| o.path == path))
        {
            "This file is already open. Use Back to return to it."
        } else if !gemma::project::module_file(path) {
            "This import is not JavaScript or TypeScript."
        } else if !path.is_file() {
            "This file has moved. Refresh the imports list."
        } else {
            return self.edit_file(path.to_owned(), window, cx);
        };
        if let Some(draft) = &self.authoring.draft {
            draft.update(cx, |d, cx| d.reject(error.into(), cx));
        }
    }

    fn heir(&self, card: String, action: &Action) -> Option<Heir> {
        let Action::Fork { name, .. } = action else {
            return None;
        };
        let (_, id) = split(&self.node_definition(&card)?.stem);
        Some(Heir {
            stem: format!("{name}#{id}"),
            card,
            made: false,
        })
    }

    pub(super) fn meet_copy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let heir = self.authoring.packages.heir.as_ref();
        let Some(Heir { card, stem, .. }) = heir.filter(|heir| heir.made) else {
            return;
        };
        let card = card.clone();
        let mut library = self.worker.library.iter();
        let found = library.find(|(_, node)| node.listed && node.stem == *stem);
        let Some(kind) = found.map(|(kind, _)| kind.clone()) else {
            if self.worker.settled() {
                self.authoring.packages.heir = None;
            }
            return;
        };
        self.authoring.packages.heir = None;
        if self.worker.snapshot.node(&card).is_none() {
            return;
        }
        self.worker.queue(Edit::Wear(card.clone(), kind.clone()));
        if self.picker.is_some() && self.popup.is_none() && !self.authoring.editing() {
            self.leave_picker();
            self.edit_node(&kind, Some(card), window, cx);
        }
    }

    pub(in crate::editor) fn package_result(&mut self, cx: &mut Context<Self>) {
        let Some(result) = self.worker.package_message.take() else {
            return;
        };
        for draft in self.authoring.draft.iter().chain(&self.authoring.history) {
            if draft.read(cx).installing {
                return draft.update(cx, |d, cx| d.install_result(result, cx));
            }
        }
        let state = &mut self.authoring.packages;
        let action = state.running.take();
        cx.notify();
        match (action, result) {
            (Some(Action::Review(_)), Ok(text)) => state.review = Some(text),
            (Some(Action::Tree | Action::Why(_)), Ok(text)) => state.report = Some(text),
            (action, Ok(text)) => {
                if let Some(Action::Create(name) | Action::Fork { name, .. }) = action {
                    state.report = None;
                    if let Some(heir) = &mut state.heir {
                        heir.made = true;
                    }
                    self.show_package(Some(name), cx);
                }
                self.say(None, text, cx);
            }
            (action, Err(error)) => {
                state.heir = None;
                if matches!(action, Some(Action::Review(_))) {
                    self.popup = None;
                }
                self.refuse_at(None, error);
            }
        }
    }
}
