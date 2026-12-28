use super::{
    board::{square, write_line},
    sheet::told,
    *,
};
use crate::editor::{
    sources::{editable, split},
    view::menu::Item as Petal,
};

fn line() -> Div {
    row()
        .mx(px(-10.))
        .px(px(FORM_GAP))
        .py(px(SPACE))
        .gap(px(FORM_GAP))
        .rounded(px(CONTROL_RADIUS))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(CREASE)))
}

fn menu(row: Div, cx: &Context<Editor>, whose: impl Fn() -> Whose + 'static) -> Div {
    row.on_mouse_down(
        MouseButton::Right,
        cx.listener(move |this, e: &MouseDownEvent, window, cx| {
            cx.stop_propagation();
            this.raise_choices(whose(), e.position, window, cx);
        }),
    )
}

fn click(
    row: Div,
    cx: &Context<Editor>,
    press: impl Fn(&mut Editor, &mut Window, &mut Context<Editor>) + 'static,
) -> Div {
    row.on_mouse_down(
        MouseButton::Left,
        cx.listener(move |this, _, window, cx| {
            cx.stop_propagation();
            press(this, window, cx);
            cx.notify();
        }),
    )
}

impl Editor {
    pub(in crate::editor::view) fn show_package(
        &mut self,
        name: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.authoring.drop_report();
        self.showroom.package_cursor = name.clone();
        let page = name.map_or(Page::Packages, Page::Package);
        self.showroom.turn_to(page);
        self.redraw(cx);
    }

    pub(in crate::editor::view) fn package_name(&self, name: &str) -> String {
        Sign::new(name, &self.worker.snapshot.project.labels).name
    }

    fn package_state(&self, name: &str) -> String {
        let project = &self.worker.snapshot.project;
        if name.is_empty() {
            return "Its own nodes".into();
        }
        let Some(package) = project.packages.get(name) else {
            let missing = project.dependencies.contains_key(name);
            return if missing { "Missing" } else { "Not in use" }.into();
        };
        let nodes = package.nodes.len();
        let nodes = (nodes > 0).then(|| gemma::words::count(nodes, "node"));
        let own = package.editable.then(|| "yours".into());
        let version = Some(format!("version {}", package.version));
        let parts: Vec<_> = [nodes, version, own].into_iter().flatten().collect();
        parts.join(", ")
    }

    fn package_row(&self, owner: &str, name: &str, state: String, cx: &Context<Self>) -> Div {
        let title = self.package_name(name);
        let id = (title != name && !name.is_empty()).then(|| {
            let id = one_line(told(name, Text::CAPTION));
            id.text_color(rgb(FADED)).flex_1()
        });
        let marked = self.showroom.page == Page::Packages
            && self.showroom.package_cursor.as_deref() == Some(name);
        let words = line()
            .relative()
            .when(self.showroom.page == Page::Packages, |s| {
                s.child(self.mark(On::Entry, name))
            })
            .when(marked, |s| {
                s.bg(rgb(CREASE)).child(focus_ring(CONTROL_RADIUS, None))
            })
            .child(square(tint(name), FADED))
            .child(write_line(title, Text::LARGE_NAME))
            .when(id.is_none(), |s| s.child(div().flex_1()))
            .children(id)
            .child(
                told(state, Text::CAPTION)
                    .flex_none()
                    .text_color(rgb(FADED)),
            );
        let (owner, name, show) = (owner.to_owned(), name.to_owned(), name.to_owned());
        let words = click(words, cx, move |this, _, cx| {
            this.show_package(Some(show.clone()), cx);
        });
        menu(words, cx, move || {
            Whose::Package(owner.clone(), name.clone())
        })
    }

    fn ask_button(&self, text: &str, face: u32, item: Petal, cx: &Context<Self>) -> Div {
        action_button(text, face, cx, move |this: &mut Self, window, cx| {
            if let Petal::Ask(want, owner) = &item {
                this.name_package(
                    *want,
                    owner.clone(),
                    None,
                    window.mouse_position(),
                    window,
                    cx,
                );
            }
        })
    }

    fn more_button(&self, name: &str, cx: &Context<Self>) -> Div {
        let name = name.to_owned();
        let press = move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
            let whose = Whose::Package(String::new(), name.clone());
            this.raise_choices(whose, this.pointer, window, cx);
        };
        action_button("More", CREASE, cx, press)
    }

    fn report(&self, cx: &Context<Self>) -> Option<Div> {
        let report = self.authoring.report()?;
        let close = cross(INK, cx, |this: &mut Self, _, _| {
            this.authoring.drop_report();
        });
        Some(
            row()
                .items_start()
                .mt(px(18.))
                .p(px(INSET))
                .rounded(px(CONTROL_RADIUS))
                .bg(rgb(CREASE))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .font_family(fonts::CODE)
                        .text_size(px(palette::WORD))
                        .line_height(px(18.))
                        .child(report.clone()),
                )
                .child(close),
        )
    }

    fn package_names(&self) -> Vec<&str> {
        let project = &self.worker.snapshot.project;
        let used = |name: &&String| !project.dependencies.contains_key(*name);
        let supplied = project.packages.keys().filter(used);
        let known = |name: &&String| !project.packages.contains_key(*name);
        let spare = project.workspaces.keys().filter(used).filter(known);
        let names = project.dependencies.keys().chain(supplied).chain(spare);
        let mut names: Vec<_> = names.map(String::as_str).collect();
        let place = |name: &str| {
            let mut signs = self.showroom.signs.iter();
            signs
                .position(|sign| sign.package == name)
                .unwrap_or(usize::MAX)
        };
        names.sort_by_key(|name| place(name));
        names.insert(0, "");
        names
    }

    pub(super) fn step_package(&mut self, way: Way) {
        let names = self.package_names();
        let room = &self.showroom;
        let last = names.len() - 1;
        let current = names
            .iter()
            .position(|name| Some(*name) == room.package_cursor.as_deref());
        let height = f32::from(room.leaf.bounds().size.height);
        let page = (height / FIELD).floor().max(1.) as usize;
        let at = match way {
            Way::First => 0,
            Way::Last => last,
            Way::Back | Way::Up => current.unwrap_or(0).saturating_sub(1),
            Way::Down | Way::On => current.map_or(0, |at| at + 1).min(last),
            Way::PageUp => current.unwrap_or(0).saturating_sub(page),
            Way::PageDown => (current.unwrap_or(0) + page).min(last),
        };
        let name = names[at].to_owned();
        let room = &mut self.showroom;
        if let Some(bounds) = room.rows.get(&name) {
            let top = room.travel.end().min(bounds.start - SPACE);
            let goal = top.max(bounds.end + SPACE - height);
            room.travel.go(goal, f32::from(room.leaf.max_offset().y));
        }
        room.package_cursor = Some(name);
    }

    pub(super) fn package_list(&self, cx: &Context<Self>) -> (Div, Div) {
        use crate::editor::view::authoring::packages::Want;
        let names = self.package_names().into_iter();
        let rows = names.map(|name| self.package_row("", name, self.package_state(name), cx));
        let rows: Vec<_> = rows.collect();
        let ask = |want| Petal::Ask(want, String::new());
        let free = !self.worker.managing();
        let ways = row()
            .flex_wrap()
            .gap(px(SPACE))
            .min_w_0()
            .justify_end()
            .when(free, |s| {
                s.child(self.ask_button("Add a package", YELLOW, ask(Want::Dependency), cx))
                    .child(self.ask_button("New package", CREASE, ask(Want::Package), cx))
            })
            .when(!free, |s| s.child(dead_button("Working…")))
            .child(self.more_button("", cx));
        let page = column()
            .children(self.report(cx))
            .child(column().children(rows));
        (ways, page)
    }

    pub(super) fn package_page(&mut self, name: &str, cx: &mut Context<Self>) -> (Div, Div) {
        let project = &self.worker.snapshot.project;
        let package = project.packages.get(name).cloned();
        let sign = Sign::new(name, &project.labels);
        let id = Some(name).filter(|name| !name.is_empty() && *name != sign.name);
        let state = id.map(|id| format!("{id}, ")).unwrap_or_default() + &self.package_state(name);
        let words = self.more_button(name, cx);
        let mut body = column()
            .when(!sign.about.is_empty(), |s| {
                s.child(
                    told(sign.about.clone(), Text::LARGE_NAME)
                        .max_w(px(Text::LARGE_NAME.size * 42.)),
                )
            })
            .child(
                told(state, Text::CAPTION)
                    .pt(px(SPACE))
                    .text_color(rgb(FADED)),
            )
            .children(self.report(cx));
        let row = self.showroom.signs.iter().any(|sign| sign.package == name);
        if row {
            let library = self.worker.library.iter();
            let kinds = self.kinds();
            let nodes = library.filter(|(key, node)| {
                split(&node.stem).0 == name && stock::listed(&self.worker.library, &kinds, key)
            });
            let mut nodes: Vec<_> = nodes.map(|(key, node)| Item::node(key, node)).collect();
            nodes.sort_by_key(|item| item.name.to_lowercase());
            if !nodes.is_empty() {
                let node = |_: &Self, at: usize| nodes.get(at).cloned();
                let grid = self.sheet_grid();
                let tiles = self.sheet_tiles(("Nodes", nodes.len()), node, grid, cx);
                body = body.child(self.block("Nodes").child(tiles));
            }
        }
        let project = &self.worker.snapshot.project;
        let modules = package.as_ref();
        let modules = modules.map_or(&project.modules, |package| &package.modules);
        let root = name.is_empty();
        let files = modules.iter().filter(|_| editable(project, name));
        let files = files.filter(|file| !root || file.starts_with(project.root.join("modules")));
        let home = package
            .as_ref()
            .map_or(&project.root, |package| &package.dir);
        let files = files.map(|file| {
            let (path, target) = (file.clone(), file.clone());
            let name = file.strip_prefix(home).unwrap_or(file).display();
            let words = line().child(write_line(name.to_string(), Text::LARGE_NAME));
            let words = click(words, cx, move |this, window, cx| {
                this.edit_file(path.clone(), window, cx);
            });
            menu(words, cx, move || Whose::Module(target.clone()))
        });
        let files: Vec<_> = files.collect();
        let part = |name: &str, rows: Vec<Div>| {
            (!rows.is_empty()).then(|| self.block(name).children(rows))
        };
        let needs = package.iter().flat_map(|package| &package.dependencies);
        let needs = needs.map(|(need, version)| self.package_row(name, need, version.clone(), cx));
        let needs: Vec<_> = needs.collect();
        body = body
            .children(part("Shared files", files))
            .children(part("Uses", needs));
        (words, body)
    }
}
