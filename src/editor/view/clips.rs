use super::*;
use crate::editor::{
    layout::{Bay, MountMode},
    slots::{Jaw, Pose},
};
#[cfg(not(target_family = "wasm"))]
use gpui::Background;
#[cfg(target_family = "wasm")]
use instruments::{Background, label, metal, rim, shine};
use instruments::{ramp, shadow};
use std::f32::consts::{FRAC_PI_2, TAU};

type Rect = Bounds<Pixels>;
const EDGE: u32 = 0x845527;
const HIGH: u32 = 0xfff5cd;
const LOW: u32 = 0xc38230;
const MINT: u32 = 0x6bf0d4;
const GREEN: u32 = 0x168c7b;
const RED: u32 = 0xbb422d;

fn block(center: Pos, width: f32, height: f32, s: f32) -> Rect {
    Rect::centered_at(center, size(px(width * s), px(height * s)))
}

#[cfg(not(target_family = "wasm"))]
fn metal(pen: &mut Pen, room: Rect, radius: f32, color: impl Into<Background>) {
    pen.quad(fill(room, color).corner_radii(px(radius.max(0.))));
}

#[cfg(not(target_family = "wasm"))]
fn rim(pen: &mut Pen, room: Rect, radius: f32, w: f32, color: u32) {
    pen.quad(
        fill(room, rgba(0))
            .corner_radii(px(radius))
            .border_widths(px(w))
            .border_color(rgb(color)),
    );
}

fn path(pen: &mut Pen, points: &[Pos], width: f32, color: impl Into<Background>) {
    pen.lines(points.windows(2).map(|p| [p[0], p[1]]), width, color);
}

fn arc(pen: &mut Pen, at: Pos, r: f32, angle: f32, sweep: f32, width: f32, color: u32) {
    let points: Vec<_> = (0..=48)
        .map(|i| {
            let (y, x) = (angle + sweep * i as f32 / 48.).sin_cos();
            at + pos(x * r, y * r)
        })
        .collect();
    path(pen, &points, width, rgb(color));
}

fn fold(pen: &mut Pen, at: Pos, dx: f32, dy: f32, s: f32, lit: Option<bool>) {
    let p = |x, y| at + pos(dx * x, dy * y) * s;
    let shape = |a: f32, b: f32| {
        let mut corners = vec![p(a, b)];
        for i in 0..=6 {
            let (y, x) = (FRAC_PI_2 * i as f32 / 6.).sin_cos();
            corners.push(p(a + 5. - 5. * x, a + 5. - 5. * y));
        }
        corners.push(p(b, a));
        corners
    };
    let (edge, top, bottom) = match lit {
        Some(true) => (GREEN, 0xcaffec, 0x299282),
        Some(false) => (RED, 0xffdfc1, 0xe87357),
        None => (0x93662b, 0xffecb8, 0xbd7f30),
    };
    let corners = shape(-4., 25.);
    for (d, alpha) in [(3., 0x19), (1.6, 0x37)] {
        pen.polygon(
            corners.iter().map(|p| *p + pos(0., d) * s),
            rgba(0x34200c00 | alpha),
        );
    }
    pen.polygon(corners, rgb(edge));
    pen.polygon(
        shape(-3., 22.7),
        if dy > 0. {
            ramp(top, bottom)
        } else {
            ramp(bottom, top)
        },
    );
    path(
        pen,
        &[
            p(-1.8, 19.),
            p(-1.8, 0.7),
            p(-0.8, -0.8),
            p(0.7, -1.8),
            p(19., -1.8),
        ],
        s,
        rgb(0xfff7db),
    );
}

fn folds(pen: &mut Pen, seat: Rect, s: f32, lit: Option<bool>, lip: bool) {
    for (y, dy) in [(seat.top(), 1.), (seat.bottom(), -1.)] {
        if lip && dy < 0. {
            continue;
        }
        for (x, dx) in [(seat.left(), 1.), (seat.right(), -1.)] {
            fold(pen, point(x, y), dx, dy, s, lit);
        }
    }
}

fn impression(pen: &mut Pen, seat: Rect, s: f32) {
    let ink = 0xa08861;
    metal(pen, seat, 12. * s, rgb(0xfbefd6));
    rim(pen, seat, 12. * s, 1.2 * s, ink);
    let side = (f32::from(seat.size.width) * 0.2).min(31. * s);
    let top = seat.top() + px(17. * s);
    let icon = point(seat.left() + px(side * 0.7), top);
    rim(pen, block(icon, 14., 14., s), 2.2 * s, 1.2 * s, ink);
    for i in -2..=2 {
        let x = seat.right() - px(side * 0.7 + 3. * i as f32 * s);
        metal(pen, block(point(x, top), 1.3, 9., s), 0.6 * s, rgb(ink));
    }
    for x in [seat.left() + px(side), seat.right() - px(side)] {
        pen.lines(
            [[
                point(x, seat.top() + px(30. * s)),
                point(x, seat.bottom() - px(13. * s)),
            ]],
            s,
            rgb(ink),
        );
    }
    let p = |x: f32, y: f32| seat.center() + pos(x, y + 3.) * s;
    for edge in [
        vec![p(0., -18.), p(0., 9.)],
        vec![p(-11., -2.), p(0., 9.), p(11., -2.)],
        vec![p(-18., 9.), p(-18., 18.), p(18., 18.), p(18., 9.)],
    ] {
        path(pen, &edge, 3. * s, rgb(0x79613f));
    }
}

fn lip(pen: &mut Pen, seat: Rect, s: f32) {
    metal(pen, seat.dilate(px(3. * s)), 5. * s, rgb(0x10191b));
    metal(pen, seat, 3. * s, ramp(0xf4f5f1, 0x4b5154));
    let lower = Rect::from_corners(point(seat.left(), seat.center().y), seat.bottom_right());
    metal(pen, lower, 2. * s, ramp(0xa0a5a6, 0x151e24));
    for i in -2..=2 {
        let p = seat.top_right() + pos(-21. + i as f32 * 4., 13.) * s;
        metal(pen, block(p, 1.8, 12., s), s, rgb(0xe7e9e8));
        metal(
            pen,
            block(p - pos(0., 1.) * s, 1.4, 11., s),
            s,
            rgb(0x858d90),
        );
    }
    let lamp = block(seat.origin + pos(22., 12.) * s, 17., 7., s);
    metal(pen, lamp, 2. * s, rgb(0x183631));
    metal(
        pen,
        lamp.inset(px(1.4 * s)),
        1.5 * s,
        ramp(0xc3fff1, 0x32d4b8),
    );
}

fn track(pen: &mut Pen, x: Pixels, top: Pixels, bottom: Pixels, s: f32) {
    let room = Rect::from_corners(point(x - px(3. * s), top), point(x + px(3. * s), bottom));
    metal(pen, room, 3. * s, ramp(0x664720, 0xfffbdf));
    metal(pen, room.inset(px(s)), 2. * s, rgb(0x5c4329));
    metal(pen, room.inset(px(2. * s)), s, rgb(0x3e2f20));
}

#[cfg(not(target_family = "wasm"))]
pub(super) fn pockets(data: CardData<'_>) -> Option<impl IntoElement + use<>> {
    let bays = &data.layout.bays;
    if bays.is_empty() {
        return None;
    }
    let width = data.layout.bounds.size.width;
    let preview = data.still;
    let bays = bays.clone();
    let draw = drawing(data.scale, move |_, s, pen| {
        lining(pen, &bays, width, s, preview);
    });
    Some(draw.absolute().inset_0().size_full())
}

#[cfg(not(target_family = "wasm"))]
fn shine(pen: &mut Pen, room: Rect, s: f32) {
    metal(
        pen,
        room,
        4. * s,
        linear_gradient(
            180.,
            linear_color_stop(rgba(0x5c3c1638), 0.),
            linear_color_stop(rgba(0x5c3c1600), 1.),
        ),
    );
}

pub(super) fn lining(pen: &mut Pen, bays: &[Bay], width: Pixels, s: f32, preview: bool) {
    if let Some(bay) = bays
        .first()
        .filter(|b| b.room.left() < px(RAIL) && b.room.top() > px(60.))
    {
        for x in [px(RAIL), width - px(RAIL)] {
            let top = point(x, px(37.)) * s;
            let bottom = point(x, bay.room.top() - px(9.)) * s;
            path(pen, &[top, bottom + pos(0., s)], 1.5 * s, rgb(0xffffff));
            path(pen, &[top, bottom], 1.5 * s, rgb(0x9aa09f));
        }
    }
    for bay in bays {
        if bay.mount.mode == MountMode::Box {
            continue;
        }
        if !bay.rack || bay.index == 0 {
            let shared = bays
                .iter()
                .filter(|other| bay.rack && other.mount.field == bay.mount.field);
            let room = shared.fold(bay.room, |r, b| r.union(&b.room));
            let room = scaled(room, s);
            metal(pen, room, 8. * s, ramp(0x726246, 0xfffff9));
            metal(pen, room.inset(px(s)), 7. * s, ramp(0xc99f55, 0xd9aa5c));
            let inside = room.inset(px(5. * s));
            metal(pen, inside, 5. * s, ramp(0xf3dfb6, 0xf0dbb2));
            let shine = Rect::from_corners(
                inside.origin,
                point(inside.right(), inside.top() + px(7. * s)),
            );
            self::shine(pen, shine, s);
        }
        let seat = scaled(bay.seat, s);
        if bay.mount.mode == MountMode::Grip {
            if bay.mount.child.is_some() {
                lip(pen, seat, s);
            } else {
                rim(pen, seat, 5. * s, s, 0xa08861);
                let center = seat.center();
                path(
                    pen,
                    &[center - pos(0., 9.) * s, center + pos(0., 6.) * s],
                    2. * s,
                    rgb(0x79613f),
                );
                path(
                    pen,
                    &[
                        center + pos(-6., 0.) * s,
                        center + pos(0., 6.) * s,
                        center + pos(6., 0.) * s,
                    ],
                    2. * s,
                    rgb(0x79613f),
                );
            }
        } else if bay.mount.child.is_none() {
            impression(pen, seat, s);
        } else if !bay.rack {
            let top = seat.top() + px(47. * s);
            let bottom = bay.room.bottom() * s - px(41. * s);
            for x in [
                seat.left() - bay.lanes[0] * s * 0.5,
                seat.right() + bay.lanes[1] * s * 0.5,
            ] {
                track(pen, x, top, bottom, s);
            }
        }
        if preview {
            folds(pen, seat, s, None, bay.mount.mode == MountMode::Grip);
        }
    }
}

fn chevron(pen: &mut Pen, at: Pos, way: Way, s: f32) {
    let points = [pos(-1.9, -4.), pos(2.1, 0.), pos(-1.9, 4.)].map(|p| at + way.place(p) * s);
    path(pen, &points, 2. * s, rgb(0x664318));
    for point in points {
        metal(pen, block(point, 2., 2., s), s, rgb(0x664318));
    }
}

fn head(pen: &mut Pen, at: Pos, way: Way, s: f32, shared: bool, broken: bool) {
    let edge = if broken { RED } else { 0x452c14 };
    if shared {
        arc(pen, at, 13.25 * s, 0., TAU, 3.1 * s, edge);
        arc(pen, at, 13.25 * s, 0., TAU, 2.1 * s, 0xffc367);
        return;
    }
    for (r, color) in [
        (11.4, rgb(edge).into()),
        (10.25, ramp(0xfff3bd, 0xa76426)),
        (8., ramp(0xfff3c3, 0xffc367)),
    ] {
        metal(pen, block(at, r * 2., r * 2., s), r * s, color);
    }
    chevron(pen, at, way, s);
}

fn arm(pen: &mut Pen, from: Pos, to: Pos, s: f32) {
    let line = [[from, to]];
    pen.lines(
        [[from + pos(0., 2.) * s, to + pos(0., 2.) * s]],
        11. * s,
        rgba(0x3c291b55),
    );
    pen.lines(line, 11. * s, rgb(EDGE));
    pen.lines(line, 9. * s, ramp(0xffffd4, 0xaa712d));
    pen.lines(
        line.map(|pair| pair.map(|p| p - pos(0., 3.6) * s)),
        s,
        rgb(0xfff5cb),
    );
}

fn tab(pen: &mut Pen, jaw: &Jaw, hot: bool) {
    let (at, s) = (jaw.tab, jaw.scale);
    let rect = Rect::centered_at(at, size(jaw.width, px(24. * s)));
    pen.shadow(rect, px(4. * s), shadow(s, 1.8, 2.1, 0x3c291b85));
    let edge = if jaw.broken {
        RED
    } else if hot {
        GREEN
    } else {
        0x614323
    };
    metal(pen, rect, 4. * s, rgb(edge));
    metal(
        pen,
        rect.inset(px(0.9 * s)),
        3.2 * s,
        ramp(0xfff7d3, 0xd28e3c),
    );
    rim(
        pen,
        rect.inset(px(1.9 * s)),
        2.5 * s,
        s,
        if hot { MINT } else { 0xfff1c8 },
    );
    for x in [-4., 0., 4.] {
        metal(
            pen,
            block(at + pos(x, -8.) * s, 2., 1., s),
            0.4 * s,
            rgb(0x936632),
        );
    }
    let name = gemma::words::capital(&jaw.clip.name);
    label(pen, name, at, s);
}

#[cfg(not(target_family = "wasm"))]
fn label(pen: &mut Pen, label: String, at: Pos, s: f32) {
    let mut run = pen.window.text_style().to_run(label.len());
    run.font = gpui::font(fonts::TEXT);
    run.font.weight = FontWeight::MEDIUM;
    let text = pen
        .window
        .text_system()
        .shape_line(label.into(), px(11. * s), &[run], None);
    let origin = at - point(text.width * 0.5, text.ascent - px(6. * s));
    pen.text(text, origin, rgb(0x47321a).into());
}

fn dashed(pen: &mut Pen, a: Pos, b: Pos, s: f32, color: u32) {
    let delta = b - a;
    let length = delta.magnitude() as f32;
    if length < 0.1 {
        return;
    }
    let step = delta * (s / length);
    let lines = (0..(length / (5. * s)).ceil() as usize).map(|i| {
        let at = a + step * (i as f32 * 5.);
        [at, at + step * 2.]
    });
    pen.lines(lines, 1.8 * s, rgb(color));
}

struct Slider {
    jaw: Jaw,
    stops: Vec<Pos>,
    lit: bool,
    goal: Option<Pos>,
}

impl Slider {
    fn paint(&self, pen: &mut Pen, seat: Rect) {
        let jaw = &self.jaw;
        let (s, input) = (jaw.scale, jaw.clip.input);
        let edge = if input { seat.left() } else { seat.right() };
        for &at in &self.stops {
            let mut stop = point(jaw.tab.x, at.y);
            if (stop.y - jaw.tab.y).abs() < px(15. * s) {
                stop.y = jaw.tab.y - px(17.5 * s);
            }
            metal(pen, block(stop, 11.5, 4.4, s), s, rgb(EDGE));
            metal(pen, block(stop, 10., 3., s), s, ramp(HIGH, LOW));
            if self.lit {
                for (width, ink) in [(4., 0x136857), (2., MINT)] {
                    arc(pen, at, 16.3 * s, 2.47, TAU - 1.8, width * s, ink);
                }
                if Some(at) == self.goal {
                    metal(pen, block(at, 8., 8., s), 4. * s, rgb(MINT));
                }
            }
        }
        if let Some(target) = jaw.head {
            let at = target.at;
            let straight = target.way == Way::of(input) && (at.x - edge).abs() <= px(42. * s);
            if straight && (at.y - jaw.tab.y).abs() < px(s) {
                arm(pen, jaw.tab, at, s);
            } else if straight && jaw.elbow {
                let turn = point(at.x, jaw.tab.y);
                arm(pen, jaw.tab, turn, s);
                arm(pen, turn, at, s);
                metal(pen, block(turn, 11., 11., s), 5.5 * s, ramp(HIGH, LOW));
                chevron(pen, point(edge, jaw.tab.y), Way::Right, s);
            } else {
                let stub = point(edge, jaw.tab.y);
                let stem = at + target.way.out(19. * s);
                arm(pen, jaw.tab, stub, s);
                arm(pen, stem, at, s);
                if self.lit {
                    let bend = point(edge, stem.y);
                    dashed(pen, stub, bend, s, GREEN);
                    dashed(pen, bend, stem, s, GREEN);
                }
            }
            head(
                pen,
                at,
                if input { target.way.back() } else { target.way },
                s * jaw.cap,
                jaw.shared,
                jaw.broken,
            );
        }
    }
}

struct Front {
    room: Rect,
    seat: Rect,
    s: f32,
    target: Option<bool>,
    lip: bool,
    vacancy: bool,
    rack: bool,
    sliders: Vec<Slider>,
    bridge: Option<(Pos, bool)>,
    grip: bool,
    right: bool,
}

impl Front {
    fn link(&mut self, bay: &Bay, last: &mut Option<(Pos, bool)>) {
        if bay.rack {
            if bay.index > 0 {
                self.bridge = *last;
            }
            *last = if self.vacancy {
                last.map(|(p, _)| (p, true))
            } else {
                self.sliders.iter().find_map(|slider| {
                    let y = slider.jaw.head?.at.y;
                    (!slider.jaw.clip.input)
                        .then_some((point(self.seat.right() + px(8. * self.s), y), false))
                })
            };
        }
    }

    fn paint(&self, pen: &mut Pen) {
        let s = self.s;
        if let Some(ok) = self.target {
            let color = if ok { GREEN } else { RED };
            if self.rack && !self.vacancy && !self.sliders.is_empty() {
                let x = self.room.left();
                let line = [
                    point(x, self.room.top() + px(12. * s)),
                    point(x, self.room.bottom() - px(12. * s)),
                ];
                path(pen, &line, 4. * s, rgb(color));
            } else {
                rim(pen, self.room, 8. * s, 2.5 * s, color);
            }
            if !ok {
                let at = if self.right {
                    self.seat.top_right() + pos(27., 48.) * s
                } else {
                    self.seat.origin + pos(-27., 48.) * s
                };
                arc(pen, at, 10. * s, 0., TAU, 2.5 * s, color);
                path(
                    pen,
                    &[at + pos(-7., 7.) * s, at + pos(7., -7.) * s],
                    2.5 * s,
                    rgb(color),
                );
            }
        }
        if self.vacancy {
            if self.lip || self.rack {
                metal(pen, self.seat, 8. * s, rgb(0xf2e1bf));
                rim(pen, self.seat, 8. * s, s, 0xa08861);
            } else {
                impression(pen, self.seat, s);
            }
        }
        if self.grip && !self.vacancy {
            let at = self.seat.top_right() + pos(-35.5, 20.5) * s;
            metal(pen, block(at, 30., 19., s), 4. * s, ramp(HIGH, LOW));
            for i in -2..=2 {
                metal(
                    pen,
                    block(at + pos(i as f32 * 4., 0.) * s, 1.8, 11., s),
                    s,
                    rgb(EDGE),
                );
            }
        }
        folds(pen, self.seat, s, self.target, self.lip);
        if self.rack {
            let mut bridge = self.bridge;
            for slider in &self.sliders {
                let Some(port) = slider.jaw.head else {
                    continue;
                };
                let at = port.at;
                let input = slider.jaw.clip.input;
                let edge = if input {
                    self.seat.left() - px(8. * s)
                } else {
                    self.seat.right() + px(8. * s)
                };
                let from = if input { bridge.take() } else { None };
                let end = point(edge, at.y);
                arm(pen, end, at, s);
                if let Some((prev, gap)) = from {
                    if gap {
                        dashed(pen, prev, end, s, EDGE);
                    } else {
                        arm(pen, prev, end, s);
                    }
                    let c = (prev + end) * 0.5;
                    metal(pen, block(c, 24., 24., s), 12. * s, rgb(EDGE));
                    metal(pen, block(c, 22., 22., s), 11. * s, ramp(HIGH, 0xfbc568));
                    chevron(pen, c, Way::Right, s * 1.25);
                }
                head(pen, at, Way::Right, s, slider.jaw.shared, slider.jaw.broken);
            }
        } else {
            for slider in &self.sliders {
                slider.paint(pen, self.seat);
            }
            for slider in &self.sliders {
                tab(pen, &slider.jaw, slider.lit);
            }
        }
    }
}

#[cfg(target_family = "wasm")]
pub(super) fn clips(
    pen: &mut Pen,
    bays: &[Bay],
    jaws: impl Fn(&Bay) -> Vec<(Jaw, Vec<Pos>)>,
    group: impl Fn(&str) -> bool,
) {
    let mut last = None;
    for bay in bays {
        if bay.mount.mode == MountMode::Box {
            continue;
        }
        let lip = bay.mount.mode == MountMode::Grip;
        let mut front = Front {
            room: bay.room,
            seat: bay.seat,
            s: bay.scale,
            target: None,
            lip,
            vacancy: false,
            rack: bay.rack,
            sliders: jaws(bay)
                .into_iter()
                .map(|(jaw, stops)| Slider {
                    jaw,
                    stops,
                    lit: false,
                    goal: None,
                })
                .collect(),
            bridge: None,
            grip: !lip && bay.mount.child.as_deref().is_some_and(&group),
            right: false,
        };
        front.link(bay, &mut last);
        front.paint(pen);
    }
}

#[cfg(not(target_family = "wasm"))]
impl Editor {
    fn front(&self, host: &str, bay: &Bay, pose: Pose, hot: Option<&slots::Clip>) -> Front {
        let dock = self
            .dock
            .as_ref()
            .or(self.clamps.landing.as_ref())
            .filter(|d| {
                d.place.host == host
                    && d.place.field == bay.mount.field
                    && (!bay.rack
                        || if self.dock.is_some() {
                            d.gap == bay.index
                        } else {
                            d.place.index == bay.index
                        })
            });
        let time = self.pace.time;
        let child = bay.mount.child.as_ref();
        let closing = child.and_then(|id| self.clamps.closing.get(id));
        let lift = child.and_then(|id| self.afloat.get(id)?.lift);
        let target = dock
            .map(|dock| dock.error.is_none())
            .or_else(|| closing.map(|_| true));
        let mut exchange = None;
        let mut sliders = vec![];
        for mut jaw in self.jaws(host, bay, pose) {
            let lit = hot == Some(&jaw.clip);
            let choices = if !bay.rack && (lit || hot.is_none()) {
                self.alternatives(&jaw)
            } else {
                vec![]
            };
            let choice = self.slide_goal(&jaw, &choices);
            let goal = choice.map(|c| c.at);
            if let Some(at) = goal {
                exchange = Some((at, jaw.head));
            }
            let reach = closing
                .copied()
                .or(lift)
                .map_or(1., |g| slots::ease(g.linear(time)));
            if reach < 1.
                && let Some(head) = &mut jaw.head
            {
                head.at = jaw.tab + (head.at - jaw.tab) * reach;
            }
            if let Some((clip, from, glide)) = &self.clamps.returning
                && *clip == jaw.clip
            {
                let t = slots::ease(glide.linear(time));
                let y = from
                    .y
                    .clamp(pose.bounds(bay.seat).top(), pose.bounds(bay.room).bottom());
                let offset = (y - jaw.tab.y) * (1. - t);
                jaw.tab.y += offset;
                if let Some(head) = &mut jaw.head {
                    head.at.y += offset;
                    head.at += head.way.out(31. * jaw.scale * (1. - t));
                }
            }
            if lit
                && let Some(Drag::Clip(slide)) = &self.drag
                && !slide.armed
            {
                let t = slots::ease(slide.opening.linear(time));
                let out = f32::from(self.pointer.x - slide.press.x)
                    * (if jaw.clip.input { -1. } else { 1. });
                let y = goal
                    .map_or(self.pointer.y, |p| p.y)
                    .clamp(pose.bounds(bay.seat).top(), pose.bounds(bay.room).bottom());
                if t >= 1. {
                    jaw.tab.y = y;
                }
                if slide.head
                    && let Some(head) = &mut jaw.head
                {
                    head.at = self.pointer;
                } else if out >= 24. {
                    jaw.head = None;
                } else if let Some(head) = &mut jaw.head {
                    head.at.y = jaw.tab.y;
                    head.at += head.way.out(31. * jaw.scale * t);
                }
            }
            sliders.push(Slider {
                jaw,
                lit,
                goal,
                stops: choices.iter().map(|c| c.at).collect(),
            });
        }
        if let Some((at, old)) = exchange {
            for slider in &mut sliders {
                if !slider.lit && slider.jaw.head.is_some_and(|h| h.at == at) {
                    slider.jaw.head = old;
                    if let Some(old) = old {
                        slider.jaw.tab.y = old.at.y;
                    }
                }
            }
        }
        let vacancy = child.is_some_and(|id| self.afloat.contains_key(id));
        Front {
            room: pose.bounds(bay.room),
            seat: pose.bounds(bay.seat),
            s: pose.scale * bay.scale,
            target,
            lip: bay.mount.mode == MountMode::Grip,
            vacancy,
            rack: bay.rack,
            sliders,
            bridge: None,
            right: dock.is_some_and(|d| {
                d.error
                    .as_ref()
                    .is_some_and(|reason| reason.contains(" output "))
            }),
            grip: bay.mount.mode != MountMode::Grip
                && child.is_some_and(|id| self.worker.snapshot.graph.group(id).is_some()),
        }
    }

    pub(super) fn clips(
        &self,
        plan: &Plan,
        viewport: Rect,
        floating: bool,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let mut fronts = vec![];
        let hot = self.clamps.hot.as_ref();
        for card in &plan.cards {
            let host = &self.order[card.card];
            let Some(layout) = self.shown(host) else {
                continue;
            };
            if layout.bays.is_empty()
                || !self.canvas.awaits(host)
                || self.floats(host) != floating
                || !self.seat(card.extent).intersects(&viewport)
            {
                continue;
            }
            let pose = self.screen_pose(host)?;
            let uncovered = self.canvas.uncovered(host);
            let mut last = None;
            for bay in &layout.bays {
                if bay.mount.mode == MountMode::Box || bay.room.bottom() * pose.scale > uncovered {
                    continue;
                }
                let mut front = self.front(host, bay, pose, hot);
                front.link(bay, &mut last);
                fronts.push((host.clone(), front));
            }
        }
        if fronts.is_empty() {
            return None;
        }
        let editor = cx.weak_entity();
        let paint = move |bounds: Rect, (), window: &mut Window, cx: &mut gpui::App| {
            let _ = editor.read_with(cx, |editor, _| {
                fronts.retain(|(host, _)| editor.canvas.ready(host));
            });
            let sheet = marks::Sheet::drawn(window, |pen| {
                fronts.iter().for_each(|(_, front)| front.paint(pen));
            });
            sheet.paint_once(bounds.origin, marks::Pose::STILL, window, cx);
        };
        let clips = canvas(|_, _, _| (), paint);
        Some(clips.absolute().inset_0().size_full().into_any_element())
    }
}
