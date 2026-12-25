use super::*;
use crate::editor::{
    packages::{Action, module_path},
    sources::{editable, split},
    view::{
        menu::{Choice, Item, Line, Whose, paragraphs},
        popup::Face,
        stash::Thing,
    },
};

const LIST: f32 = 224.;
const LIST_PAD: f32 = 10.;
const ROW_PAD: f32 = 11.;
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

#[derive(Default)]
pub(super) struct Panel {
    pub open: bool,
    owner: String,
    running: Option<Action>,
    review: Option<String>,
    report: Option<String>,
}

fn section(title: &str) -> Div {
    muted(title).mt(px(12.)).px(px(ROW_PAD)).text_size(px(12.))
}

fn item() -> Div {
    row()
        .flex_none()
        .h(px(32.))
        .px(px(ROW_PAD))
        .gap(px(9.))
        .rounded(px(6.))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(LIT)))
}

fn menu(row: Div, cx: &Context<Editor>, whose: impl Fn() -> Whose + 'static) -> Div {
    row.on_mouse_down(
        MouseButton::Right,
        cx.listener(move |this, e: &MouseDownEvent, window, cx| {
            cx.stop_propagation();
            this.open_choices(whose(), e.position, window, cx);
        }),
    )
}

impl Editor {
    pub(in crate::editor::view) fn open_packages(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.authoring.packages.open = true;
        self.show_package(String::new(), window, cx);
    }

    fn show_package(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        let state = &mut self.authoring.packages;
        state.owner = name;
        state.report = None;
        self.focus.focus(window, cx);
        cx.notify();
    }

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
        let cancel = answer(button("Cancel", false, cx, press(0)), at == 0, false);
        let agree = answer(button(verb, false, cx, press(1)), at == 1, true);
        let review = match &self.authoring.packages.review {
            Some(text) if matches!(action, Action::Publish(_)) => Some(text.clone()),
            _ => (!ready).then(|| "Collecting the files".into()),
        };
        let answers = std::iter::once(cancel).chain(ready.then_some(agree));
        panel(340.)
            .child(label(title))
            .child(muted(note))
            .children(review.map(|text| {
                muted(text)
                    .id("review")
                    .max_h(px(REVIEW))
                    .overflow_y_scroll()
            }))
            .child(buttons().children(answers))
    }

    pub(super) fn package_key(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if key != "escape" {
            return false;
        }
        if self.authoring.packages.report.take().is_none() {
            self.focus_picker(window, cx);
        }
        true
    }

    pub(in crate::editor::view) fn package_named(
        &mut self,
        want: Want,
        owner: String,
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
                match module_path(&self.worker.snapshot.project, &owner, &name) {
                    Ok(path) if !path.exists() => {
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
        self.manage(action);
        cx.notify();
    }

    pub(in crate::editor::view) fn package_lines(&self, owner: &str, name: &str) -> Vec<Line> {
        let project = &self.worker.snapshot.project;
        let package = project.packages.get(name);
        let (root, own) = (name.is_empty(), editable(project, name));
        let free = !self.worker.managing();
        let ask = |want, text: &str| {
            Choice::new(Item::Ask(want, name.to_owned()), text).able(free || want == Want::File)
        };
        let run = |action, text: &str| Choice::new(Item::Package(action), text).able(free);
        let sure = |action, text: &str| Choice::new(Item::Sure(action), text).able(free);
        let (mut new, mut ways, mut last) = (vec![], vec![], vec![]);
        if own {
            let home = match root {
                true => Destination::New,
                false => Destination::NewIn(name.to_owned()),
            };
            new.push(Choice::new(Item::NewNode(home), "New node"));
            new.push(ask(Want::File, "New file…"));
            new.push(ask(Want::Dependency, "Add package…"));
        }
        if root {
            new.push(ask(Want::Package, "New package…"));
            ways.push(run(Action::Tree, "Show what uses what"));
            ways.push(run(Action::Restore, "Restore packages"));
        } else if let Some(package) = package {
            if own {
                let version = ask(Want::Version, "Version…").side(Some(package.version.clone()));
                ways.push(version);
                ways.push(run(Action::Pack(name.to_owned()), "Export"));
                ways.push(sure(Action::Publish(name.to_owned()), "Publish…"));
            } else {
                ways.push(ask(Want::Copy, "Make a copy to edit…"));
            }
            ways.push(run(Action::Why(name.to_owned()), "Show what uses it"));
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
            last.push(sure(Action::Remove { owner, dependency }, "Remove…"));
        } else if owner.is_empty() && project.workspaces.contains_key(name) {
            let add = Action::Install {
                owner: String::new(),
                spec: name.to_owned(),
            };
            last.push(run(add, "Add to project"));
        }
        let lines = |part: Vec<Choice>| part.into_iter().map(Line::from).collect();
        paragraphs([new, ways, last].map(lines))
    }

    pub(in crate::editor::view) fn move_lines(&self, kind: &str, stem: &str) -> Vec<Line> {
        let packages = self.worker.snapshot.project.packages.iter();
        let others = packages.filter(|(name, package)| package.editable && **name != split(stem).0);
        let lines = others.map(|(name, _)| {
            let action = Action::Move {
                kind: kind.to_owned(),
                target: name.clone(),
            };
            let choice = Choice::new(Item::Package(action), format!("Move to {name}"));
            choice.able(!self.worker.managing()).into()
        });
        lines.collect()
    }

    fn package_contents(&self, owner: &str, cx: &Context<Self>) -> Div {
        let project = &self.worker.snapshot.project;
        let package = project.packages.get(owner);
        let root = owner.is_empty();
        let mut body = column().gap(px(2.)).px(px(10.)).py(px(12.));
        if !root && package.is_none() {
            let missing = project.dependencies.contains_key(owner);
            let text = if missing { "Missing." } else { "Not in use." };
            return body.child(muted(text).px(px(ROW_PAD)));
        }
        let shelf = project.labels.get(owner).map(|shelf| {
            let lines = [&shelf.name, &shelf.description].into_iter();
            let lines = lines.filter(|text| !text.is_empty() && *text != owner);
            lines.cloned().collect::<Vec<_>>().join("  ·  ")
        });
        if let Some(shelf) = shelf.filter(|shelf| !shelf.is_empty()) {
            body = body.child(muted(shelf).px(px(ROW_PAD)).text_size(px(13.)));
        }
        let library = self.worker.library.iter();
        let mut nodes = library
            .filter(|(_, entry)| entry.listed && split(&entry.stem).0 == owner)
            .peekable();
        if nodes.peek().is_some() {
            body = body.child(section("Nodes"));
        }
        for (kind, entry) in nodes {
            let placed = &self.worker.snapshot.graph.nodes;
            let placed = placed.iter().filter(|node| node.kind == *kind).count();
            let (place, thing) = (kind.clone(), kind.clone());
            let line = item()
                .child(gpui::img(entry.icon.clone()).size(px(16.)).flex_none())
                .child(label(entry.metadata.name.clone()).flex_1().truncate())
                .when(placed > 0, |s| s.child(muted(format!("{placed} placed"))))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.place(&place, None, window, cx);
                    }),
                );
            let whose = move || Whose::Thing(Thing::Node(thing.clone()));
            body = body.child(menu(line, cx, whose));
        }
        let modules = package.map_or(&project.modules, |package| &package.modules);
        let mut files = modules
            .iter()
            .filter(|_| editable(project, owner))
            .filter(|file| !root || file.starts_with(project.root.join("modules")))
            .peekable();
        if files.peek().is_some() {
            body = body.child(section("Shared files"));
        }
        let home = package.map_or(&project.root, |package| &package.dir);
        for file in files {
            let (path, target) = (file.clone(), file.clone());
            let name = file.strip_prefix(home).unwrap_or(file).display();
            let line = item()
                .child(label(name.to_string()).flex_1().truncate())
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.edit_file(path.clone(), window, cx);
                    }),
                );
            body = body.child(menu(line, cx, move || Whose::Module(target.clone())));
        }
        let needs = package.filter(|package| !package.dependencies.is_empty());
        if let Some(package) = needs {
            body = body.child(section("Uses"));
            for (name, version) in &package.dependencies {
                body = body.child(self.package_row(owner, name, version, cx));
            }
        }
        body
    }

    fn package_row(&self, owner: &str, name: &str, info: &str, cx: &Context<Self>) -> Div {
        let (home, name, show) = (owner.to_owned(), name.to_owned(), name.to_owned());
        let line = item()
            .child(label(name.clone()).flex_1().min_w_0().truncate())
            .child(muted(info).max_w(px(145.)).truncate())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    if this.worker.snapshot.project.packages.contains_key(&show) {
                        this.show_package(show.clone(), window, cx);
                    }
                }),
            );
        menu(line, cx, move || Whose::Package(home.clone(), name.clone()))
    }

    pub(in crate::editor::view) fn packages_panel(&self, cx: &Context<Self>) -> Div {
        let state = &self.authoring.packages;
        let project = &self.worker.snapshot.project;
        let mut list = column()
            .gap(px(3.))
            .p(px(LIST_PAD))
            .id("package-list")
            .overflow_y_scroll()
            .w(px(LIST))
            .h_full()
            .flex_none()
            .bg(rgb(BG));
        let used = |name: &&String| !project.dependencies.contains_key(*name);
        let supplied = project.packages.keys().filter(used);
        let known = |name: &&String| !project.packages.contains_key(*name);
        let spare = project.workspaces.keys().filter(used).filter(known);
        let names = project.dependencies.keys().chain(supplied).chain(spare);
        for name in std::iter::once("").chain(names.map(String::as_str)) {
            let (show, target) = (name.to_owned(), name.to_owned());
            let active = name == state.owner;
            let info = if name.is_empty() {
                "Its own nodes".into()
            } else if let Some(package) = project.packages.get(name) {
                let nodes = package.nodes.len();
                let nodes = (nodes > 0).then(|| gemma::words::count(nodes, "node"));
                let own = package.editable.then(|| "yours".into());
                let parts = [Some(package.version.clone()), nodes, own];
                parts
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join("  ·  ")
            } else if project.dependencies.contains_key(name) {
                "Missing".into()
            } else {
                "Not in use".into()
            };
            let title = if name.is_empty() {
                "Project".into()
            } else {
                let room = LIST - 2. * (LIST_PAD + ROW_PAD);
                self.brief(name, room, 14., FontWeight::SEMIBOLD)
            };
            let line = column()
                .px(px(ROW_PAD))
                .py(px(9.))
                .flex_none()
                .rounded(px(6.))
                .cursor_pointer()
                .when(active, |s| s.bg(rgb(LIT)).text_color(rgb(BLUE)))
                .when(!active, |s| s.hover(|s| s.bg(rgb(LIT))))
                .child(label(title).truncate())
                .child(muted(info).truncate())
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.show_package(show.clone(), window, cx);
                    }),
                );
            let whose = move || Whose::Package(String::new(), target.clone());
            list = list.child(menu(line, cx, whose));
        }
        let owner = state.owner.clone();
        let whose = move || Whose::Package(String::new(), owner.clone());
        let head = library::head()
            .relative()
            .flex_none()
            .child(button("‹  Library", false, cx, Self::focus_picker))
            .children(self.words(cx))
            .child(self.more_button("packages-menu", "More", whose, cx));
        let page = div()
            .id(gpui::SharedString::from(format!("package-{}", state.owner)))
            .overflow_y_scroll()
            .h_full()
            .flex_1()
            .min_w_0();
        let page = match &state.report {
            Some(report) => page.child(
                muted(report.clone())
                    .p(px(20.))
                    .font_family(fonts::CODE)
                    .text_size(px(12.)),
            ),
            None => page.child(self.package_contents(&state.owner, cx)),
        };
        let pages = row()
            .flex_1()
            .min_h_0()
            .items_start()
            .child(list)
            .child(page);
        column().text_size(px(14.)).child(head).child(pages)
    }
}

impl Editor {
    pub(super) fn draft_origin(&self, dest: &Destination) -> Option<draft::Origin> {
        let project = &self.worker.snapshot.project;
        let root = project.root.clone();
        let mut known = true;
        let (path, owner) = match dest {
            Destination::New => (root.join("nodes/draft.js"), ""),
            Destination::NewIn(name) => (project.packages.get(name)?.dir.join("draft.js"), &**name),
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
                    state.owner = name;
                    state.report = None;
                }
                self.say(None, text, cx);
            }
            (action, Err(error)) => {
                if matches!(action, Some(Action::Review(_))) {
                    self.popup = None;
                }
                self.refuse_at(None, error);
            }
        }
    }
}
