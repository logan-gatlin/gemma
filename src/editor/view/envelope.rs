mod folded;

use super::{
    lettering::Word,
    palette::{CREAM, INK, INSIDE, SKY, YELLOW, blend},
    *,
};
use crate::editor::{
    display::Line,
    layout::ENVELOPE as W,
    ports::{Berth, Way},
    surface::{Command, Primitive},
};
use gemma::NodeGroup;
use gpui::Hsla;
use std::f32::consts::TAU;
use svgtypes::SimplePathSegment as Segment;

const BLUE: u32 = 0x153a5c;
const VERMILION: u32 = 0xe04424;
const CREAM_TOP: u32 = 0xfff5de;

#[derive(Clone, Copy)]
struct Plane {
    origin: Pos,
    scale: f32,
    angle: f32,
}

impl Plane {
    fn at(self, x: f32, y: f32) -> Pos {
        let (sin, cos) = self.angle.sin_cos();
        self.origin + pos(x * cos - y * sin, x * sin + y * cos) * self.scale
    }

    fn child(self, x: f32, y: f32, scale: f32, angle: f32) -> Self {
        Self {
            origin: self.at(x, y),
            scale: self.scale * scale,
            angle: self.angle + angle,
        }
    }

    fn edge(self, points: &[[f32; 2]]) -> Vec<Pos> {
        points.iter().map(|&[x, y]| self.at(x, y)).collect()
    }

    fn cut(self, pen: &mut Pen, points: &[[f32; 2]], color: u32) {
        pen.polygon(self.edge(points), rgb(color));
    }

    fn line(
        self,
        pen: &mut Pen,
        points: &[[f32; 2]],
        width: f32,
        color: impl Into<gpui::Background>,
    ) {
        let edge = self.edge(points);
        pen.lines(
            edge.windows(2).map(|pair| [pair[0], pair[1]]),
            width * self.scale,
            color,
        );
    }

    fn dot(self, pen: &mut Pen, x: f32, y: f32, r: f32, color: u32) {
        let radius = px(self.scale * r);
        let room = Bounds::centered_at(self.at(x, y), size(radius * 2., radius * 2.));
        pen.quad(fill(room, rgb(color)).corner_radii(radius));
    }

    fn letter(self, pen: &mut Pen, text: &str, y: f32, room: f32, large: bool) {
        let weight = if large { fonts::NAME } else { fonts::LABEL };
        let word = Word::of(text, weight, pen.window);
        let size = if large { 33_f32 } else { 13.5 }.min(room / word.reach.max(0.001));
        let x = if large {
            (W - word.width * size) * 0.5
        } else {
            12.
        };
        word.stamp(pen, self.at(x, y), size * self.scale, self.angle, INK);
    }

    fn rim(self, pen: &mut Pen, points: &[[f32; 2]], color: Hsla) {
        let outline = marks::Outline::Polygon(self.edge(points));
        pen.shape(
            Pos::default(),
            marks::Shape {
                outline,
                stroke: Some(gpui::StrokeOptions {
                    line_join: gpui::LineJoin::Round,
                    ..marks::stroke((10. * self.scale).max(5.))
                }),
                nonzero: true,
                color: color.into(),
            },
        );
    }
}

pub(super) fn shutter(center: Pos, scale: f32, shut: f32, pen: &mut Pen) {
    let plane = Plane {
        origin: center,
        scale,
        angle: 0.,
    };
    let half = (1. - shut).clamp(0., 1.).acos();
    for side in [-1., 1.] {
        let edge = (0..=16).map(|i| {
            let t = half * (i as f32 / 8. - 1.);
            plane.at(8.8 * t.sin(), side * 8.8 * t.cos())
        });
        pen.polygon(edge, rgb(VERMILION));
    }
    let wide = 6.5 * shut;
    plane.line(pen, &[[-wide, 0.], [wide, 0.]], 2.4, rgb(CREAM));
}

pub(super) fn tag(
    center: Pos,
    way: Way,
    scale: f32,
    stripe: Option<u32>,
    lit: bool,
    plus: bool,
    pen: &mut Pen,
) {
    let plane = Plane {
        origin: center,
        scale,
        angle: way.angle(),
    };
    let outer = PORT_INSET;
    let paper = if lit { 0xfffeeb } else { CREAM };
    plane.cut(
        pen,
        &[
            [-15., -3.],
            [-5., -13.],
            [outer, -13.],
            [outer, 13.],
            [-5., 13.],
            [-15., 3.],
        ],
        paper,
    );
    plane.cut(
        pen,
        &[
            [outer - 5., -13.],
            [outer, -13.],
            [outer, 13.],
            [outer - 5., 13.],
        ],
        stripe.unwrap_or(palette::FADED),
    );
    plane.cut(
        pen,
        &[
            [0., -0.55],
            [outer - 6., -0.55],
            [outer, -3.],
            [outer, 3.],
            [outer - 6., 0.55],
            [0., 0.55],
        ],
        INSIDE,
    );
    plane.dot(
        pen,
        0.,
        0.,
        if lit { 10. } else { 8.6 },
        if lit { palette::GLOW } else { INSIDE },
    );
    if plus {
        plane.dot(pen, 0., 0., 8.5, paper);
        plane.line(pen, &[[-5., 0.], [5., 0.]], 1.8, rgb(BLUE));
        plane.line(pen, &[[0., -5.], [0., 5.]], 1.8, rgb(BLUE));
    }
}

#[derive(Clone)]
struct Slip {
    name: String,
    accent: u32,
    result: Option<Line>,
    icon: Option<Arc<gpui::RenderImage>>,
    nested: Option<Box<Envelope>>,
}

#[derive(Clone)]
#[cfg_attr(test, derive(Default))]
pub(in crate::editor) struct Envelope {
    pub(super) comparing: bool,
    paper: u32,
    height: f32,
    name: String,
    count: usize,
    slips: Vec<Slip>,
    full: bool,
}

impl Editor {
    pub(in crate::editor) fn envelope(&self, group: &NodeGroup) -> Envelope {
        self.fill_envelope(group, 0, false)
    }

    pub(super) fn fill_envelope(&self, group: &NodeGroup, depth: usize, still: bool) -> Envelope {
        let snapshot = &self.worker.snapshot;
        let mut slips = vec![];
        if depth < 2 {
            for end in snapshot.routes.slips(&group.id) {
                let nested = snapshot.graph.group(&end.node);
                let node = snapshot.node(&end.node);
                let name = match (nested, node) {
                    (Some(inner), _) => inner.name.clone(),
                    (_, Some(node)) => self.worker.title(snapshot, node).to_owned(),
                    _ => continue,
                };
                let kind = self.node_definition(&end.node);
                let accent = kind.map_or(BLUE, |kind| kind.metadata.accent);
                let result = self.worker.previews.displays.get(&end.node).and_then(|d| {
                    let key = &end.port;
                    d.lines
                        .iter()
                        .find(|line| {
                            line.port.starts_with(['=', '>'])
                                && (key.is_empty() || &line.port[1..] == key)
                        })
                        .cloned()
                });
                let nested =
                    nested.map(|group| Box::new(self.fill_envelope(group, depth + 1, still)));
                let icon = kind
                    .filter(|_| still && result.is_none())
                    .and_then(|kind| radio::badge(&kind.metadata.icon, BLUE));
                slips.push(Slip {
                    icon,
                    name,
                    accent,
                    result,
                    nested,
                });
            }
        }
        let height = self
            .layouts
            .get(&group.id)
            .map_or(250., |card| card.bounds.size.height.into());
        Envelope {
            comparing: false,
            paper: palette::paper(group.paper),
            height: if depth == 1 { 223. } else { height },
            name: group.name.clone(),
            count: group.members.len(),
            slips,
            full: group.inputs.len().max(group.outputs.len()) > 1,
        }
    }
}

fn points(part: &Primitive, plain: bool, width: f32, plane: Plane, pen: &mut Pen) -> bool {
    if let Some(image) = &part.image {
        let scale =
            (width.min(160.) / image.width as f32).min(39. / image.height as f32) * plane.scale;
        let room = size(
            px(image.width as f32 * scale),
            px(image.height as f32 * scale),
        );
        pen.image(
            Bounds::centered_at(plane.at(94_f32.min(12. + width * 0.5), 49.), room),
            image.texture.clone(),
        );
        return true;
    }
    if plain && let Some(drawing) = &part.canvas {
        for command in &drawing.commands {
            if let Command::Path {
                d, stroke: Some(_), ..
            } = &**command
                && d.len() >= 3
                && matches!(d[0], Segment::MoveTo { .. })
                && d[1..].iter().all(|s| matches!(s, Segment::LineTo { .. }))
            {
                let values: Vec<_> = d
                    .iter()
                    .filter_map(|s| match *s {
                        Segment::MoveTo { x, y } | Segment::LineTo { x, y } => {
                            Some([x as f32, y as f32])
                        }
                        _ => None,
                    })
                    .collect();
                let range = |i: usize| {
                    let vals = values.iter().map(|v| v[i]);
                    let min = vals.clone().fold(f32::INFINITY, f32::min);
                    (min, (vals.fold(f32::NEG_INFINITY, f32::max) - min).max(1.))
                };
                let (left, w) = range(0);
                let (top, h) = range(1);
                let grid = plane.child(12., 33., 1., 0.);
                let line: Vec<_> = values
                    .iter()
                    .map(|[x, y]| [width * (x - left) / w, 36. * (y - top) / h])
                    .collect();
                grid.line(pen, &line, 1.9, rgb(BLUE));
                if let Some(&[x, y]) = line.last() {
                    grid.dot(pen, x, y, 2.6, VERMILION);
                }
                return true;
            }
        }
    }
    if part
        .children
        .iter()
        .any(|part| points(part, plain, width, plane, pen))
    {
        return true;
    }
    if let Some(drawing) = &part.canvas
        && !drawing.commands.is_empty()
    {
        let gain = (width.min(154.) / drawing.width).min(37. / drawing.height) * plane.scale;
        let size = size(px(drawing.width * gain), px(drawing.height * gain));
        drawing.draw(
            Bounds::centered_at(plane.at(90_f32.min(12. + width * 0.5), 50.), size),
            pen,
        );
        return true;
    }
    false
}

pub(super) fn small(scale: f32) -> bool {
    scale < 0.4
}

impl Slip {
    fn plot(&self) -> bool {
        self.result
            .as_ref()
            .is_some_and(|line| line.surface.root.id.as_deref() == Some("ink-trace"))
    }

    fn nested(plane: Plane) -> Plane {
        plane.child(0., 0., 0.45, 0.)
    }

    fn paint(&self, plane: Plane, width: f32, rim: Option<Hsla>, tiny: bool, pen: &mut Pen) {
        if let Some(nested) = &self.nested {
            let sub = Self::nested(plane);
            if let Some(rim) = rim {
                sub.rim(pen, &nested.back(), rim);
            }
            sub.cut(pen, &nested.back(), nested.dark());
            nested.slips(sub, rim, 0., tiny, pen);
            nested.flaps(sub, 0., nested.height, 0., pen);
            if !tiny {
                sub.letter(pen, &nested.name, 181., 260., true);
            }
            return;
        }
        let edge = [[0., 0.], [205., 0.], [205., 111.], [0., 111.]];
        if let Some(rim) = rim {
            plane.rim(pen, &edge, rim)
        }
        if tiny {
            plane.cut(pen, &edge, CREAM_TOP);
            return;
        }
        for (drop, alpha) in [(5., 0x0a), (2.5, 0x14), (1., 0x18)] {
            pen.polygon(
                plane.child(-drop, drop, 1., 0.).edge(&edge),
                rgba(0x381c0a00 | alpha),
            );
        }
        plane.cut(pen, &edge, CREAM_TOP);
        plane.letter(pen, &self.name, 18., 171., false);
        plane.line(
            pen,
            &[[12., 26.], [192., 26.]],
            1.2,
            rgb(blend(self.accent, BLUE, 0.52)),
        );
        if let Some(icon) = &self.icon {
            let side = px(32. * plane.scale);
            let center = plane.at(12. + width * 0.5, 50.);
            pen.image(Bounds::centered_at(center, size(side, side)), icon.clone());
        }
        if self.plot() {
            let grid = plane.child(12., 33., 1., 0.);
            let rows = (0..=3).map(|i| {
                let y = i as f32 * 12.;
                [grid.at(0., y), grid.at(width, y)]
            });
            let columns = (0..=7).map(|i| {
                let x = i as f32 * width / 7.;
                [grid.at(x, 0.), grid.at(x, 36.)]
            });
            pen.lines(rows.chain(columns), 0.55 * plane.scale, rgba(0x17345755));
        }
    }
}

impl Envelope {
    fn slot(&self, p: Plane, i: usize, lift: f32) -> (Plane, f32) {
        let (x, y, angle, width) = if self.count == 1 {
            (103., 10., -0.034_f32, 178.)
        } else if i == 1 {
            (25., 25., -0.118, 125.)
        } else {
            (179., 6., 0.103, 178.)
        };
        (
            p.child(x, (y - lift).max((-angle.sin() * 205.).max(0.)), 1., angle),
            width,
        )
    }

    fn visit(&self, p: Plane, lift: f32, f: &mut impl FnMut(&Slip, Plane, f32)) {
        for (i, slip) in self.slips.iter().enumerate().rev() {
            let (plane, width) = self.slot(p, i, lift);
            if let Some(inner) = &slip.nested {
                inner.visit(Slip::nested(plane), 0., f);
            } else {
                f(slip, plane, width);
            }
        }
    }

    pub(super) fn inks(&self, inks: &mut group::Inks) {
        self.visit(
            Plane {
                origin: Pos::default(),
                scale: 1.,
                angle: 0.,
            },
            0.,
            &mut |slip, _, _| {
                inks.grids.push(slip.plot());
                inks.lines
                    .push(slip.result.as_ref().map(|line| line.surface.clone()));
            },
        );
    }

    pub(super) fn results(&self, data: CardData<'_>, lift: f32) -> Vec<Div> {
        let mut ink = Vec::new();
        let p = Plane {
            origin: Pos::default(),
            scale: data.scale,
            angle: 0.,
        };
        self.visit(p, lift, &mut |slip, plane, width| {
            if data.pick.is_none_or(Pick::takes)
                && let Some(line) = &slip.result
            {
                let root = line.surface.root.clone();
                let plot = slip.plot();
                let content = drawing(data.scale, move |bounds, _, pen| {
                    let at = Plane {
                        origin: bounds.origin + plane.origin,
                        ..plane
                    };
                    points(&root, plot, width, at, pen);
                });
                ink.push(div().absolute().inset_0().child(content.size_full()));
            }
        });
        ink
    }

    pub(super) fn draw(
        &self,
        bounds: Bounds<Pixels>,
        scale: f32,
        rim: Option<Hsla>,
        lift: f32,
        tiny: bool,
        pen: &mut Pen,
    ) {
        let p = Plane {
            origin: bounds.origin,
            scale,
            angle: 0.,
        };
        if let Some(rim) = rim {
            p.rim(pen, &self.back(), rim);
        }
        folded::paint(self, p, lift, tiny, rim, pen);
        let h = self.height;
        if !tiny {
            paper::fibers(
                Bounds::new(
                    p.at(0., 69.),
                    size(px(W * p.scale), px((h - 98.) * p.scale)),
                ),
                pen,
            );
        }
    }

    fn dark(&self) -> u32 {
        blend(self.paper, 0x3c1907, 0.26)
    }

    fn back(&self) -> [[f32; 2]; 8] {
        let h = self.height;
        [
            [0., 68.],
            [28., 34.],
            [W - 28., 34.],
            [W, 68.],
            [W, h - 28.],
            [W - 28., h],
            [28., h],
            [0., h - 28.],
        ]
    }

    fn slips(&self, p: Plane, rim: Option<Hsla>, lift: f32, tiny: bool, pen: &mut Pen) {
        for i in (0..self.count.saturating_sub(2).min(4)).rev() {
            let y = 12. - i as f32 * 4. - lift;
            let x = [127., 78., 51., 106.][i];
            let angle = [0.1_f32, -0.035, -0.06, 0.025][i];
            let plane = p.child(x, (y + 7.).max((-207. * angle.sin()).max(0.)), 1., angle);
            let edge = [[0., 0.], [207., 0.], [207., 104.], [0., 104.]];
            if let Some(rim) = rim {
                plane.rim(pen, &edge, rim)
            }
            plane.cut(pen, &edge, if i % 2 == 0 { CREAM } else { CREAM_TOP });
        }
        for (i, slip) in self.slips.iter().enumerate().rev() {
            let (plane, width) = self.slot(p, i, lift);
            slip.paint(plane, width, rim, tiny, pen);
        }
    }

    fn flaps(&self, p: Plane, lift: f32, high: f32, open: f32, pen: &mut Pen) {
        self.folds(lift, high, open, false, |edge, color, width| {
            if width > 0. {
                p.line(pen, edge, width, rgba(color));
            } else {
                pen.polygon(p.edge(edge), rgba(color));
            }
        });
    }

    fn folds(
        &self,
        lift: f32,
        high: f32,
        open: f32,
        tiny: bool,
        mut lay: impl FnMut(&[[f32; 2]], u32, f32),
    ) {
        let (h, color) = (self.height, self.paper);
        let side = blend(color, 0x541b05, 0.13);
        let wings = (TAU * 0.5 * phase(open, 0.27, 0.92)).cos();
        let lid = (TAU * 0.5 * phase(open, 0., 0.7)).cos();
        for mirror in [false, true] {
            let flip = |v: f32| if mirror { W - v * wings } else { v * wings };
            let edge = [
                [0., 68.],
                [5., 68.],
                [87., 102. + lift * 0.55],
                [159., 119. + lift],
                [159., h - 28.],
                [0., h - 28.],
            ];
            let edge = edge.map(|[x, y]| [flip(x), y * high / h]);
            lay(
                &edge,
                (if wings > 0. { side } else { color }) << 8 | 255,
                0.,
            );
        }
        let y = 101. + lift;
        let x = if self.full { 50. } else { 72. };
        let fold = (h - if self.full { 78. } else { 105. }).max(y + 23.);
        let front = [
            [1., h - 28.],
            [x, fold],
            [x + 13., y + 17.],
            [x + 16., y + 13.],
            [125., y + 1.],
            [132., y],
            [W - 132., y],
            [W - 125., y + 1.],
            [W - x - 16., y + 13.],
            [W - x - 13., y + 17.],
            [W - x, fold],
            [W - 1., h - 28.],
            [W - 28., h],
            [28., h],
        ]
        .map(|[x, y]| [x, high - (h - y) * lid * high / h]);
        if lid.abs() < 0.005 {
            return;
        }
        if !tiny {
            for (drop, alpha) in [(5., 0x0a), (2., 0x12)] {
                let drop = drop * lid.max(0.);
                let edge =
                    front.map(|[x, y]| [x + if x < W * 0.5 { -drop } else { drop }, y - drop]);
                lay(&edge, 0x49230800 | alpha, 0.);
            }
        }
        lay(
            &front,
            blend(color, 0x522606, 0.18 * (1. - lid.max(0.))) << 8 | 255,
            0.,
        );
        if !tiny {
            lay(&front[..12], 0xfff9e797, 0.65);
        }
    }
}

pub(super) fn bookmark(bounds: Bounds<Pixels>, scale: f32, pen: &mut Pen) {
    let p = Plane {
        origin: bounds.origin + pos(6., 0.) * scale,
        angle: 0.095,
        scale,
    };
    p.cut(
        pen,
        &[[0., 0.], [39., 0.], [39., 70.], [19.5, 59.], [0., 70.]],
        0xed2a24,
    );
    p.cut(pen, &[[0., 0.], [39., 0.], [39., 8.], [0., 8.]], 0x9b1423);
    p.line(pen, &[[19.5, 19.], [19.5, 39.]], 6., rgb(CREAM_TOP));
    for y in [19., 39., 49.] {
        p.dot(pen, 19.5, y, 3.5, CREAM_TOP)
    }
}

pub(super) fn sticker(bounds: Bounds<Pixels>, scale: f32, machine: Option<bool>, pen: &mut Pen) {
    let p = Plane {
        origin: bounds.center(),
        scale,
        angle: 0.,
    };
    if let Some(on) = machine {
        let block = |x, y, w, h| Bounds::new(p.at(x, y), size(px(w * scale), px(h * scale)));
        pen.quad(fill(block(-33., -25., 66., 46.), rgb(CREAM)).corner_radii(px(3. * scale)));
        for (x, y, w, h, c) in [
            (-24., 19., 48., 10., CREAM),
            (-14., 17., 28., 7., BLUE),
            (-19., 23., 38., 2., BLUE),
            (-29., -21., 58., 38., BLUE),
        ] {
            pen.quad(fill(block(x, y, w, h), rgb(c)));
        }
        p.dot(pen, -12., -7., 7.5, YELLOW);
        p.cut(
            pen,
            &[[-26., 13.], [-14., 0.], [-9., 5.], [4., -12.], [24., 13.]],
            SKY,
        );
        p.cut(
            pen,
            &[[-3., -3.], [4., -12.], [10., -4.], [5., -6.], [2., -3.]],
            CREAM,
        );
        p.dot(pen, 27., 15., 14., CREAM);
        p.dot(pen, 27., 15., 11.5, if on { 0x097a5a } else { 0xde291f });
        if on {
            p.line(pen, &[[20., 15.], [25., 20.], [34., 10.]], 3., rgb(CREAM))
        } else {
            for s in [-1., 1.] {
                p.line(
                    pen,
                    &[[21., 15. + s * 6.], [33., 15. - s * 6.]],
                    3.,
                    rgb(CREAM),
                );
            }
        }
    } else {
        for (r, c) in [(23., CREAM), (19.5, BLUE), (17.5, CREAM)] {
            p.dot(pen, 0., 0., r, c)
        }
        for i in 0..12 {
            let tick = p.child(0., 0., 1., TAU * i as f32 / 12.);
            tick.line(
                pen,
                &[[if i % 3 == 0 { 13. } else { 15. }, 0.], [18., 0.]],
                1.6,
                rgb(BLUE),
            );
        }
        p.line(pen, &[[-8., -5.], [0., 0.], [4., -13.]], 3., rgb(BLUE));
        p.line(pen, &[[0., 0.], [10., 9.]], 1.4, rgb(VERMILION));
        p.dot(pen, 0., 0., 2.1, VERMILION);
    }
}

fn phase(t: f32, a: f32, b: f32) -> f32 {
    motion::ease(((t - a) / (b - a)).clamp(0., 1.))
}

#[derive(Clone, Copy)]
struct Fold {
    area: Bounds<Pixels>,
    open: f32,
}

impl Fold {
    fn back(self) -> Bounds<Pixels> {
        let at = self.plane().at(W * 0.5, self.high() - 9.);
        Bounds::centered_at(at, size(px(92.), px(44.)))
    }

    fn plane(self) -> Plane {
        Plane {
            origin: self.area.origin,
            scale: f32::from(self.area.size.width) / W,
            angle: 0.,
        }
    }

    fn high(self) -> f32 {
        f32::from(self.area.size.height) / self.plane().scale
    }

    fn border(self, color: u32, name: &str, pen: &mut Pen) {
        let p = self.plane();
        let h = self.high();
        let lip = 18_f32.min(h * 0.12);
        let bevel = 28_f32.min(h * 0.17);
        let gutter = 40_f32.min(h * 0.21);
        let side = blend(color, 0x5c1f06, 0.12);
        let dark = blend(color, 0x4b1907, 0.24);
        p.cut(
            pen,
            &[
                [0., bevel],
                [bevel, 0.],
                [W - bevel, 0.],
                [W, bevel],
                [W - gutter, lip],
                [gutter, lip],
            ],
            color,
        );
        p.cut(
            pen,
            &[
                [0., h - bevel],
                [gutter, h - lip],
                [W - gutter, h - lip],
                [W, h - bevel],
                [W - bevel, h],
                [bevel, h],
            ],
            color,
        );
        for right in [false, true] {
            let edge = [
                [0., bevel],
                [gutter, lip],
                [gutter, h - lip],
                [0., h - bevel],
            ];
            let edge = edge.map(|[x, y]| [if right { W - x } else { x }, y]);
            p.cut(pen, &edge, side);
            p.line(pen, &edge[1..3], 1.1, rgb(dark));
        }
        let word = Word::of(name, fonts::NAME, pen.window);
        let size = (lip * 0.64).min((W - 2. * gutter) / word.reach.max(0.001));
        word.stamp(
            pen,
            p.at((W - word.width * size) * 0.5, lip * 0.74),
            size * p.scale,
            0.,
            INK,
        );
        for n in [0.42, 0.66] {
            let y = h - lip * n;
            p.line(
                pen,
                &[
                    [W * 0.5 - 5., y + 1.],
                    [W * 0.5, y - 1.9],
                    [W * 0.5 + 5., y + 1.],
                ],
                1.1,
                rgb(INK),
            );
        }
    }

    fn cover(self, envelope: Envelope, strength: f32) -> Div {
        let p = self.plane();
        let slide = 1. - phase(self.open, 0., 0.42);
        let mut layer = div().absolute().size_full().opacity(strength);
        if slide > 0. {
            let paper = envelope.clone();
            let stack = drawing(1., move |_, _, pen| {
                p.cut(pen, &paper.back(), paper.dark());
                paper.slips(p, None, 24. * self.open, false, pen);
                paper.visit(p, 24. * self.open, &mut |slip, plane, width| {
                    if let Some(line) = &slip.result {
                        points(&line.surface.root, slip.plot(), width, plane, pen);
                    }
                });
            });
            layer = layer.child(stack.absolute().size_full().opacity(slide));
        }
        layer.child(
            drawing(1., move |_, _, pen| {
                envelope.flaps(p, 0., self.high(), self.open, pen);
                if self.open < 0.12 {
                    p.letter(pen, &envelope.name, self.high() - 32., 286., true);
                }
            })
            .absolute()
            .size_full(),
        )
    }
}

impl Editor {
    pub(in crate::editor) fn sheet_extent(&self, group: &NodeGroup) -> Option<Bounds<Pixels>> {
        let whole = self.inside(group)?;
        let w = (whole.size.width + px(76.)).max(px(520.));
        let h = (whole.size.height + px(189.)).max(px(384.));
        Some(Bounds::centered_at(whole.center(), size(w, h)))
    }

    fn fold_at(&self, group: &NodeGroup) -> Option<Fold> {
        let (outer, open) = self.turning_envelope().unwrap_or((self.camera, 1.));
        let project = |camera: Camera, bounds: Bounds<Pixels>| {
            Bounds::new(
                camera.project(bounds.origin),
                camera.project_size(bounds.size),
            )
        };
        let inside = project(self.camera, self.sheet_extent(group)?);
        let outside = project(outer, self.card_extent(&group.id)?);
        let area = motion::between(outside, inside, phase(open, 0., 0.85));
        Some(Fold { open, area })
    }

    fn neighbours(
        &mut self,
        id: &str,
        fold: Fold,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let current = self.card_extent(id)?;
        let scale = fold.plane().scale;
        let origin = fold.area.center() - current.center() * scale;
        let snapshot = &self.worker.snapshot;
        let parent = snapshot.routes.home(id);
        let visible = placement::window(window.viewport_size());
        let papers = self
            .order
            .iter()
            .filter_map(|node| {
                if node == id || snapshot.routes.home(node) != parent {
                    return None;
                }
                let extent = self.card_extent(node)?;
                let area = Bounds::new(
                    origin + extent.origin * scale,
                    extent.size.map(|n| n * scale),
                );
                area.intersects(&visible).then(|| (node.clone(), area))
            })
            .collect::<Vec<_>>();
        let wires = snapshot
            .graph
            .connections
            .iter()
            .filter_map(|wire| {
                if wire.from.node == id
                    || wire.to.node == id
                    || snapshot.routes.home(&wire.from.node) != parent
                {
                    return None;
                }
                let seat = |end: &gemma::Endpoint, input| {
                    Some((self.port_seat(end, input)?, self.paper_tag(&end.node)))
                };
                Some([seat(&wire.from, false)?, seat(&wire.to, true)?])
            })
            .collect::<Vec<_>>();
        let cords = Self::fold_wires(wires, origin, scale, window);
        let layer = div()
            .absolute()
            .size_full()
            .child(cords)
            .opacity(1. - phase(fold.open, 0.4, 0.66));
        Some(self.at_scale(scale, |editor| {
            layer.children(papers.into_iter().map(|(node, area)| {
                let card = editor.card(&node, Cut::Whole, cx);
                let card = editor.with_jacks(card, editor.card_data(&node));
                cards::place(card, area)
            }))
        }))
    }

    fn fold_wires(
        wires: Vec<[(Berth, bool); 2]>,
        origin: Pos,
        scale: f32,
        window: &mut Window,
    ) -> Div {
        let pose = marks::Pose {
            scale,
            ..marks::Pose::STILL
        };
        let cords = marks::Sheet::drawn(window, |pen| cables::strung(&wires, Pos::default(), pen));
        let drawing = canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                cords.paint_once(bounds.origin + origin, pose, window, cx);
            },
        );
        div().absolute().size_full().child(drawing.size_full())
    }

    fn fold_ports(&self, group: &NodeGroup, fold: Fold, window: &mut Window) -> Option<Div> {
        let current = self.card_extent(&group.id)?;
        let p = fold.plane();
        let origin = fold.area.center() - current.center() * p.scale;
        let travel = phase(fold.open, 0., 0.32);
        let scale = p.scale + (self.camera.scale() - p.scale) * travel;
        let data = self.card_data(&group.id);
        let mut tags = HashMap::new();
        let mut jacks = self.sockets(data, None).into_iter();
        for (input, ports, node) in [
            (true, &data.spec.inputs, group.inlet()),
            (false, &data.spec.outputs, group.outlet()),
        ] {
            for (i, name) in ports.keys().enumerate() {
                let Some(seat) = data.layout.ports.seat(input, i) else {
                    continue;
                };
                let mut jack = jacks.next()?;
                let end = gemma::Endpoint {
                    node: node.clone(),
                    port: name.clone(),
                };
                let outside = p.origin + seat.at * p.scale;
                let inside = self
                    .port_seat(&end, !input)
                    .map_or(outside, |seat| self.camera.project(seat.at));
                jack.seat.at = (outside * (1. - travel) + inside * travel) * (1. / scale);
                tags.insert((input, name.as_str()), jack);
            }
        }
        let gone = phase(fold.open, 0.62, 0.94);
        let wires = self
            .worker
            .snapshot
            .graph
            .connections
            .iter()
            .filter_map(|wire| {
                let input = wire.to.node == group.id;
                let (end, other) = if input {
                    (&wire.to, &wire.from)
                } else if wire.from.node == group.id {
                    (&wire.from, &wire.to)
                } else {
                    return None;
                };
                let seat = tags.get(&(input, end.port.as_str()))?.seat;
                let mut neighbor = self.port_seat(other, !input)?;
                let start = origin + neighbor.at * p.scale;
                let wing = p.at(if input { -159. } else { W + 159. }, 0.);
                let offset = (start.y - seat.at.y * scale).clamp(px(-45. * scale), px(45. * scale));
                let finish = point(wing.x, seat.at.y * scale + offset);
                neighbor.at = (start * (1. - gone) + finish * gone) * (1. / scale);
                if gone > 0. {
                    neighbor.way = seat.way.back();
                }
                let mut pair = [
                    (seat, true),
                    (neighbor, gone > 0. || self.paper_tag(&other.node)),
                ];
                if input {
                    pair.reverse();
                }
                Some(pair)
            })
            .collect();
        let cords = Self::fold_wires(wires, Pos::default(), scale, window);
        let mut layer = div().absolute().size_full();
        if fold.open < 0.7 {
            layer = layer.children(tags.into_values().map(|jack| jack.draw(scale)));
        }
        Some(layer.child(cords))
    }

    pub(super) fn unfolded_under(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let group = self.worker.snapshot.graph.group(self.open_group()?)?;
        let fold = self.fold_at(group)?;
        let outside = if fold.open >= 0.7 {
            self.fold_ports(group, fold, window)
        } else {
            None
        };
        let unfolded =
            (fold.open >= 0.7).then(|| fold.cover(self.fill_envelope(group, 2, false), 1.));
        let (id, name, color) = (
            group.id.clone(),
            group.name.clone(),
            palette::paper(group.paper),
        );
        let mut layer = div().absolute().size_full();
        if fold.open < 0.66 {
            layer = layer.children(self.neighbours(&id, fold, window, cx));
        }
        let border = drawing(1., move |_, _, pen| fold.border(color, &name, pen));
        Some(
            layer
                .child(border.absolute().size_full())
                .children(unfolded)
                .children(outside),
        )
    }

    pub(super) fn back_at(&self, at: Pos) -> bool {
        self.open_group()
            .and_then(|id| self.worker.snapshot.graph.group(id))
            .and_then(|g| self.fold_at(g))
            .is_some_and(|f| f.back().contains(&at))
    }

    pub(super) fn folded_over(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<Div> {
        let mut layers = vec![];
        for gather in &self.shifts.gathers {
            let seat = self.seat(gather.seat);
            let fold = Fold {
                area: seat,
                open: 1. - phase(gather.at, 0.15, 0.91),
            };
            let alpha = phase(gather.at, 0.19, 0.48) * (1. - gather.shows_group());
            if alpha > 0. {
                layers.push(fold.cover(gather.envelope.clone(), alpha));
            }
        }
        if let Some(group) = self
            .open_group()
            .and_then(|id| self.worker.snapshot.graph.group(id))
            && let Some(fold) = self.fold_at(group)
        {
            if fold.open < 0.7 {
                layers.push(fold.cover(self.envelope(group), 1.));
                let ports = self.fold_ports(group, fold, window);
                if fold.open < 0.17 {
                    let id = group.id.clone();
                    let scale = fold.plane().scale;
                    let size = self.card_extent(&id).unwrap().size.map(|v| v * scale);
                    let card = self.at_scale(scale, |editor| editor.card(&id, Cut::Whole, cx));
                    layers.push(
                        cards::place(card, Bounds::new(fold.area.origin, size))
                            .opacity(1. - phase(fold.open, 0.03, 0.17)),
                    );
                }
                layers.extend(ports);
            }
            let hit = fold.back();
            let back = cards::place(div(), hit).cursor_pointer().on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.leave_group();
                    cx.notify();
                }),
            );
            layers.push(back);
        }
        layers
    }
}
