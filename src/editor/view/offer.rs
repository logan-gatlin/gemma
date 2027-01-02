use super::{
    super::Tabs,
    palette::{CREAM, FADED, GREEN, INK, ORANGE, YELLOW},
    strip::word,
    *,
};
use crate::release::{self, News, Note, Order, called};
use futures::StreamExt as _;
use gpui::{Entity, EventEmitter, Render};
use semver::Version;
use std::sync::mpsc::Sender;

const ALONE: &str = if cfg!(target_os = "linux") {
    "This copy does not update itself. The one from logan.md/gemma does."
} else {
    "This copy does not update itself. logan.md/gemma has the newest one."
};
const AFTER: &str =
    "What is open now comes back, but a new version cannot always read older projects.";

pub(in crate::editor) struct Restart;

impl EventEmitter<Restart> for Offer {}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Version,
    Connect(bool),
    Note(usize),
}

#[derive(Clone, Copy, PartialEq)]
enum Form {
    Whole,
    Number,
    Dot,
}

pub(in crate::editor) struct Offer {
    orders: Option<Sender<Order>>,
    news: Option<News>,
    ready: Option<Version>,
    next: Option<Version>,
    notes: Vec<Note>,
    open: Option<(Page, Pos)>,
    alone: bool,
    form: Form,
    seat: Gap,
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
            next: None,
            notes: vec![],
            open: None,
            alone: false,
            form: Form::Whole,
            seat: Gap::default(),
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

    fn stand(&mut self, alone: bool, room: f32, window: &Window) {
        self.alone = alone;
        let forms = [Form::Whole, Form::Number];
        let fits = |form: &Form| self.reach(*form, window) <= room;
        self.form = forms.into_iter().find(fits).unwrap_or(Form::Dot);
        if !self.updates() {
            self.seat.take();
        }
    }

    pub fn wide(&self) -> f32 {
        self.seat.get().size.width.into()
    }

    fn reach(&self, form: Form, window: &Window) -> f32 {
        let (color, text) = self.sign_for(form).unwrap_or_default();
        let mut font = gpui::font(fonts::TITLE);
        font.weight = FontWeight::MEDIUM;
        let run = gpui::TextRun {
            len: text.len(),
            font,
            color: gpui::black(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let system = window.text_system();
        let line = system.layout_line(text, px(bar::TEXT), &[run], None);
        f32::from(line.width) + color.map_or(18., |_| 35.) + SPACE
    }

    fn sign_for(&self, form: Form) -> Option<(Option<u32>, String)> {
        let version = self.ready.as_ref().or(self.next.as_ref())?;
        let ready = self.ready.is_some();
        let loading = matches!(self.news, Some(News::Loading(..)));
        let waits = matches!(self.news, Some(News::Later(_)));
        let color = if ready { GREEN } else { FADED };
        Some(match form {
            Form::Whole if ready => (Some(color), format!("Restart for {version}")),
            Form::Whole if loading => (None, format!("{version} is loading")),
            Form::Whole if waits => (None, format!("{version} is installed")),
            Form::Whole => (None, format!("{version} is out")),
            Form::Number => (ready.then_some(color), version.to_string()),
            Form::Dot => (Some(color), String::new()),
        })
    }

    pub fn newer(&self) -> bool {
        self.ready.is_some()
    }

    fn updates(&self) -> bool {
        self.ready.is_some() || self.next.is_some()
    }

    pub fn says(&self) -> bool {
        self.updates() || !self.notes.is_empty()
    }

    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    pub fn show_version(&mut self, at: Pos, cx: &mut Context<Self>) {
        self.open = Some((Page::Version, at));
        self.order(Order::Look, cx);
    }

    pub fn show_connect(&mut self, at: Pos, cx: &mut Context<Self>) {
        self.open = Some((Page::Connect(false), at));
        cx.notify();
    }

    fn hear(&mut self, news: News, cx: &mut Context<Self>) {
        let known = matches!(self.news, Some(News::Ready(_) | News::Later(_)));
        let goes_on = matches!(news, News::Looking | News::There(_) | News::Loading(..));
        if known && goes_on {
            return;
        }
        let before = self.sign_for(Form::Whole);
        match &news {
            News::Looking => {}
            News::There(next) | News::Loading(next, _) => self.next = Some(next.clone()),
            News::Ready(next) => (self.ready, self.next) = (Some(next.clone()), None),
            News::Later(next) => (self.ready, self.next) = (None, Some(next.clone())),
            News::Newest => (self.ready, self.next) = (None, None),
            News::Trouble(_) => self.ready = None,
        }
        self.news = Some(news);
        if self.open.is_some() || before != self.sign_for(Form::Whole) {
            cx.notify();
        }
    }

    pub fn order(&mut self, order: Order, cx: &mut Context<Self>) {
        let loading = matches!(self.news, Some(News::Looking | News::Loading(..)));
        if let Some(orders) = &self.orders
            && !loading
        {
            let _ = orders.send(order);
            self.hear(News::Looking, cx);
        }
        cx.notify();
    }

    fn sign(
        &self,
        color: Option<u32>,
        text: String,
        open: bool,
        cx: &Context<Self>,
        press: impl Fn(&mut Self, Pos, &mut Context<Self>) + 'static,
    ) -> Div {
        word(color, text)
            .cursor_pointer()
            .font_weight(FontWeight::MEDIUM)
            .when(self.alone, |s| s.bg(rgb(CREAM)))
            .text_color(rgb(if color.is_some() { INK } else { FADED }))
            .when(open, |s| s.bg(rgb(INK)).text_color(rgb(CREAM)))
            .when(!open, |s| {
                s.hover(|s| s.bg(rgb(bar::PATCH)).text_color(rgb(INK)))
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    press(this, e.position, cx);
                    cx.notify();
                }),
            )
    }

    pub(super) fn signs(&self, cx: &Context<Self>) -> Div {
        let current = self.open.map(|(page, _)| page);
        let notes = self.notes.iter().enumerate().map(|(at, note)| {
            let page = Page::Note(at);
            let open = current == Some(page);
            self.sign(
                Some(ORANGE),
                note.word.clone(),
                open,
                cx,
                move |this, at, _| {
                    this.open = (!open).then_some((page, at));
                },
            )
        });
        let update = self.sign_for(self.form).map(|(color, text)| {
            let open = current == Some(Page::Version);
            let sign = self.sign(color, text, open, cx, move |this, at, cx| {
                if open {
                    this.open = None;
                } else {
                    this.show_version(at, cx);
                }
            });
            sign.relative().child(bar::measured(self.seat.clone()))
        });
        row()
            .h(px(if self.alone { 28. } else { BAR }))
            .gap(px(TIGHT))
            .when(self.says(), |s| s.pr(px(SPACE)))
            .children(notes)
            .children(update)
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
            "Give this line to Claude Code, Codex, or another AI that can use tools:",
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
                format!("{} {next} is loading, {:.0} %.", called(next), 100. * share),
                None,
            ),
            Some(News::There(next)) => {
                let waits = settings::updates() != settings::Updates::Install;
                let load = waits.then(|| {
                    button("Load it", YELLOW, cx, |this: &mut Self, _, cx| {
                        this.order(Order::Load, cx);
                    })
                });
                (format!("{} {next} is out.", called(next)), load)
            }
            Some(News::Ready(next)) => {
                let restart = button("Restart to update", YELLOW, cx, |_: &mut Self, _, cx| {
                    cx.emit(Restart);
                });
                (
                    format!(
                        "{} {next} is ready and opens at the next start. {AFTER}",
                        called(next)
                    ),
                    Some(restart),
                )
            }
            Some(News::Later(next)) => (
                format!(
                    "{} {next} is ready and opens at the next start. {AFTER}",
                    called(next)
                ),
                None,
            ),
            Some(News::Trouble(said)) => {
                let again = button("Look again", YELLOW, cx, |this: &mut Self, _, cx| {
                    this.order(Order::Again, cx);
                });
                let out = self
                    .next
                    .as_ref()
                    .map(|next| format!("{} {next} is out, but not installed. ", called(next)));
                (out.unwrap_or_default() + said, Some(again))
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
    pub(in crate::editor) fn offer(
        &self,
        alone: bool,
        room: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Entity<Offer> {
        self.offer
            .update(cx, |offer, _| offer.stand(alone, room, window));
        self.offer.clone()
    }

    pub fn note(&self, notes: impl Future<Output = Vec<Note>> + 'static, cx: &mut Context<Self>) {
        self.offer.update(cx, |_, cx| Offer::note(notes, cx));
    }
}
