use super::*;

const SLOP: f32 = 4.;
const FLIGHT: u64 = 300;

pub(super) struct Flight {
    pub key: String,
    kind: String,
    saved: Option<Arc<Saved>>,
    from: Bounds<Pixels>,
    carried: Pos,
    slide: Slide,
    goal: Pos,
    released: bool,
    node: Option<String>,
}

pub(super) fn between(a: Bounds<Pixels>, b: Bounds<Pixels>, t: f32) -> Bounds<Pixels> {
    if t >= 1. {
        return b;
    }
    let mix = |a: Pixels, b: Pixels| a + (b - a) * t;
    Bounds::new(
        point(mix(a.origin.x, b.origin.x), mix(a.origin.y, b.origin.y)),
        size(
            mix(a.size.width, b.size.width),
            mix(a.size.height, b.size.height),
        ),
    )
}

impl Editor {
    pub(super) fn take_out(
        &mut self,
        key: &str,
        kind: &str,
        saved: Option<Arc<Saved>>,
        goal: Option<Pos>,
    ) {
        let Some(&from) = self.tray.drawn.get(key) else {
            self.tray.flight = None;
            return;
        };
        let mut flight = Flight {
            key: key.into(),
            kind: kind.into(),
            saved,
            from,
            carried: Pos::default(),
            slide: Slide::rest(0.),
            goal: goal.unwrap_or_default(),
            released: goal.is_some(),
            node: None,
        };
        if flight.released {
            flight.slide.go(1., motion::span(FLIGHT), Instant::now());
        }
        self.tray.flight = Some(flight);
    }

    pub(in crate::editor) fn let_go(&mut self, position: Pos) {
        if let Some(flight) = &mut self.tray.flight {
            flight.goal = position;
            flight.released = true;
            flight.slide.go(1., motion::span(FLIGHT), Instant::now());
        }
    }

    pub(in crate::editor) fn arrived(&mut self, id: &str, position: Pos) {
        if let Some(flight) = &mut self.tray.flight
            && flight.released
            && flight.goal == position
        {
            flight.node = Some(id.to_owned());
        }
    }

    pub(in crate::editor::view) fn in_flight(&self) -> Option<&str> {
        self.tray.flight.as_ref()?.node.as_deref()
    }

    pub(in crate::editor::view) fn shows_pending(&self, kind: &str, position: Pos) -> bool {
        self.tray
            .flight
            .as_ref()
            .is_some_and(|f| f.released && f.kind == kind && f.goal == position)
    }

    pub(super) fn advance_flight(&mut self, now: Instant) -> bool {
        let held = match &self.drag {
            Some(Drag::Create {
                kind,
                initial,
                press,
                ..
            }) => Some((
                self.pointer - *press,
                self.drop_position(kind, *initial, *press),
            )),
            _ => None,
        };
        let Some(flight) = &mut self.tray.flight else {
            return false;
        };
        if flight.released {
            if !flight.slide.moving(now) {
                self.tray.flight = None;
                return false;
            }
        } else if let Some((carried, goal)) = held {
            flight.carried = carried;
            flight.goal = goal;
            if carried.x.abs().max(carried.y.abs()) > px(SLOP) {
                flight.slide.go(1., motion::span(FLIGHT), now);
            }
        } else {
            self.tray.flight = None;
            return false;
        }
        self.tray
            .flight
            .as_ref()
            .is_some_and(|flight| flight.slide.moving(now))
    }

    pub(in crate::editor::view) fn flying(
        &mut self,
        now: Instant,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let flight = self.tray.flight.as_ref()?;
        let data = self.library_card(&flight.kind);
        let (natural, goal) = match data {
            Some(data) => {
                let natural = data.layout.bounds.size.width;
                (natural, self.card_bounds_at(data, flight.goal))
            }
            None => {
                let tile = flight.from.size;
                let extent = tile.map(|v| v * (FALLBACK_WIDTH / f32::from(tile.width)));
                let camera = self.camera;
                let goal = Bounds::new(camera.project(flight.goal), camera.project_size(extent));
                (extent.width, goal)
            }
        };
        let whole = data.is_none();
        let t = flight.slide.at(now);
        let bounds = between(flight.from + flight.carried, goal, t);
        let scale = if t < 1. {
            bounds.size.width / natural
        } else {
            self.camera.scale()
        };
        let height = if flight.released { 1. - t } else { 1. };
        let photo = flight.saved.as_ref().filter(|_| whole || t < 1.);
        let photo = photo.map(|saved| {
            let photo = self.tile(saved, bounds.size);
            photo.when(!whole, |photo| photo.opacity(1. - t))
        });
        let kind = flight.kind.clone();
        let card = self.at_scale(scale, |editor| {
            let data = editor.library_card(&kind)?;
            Some(editor.render_card(data, &kind, Guise::Preview, cx))
        });
        Some(
            div()
                .absolute()
                .inset_0()
                .child(cards::place(raised(scale, height), bounds))
                .children(card.map(|card| cards::place(card, bounds)))
                .children(photo.map(|photo| cards::place(photo, bounds))),
        )
    }
}

pub(super) fn raised(scale: f32, height: f32) -> Div {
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
