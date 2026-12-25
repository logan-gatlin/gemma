use super::*;
use gemma::Verdict;
use std::{rc::Rc, sync::mpsc};

type Ask = Rc<dyn Fn(String) -> mpsc::Receiver<Verdict>>;

const REST: Duration = Duration::from_millis(180);

#[derive(Default)]
pub(super) struct Checker {
    ask: Option<Ask>,
    waiting: Option<gpui::Task<()>>,
    asked: bool,
    known: bool,
    sound: bool,
}

impl Checker {
    pub fn says(&self) -> Option<bool> {
        match self {
            Self {
                waiting: Some(_),
                known: true,
                ..
            } => Some(false),
            Self { sound: true, .. } => Some(true),
            _ => None,
        }
    }

    pub fn settled(&self) -> bool {
        self.ask.is_none() || self.sound
    }

    pub fn stop(&mut self) -> bool {
        self.asked = false;
        self.waiting.take().is_some()
    }
}

impl Draft {
    pub fn with_checker(
        mut self,
        ask: impl Fn(String) -> mpsc::Receiver<Verdict> + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        self.checker.ask = Some(Rc::new(ask));
        self.check(cx);
        self
    }

    pub(super) fn check(&mut self, cx: &mut Context<Self>) {
        self.checker.sound = false;
        if !self.checker.asked {
            self.ask_after(REST, cx);
        }
    }

    pub(super) fn ask_after(&mut self, rest: Duration, cx: &mut Context<Self>) {
        let Some(ask) = self.checker.ask.clone() else {
            return;
        };
        self.checker.asked = false;
        self.checker.waiting = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(rest).await;
            let asked = this.update(cx, |draft, _| {
                draft.checker.asked = true;
                (draft.buffer.revision, ask(draft.buffer.text.to_string()))
            });
            let Ok((revision, answer)) = asked else {
                return;
            };
            let verdict = cx.background_spawn(async move { answer.recv() }).await;
            let _ = this.update(cx, |draft, cx| {
                draft.checker.stop();
                if draft.buffer.revision == revision {
                    draft.judge(verdict.unwrap_or(Verdict::Unknown), cx);
                } else {
                    draft.check(cx);
                }
            });
        }));
    }

    fn offset(&self, (line, column): (usize, usize)) -> usize {
        let text = &self.buffer.text;
        let line = self.buffer.line(line.clamp(1, text.lines_len()) - 1);
        let offset = (line.start + column.saturating_sub(1)).min(line.end);
        text.char_index_to_offset(text.offset_to_char_index(offset))
    }

    fn judge(&mut self, verdict: Verdict, cx: &mut Context<Self>) {
        self.checker.sound = matches!(verdict, Verdict::Sound(true));
        self.checker.known = verdict != Verdict::Unknown;
        self.checker.ask.take_if(|_| verdict == Verdict::Unknown);
        self.error = match verdict {
            Verdict::Fault { message, place } => Some(Diagnostic {
                offset: place.map(|place| self.offset(place)),
                full: message.clone(),
                summary: message,
            }),
            _ => None,
        };
        if self.mode == Mode::Checking {
            let Some(error) = &self.error else {
                return self.publish(cx);
            };
            if let Some(offset) = error.offset {
                self.buffer.move_to(offset, false);
            }
            self.mode = Mode::Editing;
            self.interact(false, cx);
        }
        cx.notify();
    }
}
