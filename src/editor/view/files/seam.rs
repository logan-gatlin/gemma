use super::*;
use crate::editor::{
    files::{Operation, Outcome},
    projects::{self, home},
    view::{menu::Whose, stash::Thing},
};

impl Editor {
    pub(in crate::editor) fn new_file_bar(
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<FileBar> {
        let bar = cx.new(|_| FileBar::default());
        cx.observe(&bar, |_, _, cx| cx.notify()).detach();
        cx.subscribe_in(&bar, window, Self::file_event).detach();
        let editor = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            editor
                .update(cx, |this, cx| {
                    this.asked_to_close(Exit::default(), window, cx)
                })
                .unwrap_or(true)
        });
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
            }
            FileEvent::Browse => {
                self.picker = None;
                let current = self.file().map(Path::to_owned);
                self.gallery
                    .update(cx, |gallery, cx| gallery.begin(current, window, cx));
            }
            FileEvent::Choose(errand) => {
                self.picker = None;
                self.begin_errand(*errand, window, cx);
            }
            FileEvent::Moved => {
                let bar = bar.read(cx);
                if bar.calls() && !self.authoring.editing() {
                    self.picker = None;
                    self.popup = None;
                }
                self.authoring.refocus();
            }
            FileEvent::Exit(exit) => {
                if self.may_close(exit.clone(), window, cx) {
                    close(window);
                }
                return;
            }
            FileEvent::CloseWindow => return close(window),
            FileEvent::Send(request) => match request.clone() {
                Request::Open { path, discard } => self.open_file(path, discard, cx),
                Request::Stop => self.cancel_open(cx),
                Request::Save => self.save_file(cx),
                Request::SaveAs { path, replace } => self.save_file_as(path, replace, cx),
                Request::Export { path, replace } => {
                    let seconds = self.browser.read(cx).seconds(cx).unwrap_or_default();
                    self.save_order(path, replace, seconds, window, cx);
                }
            },
        }
        cx.notify();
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
        self.settle_warning();
        let Some(status) = self.file_status() else {
            return;
        };
        self.remember_file(cx);
        let outcome = self.files.outcome.take();
        self.file_bar
            .update(cx, |bar, _| bar.update(status, window));
        match outcome {
            Some(Outcome {
                operation: Operation::Rename(former),
                result,
            }) => self.retitled(former, result, window, cx),
            Some(outcome) => self.file_bar.update(cx, |bar, cx| {
                bar.answer(outcome.result.map(drop), window, cx);
            }),
            None => {}
        }
    }

    pub(in crate::editor::view) fn retitle(
        &mut self,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.file().map(projects::title).as_ref() == Some(&name) {
            return self.shut_popup(window, cx);
        }
        self.rename_file(name, true, cx);
    }

    fn retitled(
        &mut self,
        former: Option<String>,
        result: Result<PathBuf, Failure>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(project) => {
                let title = projects::title(&project);
                match former {
                    Some(former) => self.record_title(former, title),
                    None => self.say(None, format!("The project is called {title} again."), cx),
                }
                self.gallery
                    .update(cx, |gallery, _| gallery.keep_mark(project));
                self.look_again(cx);
                self.shut_popup(window, cx);
            }
            Err(Failure::Other(reason) | Failure::Unsaved(reason)) => {
                if !self.object_to_name(&reason) {
                    self.refuse_at(pos(MENU_LEFT, TOP), reason);
                }
            }
            Err(Failure::Exists(_)) => {}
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
                GalleryEvent::Pick(path) => {
                    bar.update(cx, |bar, cx| bar.pick(path.clone(), window, cx));
                }
                GalleryEvent::New => {
                    bar.update(cx, |bar, cx| bar.command(Command::New, window, cx));
                }
                GalleryEvent::Menu(path, at) => {
                    let whose = Whose::Thing(Thing::Project(path.clone()));
                    this.open_choices(whose, *at, window, cx);
                }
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
                    if let Some(Errand::File | Errand::Folder) = bar.read(cx).flow.errand() =>
                {
                    this.set_file(path.clone(), cx);
                    bar.update(cx, |bar, cx| bar.cancel(window, cx));
                }
                BrowserEvent::Pick(path) => {
                    bar.update(cx, |bar, cx| bar.pick(path.clone(), window, cx));
                }
                BrowserEvent::NewFolder(folder, at) => {
                    this.name_folder(folder.clone(), *at, window, cx);
                }
            }
        })
        .detach();
        browser
    }

    fn begin_errand(&mut self, errand: Errand, window: &mut Window, cx: &mut Context<Self>) {
        let present = self.file().map(Path::to_owned).unwrap_or_default();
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
            Errand::File | Errand::Folder | Errand::Picture | Errand::Film => {}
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
            current: PathBuf::new(),
            opening: bar.flow.opened().map(Path::to_owned),
            covered: false,
            faces: self.faces.clone(),
        };
        if !stage.live && self.browser.read(cx).travel(now) <= 0. {
            return None;
        }
        let (state, alarm) = self.file_bar.update(cx, |bar, cx| {
            let state = bar.flow.busy().then(|| bar.state(cx)).flatten();
            (state, bar.raised_alarm(cx))
        });
        let pixels = window.scale_factor();
        let browser = self.browser.clone();
        let (layer, moving) = browser.update(cx, |browser, cx| {
            let moving = browser.advance(&stage);
            let width = |text: &str| self.line_width(text, 13., FontWeight::NORMAL);
            (browser.layer(&stage, state, pixels, &width, cx), moving)
        });
        if moving || !stage.live {
            cx.on_next_frame(window, |this, _, cx| this.redraw(cx));
        }
        layer.map(|layer| layer.children(alarm))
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
        let bar = self.file_bar.read(cx);
        let stage = Stage {
            view,
            now,
            live: bar.gallery(),
            browsing: bar.browsing(),
            current: bar.status.path.clone(),
            opening: bar.flow.opened().map(Path::to_owned),
            covered: self.browser.read(cx).travel(now) >= 1.,
            faces: self.faces.clone(),
        };
        if !stage.live && self.gallery.read(cx).travel(now) <= 0. {
            return None;
        }
        let aside = self.file_bar.update(cx, |bar, cx| bar.aside(cx));
        let alarm = self.file_bar.update(cx, |bar, cx| match bar.filing() {
            true => None,
            false => bar.raised_alarm(cx),
        });
        let pixels = window.scale_factor();
        let (layer, moving) = self.gallery.update(cx, |gallery, cx| {
            let moving = gallery.advance(&stage);
            let layer = gallery.layer(&stage, aside, pixels, cx);
            (layer, moving)
        });
        if moving || !stage.live {
            cx.on_next_frame(window, |this, _, cx| this.redraw(cx));
        }
        layer.map(|layer| layer.children(alarm))
    }

    pub(in crate::editor::view) fn gallery_key(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.file_bar.read(cx).browsing() {
            return true;
        }
        if !matches!(key, "enter" | "return" | "f2" | "f10" | "menu") {
            return false;
        }
        if self.held_key.repeats {
        } else if matches!(key, "enter" | "return") {
            self.gallery.update(cx, |gallery, cx| gallery.pick(cx));
        } else if let Some((path, at)) = self.gallery.read(cx).chosen() {
            let free = self.project_lock(&path, false, cx).is_none();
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

    pub(in crate::editor) fn browse(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.file_bar
            .update(cx, |bar, cx| bar.command(Command::Open, window, cx));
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

    fn may_close(&mut self, exit: Exit, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.authoring.checking(cx) {
            self.file_bar.update(cx, |bar, cx| bar.stay(exit, cx));
            return false;
        }
        self.commit_entry();
        let refused = self.remark.as_ref().and_then(|remark| remark.refusal());
        let risk = Risk {
            code: self.authoring.unapplied(cx),
            unsaved: self.unsaved(),
            blocked: None,
            refused: refused.map(str::to_owned),
            film: self.reel.as_ref().map(|reel| reel.name()),
        };
        let status = self.file_status();
        let verdict = self.file_bar.update(cx, |bar, cx| {
            if let Some(status) = status {
                bar.update(status, window);
            }
            bar.closing(risk, exit, window, cx)
        });
        if self.file_bar.read(cx).asks_to_close() {
            self.remark = None;
        }
        let ask = verdict == Verdict::AskCode;
        self.authoring.ask_before_closing(ask, window, cx);
        cx.notify();
        verdict == Verdict::Close
    }

    fn asked_to_close(&mut self, exit: Exit, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.remark = None;
        if matches!(self.drag, Some(Drag::Move(_))) {
            self.save_workspace();
        }
        self.may_close(exit, window, cx)
    }

    pub(in crate::editor::view) fn close(
        &mut self,
        exit: Exit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.asked_to_close(exit, window, cx) {
            close(window);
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
            ways: &[Command::Open],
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
            "Autosave is paused. Once the file loads again, it replaces what is on the canvas.",
            SAVE_AS,
        )
    } else if worker.unsaved() {
        (
            unsaved,
            "The file did not load, so Gemma does not write over it. Once it loads, it replaces \
             what is on the canvas.",
            SAVE_AS,
        )
    } else {
        (
            format!("{name} did not load"),
            "Gemma does not write over it, and loads it as soon as it can.",
            &[Command::Open][..],
        )
    };
    Some(Trouble {
        title,
        reason: format!("{state} {reason}"),
        ways,
    })
}

#[allow(clippy::disallowed_methods)]
fn close(window: &mut Window) {
    window.remove_window();
}

#[cfg(test)]
mod tests {
    use super::{flow::Code, *};
    use crate::editor::{
        files::{Files, Hands},
        sources::Paths,
        worker::{Edit, Edited, Reply, Worker},
        workspace::Layout,
    };
    use futures::{StreamExt as _, channel::mpsc::UnboundedReceiver};
    use serde_json::{Value, json};

    #[test]
    fn a_successful_retry_clears_only_the_active_file_save_warning() {
        let current = Status {
            path: "current.json".into(),
            ..Status::default()
        };
        let mut failed = current.clone();
        failed.trouble = Some(Trouble {
            title: "Not saved".into(),
            reason: "Read-only".into(),
            ways: SAVE,
        });
        for command in Command::ALL {
            let mut bar = FileBar::default();
            bar.sync_status(failed.clone());
            bar.flow.begin(command);
            if command == Command::New {
                bar.flow.made(Ok("other.json".into()));
            } else if command != Command::Save {
                bar.flow.picked("other.json".into());
            }
            let error = Failure::Other("Read-only".into());
            let rescue = Some(Command::SaveAs);
            bar.flow.answered(Err(error), &current.path, rescue);
            bar.sync_status(failed.clone());
            let warning = bar.shown().unwrap().clone();
            assert!(warning.title.starts_with("Could not"));
            bar.sync_status(current.clone());
            if command == Command::Save {
                assert!(bar.shown().is_none());
            } else {
                assert_eq!(bar.shown(), Some(&warning));
            }
        }
    }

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
            let root = folder.path().canonicalize().unwrap().join("beat");
            std::fs::create_dir_all(root.join("nodes")).unwrap();
            let node = r#"export default {
                config: { view: [0, 0] }, outputs: { x: number() },
                execute: ({ config }) => ({ x: config.view[0] }),
            }"#;
            for name in ["orbit", "spare"] {
                std::fs::write(root.join("nodes").join(name).with_extension("js"), node).unwrap();
            }
            let node = json!({"id": "cube", "kind": "orbit", "config": {"view": START}});
            let workspace = json!({"graph": {"nodes": [node]}});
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
            };
            desk.step().await;
            desk
        }

        async fn until(&mut self, done: impl Fn(&Self) -> bool) {
            while !done(self) {
                self.worker.request_view(vec![], None, false);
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
            let hands = Hands {
                busy: false,
                entry: &mut None,
            };
            let arrival = self
                .files
                .advance(&mut self.worker, false, hands, Layout::default);
            assert!(arrival.is_none());
            self.sync();
            if let Some(outcome) = self.files.outcome.take() {
                let next = self.bar.answered(outcome.result.map(drop));
                self.follow(next);
            }
        }

        fn sync(&mut self) {
            let path = self.worker.file().unwrap().to_owned();
            self.bar.sync_status(Status {
                loading: self.worker.starting(),
                trouble: trouble(&self.worker, &names::known(&path)),
                path,
                editing: false,
            });
        }

        fn shown(&self) -> (&str, &str, &[Command]) {
            let shown = self.bar.shown().expect("a panel");
            (&shown.title, &shown.reason, shown.ways)
        }

        fn close(&mut self, exit: Exit) {
            self.sync();
            let risk = Risk {
                code: self.code.clone(),
                unsaved: self.worker.unsaved(),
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
            let next = self.bar.flow.picked(path.into());
            self.follow(next);
        }

        fn follow(&mut self, next: Next) {
            match next {
                Next::Send(Request::Save) => {
                    assert!(self.files.save(&self.worker));
                    self.advance();
                }
                Next::Send(Request::SaveAs { path, replace }) => {
                    assert!(self.files.save_as(&self.worker, path, replace));
                    self.advance();
                }
                Next::Exit(exit) => self.close(exit),
                Next::AskCode => self.asks_code = true,
                Next::CloseWindow => self.closed = true,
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
            workspace["graph"]["nodes"][0]["config"]["view"].clone()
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
        let text = text.replace(r#""graph":"#, r#""grid":"#);
        std::fs::write(file, text).unwrap();
    }

    const REFUSED: (&str, &str, &[Command]) = ("Could not save Beat", UNLOADED, SAVE_AS);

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
        assert_eq!(ways, [Command::Open]);
        assert!(desk.bar.status.rescue().is_none());

        let next = desk.bar.flow.begin(Command::Save);
        desk.follow(next);
        desk.until(|desk| desk.bar.resting()).await;
        assert_eq!(desk.shown(), REFUSED);

        desk.close(Exit::default());
        assert!(desk.closed);
        drop(desk.worker);
        assert_eq!(std::fs::read(&desk.file).unwrap(), original);
    }

    #[tokio::test]
    async fn a_refusal_ends_when_the_file_loads_at_last() {
        let mut desk = Desk::start(vec![], unreadable).await;
        for command in [Command::Save, Command::SaveAs] {
            let mut next = desk.bar.flow.begin(command);
            if command == Command::SaveAs {
                next = desk.bar.flow.picked(desk.file.clone());
            }
            desk.follow(next);
            desk.until(|desk| !desk.bar.busy()).await;
            assert_eq!(desk.shown(), REFUSED);
        }
        let text = std::fs::read_to_string(&desk.file).unwrap();
        let text = text.replace(r#""grid":"#, r#""graph":"#);
        std::fs::write(&desk.file, text).unwrap();
        desk.until(|desk| !desk.worker.never_loaded()).await;
        assert!(desk.bar.shown().is_none());

        std::fs::write(&desk.file, "{").unwrap();
        desk.until(|desk| desk.worker.workspace_error.is_some())
            .await;
        let (title, reason, ways) = desk.shown();
        assert_eq!(title, "Beat does not load");
        assert!(reason.starts_with("Autosave is paused. "));
        assert!(reason.ends_with("The file is damaged: the end is missing."));
        assert_eq!(ways, SAVE_AS);
        assert!(!desk.worker.unsaved());
        desk.close(Exit::default());
        assert!(!desk.closed);
        assert!(desk.asked().unwrap().starts_with("Autosave is paused. "));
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
        assert!(reason.ends_with("it replaces what is on the canvas. This is not a project."));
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
        assert_eq!(rescued["graph"]["nodes"][0]["kind"], "spare");
    }
}
