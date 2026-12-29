use super::*;
use gpui::{App, CutPath, FontWeight, GlyphStep, Hsla, PathBuilder, SharedString, TextRun};
use std::cell::RefCell;

pub(super) const RISE: f32 = 1.25;
pub(super) const FALL: f32 = 0.425;
const FINE: f32 = 200.;
const FIRST: f32 = 9.;
const STEP: f32 = 1.3;
const KEPT: usize = 4000;

thread_local! {
    static WORDS: RefCell<HashMap<(String, u32), Rc<Word>>> = RefCell::default();
}

pub(in crate::editor) struct Word {
    text: SharedString,
    weight: FontWeight,
    pub width: f32,
    pub reach: f32,
    steps: Vec<GlyphStep>,
    drawn: bool,
    cuts: RefCell<HashMap<i32, Option<CutPath>>>,
}

fn run(text: &str, weight: FontWeight, ink: Hsla) -> TextRun {
    TextRun {
        len: text.len(),
        font: gpui::Font {
            weight,
            ..gpui::font(fonts::SLAB)
        },
        color: ink,
        background_color: None,
        underline: None,
        strikethrough: None,
    }
}

fn corners(steps: &[GlyphStep]) -> impl Iterator<Item = gpui::Point<f32>> {
    let points = steps.iter().map(|step| match *step {
        GlyphStep::MoveTo(a) | GlyphStep::LineTo(a) => [Some(a), None, None],
        GlyphStep::QuadTo(a, b) => [Some(a), Some(b), None],
        GlyphStep::CubicTo(a, b, c) => [a, b, c].map(Some),
        GlyphStep::Close => [None; 3],
    });
    points.flatten().flatten()
}

impl Word {
    pub fn of(text: &str, weight: FontWeight, window: &Window) -> Rc<Self> {
        let key = (text.to_owned(), weight.0 as u32);
        if let Some(word) = WORDS.with_borrow(|words| words.get(&key).cloned()) {
            return word;
        }
        let word = Rc::new(Self::shaped(text, weight, window));
        WORDS.with_borrow_mut(|words| {
            if words.len() >= KEPT {
                words.clear();
            }
            words.insert(key, word.clone());
        });
        word
    }

    fn shaped(text: &str, weight: FontWeight, window: &Window) -> Self {
        let (text, system) = (SharedString::from(text.to_owned()), window.text_system());
        let runs = [run(&text, weight, rgb(palette::INK).into())];
        let line = system.shape_line(text.clone(), px(FINE), &runs, None);
        let (mut steps, mut drawn) = (vec![], true);
        for run in &line.runs {
            for glyph in run.glyphs.iter() {
                let Some(outline) = system.glyph_outline(run.font_id, glyph.id) else {
                    drawn = false;
                    continue;
                };
                let by = glyph.position.map(|v| f32::from(v) / FINE);
                steps.extend(outline.into_iter().map(|step| match step {
                    GlyphStep::MoveTo(a) => GlyphStep::MoveTo(a + by),
                    GlyphStep::LineTo(a) => GlyphStep::LineTo(a + by),
                    GlyphStep::QuadTo(a, b) => GlyphStep::QuadTo(a + by, b + by),
                    GlyphStep::CubicTo(a, b, c) => GlyphStep::CubicTo(a + by, b + by, c + by),
                    GlyphStep::Close => GlyphStep::Close,
                }));
            }
        }
        let width = f32::from(line.width) / FINE;
        Self {
            text,
            weight,
            width,
            reach: corners(&steps).fold(width, |far, at| far.max(at.x)),
            steps,
            drawn,
            cuts: RefCell::default(),
        }
    }

    pub(super) fn stamp(&self, pen: &mut Pen, at: Pos, size: f32, angle: f32, color: u32) {
        use svgtypes::SimplePathSegment as Segment;
        if !self.drawn {
            let ink = rgb(color).into();
            let runs = [run(&self.text, self.weight, ink)];
            let line =
                pen.window
                    .text_system()
                    .shape_line(self.text.clone(), px(size), &runs, None);
            let top = at - point(px(0.), line.ascent);
            pen.text(line, top, ink);
            return;
        }
        let (sin, cos) = angle.sin_cos();
        let point = |p: gpui::Point<f32>| {
            (
                f64::from(cos * p.x - sin * p.y),
                f64::from(sin * p.x + cos * p.y),
            )
        };
        let path = self
            .steps
            .iter()
            .map(|step| match *step {
                GlyphStep::MoveTo(a) => {
                    let (x, y) = point(a);
                    Segment::MoveTo { x, y }
                }
                GlyphStep::LineTo(a) => {
                    let (x, y) = point(a);
                    Segment::LineTo { x, y }
                }
                GlyphStep::QuadTo(a, b) => {
                    let (x1, y1) = point(a);
                    let (x, y) = point(b);
                    Segment::Quadratic { x1, y1, x, y }
                }
                GlyphStep::CubicTo(a, b, c) => {
                    let (x1, y1) = point(a);
                    let (x2, y2) = point(b);
                    let (x, y) = point(c);
                    Segment::CurveTo {
                        x1,
                        y1,
                        x2,
                        y2,
                        x,
                        y,
                    }
                }
                GlyphStep::Close => Segment::ClosePath,
            })
            .collect();
        pen.shape(
            at,
            marks::Shape {
                outline: marks::Outline::Drawn(path, [size, size]),
                stroke: None,
                nonzero: true,
                color: rgb(color).into(),
            },
        );
    }

    fn cut(&self, size: f32) -> Option<CutPath> {
        let mut pen = PathBuilder::fill();
        let at = |at: gpui::Point<f32>| at.map(|v| px(v * size));
        for step in &self.steps {
            match *step {
                GlyphStep::MoveTo(to) => pen.move_to(at(to)),
                GlyphStep::LineTo(to) => pen.line_to(at(to)),
                GlyphStep::QuadTo(by, to) => pen.curve_to(at(to), at(by)),
                GlyphStep::CubicTo(a, b, to) => pen.cubic_bezier_to(at(to), at(a), at(b)),
                GlyphStep::Close => pen.close(),
            }
        }
        Some(pen.build().ok()?.cut(1.))
    }

    pub fn descent(&self) -> f32 {
        if !self.drawn {
            return FALL;
        }
        corners(&self.steps).fold(0., |low, at| low.max(at.y))
    }

    pub fn aside(&self) -> bool {
        self.weight == fonts::LABEL
    }

    pub fn paint(&self, at: Pos, size: f32, ink: Hsla, window: &mut Window, cx: &mut App) {
        if !self.drawn {
            return self.write(at, size, ink, window, cx);
        }
        let size = size * window.scale_factor();
        let level = (size / FIRST).log(STEP).ceil();
        let own = FIRST * STEP.powf(level);
        let mut cuts = self.cuts.borrow_mut();
        let cut = cuts.entry(level as i32).or_insert_with(|| self.cut(own));
        if let Some(cut) = cut {
            window.paint_cut_path(cut, at, size / own, ink);
        }
    }

    fn write(&self, at: Pos, size: f32, ink: Hsla, window: &mut Window, cx: &mut App) {
        let runs = [run(&self.text, self.weight, ink)];
        let system = window.text_system();
        let line = system.shape_line(self.text.clone(), px(size), &runs, None);
        let high = line.ascent + line.descent;
        let corner = cards::whole(at - point(px(0.), line.ascent), window);
        let left = gpui::TextAlign::Left;
        let _ = line.paint(corner, high, left, None, window, cx);
    }
}

pub(super) struct Name {
    words: Vec<Rc<Word>>,
    gap: f32,
}

pub(super) type Row = Vec<(Rc<Word>, f32)>;

impl Name {
    pub fn of(text: &str, origin: Option<&str>, window: &Window) -> Self {
        let word = |text: &str| Word::of(text, fonts::NAME, window);
        let origin = origin
            .into_iter()
            .flat_map(|origin| origin.split(['/', '\\', ' ']));
        let origin = origin.filter(|part| !part.is_empty());
        let origin = origin.map(|part| Word::of(part, fonts::LABEL, window));
        Self {
            words: text.split_whitespace().map(word).chain(origin).collect(),
            gap: word("a a").width - 2. * word("a").width,
        }
    }

    pub fn width(&self) -> f32 {
        let gaps = self.words.len().saturating_sub(1) as f32 * self.gap;
        let over = self.words.last().map_or(0., |word| word.reach - word.width);
        self.words.iter().map(|word| word.width).sum::<f32>() + gaps + over
    }

    pub fn hangs(&self) -> bool {
        let mut words = self.words.iter();
        words.any(|word| word.text.contains(['g', 'j', 'p', 'q', 'y', 'Q']))
    }

    pub fn lines(&self, room: f32) -> Option<usize> {
        if self.words.iter().any(|word| word.reach > room) {
            return None;
        }
        Some(self.broken(room).len().max(1))
    }

    fn broken(&self, room: f32) -> Vec<Row> {
        let mut rows: Vec<Row> = vec![];
        let mut end = 0.;
        for word in &self.words {
            match rows.last_mut() {
                Some(row) if end + self.gap + word.reach <= room => {
                    row.push((word.clone(), end + self.gap));
                    end += self.gap + word.width;
                }
                _ => {
                    rows.push(vec![(word.clone(), 0.)]);
                    end = word.width;
                }
            }
        }
        rows
    }

    pub fn slim(&self, room: f32) -> f32 {
        let Some(lines) = self.lines(room) else {
            return room;
        };
        let (mut least, mut most) = (0., room);
        for _ in 0..12 {
            let middle = (least + most) / 2.;
            if self.lines(middle).is_some_and(|own| own <= lines) {
                most = middle;
            } else {
                least = middle;
            }
        }
        most
    }

    pub fn set(&self, room: f32, most: usize, window: &Window) -> Vec<Row> {
        if self.lines(room).is_some_and(|lines| lines <= most) {
            return self.broken(self.slim(room));
        }
        let mut rows = self.cut_to(room, window).broken(room);
        if rows.len() <= most {
            return rows;
        }
        rows.truncate(most);
        let dots = Word::of("…", fonts::NAME, window);
        let Some(row) = rows.last_mut() else {
            return rows;
        };
        while let Some((word, start)) = row.pop() {
            let left = room - start - dots.width;
            let mut text = word.text.to_string();
            while !text.is_empty() {
                let part = Word::of(&text, word.weight, window);
                if part.width <= left {
                    let end = start + part.width;
                    row.extend([(part, start), (dots, end)]);
                    return rows;
                }
                text.pop();
            }
        }
        row.push((dots, 0.));
        rows
    }

    pub fn tab(
        &self,
        title: &str,
        others: impl Iterator<Item = String>,
        room: f32,
        dots: bool,
        window: &Window,
    ) -> Row {
        let row = if dots {
            self.set(room, 1, window).pop().unwrap_or_default()
        } else {
            self.first(room, window)
        };
        if self.width() <= room {
            return row;
        }
        let prefix = row
            .iter()
            .map(|(word, _)| word.text.as_ref())
            .take_while(|word| *word != "…")
            .collect::<Vec<_>>()
            .join(" ");
        let common = others
            .filter(|other| other != title && other.starts_with(&prefix))
            .map(|other| {
                title
                    .chars()
                    .zip(other.chars())
                    .take_while(|(a, b)| a == b)
                    .map(|(c, _)| c.len_utf8())
                    .sum::<usize>()
            })
            .max()
            .unwrap_or(0);
        if common == 0 {
            return row;
        }
        let start = title
            .trim_end_matches(|c: char| c.is_ascii_digit())
            .len()
            .min(common);
        let tail = title[start..].trim_start();
        if tail.is_empty() {
            return row;
        }
        Self::of(tail, None, window).first(room, window)
    }

    pub fn first(&self, room: f32, window: &Window) -> Row {
        let rows = self.cut_to(room, window).broken(room);
        rows.into_iter().next().unwrap_or_default()
    }

    fn cut_to(&self, room: f32, window: &Window) -> Self {
        let mut words = vec![];
        for word in &self.words {
            if word.reach <= room {
                words.push(word.clone());
                continue;
            }
            let mut part = String::new();
            for letter in word.text.chars() {
                part.push(letter);
                let long = Word::of(&part, word.weight, window).reach > room;
                if long && part.chars().count() > 1 {
                    part.pop();
                    words.push(Word::of(&part, word.weight, window));
                    part = letter.into();
                }
            }
            words.push(Word::of(&part, word.weight, window));
        }
        Self {
            words,
            gap: self.gap,
        }
    }
}
