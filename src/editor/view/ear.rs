use super::{palette::INK, *};
use gpui::{ContentMask, CutPath, PathBuilder};
use std::cell::RefCell;

const FINE: usize = 8;
const OUT: f32 = 40.;
pub(in crate::editor) const EDGE: f32 = BAR - 9.;
pub(super) const LEAN: f32 = 12.;
const ROUND: f32 = 9.;
pub(super) const HIGH: f32 = 5.;
pub(super) const MIDDLE: f32 = (HIGH + EDGE) / 2.;
const LOW: f32 = 8.5;
pub(super) const CROSS: f32 = 24.;

const CUT: usize = 64;

type Key = (Ear, [f32; 3], [f32; 3]);

thread_local! {
    static CUTS: RefCell<Vec<(Key, CutPath)>> = RefCell::default();
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::editor) struct Ear {
    pub from: f32,
    pub till: f32,
    pub up: f32,
    pub edge: f32,
    pub lean: f32,
    pub round: f32,
}

fn rounded(line: &[(Pos, f32)]) -> Vec<Pos> {
    let mut out = vec![line[0].0];
    for part in line.windows(3) {
        let [(before, _), (corner, round), (after, _)] = [part[0], part[1], part[2]];
        let toward = |to: Pos| {
            let by = to - corner;
            let far = f32::from(by.x).hypot(by.y.into()).max(0.01);
            corner + by * (round.min(far / 2.) / far)
        };
        let (a, b) = (toward(before), toward(after));
        out.extend((0..=FINE).map(|at| {
            let t = at as f32 / FINE as f32;
            let s = 1. - t;
            a * (s * s) + corner * (2. * s * t) + b * (t * t)
        }));
    }
    out.extend(line.last().map(|(at, _)| *at));
    out
}

impl Ear {
    pub fn seated([left, wide]: [f32; 2], rise: f32) -> Self {
        let sunk = (EDGE + 2. - LOW) * (-rise).max(0.);
        Self {
            from: left,
            till: left + wide,
            up: LOW - (LOW - HIGH) * rise.max(0.) + sunk,
            edge: EDGE,
            lean: LEAN,
            round: ROUND,
        }
    }

    pub fn between(self, to: Self, t: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        Self {
            from: mix(self.from, to.from),
            till: mix(self.till, to.till),
            up: mix(self.up, to.up),
            edge: mix(self.edge, to.edge),
            lean: mix(self.lean, to.lean),
            round: mix(self.round, to.round),
        }
    }

    pub fn moved(self, by: Pos) -> Self {
        let (x, y) = (f32::from(by.x), f32::from(by.y));
        Self {
            from: self.from + x,
            till: self.till + x,
            up: self.up + y,
            edge: self.edge + y,
            ..self
        }
    }

    pub fn bounds(&self) -> Bounds<Pixels> {
        Bounds::from_corners(pos(self.from, self.up), pos(self.till, self.edge))
    }

    pub fn holds(&self, at: Pos) -> bool {
        let [x, y] = [at.x, at.y].map(f32::from);
        let out = self.lean * (y - self.up) / (self.edge - self.up).max(1.);
        (self.up..self.edge).contains(&y) && x >= self.from - out && x <= self.till + out
    }

    pub fn cross(&self) -> Bounds<Pixels> {
        let middle = pos(self.till - 4. - CROSS / 2., self.up + (EDGE - HIGH) / 2.);
        Bounds::centered_at(middle, size(px(CROSS), px(CROSS)))
    }

    fn shape(&self, out: f32, [left, right, low]: [f32; 3], corner: f32) -> PathBuilder {
        let (up, edge) = (self.up - out, self.edge - out);
        let (left, right) = (left - out, right + out);
        let (from, till, lean) = (self.from - out, self.till + out, self.lean);
        let low = low + out;
        let line = [
            (pos(from, low), 0.),
            (pos(left, low), corner),
            (pos(left, edge), corner),
            (pos(from - lean, edge), self.round),
            (pos(from, up), self.round),
            (pos(till, up), self.round),
            (pos(till + lean, edge), self.round),
            (pos(right, edge), corner),
            (pos(right, low), corner),
            (pos(from, low), 0.),
        ];
        let mut pen = PathBuilder::fill();
        let line = rounded(&line);
        pen.move_to(line[0]);
        line[1..].iter().for_each(|at| pen.line_to(*at));
        pen.close();
        pen
    }

    pub fn paint(&self, card: Bounds<Pixels>, corner: f32, colors: [u32; 2], window: &mut Window) {
        self.paint_at(Pos::default(), card, corner, colors, window);
    }

    pub fn paint_at(
        &self,
        at: Pos,
        card: Bounds<Pixels>,
        corner: f32,
        [face, rim]: [u32; 2],
        window: &mut Window,
    ) {
        let room = [card.left(), card.right(), card.bottom()].map(f32::from);
        for (out, color) in [(1., rim), (0., face)] {
            if let Some(cut) = self.cut(out, room, corner, window.scale_factor()) {
                window.paint_cut_path(&cut, at, 1., rgb(color));
            }
        }
    }

    fn cut(&self, out: f32, room: [f32; 3], corner: f32, pixels: f32) -> Option<CutPath> {
        let key = (*self, room, [out, corner, pixels]);
        CUTS.with_borrow_mut(|cuts| {
            let known = cuts.iter().position(|(known, _)| *known == key);
            let cut = match known {
                Some(at) => cuts.remove(at).1,
                None => self.shape(out, room, corner).build().ok()?.cut(pixels),
            };
            cuts.push((key, cut.clone()));
            cuts.drain(..cuts.len().saturating_sub(CUT));
            Some(cut)
        })
    }

    pub fn across(&self, window: &Window) -> Bounds<Pixels> {
        let wide = f32::from(window.viewport_size().width);
        Bounds::from_corners(pos(-OUT, self.edge), pos(wide + OUT, BAR + 1.))
    }

    pub fn alone(&self) -> Bounds<Pixels> {
        let reach = self.lean + self.round;
        Bounds::from_corners(
            pos(self.from - reach, self.edge),
            pos(self.till + reach, self.edge + 2.),
        )
    }
}

fn shade(bounds: Bounds<Pixels>, clear: f32, window: &mut Window) {
    let ink = |clear| gpui::Hsla::from(rgb(INK)).opacity(clear);
    let color = linear_gradient(
        180.,
        linear_color_stop(ink(0.), 0.),
        linear_color_stop(ink(clear), 1.),
    );
    window.paint_quad(fill(bounds, color));
}

pub(super) fn behind([from, till]: [f32; 2], window: &mut Window) {
    let room = Bounds::from_corners(pos(from, EDGE - 5.), pos(till, EDGE));
    shade(room, 0.13, window);
}

pub(super) fn lip([from, till]: [f32; 2], top: f32, window: &mut Window) {
    let room = Bounds::from_corners(pos(from, top - 4.), pos(till, top));
    shade(room, 0.24, window);
}

pub(super) fn calls(at: Pos, clear: f32, window: &mut Window) {
    for (across, color) in [(17., palette::CREAM), (14., INK), (6., palette::RED)] {
        let dot = Bounds::centered_at(at, size(px(across), px(across)));
        let color = rgb(color).opacity(clear);
        window.paint_quad(fill(dot, color).corner_radii(px(across / 2.)));
    }
}

pub(super) fn within(room: Bounds<Pixels>, window: &mut Window, paint: impl FnOnce(&mut Window)) {
    window.with_content_mask(Some(ContentMask { bounds: room }), paint);
}
