use super::{
    gallery::{Gallery, GalleryEvent},
    palette::{INK, RED, SKY, YELLOW},
    *,
};
use crate::editor::motion::{self, QUICK, Slide};
use gpui::{App, ContentMask, CutPath, PathBuilder, Transform, WindowTextSystem};
use resvg::{tiny_skia::PathSegment, usvg};
use std::sync::LazyLock;

const GROUND: u32 = 0x12335a;
const MILK: u32 = 0xf9f8eb;
const WORDS: [&str; 2] = ["Open a file", "New project"];
const RIMS: [u32; 3] = [0x0e3a62, 0x8a5200, 0x8c1500];
const DARKS: [u32; 3] = [0x02031f, 0x0a3b62, 0x7a3000];
const FACES: [u32; 3] = [SKY, YELLOW, RED];
const COATS: usize = 12;
const COAT: f32 = 0.042;
const WIDE: f32 = 8865.;
const BASE: f32 = 1540.;
const HIGH: f32 = 0.176;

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

#[derive(Clone, Copy, PartialEq)]
struct Tab {
    edge: f32,
    from: f32,
    till: f32,
}

#[derive(PartialEq)]
struct Plan {
    view: gpui::Size<Pixels>,
    tabs: [Tab; 3],
    tall: f32,
    word: f32,
    side: f32,
    line: f32,
}

struct Folder {
    shade: Vec<CutPath>,
    rim: CutPath,
    face: CutPath,
}

struct Cut {
    plan: Plan,
    pixels: f32,
    folders: [Folder; 3],
    name: CutPath,
}

pub(super) struct Cover {
    cut: Option<Rc<Cut>>,
    lifts: [Slide; 2],
    over: Option<usize>,
}

fn slab() -> gpui::Font {
    gpui::Font {
        weight: FontWeight::BOLD,
        ..gpui::font(fonts::SLAB)
    }
}

fn written(text: &'static str, size: f32, system: &WindowTextSystem) -> gpui::ShapedLine {
    let run = gpui::TextRun {
        len: text.len(),
        font: slab(),
        color: rgb(INK).into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    system.shape_line(text.into(), px(size), &[run], None)
}

impl Plan {
    fn new(view: gpui::Size<Pixels>, system: &WindowTextSystem) -> Self {
        let [wide, high] = [view.width, view.height].map(f32::from);
        let slim = wide < 700.;
        let side = if slim { 22. } else { (wide * 0.08).round() };
        let tall = if slim {
            (high * 0.09).min(58.)
        } else {
            (high * 0.074).min(wide * 0.1).clamp(46., 92.)
        };
        let tall = tall.round();
        let word = (tall * 21. / 50.).round();
        let red = (high * if slim { 0.5 } else { 0.47 }).round();
        let step = (high * if slim { 0.125 } else { 0.105 }).max(tall * 1.5);
        let step = step.round();
        let lean = tall * 0.6;
        let [file, new] = WORDS.map(|text| {
            let own = f32::from(written(text, word, system).width);
            (1.015 * own + 0.9 * tall).round()
        });
        let cover = side + (wide * 0.1).min(160.);
        let from = (cover + 2. * lean).min(wide - new - 24.);
        let next = if slim {
            (lean + 8.).round()
        } else {
            (from + new + 2. * lean).min(wide - file - lean)
        };
        let tab = |edge, from, till| Tab { edge, from, till };
        let name = wide - 2. * side;
        Self {
            view,
            tabs: [
                tab(red - 2. * step, next, next + file),
                tab(red - step, from, from + new),
                tab(red, -90., cover),
            ],
            tall,
            word,
            side,
            line: red + (high - red + name * HIGH) / 2.,
        }
    }

    fn over(&self, at: Pos) -> Option<usize> {
        let (x, y) = (f32::from(at.x), f32::from(at.y));
        let on = |tab: &Tab| {
            let beside = tab.from - 20. < x && x < tab.till + 20.;
            y > tab.edge || beside && y > tab.edge - self.tall - 8.
        };
        (0..2).rev().find(|&which| on(&self.tabs[which]))
    }

    fn names(&self, at: Pos) -> bool {
        let (x, y) = (f32::from(at.x), f32::from(at.y));
        let wide = f32::from(self.view.width) - 2. * self.side;
        let across = self.side < x && x < self.side + wide;
        across && self.line - wide * HIGH < y && y < self.line
    }

    fn rise(&self) -> f32 {
        (self.tall * 0.24).round()
    }

    fn trace(&self, tab: &Tab, mut pen: PathBuilder) -> PathBuilder {
        let [wide, high] = [self.view.width, self.view.height].map(f32::from);
        let (lean, top) = (self.tall * 0.6, tab.edge - self.tall);
        let line = [
            (-40., tab.edge),
            (tab.from - lean, tab.edge),
            (tab.from, top),
            (tab.till, top),
            (tab.till + lean, tab.edge),
            (wide + 40., tab.edge),
        ];
        pen.move_to(pos(line[0].0, line[0].1));
        for part in line.windows(3) {
            let [before, corner, after] = [part[0], part[1], part[2]];
            let toward = |(x, y): (f32, f32)| {
                let (dx, dy) = (x - corner.0, y - corner.1);
                let far = dx.hypot(dy);
                let by = (self.tall * 0.24).min(far / 2.) / far;
                pos(corner.0 + dx * by, corner.1 + dy * by)
            };
            pen.line_to(toward(before));
            pen.curve_to(toward(after), pos(corner.0, corner.1));
        }
        pen.line_to(pos(wide + 40., tab.edge));
        pen.line_to(pos(wide + 40., high + 60.));
        pen.line_to(pos(-40., high + 60.));
        pen.close();
        pen
    }

    fn folder(&self, tab: &Tab, pixels: f32) -> Option<Folder> {
        let far = self.tall * 0.3;
        let cut = |mut pen: PathBuilder, by: Pos| {
            pen.translate(by);
            Some(pen.build().ok()?.cut(pixels))
        };
        let mut shade = vec![];
        for coat in 0..COATS {
            let t = 0.45 + 0.75 * coat as f32 / (COATS - 1) as f32;
            let by = pos(far * 1.1 * t, -far * 0.75 * t);
            shade.push(cut(self.trace(tab, PathBuilder::fill()), by)?);
            if coat > 0 {
                let edge = PathBuilder::stroke(px(far * 0.05 * coat as f32));
                shade.push(cut(self.trace(tab, edge), by)?);
            }
        }
        Some(Folder {
            shade,
            rim: cut(self.trace(tab, PathBuilder::fill()), pos(0.6, -1.4))?,
            face: cut(self.trace(tab, PathBuilder::fill()), Pos::default())?,
        })
    }

    fn name(&self, pixels: f32) -> Option<CutPath> {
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
        let scale = (f32::from(self.view.width) - 2. * self.side) / WIDE;
        pen.transform(Transform::scale(scale, scale));
        pen.translate(pos(self.side, self.line - BASE * scale));
        Some(pen.build().ok()?.cut(pixels))
    }
}

impl Cut {
    fn paint(&self, lifts: [f32; 2], bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        let plan = &self.plan;
        window.paint_quad(fill(bounds, rgb(GROUND)));
        for (at, folder) in self.folders.iter().enumerate() {
            let lift = lifts.get(at).copied().unwrap_or(0.);
            let by = cards::whole(pos(0., -lift * plan.rise()), window);
            let (tab, origin) = (&plan.tabs[at], bounds.origin + by);
            let strip = Bounds::from_corners(
                origin + pos(0., tab.edge - 1.6 * plan.tall),
                origin + point(plan.view.width, px(tab.edge + 2.)),
            );
            window.with_content_mask(Some(ContentMask { bounds: strip }), |window| {
                let dark = gpui::Hsla::from(rgb(DARKS[at])).opacity(COAT);
                for coat in &folder.shade {
                    window.paint_cut_path(coat, origin, 1., dark);
                }
            });
            window.paint_cut_path(&folder.rim, origin, 1., rgb(RIMS[at]));
            window.paint_cut_path(&folder.face, origin, 1., rgb(FACES[at]));
            if let Some(text) = WORDS.get(at) {
                let line = written(text, plan.word, window.text_system());
                let high = px(plan.tall + 4.);
                let middle = px((tab.from + tab.till) / 2.) - line.width / 2.;
                let at = origin + point(middle, px(tab.edge - plan.tall));
                let left = gpui::TextAlign::Left;
                let _ = line.paint(cards::whole(at, window), high, left, None, window, cx);
            }
        }
        window.paint_cut_path(&self.name, bounds.origin, 1., rgb(MILK));
    }
}

impl Default for Cover {
    fn default() -> Self {
        Self {
            cut: None,
            lifts: [Slide::rest(0.); 2],
            over: None,
        }
    }
}

impl Cover {
    pub fn moving(&self, now: Instant) -> bool {
        self.lifts.iter().any(|lift| lift.moving(now))
    }

    fn lift(&mut self, over: Option<usize>) -> bool {
        let changed = std::mem::replace(&mut self.over, over) != over;
        for (at, lift) in self.lifts.iter_mut().enumerate() {
            let up = f32::from(u8::from(over == Some(at)));
            lift.go(up, motion::span(QUICK), Instant::now());
        }
        changed
    }

    fn fit(&mut self, view: gpui::Size<Pixels>, window: &Window) -> Option<Rc<Cut>> {
        let pixels = window.scale_factor();
        let same = |cut: &&Rc<Cut>| cut.plan.view == view && cut.pixels == pixels;
        if let Some(cut) = self.cut.as_ref().filter(same) {
            return Some(cut.clone());
        }
        let plan = Plan::new(view, window.text_system());
        let folder = |at: usize| plan.folder(&plan.tabs[at], pixels);
        let folders = [folder(0)?, folder(1)?, folder(2)?];
        let name = plan.name(pixels)?;
        let cut = Rc::new(Cut {
            plan,
            pixels,
            folders,
            name,
        });
        self.cut = Some(cut.clone());
        Some(cut)
    }

    pub fn layer(
        &mut self,
        view: gpui::Size<Pixels>,
        now: Instant,
        live: bool,
        window: &Window,
        cx: &Context<Gallery>,
    ) -> Option<Div> {
        let cut = self.fit(view, window)?;
        if !live {
            self.lift(None);
        }
        let lifts = self.lifts.map(|lift| lift.at(now));
        let paint = {
            let cut = cut.clone();
            move |bounds, (), window: &mut Window, cx: &mut App| {
                cut.paint(lifts, bounds, window, cx);
            }
        };
        let layer = div()
            .absolute()
            .inset_0()
            .overflow_hidden()
            .child(canvas(|_, _, _| (), paint).size_full());
        if !live {
            return Some(layer);
        }
        let press = cut.clone();
        let area = div()
            .id("cover")
            .absolute()
            .inset_0()
            .when(self.over.is_some(), |s| s.cursor_pointer())
            .on_hover(cx.listener(|this, inside: &bool, _, cx| {
                if !inside && this.cover.lift(None) {
                    cx.notify();
                }
            }))
            .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _, cx| {
                if this.cover.lift(cut.plan.over(e.position)) {
                    cx.notify();
                }
            }))
            .on_click(cx.listener({
                let cut = press.clone();
                move |_, e: &gpui::ClickEvent, _, cx| match cut.plan.over(e.position()) {
                    Some(0) => cx.emit(GalleryEvent::Open),
                    Some(_) => cx.emit(GalleryEvent::New),
                    None => {}
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.cover.lift(None);
                    let at = e.position;
                    cx.emit(if press.plan.names(at) {
                        GalleryEvent::Name(at)
                    } else {
                        GalleryEvent::Ground(at)
                    });
                    cx.notify();
                }),
            );
        Some(layer.occlude().child(area))
    }
}
