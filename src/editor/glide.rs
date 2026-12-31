use super::{motion::Glide, *};
use std::time::Instant;

const CLOSE: f32 = 24.;

struct Resize {
    from: CardLayout,
    to: CardLayout,
    shown: CardLayout,
    share: Glide,
    adds: bool,
}

impl Resize {
    fn new(from: CardLayout, to: CardLayout, time: Instant) -> Self {
        Self {
            shown: from.toward(&to, 0.),
            share: if from.bays != to.bays {
                let opening = to
                    .bays
                    .iter()
                    .any(|bay| bay.mount.child.is_none() && bay.seat.size.width > px(204.));
                Glide::coast(0., 1., motion::span(if opening { 140 } else { 160 }), time)
            } else {
                Glide::travel(time)
            },
            adds: to.adds_sockets(&from),
            from,
            to,
        }
    }

    fn go(&mut self, time: Instant) {
        let t = if self.from.bays != self.to.bays {
            slots::ease(self.share.linear(time))
        } else {
            self.share.at(time)
        };
        self.shown = self.from.toward(&self.to, t);
    }
}

#[derive(Default)]
pub(super) struct Glides {
    stood: HashMap<String, CardLayout>,
    under: HashMap<String, Resize>,
    fresh: bool,
    pub edits: u64,
}

impl Glides {
    pub fn forget(&mut self) {
        *self = Self {
            fresh: true,
            edits: self.edits + 1,
            ..Self::default()
        };
    }

    pub fn rest(&self) -> bool {
        self.under.is_empty() && self.stood.is_empty()
    }

    pub fn measured(&mut self) {
        self.fresh = false;
    }

    pub fn leave(&mut self, id: &str, shown: Option<&CardLayout>, new: &CardLayout) {
        if !new.needs_measurement() {
            self.stood.remove(id);
            self.under.remove(id);
            self.edits += 1;
        } else if let Some(shown) = shown.filter(|old| !self.fresh && old.slides()) {
            self.stood.insert(id.to_owned(), shown.clone());
        }
    }

    pub fn meet(&mut self, id: &str, to: &CardLayout, grabbed: bool, time: Instant) {
        self.edits += 1;
        let under = self.under.remove(id);
        let stood = self.stood.remove(id);
        let Some(from) = stood.filter(|_| to.slides()) else {
            return;
        };
        let glide = match under {
            Some(mut glide) if grabbed || glide.to.sits_like(to) => {
                glide.to = to.clone();
                glide.go(time);
                glide
            }
            _ if grabbed || from.sits_like(to) => return,
            _ => Resize::new(from, to.clone(), time),
        };
        self.under.insert(id.to_owned(), glide);
    }

    pub fn at(&self, id: &str, time: Instant) -> f32 {
        self.under.get(id).map_or(1., |glide| glide.share.at(time))
    }
}

impl Editor {
    pub(super) fn shown(&self, id: &str) -> Option<&CardLayout> {
        let layout = self.layouts.get(id)?;
        let glide = self.glides.under.get(id);
        Some(glide.map_or(layout, |glide| &glide.shown))
    }

    pub(super) fn grabbed(&self, id: &str) -> bool {
        let held = self.drag.as_ref().and_then(Drag::control);
        held.is_some_and(|held| self.holder(&held.node) == id)
    }

    pub(super) fn under_cable(&self, id: &str, start: Bounds<Pixels>) -> bool {
        let seat = || {
            let corner = self.camera.project(start.origin);
            Bounds::new(corner, self.camera.project_size(start.size)).dilate(px(CLOSE))
        };
        self.wire_source.is_some() && self.here(id) && seat().contains(&self.pointer)
    }

    pub(super) fn glide_cards(&mut self) -> bool {
        if self.glides.under.is_empty() {
            return false;
        }
        let kept = |id: &String| self.layouts.get(id).is_some_and(CardLayout::slides);
        let waits = |id: &String, glide: &Resize| {
            let start = self.seen_at(id).map(|at| glide.from.bounds + at);
            let under = |start| !glide.adds && self.under_cable(id, start);
            self.grabbed(id) || start.is_some_and(under)
        };
        let under = self.glides.under.iter().filter(|(id, _)| kept(id));
        let waits: HashMap<_, _> = under
            .map(|(id, own)| (id.clone(), waits(id, own)))
            .collect();
        let (time, step) = (self.pace.time, self.pace.step);
        let mut moves = false;
        self.glides.under.retain(|id, glide| {
            let Some(waits) = waits.get(id) else {
                return false;
            };
            if *waits {
                glide.share.wait(step);
                return true;
            }
            moves = true;
            glide.go(time);
            glide.share.moving(time)
        });
        self.glides.edits += u64::from(moves);
        moves
    }
}
