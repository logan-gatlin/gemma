use super::{files::Command, *};
use crate::editor::{document::Refusal, history::Way, stash::Note};
use gpui::{AnyElement, Task};

const SHOWN: Duration = Duration::from_secs(5);
const ROOM: f32 = 56.;

pub(in crate::editor) struct Remark {
    at: Option<Pos>,
    pub note: Note,
    cards: Vec<String>,
    ways: Vec<Command>,
    end: Option<Task<()>>,
    refused: bool,
    step: Option<u64>,
}

impl Remark {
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

    pub(super) fn offer(&mut self, refusal: String, ways: Vec<Command>) {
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
        let note = note.into();
        let shown = SHOWN * if note.trashed.is_some() { 2 } else { 1 };
        let end = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(shown).await;
            let _ = this.update(cx, Self::close_remark);
        });
        self.remark = Some(Remark {
            at: at.into(),
            note,
            cards: vec![],
            ways: vec![],
            end: Some(end),
            refused: false,
            step: self.history.last(),
        });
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
        let gone = self.remark.take_if(|remark| remark.note.trashed.is_none());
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
        let ink = if remark.end.is_none() { AMBER } else { TEXT };
        let lasts = remark.note.trashed.is_some();
        let undo = lasts.then(|| {
            let undo = |this: &mut Self, _: &mut Window, cx: &mut Context<Self>| this.take_back(cx);
            button("Undo", true, cx, undo).occlude()
        });
        let look = |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
            let cards = this.remark.take().map(|remark| remark.note.cards);
            if let Some(card) = cards.and_then(|cards| cards.into_iter().next()) {
                this.visit(&card, window.viewport_size());
                cx.notify();
            }
        };
        let look =
            (!remark.note.cards.is_empty()).then(|| button("Show it", false, cx, look).occlude());
        let ways = remark.ways.iter().map(|&way| {
            button(way.name(), false, cx, move |this: &mut Self, window, cx| {
                this.file_bar
                    .update(cx, |bar, cx| bar.command(way, window, cx));
            })
            .occlude()
        });
        let text = tip()
            .flex()
            .items_center()
            .max_w(px(420.))
            .gap(px(10.))
            .text_size(px(13.))
            .text_color(rgb(ink))
            .child(div().min_w_0().child(remark.note.text.clone()))
            .children(undo)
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
        self.note(cx).filter(|_| !self.panel_open())
    }

    pub(super) fn remark(
        &self,
        view: gpui::Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let remark = self.remark.as_ref()?;
        if self.popup.is_some() && !self.panel_open() {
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
        let free = remark
            .at
            .map(|at| (at + pos(12., 16.), gpui::Anchor::TopLeft));
        let place = self.panel_place(view).map(beside).or(free);
        let lasts = remark.note.trashed.is_some();
        Some(match place.filter(|_| !lasts) {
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
                .bottom(px(24.))
                .justify_center()
                .child(text)
                .into_any_element(),
        })
    }
}
