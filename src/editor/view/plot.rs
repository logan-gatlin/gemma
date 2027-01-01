use super::{
    cards::Wire,
    marks::{Pose, Sheet},
    palette::CHALK,
    print::Print,
    shift::faded,
    *,
};
use crate::{
    editor::layout::{self, PRINT, ellipsize},
    fonts,
};
use gpui::{App, ContentMask, Hsla, Task};
use std::time::{Duration, Instant};

const SWEEP: f32 = 0.3;
const STROKE: f32 = 0.2;
const WAVE: f32 = 0.18;
const CHANGE: Duration = Duration::from_millis(220);
const AROUND: f32 = 40.;
const REST: Duration = Duration::from_millis(2500);
const SLOW: f32 = 1.8;
const LAP: f32 = SLOW * (SWEEP + STROKE * 1.3);
const SLOWEST: f32 = 0.034;
const DRAWN: f32 = 1e3;
const EARLY: f32 = -1e3;
const RINGED: f32 = 0.3;
const FIRST: f32 = 0.06;

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) enum Ink {
    #[default]
    Dry,
    Line,
    Wet(Instant),
}

impl Ink {
    pub fn part(self, now: Instant) -> f32 {
        match self {
            Self::Dry => 1.,
            Self::Line => 0.,
            Self::Wet(since) => {
                let passed = now.saturating_duration_since(since);
                ease(passed.div_duration_f32(CHANGE))
            }
        }
    }

    fn dries(self, now: Instant) -> Self {
        match self {
            Self::Wet(since) if now >= since + CHANGE => Self::Dry,
            ink => ink,
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
pub(in crate::editor) enum Cover {
    #[default]
    Off,
    Shut,
    Falls,
}

#[derive(Default)]
pub(in crate::editor) struct Plot {
    pub cover: Cover,
    sheet: Option<Bounds<Pixels>>,
    wave: Option<Instant>,
    origin: Pos,
    time: f32,
    last: Option<Instant>,
    works: bool,
    lap: Option<f32>,
    wakes: Option<Task<()>>,
    pub(super) left: HashMap<String, Draft>,
    outlines: Vec<Outline>,
    threads: Vec<Thread>,
}

struct Name {
    text: String,
    room: gpui::Size<Pixels>,
    print: Rc<Print>,
}

#[derive(Default)]
pub(super) struct Draft {
    pub late: bool,
    pub ink: Ink,
    pub pen: f32,
    pub edge: Pixels,
    size: gpui::Size<Pixels>,
    sockets: Vec<Pos>,
    name: Option<Name>,
    named: Option<(Rc<Print>, Pos)>,
}

struct Outline {
    bounds: Bounds<Pixels>,
    name: Option<(Rc<Print>, Pos)>,
    sockets: Vec<Pos>,
    scale: f32,
    pen: f32,
    edge: Option<(Pixels, bool)>,
    marked: bool,
    seed: u32,
}

struct Thread {
    key: [Endpoint; 2],
    print: Rc<Print>,
    corner: Pos,
    scale: f32,
    ends: [f32; 2],
    room: Bounds<Pixels>,
    pens: [f32; 2],
    fade: f32,
}

#[derive(Clone, Default)]
pub(in crate::editor) struct Line(Option<(Rc<WirePath>, Rc<Print>)>);

fn ease(at: f32) -> f32 {
    let left = 1. - at.clamp(0., 1.);
    1. - left * left
}

pub(super) fn sweep(at: Pos, sheet: Bounds<Pixels>) -> f32 {
    let part = |at: Pixels, from: Pixels, whole: Pixels| {
        (f32::from(at - from) / f32::from(whole).max(1.)).clamp(0., 1.)
    };
    let x = part(at.x, sheet.left(), sheet.size.width);
    let y = part(at.y, sheet.top(), sheet.size.height);
    0.35 * x + 0.65 * y
}

fn chance(seed: u32, turn: u32) -> f32 {
    let mut h = seed ^ turn.wrapping_mul(0x9e37_79b1);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    (h ^ (h >> 15)) as f32 / u32::MAX as f32
}

fn seed(id: &str) -> u32 {
    let mix = |h: u32, b: u8| (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
    id.bytes().fold(0x811c_9dc5, mix)
}

fn chalk(alpha: f32) -> Hsla {
    Hsla::from(rgb(CHALK)).opacity(alpha)
}

impl Plot {
    pub fn open(&mut self) {
        *self = Self {
            cover: self.cover,
            ..Self::default()
        };
    }

    fn begins(&self) -> bool {
        self.sheet.is_none() && self.shown()
    }

    fn begin(&mut self, sheet: Bounds<Pixels>, drawn: bool) {
        self.sheet = Some(sheet);
        let whole = drawn || !motion::enabled();
        self.time = if whole { DRAWN } else { 0. };
        self.last = None;
    }

    fn shown(&self) -> bool {
        self.cover != Cover::Shut
    }

    fn live(&self) -> bool {
        self.cover == Cover::Off
    }

    fn shows(&self) -> bool {
        !self.outlines.is_empty()
    }

    fn clear(&mut self, works: bool) {
        self.works = works && motion::enabled();
        if !self.works {
            (self.lap, self.wakes) = (None, None);
        }
        self.outlines.clear();
    }

    fn moves(&self) -> bool {
        self.shows() && (self.lap.is_some() || self.time < SWEEP + STROKE)
    }

    pub(super) fn rest(&mut self, cx: &mut Context<Editor>) {
        if !self.works || !self.shows() || self.moves() || self.wakes.is_some() {
            return;
        }
        self.wakes = Some(cx.spawn(async move |editor, cx| {
            cx.background_executor().timer(REST).await;
            let _ = editor.update(cx, |editor, cx| {
                let plot = &mut editor.canvas.plot;
                (plot.lap, plot.wakes) = (Some(0.), None);
                editor.redraw(cx);
            });
        }));
    }

    fn ink(&mut self, now: Instant, pen: f32) -> Ink {
        if self.time < FIRST || !motion::enabled() {
            return Ink::Dry;
        }
        let wave = *self.wave.get_or_insert(now);
        let turn = WAVE * (pen / SWEEP).clamp(0., 1.);
        Ink::Wet(now.max(wave + Duration::from_secs_f32(turn)))
    }

    fn pen(&self, at: Pos) -> f32 {
        SWEEP * sweep(at, self.sheet.unwrap_or_default())
    }

    fn heads(&self, pen: f32) -> [f32; 2] {
        let first = (self.time - pen) / STROKE;
        let again = |lap| (lap - pen.max(0.) * SLOW) / (STROKE * SLOW);
        [first, self.lap.map_or(first, again)]
    }

    fn paint(&mut self, window: &mut Window, cx: &mut App) {
        let now = Instant::now();
        let last = self.last.replace(now);
        let passed = last.map_or(0., |last| (now - last).as_secs_f32());
        let passed = passed.min(SLOWEST);
        self.time += passed;
        self.lap = self.lap.map(|lap| lap + passed).filter(|lap| *lap < LAP);
        for thread in &self.threads {
            let heads = thread.pens.map(|pen| self.heads(pen));
            thread.paint(heads, self.origin, window, cx);
        }
        for outline in &self.outlines {
            outline.paint(self.heads(outline.pen), self.origin, window, cx);
        }
    }
}

impl Thread {
    fn paint(&self, [from, to]: [[f32; 2]; 2], origin: Pos, window: &mut Window, cx: &mut App) {
        let along = |turn: usize| {
            let start = from[turn] - 0.5;
            let span = (from[turn] - to[turn]).max(0.) + 0.8;
            start / span
        };
        let [drawn, head] = [ease(along(0)), along(1)];
        let pose = Pose {
            scale: self.scale,
            finest: self.scale,
            ..Pose::STILL
        };
        let [a, b] = self.ends;
        let at = |part: f32| a + (b - a) * part;
        let room = self.room.dilate(px(2.)) + origin;
        let mut show = |from: f32, to: f32, alpha: f32, window: &mut Window| {
            let whole = a == b;
            let [left, right] = [from.min(to), from.max(to)].map(|x| origin.x + px(x));
            let mut mask = room;
            if !whole {
                mask.origin.x = left;
                mask.size.width = right - left;
            }
            let mask = ContentMask { bounds: mask };
            window.with_content_mask(Some(mask), |window| {
                faded(alpha, window, |window| {
                    self.print.paint(origin + self.corner, pose, window, cx);
                });
            });
        };
        let side = if b < a { 2. } else { -2. };
        if drawn > 0. {
            let end = if drawn >= 1. { b - side } else { at(drawn) };
            show(a + side, end, 0.62 * self.fade, window);
        }
        if head > 0. && head < 1.25 {
            let reach = [at((head - 0.25).max(0.)), at(head.min(1.))];
            show(reach[0], reach[1], 0.9 * self.fade, window);
        }
    }
}

impl Outline {
    fn paint(&self, heads: [f32; 2], origin: Pos, window: &mut Window, cx: &mut App) {
        if heads[0] <= 0. {
            return;
        }
        let whole = self.bounds + origin;
        let Some((edge, lead)) = self.edge else {
            return self.draw(heads, origin, window, cx);
        };
        let around = px(AROUND);
        let front = whole.top() + edge;
        let below = Bounds::from_corners(
            point(whole.left() - around, front),
            point(whole.right() + around, whole.bottom() + around),
        );
        if !below.is_empty() {
            let below = ContentMask { bounds: below };
            window.with_content_mask(Some(below), |window| {
                self.draw(heads, origin, window, cx);
            });
        }
        if !lead || front <= whole.top() || front >= whole.bottom() {
            return;
        }
        let glow = px(44. * self.scale).min(front - whole.top());
        let lit = Bounds::new(
            point(whole.left(), front - glow),
            gpui::size(whole.size.width, glow),
        );
        let [clear, light] = [0., 0.55].map(chalk);
        window.paint_quad(fill(
            lit,
            gpui::linear_gradient(
                180.,
                gpui::linear_color_stop(clear, 0.),
                gpui::linear_color_stop(light, 1.),
            ),
        ));
        let line = gpui::size(whole.size.width, px(1.5));
        let line = Bounds::new(point(whole.left(), front), line);
        window.paint_quad(fill(line, chalk(1.)));
    }

    fn draw(&self, [first, head]: [f32; 2], origin: Pos, window: &mut Window, cx: &mut App) {
        let whole = self.bounds + origin;
        let pixel = 1. / window.scale_factor();
        let bold = if self.marked { 2. } else { 1. };
        let width = (1.5 * self.scale).clamp(pixel, 1.5) * bold;
        let side = f32::from(whole.size.width.min(whole.size.height));
        let past = (9. * self.scale).clamp(1., 7.).min(side * 0.25);
        let round = |v: Pixels| px((f32::from(v) / pixel).round() * pixel);
        let [left, right, top, bottom] =
            [whole.left(), whole.right(), whole.top(), whole.bottom()].map(round);
        let wash = gpui::Hsla::from(rgb(0x143f6d)).opacity(0.72 * ease(first));
        window.paint_quad(fill(
            Bounds::from_corners(point(left, top), point(right, bottom)),
            wash,
        ));
        let strokes = [
            (true, left, right, top, 0., 0.5),
            (false, top, bottom, left, 0.12, 0.58),
            (true, left, right, bottom, 0.42, 0.88),
            (false, top, bottom, right, 0.5, 1.),
        ];
        for (turn, (flat, from, to, across, begins, ends)) in (0..).zip(strokes) {
            let [before, after, press] = [0, 1, 2].map(|i| chance(self.seed, turn * 3 + i));
            let start = f32::from(from) - past * (0.35 + 0.65 * before);
            let end = f32::from(to) + past * (0.35 + 0.65 * after);
            let length = end - start;
            let part = |at: f32| (at - begins) / (ends - begins);
            let mut stroke = |from: f32, to: f32, alpha: f32| {
                let (from, to) = (px(start + length * from), px(start + length * to));
                let half = px(width * 0.5);
                let bounds = if flat {
                    Bounds::from_corners(point(from, across - half), point(to, across + half))
                } else {
                    Bounds::from_corners(point(across - half, from), point(across + half, to))
                };
                window.paint_quad(fill(bounds, chalk(alpha)));
            };
            let drawn = ease(part(first));
            if drawn > 0. {
                stroke(0., drawn, (0.62 + 0.2 * press) * bold);
            }
            let tip = ease(part(head));
            if tip > 0. && part(head) < 1.3 {
                let tail = ease(part(head) - 0.3);
                stroke(tail, tip, 1.);
            }
        }
        let inked = ((first - 0.7) * 2.5).clamp(0., 1.);
        if inked > 0. {
            let size = px(13. * self.scale);
            for socket in &self.sockets {
                let room = Bounds::centered_at(*socket + origin, gpui::size(size, size));
                let ring = gpui::quad(
                    room,
                    size * 0.5,
                    rgb(0x143f6d),
                    px(width),
                    chalk(0.8),
                    gpui::BorderStyle::Solid,
                );
                window.with_element_opacity(Some(inked), |window| window.paint_quad(ring));
            }
        }
        let Some((name, at)) = &self.name else {
            return;
        };
        let written = (first - 0.3) * 1.3;
        if written <= 0. {
            return;
        }
        let mut mask = whole;
        mask.size.width *= written.min(1.);
        let fade = PRINT.opacity(self.scale);
        let pose = Pose {
            scale: self.scale,
            finest: self.scale,
            ..Pose::STILL
        };
        window.with_content_mask(Some(ContentMask { bounds: mask }), |window| {
            faded(fade, window, |window| {
                name.paint(origin + *at, pose, window, cx);
            });
        });
    }
}

impl Draft {
    pub fn dry(&self) -> bool {
        self.ink == Ink::Dry && !self.late
    }

    pub fn clip(&self, room: Bounds<Pixels>) -> Option<Bounds<Pixels>> {
        let Ink::Wet(_) = self.ink else {
            return None;
        };
        let around = point(px(AROUND), px(AROUND));
        Some(Bounds::from_corners(
            room.origin - around,
            point(room.right() + around.x, room.top() + self.edge),
        ))
    }

    pub fn uncovered(&self) -> Pixels {
        match self.ink {
            Ink::Dry => Pixels::MAX,
            Ink::Line => Pixels::MIN,
            Ink::Wet(_) => self.edge,
        }
    }

    fn grow(&mut self, room: gpui::Size<Pixels>, step: f32) -> bool {
        let part = 1. - (-25. * step).exp();
        let near = |from: Pixels, to: Pixels| {
            let left = to - from;
            if left.abs() < px(0.5) {
                to
            } else {
                from + left * part
            }
        };
        self.size.width = near(self.size.width, room.width);
        self.size.height = near(self.size.height, room.height);
        self.size != room
    }
}

impl Editor {
    pub(super) fn plot_cards<'a>(
        &self,
        plot: &mut Plot,
        opening: bool,
        mut cards: Vec<(&'a str, Bounds<Pixels>, f32, bool, &'a mut Draft)>,
        viewport: Bounds<Pixels>,
        window: &mut Window,
    ) -> bool {
        let (now, step) = (self.pace.time, self.pace.step.as_secs_f32());
        let begins = self.worker.starting() || self.worker.waiting();
        let works = begins || !self.worker.placeholders();
        plot.clear(opening && works);
        if !opening && cards.iter().all(|(.., draft)| draft.dry()) {
            return false;
        }
        let begins = opening && plot.begins() && !cards.is_empty();
        if begins {
            let seen = cards
                .iter()
                .filter(|(_, room, ..)| room.intersects(&viewport));
            let sheet = seen.clone().map(|(_, room, ..)| *room);
            let sheet = sheet.reduce(|a, b| a.union(&b)).unwrap_or(viewport);
            let whole = seen.into_iter().all(|(_, _, _, stood, _)| *stood);
            plot.begin(sheet, whole);
            for (_, room, _, stood, draft) in &mut cards {
                if !whole || !*stood {
                    draft.ink = Ink::Line;
                    draft.pen = plot.pen(room.origin);
                    draft.size = room.size;
                }
            }
        }
        let lines = cards.iter().filter(|(.., draft)| draft.ink == Ink::Line);
        let lines: HashSet<_> = lines.map(|(id, ..)| *id).collect();
        for (id, room, _, stood, draft) in &mut cards {
            let mut hosts = self.worker.snapshot.ancestors(id);
            let late = std::mem::take(&mut draft.late) || opening;
            let late = late || hosts.any(|host| lines.contains(host));
            if draft.ink == Ink::Dry && late && !*stood && plot.shown() {
                draft.ink = Ink::Line;
                draft.pen = EARLY;
                draft.size = room.size;
            }
        }
        let wet = cards.iter().filter(|(.., draft)| draft.ink != Ink::Dry);
        let wet = wet.map(|(id, room, _, stood, draft)| (*id, (*room, *stood, draft.pen)));
        let wet: HashMap<_, _> = wet.collect();
        let host = |id: &'a str| {
            let hosts = self.worker.snapshot.ancestors(id);
            hosts.filter(|id| wet.contains_key(id)).last().unwrap_or(id)
        };
        let waits = wet.iter().filter(|(_, (_, stood, _))| !stood);
        let waits: HashSet<_> = waits.map(|(id, _)| host(id).to_owned()).collect();
        let mut moves = false;
        for (id, room, scale, _, draft) in cards {
            if draft.ink == Ink::Dry {
                continue;
            }
            let lead = host(id);
            let (around, _, pen) = wet[lead];
            draft.pen = draft.pen.min(pen);
            draft.ink = match draft.ink {
                Ink::Line if plot.live() && !waits.contains(lead) => plot.ink(now, pen),
                ink => ink.dries(now),
            };
            if draft.ink == Ink::Dry {
                moves = true;
                continue;
            }
            let layout = self.shown(id);
            let sure = layout.is_some_and(|layout| !layout.needs_measurement());
            if plot.time <= draft.pen {
                draft.size = room.size;
                if !sure {
                    draft.pen = plot.time;
                }
            }
            if let Some(layout) = layout.filter(|_| sure || draft.sockets.is_empty()) {
                let sides = [true, false].into_iter().flat_map(|input| {
                    let ports = &layout.ports;
                    let count = if input { &ports.inputs } else { &ports.outputs }.len();
                    (0..count).filter_map(move |index| Some(ports.seat(input, index)?.at))
                });
                draft.sockets = sides.collect();
                let written = PRINT.opacity(scale) > 0.;
                let name = written.then(|| self.name_print(id, layout, &mut draft.name, window));
                draft.named = name.flatten();
            }
            moves |= sure && draft.grow(room.size, step);
            let beyond = px(AROUND);
            let tall = around.size.height + beyond * 2.;
            let front = around.top() - beyond + tall * draft.ink.part(now);
            draft.edge = front - room.top();
            let wet = matches!(draft.ink, Ink::Wet(_));
            moves |= wet;
            let at = |at: Pos| room.origin + at * scale;
            let drawn = Bounds::new(room.origin, draft.size);
            let sockets = draft.sockets.iter().map(|seat| at(*seat));
            let sockets = sockets.filter(|at| scale > RINGED && drawn.contains(at));
            plot.outlines.push(Outline {
                bounds: drawn,
                name: draft
                    .named
                    .as_ref()
                    .map(|(name, seat)| (name.clone(), at(*seat))),
                sockets: sockets.collect(),
                scale,
                pen: draft.pen,
                edge: wet.then_some((draft.edge, lead == id)),
                marked: self.selected.contains(id),
                seed: seed(id),
            });
        }
        moves || plot.moves()
    }

    fn name_room(&self, id: &str, layout: &layout::CardLayout) -> Option<Bounds<Pixels>> {
        if layout.own || self.worker.snapshot.graph.group(id).is_some() {
            return layout.named.or((!layout.own).then_some(layout.header));
        }
        let left = layout.inner(true);
        let right = layout.bounds.right() - layout.inner(false);
        let corners = [(left, px(9.)), (right, layout.header.bottom())];
        let [from, to] = corners.map(|(x, y)| point(x, y));
        Some(Bounds::from_corners(from, to))
    }

    fn name_print(
        &self,
        id: &str,
        layout: &layout::CardLayout,
        kept: &mut Option<Name>,
        window: &mut Window,
    ) -> Option<(Rc<Print>, Pos)> {
        let room = self.name_room(id, layout)?;
        let group = self.worker.snapshot.graph.group(id);
        let text = group.map_or(layout.title.as_str(), |group| &group.name);
        let same = |name: &&Name| name.text == text && name.room == room.size;
        if let Some(name) = kept.as_ref().filter(same) {
            return Some((name.print.clone(), room.origin));
        }
        let (family, size) = match group {
            Some(_) => (fonts::SLAB, 22.),
            None => (fonts::TITLE, 16.),
        };
        let mut style = window.text_style();
        style.font_family = family.into();
        style.font_weight = gpui::FontWeight::BOLD;
        let font = style.font();
        let width = |text: &str| self.typography.line(text, size, font.clone());
        let long = width(text) > room.size.width;
        let short = long.then(|| ellipsize(text, room.size.width, width));
        let short = gpui::SharedString::from(short.unwrap_or_else(|| text.to_owned()));
        let run = style.to_run(short.len());
        let system = window.text_system().clone();
        let line = system.shape_line(short, px(size), &[run], None);
        let space = room.size - gpui::size(line.width, line.ascent + line.descent);
        let left = if group.is_some() { 0.5 } else { 0. };
        let at = point(space.width * left, space.height * 0.5);
        let sheet = Sheet::drawn(window, |pen| pen.text(line, at, chalk(0.95)));
        let print = Rc::new(Print::of(sheet));
        *kept = Some(Name {
            text: text.to_owned(),
            room: room.size,
            print: print.clone(),
        });
        Some((print, room.origin))
    }

    pub(super) fn plot_wires(&mut self, wires: &[Rc<Wire>], window: &mut Window) {
        let mut old = std::mem::take(&mut self.canvas.plot.threads);
        if !self.canvas.plot.shows() {
            return;
        }
        let pan = super::cards::whole(self.camera.pan, window);
        let (now, time) = (self.pace.time, self.canvas.plot.time);
        let mut threads = vec![];
        for wire in wires.iter().filter(|wire| wire.seen.get()) {
            let fade = 1. - self.canvas.inked(&wire.ends, now);
            let course = &wire.course;
            let path = &course.first;
            let scale = course.scale / path.scale;
            let corner = pan + course.corner();
            let end = |at: Option<&lyon_geom::Point<f32>>| {
                at.map_or(corner, |at| corner + pos(at.x, at.y) * scale)
            };
            let ends = [end(path.points.first()), end(path.points.last())];
            let pens = [0, 1].map(|end| {
                let own = self.canvas.pen(&wire.ends[end].node);
                own.unwrap_or_else(|| self.canvas.plot.pen(ends[end]))
            });
            if fade <= 0. || time < pens[0] {
                continue;
            }
            let sure = |end: &Endpoint| {
                let layout = self.shown(&end.node);
                layout.is_some_and(|layout| !layout.needs_measurement())
            };
            if !wire.ends.iter().all(sure) {
                let known = old.iter().position(|thread| thread.key == *wire.ends);
                threads.extend(known.map(|known| old.swap_remove(known)));
                continue;
            }
            let mut kept = course.line.borrow_mut();
            let same = |line: &&(Rc<WirePath>, Rc<Print>)| Rc::ptr_eq(&line.0, path);
            let known = kept.0.as_ref().filter(same);
            let print = known.map(|(_, print)| print.clone()).unwrap_or_else(|| {
                let sheet = Sheet::drawn(window, |pen| {
                    let pairs = path.points.windows(2);
                    let lines = pairs.map(|pair| [pair[0].into(), pair[1].into()]);
                    pen.lines(lines, 1.25 / scale, chalk(1.));
                });
                Rc::new(Print::of(sheet))
            });
            kept.0 = Some((path.clone(), print.clone()));
            let reach = print.sheet.reach();
            threads.push(Thread {
                key: (*wire.ends).clone(),
                corner,
                scale,
                ends: ends.map(|at| at.x.into()),
                room: Bounds::new(reach.origin * scale, reach.size.map(|v| v * scale)) + corner,
                pens,
                fade,
                print,
            });
        }
        self.canvas.plot.threads = threads;
    }

    pub(super) fn plotted_around(
        &mut self,
        group: &str,
        wires: &[Rc<Wire>],
        window: &mut Window,
    ) -> impl IntoElement + use<> {
        let plan = self.plan();
        let scale = self.camera.scale();
        let outlines = plan.cards.iter().filter_map(|card| {
            let id = self.order[card.card].as_str();
            let draft = self.canvas.plot.left.get(id).filter(|_| id != group)?;
            let bounds = self.seat(card.extent);
            let at = |at: Pos| bounds.origin + at * scale;
            let named = draft.named.as_ref();
            Some(Outline {
                bounds,
                name: named.map(|(name, seat)| (name.clone(), at(*seat))),
                sockets: draft.sockets.iter().map(|seat| at(*seat)).collect(),
                scale,
                pen: draft.pen,
                edge: None,
                marked: false,
                seed: seed(id),
            })
        });
        let plot = Plot {
            time: DRAWN,
            outlines: outlines.collect(),
            ..Plot::default()
        };
        let own = std::mem::replace(&mut self.canvas.plot, plot);
        self.plot_wires(wires, window);
        let mut plot = std::mem::replace(&mut self.canvas.plot, own);
        let paint = move |bounds: Bounds<Pixels>, (), window: &mut Window, cx: &mut App| {
            plot.origin = bounds.origin;
            plot.paint(window, cx);
        };
        canvas(|_, _, _| (), paint).absolute().size_full()
    }

    pub(in crate::editor) fn plotted(
        editor: gpui::WeakEntity<Self>,
        film: bool,
    ) -> impl IntoElement {
        let paint = move |bounds: Bounds<Pixels>, (), window: &mut Window, cx: &mut App| {
            let take = |editor: &mut Self, _: &mut Context<Self>| {
                let plot = &mut editor.canvas.plot;
                if !film {
                    plot.origin = bounds.origin;
                }
                (film != plot.live()).then(|| std::mem::take(plot))
            };
            let Some(mut plot) = editor.update(cx, take).ok().flatten() else {
                return;
            };
            let corner = point(bounds.left(), bounds.top() + px(BAR));
            let sheet = Bounds::from_corners(corner, bounds.bottom_right());
            window.with_content_mask(Some(ContentMask { bounds: sheet }), |window| {
                plot.paint(window, cx);
            });
            let _ = editor.update(cx, |editor, _| editor.canvas.plot = plot);
        };
        canvas(|_, _, _| (), paint).absolute().size_full()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wave_passes_every_card_and_leaves_none_half_drawn() {
        let begun = Instant::now();
        let mut plot = Plot {
            time: FIRST,
            ..Plot::default()
        };
        let [first, last] = [0., SWEEP].map(|pen| plot.ink(begun, pen));
        let during = begun + CHANGE / 2;
        assert!(first.part(during) > last.part(during));
        let over = begun + CHANGE + Duration::from_secs_f32(WAVE);
        let late = plot.ink(over, 0.);
        assert!([first, last].iter().all(|ink| ink.dries(over) == Ink::Dry));
        assert!(late.dries(over) != Ink::Dry && late.dries(over + CHANGE) == Ink::Dry);
    }
}
