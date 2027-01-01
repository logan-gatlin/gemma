use super::{shelf::Entry, *};
use crate::editor::{
    projects::tints::Tint,
    view::{
        ear,
        lettering::{FALL, Name, RISE, Row, Word},
        look::{Face, Said},
        palette::{BLUE, CREASE, blend},
        pictures::Picture,
    },
};
use gpui::{App, ContentMask, CutPath, Hsla, PathBuilder};

const PRINT: u32 = 0xfffaef;
const LETTER: f32 = 14.;
const ASIDE: f32 = 0.72;
const LINES: usize = 2;
const SLICE: f32 = 2.;

pub(super) struct Front {
    pub size: gpui::Size<Pixels>,
    pub line: Bounds<Pixels>,
    pub letter: f32,
    pub frame: Bounds<Pixels>,
    title: Vec<Said>,
    origin: Vec<Said>,
    mounts: Option<Rc<CutPath>>,
}

#[derive(Clone)]
pub(super) struct Print {
    pub face: Face,
    pub under: Face,
    pub clear: f32,
}

#[derive(Clone, Copy)]
pub(super) struct Board {
    pub bounds: Bounds<Pixels>,
    pub depth: f32,
    pub size: gpui::Size<Pixels>,
}

fn said(rows: Vec<Row>, corner: Pos, step: f32, letter: f32) -> Vec<Said> {
    let rows = rows.into_iter().enumerate();
    let words = rows.flat_map(|(at, row)| {
        let base = corner + pos(0., at as f32 * step);
        row.into_iter()
            .map(move |(word, x)| (word, base + pos(x * letter, 0.), letter))
    });
    words.collect()
}

fn letter(name: &Name, full: f32, room: f32) -> f32 {
    let (mut letter, least) = (full, (full * 0.66).max(LETTER));
    while letter > least && name.lines(room / letter).is_none_or(|own| own > LINES) {
        letter -= 0.5;
    }
    letter.max(least)
}

impl Front {
    pub fn new(
        size: gpui::Size<Pixels>,
        entry: &Entry,
        mounts: Option<Rc<CutPath>>,
        window: &Window,
    ) -> Self {
        let [wide, high] = [size.width, size.height].map(f32::from);
        let (pad, full, frame) = Self::places(size);
        let room = wide - 2. * pad;
        let letter = letter(&entry.title, full, room);
        let step = (letter * 1.06).round();
        let base = pad + (letter * 0.72).round();
        let rows = entry.title.set(room / letter, LINES, window);
        let title = said(rows, pos(pad, base), step, letter);
        let foot = (step - (RISE + FALL) * letter) / 2. + FALL * letter;
        let line = Bounds::new(pos(pad, base + foot - step), gpui::size(px(room), px(step)));
        let room = (f32::from(frame.left()) - 1.7 * pad) / LETTER;
        let rows = match entry.origin.width() > 0. {
            true => entry.origin.set(room, 3, window),
            false => vec![],
        };
        let step = (LETTER * 1.2).round();
        let base = high - pad - 2. - rows.len().saturating_sub(1) as f32 * step;
        Self {
            size,
            line,
            letter,
            frame,
            title,
            origin: said(rows, pos(pad, base), step, LETTER),
            mounts,
        }
    }

    pub fn mounts(size: gpui::Size<Pixels>, window: &Window) -> Option<Rc<CutPath>> {
        let path = Self::corners(Self::places(size).2, |at| at)?;
        Some(Rc::new(path.cut(window.scale_factor())))
    }

    fn corners(frame: Bounds<Pixels>, place: impl Fn(Pos) -> Pos) -> Option<gpui::Path> {
        let own = (f32::from(frame.size.height) * 0.15).round();
        let frame = frame.dilate(px(1.5));
        let corners = [
            (frame.origin, [1., 1.]),
            (frame.top_right(), [-1., 1.]),
            (frame.bottom_right(), [-1., -1.]),
            (frame.bottom_left(), [1., -1.]),
        ];
        let mut pen = PathBuilder::fill();
        for (at, [x, y]) in corners {
            pen.move_to(place(at));
            pen.line_to(place(at + pos(x * own, 0.)));
            pen.line_to(place(at + pos(0., y * own)));
            pen.close();
        }
        pen.build().ok()
    }

    pub fn places(size: gpui::Size<Pixels>) -> (f32, f32, Bounds<Pixels>) {
        let [wide, high] = [size.width, size.height].map(f32::from);
        let pad = (wide * 0.06).round();
        let full = (high * 0.125).round();
        let top = pad + (full * 2.02).ceil() + (high * 0.045).round();
        let border = Self::border(high);
        let tall = high - pad - top;
        let across = ((tall - 2. * border) * 1.5).round() + 2. * border;
        let corner = pos(wide - pad - across, top);
        let frame = Bounds::new(corner, gpui::size(px(across), px(tall)));
        (pad, full, frame)
    }

    fn border(high: f32) -> f32 {
        (high * 0.026).round().max(4.)
    }

    pub fn window(&self) -> Bounds<Pixels> {
        self.frame.inset(px(Self::border(self.size.height.into())))
    }

    pub fn paint(
        &self,
        board: &Board,
        print: &Print,
        tint: Tint,
        titled: bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.hold(board, print, tint, window, cx);
        let title = self.title.iter().filter(|_| titled);
        let title = title.map(|said| (said, 1.));
        let origin = self.origin.iter().map(|said| (said, ASIDE));
        for ((word, at, letter), clear) in title.chain(origin) {
            let ink = Hsla::from(rgb(INK)).opacity(clear);
            board.write(word, *at, *letter, ink, window, cx);
        }
    }

    fn hold(&self, board: &Board, print: &Print, tint: Tint, window: &mut Window, cx: &mut App) {
        let (frame, inner) = (self.frame, self.window());
        let bare = |face: &Face| matches!(face, Face::Blank | Face::Torn);
        let place = Hsla::from(rgb(tint.rim)).opacity(0.16);
        if bare(&print.face) || print.clear < 1. && bare(&print.under) {
            board.fill(frame, place, window);
        }
        let lay = |face: &Face, window: &mut Window, cx: &mut App| match face {
            Face::Blank => {}
            Face::Torn => board.torn(frame, inner, window),
            _ => {
                let shade = Hsla::from(rgb(INK)).opacity(0.2);
                board.fill(frame.dilate(px(0.5)) + pos(0., 1.5), shade, window);
                board.fill(frame, rgb(PRINT).into(), window);
                let under = match face {
                    Face::Cards(_) => BLUE,
                    _ => CREASE,
                };
                board.fill(inner, rgb(under).into(), window);
                board.picture(face, inner, window, cx);
            }
        };
        if print.clear < 1. {
            lay(&print.under, window, cx);
        }
        let over = print.clear < 1. && !bare(&print.under);
        window.with_element_opacity(Some(print.clear), |window| match &print.face {
            face if over && !bare(face) => board.picture(face, inner, window, cx),
            face => lay(face, window, cx),
        });
        let paper = blend(tint.face, tint.rim, 0.3);
        if let Some(own) = self.mounts.as_ref().filter(|_| board.rests()) {
            window.paint_cut_path(own, board.bounds.origin, 1., rgb(paper));
        } else if let Some(path) = Self::corners(frame, |at| board.at(at)) {
            window.paint_path(path, rgb(paper));
        }
    }
}

pub(super) fn panel(bounds: Bounds<Pixels>, corner: f32, tint: Tint, window: &mut Window) {
    let side = [bounds.left(), bounds.right()].map(f32::from);
    ear::lip(side, bounds.top().into(), window);
    let face = fill(bounds, rgb(tint.face)).corner_radii(px(corner));
    window.paint_quad(face);
}

impl Board {
    fn grown(&self) -> f32 {
        self.bounds.size.width / self.size.width
    }

    fn rests(&self) -> bool {
        self.depth == 0. && self.bounds.size == self.size
    }

    fn down(&self, y: f32) -> f32 {
        let part = y / f32::from(self.size.height);
        part / (1. - self.depth + self.depth * part)
    }

    fn at(&self, at: Pos) -> Pos {
        let down = self.down(at.y.into());
        let across = (at.x - self.size.width / 2.) * self.grown() * (1. - self.depth * down);
        let y = self.bounds.top() + self.bounds.size.height * down;
        point(self.bounds.center().x + across, y)
    }

    fn flat(&self, bounds: Bounds<Pixels>) -> Option<Bounds<Pixels>> {
        let whole = || Bounds::from_corners(self.at(bounds.origin), self.at(bounds.bottom_right()));
        (self.depth == 0.).then(whole)
    }

    fn shape(&self, line: &[Pos], color: Hsla, window: &mut Window) {
        let mut pen = PathBuilder::fill();
        pen.move_to(self.at(line[0]));
        line[1..].iter().for_each(|at| pen.line_to(self.at(*at)));
        pen.close();
        if let Ok(path) = pen.build() {
            window.paint_path(path, color);
        }
    }

    fn fill(&self, bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
        if let Some(bounds) = self.flat(bounds) {
            return window.paint_quad(fill(bounds, color));
        }
        let line = [
            bounds.origin,
            bounds.top_right(),
            bounds.bottom_right(),
            bounds.bottom_left(),
        ];
        self.shape(&line, color, window);
    }

    fn torn(&self, frame: Bounds<Pixels>, inner: Bounds<Pixels>, window: &mut Window) {
        const TEAR: [[f32; 2]; 8] = [
            [0.66, 0.],
            [0.61, 0.17],
            [0.67, 0.3],
            [0.56, 0.46],
            [0.6, 0.6],
            [0.47, 0.74],
            [0.51, 0.86],
            [0.42, 1.],
        ];
        let own = frame.size.map(f32::from);
        let tear = TEAR.map(|[x, y]| frame.origin + pos(x * own.width, y * own.height));
        let mut line = vec![frame.bottom_left(), frame.origin];
        line.extend(tear);
        self.shape(&line, rgb(PRINT).into(), window);
        let mut line = vec![inner.bottom_left(), inner.origin];
        line.extend(tear.map(|at| {
            let y = at.y.clamp(inner.top(), inner.bottom());
            point(at.x - px(3.), y)
        }));
        self.shape(&line, rgb(CREASE).into(), window);
    }

    fn write(
        &self,
        word: &Word,
        at: Pos,
        letter: f32,
        ink: Hsla,
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.depth == 0. {
            return word.paint(self.at(at), letter * self.grown(), ink, window, cx);
        }
        match word.bent(at, letter, |at| self.at(at)) {
            Some(path) => window.paint_path(path, ink),
            None => word.paint(self.at(at), letter * self.grown(), ink, window, cx),
        }
    }

    fn picture(&self, face: &Face, inner: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        if let Some(bounds) = self.flat(inner) {
            return face.paint(bounds, window, cx);
        }
        if let Face::Picture(image) = face {
            return self.turned(image, inner, window);
        }
        let [a, b] = [inner.origin, inner.bottom_right()].map(|at| self.at(at));
        let left = self.at(inner.bottom_left()).x.max(a.x);
        let right = b.x.min(self.at(inner.top_right()).x);
        let bounds = Bounds::from_corners(point(left, a.y), point(right, b.y));
        face.paint(bounds, window, cx);
    }

    fn turned(&self, image: &Picture, inner: Bounds<Pixels>, window: &mut Window) {
        let [iw, ih] = [image.extent.0, image.extent.1].map(|v| v as f32);
        let share = (inner.size.width / px(iw)).max(inner.size.height / px(ih));
        let whole = gpui::size(px(iw * share), px(ih * share));
        let whole = Bounds::centered_at(inner.center(), whole);
        let high = f32::from(self.bounds.size.height);
        let [from, till] = [inner.top(), inner.bottom()].map(|y| high * self.down(y.into()));
        let pixels = window.scale_factor();
        let step = SLICE / pixels;
        let top = f32::from(self.bounds.top());
        let till = till.min(f32::from(window.viewport_size().height) - top);
        let image = image.near(f32::from(whole.size.width) * self.grown() * pixels);
        let (depth, own) = (self.depth, f32::from(self.size.height));
        let middle = f32::from(self.bounds.center().x);
        let count = ((till - from) / step).ceil().max(0.) as usize;
        for at in 0..count {
            let a = from + at as f32 * step;
            let b = (a + step).min(till);
            let y = (a + b) / 2.;
            let down = y / high;
            let near = 1. - depth * down;
            let part = down * (1. - depth) / near;
            let wide = self.grown() * near;
            let tall = high * near * near / (1. - depth) / own;
            let x = |x: Pixels| middle + f32::from(x - self.size.width / 2.) * wide;
            let bounds = Bounds::from_corners(
                pos(x(inner.left()), top + a),
                pos(x(inner.right()), top + b),
            );
            let corner = pos(
                x(whole.left()),
                top + y + (f32::from(whole.top()) - part * own) * tall,
            );
            let [w, h] = [whole.size.width * wide, whole.size.height * tall];
            let tile = Bounds::new(corner, gpui::size(w, h));
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                let _ = window.paint_image(tile, tile, Default::default(), image.clone(), 0, false);
            });
        }
    }
}
