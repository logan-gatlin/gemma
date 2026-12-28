use super::{
    frame::{rims, window_bar},
    palette::{CREASE, RED, YELLOW},
    *,
};
use crate::release::{self, Crash, Removal};
use gpui::{FocusHandle, Render, WeakEntity};

type Answers = &'static [(&'static str, u32, Step)];

const CLOSE: Answers = &[("Close", YELLOW, Step::Close)];
const STOP: Answers = &[("Stop retrying", YELLOW, Step::Close)];
const REMOVE: Answers = &[
    ("Cancel", CREASE, Step::Close),
    ("Remove", RED, Step::Remove),
];
const CRASH: Answers = &[
    ("Open again", YELLOW, Step::Again),
    ("Go back", CREASE, Step::Back),
];

#[derive(Clone, Copy)]
enum Step {
    Close,
    Remove,
    Again,
    Back,
}

pub struct Told {
    said: [String; 2],
    answers: Answers,
    crash: Option<Crash>,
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
        glove::put_on(WeakEntity::new_invalid(), cx);
        Self {
            said,
            answers: CLOSE,
            crash: None,
            marked: 0,
            focus,
        }
    }

    pub fn retry(said: [String; 2], window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            answers: STOP,
            ..Self::new(said, window, cx)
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

    pub fn crash(crash: Crash, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let said = crash.said();
        Self {
            answers: CRASH,
            crash: Some(crash),
            ..Self::new(said, window, cx)
        }
    }

    fn answer(&mut self, step: Step, cx: &mut Context<Self>) {
        match (step, self.crash.take()) {
            (Step::Again, Some(crash)) => crash.open_again(),
            (Step::Back, Some(crash)) => crash.go_back(),
            _ => {}
        }
        if !matches!(step, Step::Remove) {
            return cx.quit();
        }
        self.said[0] = "Removing Gemma".into();
        self.answers = &[];
        self.marked = 0;
        let removal = cx.background_spawn(async { release::remove() });
        cx.spawn(async move |this, cx| {
            let removal = removal.await;
            this.update(cx, |this, cx| {
                this.answers = match removal {
                    Removal::Done => CLOSE,
                    _ => REMOVE,
                };
                this.said = removal.said();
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
            self.answer(self.answers[at].2, cx);
        }
        cx.notify();
    }
}

impl Render for Told {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bar = window.is_bare().then(|| {
            let close = |_: &mut Self, _: &mut Window, cx: &mut Context<Self>| cx.quit();
            window_bar(close, window, cx)
        });
        let answers = self
            .answers
            .iter()
            .enumerate()
            .map(|(at, &(text, face, step))| {
                let press = move |this: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                    this.answer(step, cx);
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
            .child(
                question(head, [note], answers)
                    .max_h(window.viewport_size().height - px(2. * INSET))
                    .relative(),
            )
            .children(bar)
            .children(rims(window))
    }
}
