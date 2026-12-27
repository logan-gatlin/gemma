mod fold;
use super::{
    lettering::{FALL, RISE, Word},
    look::Said,
    palette::{INK, RED, SKY, YELLOW},
    *,
};
use crate::editor::view::ear::{Ear, MIDDLE};
pub(in crate::editor) use fold::Fold;
use gpui::{App, ContentMask, CutPath, PathBuilder, Transform};
use resvg::{
    tiny_skia::{self, PathSegment},
    usvg,
};
use std::sync::{Arc, LazyLock};

pub(super) const GROUND: u32 = 0x12335a;
const MILK: u32 = 0xf9f8eb;
pub(super) const WORDS: [&str; 2] = ["Open a file", "New project"];
const RIMS: [u32; 3] = [0x0e3a62, 0x8a5200, 0x8c1500];
const FACES: [u32; 3] = [SKY, YELLOW, RED];
const WIDE: f32 = 8865.;
const BASE: f32 = 1540.;
const HIGH: f32 = 0.176;
const EM: f32 = 2000.;
const WORD: f32 = 23.;
const LEAN: f32 = 0.6;
const ROUND: f32 = 0.24;

static NAME: LazyLock<Vec<PathSegment>> = LazyLock::new(|| {
    let drawn = include_str!("../../../../assets/name.svg");
    let tree =
        usvg::Tree::from_str(drawn, &Default::default(), &Default::default()).expect("the name");
    let shapes = tree.root().children().iter();
    let shapes = shapes.filter_map(|shape| match shape {
        usvg::Node::Path(path) => Some(path.data().segments().collect::<Vec<_>>()),
        _ => None,
    });
    shapes.flatten().collect()
});

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::editor) struct Tab {
    pub edge: f32,
    pub from: f32,
    pub till: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::editor) struct Plan {
    pub view: gpui::Size<Pixels>,
    pub tabs: [Tab; 3],
    pub tall: f32,
    pub word: f32,
    pub step: f32,
    pub low: f32,
    pub foot: f32,
    side: f32,
    line: f32,
}

struct Shadow {
    image: Arc<gpui::RenderImage>,
    tall: f32,
}

pub(super) struct Sleeve {
    pub tall: f32,
    pub word: f32,
    view: gpui::Size<Pixels>,
    pixels: f32,
    shadow: Shadow,
}

pub(in crate::editor) struct Folders {
    pub plan: Plan,
    pixels: f32,
    cuts: [CutPath; 3],
    shadow: Shadow,
    words: [Vec<Said>; 2],
    cover: CutPath,
    bar: CutPath,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::editor) struct Stack {
    pub edges: [f32; 3],
    pub page: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::editor) struct NamePlace {
    pub at: Pos,
    pub scale: f32,
}

pub(in crate::editor) const BAR_NAME: f32 = WORD / EM;

pub(in crate::editor) fn name_top() -> f32 {
    MIDDLE + (RISE - FALL) / 2. * WORD - BASE * BAR_NAME
}

fn high_tab(view: gpui::Size<Pixels>) -> [f32; 2] {
    let [wide, high] = [view.width, view.height].map(f32::from);
    let tall = (high * 0.074).min(wide * 0.1).clamp(46., 92.).round();
    [tall, (tall * 21. / 50.).round()]
}

fn trace([from, till]: [f32; 2], tall: f32, wide: f32, deep: f32) -> tiny_skia::Path {
    let mut pen = tiny_skia::PathBuilder::new();
    let ends = [-2. * tall, wide + 2. * tall];
    let (lean, round) = (tall * LEAN, tall * ROUND);
    let line = [
        (ends[0], 0.),
        (from - lean, 0.),
        (from, -tall),
        (till, -tall),
        (till + lean, 0.),
        (ends[1], 0.),
    ];
    pen.move_to(line[0].0, line[0].1);
    for part in line.windows(3) {
        let [before, corner, after] = [part[0], part[1], part[2]];
        let toward = |(x, y): (f32, f32)| {
            let (dx, dy) = (x - corner.0, y - corner.1);
            let far = dx.hypot(dy);
            let by = round.min(far / 2.) / far;
            (corner.0 + dx * by, corner.1 + dy * by)
        };
        let (x, y) = toward(before);
        pen.line_to(x, y);
        let (x, y) = toward(after);
        pen.quad_to(corner.0, corner.1, x, y);
    }
    pen.line_to(ends[1], 0.);
    pen.line_to(ends[1], deep);
    pen.line_to(ends[0], deep);
    pen.close();
    pen.finish().expect("folder outline")
}

impl Shadow {
    fn new(tall: f32) -> Option<Self> {
        let wide = 4. * tall;
        let top = tall + 18.;
        let path = trace([tall * 1.5, tall * 2.5], tall, wide, 24.);
        let mut mask = tiny_skia::Mask::new(wide as u32, (top + 16.) as u32)?;
        mask.fill_path(
            &path,
            tiny_skia::FillRule::Winding,
            true,
            tiny_skia::Transform::from_translate(0., top),
        );
        let alpha = image::GrayImage::from_raw(mask.width(), mask.height(), mask.data().to_vec())?;
        let alpha = image::imageops::blur(&alpha, 5.);
        let pixels = image::RgbaImage::from_fn(mask.width(), mask.height(), |x, y| {
            image::Rgba([30, 24, 22, alpha.get_pixel(x, y)[0] / 3])
        });
        let image = Arc::new(gpui::RenderImage::new(vec![image::Frame::new(pixels)]));
        Some(Self { image, tall })
    }

    fn paint(&self, [from, till]: [f32; 2], edge: f32, window: &mut Window) {
        let tall = self.tall;
        let wide = f32::from(window.viewport_size().width);
        let top = edge - tall - 18.;
        let inside = (0.48 * tall).min((till - from) * 0.5);
        let outside = 1.24 * tall;
        let strips = [
            (0., from - outside, 0.12 * tall, 0.08 * tall),
            (
                from - outside,
                from + inside,
                1.5 * tall - outside,
                outside + inside,
            ),
            (from + inside, till - inside, 1.99 * tall, 0.02 * tall),
            (
                till - inside,
                till + outside,
                2.5 * tall - inside,
                outside + inside,
            ),
            (till + outside, wide, 3.8 * tall, 0.08 * tall),
        ];
        for (left, right, x, width) in strips {
            if right <= left || right <= 0. || left >= wide {
                continue;
            }
            let scale = (right - left) / width;
            let strip = |x, w| Bounds::new(pos(x, top), size(px(w), px(tall + 34.)));
            let tile = strip(left - scale * x, 4. * tall * scale);
            let _ = window.paint_image(
                strip(left, right - left),
                tile,
                Default::default(),
                self.image.clone(),
                0,
                false,
            );
        }
    }
}

fn paper(tab: [f32; 2], tall: f32, view: gpui::Size<Pixels>, pixels: f32) -> Option<CutPath> {
    let path = trace(tab, tall, view.width.into(), f32::from(view.height) + 60.);
    cut(path.segments(), pixels)
}

impl Sleeve {
    pub fn fit(known: &mut Option<Rc<Self>>, view: gpui::Size<Pixels>, pixels: f32) {
        let same = |own: &Rc<Self>| own.view == view && own.pixels == pixels;
        if known.as_ref().is_some_and(same) {
            return;
        }
        let [tall, word] = high_tab(view);
        *known = Shadow::new(tall).map(|shadow| {
            Rc::new(Self {
                tall,
                word,
                view,
                pixels,
                shadow,
            })
        });
    }

    pub fn paint(&self, tab: [f32; 2], edge: f32, face: u32, foot: f32, window: &mut Window) {
        let Some(path) = paper(tab, self.tall, self.view, self.pixels) else {
            return;
        };
        let top = edge - self.tall - 20.;
        let bounds = Bounds::from_corners(pos(0., top), point(self.view.width, px(foot.max(top))));
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            self.shadow.paint(tab, edge, window);
            window.paint_cut_path(&path, pos(0., edge - 1.), 1., rgb(RIMS[0]));
            window.paint_cut_path(&path, pos(0., edge), 1., rgb(face));
        });
    }
}

impl Plan {
    fn new(view: gpui::Size<Pixels>, window: &Window) -> Self {
        let [wide, high] = [view.width, view.height].map(f32::from);
        let side = (wide * 0.08).round();
        let [tall, word] = high_tab(view);
        let red = (high * 0.47).round();
        let step = (high * 0.105).max(tall * 1.5).round();
        let lean = tall * LEAN;
        let [file, new] = WORDS.map(|text| {
            let own = label(text, window).1 * word;
            (1.015 * own + 0.9 * tall).round()
        });
        let cover = side + (wide * 0.1).min(160.);
        let from = (cover + 2. * lean).min(wide - new - 24.);
        let next = (from + new + 2. * lean).min(wide - file - lean);
        let tab = |edge, from, till| Tab { edge, from, till };
        let name = wide - 2. * side;
        let meet = from + new + 2. * lean > next && next + file + 2. * lean > from;
        Self {
            view,
            tabs: [
                tab(red - 2. * step, next, next + file),
                tab(red - step, from, from + new),
                tab(red, -90., cover),
            ],
            tall,
            word,
            step,
            low: if meet {
                tall + 4.
            } else {
                (tall * 0.22).round()
            },
            foot: (tall * 0.14).round(),
            side,
            line: red + (high - red + name * HIGH) / 2.,
        }
    }

    pub fn need(&self) -> f32 {
        self.tall + self.low + self.foot
    }

    fn ear(&self, at: usize) -> Ear {
        let Tab { from, till, .. } = self.tabs[at];
        Ear {
            from,
            till,
            up: -self.tall,
            edge: 0.,
            lean: self.tall * LEAN,
            round: self.tall * ROUND,
        }
    }

    pub fn rise(&self) -> f32 {
        (self.tall * 0.24).round()
    }

    pub fn tops(&self) -> [f32; 3] {
        self.tabs.map(|tab| tab.edge)
    }

    pub fn seats(&self, under: f32) -> [f32; 3] {
        let high = f32::from(self.view.height);
        let spare = (high - under - self.need()).max(0.);
        let apart = self.step.min(self.low + spare * 0.25);
        let begin = under + spare * 0.32 + self.tall;
        let file = begin.min(high - self.foot - apart).round();
        [file, file + apart.round(), self.sunk()]
    }

    pub fn sunk(&self) -> f32 {
        f32::from(self.view.height) + 2. * self.tall + 60.
    }

    pub fn over(&self, edges: [f32; 3], at: Pos) -> Option<usize> {
        let (x, y) = (f32::from(at.x), f32::from(at.y));
        let on = |which: usize| {
            let (tab, edge) = (&self.tabs[which], edges[which]);
            let beside = tab.from - 20. < x && x < tab.till + 20.;
            y > edge || beside && y > edge - self.tall - 8.
        };
        (0..3).rev().find(|&which| on(which))
    }

    pub fn names(&self, at: Pos) -> bool {
        let (x, y) = (f32::from(at.x), f32::from(at.y));
        let wide = f32::from(self.view.width) - 2. * self.side;
        let across = self.side < x && x < self.side + wide;
        across && self.line - wide * HIGH < y && y < self.line
    }

    pub fn name(&self) -> NamePlace {
        let scale = (f32::from(self.view.width) - 2. * self.side) / WIDE;
        NamePlace {
            at: pos(self.side, self.line - BASE * scale),
            scale,
        }
    }
}

pub(super) fn label(text: &str, window: &Window) -> (Vec<(Rc<Word>, f32)>, f32) {
    let word = |text: &str| Word::of(text, fonts::LABEL, window);
    let gap = word("a a").width - 2. * word("a").width;
    let mut end = 0.;
    let words = text.split(' ').map(|text| {
        let (own, start) = (word(text), end);
        end += own.width + gap;
        (own, start)
    });
    let words = words.collect();
    (words, end - gap)
}

impl Folders {
    pub fn fit(
        known: &mut Option<Rc<Self>>,
        view: gpui::Size<Pixels>,
        window: &Window,
    ) -> Option<Rc<Self>> {
        let pixels = window.scale_factor();
        let same = |own: &&Rc<Self>| own.plan.view == view && own.pixels == pixels;
        if let Some(own) = known.as_ref().filter(same) {
            return Some(own.clone());
        }
        let plan = Plan::new(view, window);
        let folder = |at: usize| {
            let tab = plan.tabs[at];
            paper([tab.from, tab.till], plan.tall, view, pixels)
        };
        let cuts = [folder(0)?, folder(1)?, folder(2)?];
        let words = [0, 1].map(|at| {
            let (tab, (words, own)) = (&plan.tabs[at], label(WORDS[at], window));
            let start = (tab.from + tab.till - own * plan.word) / 2.;
            let base = -plan.tall / 2. + 2. + (RISE - FALL) / 2. * plan.word;
            let said = words.into_iter().map(|(word, x)| {
                let place = pos(start + x * plan.word, base);
                (word, place, plan.word)
            });
            said.collect()
        });
        let own = Rc::new(Self {
            plan,
            pixels,
            cuts,
            words,
            shadow: Shadow::new(plan.tall)?,
            cover: cut(NAME.iter().copied(), plan.name().scale * pixels)?,
            bar: cut(NAME.iter().copied(), BAR_NAME * pixels)?,
        });
        *known = Some(own.clone());
        Some(own)
    }

    fn origin(&self, stack: &Stack, at: usize) -> Option<Pos> {
        let edge = stack.edges[at];
        let seen = edge < f32::from(self.plan.view.height) + self.plan.tall + 30.;
        seen.then(|| pos(0., edge))
    }

    pub fn paint(
        &self,
        which: std::ops::Range<usize>,
        stack: &Stack,
        window: &mut Window,
        cx: &mut App,
    ) {
        for at in which {
            let Some(origin) = self.origin(stack, at) else {
                continue;
            };
            let tab = self.plan.tabs[at];
            self.shadow
                .paint([tab.from, tab.till], stack.edges[at], window);
            let folder = &self.cuts[at];
            window.paint_cut_path(folder, origin - pos(0., 1.), 1., rgb(RIMS[at]));
            window.paint_cut_path(folder, origin, 1., rgb(FACES[at]));
            if at == 2 {
                let name = self.plan.name().at + pos(0., stack.edges[at] - tab.edge);
                window.paint_cut_path(&self.cover, name, 1., rgb(MILK));
            }
            for (word, place, size) in self.words.get(at).into_iter().flatten() {
                word.paint(origin + *place, *size, rgb(INK).into(), window, cx);
            }
        }
    }

    pub fn underline(&self, which: usize, stack: &Stack, window: &mut Window) {
        let Some(origin) = self.origin(stack, which) else {
            return;
        };
        let words = self
            .words
            .get(which)
            .and_then(|words| words.first().zip(words.last()));
        let Some((first, last)) = words else { return };
        let end = last.1 + pos(last.0.width * last.2, 0.);
        let line = Bounds::from_corners(first.1 + pos(0., 5.), end + pos(0., 8.));
        window.paint_quad(fill(line + origin, rgb(INK)));
    }

    pub fn paint_name(&self, place: NamePlace, ink: u32, window: &mut Window) {
        window.paint_cut_path(&self.bar, place.at, 1., rgb(ink));
    }
}

fn cut(parts: impl Iterator<Item = PathSegment>, scale: f32) -> Option<CutPath> {
    let mut pen = PathBuilder::fill();
    let at = |at: resvg::tiny_skia::Point| pos(at.x, at.y);
    for part in parts {
        match part {
            PathSegment::MoveTo(to) => pen.move_to(at(to)),
            PathSegment::LineTo(to) => pen.line_to(at(to)),
            PathSegment::QuadTo(by, to) => pen.curve_to(at(to), at(by)),
            PathSegment::CubicTo(a, b, to) => pen.cubic_bezier_to(at(to), at(a), at(b)),
            PathSegment::Close => pen.close(),
        }
    }
    pen.transform(Transform::scale(scale, scale));
    Some(pen.build().ok()?.cut(1.))
}
