use super::{
    frame::{grip, rims, window_keys},
    palette::{CREAM, CREASE, INK, RED, YELLOW},
    *,
};
use crate::release::{self, Removal};
use gpui::{FocusHandle, Render};

const CLOSE: &[(&str, u32)] = &[("Close", YELLOW)];
const REMOVE: &[(&str, u32)] = &[("Cancel", CREASE), ("Remove", RED)];

pub struct Told {
    said: [String; 2],
    answers: &'static [(&'static str, u32)],
    marked: usize,
    focus: FocusHandle,
}

impl Told {
    pub const SIZE: gpui::Size<Pixels> = gpui::Size {
        width: px(460.),
        height: px(240.),
    };

    pub fn new(said: [String; 2], window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        Self {
            said,
            answers: CLOSE,
            marked: 0,
            focus,
        }
    }

    pub fn farewell(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let said = [
            "Remove Gemma?",
            "Your projects stay in the Documents folder.",
        ];
        Self {
            answers: REMOVE,
            ..Self::new(said.map(str::to_owned), window, cx)
        }
    }

    fn answer(&mut self, at: usize, cx: &mut Context<Self>) {
        if at == 0 {
            return cx.quit();
        }
        self.said[0] = "Removing Gemma".into();
        self.answers = &[];
        self.marked = 0;
        let removal = cx.background_spawn(async { release::remove() });
        cx.spawn(async move |this, cx| {
            let removal = removal.await;
            this.update(cx, |this, cx| {
                this.said = removal.said().map(str::to_owned);
                this.answers = match removal {
                    Removal::Done => CLOSE,
                    _ => REMOVE,
                };
                cx.notify();
            })
        })
        .detach();
    }

    fn key(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.answers.is_empty() || e.is_held {
            return;
        }
        if let Some(at) = answered(&e.keystroke.key, &mut self.marked, self.answers.len()) {
            self.answer(at, cx);
        }
        cx.notify();
    }
}

impl Render for Told {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bar = window.is_bare().then(|| {
            row()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(px(BAR))
                .bg(rgb(CREAM))
                .text_color(rgb(INK))
                .child(grip(None, window, cx))
                .children(window_keys(window, cx, |_: &mut Self, _, cx| cx.quit()))
        });
        let answers = self.answers.iter().enumerate().map(|(at, &(text, face))| {
            let press = move |this: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                this.answer(at, cx);
            };
            let button = answer(button(text, face, cx, press), at == self.marked);
            button.when(at > 0, |s| s.ml_auto())
        });
        let [head, note] = self.said.clone();
        row()
            .size_full()
            .relative()
            .justify_center()
            .font_family(fonts::TEXT)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .child(paper::scrap())
            .child(question(head, [note], answers).relative())
            .children(bar)
            .children(rims(window))
    }
}
