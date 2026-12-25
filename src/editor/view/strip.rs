use super::{files::TOP, *};
use crate::editor::{packages::Action, playback::Command, worker::Notice};

const STRIP: f32 = ADD_SIZE - 2.;

#[derive(Default)]
pub(in crate::editor) struct Strip {
    open: Option<&'static str>,
    known: Vec<String>,
}

#[derive(Clone, Copy)]
pub(super) enum Cure {
    Reset,
    Restore,
    File(files::Command),
}

pub(super) struct Lasting {
    word: &'static str,
    side: String,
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
            side: String::new(),
            title: title.into(),
            reason: reason.into(),
            cures,
            quiet: false,
        }
    }
}

impl Editor {
    pub(super) fn top_bar(&self, cx: &mut Context<Self>) -> Div {
        let bar = self.file_bar.read(cx);
        let clear = !self.shows_menu() && !bar.asks();
        column()
            .absolute()
            .top(px(ADD_INSET))
            .left(px(MENU_LEFT))
            .right(px(ADD_INSET))
            .gap(px(TOP - ADD_INSET - ADD_SIZE))
            .items_start()
            .child(self.strip(cx))
            .when(clear, |s| s.children(self.trouble_panel(cx)))
    }

    fn strip(&self, cx: &mut Context<Self>) -> Div {
        let open =
            |this: &mut Self, _: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>| {
                cx.stop_propagation();
                this.open_menu(window, cx);
                cx.notify();
            };
        let button = row()
            .relative()
            .size(px(STRIP))
            .flex_none()
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            .when(self.shows_menu(), |s| s.bg(rgb(LIT)))
            .hover(|s| s.bg(rgb(LIT)))
            .child(symbol("menu.svg", px(16.), TEXT))
            .when(self.popup.is_none(), |s| {
                let area = div().absolute().inset_0();
                s.child(controls::full_label(area, "menu".into(), "Menu (F10)"))
            })
            .on_mouse_down(MouseButton::Left, cx.listener(open));
        let status = &self.worker.status;
        let paused = !status.running && status.fault.is_none();
        let time = paused.then(|| word(format!("Paused at {}", self.time()), MUTED));
        let time = time.map(|time| time.on_mouse_down(MouseButton::Left, cx.listener(open)));
        let words = self.words(cx);
        let trail = self.trail(cx);
        let file = self.file_bar.update(cx, |bar, cx| bar.state(cx));
        let grown = trail.is_some() || file.is_some() || time.is_some() || !words.is_empty();
        row()
            .max_w_full()
            .h(px(ADD_SIZE))
            .bg(rgb(PANEL))
            .border_1()
            .border_color(rgb(EDGE))
            .rounded(px(ADD_SIZE / 2.))
            .shadow_lg()
            .occlude()
            .child(button)
            .when(grown, |s| {
                s.child(
                    row()
                        .min_w_0()
                        .pl(px(8.))
                        .pr(px(if paused { 5. } else { 15. }))
                        .gap(px(14.))
                        .children(trail)
                        .children(file)
                        .children(words)
                        .children(time.map(|time| {
                            row()
                                .flex_none()
                                .gap(px(6.))
                                .child(time)
                                .when(paused, |s| s.child(self.resume(cx)))
                        })),
                )
            })
    }

    fn resume(&self, cx: &mut Context<Self>) -> Div {
        row()
            .relative()
            .size(px(28.))
            .flex_none()
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            .hover(|s| s.bg(rgb(LIT)))
            .child(symbol("play.svg", px(13.), TEXT))
            .child(controls::full_label(
                div().absolute().inset_0(),
                "resume".into(),
                "Play (Space)",
            ))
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
            let reason = "Gemma is still working through them. Reset starts over.";
            return Some(Lasting::new(
                "Overloaded",
                "Too many changes at once",
                reason,
                reset(),
            ));
        }
        status.slow.then(|| {
            let reason = format!("It runs at {:.2}× of {}×.", status.speed, status.rate);
            Lasting {
                side: format!(", {:.2}×", status.speed),
                quiet: true,
                ..Lasting::new("Slow", "The simulation is slow", reason, vec![])
            }
        })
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
            let reason = "Gemma has a new version. It runs after a restart.";
            let notice = || Notice::new("Restart Gemma", "Restart Gemma", reason);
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
        let all = [self.time_trouble(), file, code];
        all.into_iter().flatten().collect()
    }

    pub(super) fn settle_strip(&mut self, cx: &gpui::App) {
        let lasting = self.lasting(cx);
        let loud = || lasting.iter().filter(|it| !it.quiet);
        let known = |it: &&Lasting| self.strip.known.contains(&it.reason);
        if let Some(new) = loud().find(|it| !known(it)) {
            self.strip.open = Some(new.word);
        }
        self.strip.known = loud().map(|it| it.reason.clone()).collect();
        let open = self.strip.open;
        self.strip.open = open.filter(|open| lasting.iter().any(|it| it.word == *open));
    }

    pub(super) fn reveal_trouble(&mut self, trouble: Option<Lasting>) -> bool {
        if let Some(trouble) = &trouble {
            self.strip.open = Some(trouble.word);
        }
        trouble.is_some()
    }

    pub(in crate::editor) fn fold_strip(&mut self) -> bool {
        self.strip.open.take().is_some()
    }

    pub(super) fn words(&self, cx: &Context<Self>) -> Vec<Div> {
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
                this.strip.open = (!open).then_some(it.word);
                cx.notify();
            };
            word(format!("{}{}", it.word, it.side), AMBER)
                .on_mouse_down(MouseButton::Left, cx.listener(press))
        });
        let busy = self.worker.managing();
        let busy = busy.then(|| word("Working on packages".into(), MUTED).cursor_default());
        busy.into_iter().chain(words).collect()
    }

    fn trouble_panel(&self, cx: &mut Context<Self>) -> Option<Div> {
        let mut lasting = self.lasting(cx).into_iter();
        let it = lasting.find(|it| self.strip.open == Some(it.word))?;
        let cures = it.cures.iter().map(|&cure| {
            let name = match cure {
                Cure::Reset => "Reset",
                Cure::Restore => "Restore",
                Cure::File(command) => command.name(),
            };
            button(name, false, cx, move |this: &mut Self, window, cx| {
                this.commit_entry();
                match cure {
                    Cure::Reset => this.worker.queue(Edit::Transport(Command::Reset)),
                    Cure::Restore => this.manage(Action::Restore),
                    Cure::File(command) => this
                        .file_bar
                        .update(cx, |bar, cx| bar.command(command, window, cx)),
                }
            })
        });
        let cures: Vec<_> = cures.collect();
        let close = cross(cx, |this: &mut Self, _, _| {
            this.fold_strip();
        });
        let panel = panel(340.)
            .relative()
            .child(label(it.title).pr(px(24.)).text_color(rgb(AMBER)))
            .child(muted(it.reason))
            .when(!cures.is_empty(), |s| s.child(buttons().children(cures)));
        Some(panel.child(corner(close)))
    }
}

fn word(text: String, color: u32) -> Div {
    div()
        .flex_none()
        .cursor_pointer()
        .text_size(px(13.))
        .text_color(rgb(color))
        .child(text)
}
