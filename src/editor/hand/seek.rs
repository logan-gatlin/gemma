use super::{
    super::{BAR, Editor, Pos, placement, pos, tabs::Tabs},
    names::{Side, parts},
};
use crate::profile::{Grip, Seen};
use gemma::Endpoint;
use gpui::{Bounds, Context, Pixels, Window, px};
use std::collections::BTreeMap;

fn point(at: Pos) -> [f32; 2] {
    [at.x.into(), at.y.into()]
}

fn room(bounds: Bounds<Pixels>) -> [f32; 4] {
    let ([x, y], size) = (point(bounds.origin), bounds.size);
    [x, y, size.width.into(), size.height.into()]
}

impl Tabs {
    pub(in crate::editor) fn mark_seen(&self, card: Option<&str>, cx: &mut Context<Self>) {
        if self.front.read(cx).marked() == card {
            return;
        }
        self.front.update(cx, |editor, cx| {
            editor.aimed.listening = card.is_some();
            editor.mark_card(card, cx);
        });
        if card.is_none() {
            self.show_controls(cx);
        }
    }

    pub(in crate::editor) fn seen(
        &self,
        card: Option<&str>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Seen {
        let editor = self.front.read(cx);
        let mut seen = editor.seen(card, window, cx);
        seen.chat = room(self.hand.marks.get());
        if editor.at_home()
            && let Some(gallery) = self.gallery(cx)
        {
            let gallery = gallery.read(cx);
            let signs = gallery.shown_projects();
            let signs = signs.filter_map(|own| gallery.project_sign(Some(&own.path)));
            seen.projects = signs.map(point).collect();
        }
        seen
    }
}

impl Editor {
    fn failures(&self) -> BTreeMap<String, String> {
        let shown = &self.worker.previews;
        let faces = shown.displays.iter().filter_map(|(id, card)| {
            let error = card.error.as_ref().or(card.media_error.as_ref())?;
            Some((id.clone(), error.to_string()))
        });
        let cables = self.worker.snapshot.misfits.iter().map(|(id, ports)| {
            (
                id.clone(),
                ports.values().cloned().collect::<Vec<_>>().join(" "),
            )
        });
        faces.chain(shown.errors.clone()).chain(cables).collect()
    }

    fn seen(&self, card: Option<&str>, window: &Window, cx: &gpui::App) -> Seen {
        let shows = self.shows_cards(cx) && !self.opening();
        let cards = self.order.iter().filter(|id| shows && self.here(id));
        let cards = cards.filter_map(|id| Some((id.clone(), room(self.card_seen(id)?))));
        let grips = self.order.iter().filter(|id| shows && self.here(id));
        let grips =
            grips.filter_map(|id| Some((id.clone(), point(self.card_grip(id, window, cx)?))));
        let view = placement::window(window.viewport_size());
        let across = (1..16).flat_map(|y| (1..24).map(move |x| (x, y)));
        let paper = across.map(|(x, y)| {
            view.origin
                + pos(
                    f32::from(view.size.width) * x as f32 / 24.,
                    f32::from(view.size.height) * y as f32 / 16.,
                )
        });
        let paper = paper.filter(|at| {
            let around = [pos(-9., 0.), pos(9., 0.), pos(0., -9.), pos(0., 9.)];
            shows && around.iter().all(|by| self.bare_at(*at + *by, window, cx))
        });
        let mut seen = Seen {
            drawn: shows
                && !self
                    .order
                    .iter()
                    .any(|id| self.here(id) && self.worker.busy(id))
                && (self.worker.drawn() || self.worker.status.moves() && self.worker.settled()),
            running: self.worker.status.runs(),
            saved: self.saving.is_none() && !self.unsaved(),
            troubles: self.failures(),
            zoom: self.camera.scale(),
            cards: cards.collect(),
            grips: grips.collect(),
            paper: paper.map(point).collect(),
            ..Seen::default()
        };
        let Some(card) = card else {
            return seen;
        };
        if let Some(spec) = self.worker.snapshot.interfaces.get(card) {
            let sockets = |side, input| {
                let keys = parts(spec, side).into_iter();
                keys.filter_map(|key| {
                    let end = Endpoint {
                        node: card.into(),
                        port: key.into(),
                    };
                    Some((key.to_owned(), point(self.socket_seen(&end, input)?)))
                })
                .collect()
            };
            seen.inputs = sockets(Side::Input, true);
            seen.outputs = sockets(Side::Output, false);
        }
        let scale = self.camera.scale() * self.card_scale(card);
        let handles = self.handles(card).unwrap_or_default();
        for (at, handle) in handles.iter().enumerate() {
            let button = handle.grasp.mouse();
            let free = |spot: &Pos| {
                view.contains(spot)
                    && spot.y > px(BAR)
                    && handle.holds(*spot, scale)
                    && !handles[at + 1..]
                        .iter()
                        .any(|over| over.grasp.mouse() == button && over.holds(*spot, scale))
                    && self
                        .target_at(*spot, Some(button))
                        .is_some_and(|(id, socket)| id == card && socket.is_none())
            };
            let spots: Vec<_> = handle.spots().into_iter().filter(free).collect();
            seen.handles.push(Grip {
                keys: handle.grasp.keys(),
                drags: handle.grasp.drags(),
                types: handle.grasp.types(),
                room: room(handle.bounds),
                spots: spots.into_iter().map(point).collect(),
            });
        }
        seen
    }
}
