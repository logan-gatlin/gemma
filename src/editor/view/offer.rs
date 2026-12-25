use super::{
    super::Tabs,
    palette::{CREAM, CREASE, FADED, GREEN, INK, ORANGE, SMALL_WORD, WORD},
    strip::word,
    *,
};
use crate::release::{self, News, Next};
use futures::StreamExt as _;
use gpui::{Entity, EventEmitter, Global, Render, WeakEntity};
use std::sync::mpsc::Sender;

const WARNING: &str = "Projects from before may not open in it.";

pub(in crate::editor) struct Restart(pub Next);

impl EventEmitter<Restart> for Offer {}

#[allow(dead_code)]
struct Seat(WeakEntity<Offer>);

impl Global for Seat {}

pub(in crate::editor) struct Offer {
    orders: Option<Sender<()>>,
    news: Option<News>,
    ready: Option<Next>,
    back: Option<String>,
    open: bool,
    over: bool,
    alone: bool,
}

#[allow(dead_code)]
pub fn look(cx: &mut gpui::App) {
    let offer = cx.try_global::<Seat>().and_then(|seat| seat.0.upgrade());
    if let Some(offer) = offer {
        offer.update(cx, |offer, cx| {
            offer.open = true;
            offer.ask(cx);
        });
    }
}

fn paper(width: f32) -> Div {
    column()
        .absolute()
        .top(px(BAR + 8.))
        .right(px(8.))
        .w(px(width))
        .p(px(14.))
        .gap(px(8.))
        .rounded(px(14.))
        .bg(rgb(CREAM))
        .text_color(rgb(INK))
        .text_size(px(WORD))
        .shadow_lg()
        .occlude()
}

fn numbered(name: &str, number: &str) -> Div {
    let name = div()
        .font_family(fonts::TITLE)
        .font_weight(FontWeight::BOLD)
        .text_size(px(17.))
        .child(name.to_owned());
    let number = div()
        .text_size(px(SMALL_WORD))
        .text_color(rgb(FADED))
        .child(number.to_owned());
    div()
        .flex()
        .items_baseline()
        .gap(px(6.))
        .child(name)
        .child(number)
}

fn act(text: String) -> Div {
    row()
        .h(px(28.))
        .px(px(13.))
        .rounded_full()
        .bg(rgb(INK))
        .hover(|s| s.bg(rgb(palette::SHADE)))
        .cursor_pointer()
        .text_color(rgb(CREAM))
        .font_weight(FontWeight::MEDIUM)
        .child(text)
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
        Self {
            orders,
            news: None,
            ready: None,
            back: release::brought_back(),
            open: false,
            over: false,
            alone: false,
        }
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
        if self.open || before != self.ready {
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

    fn sign(&self, cx: &mut Context<Self>) -> Option<Div> {
        let (color, text) = match (&self.back, &self.ready) {
            (Some(name), _) => (ORANGE, format!("{name} did not start")),
            (None, Some(next)) => (GREEN, format!("Restart into {}", next.name)),
            (None, None) => return None,
        };
        let sign = word(Some(color), text)
            .cursor_pointer()
            .font_weight(FontWeight::MEDIUM)
            .hover(|s| s.bg(rgb(CREASE)))
            .when(self.alone, |s| s.bg(rgb(CREAM)).text_color(rgb(INK)))
            .id("offer")
            .on_hover(cx.listener(|this, over, _, cx| {
                this.over = *over;
                cx.notify();
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    if this.back.is_some() {
                        this.open = true;
                    } else if let Some(next) = this.ready.clone() {
                        cx.emit(Restart(next));
                    }
                    cx.notify();
                }),
            );
        Some(row().h(px(BAR)).pr(px(8.)).child(sign))
    }

    fn card(&self, cx: &mut Context<Self>) -> Div {
        let restart = |next: &Next, cx: &mut Context<Self>| {
            let (name, next) = (next.name.clone(), next.clone());
            act(format!("Restart into {name}")).on_mouse_down(
                MouseButton::Left,
                cx.listener(move |_, _, _, cx| {
                    cx.stop_propagation();
                    cx.emit(Restart(next.clone()));
                }),
            )
        };
        let (said, act) = match (&self.back, &self.news) {
            (Some(name), _) => (
                format!("{name} did not start, so {} is back.", release::name()),
                None,
            ),
            (None, _) if self.orders.is_none() => {
                ("This Gemma does not update itself.".into(), None)
            }
            (None, None | Some(News::Looking)) => ("Looking for a newer one.".into(), None),
            (None, Some(News::Newest)) => ("This is the newest one.".into(), None),
            (None, Some(News::Loading(next, share))) => (
                format!("{} is loading, {:.0} %.", next.name, 100. * share),
                None,
            ),
            (None, Some(News::Ready(next))) => (
                format!("{} {} is ready. {WARNING}", next.name, next.version),
                Some(restart(next, cx)),
            ),
            (None, Some(News::Later(next))) => (
                format!(
                    "{} {} is ready. It can start when nothing is playing or shown. {WARNING}",
                    next.name, next.version
                ),
                None,
            ),
            (None, Some(News::Trouble(said))) => {
                let again = act("Look again".into()).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.ask(cx);
                    }),
                );
                (said.clone(), Some(again))
            }
        };
        let licenses = release::licenses().map(|folder| {
            div()
                .text_size(px(SMALL_WORD))
                .text_color(rgb(FADED))
                .hover(|s| s.text_color(rgb(INK)))
                .cursor_pointer()
                .child("Licenses")
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    cx.open_with_system(&folder)
                })
        });
        let foot = row()
            .justify_between()
            .children(licenses)
            .child(row().flex_1())
            .children(act);
        paper(290.)
            .child(numbered(
                &format!("Gemma {}", release::name()),
                release::VERSION,
            ))
            .child(div().child(said))
            .child(foot)
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.open = false;
                this.back = None;
                cx.notify();
            }))
    }
}

impl Render for Offer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let hint = self
            .ready
            .as_ref()
            .filter(|_| self.over && self.back.is_none());
        let hint = hint.map(|next| {
            paper(220.)
                .child(numbered(&next.name, &next.version.to_string()))
                .child(WARNING)
        });
        let card = self.open.then(|| self.card(cx));
        row()
            .flex_none()
            .relative()
            .children(self.sign(cx))
            .children(card.or(hint))
    }
}

impl Tabs {
    pub(in crate::editor) fn offer(&self, alone: bool, cx: &mut Context<Self>) -> Entity<Offer> {
        self.offer.update(cx, |offer, _| offer.stand(alone));
        self.offer.clone()
    }
}
