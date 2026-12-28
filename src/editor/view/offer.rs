use super::{
    super::Tabs,
    palette::{CREAM, GREEN, INK, ORANGE, YELLOW},
    strip::word,
    *,
};
use crate::release::{self, News, Note, called};
use futures::StreamExt as _;
use gpui::{Entity, EventEmitter, Render};
use semver::Version;
use std::sync::mpsc::Sender;

const ALONE: &str = if cfg!(target_os = "linux") {
    "This copy does not update itself. The one from gemma.logan.md does."
} else {
    "This copy does not update itself. gemma.logan.md has the newest one."
};
const WARNING: &str = "Projects from before may not open in it.";

pub(in crate::editor) struct Restart;

impl EventEmitter<Restart> for Offer {}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Version,
    Connect(bool),
    Note(usize),
}

pub(in crate::editor) struct Offer {
    orders: Option<Sender<bool>>,
    news: Option<News>,
    ready: Option<Version>,
    notes: Vec<Note>,
    open: Option<(Page, Pos)>,
    alone: bool,
    home: bool,
}

impl Offer {
    pub fn new(cx: &mut Context<Self>) -> Self {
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
            alone: false,
            home: false,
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

    pub fn stand(&mut self, alone: bool, home: bool) {
        (self.alone, self.home) = (alone, home);
    }

    pub fn newer(&self) -> bool {
        self.ready.is_some()
    }

    fn updates(&self) -> bool {
        self.ready.is_some() && self.home && !self.alone
    }

    pub fn says(&self) -> bool {
        self.updates() || !self.notes.is_empty()
    }

    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    pub fn show_version(&mut self, at: Pos, cx: &mut Context<Self>) {
        self.open = Some((Page::Version, at));
        self.look(false, cx);
    }

    pub fn show_connect(&mut self, at: Pos, cx: &mut Context<Self>) {
        self.open = Some((Page::Connect(false), at));
        cx.notify();
    }

    fn hear(&mut self, news: News, cx: &mut Context<Self>) {
        let known = matches!(self.news, Some(News::Ready(_) | News::Later(_)));
        if known && news == News::Looking {
            return;
        }
        let before = self.ready.clone();
        match &news {
            News::Ready(next) => self.ready = Some(next.clone()),
            News::Looking | News::Loading(..) => {}
            News::Newest | News::Later(_) | News::Trouble(_) => self.ready = None,
        }
        self.news = Some(news);
        if self.open.is_some() || before != self.ready {
            cx.notify();
        }
    }

    pub fn look(&mut self, asked: bool, cx: &mut Context<Self>) {
        let loading = matches!(self.news, Some(News::Looking | News::Loading(..)));
        if let Some(orders) = &self.orders
            && !loading
        {
            let _ = orders.send(asked);
            self.hear(News::Looking, cx);
        }
        cx.notify();
    }

    fn sign(
        &self,
        color: u32,
        text: String,
        open: bool,
        cx: &Context<Self>,
        press: impl Fn(&mut Self, Pos, &mut Context<Self>) + 'static,
    ) -> Div {
        word(Some(color), text)
            .cursor_pointer()
            .font_weight(FontWeight::MEDIUM)
            .when(self.alone, |s| s.bg(rgb(CREAM)).text_color(rgb(INK)))
            .when(open, |s| s.bg(rgb(INK)).text_color(rgb(CREAM)))
            .when(!open, |s| s.hover(|s| s.bg(rgb(bar::PATCH))))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    press(this, e.position, cx);
                    cx.notify();
                }),
            )
    }

    fn signs(&self, cx: &Context<Self>) -> Div {
        let current = self.open.map(|(page, _)| page);
        let notes = self.notes.iter().enumerate().map(|(at, note)| {
            let page = Page::Note(at);
            let open = current == Some(page);
            self.sign(ORANGE, note.word.clone(), open, cx, move |this, at, _| {
                this.open = (!open).then_some((page, at));
            })
        });
        let ready = self.updates().then(|| {
            let open = current == Some(Page::Version);
            self.sign(
                GREEN,
                "New version".into(),
                open,
                cx,
                move |this, at, cx| {
                    if open {
                        this.open = None;
                    } else {
                        this.show_version(at, cx);
                    }
                },
            )
        });
        row()
            .h(px(if self.alone { 28. } else { BAR }))
            .gap(px(TIGHT))
            .when(self.says(), |s| s.pr(px(SPACE)))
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
        let at = match page {
            Page::Version => return Some(self.version(close, cx)),
            Page::Connect(copied) => return Some(Self::connect(copied, close, cx)),
            Page::Note(at) => at,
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

    fn connect(copied: bool, close: Div, cx: &Context<Self>) -> Div {
        let line = format!(
            "Add an MCP server called gemma for all my projects. Its command is: {} mcp",
            release::command()
        );
        let sign = if copied { "Copied" } else { "Copy" };
        let copy = button(sign, YELLOW, cx, {
            let line = line.clone();
            move |this: &mut Self, _, cx| {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(line.clone()));
                if let Some((page, _)) = &mut this.open {
                    *page = Page::Connect(true);
                }
                cx.notify();
            }
        });
        notice(
            "Connect an AI",
            "Give this line to Claude Code, Codex or another AI that can use tools:",
            close,
        )
        .child(div().font_family(fonts::CODE).child(line))
        .child(buttons().child(copy))
    }

    fn version(&self, close: Div, cx: &Context<Self>) -> Div {
        let (said, act) = match &self.news {
            _ if self.orders.is_none() => (ALONE.into(), None),
            None | Some(News::Looking) => ("Looking for a newer one.".into(), None),
            Some(News::Newest) => ("This is the newest one.".into(), None),
            Some(News::Loading(next, share)) => (
                format!("{} is loading, {:.0} %.", called(next), 100. * share),
                None,
            ),
            Some(News::Ready(next)) => {
                let restart = button("Restart to update", YELLOW, cx, |_: &mut Self, _, cx| {
                    cx.emit(Restart);
                });
                (
                    format!(
                        "{} {next} is ready and opens at the next start. {WARNING}",
                        called(next)
                    ),
                    Some(restart),
                )
            }
            Some(News::Later(next)) => (
                format!(
                    "{} {next} is ready and opens at the next start. {WARNING}",
                    called(next)
                ),
                None,
            ),
            Some(News::Trouble(said)) => {
                let again = button("Look again", YELLOW, cx, |this: &mut Self, _, cx| {
                    this.look(true, cx);
                });
                (said.clone(), Some(again))
            }
        };
        notice(release::full(), said, close).when_some(act, |s, act| s.child(buttons().child(act)))
    }
}

impl Render for Offer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let card = self.open.and_then(|(page, at)| {
            let card = self
                .page(page, cx)?
                .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                    this.open = None;
                    cx.notify();
                }));
            Some(beside(at).child(card))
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
        let home = self.at_home();
        self.offer.update(cx, |offer, _| offer.stand(alone, home));
        self.offer.clone()
    }

    pub fn note(&self, notes: impl Future<Output = Vec<Note>> + 'static, cx: &mut Context<Self>) {
        self.offer.update(cx, |_, cx| Offer::note(notes, cx));
    }
}
