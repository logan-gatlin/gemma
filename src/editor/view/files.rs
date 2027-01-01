mod browser;
mod cover;
mod field;
mod flow;
mod front;
mod gallery;
mod names;
mod seam;
mod shelf;
mod takes;

use super::palette::{CREASE, INK, YELLOW};
use super::strip::{Cure, Lasting};
use super::{
    super::{projects::home, worker::FOREIGN, workspace::UNLOADED},
    *,
};
pub(in crate::editor) use browser::Browser;
pub(super) use browser::folder;
pub(crate) use browser::inspect;
use browser::{Berth, BrowserEvent, Ground, Start, Wish};
pub(in crate::editor) use cover::Fold;
pub(in crate::editor) use cover::{BAR_NAME, NamePlace, Plan, Stack, name_top};
pub(super) use field::UNREADABLE;
pub(in crate::editor) use flow::{Command, Errand, Rescue, Stakes};
use flow::{Exit, Failure, Put, Recovery, Request, Risk, Trouble, Ware};
use flow::{Next, Question, Step, Way};
pub(in crate::editor) use gallery::NameSeat;
pub(in crate::editor) use gallery::{Gallery, Scene, Sought};
use gallery::{GalleryEvent, Stage};
use gpui::{Animation, AnimationExt, Entity, EventEmitter, Task};
use gpui_component::input::InputState;
pub(in crate::editor) use shelf::margin;
use std::path::{Path, PathBuf};
pub(in crate::editor) use takes::{Laid, SAVE};

const SAID: Duration = Duration::from_secs(2);
const APART: f32 = 8.;
const PATIENCE: Duration = Duration::from_millis(300);
const LONG: Duration = Duration::from_secs(1);

#[derive(Clone, Default, PartialEq)]
pub(super) struct Status {
    pub path: PathBuf,
    pub loading: bool,
    pub trouble: Option<Trouble>,
    pub editing: bool,
}

impl Status {
    fn rescue(&self) -> Option<Rescue> {
        self.trouble.as_ref()?.recovery.options().1
    }
}

pub(super) enum FileEvent {
    Begin,
    Browse,
    Choose(Errand),
    Moved,
    Send(Request),
    Failed(Trouble),
    Shell(Command),
    Exit(Exit),
    Close,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Verdict {
    Close,
    AskCode,
    Wait,
}

pub(in crate::editor) type Writing = std::rc::Rc<std::cell::OnceCell<Result<PathBuf, String>>>;

#[derive(Default)]
pub(in crate::editor) struct FileBar {
    writing: Option<Writing>,
    status: Status,
    flow: flow::Flow,
    said: Option<Task<()>>,
    wait: Option<Task<()>>,
    long: bool,
    title: String,
    question_at: Pos,
    pub(super) gap: Gap,
}

impl EventEmitter<FileEvent> for FileBar {}

pub(super) fn user_folder() -> Option<PathBuf> {
    dirs::home_dir()
}

fn replacing(there: &crate::editor::files::There, path: &Path) -> String {
    let files = there
        .iter()
        .map(|(path, _)| format!("“{}”", path.display()));
    let files = gemma::words::list(files, 12).unwrap_or_else(|| path.display().to_string());
    format!("Replace {files}? Waiting for the user to choose Replace or Cancel.")
}

impl FileBar {
    pub(super) fn covers(&self) -> bool {
        self.status.editing && (self.flow.open() || self.waiting() || self.choosing())
    }

    fn waiting(&self) -> bool {
        self.flow.opening() || self.flow.putting() || self.flow.leaving()
    }

    pub(in crate::editor::view) fn describe(&self, browser: &Browser, cx: &gpui::App) -> String {
        match &self.flow.step {
            Step::Running(Request::Open(path)) => format!("Opening “{}”.", path.display()),
            Step::Running(Request::Put(put)) if put.ware == Ware::Project => {
                "Writing the project.".into()
            }
            Step::Running(Request::Put(put)) => format!("Saving “{}”.", put.path.display()),
            Step::Asking(Question::Replace { put, .. }, _) => replacing(&put.agreed, &put.path),
            Step::Asking(..) => "Waiting for the user to answer a question about closing.".into(),
            _ => browser.describe(self.recording().is_some(), cx),
        }
    }

    pub(in crate::editor) fn filing(&self) -> bool {
        self.flow.errand().is_some()
    }

    pub(in crate::editor) fn choosing(&self) -> bool {
        matches!(self.flow.step, Step::Choosing | Step::Recording(..))
    }

    fn recording(&self) -> Option<&str> {
        match &self.flow.step {
            Step::Recording(id, _) => Some(id),
            _ => None,
        }
    }

    pub(super) fn choosing_package(&self) -> bool {
        self.choosing() && self.flow.errand() == Some(Errand::Package)
    }

    pub(super) fn browsing(&self) -> bool {
        self.flow.browsing()
    }

    pub(in crate::editor) fn writing(&self) -> Option<(PathBuf, usize)> {
        match self.flow.running()? {
            Request::Put(put) => Some((put.path.clone(), put.leash.id())),
            _ => None,
        }
    }

    pub(in crate::editor) fn opening(&self) -> bool {
        self.flow.opening()
    }

    pub(super) fn resting(&self) -> bool {
        self.flow.step == Step::Rest
    }

    pub(super) fn asks_to_close(&self) -> bool {
        matches!(self.flow.step, Step::Asking(Question::Close { .. }, _))
    }

    pub(in crate::editor) fn busy(&self) -> bool {
        self.flow.busy()
    }

    pub(super) fn asks(&self) -> bool {
        self.flow.open()
    }

    fn mind(&mut self, cx: &mut Context<Self>) {
        let waits = self.status.loading || self.making() || self.opening();
        if !waits {
            self.wait = None;
            self.long = false;
        } else if self.wait.is_none() {
            self.wait = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(LONG).await;
                let _ = this.update(cx, |this, cx| {
                    this.long = true;
                    cx.notify();
                });
            }));
        }
    }

    pub(super) fn running(&self) -> Option<&Request> {
        self.flow.running()
    }

    pub(super) fn leaving(&self) -> bool {
        self.flow.leaving()
    }

    pub(super) fn making(&self) -> bool {
        self.flow.making()
    }

    pub(super) fn learn(&mut self, status: Status, cx: &mut Context<Self>) {
        self.status = status;
        self.mind(cx);
    }

    pub(super) fn update(&mut self, status: Status, window: &mut Window, cx: &mut Context<Self>) {
        self.learn(status, cx);
        let title = if self.flow.homeless {
            "Gemma".into()
        } else {
            let path = self.flow.opened().unwrap_or(&self.status.path);
            format!("{} — Gemma", names::known(path))
        };
        if self.title != title {
            window.set_window_title(&title);
            self.title = title;
        }
    }

    pub(in crate::editor) fn show_anew(&mut self) {
        self.title.clear();
    }

    pub(in crate::editor) fn begin_home(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.flow.homeless = true;
        self.command(Command::Open, window, cx);
    }

    pub(super) fn trouble(&self) -> Option<Lasting> {
        let trouble = self.status.trouble.as_ref()?;
        let word = match self.status.rescue() {
            Some(_) => "Not saved",
            None => "Not loaded",
        };
        let cures = trouble.ways().iter().copied().map(Cure::File).collect();
        Some(Lasting::new(
            word,
            trouble.title.clone(),
            trouble.reason.clone(),
            cures,
        ))
    }

    fn offers(&self, trouble: &Trouble) -> Vec<Rescue> {
        let ways = trouble.ways().iter().copied();
        let saves = self.flow.errand().is_some_and(Errand::saves);
        ways.filter(|way| !saves || *way != Rescue::SaveAs)
            .collect()
    }

    pub(in crate::editor) fn command(
        &mut self,
        command: Command,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let next = self.flow.begin(command);
        if !matches!(next, Next::Nothing | Next::Choose(_)) {
            cx.emit(FileEvent::Begin);
        }
        self.follow(next, window, cx);
    }

    pub(in crate::editor) fn watch_write(&mut self) -> Writing {
        self.writing.insert(Writing::default()).clone()
    }

    pub(in crate::editor) fn still_choosing(&self, writing: &Writing) -> bool {
        self.choosing()
            && self
                .writing
                .as_ref()
                .is_some_and(|pending| std::rc::Rc::ptr_eq(pending, writing))
    }

    pub(in crate::editor) fn export_started(&mut self, file: &Path) -> Option<Writing> {
        if matches!(self.flow.running(), Some(Request::Put(put)) if put.path == file) {
            self.writing.take()
        } else {
            None
        }
    }

    pub(in crate::editor) fn answer(
        &mut self,
        answer: Result<(), Failure>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(Request::Put(put)) = self.flow.running()
            && let Some(writing) = self.writing.take()
        {
            let result = match &answer {
                Ok(()) if put.ware == Ware::Project => Ok(self.status.path.clone()),
                Ok(()) => Ok(put.path.clone()),
                Err(Failure::Other(why)) => Err(why.clone()),
                Err(Failure::Unloaded) => Err(crate::editor::workspace::UNLOADED.into()),
                Err(Failure::Exists(there)) => Err(replacing(there, &put.path)),
            };
            let _ = writing.set(result);
        }
        let next = self.answered(answer);
        self.follow(next, window, cx);
    }

    fn answered(&mut self, answer: Result<(), Failure>) -> Next {
        self.flow.answered(answer, &self.status.path)
    }

    pub(super) fn closing(
        &mut self,
        risk: Risk,
        exit: Exit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Verdict {
        if self.flow.opening() {
            self.cancel(window, cx);
        }
        let next = self.leave(risk, exit);
        let verdict = match next {
            Next::Close => return Verdict::Close,
            Next::AskCode => Verdict::AskCode,
            _ => Verdict::Wait,
        };
        self.follow(next, window, cx);
        verdict
    }

    fn leave(&mut self, risk: Risk, exit: Exit) -> Next {
        let rescue = self.status.rescue();
        let trouble = self.status.trouble.as_ref();
        let blocked = trouble.filter(|trouble| trouble.recovery != Recovery::Retry);
        let risk = Risk {
            unsaved: risk.unsaved || rescue.is_some(),
            blocked: blocked.map(|at| at.reason.clone()).zip(rescue),
            ..risk
        };
        self.flow.closing(risk, exit)
    }

    pub(super) fn again(&mut self, stakes: &Stakes, window: &mut Window, cx: &mut Context<Self>) {
        self.flow.exports.clone_from(&stakes.exports);
        let next = self.flow.again(!stakes.code.is_empty());
        self.follow(next, window, cx);
    }

    pub(in crate::editor) fn finished(
        &mut self,
        file: &std::sync::Arc<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        self.flow.finished(file);
        cx.notify();
    }

    pub(super) fn stay(&mut self, exit: Exit, window: &mut Window, cx: &mut Context<Self>) {
        let next = self.flow.stay(exit);
        self.follow(next, window, cx);
    }

    fn follow(&mut self, next: Next, window: &mut Window, cx: &mut Context<Self>) {
        if self.asks() {
            self.question_at = window.mouse_position();
        }
        match next {
            Next::Nothing | Next::AskCode => {}
            Next::Exit(exit) => cx.emit(FileEvent::Exit(exit)),
            Next::Shell(command) => cx.emit(FileEvent::Shell(command)),
            Next::Close => cx.emit(FileEvent::Close),
            Next::Browse => cx.emit(FileEvent::Browse),
            Next::Make(order) => {
                let made = cx.background_spawn(async { home::begin() });
                cx.spawn_in(window, async move |this, cx| {
                    let made = made.await.map_err(|error| error.to_string());
                    let _ = this.update_in(cx, |this, window, cx| {
                        let fresh = made.as_ref().ok().cloned();
                        let next = this.flow.made(order, made);
                        if let (Next::Nothing, Some(fresh)) = (&next, fresh) {
                            cx.background_spawn(async move { home::sweep(&fresh) })
                                .detach();
                        }
                        this.follow(next, window, cx);
                    });
                })
                .detach();
            }
            Next::Choose(errand) => cx.emit(FileEvent::Choose(errand)),
            Next::Failed(trouble) => cx.emit(FileEvent::Failed(trouble)),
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
        self.mind(cx);
        cx.emit(FileEvent::Moved);
        cx.notify();
    }

    fn pick(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let next = self.flow.picked(path);
        self.follow(next, window, cx);
    }

    pub(super) fn open(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let next = self.flow.open_at_once(path);
        self.follow(next, window, cx);
    }

    fn put(&mut self, put: Put, window: &mut Window, cx: &mut Context<Self>) {
        let next = self.flow.put(put);
        self.follow(next, window, cx);
    }

    pub(super) fn shut_browser(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.cancel(window, cx);
    }

    pub(in crate::editor) fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let next = self.flow.cancel();
        if !self.flow.putting()
            && let Some(writing) = self.writing.take()
        {
            let _ = writing.set(Err("Saving was cancelled.".into()));
        }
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
        match &self.flow.step {
            Step::Choosing | Step::Recording(..) => return false,
            _ if key == "escape" && (self.waiting() || self.making()) => self.cancel(window, cx),
            Step::Asking(..) => {
                if let Some(way) = self.flow.press(key).filter(|_| !e.is_held) {
                    self.decide(way, window, cx);
                }
            }
            _ => return self.covers(),
        }
        cx.notify();
        true
    }

    pub(super) fn state(&self, ink: u32, cx: &Context<Self>) -> Option<Div> {
        let opening = |path: &Path| (format!("Opening {}", names::known(path)), None);
        let (text, sign) = match &self.flow.step {
            Step::Making(_) | Step::Running(Request::Open(_)) if !self.long => return None,
            Step::Making(_) => ("Making a project".into(), None),
            Step::Running(Request::Open(path)) => opening(path),
            Step::Running(Request::Rename) => ("Renaming".into(), None),
            Step::Running(_) => ("Saving".into(), None),
            _ if self.said.is_some() => ("Saved".into(), Some(palette::GREEN)),
            _ if self.status.loading && self.long => opening(&self.status.path),
            _ => return None,
        };
        let text = one_line(div())
            .max_w(px(220.))
            .text_size(px(SAYING))
            .child(text);
        let cancels = self.waiting() || self.making();
        let cancel = cancels.then(|| cross(ink, cx, Self::cancel));
        let state = row()
            .min_w_0()
            .flex_none()
            .px(px(9.))
            .gap(px(SMALL_GAP))
            .text_color(rgb(ink));
        let state = state.children(sign.map(dot)).child(text);
        Some(state.children(cancel))
    }

    fn slip(
        &mut self,
        editor: &Editor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let covering = self.status.editing || self.flow.homeless || self.filing();
        let mut at = None;
        let slip = match &self.flow.step {
            Step::Recording(id, position) => {
                let Some((title, path)) = editor.take_for(id) else {
                    self.cancel(window, cx);
                    return None;
                };
                at = Some(*position);
                editor
                    .browser
                    .update(cx, |browser, cx| browser.recording(title, &path, cx))
                    .children(editor.loudness_by(id).map(|report| {
                        div()
                            .px(px(SMALL_GAP))
                            .text_size(px(SAYING))
                            .child(format!("Last save\n{report}"))
                    }))
            }
            Step::Asking(question, way) => {
                at = covering.then_some(self.question_at);
                self.question(question, *way, cx)
            }
            Step::Running(request) if self.covers() => {
                let (verb, path) = match request {
                    Request::Open(path) => ("Opening", path),
                    Request::Put(put) => ("Saving", &put.path),
                    Request::Save | Request::Stop => ("Saving", &self.status.path),
                    Request::Rename => ("Renaming", &self.status.path),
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
        let backdrop = div()
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(MouseButton::Left, shut())
            .on_mouse_down(MouseButton::Middle, shut())
            .on_mouse_down(MouseButton::Right, shut());
        let layer = div().absolute().inset_0().child(backdrop);
        Some(if let Some(at) = at {
            let target = Bounds::centered_at(at, size(px(FIELD), px(FIELD)));
            layer.child(by_card(target, window.viewport_size(), px(QUESTION)).child(slip))
        } else if !covering {
            let place = gpui::anchored()
                .attach(self.gap.get(), gpui::Anchor::BottomLeft)
                .offset(pos(0., APART));
            layer.child(place.snap_to_window_with_margin(px(APART)).child(slip))
        } else {
            layer.child(row().absolute().inset_0().justify_center().child(slip))
        })
    }

    fn question(&self, question: &Question, at: Way, cx: &Context<Self>) -> Div {
        const CODE: &str = "The code editor has changes that are not applied.";
        let present = names::known(&self.status.path);
        let close = format!("Close {present} and lose changes?");
        let lost = |reason: &str| {
            let lost = format!("{present} does not hold your last changes. {reason}");
            lost.trim_end().to_owned()
        };
        let rolls = self.flow.exports.iter().map(|path| {
            format!(
                "{} is not finished and would be lost.",
                names::full(path, user_folder().as_deref())
            )
        });
        let mut stay = "Cancel";
        let (title, notes, agree) = match question {
            Question::Replace { put, .. } if self.flow.errand().is_none() => (
                format!("Replace {present}?"),
                vec![
                    names::full(&put.path, user_folder().as_deref()),
                    FOREIGN.into(),
                ],
                "Replace",
            ),
            Question::Replace { put, again } => {
                let names = put.agreed.iter().map(|(path, _)| names::known(path));
                let list = gemma::words::list(names, put.agreed.len()).unwrap_or_default();
                let home = user_folder();
                let mut notes: Vec<_> = put
                    .agreed
                    .iter()
                    .map(|(path, _)| names::full(path, home.as_deref()))
                    .collect();
                match (&mut notes[..], again) {
                    ([place], true) => *place += " has changed in the meantime.",
                    ([place], false) => *place += " is already there.",
                    (_, true) => {
                        notes.push("Some of these files have changed in the meantime.".into())
                    }
                    (_, false) => notes.push("These files are already there.".into()),
                }
                (format!("Replace {list}?"), notes, "Replace")
            }
            question @ Question::Close { .. } if question.is_empty() => {
                stay = "Keep going";
                (
                    format!("Close {present} and stop exporting?"),
                    rolls.collect(),
                    "Stop and close",
                )
            }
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
                let notes = code.into_iter().chain(file).chain(rolls);
                (close, notes.chain(refused).collect(), "Lose changes")
            }
            Question::Again { code } => (
                format!("Open {present} again and lose changes?"),
                code.then(|| CODE.into())
                    .into_iter()
                    .chain([lost("")])
                    .chain(rolls)
                    .collect(),
                "Lose changes",
            ),
            Question::Hurry { request, code } => {
                let saves = |name| format!("Your last changes are still being saved to {name}.");
                let note = match request {
                    Request::Put(put) if put.ware != Ware::Project => {
                        format!("{} is still being saved.", names::known(&put.path))
                    }
                    Request::Put(put) => saves(names::known(&put.path)),
                    Request::Rename => format!("{present} is still being renamed."),
                    _ => saves(present.clone()),
                };
                let code = code.then(|| CODE.into());
                (
                    close,
                    code.into_iter().chain([note]).chain(rolls).collect(),
                    "Lose changes",
                )
            }
        };
        let ways = question.ways();
        let answers = ways.iter().map(|&way| {
            let (text, face) = match way {
                Way::Cancel => (stay, CREASE),
                Way::Keep(rescue) => (rescue.word(), YELLOW),
                Way::Agree => (agree, palette::RED),
            };
            let press = move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                this.decide(way, window, cx);
            };
            let button = answer(button(text, face, cx, press), way == at);
            button.when(way == Way::Agree, |s| s.ml_auto())
        });
        kit::question(title, notes, answers)
    }

    fn wait(&self, message: String, cx: &Context<Self>) -> Div {
        let slip = kit::question(message, [], [button("Cancel", CREASE, cx, Self::cancel)]);
        let late = |slip: Div, time| slip.opacity(if time < 1. { 0. } else { 1. });
        div().child(slip.with_animation("wait", Animation::new(PATIENCE), late))
    }
}
