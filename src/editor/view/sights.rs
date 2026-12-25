use super::{palette::CHALK, *};
use crate::editor::{Drag, motion};
use motion::Slide;

const DASHES: [(f32, f32); 2] = [(0., 9.), (13., 2.)];
const ROUND: f32 = 19.;
const APART: f32 = 24.;
const ARROW: f32 = 6.;
const HIGH: f32 = 14.;

#[derive(Default)]
pub(super) struct Sights {
    aim: Option<(String, Instant)>,
    shown: Vec<(String, Slide)>,
}

#[derive(Clone, PartialEq)]
pub(super) struct Sight {
    card: Bounds<Pixels>,
    named: Option<(gpui::SharedString, Pixels)>,
    met: [Option<[Pixels; 2]>; 4],
    strength: f32,
}

impl Sights {
    fn aim(&self) -> Option<&str> {
        self.aim.as_ref().map(|(id, _)| id.as_str())
    }

    fn turn(&mut self, aim: Option<String>, held: bool, now: Instant) {
        if self.aim() != aim.as_deref() {
            self.aim = aim.map(|id| (id, now + SOON));
        }
        if let Some((_, due)) = &mut self.aim
            && held
        {
            *due = now.min(*due);
        }
        let due = self.aim.as_ref().filter(|(_, due)| *due <= now);
        let due = due.map(|(id, _)| id);
        if let Some(id) = due
            && !self.shown.iter().any(|(shown, _)| shown == id)
        {
            self.shown.push((id.clone(), Slide::rest(0.)));
        }
        for (id, slide) in &mut self.shown {
            let goal = f32::from(due == Some(id));
            slide.go(goal, motion::span(motion::QUICK), now);
        }
        self.shown
            .retain(|(_, slide)| slide.end() > 0. || slide.moving(now));
    }

    pub fn due(&self, now: Instant) -> Option<&String> {
        let (id, due) = self.aim.as_ref()?;
        (*due <= now).then_some(id)
    }

    pub fn wait(&self, now: Instant) -> Option<Duration> {
        let (_, due) = self.aim.as_ref()?;
        due.checked_duration_since(now)
            .filter(|wait| !wait.is_zero())
    }

    pub fn moving(&self, now: Instant) -> bool {
        self.shown.iter().any(|(_, slide)| slide.moving(now))
    }
}

impl Editor {
    fn sighted(&self, window: &Window, cx: &gpui::App) -> Option<String> {
        let aim = || self.canvas.sights.aim().map(str::to_owned);
        if self.panel_up()
            || !self.canvas_focused(cx)
            || (self.drag.is_none() && !window.is_window_hovered())
        {
            return None;
        }
        match &self.drag {
            Some(Drag::Control(_) | Drag::Item { .. }) => aim(),
            Some(Drag::Move(group)) => aim().filter(|id| group.origins.contains_key(id)),
            Some(Drag::Pan { .. }) | None if self.wire_source.is_none() => {
                let at = self.camera.unproject(self.pointer);
                self.node_at(at).map(|(id, _)| id.to_owned())
            }
            _ => None,
        }
    }

    pub(in crate::editor) fn resighted(&self, window: &Window, cx: &gpui::App) -> bool {
        self.sighted(window, cx).as_deref() != self.canvas.sights.aim()
    }

    pub(super) fn sights(
        &mut self,
        now: Instant,
        world: &Bounds<Pixels>,
        wires: &[Wire],
        window: &Window,
        cx: &gpui::App,
    ) -> Vec<Sight> {
        let aim = self.sighted(window, cx);
        let scale = self.camera.scale();
        let held = matches!(self.drag, Some(Drag::Move(_)));
        self.canvas.sights.turn(aim, held, now);
        let plan = self.plan();
        let seen = plan
            .cards
            .iter()
            .filter(|card| card.extent.intersects(world));
        let seen: Vec<_> = seen
            .map(|card| (&self.order[card.card], card.extent))
            .collect();
        let sight = |(id, slide): &(String, Slide)| {
            let (_, card) = *seen.iter().find(|(other, _)| *other == id)?;
            let met = |edge: fn(&Bounds<Pixels>) -> Pixels,
                       span: fn(&Bounds<Pixels>) -> [Pixels; 2]| {
                let others = seen.iter().filter(|(other, _)| *other != id);
                let meets = others.filter(|(_, other)| (edge(other) - edge(&card)).abs() < px(0.5));
                let reach = meets
                    .map(|(_, other)| span(other))
                    .reduce(|a, b| [a[0].min(b[0]), a[1].max(b[1])]);
                let own = span(&card);
                reach.map(|to| [to[0].min(own[0]), to[1].max(own[1])])
            };
            let tall: fn(&Bounds<Pixels>) -> [Pixels; 2] = |card| [card.top(), card.bottom()];
            let wide: fn(&Bounds<Pixels>) -> [Pixels; 2] = |card| [card.left(), card.right()];
            let [across, down] =
                [card.size.width, card.size.height].map(|v| f32::from(v) / CENTIMETER);
            let named = format!("{across:.1} × {down:.1} cm");
            let label = size(px(7.) * named.chars().count(), px(HIGH)) / scale;
            let far = px(APART / scale);
            let free = |y: &Pixels| {
                let room = Bounds::centered_at(point(card.center().x, *y), label);
                let drawn = self.camera.project(room.origin) - self.camera.pan;
                let drawn = Bounds::new(drawn, self.camera.project_size(label));
                room.is_contained_within(world)
                    && !seen.iter().any(|(_, card)| card.intersects(&room))
                    && !wires.iter().any(|wire| wire.path.crosses(drawn))
            };
            let across = [card.top() - far, card.bottom() + far]
                .into_iter()
                .find(free);
            Some(Sight {
                card,
                named: across.map(|y| (named.into(), y)),
                met: [
                    met(|card| card.left(), tall),
                    met(|card| card.right(), tall),
                    met(|card| card.top(), wide),
                    met(|card| card.bottom(), wide),
                ],
                strength: slide.at(now),
            })
        };
        self.canvas.sights.shown.iter().filter_map(sight).collect()
    }
}

impl Sight {
    pub fn paint(
        &self,
        pan: Pos,
        scale: f32,
        room: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut gpui::App,
    ) {
        let thin = paper::hair(window);
        let ink = |strength: f32| rgb(CHALK).opacity(strength * self.strength);
        let [from, to] = [self.card.origin, self.card.bottom_right()]
            .map(|at| cards::whole(at * scale + pan, window));
        let to = to - point(thin, thin);
        let bar = |upright: bool, across: Pixels, start: Pixels, end: Pixels| {
            let bounds = if upright {
                Bounds::from_corners(point(across, start), point(across + thin, end))
            } else {
                Bounds::from_corners(point(start, across), point(end, across + thin))
            };
            bounds + room.origin
        };
        let edges = [(true, from.x), (true, to.x), (false, from.y), (false, to.y)];
        window.paint_layer(|window| {
            for ((upright, across), met) in edges.into_iter().zip(self.met) {
                let (begin, shift, long) = if upright {
                    (from.y, pan.y, room.size.height)
                } else {
                    (from.x, pan.x, room.size.width)
                };
                let met = met.map(|met| met.map(|v| v * scale + shift));
                let mut start = px(f32::from(begin).rem_euclid(ROUND) - ROUND);
                while start < long {
                    for (at, length) in DASHES {
                        let [a, b] = [start + px(at), start + px(at + length)];
                        if met.is_none_or(|met| b < met[0] || a > met[1]) {
                            window.paint_quad(fill(bar(upright, across, a, b), ink(0.6)));
                        }
                    }
                    start += px(ROUND);
                }
                if let Some([a, b]) = met {
                    window.paint_quad(fill(bar(upright, across, a, b), ink(1.)));
                }
            }
        });
        if let Some((text, y)) = &self.named {
            let ends = [from.x, to.x].map(|x| room.origin + point(x, *y * scale + pan.y));
            let ink = rgb(CHALK).opacity(0.85 * self.strength);
            measure(text.clone(), ink, ends, window, cx);
        }
    }
}

pub(super) fn measure(
    text: gpui::SharedString,
    ink: gpui::Rgba,
    [from, to]: [Pos; 2],
    window: &mut Window,
    cx: &mut gpui::App,
) {
    let run = gpui::TextRun {
        len: text.len(),
        font: fonts::DIGITS.clone(),
        color: ink.into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = window.text_system().shape_line(text, px(12.), &[run], None);
    let at = |x: Pixels, y: f32| point(x, from.y + px(y));
    let middle = (from.x + to.x) * 0.5;
    let gap = line.width * 0.5 + px(6.);
    if to.x - from.x > gap * 2. + px(4. * ARROW) {
        let mut path = gpui::PathBuilder::stroke(paper::hair(window));
        for (tip, inner, way) in [(from.x, middle - gap, ARROW), (to.x, middle + gap, -ARROW)] {
            path.move_to(at(tip, 0.));
            path.line_to(at(inner, 0.));
            path.move_to(at(tip + px(way), -3.));
            path.line_to(at(tip, 0.));
            path.line_to(at(tip + px(way), 3.));
        }
        if let Ok(path) = path.build() {
            window.paint_path(path, ink);
        }
    }
    let corner = at(middle - line.width * 0.5, 0.) - pos(0., HIGH * 0.5);
    let _ = line.paint(corner, px(HIGH), gpui::TextAlign::Left, None, window, cx);
}
