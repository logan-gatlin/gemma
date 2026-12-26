use super::{
    palette::{
        CARDBOARD, CREAM, DUSK, GREEN, INK, ORANGE, PINK, RED, ROYAL, SKY, VIOLET, YELLOW, ink,
    },
    *,
};
use gpui::PathBuilder;
use std::f32::consts::PI;

const MIDDLE: At = (50., 46.);

type At = (f32, f32);

#[derive(Clone, Copy, Default)]
struct Turn([f32; 6]);

impl Turn {
    fn at(self, (x, y): At) -> At {
        let [a, b, c, d, e, f] = self.0;
        (a * x + b * y + c, d * x + e * y + f)
    }

    fn around(self, (x, y): At, inner: [f32; 4]) -> Self {
        let [a, b, c, d] = inner;
        let turn = Turn([a, b, x - a * x - b * y, c, d, y - c * x - d * y]);
        let zero = self.at(turn.at((0., 0.)));
        let (right, down) = (self.at(turn.at((1., 0.))), self.at(turn.at((0., 1.))));
        Turn([
            right.0 - zero.0,
            down.0 - zero.0,
            zero.0,
            right.1 - zero.1,
            down.1 - zero.1,
            zero.1,
        ])
    }
}

#[derive(Default)]
pub(super) struct Sheet {
    turn: Turn,
    on: u32,
    shapes: Vec<(Vec<Pos>, u32)>,
}

impl Sheet {
    pub fn add(&mut self, color: u32, points: Vec<Pos>) {
        self.shapes.push((points, color));
    }

    pub fn round(&mut self, color: u32, middle: Pos, r: f32) {
        let around = Self::arc((0., 0.), r, 0., 352.5);
        self.add(color, around.map(|(x, y)| middle + pos(x, y)).collect());
    }

    pub fn picture(&mut self, art: Art, middle: Pos, scale: f32, lit: f32, on: u32) {
        let (x, y) = (f32::from(middle.x), f32::from(middle.y));
        let corner = (x - scale * MIDDLE.0, y - scale * MIDDLE.1);
        self.turn = Turn([scale, 0., corner.0, 0., scale, corner.1]);
        self.on = on;
        art.draw(self, lit);
    }

    pub fn paint(&self, clear: f32, window: &mut Window) {
        for (points, color) in &self.shapes {
            let mut path = PathBuilder::fill();
            path.add_polygon(points, true);
            if let Ok(path) = path.build() {
                window.paint_path(path, gpui::Hsla::from(rgb(*color)).opacity(clear));
            }
        }
    }

    fn shape(&mut self, color: u32, points: impl IntoIterator<Item = At>) {
        let points = points.into_iter().map(|at| {
            let (x, y) = self.turn.at(at);
            pos(x, y)
        });
        let points = points.collect();
        let color = match color {
            _ if color == self.on => ink(color),
            _ => color,
        };
        self.shapes.push((points, color));
    }

    fn under(&mut self, turn: Turn, draw: impl FnOnce(&mut Self)) {
        let kept = std::mem::replace(&mut self.turn, turn);
        draw(self);
        self.turn = kept;
    }

    fn moved(&mut self, x: f32, y: f32, draw: impl FnOnce(&mut Self)) {
        let (zero, to) = (self.turn.at((0., 0.)), self.turn.at((x, y)));
        let mut turn = self.turn;
        turn.0[2] += to.0 - zero.0;
        turn.0[5] += to.1 - zero.1;
        self.under(turn, draw);
    }

    fn turned(&mut self, degrees: f32, around: At, draw: impl FnOnce(&mut Self)) {
        let (sin, cos) = degrees.to_radians().sin_cos();
        self.under(self.turn.around(around, [cos, -sin, sin, cos]), draw);
    }

    fn leaned(&mut self, lean: f32, low: f32, foot: f32, draw: impl FnOnce(&mut Self)) {
        let turn = self.turn.around((0., foot), [1., -lean, 0., low]);
        self.under(turn, draw);
    }

    fn arc((x, y): At, r: f32, from: f32, to: f32) -> impl Iterator<Item = At> {
        let steps = ((to - from).abs() / 7.5).ceil().max(1.);
        (0..=steps as usize).map(move |n| {
            let (sin, cos) = (from + (to - from) * n as f32 / steps)
                .to_radians()
                .sin_cos();
            (x + cos * r, y + sin * r)
        })
    }

    fn disc(&mut self, color: u32, middle: At, r: f32) {
        self.shape(color, Self::arc(middle, r, 0., 352.5));
    }

    fn slice(&mut self, color: u32, middle: At, r: f32, from: f32, to: f32) {
        self.shape(
            color,
            [middle].into_iter().chain(Self::arc(middle, r, from, to)),
        );
    }

    fn ring(&mut self, color: u32, middle: At, (inner, outer): At, from: f32, to: f32) {
        let around = Self::arc(middle, outer, from, to);
        self.shape(color, around.chain(Self::arc(middle, inner, to, from)));
    }

    fn bar(&mut self, color: u32, [x, y, w, h]: [f32; 4], r: f32) {
        if r <= 0. {
            return self.shape(color, [(x, y), (x + w, y), (x + w, y + h), (x, y + h)]);
        }
        let corners = [
            ((x + w - r, y + r), -90.),
            ((x + w - r, y + h - r), 0.),
            ((x + r, y + h - r), 90.),
            ((x + r, y + r), 180.),
        ];
        let around = corners.into_iter();
        self.shape(
            color,
            around.flat_map(|(at, from)| Self::arc(at, r, from, from + 90.)),
        );
    }

    fn plus(&mut self, color: u32, (x, y): At, long: f32, wide: f32) {
        self.bar(color, [x - wide / 2., y - long / 2., wide, long], 0.);
        self.bar(color, [x - long / 2., y - wide / 2., long, wide], 0.);
    }
}

pub(super) fn picture(art: Art, size: f32) -> impl IntoElement {
    let paint = move |bounds: Bounds<Pixels>, (), window: &mut Window, _: &mut gpui::App| {
        let mut sheet = Sheet::default();
        let middle = bounds.center();
        sheet.picture(art, middle, size / 100., 0., CREAM);
        sheet.paint(1., window);
    };
    canvas(|_, _, _| (), paint).flex_none().size(px(size))
}

pub(super) fn paper_folder(size: f32) -> impl IntoElement {
    let paint = move |bounds: Bounds<Pixels>, (), window: &mut Window, _: &mut gpui::App| {
        let mut sheet = Sheet::default();
        let scale = size / 80.;
        let corner = bounds.center() - pos(40. * scale, 31. * scale);
        let mut cut = |color, points: &[At]| {
            let points = points.iter();
            let points = points.map(|(x, y)| corner + pos(x * scale, y * scale));
            sheet.add(color, points.collect());
        };
        let front = [(0., 21.), (80., 21.), (75., 60.), (5., 60.)];
        cut(DUSK, &front.map(|(x, y)| (x, y + 4.)));
        cut(
            CARDBOARD,
            &[
                (4., 1.),
                (31., 1.),
                (40., 11.),
                (76., 11.),
                (76., 40.),
                (4., 40.),
            ],
        );
        cut(CREAM, &front);
        sheet.paint(1., window);
    };
    canvas(|_, _, _| (), paint).flex_none().size(px(size))
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Art {
    Undo,
    Redo,
    Paste,
    Copy,
    Cut,
    Duplicate,
    Plus,
    Library,
    Folder,
    Play,
    Pause,
    Clock,
    Dots,
    Save,
    SaveAs,
    Sheet,
    Words,
    Open,
    Cable,
    Port(u32),
    Rename,
    Film,
    Picture,
    Stop,
    Export,
    Start,
    Step,
    End(bool),
    Gauge(i8),
    Bars(u8),
    Replace,
    Code,
    Group,
    Ungroup,
    Enter,
    Leave,
    Bin,
    Settings,
    Factory,
    More,
    Package,
    Globe,
    Update,
    Tree,
    Version,
    Plug,
    Unplug,
    Find,
    Screen,
    Home,
    Radio,
    Insert,
    Panel,
    Off,
    Canvas,
    Card,
    Move,
    Bigger,
    Smaller,
    Tidy,
    Line(i16),
    Letter,
    Bud,
}

impl Art {
    fn draw(self, on: &mut Sheet, h: f32) {
        match self {
            Self::Bud => {
                let long = 18. * h;
                for n in 0..13 {
                    on.turned(360. / 13. * n as f32, MIDDLE, |on| {
                        let drop = (0..24).map(|at| {
                            let (sin, cos) = (at as f32 * PI / 12.).sin_cos();
                            let far = 0.5 - 0.5 * cos;
                            let wide = 5.2 * sin * (0.55 + 0.45 * far);
                            (MIDDLE.0 + 24. + long * far, MIDDLE.1 + wide)
                        });
                        on.shape(YELLOW, drop);
                    });
                }
                for n in 0..14 {
                    let far = (n as f32 + 0.3) / 14.;
                    let (sin, cos) = (n as f32 * 2.4).sin_cos();
                    let r = (13. + 6. * h) * far.sqrt();
                    let color = if far > 0.3 { ORANGE } else { RED };
                    on.disc(color, (MIDDLE.0 + r * cos, MIDDLE.1 + r * sin), 2.9);
                }
            }
            Self::Radio => {
                for (r, wide) in [(18., 6.), (30., 5.5)] {
                    let r = r + 2. * h;
                    for middle in [0., 180.] {
                        on.ring(RED, (50., 38.), (r - wide, r), middle - 48., middle + 48.);
                    }
                }
                on.shape(
                    INK,
                    [
                        (50., 34.),
                        (37., 78.),
                        (46., 78.),
                        (50., 60.),
                        (54., 78.),
                        (63., 78.),
                    ],
                );
                on.disc(INK, (50., 38.), 7.);
            }
            Self::Insert => {
                on.bar(INK, [12., 42., 76., 8.], 0.);
                on.bar(ROYAL, [31. - h, 27. - h, 38. + 2. * h, 38. + 2. * h], 6.);
            }
            Self::Undo | Self::Redo | Self::Update => {
                let (way, color) = match self {
                    Self::Undo => (1., RED),
                    Self::Redo => (-1., ROYAL),
                    _ => (-1., GREEN),
                };
                on.turned(-70. * way * h, MIDDLE, |on| {
                    let (from, to) = if way > 0. { (-90., 163.) } else { (17., 270.) };
                    on.ring(color, MIDDLE, (17., 31.), from, to);
                    on.shape(INK, [(50., 5.), (50., 39.), (50. - 25. * way, 22.)]);
                });
            }
            Self::Paste => {
                on.bar(ROYAL, [24., 12., 34., 44.], 4.);
                on.moved(5. * h, 4. * h, |on| {
                    on.turned(7. * h, (56., 48.), |on| {
                        on.bar(CREAM, [39., 25., 34., 46.], 4.);
                        on.bar(INK, [47., 37., 18., 5.], 0.);
                        on.bar(INK, [47., 48., 12., 5.], 0.);
                    });
                });
            }
            Self::Copy => {
                on.bar(CREAM, [22., 12., 36., 46.], 4.);
                on.moved(7. * h, 5. * h, |on| {
                    on.bar(RED, [40., 28., 36., 46.], 4.);
                    on.disc(CREAM, (58., 51.), 9.);
                });
            }
            Self::Cut => {
                for (side, color) in [(-1., ROYAL), (1., CREAM)] {
                    on.turned(side * (24. - 16. * h), (50., 44.), |on| {
                        on.shape(
                            INK,
                            [(46., 48.), (46., 8.), (50., 4.), (54., 8.), (54., 48.)],
                        );
                        on.ring(color, (50., 64.), (6., 13.), 0., 360.);
                    });
                }
                on.disc(RED, (50., 44.), 4.);
            }
            Self::Duplicate => {
                on.bar(YELLOW, [16., 16., 42., 38.], 7.);
                on.disc(INK, (37., 35.), 8.);
                on.moved(7. * h, 5. * h, |on| {
                    on.bar(CREAM, [38., 34., 42., 38.], 7.);
                    on.disc(RED, (59., 53.), 8.);
                });
            }
            Self::Plus => {
                on.disc(CREAM, (50., 47.), 31. + 4. * h);
                on.turned(90. * h, (50., 47.), |on| on.plus(INK, (50., 47.), 40., 12.));
            }
            Self::Library => {
                on.moved(0., -4. * h, |on| {
                    on.slice(YELLOW, (27., 31.), 9., 180., 360.);
                    on.bar(YELLOW, [18., 31., 18., 41.], 0.);
                });
                on.moved(0., 3. * h, |on| on.bar(PINK, [39., 34., 16., 38.], 0.));
                on.turned(13. * h, (76., 72.), |on| {
                    on.bar(RED, [58., 24., 18., 48.], 0.);
                    on.disc(CREAM, (67., 34.), 4.5);
                });
            }
            Self::Folder => {
                on.shape(
                    INK,
                    [
                        (18., 20.),
                        (42., 20.),
                        (49., 29.),
                        (82., 29.),
                        (82., 71.),
                        (18., 71.),
                    ],
                );
                on.disc(CREAM, (62., 28. - 6. * h), 9. + 3. * h);
                on.leaned(0.18 * h, 1. - 0.22 * h, 71., |on| {
                    on.shape(RED, [(18., 71.), (26., 39.), (90., 39.), (82., 71.)]);
                });
            }
            Self::Open => {
                on.shape(
                    ROYAL,
                    [
                        (14., 24.),
                        (40., 24.),
                        (46., 32.),
                        (78., 32.),
                        (78., 74.),
                        (14., 74.),
                    ],
                );
                on.leaned(0.21 * h, 1. - 0.2 * h, 74., |on| {
                    on.shape(CREAM, [(14., 74.), (26., 40.), (88., 40.), (76., 74.)]);
                });
            }
            Self::Play => {
                on.slice(INK, MIDDLE, 30., 90., 270.);
                on.moved(8. * h, 0., |on| {
                    on.shape(YELLOW, [(36., 16.), (84., 46.), (36., 76.)]);
                });
            }
            Self::Pause => {
                on.bar(YELLOW, [26., 17. - 5. * h, 18., 56.], 0.);
                on.bar(PINK, [56., 17. + 5. * h, 18., 56.], 0.);
            }
            Self::Clock => {
                let middle = (50., 45.);
                on.disc(INK, middle, 35.);
                on.disc(YELLOW, middle, 27.);
                on.turned(120. + 60. * h, middle, |on| {
                    on.bar(RED, [46., 27., 8., 20.], 4.);
                });
                on.turned(360. * h, middle, |on| {
                    on.bar(INK, [46.5, 22., 7., 25.], 3.5);
                });
                on.disc(INK, middle, 5.);
            }
            Self::Dots => {
                for n in 0..9 {
                    let (x, y) = (n % 3, n / 3);
                    let lit = h > 0.02 && ((x + y) as f32) < h * 5.2;
                    let color = [RED, ROYAL, GREEN][(x + y) % 3];
                    let at = (29. + 21. * x as f32, 24. + 21. * y as f32);
                    let (color, r) = if lit { (color, 9.5) } else { (INK, 6.5) };
                    on.disc(color, at, r);
                }
            }
            Self::Save | Self::SaveAs => {
                on.shape(
                    INK,
                    [
                        (18., 48.),
                        (34., 48.),
                        (34., 62.),
                        (66., 62.),
                        (66., 48.),
                        (82., 48.),
                        (82., 74.),
                        (18., 74.),
                    ],
                );
                on.moved(0., 6. * h, |on| {
                    on.shape(
                        YELLOW,
                        [
                            (42., 12.),
                            (58., 12.),
                            (58., 36.),
                            (72., 36.),
                            (50., 58.),
                            (28., 36.),
                            (42., 36.),
                        ],
                    );
                });
                if self == Self::SaveAs {
                    on.turned(90. * h, (78., 22.), |on| {
                        on.plus(CREAM, (78., 22.), 24., 8.)
                    });
                }
            }
            Self::Export => {
                on.shape(
                    ROYAL,
                    [
                        (18., 44.),
                        (32., 44.),
                        (32., 62.),
                        (68., 62.),
                        (68., 44.),
                        (82., 44.),
                        (82., 76.),
                        (18., 76.),
                    ],
                );
                on.moved(0., -7. * h, |on| {
                    on.shape(RED, [(50., 8.), (72., 32.), (28., 32.)]);
                    on.bar(RED, [42., 31., 16., 24.], 0.);
                });
            }
            Self::Sheet | Self::Words => {
                on.shape(
                    CREAM,
                    [(26., 10.), (60., 10.), (76., 26.), (76., 76.), (26., 76.)],
                );
                on.shape(YELLOW, [(60., 10.), (76., 26.), (60., 26.)]);
                if self == Self::Words {
                    for (y, wide) in [(34., 24. + 10. * h), (47., 34.), (60., 26. + 8. * h)] {
                        on.bar(INK, [34., y, wide, 6.], 0.);
                    }
                    return;
                }
                on.turned(90. * h, (51., 51.), |on| on.plus(INK, (51., 51.), 30., 10.));
            }
            Self::Cable => on.turned(-32., MIDDLE, |on| {
                on.bar(INK, [20., 40., 60., 10.], 0.);
                for (x, color) in [(16., RED), (84., ROYAL)] {
                    on.disc(INK, (x, 45.), 17.);
                    on.disc(color, (x, 45.), 9.);
                }
            }),
            Self::Port(color) => {
                on.disc(color, MIDDLE, 36.);
                on.disc(INK, MIDDLE, 24.);
            }
            Self::Home => {
                for (n, color) in [ROYAL, RED, YELLOW, VIOLET].into_iter().enumerate() {
                    let [x, y] = [n % 2, n / 2].map(|n| 2. * n as f32 - 1.);
                    let far = 16.5 + 3. * h;
                    let at = [50. + far * x - 13.5, 46. + far * y - 13.5, 27., 27.];
                    on.bar(color, at, 5.);
                }
            }
            Self::Rename => on.turned(-8. * h, (22., 74.), |on| {
                on.shape(
                    ROYAL,
                    [(22., 74.), (27., 54.), (65., 16.), (80., 31.), (42., 69.)],
                );
                on.shape(INK, [(22., 74.), (27., 54.), (42., 69.)]);
                on.shape(RED, [(57., 24.), (65., 16.), (80., 31.), (72., 39.)]);
            }),
            Self::Film => {
                on.bar(INK, [16., 16., 68., 58.], 3.);
                for n in 0..4 {
                    let x = 22. + 16. * n as f32 - (16. * h).rem_euclid(16.);
                    let x = x.max(18.);
                    on.bar(CREAM, [x, 21., 8., 8.], 0.);
                    on.bar(CREAM, [x, 61., 8., 8.], 0.);
                }
                on.disc(RED, (50., 45.), 11.);
            }
            Self::Picture => {
                on.bar(CREAM, [14., 16., 72., 58.], 4.);
                on.disc(RED, (66., 36. - 5. * h), 8. + 2. * h);
                on.shape(ROYAL, [(20., 68.), (40., 34.), (60., 68.)]);
                on.shape(INK, [(46., 68.), (62., 48.), (80., 68.)]);
            }
            Self::Stop => {
                let m = 4. * h;
                on.bar(CREAM, [26. - m, 22. - m, 48. + 2. * m, 48. + 2. * m], 6.);
                on.bar(RED, [40., 36., 20., 20.], 0.);
            }
            Self::Start => {
                on.bar(ROYAL, [20., 18., 13., 54.], 0.);
                on.moved(-5. * h, 0., |on| {
                    on.shape(RED, [(82., 18.), (82., 72.), (38., 45.)]);
                });
            }
            Self::Step => {
                on.moved(8. * h, 0., |on| {
                    on.shape(YELLOW, [(18., 18.), (60., 45.), (18., 72.)]);
                });
                on.bar(INK, [68., 18., 13., 54.], 0.);
            }
            Self::End(last) => {
                let place = |x: f32, wide: f32| if last { 100. - x - wide } else { x };
                on.bar(INK, [place(40., 48.), 41., 48., 9.], 0.);
                on.bar(INK, [place(10., 34.), 16., 34., 59.], 6.);
                on.bar(CREAM, [place(16., 22.), 29., 22., 40.], 3.);
                let tip = if last { 1. } else { -1. };
                on.moved(6. * h * tip, 0., |on| {
                    let points = [(-14., 0.), (12., -19.), (12., 19.)];
                    on.shape(RED, points.map(|(x, y)| (50. - (x + 12.) * tip, 45.5 + y)));
                });
            }
            Self::Gauge(way) => {
                let middle = (50., 60.);
                on.slice(INK, middle, 38., 180., 360.);
                let parts = [(180., PINK), (240., CREAM), (300., YELLOW)];
                for (from, color) in parts {
                    on.ring(color, middle, (22., 32.), from + 4., from + 56.);
                }
                let way = f32::from(way);
                let lean = way * (34. + 26. * h);
                on.turned(lean, middle, |on| {
                    on.shape(RED, [(45., 60.), (50., 24.), (55., 60.)]);
                });
                on.disc(RED, middle, 8.);
            }
            Self::Bars(count) => {
                let wide = 60. / f32::from(count);
                for n in 0..count {
                    let n = f32::from(n);
                    let high = 46. * (0.45 + 0.55 * (n * 1.3 + 1. + 3. * h).sin().abs());
                    let color = if count % 2 == 0 { ROYAL } else { RED };
                    on.bar(color, [20. + n * wide, 70. - high, wide * 0.62, high], 0.);
                }
            }
            Self::Replace => {
                for (color, way) in [(ROYAL, 1.), (RED, -1.)] {
                    on.turned(if way > 0. { 0. } else { 180. }, (50., 46.), |on| {
                        on.moved(6. * h, 0., |on| {
                            on.bar(color, [18., 22., 40., 12.], 0.);
                            on.shape(color, [(56., 10.), (80., 28.), (56., 46.)]);
                        });
                    });
                }
            }
            Self::Code => {
                for (color, turn) in [(YELLOW, 0.), (PINK, 180.)] {
                    on.turned(turn, (50., 46.), |on| {
                        on.moved(-6. * h, 0., |on| {
                            let left = [
                                (32., 18.),
                                (40., 28.),
                                (24., 46.),
                                (40., 64.),
                                (32., 74.),
                                (6., 46.),
                            ];
                            on.shape(color, left);
                        });
                    });
                }
                on.shape(CREAM, [(54., 14.), (64., 14.), (46., 78.), (36., 78.)]);
            }
            Self::Group | Self::Ungroup => {
                let out = if self == Self::Group {
                    -5. * h
                } else {
                    5. + 5. * h
                };
                if self == Self::Group {
                    on.bar(INK, [14., 12., 72., 68.], 12.);
                } else {
                    on.moved(-out, 0., |on| on.bar(INK, [18., 14., 30., 64.], 8.));
                    on.moved(out, 0., |on| on.bar(INK, [52., 14., 30., 64.], 8.));
                }
                on.disc(RED, (33. - out, 46.), 11.);
                on.bar(YELLOW, [57. + out, 24., 19., 19.], 0.);
                on.shape(
                    PINK,
                    [(66.5 + out, 49.), (78. + out, 70.), (55. + out, 70.)],
                );
            }
            Self::Enter | Self::Leave => {
                on.shape(INK, [(50., 12.), (84., 12.), (84., 80.), (50., 80.)]);
                on.shape(CREAM, [(50., 12.), (72., 22.), (72., 70.), (50., 80.)]);
                let turn = if self == Self::Enter { 0. } else { 180. };
                on.turned(turn, (36., 46.), |on| {
                    on.moved(8. * h, 0., |on| {
                        on.bar(YELLOW, [10., 40., 26., 12.], 0.);
                        on.shape(YELLOW, [(34., 28.), (62., 46.), (34., 64.)]);
                    });
                });
            }
            Self::Bin => {
                on.shape(INK, [(26., 34.), (74., 34.), (69., 80.), (31., 80.)]);
                on.bar(RED, [40., 43., 5., 28.], 0.);
                on.bar(RED, [55., 43., 5., 28.], 0.);
                on.turned(-20. * h, (22., 30.), |on| {
                    on.bar(CREAM, [20., 20., 60., 10.], 2.);
                    on.bar(CREAM, [41., 11., 18., 10.], 2.);
                });
            }
            Self::Settings => {
                let ways = [
                    (26., 34., 30., RED),
                    (46., 64., -28., ROYAL),
                    (66., 40., 22., GREEN),
                ];
                for (y, x, far, color) in ways {
                    on.bar(INK, [16., y - 3.5, 68., 7.], 3.);
                    on.disc(color, (x + far * h, y), 9.5);
                }
            }
            Self::Factory => {
                on.disc(CREAM, (70., 14. - 4. * h), 5. + 3. * h);
                on.disc(CREAM, (60., 17. - 2. * h), 4. + 2. * h);
                on.bar(RED, [62., 24., 13., 30.], 0.);
                on.shape(
                    INK,
                    [
                        (16., 78.),
                        (16., 46.),
                        (36., 32.),
                        (36., 46.),
                        (56., 32.),
                        (56., 46.),
                        (84., 46.),
                        (84., 78.),
                    ],
                );
                for x in [24., 45., 66.] {
                    on.bar(YELLOW, [x, 56., 11., 11.], 0.);
                }
            }
            Self::More => {
                for (n, color) in [RED, YELLOW, SKY].into_iter().enumerate() {
                    let n = n as f32;
                    let up = 10. * (h * 3.1 - 0.9 * n).sin().max(0.) * h;
                    on.disc(color, (26. + 24. * n, 46. - up), 10.);
                }
            }
            Self::Package => {
                on.bar(INK, [20., 36., 60., 42.], 2.);
                on.bar(YELLOW, [44., 36., 12., 18.], 0.);
                on.turned(-26. * h, (20., 36.), |on| {
                    on.bar(RED, [18., 22., 31., 14.], 0.)
                });
                on.turned(26. * h, (80., 36.), |on| {
                    on.bar(CREAM, [51., 22., 31., 14.], 0.)
                });
            }
            Self::Globe => {
                let middle = (50., 46.);
                on.disc(ROYAL, middle, 34.);
                for wide in [15. + 10. * h, 15. - 10. * h] {
                    let half = |wide: f32, from, to| {
                        let arc = Sheet::arc((0., 0.), 1., from, to);
                        arc.map(move |(x, y)| (50. + wide * x, 46. + 33. * y))
                    };
                    for (from, to) in [(-90., 90.), (90., 270.)] {
                        let inner = half((wide - 4.).max(0.), to, from);
                        on.shape(CREAM, half(wide.max(2.), from, to).chain(inner));
                    }
                }
                for (y, half) in [(30., 29.), (46., 33.), (62., 29.)] {
                    on.bar(CREAM, [50. - half, y - 2., 2. * half, 4.], 0.);
                }
            }
            Self::Tree => {
                on.shape(INK, [(47., 24.), (53., 24.), (84., 66.), (16., 66.)]);
                on.disc(RED, (50., 22. - 4. * h), 12.);
                for (x, color) in [(22., YELLOW), (50., SKY), (78., PINK)] {
                    on.disc(color, (x, 68. + 3. * h), 10.);
                }
            }
            Self::Version => on.turned(-14. * h, (32., 30.), |on| {
                on.shape(
                    INK,
                    [(18., 16.), (50., 16.), (84., 50.), (54., 80.), (18., 46.)],
                );
                on.disc(YELLOW, (33., 31.), 7.);
            }),
            Self::Plug => {
                on.bar(RED, [44., 56., 12., 26.], 0.);
                on.moved(0., -6. * h, |on| {
                    on.bar(CREAM, [36., 10., 8., 22.], 0.);
                    on.bar(CREAM, [56., 10., 8., 22.], 0.);
                    on.bar(INK, [26., 28., 48., 20.], 0.);
                    on.slice(INK, (50., 47.), 24., 0., 180.);
                });
            }
            Self::Unplug => {
                let gap = 5. + 5. * h;
                on.moved(-gap, 0., |on| {
                    on.bar(INK, [6., 41., 16., 10.], 0.);
                    on.bar(CREAM, [20., 30., 22., 32.], 5.);
                    on.bar(INK, [42., 35., 9., 6.], 0.);
                    on.bar(INK, [42., 51., 9., 6.], 0.);
                });
                on.moved(gap, 0., |on| {
                    on.bar(INK, [78., 41., 16., 10.], 0.);
                    on.bar(YELLOW, [56., 28., 24., 36.], 5.);
                });
            }
            Self::Find => on.turned(-14. * h, (42., 40.), |on| {
                on.turned(45., (42., 40.), |on| {
                    on.bar(INK, [66., 34., 32., 12.], 4.);
                });
                on.disc(INK, (42., 40.), 27.);
                on.disc(CREAM, (42., 40.), 19.);
                on.ring(YELLOW, (42., 40.), (9., 14.), 190., 270.);
            }),
            Self::Panel | Self::Off => {
                let lifts = f32::from(u8::from(self == Self::Panel)) * h;
                on.slice(YELLOW, (48., 44.), 34., 180., 270.);
                on.disc(ROYAL, (31., 65. + 2. * lifts), 17.);
                on.slice(PINK, (52., 48.), 34. + 3. * lifts, 0., 90.);
                let block = |on: &mut Sheet| {
                    let round = Sheet::arc((68., 26.), 16., -90., 0.);
                    let rest = [(84., 44.), (52., 44.), (52., 10.)];
                    on.shape(RED, round.chain(rest));
                };
                if self == Self::Panel {
                    on.moved(0., -3. * h, block);
                } else {
                    on.moved(10. * h, -9. * h, |on| on.turned(14. * h, (68., 27.), block));
                }
            }
            Self::Canvas => {
                on.bar(YELLOW, [40., 26., 33., 6.], 0.);
                on.bar(YELLOW, [67., 26., 6., 26.], 0.);
                on.moved(-3. * h, -2. * h, |on| {
                    on.bar(INK, [12., 14., 34., 30.], 5.);
                    on.disc(SKY, (29., 29.), 8.);
                });
                on.moved(3. * h, 2. * h, |on| {
                    on.bar(RED, [53., 48., 34., 30.], 5.);
                    on.disc(CREAM, (70., 63.), 8.);
                });
            }
            Self::Card => {
                let y = -3. * h;
                on.bar(INK, [16., 14. + y, 68., 62.], 9.);
                on.bar(CREAM, [22., 30. + y, 56., 40.], 4.);
                on.disc(RED, (28., 22. + y), 5.);
                on.disc(ROYAL, (40., 50. + y), 10.);
                on.bar(ORANGE, [56., 43. + y, 16., 14.], 2.);
            }
            Self::Move => {
                for (color, turn) in [(RED, 0.), (ROYAL, 90.), (RED, 180.), (ROYAL, 270.)] {
                    on.turned(turn, (50., 46.), |on| {
                        let y = -5. * h;
                        on.shape(color, [(50., 6. + y), (65., 24. + y), (35., 24. + y)]);
                    });
                }
                on.disc(INK, (50., 46.), 13.);
            }
            Self::Bigger => {
                on.disc(CREAM, (50., 46.), 25. + 8. * h);
                let far = 4. * h;
                on.shape(
                    RED,
                    [(78., 14.), (84., 42.), (56., 14.)].map(|(x, y)| (x + far, y - far)),
                );
                on.shape(
                    RED,
                    [(22., 78.), (16., 50.), (44., 78.)].map(|(x, y)| (x - far, y + far)),
                );
            }
            Self::Smaller => {
                on.disc(CREAM, (50., 46.), 16. - 4. * h);
                let near = 4. * h;
                let shapes = [
                    [(60., 36.), (60., 12.), (84., 36.)].map(|(x, y)| (x - near, y + near)),
                    [(40., 56.), (40., 80.), (16., 56.)].map(|(x, y)| (x + near, y - near)),
                ];
                for shape in shapes {
                    on.shape(ROYAL, shape);
                }
            }
            Self::Line(way) if way % 180 == 0 => {
                for y in [14., 64.] {
                    on.bar(INK, [18., y, 64., 12.], 0.);
                }
                on.turned(way.into(), (50., 45.), |on| {
                    on.moved(6. * h, 0., |on| {
                        on.bar(RED, [22., 40., 32., 10.], 0.);
                        on.shape(RED, [(52., 31.), (76., 45.), (52., 59.)]);
                    });
                });
            }
            Self::Line(way) => on.turned(f32::from(way) - 90., MIDDLE, |on| {
                on.bar(INK, [16., 12., 68., 12.], 0.);
                on.moved(0., 6. * h, |on| {
                    on.bar(RED, [44., 30., 12., 24.], 0.);
                    on.shape(RED, [(32., 52.), (68., 52.), (50., 76.)]);
                });
            }),
            Self::Letter => {
                let high = 6. * h;
                on.shape(
                    ROYAL,
                    [
                        (41., 14. - high),
                        (59., 14. - high),
                        (84., 78.),
                        (68., 78.),
                        (50., 32. - high),
                        (32., 78.),
                        (16., 78.),
                    ],
                );
                on.bar(RED, [36., 54. - high / 2., 28., 10.], 0.);
            }
            Self::Tidy => {
                on.bar(ROYAL, [18., 14., 29., 29.], 4.);
                on.bar(CREAM, [53., 14., 29., 29.], 4.);
                on.bar(YELLOW, [18., 49., 29., 29.], 4.);
                let off = 1. - h;
                on.moved(5. * off, 5. * off, |on| {
                    on.turned(18. * off, (67.5, 63.5), |on| {
                        on.bar(RED, [53., 49., 29., 29.], 4.)
                    });
                });
            }
            Self::Screen => {
                on.bar(INK, [40., 60., 20., 14.], 0.);
                on.bar(INK, [28., 72., 44., 7.], 2.);
                on.bar(INK, [12., 14., 76., 50.], 5.);
                on.bar(SKY, [19., 21., 62., 36.], 0.);
                on.slice(YELLOW, (50., 57.), 12. + 8. * h, 180., 360.);
            }
        }
    }
}
