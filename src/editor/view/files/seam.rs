use super::{takes::free, *};
use crate::editor::{
    disk::{SILENT, is_folder},
    document,
    files::{Leash, Operation, Outcome},
    projects::{self, home},
    stash::Refusal,
    tabs::{self, TabEvent},
    view::{menu::Whose, stash::Thing, wall::Escape},
};

impl Editor {
    pub(in crate::editor) fn new_file_bar(
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<FileBar> {
        let bar = cx.new(|_| FileBar::default());
        cx.observe(&bar, |_, _, cx| cx.notify()).detach();
        cx.subscribe_in(&bar, window, Self::file_event).detach();
        bar
    }

    fn file_event(
        &mut self,
        bar: &Entity<FileBar>,
        event: &FileEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            FileEvent::Begin => {
                self.drop_all();
                if self.at_home() {
                    cx.emit(TabEvent::Stays);
                }
            }
            FileEvent::Browse => {
                self.leave_picker();
                self.look_for_projects(cx);
            }
            FileEvent::Choose(Errand::Package) => {}
            FileEvent::Choose(errand) => {
                self.leave_picker();
                self.begin_errand(*errand, window, cx);
            }
            FileEvent::Moved => {
                if bar.read(cx).asks() {
                    cx.emit(TabEvent::Calls);
                    if !self.authoring.editing() {
                        self.leave_picker();
                        self.popup = None;
                    }
                }
                if !self.resume_naming(window, cx) {
                    self.authoring.refocus();
                }
            }
            FileEvent::Exit(exit) => {
                if self.may_close(exit.clone(), window, cx) {
                    cx.emit(TabEvent::Gone);
                }
                return;
            }
            FileEvent::Shell(command) => return cx.emit(TabEvent::Asks(*command)),
            FileEvent::Close => {
                self.given = std::mem::take(&mut self.asked);
                return cx.emit(TabEvent::Gone);
            }
            FileEvent::Failed(trouble) if !self.at_home() && self.file().is_none() => {
                let text = format!("{}. {}", trouble.title, trouble.reason);
                return cx.emit(TabEvent::Fails(text));
            }
            FileEvent::Failed(trouble) => {
                cx.emit(TabEvent::Calls);
                let bar = bar.read(cx);
                if trouble.ways != SAVE || !self.reveal_trouble(bar.trouble()) {
                    let text = format!("{}. {}", trouble.title, trouble.reason);
                    self.offer(text, bar.offers(trouble));
                }
            }
            FileEvent::Send(request) => match request.clone() {
                Request::Open(path) if self.at_home() => return cx.emit(TabEvent::Goes(path)),
                Request::Open(path) => self.open_file(path, cx),
                Request::Stop if self.at_home() => return cx.emit(TabEvent::Stays),
                Request::Stop => {
                    self.cancel_open(cx);
                    return cx.emit(TabEvent::Asks(Command::Close));
                }
                Request::Rename => {}
                Request::Save => self.save_file(cx),
                Request::Put(put) => self.put(put, window, cx),
            },
        }
        cx.notify();
    }

    fn put(&mut self, put: Put, window: &mut Window, cx: &mut Context<Self>) {
        if put.ware == Ware::Project {
            return self.save_file_as(put, cx);
        }
        let leash = put.leash.clone();
        let looked = crate::editor::disk::read(cx.background_executor(), {
            let put = put.clone();
            move || put.look(None)
        });
        self.follow_put(
            leash,
            looked,
            window,
            cx,
            |this, (), window, cx| match put.ware.clone() {
                Ware::Project => unreachable!(),
                Ware::Picture | Ware::Film(_) => this.save_order(put, window, cx),
                Ware::Goods(Goods::Program(parcel, left)) => {
                    this.send_parcel(parcel, left, put, window, cx)
                }
                Ware::Goods(Goods::Page(web)) => this.put_web(web, put, window, cx),
            },
        );
    }

    pub(in crate::editor) fn follow_put<T: 'static>(
        &self,
        leash: Leash,
        work: impl Future<Output = Option<Result<T, Failure>>> + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, T, &mut Window, &mut Context<Self>) + 'static,
    ) {
        cx.spawn_in(window, async move |this, cx| {
            let done = work.await;
            let done = done.unwrap_or_else(|| Err(Failure::Other(SILENT.into())));
            let _ = this.update_in(cx, |this, window, cx| match done {
                _ if leash.held().is_err() => {}
                Ok(done) => then(this, done, window, cx),
                Err(failure) => this.answer_put(Err(failure), window, cx),
            });
        })
        .detach();
    }

    pub(in crate::editor) fn answer_put(
        &self,
        answer: Result<(), Failure>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.file_bar
            .update(cx, |bar, cx| bar.answer(answer, window, cx));
    }

    pub(in crate::editor::view) fn file_key(
        &mut self,
        e: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let escape = e.keystroke.key == "escape";
        let library = self.picker.is_some() && self.file_bar.read(cx).resting();
        let covered = escape && library;
        self.drag.is_none()
            && !covered
            && self.file_bar.update(cx, |bar, cx| bar.key(e, window, cx))
    }

    pub(in crate::editor::view) fn next_answer(
        &mut self,
        back: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        self.file_bar.update(cx, |bar, cx| {
            let asks = bar.flow.open();
            if asks {
                bar.flow.press(if back { "left" } else { "right" });
                cx.notify();
            }
            asks
        })
    }

    pub(in crate::editor::view) fn sync_files(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(status) = self.file_status() else {
            return;
        };
        self.remember_file(cx);
        self.answer_rename(window, cx);
        self.file_bar
            .update(cx, |bar, cx| bar.update(status, window, cx));
        self.settle_strip(cx);
        self.answer_files(window, cx);
    }

    pub(in crate::editor) fn answer_unseen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.hidden
            && self.files.outcome.is_some()
            && let Some(status) = self.file_status()
        {
            self.remember_file(cx);
            self.file_bar.update(cx, |bar, cx| bar.learn(status, cx));
            self.answer_files(window, cx);
        }
    }

    fn answer_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Outcome { operation, result }) = self.files.outcome.take() else {
            return;
        };
        let renames = matches!(operation, Operation::Rename(_));
        if let Operation::SaveAs(leash) = &operation
            && leash.held().is_err()
        {
            return;
        }
        if renames {
            match &result {
                Ok(project) => {
                    let title = projects::title(project);
                    self.say(None, format!("The project is called {title} again."), cx);
                }
                Err(Failure::Other(reason)) => self.refuse(reason.clone()),
                Err(Failure::Exists(..)) => {}
            }
        }
        if !renames || self.file_bar.read(cx).running() == Some(&Request::Rename) {
            self.file_bar
                .update(cx, |bar, cx| bar.answer(result.map(drop), window, cx));
        }
    }

    pub(in crate::editor) fn answer_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let outcome = self
            .files
            .outcome
            .take_if(|outcome| matches!(outcome.operation, Operation::Rename(Some(_))));
        let Some(Outcome {
            operation: Operation::Rename(Some((former, field))),
            result,
        }) = outcome
        else {
            return;
        };
        if let Ok(project) = &result {
            self.record_title(former, projects::title(project));
        }
        let answer = result.as_ref().map(drop).map_err(Clone::clone);
        let result = result.map_err(|failure| match failure {
            Failure::Other(reason) => Refusal::Other(reason),
            Failure::Exists(there) => {
                let title = there.first().map(|(path, _)| projects::title(path));
                Refusal::Taken(title.unwrap_or_default())
            }
        });
        cx.emit(TabEvent::Renamed(result, field));
        if self.file_bar.read(cx).running() == Some(&Request::Rename) {
            if let Some(status) = self.file_status() {
                self.file_bar.update(cx, |bar, cx| bar.learn(status, cx));
            }
            self.file_bar
                .update(cx, |bar, cx| bar.answer(answer, window, cx));
        }
        cx.notify();
    }

    pub(in crate::editor) fn new_gallery(
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<Gallery> {
        let gallery = cx.new(|cx| Gallery::new(window, cx));
        cx.observe(&gallery, |this, _, cx| this.redraw(cx)).detach();
        cx.subscribe_in(&gallery, window, |this, _, event, window, cx| {
            let bar = this.file_bar.clone();
            match event {
                GalleryEvent::Unavailable => this.refuse(crate::editor::disk::SILENT),
                GalleryEvent::Pick(path) => {
                    bar.update(cx, |bar, cx| bar.pick(path.clone(), window, cx));
                }
                GalleryEvent::New => {
                    bar.update(cx, |bar, cx| bar.command(Command::New, window, cx));
                }
                GalleryEvent::Open => {
                    bar.update(cx, |bar, cx| bar.command(Command::Open, window, cx));
                }
                GalleryEvent::Name(at) => cx.emit(TabEvent::About(*at)),
                GalleryEvent::Menu(path, at) => {
                    let whose = Whose::Thing(Thing::Project(path.clone()));
                    this.open_choices(whose, *at, window, cx);
                }
                GalleryEvent::Ground(at) => this.open_choices(Whose::Start, *at, window, cx),
            }
        })
        .detach();
        gallery
    }

    pub(in crate::editor) fn new_browser(
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<Browser> {
        let browser = cx.new(|cx| Browser::new(window, cx));
        cx.observe(&browser, |this, _, cx| this.redraw(cx)).detach();
        cx.subscribe_in(&browser, window, |this, _, event, window, cx| {
            let bar = this.file_bar.clone();
            match event {
                BrowserEvent::Pick(path)
                    if let Some(Errand::File | Errand::Folder | Errand::Target) =
                        bar.read(cx).flow.errand() =>
                {
                    this.set_file(path.clone(), cx);
                    bar.update(cx, |bar, cx| bar.cancel(window, cx));
                }
                BrowserEvent::Pick(path) if bar.read(cx).flow.errand() == Some(Errand::Package) => {
                    this.name_path(path, window, cx);
                    bar.update(cx, |bar, cx| bar.cancel(window, cx));
                }
                BrowserEvent::Pick(path) => {
                    bar.update(cx, |bar, cx| bar.pick(path.clone(), window, cx));
                }
                BrowserEvent::Put(put) => {
                    bar.update(cx, |bar, cx| bar.put(put.clone(), window, cx));
                }
                BrowserEvent::Leave => {
                    bar.update(cx, |bar, cx| bar.cancel(window, cx));
                }
                BrowserEvent::See(card, text) => {
                    bar.update(cx, |bar, cx| bar.cancel(window, cx));
                    this.visit(card, window.viewport_size());
                    this.warn(document::Refusal {
                        text: text.clone(),
                        cards: vec![card.clone()],
                    });
                }
                BrowserEvent::NewFolder(folder, name, at) => {
                    this.name_folder(folder.clone(), name, *at, window, cx);
                }
            }
        })
        .detach();
        browser
    }

    fn begin_errand(&mut self, errand: Errand, window: &mut Window, cx: &mut Context<Self>) {
        let last = || tabs::opened(cx).last().cloned();
        let present = self.file().map(Path::to_owned).or_else(last);
        let present = present.unwrap_or_default();
        let wish = Wish {
            errand,
            endings: vec![],
            kind: projects::KIND.into(),
        };
        match errand {
            Errand::Open => {
                let start = move || Start::at(projects::elsewhere(&present), String::new());
                self.browse_files(wish, start, window, cx);
            }
            Errand::Save => {
                let start = move || {
                    let path = home::suggest(&present).unwrap_or(present);
                    let folder = path.parent().unwrap_or(&path);
                    Start::at(folder.to_owned(), names::name(&path))
                };
                self.browse_files(wish, start, window, cx);
            }
            Errand::Show => {
                let Some(plan) = self.plan_parcel() else {
                    return;
                };
                let wish = Wish {
                    kind: "Exports".into(),
                    ..wish
                };
                let start = move || {
                    let known = projects::folders("Exports").into_iter();
                    let mut known = known.chain(dirs::desktop_dir()).chain(dirs::home_dir());
                    let folder = known.find(|dir| is_folder(dir)).unwrap_or("/".into());
                    let name = free(&folder, &projects::title(&present), "");
                    Start::at(folder, name)
                };
                self.browse_files(wish, start, window, cx);
                let plan = |_: &_| {
                    plan().map(|parcel| Goods::Program(Arc::new(parcel), Default::default()))
                };
                self.browser
                    .update(cx, |browser, cx| browser.weigh(plan, cx));
            }
            Errand::File
            | Errand::Folder
            | Errand::Package
            | Errand::Target
            | Errand::Picture
            | Errand::Film
            | Errand::Page => {}
        }
    }

    pub(super) fn browse_files(
        &mut self,
        wish: Wish,
        start: impl FnOnce() -> Start + Send + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.browser
            .update(cx, |browser, cx| browser.begin(wish, start, window, cx));
    }

    pub(in crate::editor::view) fn browser_layer(
        &mut self,
        view: gpui::Size<Pixels>,
        now: Instant,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let bar = self.file_bar.read(cx);
        let stage = Stage {
            view,
            now,
            live: bar.filing(),
            browsing: bar.choosing(),
            faces: self.faces.clone(),
        };
        if !stage.live && self.browser.read(cx).stands().is_none() {
            self.browser.update(cx, |browser, _| browser.rest());
            return None;
        }
        let gallery = self.gallery.as_ref().map(|gallery| gallery.read(cx));
        let berth = gallery.and_then(Gallery::berth);
        let berth = berth.unwrap_or(Berth::below(view));
        let state = self.file_bar.update(cx, |bar, cx| {
            bar.flow.busy().then(|| bar.state(INK, cx)).flatten()
        });
        let browser = self.browser.clone();
        let (layer, moving) = browser.update(cx, |browser, cx| {
            let moving = browser.advance(&stage, berth, window);
            (browser.layer(&stage, state, window, cx), moving)
        });
        if moving || !stage.live {
            cx.on_next_frame(window, |this, _, cx| this.redraw(cx));
        }
        layer
    }

    pub(in crate::editor) fn sink(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<(Entity<Browser>, f32)> {
        let edge = self.browser.read(cx).stands()?;
        let new = Self::new_browser(window, cx);
        Some((std::mem::replace(&mut self.browser, new), edge))
    }

    pub(in crate::editor) fn regain(
        &mut self,
        browser: Option<Entity<Browser>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(browser) = browser {
            browser.update(cx, |browser, cx| browser.resume(window, cx));
            self.browser = browser;
        } else if self.file_bar.read(cx).choosing() && self.browser.read(cx).stands().is_none() {
            self.file_bar.update(cx, |bar, cx| bar.cancel(window, cx));
        }
    }

    pub(in crate::editor::view) fn browser_key(
        &mut self,
        stroke: &gpui::Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let held = self.held_key.repeats;
        let browser = self.browser.clone();
        if !self.file_bar.read(cx).choosing() {
            return true;
        }
        let taken = browser.update(cx, |browser, cx| browser.key(stroke, held, window, cx));
        if !taken && stroke.key == "escape" {
            self.file_bar.update(cx, |bar, cx| bar.cancel(window, cx));
            return true;
        }
        taken
    }

    pub(in crate::editor::view) fn gallery_layer(
        &mut self,
        view: gpui::Size<Pixels>,
        now: Instant,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let gallery = self.gallery.clone()?;
        let stage = Stage {
            view,
            now,
            live: true,
            browsing: self.file_bar.read(cx).browsing(),
            faces: self.faces.clone(),
        };
        let renamed = self.renames_in_place().map(Path::to_owned);
        let browser = self.browser.read(cx);
        let lent = browser.stands().map(|_| browser.climb());
        Some(gallery.update(cx, |gallery, cx| {
            gallery.lent = lent;
            if gallery.moving(now) {
                cx.on_next_frame(window, |_, _, cx| cx.notify());
            }
            gallery.layer(&stage, renamed.as_deref(), window, cx)
        }))
    }

    pub(in crate::editor::view) fn gallery_key(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(gallery) = self.gallery.clone() else {
            return false;
        };
        if !self.file_bar.read(cx).browsing() {
            return true;
        }
        if !matches!(key, "escape" | "enter" | "return" | "f2" | "f10" | "menu") {
            return false;
        }
        if key == "escape" {
            match gallery.read(cx).escape(self.held_key.repeats, cx) {
                Escape::Stay => {}
                Escape::Clear => gallery.update(cx, |gallery, cx| gallery.clear(window, cx)),
                Escape::Close => cx.emit(TabEvent::Back),
            }
        } else if self.held_key.repeats {
        } else if matches!(key, "enter" | "return") {
            gallery.update(cx, |gallery, cx| gallery.pick(cx));
        } else if let Some((path, at)) = gallery.read(cx).chosen() {
            let free = tabs::may_rename(&path, cx);
            let thing = Thing::Project(path);
            if key == "f2" && free {
                self.rename_thing(thing, at, window, cx);
            } else {
                self.open_choices(Whose::Thing(thing), at, window, cx);
            }
        }
        true
    }

    fn remember_file(&mut self, cx: &Context<Self>) {
        if self.worker.workspace_error.is_none()
            && self.worker.ready()
            && let Some(path) = self.worker.file()
            && self.remembered.as_deref() != Some(path)
        {
            let path = path.to_owned();
            self.remembered = Some(path.clone());
            cx.background_spawn(async move { projects::visit(&path) })
                .detach();
        }
    }

    pub(in crate::editor) fn may_export(&self, cx: &gpui::App) -> bool {
        let settled = self.worker.ready() && !self.worker.awaits_faces();
        settled && self.file().is_some() && !self.file_bar.read(cx).busy()
    }

    pub(in crate::editor) fn begin_exports(
        &mut self,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.on_next_frame(window, move |this, window, cx| {
            this.open_exports(at, window, cx)
        });
        cx.notify();
    }

    pub(in crate::editor) fn open_soon(
        &mut self,
        project: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.file_bar
            .update(cx, |bar, cx| bar.open(project, window, cx));
    }

    pub(in crate::editor) fn browse(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.file_bar
            .update(cx, |bar, cx| bar.begin_home(window, cx));
    }

    pub(in crate::editor) fn command(
        &mut self,
        command: Command,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.file_bar
            .update(cx, |bar, cx| bar.command(command, window, cx));
    }

    pub(in crate::editor) fn mark_left(&mut self, done: Task<()>, cx: &mut Context<Self>) {
        let Some(gallery) = &self.gallery else {
            return done.detach();
        };
        gallery.update(cx, |_, cx| {
            cx.spawn(async move |this, cx| {
                done.await;
                let _ = this.update(cx, |this, cx| {
                    this.leave_out(None, cx);
                    this.look_anew(cx);
                });
            })
            .detach();
        });
    }

    pub(in crate::editor) fn leave_out(&self, project: Option<PathBuf>, cx: &mut Context<Self>) {
        if let Some(gallery) = &self.gallery {
            gallery.update(cx, |gallery, cx| gallery.leave_out(project, cx));
        }
    }

    pub(in crate::editor::view) fn focus_gallery(&self, window: &mut Window, cx: &mut gpui::App) {
        if let Some(gallery) = &self.gallery {
            gallery.update(cx, |gallery, cx| gallery.focus(window, cx));
        }
    }

    pub(in crate::editor) fn look_for_projects(&self, cx: &mut Context<Self>) {
        if let Some(gallery) = &self.gallery {
            gallery.update(cx, Gallery::look_anew);
        }
    }

    pub(in crate::editor) fn out_of_sight(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.browser.update(cx, |browser, _| browser.rest());
        self.file_bar.update(cx, |bar, cx| {
            if !bar.making() {
                bar.cancel(window, cx);
            }
        });
        if let Some(gallery) = &self.gallery {
            gallery.update(cx, |gallery, cx| gallery.rest(window, cx));
        }
    }

    pub(in crate::editor) fn retire(&mut self, cx: &mut Context<Self>) {
        self.drop_all();
        self.held_key = Default::default();
        self.hands_off(cx);
        self.all_let_go(cx);
        if self.drag.is_some() {
            self.end_drag();
            self.save_workspace(cx);
        }
        self.hand = None;
        self.store_workspace();
        self.haul = None;
        self.hidden = true;
        if self.file().is_some() {
            self.worker.dispatch_controls();
            self.finish_edits(cx);
            self.part_with_picture(cx);
            self.worker.retire();
            self.worker.sleep();
        }
    }

    pub(in crate::editor) fn come_back(&mut self, anew: bool, cx: &mut Context<Self>) {
        if anew {
            self.look_for_projects(cx);
        }
        if std::mem::take(&mut self.hidden) {
            self.time_remark(cx);
            self.remembered = None;
            self.rescan_stash(cx);
        }
        self.file_bar.update(cx, |bar, _| bar.show_anew());
        self.authoring.refocus();
        cx.notify();
    }

    pub(in crate::editor) fn rouse(&mut self, cx: &mut Context<Self>) {
        if !self.hidden && self.worker.retired() {
            self.worker.wake();
            self.canvas.owe_all();
            cx.notify();
        }
    }

    pub(in crate::editor) fn calls(&self) -> bool {
        let trouble = self.worker.workspace_error.is_some() || self.worker.save_error.is_some();
        self.hidden && (trouble || self.remark.as_ref().is_some_and(Remark::stays))
    }

    fn file_status(&self) -> Option<Status> {
        if self.film.is_some() {
            return None;
        }
        let path = self.file().map(Path::to_owned).unwrap_or_default();
        Some(Status {
            loading: self.worker.starting(),
            trouble: trouble(&self.worker, &names::known(&path)),
            path,
            editing: self.authoring.editing(),
        })
    }

    pub(in crate::editor) fn untouched(&self, cx: &gpui::App) -> bool {
        self.history.untouched() && self.worker.untouched() && self.stakes(cx) == Stakes::default()
    }

    fn stakes(&self, cx: &gpui::App) -> Stakes {
        let film = self.shoot.as_ref().map(|shoot| shoot.name());
        let refused = self.remark.as_ref().and_then(|remark| remark.refusal());
        let running = self.file_bar.read(cx).running().cloned();
        let renames = self.files.renaming().then_some(Request::Rename);
        Stakes {
            work: self.worker.stake(),
            code: self.authoring.unapplied(cx),
            entry: self.controls.entry.is_some(),
            running: running.or(renames),
            film: film.or_else(|| self.ship.as_ref().map(|ship| ship.name())),
            refused: refused.map(str::to_owned),
        }
    }

    pub(in crate::editor) fn may_go(&self, cx: &gpui::App) -> bool {
        self.controls.pathing.is_empty() && self.stakes(cx).covered(&self.given)
    }

    pub(in crate::editor) fn forget_answers(&mut self) {
        self.given = Stakes::default();
    }

    pub(in crate::editor) fn leaving(&self, cx: &gpui::App) -> bool {
        self.file_bar.read(cx).leaving()
    }

    fn may_close(&mut self, exit: Exit, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.controls.pathing.is_empty() {
            self.refuse("Wait for the file choice to finish.");
            cx.notify();
            return false;
        }
        if self.authoring.checking(cx) {
            self.file_bar
                .update(cx, |bar, cx| bar.stay(exit, window, cx));
            return false;
        }
        self.commit_entry();
        let stakes = self.stakes(cx);
        self.asked = stakes.clone();
        let risk = Risk {
            code: stakes.code,
            unsaved: stakes.work.is_some(),
            blocked: None,
            refused: stakes.refused,
            film: stakes.film,
            renames: self.files.renaming(),
        };
        let status = self.file_status();
        let verdict = self.file_bar.update(cx, |bar, cx| {
            if let Some(status) = status {
                bar.update(status, window, cx);
            }
            bar.closing(risk, exit, window, cx)
        });
        if self.file_bar.read(cx).asks_to_close() {
            self.remark = None;
        }
        let ask = verdict == Verdict::AskCode;
        self.authoring.ask_before_closing(ask, window, cx);
        if ask {
            cx.emit(TabEvent::Calls);
        }
        cx.notify();
        let goes = verdict == Verdict::Close;
        if goes {
            self.given = self.stakes(cx);
        }
        goes
    }

    pub(in crate::editor) fn asked_to_close(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.lay_down(cx);
        self.may_go(cx) || self.may_close(Exit::default(), window, cx)
    }

    pub(in crate::editor) fn asked_to_open_again(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.lay_down(cx);
        self.commit_entry();
        if self.may_go(cx) {
            return true;
        }
        if !self.controls.pathing.is_empty() {
            self.refuse("Wait for the file choice to finish.");
            cx.notify();
            return false;
        }
        self.asked = self.stakes(cx);
        let code = !self.asked.code.is_empty();
        self.file_bar
            .update(cx, |bar, cx| bar.again(code, window, cx));
        false
    }

    pub(in crate::editor::view) fn leave_code(
        &mut self,
        given: flow::Code,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.lay_down(cx);
        let exit = Exit {
            given,
            failed: None,
        };
        if self.may_close(exit, window, cx) {
            cx.emit(TabEvent::Gone);
        }
    }

    fn lay_down(&mut self, cx: &mut Context<Self>) {
        self.remark = None;
        if self.drag.is_some() {
            self.end_drag();
            self.save_workspace(cx);
        }
    }
}

fn trouble(worker: &Worker, name: &str) -> Option<Trouble> {
    let unsaved = format!("Your changes are not saved to {name}");
    let Some(reason) = &worker.workspace_error else {
        return worker.save_error.as_ref().map(|reason| Trouble {
            title: unsaved,
            reason: reason.clone(),
            ways: SAVE,
        });
    };
    if worker.stopped() {
        let title = match name {
            "" => "Gemma did not start".into(),
            name if worker.never_loaded() => format!("{name} did not load"),
            name => format!("{name} has stopped"),
        };
        return Some(Trouble {
            title,
            reason: reason.clone(),
            ways: &[Command::Again],
        });
    }
    if worker.clashes() {
        return Some(Trouble {
            title: unsaved,
            reason: reason.clone(),
            ways: if worker.never_loaded() {
                &[Command::SaveAs, Command::Again]
            } else {
                &[Command::Save, Command::SaveAs, Command::Again]
            },
        });
    }
    if worker.removed() && worker.unsaved() {
        return Some(Trouble {
            title: unsaved,
            reason: reason.clone(),
            ways: &[Command::Save],
        });
    }
    let (title, state, ways) = if !worker.never_loaded() {
        (
            format!("{name} does not load"),
            "Autosave is paused until the file loads again.",
            SAVE_AS,
        )
    } else if worker.unsaved() {
        (
            unsaved,
            "The file did not load, so Gemma does not write over it.",
            SAVE_AS,
        )
    } else {
        (
            format!("{name} did not load"),
            "Gemma does not write over it, and loads it as soon as it can.",
            &[][..],
        )
    };
    Some(Trouble {
        title,
        reason: format!("{state} {reason}"),
        ways,
    })
}

#[cfg(test)]
mod tests {
    use super::{flow::Code, *};
    use crate::editor::{
        files::Files,
        sources::Paths,
        worker::{Edit, Edited, Reply, Worker},
        workspace::Layout,
    };
    use futures::{StreamExt as _, channel::mpsc::UnboundedReceiver};
    use gemma_shared::Real as _;
    use serde_json::{Value, json};

    struct Desk {
        _folder: tempfile::TempDir,
        file: PathBuf,
        worker: Worker,
        events: UnboundedReceiver<Reply>,
        files: Files,
        bar: FileBar,
        code: Code,
        asks_code: bool,
        closed: bool,
        failed: Option<Trouble>,
    }

    const START: [f64; 2] = [-28., 0.];

    impl Desk {
        async fn new(code: Code) -> Self {
            let mut desk = Self::start(code, |_| {}).await;
            while desk.worker.unsaved() {
                desk.step().await;
            }
            assert_eq!(desk.on_disk(), json!(START));
            desk
        }

        async fn start(code: Code, change: impl Fn(&Path)) -> Self {
            let folder = tempfile::tempdir_in("target").unwrap();
            let root = folder.path().real().unwrap().join("beat");
            std::fs::create_dir_all(root.join("nodes")).unwrap();
            let node = r#"export default {
                settings: { view: setting(array(number()), [0, 0]) }, outputs: { x: number() },
                execute: ({ view }) => ({ x: view[0] }),
            }"#;
            for name in ["orbit", "spare"] {
                std::fs::write(root.join("nodes").join(name).with_extension("js"), node).unwrap();
            }
            let node = json!({"kind": "orbit", "settings": {"view": START}});
            let workspace = json!({"nodes": {"cube": node}});
            let file = root.join("workspace.json");
            std::fs::write(&file, workspace.to_string()).unwrap();
            change(&root);
            let (worker, events) = Worker::start_at(Paths { root });
            let mut desk = Self {
                _folder: folder,
                file,
                worker,
                events,
                files: Files::default(),
                bar: FileBar::default(),
                code,
                asks_code: false,
                closed: false,
                failed: None,
            };
            while desk.worker.starting() {
                desk.step().await;
            }
            desk
        }

        async fn until(&mut self, done: impl Fn(&Self) -> bool) {
            while !done(self) {
                self.worker.request_view(vec![], None, vec![]);
                self.step().await;
            }
        }

        async fn step(&mut self) {
            self.worker.dispatch_controls();
            let reply = crate::patience::soon(self.events.next()).await.unwrap();
            let edited = matches!(reply, Reply::Edited(Edited { layout: None, .. }));
            self.worker.receive(reply).unwrap();
            if edited {
                self.worker.save_workspace(Layout::default());
            }
            self.advance();
        }

        fn advance(&mut self) {
            self.files.advance(&mut self.worker, Layout::default);
            self.sync();
            if let Some(outcome) = self.files.outcome.take() {
                let next = self.bar.answered(outcome.result.map(drop));
                self.follow(next);
            }
        }

        fn sync(&mut self) {
            let path = self.worker.file().unwrap().to_owned();
            self.bar.status = Status {
                loading: self.worker.starting(),
                trouble: trouble(&self.worker, &names::known(&path)),
                path,
                editing: false,
            };
        }

        fn shown(&self) -> (&str, &str, &[Command]) {
            let lasting = self.bar.status.trouble.as_ref();
            let shown = lasting.expect("a lasting trouble");
            (&shown.title, &shown.reason, shown.ways)
        }

        fn close(&mut self, exit: Exit) {
            self.sync();
            let risk = Risk {
                code: self.code.clone(),
                unsaved: self.worker.stake().is_some(),
                ..Risk::default()
            };
            let next = self.bar.leave(risk, exit);
            self.follow(next);
        }

        fn asked(&self) -> Option<&str> {
            match &self.bar.flow.step {
                Step::Asking(Question::Close { lost, .. }, _) => {
                    lost.as_ref().map(|(reason, _)| &**reason)
                }
                step => panic!("{step:?}"),
            }
        }

        fn save_as(&mut self, path: &Path) {
            let next = self.bar.flow.decide(Way::Keep(Command::SaveAs));
            assert_eq!(next, Next::Choose(Errand::Save));
            let next = self.bar.flow.put(Put::new(Ware::Project, path.into()));
            self.follow(next);
        }

        fn follow(&mut self, next: Next) {
            match next {
                Next::Send(Request::Save) => {
                    assert!(self.files.save(&self.worker));
                    self.advance();
                }
                Next::Send(Request::Put(put)) => {
                    assert!(self.files.save_as(&self.worker, put));
                    self.advance();
                }
                Next::Exit(exit) => self.close(exit),
                Next::AskCode => self.asks_code = true,
                Next::Close => self.closed = true,
                Next::Failed(trouble) => self.failed = Some(trouble),
                Next::Nothing => {}
                next => panic!("{next:?}"),
            }
        }

        fn drag(&mut self, motions: std::ops::Range<i32>) {
            for step in motions {
                self.worker.set_field("cube", "view", json!([step, -step]));
            }
        }

        fn on_disk(&self) -> Value {
            let text = std::fs::read_to_string(&self.file).unwrap();
            let workspace: Value = serde_json::from_str(&text).unwrap();
            workspace["nodes"]["cube"]["settings"]["view"].clone()
        }
    }

    #[tokio::test]
    async fn the_end_of_a_drag_is_in_the_file_before_the_window_goes() {
        let mut early = 0;
        for replies in [0, 1, 4] {
            let mut desk = Desk::new(vec![]).await;
            desk.drag(1..17);
            for _ in 0..replies {
                if desk.worker.unsaved() {
                    desk.step().await;
                }
            }
            desk.drag(17..25);
            early += usize::from(desk.on_disk() != json!([24, -24]));
            desk.close(Exit::default());
            assert!(!desk.closed, "{replies} replies: closed with a queued edit");
            while !desk.closed {
                desk.step().await;
            }
            assert_eq!(desk.bar.flow.step, Step::Rest, "nothing to ask");
            assert_eq!(desk.on_disk(), json!([24, -24]), "{replies} replies");
        }
        assert_eq!(early, 3, "no close came before the file was written");
    }

    fn unreadable(root: &Path) {
        let file = root.join("workspace.json");
        let text = std::fs::read_to_string(&file).unwrap();
        let text = text.replace(r#""nodes":"#, r#""grid":"#);
        std::fs::write(file, text).unwrap();
    }

    fn refused() -> Option<Trouble> {
        Some(Trouble {
            title: "Could not save Beat".into(),
            reason: UNLOADED.into(),
            ways: SAVE_AS,
        })
    }

    #[tokio::test]
    async fn a_file_that_did_not_load_keeps_no_window_open() {
        let mut desk = Desk::start(vec![], unreadable).await;
        let original = std::fs::read(&desk.file).unwrap();
        desk.worker.save_workspace(Layout::default());
        desk.sync();
        let (title, reason, ways) = desk.shown();
        assert_eq!(title, "Beat did not load");
        assert!(reason.starts_with("Gemma does not write over it"));
        assert!(reason.contains("This is not a project."), "{reason}");
        assert!(ways.is_empty());
        assert!(desk.bar.status.rescue().is_none());

        let next = desk.bar.flow.begin(Command::Save);
        desk.follow(next);
        desk.until(|desk| desk.bar.resting()).await;
        assert_eq!(desk.failed.take(), refused());

        desk.close(Exit::default());
        assert!(desk.closed);
        drop(desk.worker);
        assert_eq!(std::fs::read(&desk.file).unwrap(), original);
    }

    #[tokio::test]
    async fn a_trouble_ends_when_the_file_loads_at_last() {
        let mut desk = Desk::start(vec![], unreadable).await;
        for command in [Command::Save, Command::SaveAs] {
            let mut next = desk.bar.flow.begin(command);
            if command == Command::SaveAs {
                next = desk
                    .bar
                    .flow
                    .put(Put::new(Ware::Project, desk.file.clone()));
            }
            desk.follow(next);
            desk.until(|desk| !desk.bar.busy()).await;
            assert_eq!(desk.failed.take(), refused());
        }
        let text = std::fs::read_to_string(&desk.file).unwrap();
        let text = text.replace(r#""grid":"#, r#""nodes":"#);
        std::fs::write(&desk.file, text).unwrap();
        desk.until(|desk| !desk.worker.never_loaded()).await;
        assert_eq!(desk.bar.status.trouble, None);

        std::fs::write(&desk.file, "{").unwrap();
        desk.until(|desk| desk.worker.workspace_error.is_some())
            .await;
        let (title, reason, ways) = desk.shown();
        assert_eq!(title, "Beat does not load");
        assert!(reason.starts_with("Autosave is paused until "));
        assert!(reason.ends_with("The file is damaged: the end is missing in line 1."));
        assert_eq!(ways, SAVE_AS);
        assert!(!desk.worker.unsaved());
        desk.close(Exit::default());
        assert!(!desk.closed);
        assert!(
            desk.asked()
                .unwrap()
                .starts_with("Autosave is paused until ")
        );
    }

    #[tokio::test]
    async fn a_removed_file_comes_back_only_when_someone_saves_it() {
        let mut desk = Desk::new(vec![]).await;
        std::fs::remove_file(&desk.file).unwrap();
        desk.until(|desk| desk.worker.removed()).await;
        let title = "Your changes are not saved to Beat";
        let reason = "The file was removed.";
        assert_eq!(desk.shown(), (title, reason, &[Command::Save][..]));
        desk.close(Exit::default());
        assert_eq!(desk.asked(), Some(reason));
        assert!(!desk.closed && !desk.file.exists());
        let next = desk.bar.flow.decide(Way::Keep(Command::Save));
        desk.follow(next);
        desk.until(|desk| desk.closed).await;
        assert_eq!(desk.on_disk(), json!(START));
    }

    #[tokio::test]
    async fn edits_beside_a_file_that_did_not_load_go_to_another_file_before_the_window() {
        let mut desk = Desk::start(vec![], unreadable).await;
        let original = std::fs::read(&desk.file).unwrap();
        desk.worker.queue(Edit::Add("spare".into(), Pos::default()));
        desk.sync();
        let (title, reason, ways) = desk.shown();
        assert_eq!(title, "Your changes are not saved to Beat");
        assert!(reason.ends_with("does not write over it. This is not a project."));
        assert_eq!(ways, SAVE_AS);
        let reason = reason.to_owned();
        desk.until(|desk| desk.worker.quiet()).await;
        desk.close(Exit::default());
        assert!(!desk.closed);
        assert_eq!(desk.asked(), Some(&*reason));

        for name in ["workspace.json", "nodes/../workspace.json"] {
            let path = desk.file.with_file_name(name);
            desk.save_as(&path);
            desk.until(|desk| !desk.bar.flow.busy()).await;
            assert!(!desk.closed);
            let reason = desk.asked().unwrap();
            assert!(reason.starts_with("Could not save "));
            assert!(reason.ends_with(UNLOADED));
        }
        let rescue = desk.file.with_file_name("rescue.json");
        desk.save_as(&rescue);
        desk.until(|desk| desk.closed).await;
        assert_eq!(std::fs::read(&desk.file).unwrap(), original);
        let text = std::fs::read_to_string(rescue).unwrap();
        let rescued: Value = serde_json::from_str(&text).unwrap();
        let nodes = rescued["nodes"].as_object().unwrap();
        assert!(nodes.values().all(|node| node["kind"] == "spare"));
        assert_eq!(nodes.len(), 1);
    }
}
