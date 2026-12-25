use super::{
    super::Tabs,
    palette::{CREAM, CREASE, GREEN, INK, ORANGE, YELLOW},
    strip::word,
    *,
};
use crate::release::{self, News, Next, Note};
use futures::StreamExt as _;
use gpui::{Entity, EventEmitter, Global, Render, WeakEntity};
use std::sync::mpsc::Sender;

const WARNING: &str = "Projects from before may not open in it.";

pub(in crate::editor) struct Restart(pub Next);

impl EventEmitter<Restart> for Offer {}

struct Seat(WeakEntity<Offer>);

impl Global for Seat {}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Version,
    Note(usize),
}

pub(in crate::editor) struct Offer {
    orders: Option<Sender<()>>,
    news: Option<News>,
    ready: Option<Next>,
    notes: Vec<Note>,
    open: Option<Page>,
    over: bool,
    alone: bool,
}

pub(super) fn look(cx: &mut gpui::App) {
    let offer = cx.try_global::<Seat>().and_then(|seat| seat.0.upgrade());
    if let Some(offer) = offer {
        offer.update(cx, |offer, cx| {
            offer.open = Some(Page::Version);
            offer.ask(cx);
        });
    }
}

impl Offer {
    pub fn new(cx: &mut Context<Self>) -> Self {
        cx.set_global(Seat(cx.weak_entity()));
        let (orders, news) = release::start().unzip();
        if let Some(mut news) = news {
            cx.spawn(async move |this, cx| {
                while let Some(news) = news.next().await {
                    if this.update(cx, |this, cx| this.hear(news, cx)).is_err() {
                        return;
                    }
                }
            })
            .detach();
        }
        Self::note(cx.background_spawn(async { release::notes() }), cx);
        Self {
            orders,
            news: None,
            ready: None,
            notes: vec![],
            open: None,
            over: false,
            alone: false,
        }
    }

    pub fn note(notes: impl Future<Output = Vec<Note>> + 'static, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let notes = notes.await;
            this.update(cx, |this, cx| {
                this.notes.extend(notes);
                cx.notify();
            })
        })
        .detach();
    }

    pub fn stand(&mut self, alone: bool) {
        self.alone = alone;
    }

    fn hear(&mut self, news: News, cx: &mut Context<Self>) {
        let before = self.ready.clone();
        match &news {
            News::Ready(next) => self.ready = Some(next.clone()),
            News::Newest | News::Later(_) => self.ready = None,
            News::Looking | News::Loading(..) | News::Trouble(_) => {}
        }
        self.news = Some(news);
        if self.open.is_some() || before != self.ready {
            cx.notify();
        }
    }

    fn ask(&mut self, cx: &mut Context<Self>) {
        let loading = matches!(self.news, Some(News::Looking | News::Loading(..)));
        if let Some(orders) = &self.orders
            && !loading
        {
            self.news = Some(News::Looking);
            let _ = orders.send(());
        }
        cx.notify();
    }

    fn sign(
        &self,
        color: u32,
        text: String,
        open: bool,
        cx: &Context<Self>,
        press: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> Div {
        word(Some(color), text)
            .cursor_pointer()
            .font_weight(FontWeight::MEDIUM)
            .when(self.alone, |s| s.bg(rgb(CREAM)).text_color(rgb(INK)))
            .when(open, |s| s.bg(rgb(INK)).text_color(rgb(CREAM)))
            .when(!open, |s| s.hover(|s| s.bg(rgb(CREASE))))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    press(this, cx);
                    cx.notify();
                }),
            )
    }

    fn signs(&self, cx: &Context<Self>) -> Div {
        let notes = self.notes.iter().enumerate().map(|(at, note)| {
            let page = Page::Note(at);
            let open = self.open == Some(page);
            self.sign(ORANGE, note.word.clone(), open, cx, move |this, _| {
                this.open = (!open).then_some(page);
            })
        });
        let ready = self.ready.clone().map(|next| {
            let text = format!("Restart into {}", next.name);
            self.sign(GREEN, text, false, cx, move |_, cx| {
                cx.emit(Restart(next.clone()));
            })
            .id("restart")
            .on_hover(cx.listener(|this, over, _, cx| {
                this.over = *over;
                cx.notify();
            }))
        });
        let any = ready.is_some() || !self.notes.is_empty();
        row()
            .h(px(if self.alone { 28. } else { BAR }))
            .gap(px(4.))
            .when(any, |s| s.pr(px(8.)))
            .children(notes)
            .children(ready)
    }

    fn page(&self, page: Page, cx: &Context<Self>) -> Option<Div> {
        let close = cross(INK, cx, move |this: &mut Self, _, _| {
            this.open = None;
            if let Page::Note(at) = page {
                this.notes.remove(at);
            }
        });
        let Page::Note(at) = page else {
            return Some(self.version(close, cx));
        };
        let note = self.notes.get(at)?;
        let page = notice(&note.word, &note.said, close);
        let cure = note.cure.clone().map(|cure| {
            let copy = button("Copy the command", YELLOW, cx, {
                let cure = cure.clone();
                move |_: &mut Self, _, cx| {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(cure.clone()));
                }
            });
            [
                said("This installs it:"),
                div().font_family(fonts::CODE).child(cure),
                buttons().child(copy),
            ]
        });
        Some(page.children(cure.into_iter().flatten()))
    }

    fn version(&self, close: Div, cx: &Context<Self>) -> Div {
        let (said, act) = match &self.news {
            _ if self.orders.is_none() => ("This Gemma does not update itself.".into(), None),
            None | Some(News::Looking) => ("Looking for a newer one.".into(), None),
            Some(News::Newest) => ("This is the newest one.".into(), None),
            Some(News::Loading(next, share)) => (
                format!("{} is loading, {:.0} %.", next.name, 100. * share),
                None,
            ),
            Some(News::Ready(next)) => {
                let restart = next.clone();
                let text = format!("Restart into {}", next.name);
                let restart = button(text, YELLOW, cx, move |_: &mut Self, _, cx| {
                    cx.emit(Restart(restart.clone()));
                });
                (
                    format!("{} {} is ready. {WARNING}", next.name, next.version),
                    Some(restart),
                )
            }
            Some(News::Later(next)) => (
                format!(
                    "{} {} is ready. It can start when nothing is playing or shown. {WARNING}",
                    next.name, next.version
                ),
                None,
            ),
            Some(News::Trouble(said)) => {
                let again = button("Look again", YELLOW, cx, |this: &mut Self, _, cx| {
                    this.ask(cx);
                });
                (said.clone(), Some(again))
            }
        };
        let licenses = release::licenses().map(|folder| {
            quiet_button("Licenses", cx, move |_: &mut Self, _, cx| {
                cx.open_with_system(&folder);
            })
        });
        let answers: Vec<_> = act.into_iter().chain(licenses).collect();
        notice(release::full(), said, close).when(!answers.is_empty(), |s| {
            s.child(buttons().children(answers))
        })
    }
}

impl Render for Offer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let hint = self.ready.as_ref().filter(|_| self.over).map(|next| {
            wide_slip(220.)
                .child(headline(format!("{} {}", next.name, next.version)))
                .child(said(WARNING))
        });
        let page = self.open.and_then(|page| self.page(page, cx)).map(|page| {
            page.on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.open = None;
                cx.notify();
            }))
        });
        let card = page.or(hint).map(|card| {
            let place = div().absolute().top(px(BAR + 8.)).right(px(8.));
            place.child(card)
        });
        row()
            .flex_none()
            .relative()
            .child(self.signs(cx))
            .children(card)
    }
}

impl Tabs {
    pub(in crate::editor) fn offer(&self, alone: bool, cx: &mut Context<Self>) -> Entity<Offer> {
        self.offer.update(cx, |offer, _| offer.stand(alone));
        self.offer.clone()
    }
}
