use super::*;
use crate::editor::surface::Area;
use gpui::{Hitbox, HitboxBehavior, HitboxId, HitboxTest, MouseButtons};
use std::cell::OnceCell;

pub(super) const REACH: f32 = 6.;

#[derive(Debug)]
struct Path {
    shape: Area,
    origin: Pos,
    scale: f32,
}

impl HitboxTest for Path {
    fn distance(&self, _: HitboxId, position: Pos, _: Option<MouseButton>) -> f32 {
        let at = (position - self.origin) / self.scale;
        self.shape.distance(at.x.into(), at.y.into()) * self.scale
    }
}

pub(super) fn shaped(mut el: Div, shape: Area, scale: f32) -> Div {
    el.interactivity().on_hitboxes = Some(Box::new(move |bounds, hits| {
        if let Some(hit) = hits.first_mut() {
            let [x, y] = shape.at();
            let origin = bounds.origin - pos(x, y) * scale;
            hit.test = Some(Rc::new(Path {
                shape,
                origin,
                scale,
            }));
        }
    }));
    el
}

#[derive(Debug)]
enum Kind {
    Control(HitboxId, MouseButtons, Option<Rc<dyn HitboxTest>>),
    Port(bool, usize),
}

#[derive(Debug)]
struct Target {
    bounds: Bounds<Pixels>,
    kind: Kind,
}

fn distance(rect: Bounds<Pixels>, at: Pos) -> f32 {
    let near = at.max(&rect.origin).min(&rect.bottom_right());
    (at - near).magnitude() as f32
}

impl Target {
    fn reach(&self) -> f32 {
        let side = self.bounds.size;
        REACH.min(f32::from(side.width.min(side.height)) * 0.5)
    }

    fn distance(&self, at: Pos, button: Option<MouseButton>) -> f32 {
        let d = distance(self.bounds, at);
        if d <= REACH
            && let Kind::Control(id, _, Some(shape)) = &self.kind
        {
            return d.max(shape.distance(*id, at, button));
        }
        d
    }
}

#[derive(Clone, Copy, Debug)]
struct Hit {
    at: Pos,
    button: Option<MouseButton>,
    index: Option<usize>,
}

#[derive(Debug, Default)]
pub(super) struct Targets {
    bounds: Option<Bounds<Pixels>>,
    items: Vec<Target>,
    last: Cell<Option<Hit>>,
}

pub(super) type Places = Rc<OnceCell<Rc<Targets>>>;

impl Targets {
    fn at(&self, at: Pos, button: Option<MouseButton>) -> Option<&Target> {
        let found = match self.last.get() {
            Some(hit) if hit.at == at && hit.button == button => hit.index,
            _ => {
                let mut found: Option<usize> = None;
                let mut best = REACH;
                let outside = self.bounds.is_some_and(|rect| !rect.contains(&at));
                for (i, target) in self.items.iter().enumerate() {
                    if let Kind::Control(_, buttons, _) = target.kind
                        && (outside || button.is_some_and(|b| !buttons.contains(b)))
                    {
                        continue;
                    }
                    let d = target.distance(at, button);
                    if d > target.reach() {
                        continue;
                    }
                    if let Some(old) = found {
                        let other = self.items[old].bounds;
                        let overlap = target.bounds.intersect(&other);
                        if overlap == other && other != target.bounds
                            || overlap != target.bounds && d > best
                        {
                            continue;
                        }
                    }
                    best = d;
                    found = Some(i);
                }
                self.last.set(Some(Hit {
                    at,
                    button,
                    index: found,
                }));
                found
            }
        };
        found.map(|i| &self.items[i])
    }

    pub(super) fn left_control(&self, at: Pos) -> Option<HitboxId> {
        match self.at(at, Some(MouseButton::Left))?.kind {
            Kind::Control(id, ..) => Some(id),
            _ => None,
        }
    }

    fn port(&self, at: Pos, button: Option<MouseButton>) -> Option<(bool, usize, f32)> {
        let item = self.at(at, button)?;
        let Kind::Port(input, index) = item.kind else {
            return None;
        };
        Some((input, index, item.distance(at, button)))
    }

    pub(super) fn apply(mut self, mut el: Div, places: Places) -> Div {
        el.interactivity().on_hitboxes = Some(Box::new(move |bounds, hits| {
            self.bounds = Some(bounds);
            let active =
                |hit: &&mut Hitbox| hit.interactive && hit.behavior == HitboxBehavior::Normal;
            for item in &mut self.items {
                item.bounds = item.bounds + bounds.origin;
            }
            for hit in hits.iter_mut().filter(active) {
                let rect = hit
                    .bounds
                    .intersect(&hit.content_mask.bounds)
                    .intersect(&bounds);
                if rect.size.width > px(0.) && rect.size.height > px(0.) {
                    self.items.push(Target {
                        bounds: rect,
                        kind: Kind::Control(hit.id, hit.buttons, hit.test.take()),
                    });
                }
            }
            let group = Rc::new(self);
            for hit in hits.iter_mut().filter(active) {
                hit.test = Some(group.clone());
            }
            let _ = places.set(group);
        }));
        el
    }
}

impl HitboxTest for Targets {
    fn distance(&self, id: HitboxId, position: Pos, button: Option<MouseButton>) -> f32 {
        if matches!(self.at(position, button).map(|t| &t.kind), Some(Kind::Control(held, ..)) if id == *held)
        {
            0.
        } else {
            f32::INFINITY
        }
    }
}

impl Editor {
    pub(super) fn targets(&self, id: &str, dropping: bool) -> Targets {
        let mut card = self.card_data(id);
        card.scale *= self.card_scale(id);
        let spec = card.spec;
        let layout = &card.layout.ports;
        let mut targets = Targets::default();
        for (input, ports) in [(true, &spec.inputs), (false, &spec.outputs)] {
            let ghosts = spec.groups.keys().filter(|_| input);
            let spare = card.layout.has_spare(spec, input).then_some(NEW_PORT);
            let names = ports.keys().chain(ghosts).map(String::as_str);
            for (i, port) in names.chain(spare).enumerate() {
                let Some(seat) = layout.seat(input, i) else {
                    continue;
                };
                let snapshot = &self.worker.snapshot;
                if dropping
                    && input
                    && snapshot.parents.contains_key(id)
                    && snapshot.graph.clipped(&snapshot.interfaces, id, port, true)
                {
                    continue;
                }
                let attached = self.worker.snapshot.graph.connections.iter().any(|link| {
                    let end = if input { &link.to } else { &link.from };
                    end.node == id && end.port == port
                });
                if layout.is_left_out(input, i) && !attached {
                    continue;
                }
                let holding = dropping && self.offers(input);
                let room = if let Some(rect) = layout.area(input, i) {
                    rect
                } else if i >= ports.len() {
                    let far = if holding {
                        cable::APPROACH
                    } else {
                        PORT_RADIUS
                    };
                    let a = seat.way.place(pos(PORT_INSET - RAIL, -PORT_RADIUS));
                    let b = seat.way.place(pos(far, layout.foot(input, i)));
                    Bounds::from_corners(a.min(&b), a.max(&b)) + seat.at
                } else {
                    let range = cable::Port::new(input, attached).hit_span(holding);
                    seat.way.span(range, PORT_RADIUS) + seat.at
                };
                let bounds = if snapshot.parents.contains_key(id) && !attached {
                    let span = px((34. * card.scale).max(22.));
                    Bounds::centered_at(seat.at * card.scale, size(span, span))
                } else {
                    scaled(room, card.scale)
                };
                targets.items.push(Target {
                    bounds,
                    kind: Kind::Port(input, i),
                });
            }
        }
        if dropping && self.offers(true) {
            for &(index, rect) in &layout.additions {
                targets.items.push(Target {
                    bounds: scaled(rect, card.scale),
                    kind: Kind::Port(true, index),
                });
            }
        }
        targets
    }

    pub(in crate::editor) fn node_at(&self, at: Pos) -> Option<(&str, Option<Socket>)> {
        self.target_at(at, None)
    }

    pub(in crate::editor) fn target_at(
        &self,
        at: Pos,
        button: Option<MouseButton>,
    ) -> Option<(&str, Option<Socket>)> {
        let plan = self.plan();
        let mut outside = None;
        let mut best = f32::INFINITY;
        for placed in self.covering(&plan, at).rev() {
            let id = &self.order[placed.card];
            let seat = self.seat(placed.extent);
            for (socket, berth) in &self.shown(id)?.hidden_ports {
                let pose = self.screen_pose(id)?;
                let d = pose.port(*berth).way.ahead(at - pose.port(*berth).at) / pose.scale;
                if d.x >= px(-17.)
                    && d.x <= px(42.)
                    && d.y.abs() <= px(17.)
                    && !self.floats(&socket.endpoint.node)
                {
                    return Some((id, Some(socket.clone())));
                }
            }
            let hit = match self.canvas.targets(id, seat) {
                Some(live) if self.wire_source.is_none() => live.port(at, button),
                _ => self
                    .targets(id, self.wire_source.is_some())
                    .port(at - seat.origin, button),
            };
            let inside = seat.contains(&at);
            if let Some((input, index, distance)) = hit
                && (inside || distance < best)
            {
                let spec = &self.worker.snapshot.interfaces[id];
                let ports = if input { &spec.inputs } else { &spec.outputs };
                let name = ports
                    .keys()
                    .chain(spec.groups.keys().filter(|_| input))
                    .nth(index);
                let port = name.map_or(NEW_PORT, String::as_str).to_owned();
                let endpoint = Endpoint {
                    node: id.clone(),
                    port,
                };
                outside = Some((id.as_str(), Some(Socket { endpoint, input })));
                best = distance;
                if inside {
                    break;
                }
            } else if inside {
                return Some((id, None));
            }
        }
        outside
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_control_wins_and_a_small_one_is_reachable_inside_a_large_one() {
        for scale in [0.0625, 0.1, 0.25, 0.5, 1., 2.] {
            let mut targets = Targets::default();
            for (index, (left, width)) in [(0., 20.), (40., 20.), (80., 120.), (105., 10.)]
                .into_iter()
                .enumerate()
            {
                let bounds = Bounds::new(pos(left, 0.), size(px(width), px(20.)));
                targets.items.push(Target {
                    bounds: scaled(bounds, scale),
                    kind: Kind::Port(false, index),
                });
            }
            let hit = |x| targets.port(pos(x, 10. * scale), None).map(|(_, i, _)| i);
            let reach = (10. * scale).min(6.);
            assert_eq!(hit(-reach), Some(0));
            assert_eq!(hit(-reach - 0.01), None);
            assert_eq!(hit(20. * scale + reach * 0.5), Some(0));
            assert_eq!(hit(40. * scale - reach * 0.5), Some(1));
            assert_eq!(hit(110. * scale), Some(3));
            assert_eq!(hit(180. * scale), Some(2));
        }
    }
}
