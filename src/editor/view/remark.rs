use super::{
    files::Rescue,
    palette::{CREAM, CREASE, INK, ORANGE, SAYING, YELLOW},
    *,
};
use crate::editor::{document::Refusal, history::Way, stash::Note};
use gpui::{AnyElement, Task};

const SHOWN: Duration = Duration::from_secs(5);
const ROOM: f32 = 56.;
const ROUND: f32 = 20.;

pub(in crate::editor) struct Remark {
    at: Option<Pos>,
    pub note: Note,
    cards: Vec<String>,
    ways: Vec<Rescue>,
    copies: Option<String>,
    end: Option<Task<()>>,
    refused: bool,
    step: Option<u64>,
}

impl Remark {
    pub(super) fn cards(&self) -> &[String] {
        &self.cards
    }

    pub fn stays(&self) -> bool {
        self.end.is_none()
    }

    fn lasts(&self) -> bool {
        self.note.trashed.is_some() || self.copies.is_some()
    }

    pub fn refusal(&self) -> Option<&str> {
        self.refused.then_some(&self.note.text)
    }
}

impl Editor {
    pub(in crate::editor) fn act_at(&mut self, at: Pos) {
        self.place = Some(at).filter(|at| *at != Pos::default());
    }

    pub(in crate::editor) fn refuse(&mut self, refusal: impl Into<Refusal>) {
        self.refuse_at(self.place, refusal);
    }

    pub(in crate::editor) fn refuse_at(
        &mut self,
        at: impl Into<Option<Pos>>,
        refusal: impl Into<Refusal>,
    ) {
        let Refusal { text, cards } = refusal.into();
        self.remark = Some(Remark {
            at: at.into(),
            note: trace::message(&text).to_owned().into(),
            cards,
            ways: vec![],
            copies: None,
            end: None,
            refused: true,
            step: None,
        });
    }

    pub(in crate::editor) fn warn(&mut self, warning: Refusal) {
        self.refuse_at(None, warning);
        if let Some(remark) = &mut self.remark {
            remark.refused = false;
        }
    }

    pub(in crate::editor) fn offer(&mut self, refusal: String, ways: Vec<Rescue>) {
        self.refuse_at(None, refusal);
        if let Some(remark) = &mut self.remark {
            remark.ways = ways;
        }
    }

    pub(in crate::editor) fn say(
        &mut self,
        at: impl Into<Option<Pos>>,
        note: impl Into<Note>,
        cx: &mut Context<Self>,
    ) {
        self.remark = Some(Remark {
            at: at.into(),
            note: note.into(),
            cards: vec![],
            ways: vec![],
            copies: None,
            end: Some(Task::ready(())),
            refused: false,
            step: self.history.last(),
        });
        self.time_remark(cx);
    }

    pub(in crate::editor) fn hand_out(
        &mut self,
        text: String,
        copies: String,
        cx: &mut Context<Self>,
    ) {
        self.say(None, text, cx);
        if let Some(remark) = &mut self.remark {
            remark.copies = Some(copies);
        }
        self.time_remark(cx);
    }

    pub(super) fn time_remark(&mut self, cx: &mut Context<Self>) {
        let Some(remark) = self.remark.as_mut().filter(|remark| !remark.stays()) else {
            return;
        };
        let lasts = remark.lasts();
        remark.end = Some(cx.spawn(async move |this, cx| {
            let shown = SHOWN * if lasts { 2 } else { 1 };
            cx.background_executor().timer(shown).await;
            let _ = this.update(cx, |this, cx| {
                if !this.hidden {
                    this.close_remark(cx);
                }
            });
        }));
    }

    fn close_remark(&mut self, cx: &mut Context<Self>) {
        self.remark = None;
        cx.notify();
    }

    pub(in crate::editor) fn dismiss_remark(&mut self, cx: &mut Context<Self>) {
        if self.drop_remark() {
            cx.notify();
        }
    }

    pub(in crate::editor) fn drop_remark(&mut self) -> bool {
        let gone = self.remark.take_if(|remark| !remark.lasts());
        gone.is_some()
    }

    fn take_back(&mut self, cx: &mut Context<Self>) {
        if let Some(trashed) = self.remark.take().and_then(|remark| remark.note.trashed) {
            self.commit_entry();
            self.bring_back(trashed, cx);
        }
        cx.notify();
    }

    pub(super) fn remark_key(&mut self, stroke: &gpui::Keystroke, cx: &mut Context<Self>) -> bool {
        let remark = self.remark.as_ref();
        let remark = remark.filter(|remark| remark.note.trashed.is_some());
        let newest = remark.is_some_and(|remark| remark.step == self.history.last());
        let types = self.controls.entry.is_some() || self.popup.is_some();
        let back = newest && !types && Way::of(stroke) == Some(Way::Undo);
        if back {
            self.take_back(cx);
        }
        back
    }

    pub(super) fn blames(&self, id: &str) -> bool {
        let cards = self.remark.iter().flat_map(|remark| &remark.cards);
        let graph = &self.worker.snapshot.graph;
        let mut inside = cards.filter(|card| *card == id || graph.contents(id).contains(&&***card));
        inside.next().is_some()
    }

    pub(super) fn refused(&self) -> bool {
        let remark = self.remark.as_ref();
        remark.is_some_and(|remark| remark.refusal().is_some())
    }

    fn note(&self, cx: &mut Context<Self>) -> Option<Div> {
        let remark = self.remark.as_ref()?;
        let asks = remark.end.is_none().then(|| dot(ORANGE));
        let lasts = remark.lasts();
        let copy = remark.copies.clone().map(|text| {
            let copy = move |this: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(text.clone()));
                this.say(None, "Copied. Paste it into your page.".to_owned(), cx);
                cx.notify();
            };
            button("Copy HTML", YELLOW, cx, copy).occlude()
        });
        let undo = remark.note.trashed.is_some().then(|| {
            let undo = |this: &mut Self, _: &mut Window, cx: &mut Context<Self>| this.take_back(cx);
            button("Undo", YELLOW, cx, undo).occlude()
        });
        let look = remark.note.cards.first().cloned().map(|card| {
            let look = move |this: &mut Self, window: &mut Window, _: &mut Context<Self>| {
                this.remark = None;
                this.visit(&card, window.viewport_size());
            };
            let face = if lasts { CREASE } else { YELLOW };
            button("Show it", face, cx, look).occlude()
        });
        let ways = remark.ways.iter().enumerate().map(|(at, &way)| {
            let face = if at == 0 { YELLOW } else { CREASE };
            button(way.word(), face, cx, move |this: &mut Self, window, cx| {
                this.file_bar
                    .update(cx, |bar, cx| bar.command(way.command(), window, cx));
            })
            .occlude()
        });
        let ends = undo.is_some() || copy.is_some() || look.is_some() || ways.len() > 0;
        let text = row()
            .max_w(px(480.))
            .min_h(px(2. * ROUND))
            .py(px(6.))
            .pl(px(16.))
            .pr(px(if ends { 6. } else { 16. }))
            .gap(px(10.))
            .rounded(px(ROUND))
            .bg(rgb(CREAM))
            .shadow(rim())
            .text_size(px(SAYING))
            .text_color(rgb(INK))
            .children(asks)
            .child(div().min_w_0().child(remark.note.text.clone()))
            .children(undo)
            .children(copy)
            .children(look)
            .children(ways)
            .when(lasts, |s| {
                let close = |this: &mut Self,
                             _: &MouseDownEvent,
                             _: &mut Window,
                             cx: &mut Context<Self>| {
                    cx.stop_propagation();
                    this.close_remark(cx);
                };
                s.occlude()
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, cx.listener(close))
            });
        Some(text)
    }

    pub(super) fn popup_note(&self, cx: &mut Context<Self>) -> Option<Div> {
        self.note(cx).filter(|_| !self.has_opened())
    }

    pub(super) fn remark(
        &self,
        view: gpui::Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> Option<(String, AnyElement)> {
        let remark = self.remark.as_ref()?;
        if self.popup.is_some() && !self.has_opened() {
            return None;
        }
        let text = self.note(cx)?;
        let beside = |place: Bounds<Pixels>| {
            let gap = pos(0., popup::APART);
            if place.bottom() + px(ROOM) < view.height {
                (place.bottom_left() + gap, gpui::Anchor::TopLeft)
            } else {
                (place.origin - gap, gpui::Anchor::BottomLeft)
            }
        };
        let free = remark.at.filter(|_| !self.strip_open()).map(|at| {
            let below = (at.y + px(16.)).max(px(BAR + 8.));
            (point(at.x + px(12.), below), gpui::Anchor::TopLeft)
        });
        let place = self.popup_place(view).map(beside).or(free);
        let lasts = remark.lasts();
        let key = format!("{} {:?}", remark.note.text, remark.at);
        let slip = match place.filter(|_| !lasts) {
            Some((at, corner)) => gpui::anchored()
                .position(at)
                .anchor(corner)
                .snap_to_window_with_margin(px(8.))
                .child(text)
                .into_any_element(),
            None => row()
                .absolute()
                .left_0()
                .right_0()
                .bottom(px(24. + self.player_room(view, cx)))
                .justify_center()
                .child(text)
                .into_any_element(),
        };
        Some((key, slip))
    }
}
