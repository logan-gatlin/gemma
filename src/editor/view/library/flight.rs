use super::*;

const SLOP: f32 = 4.;

pub(super) struct Flight {
    kind: String,
    saved: Option<Arc<Saved>>,
    from: Bounds<Pixels>,
    carried: Pos,
    slide: Slide,
    goal: Pos,
    pub alone: bool,
    released: bool,
    node: Option<String>,
}

impl Editor {
    pub(super) fn take_out(
        &mut self,
        kind: &str,
        saved: Option<Arc<Saved>>,
        from: Option<Bounds<Pixels>>,
        goal: Option<Pos>,
    ) {
        let Some(from) = from else {
            self.showroom.flight = None;
            return;
        };
        let layout = self.held_layout(kind, saved.as_deref(), false);
        let from = layout.map_or(from, |layout| plan::inside(from, layout.bounds.size, 0.).0);
        let mut flight = Flight {
            kind: kind.into(),
            saved,
            from,
            carried: Pos::default(),
            slide: Slide::rest(0.),
            goal: goal.unwrap_or_default(),
            alone: false,
            released: goal.is_some(),
            node: None,
        };
        if flight.released {
            flight
                .slide
                .go(1., motion::span(motion::TRAVEL), Instant::now());
        }
        self.showroom.flight = Some(flight);
    }

    pub(in crate::editor) fn let_go(&mut self, position: Pos) {
        if let Some(flight) = &mut self.showroom.flight {
            flight.goal = position;
            flight.released = true;
            flight
                .slide
                .go(1., motion::span(motion::TRAVEL), Instant::now());
        }
    }

    pub(in crate::editor) fn arrived(&mut self, id: &str, position: Pos) {
        if let Some(flight) = &mut self.showroom.flight
            && flight.released
            && flight.goal == position
        {
            flight.node = Some(id.to_owned());
        }
    }

    pub(in crate::editor::view) fn in_flight(&self) -> Option<&str> {
        self.showroom.flight.as_ref()?.node.as_deref()
    }

    pub(in crate::editor::view) fn shows_pending(&self, kind: &str, position: Pos) -> bool {
        self.showroom
            .flight
            .as_ref()
            .is_some_and(|f| f.released && f.kind == kind && f.goal == position)
    }

    pub(super) fn advance_flight(&mut self, now: Instant) -> bool {
        let held = match &self.drag {
            Some(Drag::Create {
                kind,
                saved,
                initial,
                press,
                ..
            }) => Some((
                self.pointer - *press,
                self.drop_position(kind, saved.as_deref(), *initial, *press),
            )),
            _ => None,
        };
        let saved = self.showroom.flight.as_ref().and_then(|f| f.saved.as_ref());
        let ready = saved.is_none_or(|saved| !self.awaits_cast(saved));
        let Some(flight) = &mut self.showroom.flight else {
            return false;
        };
        if flight.released {
            if !flight.slide.moving(now) {
                self.showroom.flight = None;
                return false;
            }
        } else if let Some((carried, goal)) = held {
            flight.carried = carried;
            flight.goal = goal;
            if ready && carried.x.abs().max(carried.y.abs()) > px(SLOP) {
                flight.slide.go(1., motion::span(motion::TRAVEL), now);
            }
        } else {
            self.showroom.flight = None;
            return false;
        }
        self.showroom
            .flight
            .as_ref()
            .is_some_and(|flight| flight.slide.moving(now))
    }

    pub(in crate::editor::view) fn flying(
        &mut self,
        now: Instant,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let flight = self.showroom.flight.as_ref()?;
        let layout = self.held_layout(&flight.kind, flight.saved.as_deref(), flight.alone);
        let (natural, goal) = match layout {
            Some(layout) => {
                let natural = layout.bounds.size.width;
                (natural, self.bounds_at(layout, flight.goal))
            }
            None => {
                let tile = flight.from.size;
                let extent = tile.map(|v| v * (FALLBACK_WIDTH / f32::from(tile.width)));
                let camera = self.camera;
                let goal = Bounds::new(camera.project(flight.goal), camera.project_size(extent));
                (extent.width, goal)
            }
        };
        let bare = layout.is_none();
        let t = flight.slide.at(now);
        let bounds = motion::between(flight.from + flight.carried, goal, t);
        let scale = if t < 1. {
            bounds.size.width / natural
        } else {
            self.camera.scale()
        };
        let height = if flight.released { 1. - t } else { 1. };
        let shown = if bare { 1. } else { (3. * t).min(1.) };
        let (kind, saved, alone) = (flight.kind.clone(), flight.saved.clone(), flight.alone);
        let picture = saved.clone().filter(|_| bare).map(|saved| {
            let ware = Ware {
                saved,
                trouble: None,
                ends: None,
            };
            let item = Item::saved(&ware, &kind);
            let spot = (On::Part, item.key.clone());
            self.demo_picture(&spot, &item, bounds.size, cx)
        });
        let card = self.at_scale(scale, |editor| {
            editor.held_card(&kind, saved.as_deref(), alone, Guise::Preview, cx)
        });
        Some(
            div()
                .absolute()
                .inset_0()
                .opacity(shown)
                .child(cards::place(raised(scale, height), bounds))
                .children(card.map(|card| cards::freely(card, bounds)))
                .children(picture.map(|picture| cards::place(picture, bounds))),
        )
    }
}

fn raised(scale: f32, height: f32) -> Div {
    let faint = (0x70 as f32 * height) as u32;
    instruments::shape(div(), 0., scale).when(faint > 0, |s| {
        s.shadow(vec![gpui::BoxShadow {
            color: rgba(faint).into(),
            offset: pos(0., 10. * height),
            blur_radius: px(18. * height),
            spread_radius: px(0.),
            inset: false,
        }])
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use motion::between;

    #[test]
    fn a_flight_keeps_the_shape_of_the_device_and_ends_on_the_card() {
        let card = Bounds::new(pos(612.3, 201.7), size(px(302.), px(148.)));
        let tray = Bounds::new(pos(190., 96.), card.size.map(|v| v * 0.42));
        assert_eq!(between(tray, card, 0.), tray);
        assert_eq!(between(tray, card, 1.), card);
        for t in [0.1, 0.45, 0.9] {
            let now = between(tray, card, t);
            let ratio = now.size.width / now.size.height;
            assert!((ratio - 302. / 148.).abs() < 1e-4);
        }
        let hand = pos(200., 100.);
        let held = Bounds::new(pos(150., 90.), card.size);
        assert!(tray.contains(&hand) && held.contains(&hand));
        for t in [0.2, 0.5, 0.8] {
            assert!(between(tray, held, t).contains(&hand));
        }
    }
}
