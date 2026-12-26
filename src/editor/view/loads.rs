use super::{palette::YELLOW, *};
use crate::editor::parcel::amount;
use gemma::Load;
use std::collections::BTreeMap;

const WIDTH: f32 = 300.;

impl Editor {
    fn answer_load(
        address: &str,
        yes: bool,
    ) -> impl Fn(&mut Self, &mut Window, &mut Context<Self>) + use<> {
        let address = address.to_owned();
        move |this, _, _| this.worker.allow(address.clone(), yes)
    }

    fn load_question(load: &Load, cx: &Context<Self>) -> Div {
        let size = load.size.map_or("Size unknown".into(), amount);
        column()
            .gap(px(6.))
            .child(headline(format!("Load {}?", load.name)))
            .child(said(format!("{size}, from {}", load.from)))
            .child(
                buttons()
                    .child(button(
                        "Load",
                        YELLOW,
                        cx,
                        Self::answer_load(&load.address, true),
                    ))
                    .child(quiet_button(
                        "Don’t load",
                        cx,
                        Self::answer_load(&load.address, false),
                    )),
            )
    }

    fn asking(&self) -> impl Iterator<Item = (&str, &Load)> {
        let loads = self.worker.asked.iter().filter(|load| !load.refused);
        loads.filter_map(|load| {
            let mut cards = load.nodes.iter().filter_map(|id| self.card_of(id));
            Some((cards.next()?, load))
        })
    }

    pub(super) fn asks(&self, id: &str) -> bool {
        self.asking().any(|(card, _)| card == id)
    }

    pub(super) fn load_slips(
        &self,
        view: gpui::Size<Pixels>,
        cards_shown: bool,
        cx: &Context<Self>,
    ) -> Vec<gpui::Anchored> {
        let mut cards = BTreeMap::<_, Vec<_>>::new();
        for (card, load) in self.asking() {
            let card = cards_shown.then_some(card);
            cards.entry(card).or_default().push(load);
        }
        let window = Bounds::new(Pos::default(), view);
        let slips = cards.into_iter().filter_map(|(card, loads)| {
            let bounds = match card {
                Some(card) => self.seat_of(card)?,
                None => window,
            };
            let questions = loads.into_iter().map(|load| Self::load_question(load, cx));
            let slip = wide_slip(WIDTH)
                .id(gpui::SharedString::from(format!("loads-{card:?}")))
                .gap(px(16.))
                .max_h(px(355.).min(view.height - px(70.)))
                .overflow_y_scroll()
                .children(questions.map(|question| question.flex_none()));
            let x = bounds.center().x - px(WIDTH / 2.);
            window.intersects(&bounds).then(|| {
                gpui::anchored()
                    .position(point(x, bounds.bottom() + px(8.)))
                    .snap_to_window_with_margin(px(10.))
                    .child(slip)
            })
        });
        slips.collect()
    }

    pub(super) fn left_out(&self, id: &str) -> impl Iterator<Item = &Load> {
        let loads = self.worker.asked.iter().filter(|load| load.refused);
        loads.filter(move |load| load.nodes.iter().any(|node| node == id))
    }

    pub(super) fn refused_loads(&self, id: &str, cx: &Context<Self>) -> Vec<Div> {
        self.left_out(id)
            .map(|load| {
                let words = format!("Load {}", load.name);
                row().child(button(
                    words,
                    YELLOW,
                    cx,
                    Self::answer_load(&load.address, true),
                ))
            })
            .collect()
    }
}
