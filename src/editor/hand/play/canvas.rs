use super::*;
use crate::editor::{Camera, PAN_DISTANCE, WHEEL_NOTCH, view, wheel_speed};
use gpui::{ScrollDelta, ScrollEvent, ScrollSource, Size, point};

struct Journey {
    pivot: Pos,
    out: usize,
    pull: Pos,
    back: usize,
}

fn notch(direction: f32) -> ScrollDelta {
    ScrollDelta::Lines(point(0., direction * WHEEL_NOTCH / wheel_speed()))
}

impl Journey {
    fn plan(now: Camera, goal: Camera, area: Bounds<Pixels>, least: f32) -> Self {
        let ratio = goal.scale() / now.scale();
        let pivot = if (1. - ratio).abs() > 0.001 {
            let fixed = (goal.pan - now.pan * ratio) / (1. - ratio);
            fixed.clamp(&area.origin, &area.bottom_right())
        } else {
            area.center()
        };
        let wanted = goal.unproject(pivot);
        let mut travel = now;
        let mut out = 0;
        let mut pull = pivot - travel.project(wanted);
        while travel.log_zoom > goal.log_zoom + 0.001
            || pull.x.abs() > area.size.width * 0.8
            || pull.y.abs() > area.size.height * 0.8
        {
            let was = travel.log_zoom;
            travel.zoom_at(pivot, notch(-1.), least);
            if travel.log_zoom == was {
                break;
            }
            out += 1;
            pull = pivot - travel.project(wanted);
        }
        let pivot = if out > 0 && now.log_zoom == goal.log_zoom {
            (area.center() - pull * 0.5).clamp(&area.origin, &area.bottom_right())
        } else {
            pivot
        };
        let mut back = 0;
        loop {
            let was = travel.log_zoom;
            travel.zoom_at(pivot, notch(1.), least);
            if travel.log_zoom > goal.log_zoom + 0.001 || travel.log_zoom == was {
                break;
            }
            back += 1;
        }
        Self {
            pivot,
            out,
            pull,
            back,
        }
    }
}

fn clear_room(view: Size<Pixels>, player: f32, marks: Bounds<Pixels>) -> Bounds<Pixels> {
    let mut area = view::clear_area(view);
    let mut bottom = view.height - px(player + 20.);
    if !marks.is_empty() {
        bottom = bottom.min(marks.top() - px(12.));
    }
    area.size.height = area.size.height.min((bottom - area.top()).max(px(1.)));
    area
}

fn grip(area: Bounds<Pixels>, by: Pos, bare: impl Fn(Pos) -> bool) -> Option<Pos> {
    let near = area.center() - by * 0.5;
    let within = |at: &Pos| area.contains(at) && area.contains(&(*at + by));
    if !within(&near) {
        return None;
    }
    let side = |at: &Pos| {
        let from = *at - area.center();
        let dot = f32::from(from.x) * f32::from(by.x) + f32::from(from.y) * f32::from(by.y);
        dot <= 0. && within(at)
    };
    free_paper(area, near, 44., |at| side(at) && bare(*at))
        .or_else(|| free_paper(area, near, 0.2 * PAPER, |at| within(at) && bare(*at)))
}

impl Player {
    pub(super) async fn sweep(&mut self, at: Pos) -> Does<()> {
        if (self.at()? - at).magnitude() < 1. {
            self.hush()?;
            return self.move_to(at);
        }
        self.glide(PAPER, How::Sweep, |_, _| Some(at)).await
    }

    async fn zoom(&mut self, at: Pos, direction: f32, steps: usize) -> Does<bool> {
        if steps == 0 {
            return Ok(true);
        }
        self.sweep(at).await?;
        if !self.desk(|editor, window, cx| editor.canvas_at(at, window, cx))? {
            return Ok(false);
        }
        let before = self.desk(|editor, _, _| editor.camera.log_zoom)?;
        let modifiers = Modifiers {
            control: !cfg!(target_os = "macos"),
            platform: cfg!(target_os = "macos"),
            ..Default::default()
        };
        for _ in 0..steps {
            self.wheel(notch(direction), modifiers)?;
        }
        self.settled().await?;
        Ok(self.desk(|editor, _, _| editor.camera.log_zoom)? != before)
    }

    pub(super) async fn roll(&mut self, (at, lines): (Pos, f32)) -> Does<()> {
        if lines.abs() < 0.001 {
            return Ok(());
        }
        self.sweep(at).await?;
        self.wheel(ScrollDelta::Lines(point(0., lines)), self.modifiers())?;
        self.frame().await
    }

    fn wheel(&mut self, delta: ScrollDelta, modifiers: Modifiers) -> Does<()> {
        let position = self.at()?;
        self.event(PlatformInput::Scroll(ScrollEvent {
            position,
            delta,
            modifiers,
            touch_phase: Default::default(),
            source: ScrollSource::Pointer,
        }))
    }

    pub(super) fn check_pull(&mut self, at: Pos) -> Does<()> {
        let safe = self.desk(|editor, window, cx| {
            if matches!(editor.drag, Some(Drag::Pan { .. })) && editor.canvas_at(at, window, cx) {
                return true;
            }
            editor.drag.take_if(|drag| matches!(drag, Drag::Pan { .. }));
            window.release_pointer();
            false
        })?;
        if !safe {
            self.seat(|seat| seat.pointer.holds = None)?;
            let at = self.at()?;
            self.mouse(at)?;
            return fails("The canvas was covered during the pull.");
        }
        Ok(())
    }

    async fn pull_canvas(&mut self, by: Pos, area: Bounds<Pixels>) -> Does<bool> {
        if by.magnitude() < PAN_DISTANCE {
            return Ok(true);
        }
        let start = self.desk(|editor, window, cx| {
            let bare = |at| editor.bare_at(at, window, cx);
            grip(area, by, bare).or_else(|| {
                let room = placement::window(editor.canvas_size(window));
                let end = point(room.right(), room.bottom().min(area.bottom()));
                grip(Bounds::from_corners(room.origin, end), by, bare)
            })
        })?;
        let Some(start) = start else {
            return Ok(false);
        };
        self.sweep(start).await?;
        if !self.desk(|editor, window, cx| {
            editor.bare_at(start, window, cx) && editor.canvas_at(start + by, window, cx)
        })? {
            return Ok(false);
        }
        self.down(MouseButton::Middle).await?;
        self.check_pull(start)?;
        self.glide(PAPER, How::Pull, |_, _| Some(start + by))
            .await?;
        self.check_pull(start + by)?;
        self.release()?;
        Ok(true)
    }

    pub(super) async fn on_canvas(
        &mut self,
        room: Bounds<Pixels>,
        mut aim: impl AsyncFnMut(&mut Self) -> Does<()>,
    ) -> Does<()> {
        let carrying = self.holds()?.is_some();
        let mut reveal = !carrying;
        loop {
            self.aiming = Some(self.desk(|_, window, _| window.viewport_size())?);
            let result = async {
                if reveal {
                    self.show(|_| Some(room)).await?;
                }
                aim(self).await
            }
            .await;
            self.aiming = None;
            if !matches!(result, Err(Stop::Resized)) {
                return result;
            }
            if !carrying {
                self.free()?;
                self.let_go()?;
            }
            self.until(SOON, "The canvas wasn't ready.", |editor, window, _| {
                editor
                    .viewport
                    .has(editor.canvas_size(window))
                    .then_some(())
            })
            .await?;
            reveal = true;
        }
    }

    pub(super) async fn settled(&mut self) -> Does<()> {
        let since = Instant::now();
        self.until(SOON, "The canvas didn't come to rest.", |editor, _, _| {
            (editor.view_rests() && (editor.glides.rest() || since.elapsed() > GLIDES))
                .then_some(())
        })
        .await
    }

    async fn navigate(&mut self, goal: Camera) -> Does<()> {
        let marks = self.with(|tabs, _| tabs.hand.marks.get())?;
        let (journey, area) = self.desk(|editor, window, cx| {
            let view = editor.canvas_size(window);
            let area = clear_room(view, editor.player_room(view, cx), marks);
            let least = Camera::least_zoom(&editor.canvas_bounds(), view);
            (Journey::plan(editor.camera, goal, area, least), area)
        })?;
        let by = journey.pull;
        let half = by * 0.5;
        if !self.hidden()
            && self.holds()?.is_none()
            && half.x.abs() <= area.size.width
            && half.y.abs() <= area.size.height
            && self.zoom(journey.pivot, -1., journey.out).await?
            && (self.pull_canvas(by, area).await?
                || self.pull_canvas(half, area).await? && self.pull_canvas(half, area).await?)
            && self.zoom(journey.pivot, 1., journey.back).await?
        {
            return Ok(());
        }
        self.desk(|editor, _, cx| {
            editor.move_view(goal);
            editor.redraw(cx);
        })?;
        self.settled().await
    }

    pub(super) async fn fit(&mut self, of: &Of) -> Does<()> {
        self.settled().await?;
        let goal = self
            .desk(|editor, window, _| editor.frame_for(of, window))?
            .map_err(Stop::Fails)?;
        self.navigate(goal).await
    }

    pub(super) async fn show(
        &mut self,
        room: impl FnOnce(&Editor) -> Option<Bounds<Pixels>>,
    ) -> Does<()> {
        self.settled().await?;
        let guest = self.guest;
        let goal = self
            .tabs
            .update_in(&mut self.cx, |tabs, window, cx| {
                let editor = tabs.front.read(cx);
                let view = editor.canvas_size(window);
                let marks = tabs.hand.marks.get();
                let area = clear_room(view, editor.player_room(view, cx), marks);
                let mut wanted = room(editor)?;
                let camera = editor.camera;
                let seen = Bounds::new(
                    camera.project(wanted.origin),
                    camera.project_size(wanted.size),
                );
                if seen.is_contained_within(&placement::window(view))
                    && !seen.intersects(&marks)
                    && [
                        seen.origin,
                        seen.top_right(),
                        seen.center(),
                        seen.bottom_left(),
                        seen.bottom_right(),
                    ]
                    .into_iter()
                    .all(|at| editor.canvas_at(at, window, cx))
                {
                    return None;
                }
                let mut goal = camera.bring_into(wanted, area, view);
                let batch = tabs.hand.queue.of(tabs.owner(guest)).next()?;
                for step in batch.steps.iter().skip(1) {
                    let Some(next) = editor.next_room(&step.deed, view) else {
                        break;
                    };
                    let both = wanted.union(&next);
                    let together = camera.bring_into(both, area, view);
                    if together.log_zoom < goal.log_zoom {
                        break;
                    }
                    wanted = both;
                    goal = together;
                }
                Some(goal)
            })
            .map_err(|_| Stop::Halt)?;
        if let Some(goal) = goal {
            self.navigate(goal).await?;
        }
        Ok(())
    }
}

impl Editor {
    fn next_room(&self, deed: &Deed, view: Size<Pixels>) -> Option<Bounds<Pixels>> {
        let card = |card: &Whom| self.card_extent(card.id.as_deref()?);
        match deed {
            Deed::Set { what, .. } | Deed::Drag { what, .. } | Deed::Point { at: what, .. } => {
                card(&what.card)
            }
            Deed::Press { card: which, .. } => card(which),
            Deed::Connect { from, to } => Some(card(&from.card)?.union(&card(&to.card)?)),
            Deed::Place {
                into: Some(slot), ..
            } => card(&slot.host),
            Deed::Place {
                kind,
                beside: Some((side, near)),
                ..
            } => {
                let at = self.seat_beside(kind, Some((*side, near.id.as_deref()?)), view);
                Some(self.shape_of(kind, None).1 + at)
            }
            Deed::Move {
                card: which,
                into: Some(slot),
                ..
            } => Some(card(which)?.union(&card(&slot.host)?)),
            Deed::Move {
                card: which,
                beside: Some((side, near)),
                ..
            } => {
                let layout = self.shown(which.id.as_deref()?)?;
                let near = self.beside_bounds(near.id.as_deref()?)?;
                let at = self.block_beside(layout.footprint(), near, *side);
                Some(card(which)?.union(&(layout.bounds + at)))
            }
            Deed::Drop {
                card: which,
                into: Some(group),
            } => Some(card(which)?.union(&card(group)?)),
            Deed::Menu(menu) => match &menu.of {
                Of::Cards(cards) => self.extent(cards.iter().filter_map(|card| card.id.as_deref())),
                Of::Socket(spot) => card(&spot.card),
                Of::Cable(from, to) => Some(card(&from.card)?.union(&card(&to.card)?)),
                _ => None,
            },
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::size;

    #[test]
    fn bare_paper_can_be_far_from_the_pointer() {
        let area = Bounds::new(pos(0., 0.), size(px(1800.), px(900.)));
        let bare = |at: &Pos| area.contains(at) && at.x > px(1570.);
        assert!(free_paper(area, area.center(), 12., bare).is_some());
    }

    #[test]
    fn a_grip_needs_bare_canvas_and_room_to_finish_the_pull() {
        let view = size(px(900.), px(600.));
        let area = view::clear_area(view);
        let by = pos(275., -130.);
        let card = Bounds::new(pos(280., 150.), size(px(380.), px(250.)));
        let bare = |at: Pos| !card.contains(&at);
        let start = grip(area, by, bare).unwrap();
        assert!(bare(start) && area.contains(&start) && area.contains(&(start + by)));
        assert!(grip(area, by, |_| false).is_none());
        for way in [pos(300., 605.), pos(547., 678.), pos(-1095., -1356.)] {
            assert!(grip(area, way, |_| true).is_none());
        }
    }

    #[test]
    fn a_crossing_keeps_the_target_in_reach_and_a_fit_keeps_every_edge_in_sight() {
        let view = size(px(1024.), px(720.));
        let area = view::clear_area(view);
        let first = Bounds::new(pos(-280., -100.), size(px(200.), px(160.)));
        let mut camera = Camera::framing(first, area, 1.);
        for distance in [800., 3400., 15000.] {
            let last = first + pos(distance, distance * 0.3);
            let cards = [first, last];
            let least = Camera::least_zoom(&cards, view);
            for wanted in [last, last.union(&first), first] {
                let goal = Camera::framing(wanted, area, 1.);
                let route = Journey::plan(camera, goal, area, least);
                for _ in 0..route.out {
                    camera.scroll(route.pivot, notch(-1.), [false; 2], least);
                }
                assert!(route.pull.x.abs() <= area.size.width);
                assert!(route.pull.y.abs() <= area.size.height);
                if route.pull.magnitude() >= PAN_DISTANCE {
                    camera.pan += route.pull;
                }
                for _ in 0..route.back {
                    camera.scroll(route.pivot, notch(1.), [false; 2], least);
                }
                let window = placement::window(view);
                assert!(window.contains(&camera.project(wanted.origin)));
                assert!(window.contains(&camera.project(wanted.bottom_right())));
            }
        }
    }
}
