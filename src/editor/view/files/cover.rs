use super::{
    lettering::{FALL, RISE, Word},
    look::Said,
    palette::{INK, RED, SKY, YELLOW},
    *,
};
use gpui::{App, ContentMask, CutPath, PathBuilder, Transform};
use resvg::{tiny_skia::PathSegment, usvg};
use std::{cell::RefCell, sync::LazyLock};

pub(super) const GROUND: u32 = 0x12335a;
const MILK: u32 = 0xf9f8eb;
pub(super) const WORDS: [&str; 2] = ["Open a file", "New project"];
const RIMS: [u32; 3] = [0x0e3a62, 0x8a5200, 0x8c1500];
pub(super) const DARKS: [u32; 3] = [0x02031f, 0x0a3b62, 0x7a3000];
pub(super) const SOFT: u32 = 0x7d5512;
const FACES: [u32; 3] = [SKY, YELLOW, RED];
const COATS: usize = 12;
const COAT: f32 = 0.042;
const WIDE: f32 = 8865.;
const BASE: f32 = 1540.;
const HIGH: f32 = 0.176;
const EM: f32 = 2000.;
const WORD: f32 = 23.;
const LEAST: f32 = 0.78;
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

struct Folder {
    shade: Vec<CutPath>,
    rim: CutPath,
    face: CutPath,
}

pub(super) struct Sleeve {
    pub tall: f32,
    pub word: f32,
    view: gpui::Size<Pixels>,
    pixels: f32,
    face: CutPath,
    soft: Vec<CutPath>,
}

pub(in crate::editor) struct Folders {
    pub plan: Plan,
    pixels: f32,
    cuts: [Folder; 3],
    words: [Vec<Said>; 2],
    names: RefCell<HashMap<i32, Option<CutPath>>>,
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
    24. + (RISE - FALL) / 2. * WORD - BASE * BAR_NAME
}

fn high_tab(view: gpui::Size<Pixels>) -> [f32; 2] {
    let [wide, high] = [view.width, view.height].map(f32::from);
    let tall = (high * 0.074).min(wide * 0.1).clamp(46., 92.).round();
    [tall, (tall * 21. / 50.).round()]
}

fn trace(tab: &Tab, tall: f32, ends: [f32; 2], deep: f32, mut pen: PathBuilder) -> PathBuilder {
    let (lean, round) = (tall * LEAN, tall * ROUND);
    let line = [
        (ends[0], 0.),
        (tab.from - lean, 0.),
        (tab.from, -tall),
        (tab.till, -tall),
        (tab.till + lean, 0.),
        (ends[1], 0.),
    ];
    pen.move_to(pos(line[0].0, line[0].1));
    for part in line.windows(3) {
        let [before, corner, after] = [part[0], part[1], part[2]];
        let toward = |(x, y): (f32, f32)| {
            let (dx, dy) = (x - corner.0, y - corner.1);
            let far = dx.hypot(dy);
            let by = round.min(far / 2.) / far;
            pos(corner.0 + dx * by, corner.1 + dy * by)
        };
        pen.line_to(toward(before));
        pen.curve_to(toward(after), pos(corner.0, corner.1));
    }
    pen.line_to(pos(ends[1], 0.));
    pen.line_to(pos(ends[1], deep));
    pen.line_to(pos(ends[0], deep));
    pen.close();
    pen
}

impl Folder {
    fn new(tab: &Tab, tall: f32, ends: [f32; 2], deep: f32, pixels: f32) -> Option<Self> {
        let far = tall * 0.3;
        let trace = |pen| trace(tab, tall, ends, deep, pen);
        let cut = |mut pen: PathBuilder, by: Pos| {
            pen.translate(by);
            Some(pen.build().ok()?.cut(pixels))
        };
        let mut shade = vec![];
        for coat in 0..COATS {
            let t = 0.45 + 0.75 * coat as f32 / (COATS - 1) as f32;
            let by = pos(far * 1.1 * t, -far * 0.75 * t);
            shade.push(cut(trace(PathBuilder::fill()), by)?);
            if coat > 0 {
                let edge = PathBuilder::stroke(px(far * 0.05 * coat as f32));
                shade.push(cut(trace(edge), by)?);
            }
        }
        Some(Self {
            shade,
            rim: cut(trace(PathBuilder::fill()), pos(0.6, -1.4))?,
            face: cut(trace(PathBuilder::fill()), Pos::default())?,
        })
    }
}

impl Sleeve {
    pub fn fit(known: &mut Option<Rc<Self>>, view: gpui::Size<Pixels>, pixels: f32) {
        let same = |own: &Rc<Self>| own.view == view && own.pixels == pixels;
        if known.as_ref().is_some_and(same) {
            return;
        }
        let [tall, word] = high_tab(view);
        let [wide, high] = [view.width, view.height].map(f32::from);
        let tab = Tab {
            edge: 0.,
            from: 0.,
            till: wide,
        };
        let far = wide + 2. * tall + 60.;
        let cut = |pen| {
            let whole = trace(&tab, tall, [-far, wide + far], high + 60., pen);
            Some(whole.build().ok()?.cut(pixels))
        };
        let soft = (1..COATS).map(|coat| cut(PathBuilder::stroke(px(tall * 0.015 * coat as f32))));
        *known = cut(PathBuilder::fill())
            .zip(soft.collect())
            .map(|(face, soft)| {
                Rc::new(Self {
                    tall,
                    word,
                    view,
                    pixels,
                    face,
                    soft,
                })
            });
    }

    fn halves(&self, [from, till]: [f32; 2], bounds: Bounds<Pixels>) -> [(f32, Bounds<Pixels>); 2] {
        let wide = f32::from(self.view.width);
        let middle = ((from + till) / 2. * self.pixels).round() / self.pixels;
        let part = |left: f32, right: f32| {
            let part = Bounds::from_corners(pos(left, -9999.), pos(right, 9999.));
            part.intersect(&bounds)
        };
        [
            (from, part(-9999., middle)),
            (till - wide, part(middle, 9999.)),
        ]
    }

    pub fn shade(
        &self,
        tab: [f32; 2],
        edge: f32,
        (ink, far): (u32, f32),
        bounds: Bounds<Pixels>,
        window: &mut Window,
    ) {
        let ink = rgb(ink).opacity(COAT);
        for (x, bounds) in self.halves(tab, bounds) {
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                for coat in 0..COATS {
                    let t = 0.45 + 0.75 * coat as f32 / (COATS - 1) as f32;
                    let at = pos(x, edge) + pos(1.1 * t, -0.75 * t) * (far * self.tall);
                    window.paint_cut_path(&self.face, at, 1., ink);
                    if let Some(soft) = coat.checked_sub(1) {
                        window.paint_cut_path(&self.soft[soft], at, 1., ink);
                    }
                }
            });
        }
    }

    pub fn paint(&self, tab: [f32; 2], edge: f32, face: u32, foot: f32, window: &mut Window) {
        let top = edge - 1.6 * self.tall;
        let whole = Bounds::from_corners(pos(-9999., top), pos(9999., foot.max(top)));
        for (x, bounds) in self.halves(tab, whole) {
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                let rim = pos(x + 0.6, edge - 1.4);
                window.paint_cut_path(&self.face, rim, 1., rgb(RIMS[0]));
                window.paint_cut_path(&self.face, pos(x, edge), 1., rgb(face));
            });
        }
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

    pub fn lean(&self) -> f32 {
        self.tall * LEAN
    }

    pub fn round(&self) -> f32 {
        self.tall * ROUND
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

    fn folder(&self, tab: &Tab, pixels: f32) -> Option<Folder> {
        let [wide, high] = [self.view.width, self.view.height].map(f32::from);
        Folder::new(tab, self.tall, [-40., wide + 40.], high + 60., pixels)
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
        let folder = |at: usize| plan.folder(&plan.tabs[at], pixels);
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
            names: RefCell::default(),
        });
        *known = Some(own.clone());
        Some(own)
    }

    fn origin(&self, stack: &Stack, at: usize) -> Option<Pos> {
        let edge = stack.edges[at];
        let seen = edge < f32::from(self.plan.view.height) + self.plan.tall + 30.;
        seen.then(|| pos(0., edge))
    }

    fn shade(&self, at: usize, ink: u32, stack: &Stack, clip: [f32; 2], window: &mut Window) {
        let (Some(origin), tall) = (self.origin(stack, at), self.plan.tall) else {
            return;
        };
        let top = (stack.edges[at] - 1.6 * tall).max(clip[0]);
        let foot = (stack.edges[at] + 2.).min(clip[1]);
        if top >= foot {
            return;
        }
        let wide = f32::from(self.plan.view.width);
        let bounds = Bounds::from_corners(pos(0., top), pos(wide, foot));
        let ink = rgb(ink).opacity(COAT);
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            for coat in &self.cuts[at].shade {
                window.paint_cut_path(coat, origin, 1., ink);
            }
        });
    }

    pub fn soft(&self, stack: &Stack, window: &mut Window) {
        for at in 0..2 {
            self.shade(at, SOFT, stack, [0., stack.page], window);
        }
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
            let from = match at {
                0 => stack.page,
                1 => stack.edges[0].min(stack.page),
                _ => -f32::from(self.plan.view.height),
            };
            self.shade(at, DARKS[at], stack, [from, f32::MAX], window);
            let folder = &self.cuts[at];
            window.paint_cut_path(&folder.rim, origin, 1., rgb(RIMS[at]));
            window.paint_cut_path(&folder.face, origin, 1., rgb(FACES[at]));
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

    pub fn paint_name(&self, place: NamePlace, line: f32, window: &mut Window) {
        let size = place.scale * self.pixels;
        let level = size.log(LEAST).floor();
        let own = LEAST.powf(level);
        let mut names = self.names.borrow_mut();
        let Some(cut) = names.entry(level as i32).or_insert_with(|| drawn_name(own)) else {
            return;
        };
        let view = self.plan.view;
        let parts = [(0., line, INK), (line, view.height.into(), MILK)];
        for (from, till, ink) in parts {
            let bounds = Bounds::from_corners(pos(0., from), point(view.width, px(till)));
            if till > from {
                window.with_content_mask(Some(ContentMask { bounds }), |window| {
                    window.paint_cut_path(cut, place.at, size / own, rgb(ink));
                });
            }
        }
    }
}

fn drawn_name(scale: f32) -> Option<CutPath> {
    let mut pen = PathBuilder::fill();
    let at = |at: resvg::tiny_skia::Point| pos(at.x, at.y);
    for part in NAME.iter() {
        match *part {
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
