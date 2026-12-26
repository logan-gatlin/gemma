use super::*;
use gpui::{ContentMask, PathBuilder};

const FINE: usize = 8;
const WIDEST: usize = 26;
const OUT: f32 = 60.;
const DEEP: u32 = 0x0b1d33;
const PLAIN: u32 = 0x133a66;
const COATS: usize = 12;
const COAT: f32 = 0.042;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::editor) struct Leaf {
    pub from: f32,
    pub till: f32,
    pub up: f32,
    pub edge: f32,
    pub low: f32,
    pub lean: f32,
    pub round: f32,
}

pub(in crate::editor) fn rounded(line: &[Pos], round: f32) -> Vec<Pos> {
    let mut out = vec![line[0]];
    for part in line.windows(3) {
        let [before, corner, after] = [part[0], part[1], part[2]];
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
    out.extend(line.last());
    out
}

fn stretch(line: &[Pos], pen: &mut PathBuilder) {
    pen.move_to(line[0]);
    line[1..].iter().for_each(|at| pen.line_to(*at));
}

impl Leaf {
    pub fn stands(&self) -> bool {
        self.edge - self.up > 0.5 && self.till > self.from
    }

    pub fn open(&self) -> bool {
        self.low - self.edge > 0.4 || self.stands()
    }

    pub fn tab(&self) -> Bounds<Pixels> {
        Bounds::from_corners(pos(self.from, self.up), pos(self.till, self.edge))
    }

    pub fn band(&self, wide: f32) -> Bounds<Pixels> {
        Bounds::from_corners(pos(0., self.edge), pos(wide, self.low.max(self.edge)))
    }

    pub fn holds(&self, at: Pos) -> bool {
        let (x, y) = (f32::from(at.x), f32::from(at.y));
        let band = self.edge <= y && y < self.low;
        band || self.stands() && self.tab().contains(&at) && x < self.till
    }

    fn line(&self, inset: f32, wide: f32) -> Vec<Pos> {
        let (up, edge) = (self.up + inset, self.edge + inset);
        let ends = [pos(-OUT, edge), pos(wide + OUT, edge)];
        if !self.stands() {
            return ends.into();
        }
        let steep = (self.lean / (self.edge - self.up)).hypot(1.);
        let (from, till) = (self.from + inset * steep, self.till - inset * steep);
        let line = [
            ends[0],
            pos(from - self.lean, edge),
            pos(from, up),
            pos(till, up),
            pos(till + self.lean, edge),
            ends[1],
        ];
        rounded(&line, self.round)
    }

    fn shape(&self, wide: f32) -> PathBuilder {
        let mut pen = PathBuilder::fill();
        stretch(&self.line(0., wide), &mut pen);
        let low = self.low.max(self.edge);
        pen.line_to(pos(wide + OUT, low));
        pen.line_to(pos(-OUT, low));
        pen.close();
        pen
    }

    fn strips(&self, window: &Window) -> Vec<Bounds<Pixels>> {
        let pixels = window.scale_factor();
        let line = self.line(0., 0.);
        let half = &line[1..line.len() / 2];
        let left = |y: f32| {
            let mut parts = half.windows(2);
            let part = parts.find(|part| f32::from(part[1].y) <= y && y <= f32::from(part[0].y));
            part.map_or(self.from + self.round, |part| {
                let [a, b] = [part[0], part[1]].map(|at| at.map(f32::from));
                let t = if a.y == b.y {
                    0.
                } else {
                    (y - a.y) / (b.y - a.y)
                };
                a.x + (b.x - a.x) * t
            })
        };
        let whole = |v: f32| (v * pixels).round() / pixels;
        let (top, foot) = (whole(self.up), whole(self.edge));
        let wide = (self.lean + self.round * 2.) * pixels;
        let grain = (wide / WIDEST as f32).max(1.).ceil() / pixels;
        let line = 1. / pixels;
        let middle = self.from + self.till;
        let mut strips: Vec<Bounds<Pixels>> = vec![];
        let mut y = top;
        while y < foot - 0.01 {
            let next = (y + line).min(foot);
            let inset = left((y + 0.01).max(self.up)).max(left(next.min(self.edge)));
            let x = ((inset / grain).ceil() * grain).min(middle / 2.);
            let strip = Bounds::from_corners(pos(x, y), pos(middle - x, next));
            match strips.last_mut() {
                Some(last) if last.left() == strip.left() => {
                    *last = Bounds::from_corners(last.origin, strip.bottom_right());
                }
                _ => strips.push(strip),
            }
            y = next;
        }
        strips
    }

    pub fn lay(
        &self,
        band: bool,
        paper: &dyn Fn(Bounds<Pixels>, &mut Window),
        window: &mut Window,
    ) {
        let wide = f32::from(window.viewport_size().width);
        if self.stands() {
            let mut own = *self;
            own.low = self.edge + if band { 0. } else { 1. };
            if let Ok(shape) = own.shape(wide).build() {
                window.with_content_mask(self.mask(wide, band), |window| {
                    window.paint_path(shape, rgb(PLAIN));
                });
            }
            for strip in self.strips(window) {
                window.with_content_mask(Some(ContentMask { bounds: strip }), |window| {
                    paper(strip, window);
                });
            }
        }
        let whole = self.band(wide);
        if band && whole.size.height > px(0.) {
            window.with_content_mask(Some(ContentMask { bounds: whole }), |window| {
                paper(whole, window);
            });
        }
    }

    fn mask(&self, wide: f32, band: bool) -> Option<ContentMask<Pixels>> {
        let low = if band { self.low } else { self.edge };
        let bounds = Bounds::from_corners(pos(0., self.up - 2.), pos(wide, low.max(self.edge)));
        Some(ContentMask { bounds })
    }

    pub fn rim(&self, strong: f32, window: &mut Window) {
        let view = window.viewport_size();
        let wide = f32::from(view.width);
        for (thick, clear) in [(4., 0.35), (1., 0.5)] {
            let mut pen = PathBuilder::stroke(px(thick));
            stretch(&self.line(thick / 2., wide), &mut pen);
            if let Ok(line) = pen.build() {
                window.paint_path(line, rgb(DEEP).opacity(clear * strong));
            }
        }
        if self.low < view.height.into() {
            let from = pos(0., (self.low - 4.).max(self.edge));
            let foot = Bounds::from_corners(from, pos(wide, self.low));
            window.paint_quad(fill(foot, rgb(DEEP).opacity(0.35)));
        }
    }

    pub fn cast(&self, dark: u32, far: f32, window: &mut Window) {
        let wide = f32::from(window.viewport_size().width);
        let ink = rgb(dark).opacity(COAT);
        for coat in 0..COATS {
            let t = 0.45 + 0.75 * coat as f32 / (COATS - 1) as f32;
            let by = pos(far * 1.1 * t, -far * 0.75 * t);
            let thick = far * 0.05 * coat as f32;
            let mut edge = PathBuilder::stroke(px(thick));
            stretch(&self.line(0., wide), &mut edge);
            let edge = (coat > 0).then_some(edge);
            for mut pen in [Some(self.shape(wide)), edge].into_iter().flatten() {
                pen.translate(by);
                if let Ok(path) = pen.build() {
                    window.paint_path(path, ink);
                }
            }
        }
    }
}
