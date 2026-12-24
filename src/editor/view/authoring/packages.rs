use super::*;
use crate::editor::packages::{Action, module_path};
use std::path::PathBuf;

#[derive(Clone)]
enum Prompt {
    Create,
    Version,
    Install,
    Fork,
    File,
    Move(String),
    Confirm(Action),
}

const LIST: f32 = 224.;
const LIST_PAD: f32 = 10.;
const ROW_PAD: f32 = 11.;

pub(super) struct Panel {
    pub open: bool,
    owner: String,
    field: Entity<InputState>,
    prompt: Option<Prompt>,
}

impl Panel {
    pub fn new(window: &mut Window, cx: &mut Context<Editor>) -> Self {
        Self {
            open: false,
            owner: String::new(),
            field: cx.new(|cx| InputState::new(window, cx)),
            prompt: None,
        }
    }
}

fn click(
    text: &str,
    primary: bool,
    cx: &Context<Editor>,
    handler: impl Fn(&mut Editor, &mut Window, &mut Context<Editor>) + 'static,
) -> Div {
    let key = if primary {
        button(text, true)
    } else {
        library::tool().h(px(32.)).child(text.to_owned())
    };
    key.on_mouse_down(
        MouseButton::Left,
        cx.listener(move |this, _, window, cx| {
            handler(this, window, cx);
            cx.stop_propagation();
            cx.notify();
        }),
    )
}

fn prompt(text: &str, action: Prompt, cx: &Context<Editor>) -> Div {
    click(text, false, cx, move |this, window, cx| {
        this.prompt_package(action.clone(), window, cx)
    })
}

fn run(text: &str, action: Action, cx: &Context<Editor>) -> Div {
    click(text, false, cx, move |this, window, cx| {
        this.manage(action.clone(), window, cx)
    })
}

fn section(title: &str) -> Div {
    label(title)
        .mt(px(10.))
        .mb(px(3.))
        .text_size(px(12.))
        .text_color(rgb(MUTED))
}

fn item() -> Div {
    row()
        .flex_none()
        .gap(px(9.))
        .py(px(4.))
        .border_b_1()
        .border_color(rgb(0x2c3336))
}

impl Editor {
    pub(in crate::editor::view) fn open_packages(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = &mut self.authoring.packages;
        state.open = true;
        state.prompt = None;
        let project = &self.worker.snapshot.project;
        if !project.dependencies.contains_key(&state.owner)
            && !project.packages.contains_key(&state.owner)
        {
            state.owner.clear();
        }
        self.focus.focus(window);
        cx.notify();
    }

    fn prompt_package(&mut self, prompt: Prompt, window: &mut Window, cx: &mut Context<Self>) {
        if self.worker.managing() {
            return;
        }
        let state = &mut self.authoring.packages;
        self.worker.package_message = None;
        if let Prompt::Confirm(Action::Publish(name)) = &prompt {
            self.worker
                .queue(Edit::Package(Action::Review(name.clone())));
        }
        if matches!(prompt, Prompt::Confirm(_) | Prompt::Move(_)) {
            self.focus.focus(window);
        } else {
            state.field.update(cx, |field, cx| {
                field.set_value("", window, cx);
                field.focus(window, cx);
            });
        }
        state.prompt = Some(prompt);
    }

    fn manage(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        if self.worker.managing() {
            return;
        }
        let state = &mut self.authoring.packages;
        if let Action::Remove { owner, dependency } = &action
            && owner.is_empty()
            && state.owner == *dependency
        {
            state.owner.clear();
        }
        state.prompt = None;
        self.worker.package_message = None;
        self.worker.queue(Edit::Package(action));
        self.focus.focus(window);
        cx.notify();
    }

    pub(super) fn package_key(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match key {
            "escape" => {
                if self.authoring.packages.prompt.take().is_none() {
                    self.focus_picker(window, cx);
                } else {
                    self.focus.focus(window);
                }
            }
            "enter" | "return" => {
                if !matches!(self.authoring.packages.prompt, Some(Prompt::Confirm(_))) {
                    self.submit_package(window, cx);
                }
            }
            _ => return false,
        }
        true
    }

    fn submit_package(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = &self.authoring.packages;
        let owner = state.owner.clone();
        let name = state.field.read(cx).text().to_string().trim().to_owned();
        let action = match state.prompt.clone() {
            None | Some(Prompt::Move(_)) => return,
            Some(Prompt::Confirm(action)) => action,
            _ if name.is_empty() => return,
            Some(Prompt::Create) => Action::Create(name),
            Some(Prompt::Version) => Action::Version {
                owner,
                version: name,
            },
            Some(Prompt::Install) => Action::Install { owner, spec: name },
            Some(Prompt::Fork) => Action::Fork {
                package: owner,
                name,
            },
            Some(Prompt::File) => {
                match module_path(&self.worker.snapshot.project, &owner, &name) {
                    Ok(path) if !path.exists() => {
                        self.authoring.packages.prompt = None;
                        self.edit_module(path, true, window, cx);
                    }
                    Ok(_) => {
                        self.worker.package_message = Some(Err("That file already exists".into()))
                    }
                    Err(e) => self.worker.package_message = Some(Err(e)),
                }
                return;
            }
        };
        self.manage(action, window, cx);
    }

    fn edit_module(
        &mut self,
        path: PathBuf,
        new: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let previous = if new {
            None
        } else {
            match std::fs::read_to_string(&path) {
                Ok(source) => Some(std::sync::Arc::<str>::from(source)),
                Err(e) => {
                    self.worker.package_message = Some(Err(e.to_string()));
                    return;
                }
            }
        };
        let title = Title {
            name: path.file_name().unwrap().to_string_lossy().into_owned(),
            icon: None,
            field: Some("Shared module".into()),
        };
        let text = previous.as_deref().unwrap_or("export {};\n");
        let language = Language::module(&path);
        let destination = Destination::Module {
            path,
            previous: previous.clone(),
        };
        let draft = cx.new(|cx| Draft::new(destination, title, language, text, window, cx));
        self.begin_edit(draft, window, cx);
    }

    fn package_form(&self, action: &Prompt, cx: &Context<Self>) -> Div {
        let state = &self.authoring.packages;
        let owner = if state.owner.is_empty() {
            "project"
        } else {
            &state.owner
        };
        let (title, submit) = match action {
            Prompt::Move(kind) => {
                let mut targets = row().gap(px(7.)).flex_wrap().child(label("Move to"));
                let mut count = 0;
                for (key, package) in &self.worker.snapshot.project.packages {
                    if package.editable && key != owner {
                        targets = targets.child(run(
                            key,
                            Action::Move {
                                kind: kind.clone(),
                                target: key.clone(),
                            },
                            cx,
                        ));
                        count += 1;
                    }
                }
                if count == 0 {
                    targets = targets.child(muted("Create a local library first"));
                }
                return targets.child(click("Cancel", false, cx, |this, window, cx| {
                    this.package_key("escape", window, cx);
                }));
            }
            Prompt::Version => (
                format!("Set the version of {owner}, e.g. 1.0.0"),
                "Set version",
            ),
            Prompt::Create => ("Library name, e.g. @studio/filters".into(), "Create"),
            Prompt::Fork => (format!("Local name for your copy of {owner}"), "Fork"),
            Prompt::Install => (
                format!("Add to {owner} · npm name, directory or .tgz · Only install trusted code"),
                "Install",
            ),
            Prompt::File => ("Shared filename, e.g. trig.ts".into(), "New file"),
            Prompt::Confirm(Action::Publish(name)) => (
                format!(
                    "Publish {name} to the configured npm registry? This shares its files externally."
                ),
                "Publish",
            ),
            Prompt::Confirm(Action::Remove { dependency, .. }) => (
                format!("Remove {dependency}? Placed nodes will keep their wires until restored."),
                "Remove",
            ),
            Prompt::Confirm(_) => ("Apply changes?".into(), "Continue"),
        };
        let confirm = matches!(action, Prompt::Confirm(_));
        column().gap(px(8.)).child(label(title)).child(
            row()
                .gap(px(8.))
                .when(!confirm, |s| {
                    s.child(div().flex_1().min_w_0().child(Input::new(&state.field)))
                })
                .when(
                    !matches!(action, Prompt::Confirm(Action::Publish(_)))
                        || matches!(self.worker.package_message, Some(Ok(_))),
                    |s| {
                        s.child(click(submit, true, cx, |this, window, cx| {
                            this.submit_package(window, cx)
                        }))
                    },
                )
                .child(click("Cancel", false, cx, |this, window, cx| {
                    this.package_key("escape", window, cx);
                })),
        )
    }

    fn dependency_row(
        &self,
        owner: &str,
        key: &str,
        version: &str,
        editable: bool,
        cx: &Context<Self>,
    ) -> Div {
        let dependency = key.to_owned();
        item()
            .child(label(key).flex_1().min_w_0())
            .child(muted(version).max_w(px(145.)).truncate())
            .child(run("Why", Action::Why(dependency.clone()), cx))
            .when(editable, |s| {
                s.when(!version.starts_with("workspace:"), |s| {
                    s.child(run(
                        "Update",
                        Action::Update {
                            owner: owner.into(),
                            dependency: dependency.clone(),
                        },
                        cx,
                    ))
                })
                .child(prompt(
                    "Remove",
                    Prompt::Confirm(Action::Remove {
                        owner: owner.into(),
                        dependency,
                    }),
                    cx,
                ))
            })
    }

    fn package_contents(&self, owner: &str, cx: &Context<Self>) -> Div {
        let project = &self.worker.snapshot.project;
        let package = project.packages.get(owner);
        let root = owner.is_empty();
        let editable = root || package.is_some_and(|p| p.editable);
        let title = if root { "Project" } else { owner };
        let mut body = column().gap(px(5.)).px(px(20.)).py(px(15.)).child(
            row()
                .gap(px(9.))
                .child(label(title).text_size(px(18.)).truncate())
                .when_some(package, |s, p| {
                    let source = if p.editable {
                        "Local library"
                    } else {
                        "Installed"
                    };
                    let name = if p.name != owner {
                        format!("{}  ·  ", p.name)
                    } else {
                        String::new()
                    };
                    s.child(
                        muted(format!("{name}{}  ·  {source}", p.version))
                            .min_w_0()
                            .truncate(),
                    )
                    .when(p.editable, |s| {
                        s.child(prompt("Set version", Prompt::Version, cx))
                    })
                }),
        );
        if !root && package.is_none() {
            return body.child(muted("Missing package. Restore dependencies to load it."));
        }
        let shelf = project.labels.get(owner).map(|shelf| {
            let lines = [&shelf.name, &shelf.description].into_iter();
            let lines = lines.filter(|text| !text.is_empty() && *text != owner);
            lines.cloned().collect::<Vec<_>>().join("  ·  ")
        });
        if let Some(shelf) = shelf.filter(|shelf| !shelf.is_empty()) {
            body = body.child(muted(shelf).text_size(px(13.)));
        }
        let target = if root {
            Destination::New
        } else {
            Destination::NewIn(owner.into())
        };
        let actions = row()
            .flex_wrap()
            .gap(px(7.))
            .my(px(6.))
            .when(editable, |s| {
                s.child(click("New node", true, cx, move |this, window, cx| {
                    this.edit_source(target.clone(), window, cx)
                }))
                .child(prompt("New file", Prompt::File, cx))
                .child(prompt("Add package", Prompt::Install, cx))
            })
            .when(!root && editable, |s| {
                s.child(run("Export", Action::Pack(owner.into()), cx))
                    .child(prompt(
                        "Publish",
                        Prompt::Confirm(Action::Publish(owner.into())),
                        cx,
                    ))
            })
            .when(!editable, |s| {
                s.child(prompt("Fork library", Prompt::Fork, cx))
            })
            .when(!root, |s| {
                s.child(run("Why", Action::Why(owner.into()), cx))
            });
        body = body.child(actions);
        let mut count = 0;
        for (key, entry) in &self.worker.library {
            if !entry.listed || entry.stem.split_once('#').map_or("", |(p, _)| p) != owner {
                continue;
            }
            if count == 0 {
                body = body.child(section("Nodes"));
            }
            count += 1;
            let uses = self
                .worker
                .snapshot
                .graph
                .nodes
                .iter()
                .filter(|n| n.kind == *key)
                .count();
            let kind = key.clone();
            let dest = Destination::Kind(kind.clone());
            let placement = kind.clone();
            body = body.child(
                item()
                    .child(gpui::img(entry.icon.clone()).size(px(16.)).flex_none())
                    .child(label(entry.metadata.name.clone()).flex_1().truncate())
                    .child(muted(format!("{uses} placed")))
                    .child(click(
                        if matches!(self.picker, Some(Picker::Swap(_))) {
                            "Swap"
                        } else {
                            "Place"
                        },
                        false,
                        cx,
                        move |this, window, cx| this.place(&placement, None, window, cx),
                    ))
                    .when(editable, |s| {
                        s.child(prompt("Move", Prompt::Move(kind), cx))
                    })
                    .child(click(
                        if editable { "Edit" } else { "View" },
                        false,
                        cx,
                        move |this, window, cx| this.edit_source(dest.clone(), window, cx),
                    )),
            );
        }
        let modules = package.map_or(&project.modules, |p| &p.modules);
        let mut visible = modules
            .iter()
            .filter(|_| editable)
            .filter(|f| !root || f.starts_with(project.root.join("modules")))
            .peekable();
        if visible.peek().is_some() {
            body = body.child(section("Shared files"));
            let dir = package.map_or(&project.root, |p| &p.dir);
            for file in visible {
                let path = file.clone();
                body = body.child(
                    item()
                        .child(
                            label(file.strip_prefix(dir).unwrap_or(file).display().to_string())
                                .flex_1()
                                .truncate(),
                        )
                        .child(click("Edit", false, cx, move |this, window, cx| {
                            this.edit_module(path.clone(), false, window, cx)
                        })),
                );
            }
        }
        let dependencies = package.map_or(&project.dependencies, |p| &p.dependencies);
        if !dependencies.is_empty() {
            body = body.child(section("Dependencies"));
            for (key, version) in dependencies {
                body = body.child(self.dependency_row(owner, key, version, editable, cx));
            }
        }
        if root {
            let mut first = true;
            for name in project
                .workspaces
                .keys()
                .filter(|name| !project.dependencies.contains_key(*name))
            {
                if first {
                    body = body.child(section("Other workspace packages"));
                    first = false;
                }
                body = body.child(item().child(label(name).flex_1().min_w_0()).child(run(
                    "Add to project",
                    Action::Install {
                        owner: String::new(),
                        spec: name.clone(),
                    },
                    cx,
                )));
            }
        }
        if let Some(version) = project.dependencies.get(owner) {
            body = body
                .child(section("Project dependency"))
                .child(self.dependency_row("", owner, version, true, cx));
        }
        body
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
            .bg(rgb(0x141719));
        let supplied = project.packages.keys();
        let supplied = supplied.filter(|name| !project.dependencies.contains_key(*name));
        let names = project.dependencies.keys().chain(supplied);
        for name in std::iter::once("").chain(names.map(String::as_str)) {
            let owner = name.to_owned();
            let active = name == state.owner;
            let info = if name.is_empty() {
                "Nodes and dependencies".into()
            } else if let Some(pkg) = project.packages.get(name) {
                let label = if pkg.editable { "Local" } else { "Installed" };
                format!("{label}   {}   ·   {} nodes", pkg.version, pkg.nodes.len())
            } else {
                "Missing".into()
            };
            let title = if name.is_empty() {
                "Project".into()
            } else {
                let room = LIST - 2. * (LIST_PAD + ROW_PAD);
                self.brief(name, room, 14., FontWeight::SEMIBOLD, cx)
            };
            list = list.child(
                column()
                    .px(px(ROW_PAD))
                    .py(px(9.))
                    .flex_none()
                    .rounded(px(6.))
                    .cursor_pointer()
                    .when(active, |s| s.bg(rgb(0x2b3a44)).text_color(rgb(BLUE)))
                    .when(!active, |s| s.hover(|s| s.bg(rgb(0x23292c))))
                    .child(label(title).truncate())
                    .child(muted(info).truncate())
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            this.authoring.packages.owner = owner.clone();
                            this.authoring.packages.prompt = None;
                            this.worker.package_message = None;
                            this.focus.focus(window);
                            cx.notify();
                        }),
                    ),
            );
        }
        let mut p = column().text_size(px(14.)).child(
            library::head()
                .flex_none()
                .child(click("‹  Nodes", false, cx, |this, window, cx| {
                    this.focus_picker(window, cx)
                }))
                .child(label("Packages").text_size(px(18.)).flex_1())
                .child(run("Dependency tree", Action::Tree, cx))
                .child(run("Restore", Action::Restore, cx))
                .child(prompt("Create library", Prompt::Create, cx)),
        );
        if let Some(action) = &state.prompt {
            p = p.child(
                div()
                    .px(px(18.))
                    .py(px(12.))
                    .bg(rgb(0x262c2f))
                    .child(self.package_form(action, cx)),
            );
        }
        p = p.child(
            row().flex_1().min_h_0().items_start().child(list).child(
                div()
                    .id(gpui::SharedString::from(format!("package-{}", state.owner)))
                    .overflow_y_scroll()
                    .h_full()
                    .flex_1()
                    .min_w_0()
                    .child(self.package_contents(&state.owner, cx)),
            ),
        );
        let status = if self.worker.managing() {
            Some(("Running Bun…", BLUE))
        } else if let Some(result) = &self.worker.package_message {
            Some(match result {
                Ok(s) => (s.as_str(), TEXT),
                Err(s) => (s.as_str(), 0xffb079),
            })
        } else {
            self.worker.reload_error.as_deref().map(|s| (s, 0xffb079))
        };
        if let Some((text, color)) = status {
            p = p.child(
                row()
                    .gap(px(10.))
                    .px(px(16.))
                    .py(px(10.))
                    .flex_none()
                    .bg(rgb(0x111415))
                    .child(
                        div()
                            .id("package-report")
                            .overflow_y_scroll()
                            .max_h(px(140.))
                            .flex_1()
                            .min_w_0()
                            .text_size(px(13.))
                            .text_color(rgb(color))
                            .child(text.to_owned()),
                    )
                    .when(self.worker.package_message.is_some(), |s| {
                        s.child(click("Dismiss", false, cx, |this, _, _| {
                            this.worker.package_message = None
                        }))
                    }),
            );
        }
        p
    }
}

impl Editor {
    pub(super) fn draft_origin(&self, dest: &Destination) -> Option<draft::Origin> {
        let project = &self.worker.snapshot.project;
        let root = project.root.clone();
        let (path, owner, editable) = match dest {
            Destination::Kind(key) => {
                let stem = &self.worker.library.get(key)?.stem;
                let owner = stem.split_once('#').map_or("", |(o, _)| o);
                (
                    project.nodes.get(stem)?.clone(),
                    owner.to_owned(),
                    owner.is_empty() || project.packages.get(owner).is_some_and(|p| p.editable),
                )
            }
            Destination::New => (
                root.join(
                    if root.join("library").is_dir() && !root.join("package.json").is_file() {
                        "library"
                    } else {
                        "nodes"
                    },
                )
                .join("draft.js"),
                String::new(),
                true,
            ),
            Destination::NewIn(name) => (
                project.packages.get(name)?.dir.join("draft.js"),
                name.clone(),
                true,
            ),
            Destination::Module { path, previous } => {
                let owner = project
                    .packages
                    .iter()
                    .find(|(_, p)| path.starts_with(&p.dir));
                let editable = previous.is_none()
                    || (path.starts_with(root.join("modules")) && project.modules.contains(path))
                    || owner.is_some_and(|(_, p)| p.editable && p.modules.contains(path));
                (
                    path.clone(),
                    owner.map_or_else(String::new, |(key, _)| key.clone()),
                    editable,
                )
            }
            _ => return None,
        };
        Some(draft::Origin {
            path,
            root,
            owner,
            editable,
        })
    }

    pub(super) fn open_import(
        &mut self,
        path: &std::path::Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let project = &self.worker.snapshot.project;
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
            if let Some((key, _)) = self.worker.library.iter().find(|(_, entry)| {
                entry.listed && project.nodes.get(&entry.stem).is_some_and(|p| p == path)
            }) {
                self.edit_source(Destination::Kind(key.clone()), window, cx);
            } else {
                self.edit_module(path.to_owned(), false, window, cx);
            }
            return;
        };
        if let Some(draft) = &self.authoring.draft {
            draft.update(cx, |d, cx| d.reject(error.into(), cx));
        }
    }

    pub(in crate::editor) fn package_result(&mut self, cx: &mut Context<Self>) {
        for draft in self.authoring.draft.iter().chain(&self.authoring.history) {
            if draft.read(cx).installing
                && let Some(result) = self.worker.package_message.take()
            {
                draft.update(cx, |d, cx| d.install_result(result, cx));
                break;
            }
        }
    }
}
