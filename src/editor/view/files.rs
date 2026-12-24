mod chooser;
mod field;
mod flow;
mod gallery;
mod names;
mod seam;

use super::{
    super::{
        projects::home,
        workspace::{UNLOADED, Workspace},
    },
    *,
};
use chooser::Choice;
pub(super) use flow::Command;
pub(in crate::editor) use flow::Exit;
use flow::{Code, Failure, Request, Risk, SAVE, SAVE_AS, Trouble};
use flow::{FOREIGN, Next, Question, Step, Way};
pub(in crate::editor) use gallery::Gallery;
use gallery::{GalleryEvent, Stage};
use gpui::{Animation, AnimationExt, Entity, EventEmitter, Task};
use gpui_component::input::{Input, InputState};
use library::one_line;
use std::path::{Path, PathBuf};

const GREEN: u32 = 0x70ddbd;
pub(super) const AMBER: u32 = 0xffbe76;
pub(super) const RED: u32 = 0xff9b94;
pub(super) const EDGE: u32 = 0x38404d;
pub(super) const LIT: u32 = 0x2d333e;

pub(super) const TOP: f32 = ADD_INSET + ADD_SIZE + 7.;
const SAID: Duration = Duration::from_secs(2);
const PATIENCE: Duration = Duration::from_millis(300);

#[derive(Clone, Default, PartialEq)]
pub(super) struct Status {
    pub path: PathBuf,
    pub loading: bool,
    pub trouble: Option<Trouble>,
    pub editing: bool,
}

impl Status {
    fn rescue(&self) -> Option<Command> {
        let ways = self.trouble.as_ref()?.ways;
        ways.last().copied().filter(|way| *way != Command::Open)
    }
}

pub(super) enum FileEvent {
    Begin,
    Browse,
    Moved,
    Send(Request),
    Exit(Exit),
    CloseWindow,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Verdict {
    Close,
    AskCode,
    Wait,
}

#[derive(Default)]
pub(in crate::editor) struct FileBar {
    status: Status,
    flow: flow::Flow,
    away: Option<String>,
    dialog: Option<Task<()>>,
    field: Option<(Entity<InputState>, String)>,
    said: Option<Task<()>>,
    title: String,
}

impl EventEmitter<FileEvent> for FileBar {}

pub(super) fn small(text: &str, primary: bool) -> Div {
    let style = if primary {
        ButtonStyle::PRIMARY
    } else {
        ButtonStyle::SECONDARY
    };
    style
        .apply(row())
        .h(px(28.))
        .px(px(10.))
        .rounded(px(6.))
        .flex_none()
        .cursor_pointer()
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .child(text.to_owned())
}

fn place(panel: Div) -> Div {
    div()
        .absolute()
        .left(px(MENU_LEFT))
        .top(px(TOP))
        .child(panel)
}

pub(super) fn panel(width: f32) -> Div {
    column()
        .w(px(width))
        .gap(px(8.))
        .p(px(12.))
        .rounded(px(10.))
        .bg(rgb(PANEL))
        .border_1()
        .border_color(rgb(EDGE))
        .shadow_lg()
        .text_size(px(13.))
        .occlude()
}

pub(super) fn warning(title: String, reason: String) -> Div {
    panel(340.)
        .bg(rgb(0x36291e))
        .border_color(rgb(0x5c452f))
        .child(label(title).pr(px(24.)).text_color(rgb(AMBER)))
        .child(muted(reason).text_color(rgb(0xe5cfb8)))
}

pub(super) fn closable(
    panel: Div,
    close: impl Fn(&MouseDownEvent, &mut Window, &mut gpui::App) + 'static,
) -> Div {
    let cross = row()
        .size(px(20.))
        .flex_none()
        .justify_center()
        .rounded(px(5.))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(0x5c452f)))
        .child(symbol("close.svg", px(10.), AMBER))
        .on_mouse_down(MouseButton::Left, close);
    panel
        .relative()
        .child(div().absolute().top(px(9.)).right(px(9.)).child(cross))
}

pub(super) fn buttons() -> Div {
    row().mt(px(4.)).gap(px(7.)).justify_end()
}

fn user_folder() -> Option<PathBuf> {
    dirs::home_dir()
}

impl FileBar {
    pub(super) fn has_input(&self) -> bool {
        matches!(self.flow.step, Step::Typing(_))
    }

    pub(super) fn covers(&self) -> bool {
        self.status.editing && (self.flow.open() || self.waiting())
    }

    fn waiting(&self) -> bool {
        self.flow.cancellable() || self.flow.leaving()
    }

    pub(super) fn gallery(&self) -> bool {
        self.flow.gallery()
    }

    pub(super) fn browsing(&self) -> bool {
        self.flow.step == Step::Browsing
    }

    pub(super) fn opening(&self) -> bool {
        self.flow.opening()
    }

    pub(super) fn resting(&self) -> bool {
        self.flow.step == Step::Rest
    }

    pub(super) fn asks_to_close(&self) -> bool {
        matches!(self.flow.step, Step::Asking(Question::Close { .. }, _))
    }

    pub(super) fn busy(&self) -> bool {
        self.flow.busy()
    }

    pub(super) fn asks(&self) -> bool {
        self.flow.open()
    }

    pub(super) fn calls(&self) -> bool {
        self.flow.open() || self.flow.trouble.is_some()
    }

    pub(super) fn update(&mut self, status: Status, window: &mut Window) {
        self.sync_status(status);
        let title = if self.flow.homeless {
            "Gemma".into()
        } else {
            format!("{} — Gemma", names::name(&self.status.path))
        };
        if self.title != title {
            window.set_window_title(&title);
            self.title = title;
        }
    }

    fn sync_status(&mut self, mut status: Status) {
        if let Some(trouble) = &mut status.trouble {
            trouble.reason = names::reason(&trouble.reason);
        }
        let over = |own: &Trouble| own.ways == SAVE || own.reason == UNLOADED;
        if self.status.trouble.is_some()
            && status.trouble.is_none()
            && self.flow.trouble.as_ref().is_some_and(over)
        {
            self.flow.trouble = None;
        }
        self.status = status;
        self.flow.homeless = self.status.path.as_os_str().is_empty();
        let lasting = self.status.trouble.as_ref();
        if lasting.is_none_or(|trouble| self.away.as_ref() != Some(&trouble.title)) {
            self.away = None;
        }
    }

    pub(super) fn tells(&self, reason: &str) -> bool {
        let lasting = self.status.trouble.as_ref();
        lasting.is_some_and(|trouble| trouble.reason == reason)
    }

    fn shown(&self) -> Option<&Trouble> {
        let lasting = self.status.trouble.as_ref();
        let own = self.flow.trouble.as_ref();
        own.or(lasting.filter(|_| self.away.is_none()))
    }

    fn put_away(&mut self) {
        let own = self.flow.trouble.take();
        if own.is_none_or(|own| own.ways.contains(&Command::SaveAs)) {
            self.away = self.status.trouble.as_ref().map(|t| t.title.clone());
        }
    }

    pub(super) fn command(
        &mut self,
        command: Command,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.emit(FileEvent::Begin);
        let next = self.flow.begin(command);
        self.follow(next, window, cx);
    }

    pub(super) fn answer(
        &mut self,
        answer: Result<(), Failure>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let next = self.answered(answer);
        self.follow(next, window, cx);
    }

    fn answered(&mut self, answer: Result<(), Failure>) -> Next {
        let rescue = self.status.rescue();
        let next = self.flow.answered(answer, &self.status.path, rescue);
        if let Some(own) = &mut self.flow.trouble
            && own.reason == UNLOADED
        {
            own.ways = SAVE_AS;
        }
        next
    }

    pub(super) fn closing(
        &mut self,
        code: Code,
        unsaved: bool,
        refused: Option<String>,
        exit: Exit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Verdict {
        if self.flow.cancellable() {
            self.cancel(window, cx);
        }
        let next = self.leave(code, unsaved, refused, exit);
        let verdict = match next {
            Next::CloseWindow => return Verdict::Close,
            Next::AskCode => Verdict::AskCode,
            _ => Verdict::Wait,
        };
        self.follow(next, window, cx);
        verdict
    }

    fn leave(&mut self, code: Code, unsaved: bool, refused: Option<String>, exit: Exit) -> Next {
        let rescue = self.status.rescue();
        let trouble = self.status.trouble.as_ref();
        let blocked = trouble.filter(|trouble| trouble.ways != SAVE);
        let risk = Risk {
            code,
            unsaved: unsaved || rescue.is_some(),
            blocked: blocked.map(|at| at.reason.clone()).zip(rescue),
            refused,
        };
        self.flow.closing(risk, exit, &self.status.path)
    }

    pub(super) fn stay(&mut self, exit: Exit, cx: &mut Context<Self>) {
        self.flow.stay(exit, &self.status.path);
        cx.notify();
    }

    fn follow(&mut self, next: Next, window: &mut Window, cx: &mut Context<Self>) {
        match next {
            Next::Nothing | Next::AskCode => {}
            Next::Exit(exit) => cx.emit(FileEvent::Exit(exit)),
            Next::CloseWindow => cx.emit(FileEvent::CloseWindow),
            Next::Browse => cx.emit(FileEvent::Browse),
            Next::Choose(command) => {
                let choice = chooser::choose(command, &self.start(command), window, cx);
                self.dialog = Some(cx.spawn_in(window, async move |this, cx| {
                    let choice = choice.await;
                    let _ = this.update_in(cx, |this, window, cx| {
                        this.chosen(command, choice, window, cx);
                    });
                }));
            }
            Next::Send(request) => {
                self.said = None;
                cx.emit(FileEvent::Send(request));
            }
            Next::Written => {
                self.said = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(SAID).await;
                    let _ = this.update(cx, |this, cx| {
                        this.said = None;
                        cx.notify();
                    });
                }));
            }
        }
        if !self.has_input() {
            self.field = None;
        }
        cx.emit(FileEvent::Moved);
        cx.notify();
    }

    fn start(&self, command: Command) -> PathBuf {
        let current = &self.status.path;
        let new = match command {
            Command::New => home::suggest(None),
            Command::SaveAs => home::suggest(Some(current)),
            _ => user_folder()
                .filter(|_| self.flow.homeless)
                .map(|dir| dir.join("workspace.json")),
        };
        new.unwrap_or_else(|| current.clone())
    }

    fn make(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.flow.step = Step::Choosing(Command::New);
        let chosen = path.clone();
        let made = cx.background_spawn(async move {
            home::create(&path, Workspace::fresh().as_bytes()).map_err(|e| e.to_string())
        });
        self.dialog = Some(cx.spawn_in(window, async move |this, cx| {
            let made = made.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let next = match made {
                    Ok(path) => this.flow.picked(Command::New, path, true),
                    Err(reason) => this.flow.not_made(&chosen, &reason),
                };
                this.follow(next, window, cx);
            });
        }));
    }

    fn chosen(
        &mut self,
        command: Command,
        choice: Choice,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let next = match choice {
            Ok(Some(path)) if command == Command::New => {
                self.make(path, window, cx);
                Next::Nothing
            }
            Ok(Some(path)) => self.flow.picked(command, path, true),
            Ok(None) => self.flow.cancel(),
            Err(reason) => {
                let start = self.start(command);
                let start = match command {
                    Command::Open => start.parent().unwrap_or(&start).join(""),
                    _ => start,
                };
                let start = names::full(&start, user_folder().as_deref());
                let name = start.rfind(std::path::is_separator).map_or(0, |at| at + 1);
                let name = name..start.len();
                let field = cx.new(|cx| InputState::new(window, cx).default_value(start));
                field.update(cx, |field, cx| {
                    field.focus(window, cx);
                    field.set_selected_range(name, cx);
                });
                self.field = Some((field, reason));
                self.flow.step = Step::Typing(command);
                Next::Nothing
            }
        };
        self.follow(next, window, cx);
    }

    fn pick(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let next = self.flow.picked(Command::Open, path, true);
        self.follow(next, window, cx);
    }

    pub(super) fn shut_gallery(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.cancel(window, cx);
        if self.browsing() {
            self.cancel(window, cx);
        }
    }

    fn submit_path(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Step::Typing(command), Some((field, _))) = (&self.flow.step, &self.field) else {
            return;
        };
        let folder = self.status.path.parent().unwrap_or(Path::new(""));
        let text = field.read(cx).value();
        if let Some(path) = names::typed(&text, folder, user_folder().as_deref()) {
            let next = if *command == Command::New {
                self.make(path, window, cx);
                Next::Nothing
            } else {
                self.flow.picked(*command, path, false)
            };
            self.follow(next, window, cx);
        }
    }

    fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dialog = None;
        let next = self.flow.cancel();
        self.follow(next, window, cx);
    }

    fn decide(&mut self, way: Way, window: &mut Window, cx: &mut Context<Self>) {
        let next = self.flow.decide(way);
        self.follow(next, window, cx);
    }

    pub(super) fn key(
        &mut self,
        e: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if let Some(command) = Command::pressed(&e.keystroke, cx) {
            if !e.is_held && !self.status.editing {
                self.command(command, window, cx);
            }
            return true;
        }
        let key = e.keystroke.key.as_str();
        let enter = matches!(key, "enter" | "return");
        match &self.flow.step {
            Step::Typing(_) if enter => self.submit_path(window, cx),
            Step::Typing(_) if key != "escape" => return false,
            _ if key == "escape" && self.waiting() => self.cancel(window, cx),
            Step::Asking(..) | Step::Typing(_) => match key {
                "escape" => self.cancel(window, cx),
                "up" | "left" => self.flow.mark_next(true),
                "down" | "right" => self.flow.mark_next(false),
                _ if enter || key == "space" => {
                    if let Step::Asking(_, way) = self.flow.step {
                        self.decide(way, window, cx);
                    }
                }
                _ => {}
            },
            Step::Browsing if key == "escape" => self.cancel(window, cx),
            Step::Rest if key == "escape" && self.shown().is_some() => self.put_away(),
            _ => return self.covers(),
        }
        cx.notify();
        true
    }

    pub(super) fn state(&self, cx: &Context<Self>) -> Option<Div> {
        let opening = |path: &Path| (format!("Opening {}", names::known(path)), MUTED);
        let (text, color) = match &self.flow.step {
            Step::Choosing(_) => ("Choosing a file".into(), MUTED),
            Step::Running(Request::Open { path, .. }) => opening(path),
            Step::Running(_) => ("Saving".into(), MUTED),
            _ if self.status.rescue().is_some() => ("Not saved".into(), AMBER),
            _ if self.status.trouble.is_some() => ("Not loaded".into(), AMBER),
            _ if self.said.is_some() => ("Saved".into(), GREEN),
            _ if self.status.loading => opening(&self.status.path),
            _ => return None,
        };
        let text = one_line(div())
            .max_w(px(220.))
            .text_size(px(13.))
            .text_color(rgb(color))
            .child(text);
        let cancel = self.flow.cancellable().then(|| {
            row()
                .size(px(28.))
                .flex_none()
                .justify_center()
                .rounded_full()
                .cursor_pointer()
                .hover(|s| s.bg(rgb(LIT)))
                .child(symbol("close.svg", px(10.), TEXT))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        cx.stop_propagation();
                        this.cancel(window, cx);
                    }),
                )
        });
        let state = row().min_w_0().flex_none().gap(px(6.)).child(text);
        Some(state.children(cancel))
    }

    pub(super) fn panel(&self, cx: &Context<Self>) -> Option<Div> {
        let panel = match &self.flow.step {
            Step::Asking(question, at) => self.question(question, *at, cx),
            Step::Typing(command) => self.typing(*command, cx)?,
            Step::Choosing(_) if self.covers() => self.wait("Choosing a file".into(), cx),
            Step::Running(request) if self.covers() => {
                let (verb, path) = match request {
                    Request::Open { path, .. } => ("Opening", path),
                    Request::SaveAs { path, .. } => ("Saving", path),
                    Request::Save | Request::Stop => ("Saving", &self.status.path),
                };
                self.wait(format!("{verb} {}", names::known(path)), cx)
            }
            _ => return None,
        };
        let shut = || {
            cx.listener(|this: &mut Self, _: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                this.cancel(window, cx);
            })
        };
        let covering = self.status.editing || self.gallery();
        let beside = div()
            .absolute()
            .inset_0()
            .occlude()
            .when(covering, |s| s.bg(rgba(0x06090ebd)))
            .on_mouse_down(MouseButton::Left, shut())
            .on_mouse_down(MouseButton::Middle, shut())
            .on_mouse_down(MouseButton::Right, shut());
        let panel = if covering {
            row().absolute().inset_0().justify_center().child(panel)
        } else {
            place(panel)
        };
        Some(div().absolute().inset_0().child(beside).child(panel))
    }

    pub(super) fn about(&self) -> Div {
        let path = &self.status.path;
        let folder = path.parent().unwrap_or(path);
        let trouble = self.status.trouble.as_ref();
        column()
            .flex_none()
            .px(px(9.))
            .py(px(5.))
            .gap(px(2.))
            .child(one_line(label(names::name(path))))
            .child(muted(names::full(folder, user_folder().as_deref())).min_w_0())
            .children(trouble.map(|at| {
                muted(format!("{}. {}", at.title, at.reason))
                    .pt(px(4.))
                    .text_color(rgb(AMBER))
            }))
    }

    fn question(&self, question: &Question, at: Way, cx: &Context<Self>) -> Div {
        const CLOSE: &str = "Close Gemma and lose changes?";
        const CODE: &str = "The code editor has changes that are not applied.";
        let present = names::name(&self.status.path);
        let lost = |reason: &str| format!("{present} does not hold your last changes. {reason}");
        let (title, notes, agree) = match question {
            Question::Replace(path) if *path == self.status.path => (
                format!("Replace {present}?"),
                vec![FOREIGN.into()],
                "Replace",
            ),
            Question::Replace(path) => (
                format!("Replace {}?", names::name(path)),
                vec![format!("{} already holds this file.", names::folder(path))],
                "Replace",
            ),
            Question::Discard {
                path,
                reason,
                rescue,
            } => (
                format!("Open {} and lose changes?", names::known(path)),
                vec![if rescue.is_some() {
                    lost(reason)
                } else {
                    reason.clone()
                }],
                "Lose changes",
            ),
            Question::Close {
                lost: file,
                refused,
                code,
                ..
            } => {
                let refused = refused
                    .as_ref()
                    .map(|reason| format!("Your last change was not made. {reason}"));
                let code = code.then(|| CODE.into());
                let file = file.as_ref().map(|(reason, _)| lost(reason));
                let notes = code.into_iter().chain(file);
                (CLOSE.into(), notes.chain(refused).collect(), "Lose changes")
            }
            Question::Hurry { request, code } => {
                let name = match request {
                    Request::SaveAs { path, .. } => names::name(path),
                    _ => present,
                };
                let note = format!("Your last changes are still being saved to {name}.");
                let code = code.then(|| CODE.into());
                (
                    CLOSE.into(),
                    code.into_iter().chain([note]).collect(),
                    "Lose changes",
                )
            }
        };
        panel(340.)
            .child(label(title))
            .children(notes.into_iter().map(muted))
            .child(buttons().children(question.ways().iter().map(|&way| {
                let text = match way {
                    Way::Cancel => "Cancel",
                    Way::Keep(command) => command.name(),
                    Way::Agree => agree,
                };
                small(text, false)
                    .border_1()
                    .border_color(rgb(if way == at { BLUE } else { LIT }))
                    .when(way == Way::Agree, |s| s.text_color(rgb(RED)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.decide(way, window, cx);
                        }),
                    )
            })))
    }

    fn wait(&self, message: String, cx: &Context<Self>) -> Div {
        let cancel = cx.listener(|this, _: &MouseDownEvent, window, cx| {
            cx.stop_propagation();
            this.cancel(window, cx);
        });
        let panel = panel(340.).child(label(message)).child(
            buttons().child(small("Cancel", false).on_mouse_down(MouseButton::Left, cancel)),
        );
        let late = |panel: Div, time| panel.opacity(if time < 1. { 0. } else { 1. });
        div().child(panel.with_animation("wait", Animation::new(PATIENCE), late))
    }

    fn typing(&self, command: Command, cx: &Context<Self>) -> Option<Div> {
        let (field, reason) = self.field.as_ref()?;
        let (title, verb) = match command {
            Command::New => ("Name of the new project", "Create"),
            Command::Open => ("Path of the workspace to open", "Open"),
            _ => ("Path to save the workspace to", "Save"),
        };
        let cancel = cx.listener(|this, _: &MouseDownEvent, window, cx| {
            cx.stop_propagation();
            this.cancel(window, cx);
        });
        let submit = cx.listener(|this, _: &MouseDownEvent, window, cx| {
            cx.stop_propagation();
            this.submit_path(window, cx);
        });
        Some(
            panel(400.)
                .child(label(title))
                .child(
                    div()
                        .rounded(px(6.))
                        .bg(rgb(BG))
                        .child(Input::new(field).appearance(false).text_size(px(13.))),
                )
                .child(muted(reason.as_str()))
                .child(
                    buttons()
                        .child(small("Cancel", false).on_mouse_down(MouseButton::Left, cancel))
                        .child(small(verb, true).on_mouse_down(MouseButton::Left, submit)),
                ),
        )
    }

    fn aside(&self, cx: &Context<Self>) -> Div {
        if self.flow.busy()
            && let Some(state) = self.state(cx)
        {
            return state;
        }
        let way = |name: &'static str, command| {
            row()
                .h(px(32.))
                .px(px(11.))
                .rounded(px(6.))
                .flex_none()
                .cursor_pointer()
                .text_size(px(13.))
                .text_color(rgb(0xc6cedb))
                .hover(|s| s.bg(rgb(LIT)))
                .child(name)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        let next = this.flow.choose_from_gallery(command);
                        this.follow(next, window, cx);
                    }),
                )
        };
        row()
            .flex_none()
            .child(way("New…", Command::New))
            .child(way("Open file…", Command::Open))
    }

    fn gallery_alarm(&self, cx: &Context<Self>) -> Option<Div> {
        let trouble = self.flow.trouble.as_ref()?;
        let alarm = self.trouble(trouble, cx);
        let place = row().absolute().left_0().right_0().bottom(px(20.));
        Some(place.justify_center().child(alarm.occlude()))
    }

    pub(super) fn alarm(&self, cx: &Context<Self>) -> Option<Div> {
        Some(self.trouble(self.shown()?, cx))
    }

    fn trouble(&self, trouble: &Trouble, cx: &Context<Self>) -> Div {
        let close = cx.listener(|this, _, _, cx| {
            cx.stop_propagation();
            this.put_away();
            cx.notify();
        });
        let ways = trouble.ways.iter();
        let ways = ways.filter(|way| !self.gallery() || **way != Command::Open);
        let ways: Vec<_> = ways.collect();
        let more = !ways.is_empty();
        let ways = buttons().children(ways.into_iter().map(|&way| {
            small(way.name(), false).on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.command(way, window, cx);
                }),
            )
        }));
        let alarm = warning(trouble.title.clone(), trouble.reason.clone());
        closable(alarm.when(more, |s| s.child(ways)), close)
    }
}
