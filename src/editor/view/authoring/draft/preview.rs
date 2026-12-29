use super::*;
use std::task::Poll;

impl Draft {
    pub fn annotate(&mut self, fault: Option<&CodeError>) {
        self.error = fault.map(|error| {
            let offset = error.place.map(|(line, column)| {
                let text = &self.buffer.text;
                let line = self.buffer.line(line.clamp(1, text.lines_len()) - 1);
                line.start + letter_offset(&text.slice(line.clone()).to_string(), column)
            });
            Diagnostic {
                offset,
                full: error.message.clone(),
                summary: trace::message(&error.message).to_owned(),
            }
        });
    }

    pub fn preview(&mut self, cx: &mut Context<Self>) {
        let Some(preview) = &self.preview else { return };
        let run = preview.clone();
        let text = self.buffer.text.clone();
        self.running = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(180))
                .await;
            let text: Arc<str> = text.to_string().into();
            let fault = loop {
                match run(text.clone()).await {
                    Ok(Ok(Poll::Ready(fault))) => break fault,
                    Ok(Ok(Poll::Pending)) => {
                        cx.background_executor()
                            .timer(Duration::from_millis(16))
                            .await
                    }
                    Ok(Err(error)) => {
                        break Some(CodeError {
                            message: error.to_string(),
                            place: None,
                        });
                    }
                    Err(_) => {
                        break Some(CodeError {
                            message: "The project closed.".into(),
                            place: None,
                        });
                    }
                }
            };
            let _ = this.update(cx, |draft, cx| {
                draft.running = None;
                draft.annotate(fault.as_ref());
                if draft.mode == Mode::Reading {
                    draft.mode = Mode::Editing;
                    if fault.is_none() {
                        draft.publish(cx);
                    }
                }
                cx.notify();
            });
        }));
    }
}
