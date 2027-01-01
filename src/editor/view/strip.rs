use super::{
    palette::{CREAM, CREASE, FADED, INK, ORANGE, RED, YELLOW},
    *,
};
use crate::editor::{packages::Action, playback::Command, worker::Notice};
use crate::settings::keys;

const APART: f32 = 8.;
const ANEW: &str = "Started over";
const HEAVY: &str = "Too heavy";

#[derive(Default)]
pub(in crate::editor) struct Strip {
    open: Option<&'static str>,
    asked: bool,
    known: Vec<(&'static str, String)>,
    read: Option<Instant>,
}

#[derive(Clone, Copy)]
pub(super) enum Cure {
    Reset,
    Restore,
    File(files::Rescue),
}

pub(super) struct Lasting {
    word: &'static str,
    title: String,
    reason: String,
    cures: Vec<Cure>,
    quiet: bool,
}

impl Lasting {
    pub fn new(
        word: &'static str,
        title: impl Into<String>,
        reason: impl Into<String>,
        cures: Vec<Cure>,
    ) -> Self {
        Self {
            word,
            title: title.into(),
            reason: reason.into(),
            cures,
            quiet: false,
        }
    }
}

impl Strip {
    pub(super) fn asked(&self) -> bool {
        self.asked && self.open.is_some()
    }
}

impl Editor {
    pub(super) fn state_of_things(&self, broad: bool, cx: &mut Context<Self>) -> Div {
        if self.authoring.editing() {
            return row();
        }
        if self.file().is_none() {
            let state = |bar: &mut FileBar, cx: &mut Context<FileBar>| bar.state(INK, cx);
            return row().children(self.file_bar.update(cx, state));
        }
        let status = &self.worker.status;
        let paused = !status.running && status.fault.is_none();
        let open = self.player_here(cx);
        let speed = (status.rate != 1. && !open).then(|| self.playing_speed());
        let time = match (paused, speed) {
            (true, Some(speed)) => Some(format!("Paused at {} · {speed}", self.time())),
            (true, None) => Some(format!("Paused at {}", self.time())),
            (false, speed) => speed,
        };
        let words = self.words(broad, cx);
        let trail = self.trail(broad, cx);
        let file = self.file_bar.update(cx, |bar, cx| bar.state(INK, cx));
        row()
            .min_w_0()
            .pl(px(12.))
            .pr(px(if paused { 4. } else { 8. }))
            .gap(px(4.))
            .children(trail)
            .children(file)
            .children(words)
            .children(time.map(|time| {
                let time = word(None, time)
                    .cursor_pointer()
                    .map(|s| match open {
                        true => s.bg(rgb(INK)).text_color(rgb(CREAM)),
                        false => s
                            .text_color(rgb(FADED))
                            .hover(|s| s.bg(rgb(bar::PATCH)).text_color(rgb(INK))),
                    })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            cx.stop_propagation();
                            this.toggle_player(window, cx);
                            cx.notify();
                        }),
                    );
                row()
                    .flex_none()
                    .gap(px(3.))
                    .child(time)
                    .children(paused.then(|| self.resume(cx)))
            }))
    }

    fn resume(&self, cx: &mut Context<Self>) -> Div {
        row()
            .relative()
            .size(px(26.))
            .flex_none()
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            .hover(|s| s.bg(rgb(CREASE)))
            .child(
                row()
                    .size(px(20.))
                    .justify_center()
                    .rounded_full()
                    .bg(rgb(YELLOW))
                    .child(symbol("play.svg", px(9.), INK)),
            )
            .children(self.hover_tip("resume".into(), &keys::beside("Play", keys::Canvas::Play)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.commit_entry();
                    this.worker.play_or_pause();
                    cx.notify();
                }),
            )
    }

    pub(super) fn time(&self) -> String {
        self.worker.status.time(Instant::now())
    }

    fn time_trouble(&self) -> Option<Lasting> {
        let status = &self.worker.status;
        let reset = || vec![Cure::Reset];
        if let Some(fault) = &status.fault {
            return Some(Lasting::new(
                "Stopped",
                "The simulation stopped",
                fault,
                reset(),
            ));
        }
        if self.worker.input_queue_full() {
            let reason = "Gemma is still working through them. \"To the start\" begins again.";
            return Some(Lasting::new(
                "Overloaded",
                "Too many changes at once",
                reason,
                reset(),
            ));
        }
        status.slow.then(|| {
            let reason = format!(
                "Ticks arrive at {:.2}× the normal rate. The requested rate is {}×.",
                status.speed, status.rate
            );
            Lasting {
                quiet: true,
                ..Lasting::new(HEAVY, "Too heavy for this computer", reason, vec![])
            }
        })
    }

    fn fall(&self) -> Option<Lasting> {
        let sound = self.worker.status.fault.is_none();
        let (at, reason) = self.worker.fell().filter(|_| sound)?;
        let title = "The simulation started over";
        let fall = || Lasting {
            quiet: true,
            ..Lasting::new(ANEW, title, reason, vec![])
        };
        self.strip.read.is_none_or(|read| *at > read).then(fall)
    }

    fn code_warning(&self) -> Option<Lasting> {
        let project = || {
            let reason = self.worker.project_warning.clone()?;
            Some(Notice::new(
                "Folder missing",
                "Project folder not found",
                reason,
            ))
        };
        let outdated = || {
            let title = "Gemma's code has changed";
            let notice = || Notice::new("Restart Gemma", title, "The change runs after a restart.");
            self.worker.snapshot.outdated.then(notice)
        };
        let notice = self.worker.code_trouble().or_else(outdated);
        let notice = notice.or_else(project)?;
        let cures = notice.restore.then_some(Cure::Restore);
        let cures = cures.into_iter().collect();
        Some(Lasting::new(
            notice.word,
            notice.title,
            notice.reason,
            cures,
        ))
    }

    fn lasting(&self, cx: &gpui::App) -> Vec<Lasting> {
        let file = self.file_bar.read(cx).trouble();
        let told = file.as_ref().map(|file| file.reason.clone());
        let code = self.code_warning();
        let code = code.filter(|code| told.as_ref() != Some(&code.reason));
        let all = [self.time_trouble(), self.fall(), file, code];
        all.into_iter().flatten().collect()
    }

    pub(super) fn settle_strip(&mut self, cx: &gpui::App) {
        let lasting = self.lasting(cx);
        self.remark
            .take_if(|remark| lasting.iter().any(|it| it.reason == remark.note.text));
        let loud = || lasting.iter().filter(|it| !it.quiet);
        let known = |it: &&Lasting| self.strip.known.contains(&(it.word, it.reason.clone()));
        if let Some(new) = loud().find(|it| !known(it)) {
            self.strip.open = Some(new.word);
            self.strip.asked = false;
        }
        self.strip.known = loud().map(|it| (it.word, it.reason.clone())).collect();
        let open = self.strip.open;
        self.strip.open = open.filter(|open| lasting.iter().any(|it| it.word == *open));
    }

    pub(super) fn reveal_trouble(&mut self, trouble: Option<Lasting>) -> bool {
        if let Some(trouble) = &trouble {
            self.strip.open = Some(trouble.word);
            self.strip.asked = true;
        }
        trouble.is_some()
    }

    pub(super) fn strip_open(&self) -> bool {
        self.strip.open.is_some()
    }

    pub(in crate::editor) fn fold_strip(&mut self) -> bool {
        let open = self.strip.open.take();
        if open == Some(ANEW) {
            self.strip.read = Some(Instant::now());
        }
        open.is_some()
    }

    fn words(&self, broad: bool, cx: &Context<Self>) -> Vec<Div> {
        let words = self.lasting(cx).into_iter().map(|it| {
            let press = move |this: &mut Self,
                              _: &MouseDownEvent,
                              window: &mut Window,
                              cx: &mut Context<Self>| {
                cx.stop_propagation();
                let open = this.picker.is_none() && this.strip.open == Some(it.word);
                if this.picker.is_some() {
                    this.shut_library(window, cx);
                }
                this.fold_strip();
                this.strip.open = (!open).then_some(it.word);
                this.strip.asked = !open;
                cx.notify();
            };
            let open = self.picker.is_none() && self.strip.open == Some(it.word);
            let sign = if it.quiet { ORANGE } else { RED };
            let whole = if broad && it.word == HEAVY {
                it.title
            } else {
                it.word.into()
            };
            word(Some(sign), whole)
                .cursor_pointer()
                .font_weight(FontWeight::MEDIUM)
                .when(open, |s| s.bg(rgb(INK)).text_color(rgb(CREAM)))
                .when(!open, |s| s.hover(|s| s.bg(rgb(bar::PATCH))))
                .on_mouse_down(MouseButton::Left, cx.listener(press))
        });
        let busy = self.worker.managing();
        let busy = busy.then(|| word(None, "Working on packages".into()).cursor_default());
        let ships = self.shipping().map(|ship| {
            let stop = cross(INK, cx, |this: &mut Self, _, cx| {
                this.stop_export(false, cx)
            });
            row()
                .flex_none()
                .child(
                    word(None, format!("Exporting {:.0} %", ship.share * 100.))
                        .cursor_default()
                        .pr(px(2.)),
                )
                .child(stop)
        });
        ships.into_iter().chain(busy).chain(words).collect()
    }

    pub(super) fn trouble_slip(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<(&'static str, gpui::AnyElement)> {
        if self.file_bar.read(cx).asks() {
            return None;
        }
        let mut lasting = self.lasting(cx).into_iter();
        let it = lasting.find(|it| self.strip.open == Some(it.word))?;
        let cures = it.cures.iter().enumerate().map(|(at, &cure)| {
            let name = match cure {
                Cure::Reset => "To the start",
                Cure::Restore => "Restore",
                Cure::File(rescue) => rescue.word(),
            };
            let face = if at == 0 { YELLOW } else { CREASE };
            button(name, face, cx, move |this: &mut Self, window, cx| {
                this.commit_entry();
                match cure {
                    Cure::Reset => this.worker.queue(Edit::Transport(Command::Reset)),
                    Cure::Restore => this.manage(Action::Restore),
                    Cure::File(rescue) => this
                        .file_bar
                        .update(cx, |bar, cx| bar.command(rescue.command(), window, cx)),
                }
            })
        });
        let cures: Vec<_> = cures.collect();
        let close = cross(INK, cx, |this: &mut Self, _, _| {
            this.fold_strip();
        });
        let slip = notice(it.title, it.reason, close);
        let slip = slip.when(!cures.is_empty(), |s| s.child(buttons().children(cures)));
        let place = div()
            .absolute()
            .right(px(ADD_INSET))
            .top(px(BAR + APART))
            .child(slip);
        Some((it.word, place.into_any_element()))
    }
}

pub(super) fn word(sign: Option<u32>, text: String) -> Div {
    row()
        .flex_none()
        .h(px(32.))
        .px(px(9.))
        .gap(px(8.))
        .rounded(px(bar::DROP))
        .text_size(px(bar::TEXT))
        .children(sign.map(dot))
        .child(text)
}
