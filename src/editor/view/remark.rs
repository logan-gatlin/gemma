use super::{files::RED, strip::action, *};
use crate::editor::{document::Refusal, stash::Note};
use gpui::{AnyElement, Task};

const SHOWN: Duration = Duration::from_secs(5);

pub(in crate::editor) struct Remark {
    at: Option<Pos>,
    pub note: Note,
    cards: Vec<String>,
    end: Option<Task<()>>,
}

impl Remark {
    pub fn refusal(&self) -> Option<&str> {
        self.end.is_none().then_some(&self.note.text)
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
            end: None,
        });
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
            let _ = this.update(cx, Self::dismiss_remark);
        });
        self.remark = Some(Remark {
            at: at.into(),
            note,
            cards: vec![],
            end: Some(end),
        });
    }

    pub(in crate::editor) fn dismiss_remark(&mut self, cx: &mut Context<Self>) {
        if self.remark.take().is_some() {
            cx.notify();
        }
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

    pub(super) fn remark(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let remark = self.remark.as_ref()?;
        let ink = remark.refusal().map_or(TEXT, |_| RED);
        let undo = remark.note.trashed.clone().map(|trashed| {
            let undo = move |this: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                this.bring_back(trashed.clone(), cx);
            };
            action("Undo", true, cx, undo).occlude()
        });
        let text = row()
            .max_w(px(380.))
            .gap(px(10.))
            .px(px(12.))
            .py(px(8.))
            .rounded(px(6.))
            .bg(rgb(PANEL))
            .text_color(rgb(ink))
            .child(div().min_w_0().child(remark.note.text.clone()))
            .children(undo);
        Some(match remark.at {
            Some(at) => gpui::anchored()
                .position(at + pos(12., 16.))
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
