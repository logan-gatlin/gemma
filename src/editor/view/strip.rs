use super::{files::TOP, *};
use crate::editor::{playback::Command, worker::Notice};

const STRIP: f32 = ADD_SIZE - 2.;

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
            .when(clear, |s| {
                let alarm = self.file_bar.update(cx, |bar, cx| bar.alarm(cx));
                s.children(alarm).children(self.warning(cx))
            })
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
        let word = |text: String, color| {
            div()
                .flex_none()
                .cursor_pointer()
                .text_size(px(13.))
                .text_color(rgb(color))
                .child(text)
        };
        let status = &self.worker.status;
        let time = if status.fault.is_some() {
            Some(word("Stopped".into(), AMBER))
        } else if !status.running {
            Some(word(format!("Paused at {}", self.time()), MUTED))
        } else if status.slow {
            Some(word(format!("Slow, {:.2}×", status.speed), AMBER))
        } else {
            None
        };
        let time = time.map(|time| time.on_mouse_down(MouseButton::Left, cx.listener(open)));
        let paused = !status.running && status.fault.is_none();
        let trail = self.trail(cx);
        let file = self.file_bar.update(cx, |bar, cx| bar.state(cx));
        let grown = trail.is_some() || file.is_some() || time.is_some();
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
        let status = &self.worker.status;
        let digits = if status.runs() { 1 } else { 2 };
        format!("{:.*} s", digits, status.position)
    }

    pub(super) fn time_trouble(&self) -> Option<(&'static str, String)> {
        let status = &self.worker.status;
        if let Some(fault) = &status.fault {
            Some(("Simulation stopped", fault.clone()))
        } else if self.worker.input_queue_full() {
            let reason = "Gemma is still working through them. Reset starts over.";
            Some(("Too many changes at once", reason.into()))
        } else if status.slow {
            let reason = format!("Runs at {:.2}× of {}×.", status.speed, status.rate);
            Some(("Simulation is slow", reason))
        } else {
            None
        }
    }

    fn code_warning(&self) -> Option<Notice> {
        let project = || {
            let reason = self.worker.project_warning.clone()?;
            Some(Notice::new("Project folder not found", reason))
        };
        let outdated = || {
            let reason = "Gemma has a new version. It runs after a restart.";
            (self.worker.snapshot.outdated).then(|| Notice::new("Restart Gemma", reason))
        };
        let trouble = self.worker.code_trouble().or_else(outdated);
        trouble.or_else(project)
    }

    pub(super) fn settle_warning(&mut self) {
        let away = self.warning_away.take();
        let reason = self.code_warning().map(|notice| notice.reason);
        self.warning_away = reason.filter(|reason| away.as_ref() == Some(reason));
    }

    fn warning(&self, cx: &mut Context<Self>) -> Option<Div> {
        let worker = &self.worker;
        if (worker.status.fault.is_some() || worker.input_queue_full())
            && let Some((title, reason)) = self.time_trouble()
        {
            let reset = button("Reset", false, cx, |this: &mut Self, _, _| {
                this.commit_entry();
                this.worker.queue(Edit::Transport(Command::Reset));
            });
            return Some(kit::warning(title, reason).child(buttons().child(reset)));
        }
        let Notice {
            title,
            reason,
            restore,
        } = self.code_warning()?;
        if self.warning_away.as_ref() == Some(&reason) || self.file_bar.read(cx).tells(&reason) {
            return None;
        }
        let panel = kit::warning(title, reason.clone()).when(restore, |s| {
            let restore = button("Restore", false, cx, Self::restore_packages);
            s.child(buttons().child(restore))
        });
        let close = cross(cx, move |this: &mut Self, _, _| {
            this.warning_away = Some(reason.clone());
        });
        Some(panel.child(corner(close)))
    }
}
