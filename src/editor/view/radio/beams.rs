use super::*;
use indexmap::IndexSet;
use lyon_geom::{CubicBezierSegment, point as spot};

const LINGER: Duration = Duration::from_millis(1500);
const TAG: gpui::Size<f32> = gpui::Size {
    width: 152.,
    height: 40.,
};
const APART: f32 = 6.;
const STEP: f32 = 9.;
const DOT: f32 = 2.;
const RISE: f32 = 33.;
const FOOT: f32 = 14.;

#[derive(Clone, PartialEq)]
pub(in crate::editor::view) struct Beam {
    dots: Vec<Pos>,
    color: u32,
}

struct Tag {
    channel: String,
    sends: bool,
    ids: Vec<String>,
    side: Side,
    near: bool,
    top: f32,
    color: u32,
}

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Left,
    Right,
    Up,
    Down,
}

type Rays = (Vec<Beam>, HashMap<String, u32>, Vec<Tag>);

#[derive(Default)]
pub(in crate::editor::view) struct Beams {
    card: Option<String>,
    until: Option<Instant>,
    held: bool,
    lit: HashMap<String, u32>,
    tags: Vec<Tag>,
}

impl Beams {
    pub fn unlit(&self) -> bool {
        self.lit.is_empty()
    }
    pub fn wait(&self, now: Instant) -> Option<Duration> {
        self.until?.checked_duration_since(now)
    }

    pub fn lights(&self, id: &str) -> Option<u32> {
        self.lit.get(id).copied()
    }
}

impl Beam {
    pub(in crate::editor::view) fn between(from: Pos, to: Pos, color: u32) -> Self {
        let [from, to] = [from, to].map(|at| spot(f32::from(at.x), f32::from(at.y)));
        let bend = ((to.x - from.x).abs() * 0.5).clamp(40., 260.);
        let curve = CubicBezierSegment {
            from,
            ctrl1: spot(from.x + bend, from.y),
            ctrl2: spot(to.x - bend, to.y),
            to,
        };
        let count = (curve.approximate_length(1.) / STEP)
            .round()
            .clamp(1., 600.);
        let (mut dots, mut gone, mut last) = (vec![], 0., from);
        for n in 0..=count as usize * 4 {
            let at = curve.sample(n as f32 / (count * 4.));
            gone += (at - last).length();
            last = at;
            if gone >= STEP * dots.len() as f32 {
                dots.push(pos(at.x, at.y));
            }
        }
        Self { dots, color }
    }

    pub fn paint(&self, origin: Pos, window: &mut Window) {
        window.paint_layer(|window| {
            for dot in &self.dots {
                let around = size(px(2. * DOT), px(2. * DOT));
                let around = Bounds::centered_at(origin + *dot, around);
                window.paint_quad(fill(around, rgb(self.color)).corner_radii(px(DOT)));
            }
        });
    }
}

impl Tag {
    fn bounds(&self, view: gpui::Size<Pixels>) -> Bounds<Pixels> {
        let (width, wide) = (f32::from(view.width), TAG.width);
        let left = match self.side {
            Side::Left => 8.,
            Side::Right => width - wide - 8.,
            _ => (width - wide) / 2.,
        };
        Bounds::new(pos(left, self.top), TAG.map(px))
    }
}

impl Editor {
    fn tuned_to(&self, id: &str) -> IndexSet<String> {
        let snapshot = &self.worker.snapshot;
        let spec = snapshot.interfaces.get(id).into_iter();
        let names = spec.flat_map(|spec| spec.tuned()).map(|(_, _, name)| name);
        let sent = names.filter(|name| snapshot.sender(name).is_some());
        sent.map(|name| name.into_owned()).collect()
    }

    pub(in crate::editor::view) fn card_of<'a>(&'a self, id: &'a str) -> Option<&'a str> {
        let homes = |id: &&'a str| self.worker.snapshot.routes.home(id);
        std::iter::successors(Some(id), homes).find(|id| self.here(id))
    }

    pub(in crate::editor::view) fn seat_of(&self, id: &str) -> Option<Bounds<Pixels>> {
        let card = self.card_of(id)?;
        self.positions.get(card)?;
        self.layouts.get(card)?;
        Some(self.card_bounds(card))
    }

    pub(in crate::editor::view) fn beams(
        &mut self,
        now: Instant,
        view: gpui::Size<Pixels>,
    ) -> Vec<Beam> {
        let aimed = self.canvas.sights.due(now);
        let aimed = aimed.filter(|id| !self.tuned_to(id).is_empty());
        let mut chosen = self.selected.iter().filter(|_| self.selected.len() == 1);
        let chosen = chosen.next().filter(|id| !self.tuned_to(id).is_empty());
        let next = aimed.or(chosen).cloned();
        let beams = &mut self.canvas.beams;
        if next.is_some() || beams.held {
            beams.card = next.or(beams.card.take());
            beams.until = None;
        } else if beams.card.is_some() && *beams.until.get_or_insert(now + LINGER) <= now {
            (beams.card, beams.until) = (None, None);
        }
        let before = std::mem::take(&mut beams.lit);
        beams.tags.clear();
        let card = beams.card.clone();
        let drawn = card.map(|card| self.radiate(&card, view));
        let (rays, lit, tags) = drawn.unwrap_or_default();
        let changed = before.keys().chain(lit.keys());
        let changed = changed.filter(|id| before.get(*id) != lit.get(*id));
        self.canvas.owe(changed.cloned().collect::<Vec<_>>());
        self.canvas.beams.lit = lit;
        self.canvas.beams.tags = tags;
        rays
    }

    fn radiate(&self, card: &str, view: gpui::Size<Pixels>) -> Rays {
        let snapshot = &self.worker.snapshot;
        let channels = self.tuned_to(card);
        let scale = self.camera.scale();
        let window = Bounds::from_corners(pos(0., BAR), point(view.width, view.height));
        let mut tags: Vec<Tag> = vec![];
        let mut seats = vec![];
        let mut place = |id: &str, channel: &str, color, sends: bool| -> Result<Pos, usize> {
            let seat = self.seat_of(id);
            if let Some(seat) = seat.filter(|seat| seat.intersects(&window)) {
                let rise = (RISE * scale).min(f32::from(seat.size.height) / 2.);
                let x = if sends { seat.right() } else { seat.left() };
                let apart = if sends { FOOT } else { -FOOT };
                seats.push(seat);
                return Ok(point(x, seat.bottom() - px(rise)) + pos(apart, 0.) * scale.min(1.));
            }
            let (side, top) = match seat.map(|seat| seat.center()) {
                Some(at) => {
                    let side = if at.x < px(0.) {
                        Side::Left
                    } else if at.x > view.width {
                        Side::Right
                    } else if at.y < px(BAR) {
                        Side::Up
                    } else {
                        Side::Down
                    };
                    (side, f32::from(at.y) - TAG.height / 2.)
                }
                None if sends => (Side::Left, f32::from(view.height) * 0.3),
                None => (Side::Right, f32::from(view.height) * 0.3),
            };
            let top = top.clamp(BAR + 60., f32::from(view.height) - TAG.height - 12.);
            let near = seat.is_some();
            let same = |tag: &Tag| {
                tag.side == side && tag.near == near && tag.channel == channel && tag.sends == sends
            };
            Err(match tags.iter().position(same) {
                Some(at) => {
                    tags[at].ids.push(id.to_owned());
                    at
                }
                None => {
                    tags.push(Tag {
                        channel: channel.to_owned(),
                        sends,
                        ids: vec![id.to_owned()],
                        side,
                        near,
                        top,
                        color,
                    });
                    tags.len() - 1
                }
            })
        };
        let mut lit = HashMap::new();
        let mut ways = vec![];
        for channel in &channels {
            let Some(sender) = snapshot.sender(channel) else {
                continue;
            };
            let color = match self.tone_of(channel) {
                DEAD => MIST,
                color => color,
            };
            let heard = snapshot.receivers(channel).map(|node| node.id.as_str());
            let heard = heard.filter(|id| card == sender.id || *id == card);
            let from = place(&sender.id, channel, color, true);
            let mut others = vec![&*sender.id];
            for id in heard {
                ways.push((from, place(id, channel, color, false), color));
                others.push(id);
            }
            let others = others.into_iter().filter_map(|id| self.card_of(id));
            let others = others.filter(|id| *id != card);
            lit.extend(others.map(|id| (id.to_owned(), color)));
        }
        seats.sort_by_key(|seat: &Bounds<Pixels>| seat.top());
        for tag in &mut tags {
            for seat in &seats {
                if seat.dilate(px(APART)).intersects(&tag.bounds(view)) {
                    tag.top = f32::from(seat.bottom()) + 2. * APART;
                }
            }
            seats.push(tag.bounds(view));
        }
        let mut told = HashSet::new();
        ways.retain(|(_, end, _)| end.is_ok() || end.is_err_and(|tag| told.insert(tag)));
        let edge = |end: Result<Pos, usize>, sends: bool| match end {
            Ok(at) => at,
            Err(tag) => {
                let bounds = tags[tag].bounds(view);
                let x = if sends { bounds.right() } else { bounds.left() };
                point(x, bounds.center().y)
            }
        };
        let seen = ways.into_iter();
        let seen = seen.filter(|(from, end, _)| from.is_ok() || end.is_ok());
        let rays =
            seen.map(|(from, end, color)| Beam::between(edge(from, true), edge(end, false), color));
        (rays.collect(), lit, tags)
    }

    fn feeds(&self, receiver: &str) -> Option<String> {
        let mut wires = self.worker.snapshot.graph.connections.iter();
        let wire = wires.find(|wire| wire.from.node == receiver)?;
        self.node_title(&wire.to.node)
    }

    pub(in crate::editor::view) fn beam_tags(
        &self,
        view: gpui::Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let snapshot = &self.worker.snapshot;
        let tags = self.canvas.beams.tags.iter().enumerate();
        let tags = tags.map(|(at, tag)| {
            let first = tag.ids[0].clone();
            let name = match tag.ids.len() {
                1 if tag.sends => snapshot
                    .sent(&tag.channel)
                    .and_then(|from| self.node_title(&from.node)),
                1 => self.feeds(&first),
                count => Some(format!("{count} receivers")),
            };
            let name = name.or_else(|| self.node_title(&first)).unwrap_or_default();
            let home = snapshot.routes.home(&first);
            let home = home.and_then(|home| snapshot.graph.group(home));
            let place = match (tag.near, home, tag.side) {
                (false, Some(group), _) => format!("in {}", group.name),
                (false, None, _) => "Outside this group".into(),
                (_, _, Side::Left) => "Further left".into(),
                (_, _, Side::Right) => "Further right".into(),
                (_, _, Side::Up) => "Further up".into(),
                (_, _, Side::Down) => "Further down".into(),
            };
            let color = tag.color;
            let place = one_line(div()).text_size(px(SMALL_WORD)).child(place);
            let words = column()
                .min_w_0()
                .child(one_line(bold(name, WORD)))
                .child(place.text_color(rgb(FADED)));
            let sign = row()
                .id(("beam", at))
                .occlude()
                .px(px(12.))
                .gap(px(10.))
                .rounded(px(CORNER))
                .bg(rgb(CREAM))
                .shadow(cast(LOW))
                .text_color(rgb(INK))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(CREASE)))
                .child(dot(on_cream(color)))
                .child(words)
                .on_hover(cx.listener(|this, over: &bool, _, cx| {
                    this.canvas.beams.held = *over;
                    this.redraw(cx);
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.canvas.beams.held = false;
                        this.visit(&first, window.viewport_size());
                        cx.notify();
                    }),
                );
            let bounds = tag.bounds(view);
            sign.absolute()
                .left(bounds.left())
                .top(bounds.top())
                .w(bounds.size.width)
                .h(bounds.size.height)
                .into_any_element()
        });
        tags.collect()
    }
}
