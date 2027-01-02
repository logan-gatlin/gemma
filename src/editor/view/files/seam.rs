use super::*;
use crate::editor::{
    disk::SILENT,
    document,
    files::{Leash, Operation, Outcome},
    projects,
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
            FileEvent::Choose(errand) => {
                let mut wish = Wish::new(*errand);
                if *errand == Errand::Open && !self.at_home() {
                    wish.endings
                        .extend(crate::file_kinds::media().map(str::to_owned));
                }
                self.browse_files(wish, String::new(), None, window, cx);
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
                if trouble.recovery != Recovery::Retry || !self.reveal_trouble(bar.trouble()) {
                    let text = format!("{}. {}", trouble.title, trouble.reason);
                    self.offer(text, bar.offers(trouble));
                }
            }
            FileEvent::Send(request) => match request.clone() {
                Request::Open(path) if self.at_home() => {
                    let target = self
                        .gallery
                        .as_ref()
                        .filter(|_| !bar.read(cx).filing())
                        .and_then(|gallery| gallery.read(cx).target(&path));
                    return cx.emit(TabEvent::Goes(
                        target.unwrap_or_else(|| projects::Target::new(path)),
                    ));
                }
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
                Ware::Picture(shot) => this.save_photo(shot, put, window, cx),
                Ware::Film(shot, seconds, exposure) => {
                    this.save_film(shot, seconds, exposure, put, window, cx)
                }
                Ware::Program(parcel, packing) => {
                    this.send_parcel(parcel, packing, put, window, cx)
                }
                Ware::Page(web) => this.put_web(web, put, window, cx),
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
        &mut self,
        answer: Result<(), Failure>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if answer.is_ok() {
            self.wanted = None;
        }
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

    pub(in crate::editor) fn sync_files(
        &mut self,
        visible: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !visible && self.files.outcome.is_none() {
            return;
        }
        if let Some(status) = self.file_status() {
            self.remember_file(cx);
            if visible {
                self.file_bar
                    .update(cx, |bar, cx| bar.update(status, window, cx));
                self.settle_strip(cx);
            } else {
                self.file_bar.update(cx, |bar, cx| bar.learn(status, cx));
            }
        }
        let Some(Outcome { operation, result }) = self.files.outcome.take() else {
            return;
        };
        let answer = result.as_ref().map(drop).map_err(Clone::clone);
        match operation {
            Operation::SaveAs(put) if put.leash.held().is_err() => return,
            Operation::Rename(_, _, origin) => {
                if let Some((former, field)) = origin {
                    if let Ok(project) = &result {
                        self.record_title(former, projects::title(project));
                    }
                    let result = result.map_err(|failure| match failure {
                        Failure::Exists(there) => {
                            let name = there.first().map(|(file, _)| projects::title(file));
                            Refusal::Taken(name.unwrap_or_default())
                        }
                        Failure::Other(reason) => Refusal::Other(reason),
                        Failure::Unloaded => Refusal::Other(UNLOADED.into()),
                    });
                    cx.emit(TabEvent::Renamed(result, field));
                } else {
                    match result {
                        Ok(path) => self.say(
                            None,
                            format!("The project is called {} again.", projects::title(&path)),
                            cx,
                        ),
                        Err(Failure::Other(reason)) => self.refuse(reason),
                        _ => (),
                    }
                }
                cx.notify();
                if self.file_bar.read(cx).running() != Some(&Request::Rename) {
                    return;
                }
            }
            _ => (),
        }
        self.file_bar
            .update(cx, |bar, cx| bar.answer(answer, window, cx));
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
                GalleryEvent::Changed(path) => {
                    let menu = this.choices().map(|choices| &choices.whose);
                    if matches!(menu, Some(Whose::Thing(Thing::Project(project), _)) if project.path == *path)
                        || this.renames_in_place() == Some(path)
                    {
                        this.shut_popup(window, cx);
                        this.refuse("This project has moved or been replaced.");
                        cx.notify();
                    }
                }
                GalleryEvent::Menu(project, at) => {
                    let whose = Whose::Thing(Thing::Project(project.clone()), None);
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
                    this.set_file(
                        path.clone(),
                        bar.read(cx).flow.errand() == Some(Errand::Folder),
                        cx,
                    );
                    bar.update(cx, |bar, cx| bar.cancel(window, cx));
                }
                BrowserEvent::Pick(path) if bar.read(cx).flow.errand() == Some(Errand::Compare) => {
                    bar.update(cx, |bar, cx| bar.cancel(window, cx));
                    this.browser.update(cx, |browser, _| browser.rest());
                    this.compare_file(path.clone(), cx);
                }
                BrowserEvent::Pick(path) if bar.read(cx).flow.errand() == Some(Errand::Package) => {
                    this.name_path(path, window, cx);
                    bar.update(cx, |bar, cx| bar.cancel(window, cx));
                }
                BrowserEvent::Pick(path)
                    if !this.at_home()
                        && bar.read(cx).flow.errand() == Some(Errand::Open)
                        && path.extension().is_some_and(|ext| {
                            crate::file_kinds::media().any(|e| ext.eq_ignore_ascii_case(e))
                        }) =>
                {
                    bar.update(cx, |bar, cx| bar.cancel(window, cx));
                    this.open_media(path.clone(), window, cx);
                }
                BrowserEvent::Pick(path) => {
                    bar.update(cx, |bar, cx| bar.pick(path.clone(), window, cx));
                }
                BrowserEvent::Record(seconds, exposure) => {
                    if let Some(id) = bar.read(cx).recording().map(str::to_owned) {
                        bar.update(cx, |bar, cx| bar.cancel(window, cx));
                        this.save_take(id, *seconds, *exposure, cx);
                    }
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

    fn choosing_files(
        &mut self,
        errand: Errand,
        take: Option<(String, Pos)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if (errand == Errand::Film && self.saving_film().is_some())
            || (errand == Errand::Show && self.shipping().is_some())
            || !self.file_bar.update(cx, |bar, cx| {
                if !bar.flow.choose(errand, take) {
                    return false;
                }
                bar.follow(Next::Nothing, window, cx);
                true
            })
        {
            return false;
        }
        self.browser.update(cx, |browser, _| browser.unload());
        if errand == Errand::Package {
            self.controls.aside = self.popup.take();
        } else {
            self.drop_all();
            self.leave_picker();
        }
        true
    }

    pub(in crate::editor::view) fn begin_take(
        &mut self,
        id: String,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let exposure = self
            .take_for(&id)
            .and_then(|(title, _)| (title != crate::editor::shoot::SOUND).then(|| self.exposure()));
        if self.choosing_files(Errand::Film, Some((id, at)), window, cx) {
            let seconds = self.film_length();
            self.browser.update(cx, |browser, cx| {
                browser.record(seconds, exposure, window, cx)
            });
        }
    }

    pub(in crate::editor::view) fn file_slip(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        self.file_bar
            .update(cx, |bar, cx| bar.slip(self, window, cx))
    }

    pub(in crate::editor::view) fn focus_browser(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let recording = self.file_bar.read(cx).recording().is_some();
        self.browser
            .update(cx, |browser, cx| browser.focus(recording, window, cx));
    }

    pub(in crate::editor::view) fn choose_comparison(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.browse_files(Wish::new(Errand::Compare), String::new(), None, window, cx);
    }

    pub(super) fn browse_files(
        &mut self,
        wish: Wish,
        current: String,
        from: Option<gemma::Endpoint>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let errand = wish.errand;
        if !self.choosing_files(errand, None, window, cx) {
            return false;
        }
        let file = self.file().map(Path::to_owned);
        let file = file.or_else(|| tabs::opened(cx).last().cloned());
        let file = file.unwrap_or_default();
        let project = self.worker.snapshot.project.root.clone();
        if errand == Errand::Show {
            let Some(plan) = self.plan_parcel() else {
                self.file_bar.update(cx, |bar, cx| bar.cancel(window, cx));
                return false;
            };
            let plan =
                |_: &_| plan().map(|parcel| Ware::Program(Arc::new(parcel), Default::default()));
            self.browser
                .update(cx, |browser, cx| browser.weigh(plan, cx));
        }
        let (current, film) = match from {
            Some(from) => self.prepare_order(errand, from, window, cx),
            None => (current, None),
        };
        let last = self.film_length();
        let usual = wish.endings.first().map(|ending| format!("take.{ending}"));
        let root = project.clone();
        let start = move |kind: &str, known| {
            let ground = Ground {
                file,
                project: root,
                known,
            };
            let mut start = Start::find(errand, kind, &current, &ground);
            if errand == Errand::Target && start.name.is_empty() {
                start.name = usual.unwrap_or_default();
            }
            let Some(film) = film else {
                return start;
            };
            let feeds = film.as_ref().as_ref().ok().map(|(_, feeds)| feeds);
            let seconds = feeds.and_then(|feeds| feeds.seconds).unwrap_or(last);
            let side = feeds.map_or(0, |feeds| feeds.side);
            start.length = names::length(seconds);
            start.vast = side > browser::SHOWN;
            start
        };
        self.browser.update(cx, |browser, cx| {
            browser.begin(wish, project, start, window, cx);
            browser.exposure = (errand == Errand::Film).then(|| self.exposure());
        });
        true
    }

    pub(in crate::editor::view) fn folder_moving(&self, cx: &gpui::App) -> bool {
        self.gallery
            .as_ref()
            .is_some_and(|g| g.read(cx).scene.fold.is_some())
    }

    pub(in crate::editor) fn browser_layer(
        &mut self,
        view: gpui::Size<Pixels>,
        now: Instant,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        let bar = self.file_bar.read(cx);
        let stage = Stage {
            view,
            now,
            live: bar.filing() || self.folder_moving(cx),
            browsing: bar.choosing(),
            faces: self.faces.clone(),
        };
        if !stage.live && self.browser.read(cx).stands().is_none() {
            self.browser.update(cx, |browser, _| browser.rest());
            return None;
        }
        if self.browser.read(cx).film_options.moving(now) {
            window.request_animation_frame();
        }
        if bar.recording().is_some() {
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
        layer.map(|layer| layer.into_any_element())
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
        let recording = self.file_bar.read(cx).recording().is_some();
        let taken = browser.update(cx, |browser, cx| {
            browser.key(stroke, held, recording, window, cx)
        });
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
        Some(gallery.update(cx, |gallery, cx| {
            let layer = gallery.layer(&stage, renamed.as_deref(), window, cx);
            if gallery.moving(now) {
                cx.on_next_frame(window, |_, _, cx| cx.notify());
            }
            layer
        }))
    }

    pub(in crate::editor::view) fn gallery_key(
        &mut self,
        stroke: &gpui::Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(gallery) = self.gallery.clone() else {
            return false;
        };
        let (key, things) = (stroke.key.as_str(), keys::things(stroke));
        if !self.file_bar.read(cx).browsing() {
            return true;
        }
        if things.is_none() && !matches!(key, "escape" | "enter" | "return") {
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
            let Some(project) = gallery.read(cx).target(&path) else {
                return true;
            };
            let thing = Thing::Project(project);
            if things == Some(keys::Things::Rename) && free {
                self.rename_thing(thing, at, window, cx);
            } else {
                self.open_choices(Whose::Thing(thing, None), at, window, cx);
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
        if self.visit.is_some() {
            if matches!(
                command,
                Command::Close | Command::NextTab | Command::StartPage
            ) {
                cx.emit(TabEvent::Asks(command));
            }
            return;
        }
        let stays = matches!(command, Command::Save | Command::SaveAs | Command::Export);
        if self.worker.waiting() && stays {
            return;
        }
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

    pub(in crate::editor) fn out_of_sight(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.aimed.typing_path = false;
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

    pub(in crate::editor) fn retire(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(visit) = &self.visit {
            self.hidden = true;
            self.drag = None;
            visit.watch.see(None);
            return;
        }
        self.close_inspection();
        if self.renames_in_place().is_some() {
            self.leave_name(window, cx);
        }
        self.drop_all();
        self.held_key = Default::default();
        self.hands_off(cx);
        self.drop_held(cx);
        if self.drag.is_some() {
            self.end_drag();
            self.save_workspace(cx);
        }
        self.showroom.rest_films(cx);
        self.stash.stop_seeing();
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

    pub(in crate::editor) fn come_back(
        &mut self,
        anew: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(visit) = &self.visit {
            self.hidden = false;
            visit.watch.see(Some(Default::default()));
            cx.notify();
            return;
        }
        crate::touch::front(self.worker.owner);
        if anew {
            self.look_for_projects(cx);
        }
        if std::mem::take(&mut self.hidden) {
            self.time_remark(cx);
            self.remembered = None;
            self.rescan_stash(cx);
        }
        if !window.is_visible() {
            self.rouse(cx);
            self.finish_edits(cx);
        }
        self.file_bar.update(cx, |bar, _| bar.show_anew());
        self.authoring.refocus();
        cx.notify();
    }

    pub(in crate::editor) fn wait_for_focus(&mut self) {
        self.authoring.refocus();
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
            loading: self.worker.starting() && !self.canvas.preparing(),
            trouble: trouble(&self.worker, &names::known(&path)),
            path,
            editing: self.authoring.editing(),
        })
    }

    pub(in crate::editor) fn untouched(&self, cx: &gpui::App) -> bool {
        self.history.untouched() && self.worker.untouched() && self.stakes(cx) == Stakes::default()
    }

    fn stakes(&self, cx: &gpui::App) -> Stakes {
        let refused = self.remark.as_ref().and_then(|remark| remark.refusal());
        let running = self.file_bar.read(cx).running().cloned();
        let renames = self.files.renaming().then_some(Request::Rename);
        Stakes {
            work: self.worker.stake(),
            code: self.authoring.unapplied(cx),
            entry: self.controls.entry.is_some() || self.types_channel(),
            running: running.or(renames),
            exports: self.exports.iter().map(|job| job.file.clone()).collect(),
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

    pub(in crate::editor) fn only_saves(&self, cx: &gpui::App) -> bool {
        let stakes = Stakes {
            work: None,
            ..self.stakes(cx)
        };
        let saves = Stakes {
            running: Some(Request::Save),
            ..Stakes::default()
        };
        self.leaving(cx) && self.worker.sound() && stakes == saves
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
            exports: stakes.exports,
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
        self.file_bar
            .update(cx, |bar, cx| bar.again(&self.asked, window, cx));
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
        self.drop_held(cx);
        if self.drag.is_some() {
            self.end_drag();
            self.save_workspace(cx);
        }
    }
}

fn trouble(worker: &Worker, name: &str) -> Option<Trouble> {
    let unsaved = format!("Your changes are not saved to {name}");
    let Some(problem) = &worker.workspace_error else {
        return Some(Trouble {
            title: unsaved,
            reason: worker.save_error.clone()?,
            recovery: Recovery::Retry,
        });
    };
    let never = worker.never_loaded();
    let reason = problem.reason();
    let load = format!("{name} did not load");
    let (title, state, recovery) = if worker.stopped() {
        let title = match name {
            "" => "Gemma did not start".into(),
            _ if never => load,
            _ => format!("{name} has stopped"),
        };
        (title, "", Recovery::Again)
    } else if worker.clashes() {
        (unsaved, "", Recovery::Changed(!never))
    } else if worker.removed() && worker.unsaved() {
        (unsaved, "", Recovery::Restore)
    } else if !never {
        (
            format!("{name} does not load"),
            "Autosave is paused until the file loads again. ",
            Recovery::Copy,
        )
    } else if worker.unsaved() {
        (
            unsaved,
            "The file did not load, so Gemma does not write over it. ",
            Recovery::Copy,
        )
    } else {
        (
            load,
            "Gemma does not write over it, and loads it as soon as it can. ",
            Recovery::None,
        )
    };
    Some(Trouble {
        title,
        reason: format!("{state}{reason}"),
        recovery,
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
            assert_eq!(desk.on_disk(), START);
            desk
        }

        async fn start(code: Code, change: impl Fn(&Path)) -> Self {
            let folder = tempfile::tempdir_in("target").unwrap();
            let root = folder.path().real().unwrap().join("beat");
            std::fs::create_dir_all(root.join("nodes")).unwrap();
            let node = r#"export default class {
                view = [0, 0];
                static test = 'in view:number[]; out x:number';
                execute({ view }) { return { x: view?.[0] ?? null }; }
            }"#;
            for name in ["orbit", "spare"] {
                std::fs::write(root.join("nodes").join(name).with_extension("js"), node).unwrap();
            }
            let node = json!({"kind": "orbit", "values": {"view": START}});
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
                self.worker.request_view(vec![], None, None);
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

        fn shown(&self) -> (&str, &str, &[Rescue]) {
            let lasting = self.bar.status.trouble.as_ref();
            let shown = lasting.expect("a lasting trouble");
            (&shown.title, &shown.reason, shown.ways())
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
            let next = self.bar.flow.decide(Way::Keep(Rescue::SaveAs));
            assert_eq!(next, Next::Choose(Errand::Save));
            assert!(self.bar.flow.choose(Errand::Save, None));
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

        fn on_disk(&self) -> [f64; 2] {
            let text = crate::patience::until(|| std::fs::read_to_string(&self.file));
            let mut workspace: Value = serde_json::from_str(&text).unwrap();
            serde_json::from_value(workspace["nodes"]["cube"]["values"]["view"].take()).unwrap()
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
            early += usize::from(desk.on_disk() != [24., -24.]);
            desk.close(Exit::default());
            assert!(!desk.closed, "{replies} replies: closed with a queued edit");
            while !desk.closed {
                desk.step().await;
            }
            assert_eq!(desk.bar.flow.step, Step::Rest, "nothing to ask");
            assert_eq!(desk.on_disk(), [24., -24.], "{replies} replies");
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
            recovery: Recovery::Copy,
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
                assert!(desk.bar.flow.choose(Errand::Save, None));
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
        assert_eq!(ways, [Rescue::SaveAs]);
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
        assert_eq!(desk.shown(), (title, reason, &[Rescue::Save][..]));
        desk.close(Exit::default());
        assert_eq!(desk.asked(), Some(reason));
        assert!(!desk.closed && !desk.file.exists());
        let next = desk.bar.flow.decide(Way::Keep(Rescue::Save));
        desk.follow(next);
        desk.until(|desk| desk.closed).await;
        assert_eq!(desk.on_disk(), START);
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
        assert_eq!(ways, [Rescue::SaveAs]);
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
