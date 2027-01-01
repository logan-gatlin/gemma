use super::{Drag, Editor, Tabs, controls::Gesture, motion, view::frame::on_rim};
use crate::settings;
use gpui::{App, CursorPictures, CursorStyle, MouseButton, WeakEntity};
use image::ImageFormat;
use std::{
    cell::RefCell,
    collections::HashMap,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

const PACK: &[u8] = include_bytes!("../../assets/glove");
const ROOM: [u32; 2] = [48, 60];
const POINT: [u32; 2] = [12, 24];
const POSES: usize = 8;
const BETWEEN: usize = 5;
const TURNS: usize = 49;
const TURN: f32 = 2.5;
const FARTHEST: f32 = TURN * (TURNS / 2) as f32;
const COUNT: usize = POSES + POSES * (POSES - 1) / 2 * BETWEEN + TURNS;
const FRAME: Duration = Duration::from_micros(16_667);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Pose {
    Point,
    Press,
    Open,
    Pinch,
    Fist,
    Round,
    Write,
    Turn,
}

pub(super) const KNOB: CursorStyle = CursorStyle::Picture(Pose::Round as u16);

fn packed(picture: usize) -> &'static [u8] {
    let (sizes, _) = PACK.as_chunks::<4>();
    let mut sizes = sizes[..COUNT]
        .iter()
        .map(|n| u32::from_le_bytes(*n) as usize);
    let start = 4 * COUNT + sizes.by_ref().take(picture).sum::<usize>();
    &PACK[start..start + sizes.next().expect("a picture")]
}

fn shares(count: u32, step: f32, hot: f32, from: f32, most: u32) -> Vec<Vec<(usize, f32)>> {
    let shares = (0..count).map(|at| {
        let middle = (at as f32 + 0.5 - hot) * step + from;
        let half = step.max(1.) / 2.;
        let [low, high] = [middle - half, middle + half];
        let part = |n: u32| {
            let share = high.min(n as f32 + 1.) - low.max(n as f32);
            (share > 0.).then_some((n as usize, share / (2. * half)))
        };
        let ends = [low.floor(), high.ceil()].map(|n| n.clamp(0., most as f32) as u32);
        (ends[0]..ends[1]).filter_map(part).collect()
    });
    shares.collect()
}

fn draw(picture: u16, scale: f32, hot: [f32; 2], [width, height]: [u32; 2]) -> Vec<u8> {
    let picture = image::load_from_memory_with_format(packed(picture.into()), ImageFormat::WebP);
    let picture = picture.expect("a picture of the glove").into_rgba8();
    let dense = picture.width() as f32 / ROOM[0] as f32;
    let across = |count, at: usize, most| {
        shares(
            count,
            dense / scale,
            hot[at],
            POINT[at] as f32 * dense,
            most,
        )
    };
    let columns = across(width, 0, picture.width());
    let rows = across(height, 1, picture.height());
    let (pixels, _) = picture.as_raw().as_chunks::<4>();
    let lines = pixels.chunks_exact(picture.width() as usize).map(|line| {
        let line = line.iter().map(|pixel| {
            let [red, green, blue, alpha] = pixel.map(f32::from);
            let share = alpha / 255.;
            [red * share, green * share, blue * share, alpha]
        });
        let line = line.collect::<Vec<_>>();
        let sums = columns.iter().map(|column| {
            let shares = column
                .iter()
                .map(|&(at, share)| line[at].map(|n| n * share));
            shares.fold([0.; 4], |sum: [f32; 4], n| {
                [0, 1, 2, 3].map(|i| sum[i] + n[i])
            })
        });
        sums.collect::<Vec<_>>()
    });
    let lines = lines.collect::<Vec<_>>();
    let mut drawn = Vec::with_capacity((width * height * 4) as usize);
    let mut line = vec![[0.; 4]; width as usize];
    for row in &rows {
        line.fill([0.; 4]);
        for &(at, share) in row {
            let pixels = line.as_flattened_mut().iter_mut();
            let more = lines[at].as_flattened().iter();
            pixels.zip(more).for_each(|(sum, n)| *sum += share * n);
        }
        drawn.extend(line.iter().flat_map(|&[red, green, blue, alpha]| {
            let plain = if alpha > 0. { 255. / alpha } else { 0. };
            [red * plain, green * plain, blue * plain, alpha].map(|n| (n + 0.5) as u8)
        }));
    }
    drawn
}

fn between(from: Pose, to: Pose, step: usize) -> usize {
    let (from, to) = (from as usize, to as usize);
    let (low, high) = (from.min(to), from.max(to));
    let pair = low * (2 * POSES - low - 1) / 2 + high - low - 1;
    let step = if from < to { step } else { BETWEEN + 1 - step };
    POSES + pair * BETWEEN + step - 1
}

fn turning(turned: f32) -> usize {
    COUNT - TURNS + (turned / TURN + (TURNS / 2) as f32).round() as usize
}

impl Pose {
    fn over(style: CursorStyle) -> Self {
        use CursorStyle as Style;
        match style {
            KNOB => Self::Round,
            Style::IBeam | Style::IBeamCursorForVerticalLayout => Self::Write,
            Style::ClosedHand => Self::Fist,
            Style::OpenHand
            | Style::ResizeLeft
            | Style::ResizeRight
            | Style::ResizeLeftRight
            | Style::ResizeUp
            | Style::ResizeDown
            | Style::ResizeUpDown
            | Style::ResizeUpLeftDownRight
            | Style::ResizeUpRightDownLeft
            | Style::ResizeColumn
            | Style::ResizeRow => Self::Open,
            _ => Self::Point,
        }
    }

    fn holding(style: CursorStyle) -> Self {
        match Self::over(style) {
            Self::Point => Self::Press,
            Self::Open => Self::Pinch,
            pose => pose,
        }
    }
}

struct Glove {
    from: Pose,
    to: Pose,
    wanted: Pose,
    since: Instant,
    pressed: Option<CursorStyle>,
    knob: Option<f32>,
    turned: f32,
    behind: f32,
    moving: bool,
}

impl Glove {
    fn new() -> Self {
        Self {
            from: Pose::Point,
            to: Pose::Point,
            wanted: Pose::Point,
            since: Instant::now(),
            pressed: None,
            knob: None,
            turned: 0.,
            behind: 0.,
            moving: false,
        }
    }

    fn step(&self) -> usize {
        if self.from == self.to || !motion::enabled() {
            return BETWEEN + 1;
        }
        let step = self.since.elapsed().as_secs_f32() / FRAME.as_secs_f32();
        (step.round() as usize + 1).min(BETWEEN + 1)
    }

    fn go(&mut self, to: Pose) {
        self.wanted = to;
        if to != Pose::Turn {
            self.turned = if motion::enabled() { self.shown() } else { 0. };
            self.behind = 0.;
        }
        if self.to == to || self.turned != 0. {
            return;
        }
        let step = self.step();
        let back = step <= BETWEEN && to == self.from;
        if back || step > BETWEEN / 2 {
            self.from = self.to;
        }
        self.to = to;
        let done = if back { BETWEEN + 1 - step } else { 0 };
        self.since = Instant::now() - FRAME * done as u32;
    }

    fn turn(&mut self, knob: Option<f32>) {
        if self.wanted == Pose::Turn
            && let (Some(before), Some(knob)) = (self.knob, knob)
        {
            let turned = (self.turned + knob - before).clamp(-FARTHEST, FARTHEST);
            if self.step() <= BETWEEN {
                self.behind += turned - self.turned;
            }
            self.turned = turned;
            self.behind = self.behind.clamp(turned - FARTHEST, turned + FARTHEST);
        }
        self.knob = knob;
    }

    fn shown(&self) -> f32 {
        self.turned - self.behind
    }

    fn settle(&mut self) {
        let left = match self.wanted {
            Pose::Turn if self.step() <= BETWEEN => return,
            Pose::Turn => &mut self.behind,
            _ => &mut self.turned,
        };
        *left /= 2.;
        if left.abs() < TURN {
            *left = 0.;
        }
    }

    fn moves(&self) -> bool {
        self.wanted != self.to || self.behind != 0. || self.step() <= BETWEEN
    }

    fn picture(&self) -> usize {
        match self.step() {
            step if step <= BETWEEN => between(self.from, self.to, step),
            _ if self.to == Pose::Turn => turning(self.shown()),
            _ => self.to as usize,
        }
    }
}

fn held(editor: &Editor) -> Option<Pose> {
    match &editor.drag {
        Some(Drag::Move(_) | Drag::Create { .. } | Drag::Swap(..) | Drag::Pan { .. }) => {
            Some(Pose::Fist)
        }
        Some(Drag::Control(drag)) => match &drag.gesture {
            Gesture::Scrub { scrub, .. } if scrub.moves() => Some(Pose::Pinch),
            Gesture::Draw { draw, .. } if !draw.clicks() => Some(Pose::Pinch),
            _ => None,
        },
        Some(Drag::Marquee { .. }) => Some(Pose::Press),
        Some(Drag::Wire { .. } | Drag::Jack { .. } | Drag::Clip(_)) => Some(Pose::Pinch),
        None if editor.wire_source.is_some() => Some(Pose::Pinch),
        None => {
            let socket = editor.hovered_port.as_ref()?;
            editor.shut(socket).then_some(Pose::Point)
        }
    }
}

impl Glove {
    fn choose(&mut self, style: CursorStyle, button: Option<MouseButton>, editor: Option<&Editor>) {
        self.pressed = button.map(|_| self.pressed.unwrap_or(style));
        let pose = match (button, self.pressed) {
            (Some(MouseButton::Left), Some(KNOB)) => Pose::Turn,
            _ => editor
                .and_then(held)
                .unwrap_or(match (button, self.pressed) {
                    (Some(MouseButton::Left), Some(style)) => Pose::holding(style),
                    (Some(_), _) => Pose::Press,
                    _ => Pose::over(style),
                }),
        };
        self.turn(
            editor
                .filter(|_| pose == Pose::Turn)
                .and_then(Editor::turned),
        );
        self.go(pose);
    }
}

pub(super) struct GuestGlove {
    hand: Glove,
    pictures: HashMap<usize, Arc<gpui::RenderImage>>,
}

impl Default for GuestGlove {
    fn default() -> Self {
        Self {
            hand: Glove::new(),
            pictures: HashMap::new(),
        }
    }
}

impl GuestGlove {
    pub fn pose(
        &mut self,
        style: CursorStyle,
        button: Option<MouseButton>,
        editor: Option<&Editor>,
    ) -> bool {
        self.hand.settle();
        self.hand.choose(style, button, editor);
        self.hand.moves()
    }

    pub fn draw(&mut self, color: u32, at: super::Pos) -> gpui::Div {
        use gpui::{ParentElement, Styled, px};
        let frame = self.hand.picture();
        let image = self.pictures.entry(frame).or_insert_with(|| {
            let pixels = image::load_from_memory_with_format(packed(frame), ImageFormat::WebP);
            let mut pixels = pixels.expect("a picture of the glove").into_rgba8();
            image::imageops::flip_horizontal_in_place(&mut pixels);
            let [_, r, g, b] = color.to_be_bytes();
            for pixel in pixels.pixels_mut() {
                let [red, green, blue, alpha] = pixel.0;
                let light = f32::from(red.min(green).min(blue));
                let tint = |channel: u8, dye: u8| {
                    let cover = ((light - 38.) / 114.).clamp(0., 1.);
                    (f32::from(channel) * (1. - cover + cover * f32::from(dye) / 255.)) as u8
                };
                pixel.0 = [tint(blue, b), tint(green, g), tint(red, r), alpha];
            }
            Arc::new(gpui::RenderImage::new(vec![image::Frame::new(pixels)]))
        });
        let [width, height] = ROOM.map(|n| px(n as f32));
        let [x, y] = POINT.map(|n| px(n as f32));
        gpui::div()
            .absolute()
            .left(at.x + x - width)
            .top(at.y - y)
            .w(width)
            .h(height)
            .child(gpui::img(image.clone()).size_full())
    }
}

pub fn put_on(tabs: WeakEntity<Tabs>, cx: &mut App) {
    cx.set_cursor_pictures(CursorPictures {
        size: ROOM.map(|n| n as f32),
        hotspot: POINT.map(|n| n as f32),
        draw,
    });
    let glove = Rc::new(RefCell::new(Glove::new()));
    cx.choose_cursor(move |style, window, cx| {
        let mut hand = glove.borrow_mut();
        if !settings::hand_cursor() {
            hand.pressed = None;
            return if window.keeps_input() {
                CursorStyle::Arrow
            } else {
                style
            };
        }
        if window.keeps_input() {
            hand.pressed = None;
            return CursorStyle::Picture(Pose::Point as u16);
        }
        let button = window.held_button();
        if button.is_none() && on_rim(window.mouse_position(), window) {
            hand.pressed = None;
            return style;
        }
        let tabs = tabs.upgrade();
        let editor = tabs.as_ref().map(|tabs| tabs.read(cx).front.read(cx));
        hand.choose(style, button, editor);
        let picture = hand.picture();
        if hand.moves() && !hand.moving {
            hand.moving = true;
            let (glove, window) = (glove.clone(), window.window_handle());
            cx.spawn(async move |cx| {
                loop {
                    cx.background_executor().timer(FRAME).await;
                    glove.borrow_mut().settle();
                    let last = !glove.borrow().moves();
                    let drawn = window.update(cx, |_, window, cx| window.refresh_cursor(cx));
                    if drawn.is_err() || last {
                        glove.borrow_mut().moving = false;
                        return;
                    }
                }
            })
            .detach();
        }
        CursorStyle::Picture(picture as u16)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_picture_can_be_read_and_the_finger_and_the_pencil_touch_the_point() {
        for picture in 0..COUNT {
            let picture = image::load_from_memory_with_format(packed(picture), ImageFormat::WebP);
            let picture = picture.unwrap();
            let dense = picture.width() / ROOM[0];
            assert_eq!([picture.width(), picture.height()], ROOM.map(|n| n * dense));
        }
        for scale in [1., 1.25, 1.5, 2.] {
            let size = ROOM.map(|n| (n as f32 * scale) as u32);
            let [x, y] = POINT.map(|n| (n as f32 * scale).round() as u32);
            for pose in [Pose::Point, Pose::Write] {
                let drawn = draw(pose as u16, scale, [x as f32, y as f32], size);
                let covered = |x: u32, y: u32| drawn[(y * size[0] + x) as usize * 4 + 3];
                assert!(covered(x + 1, y + 1) > 128, "{pose:?} at {scale}");
                assert!(covered(x - 3, y - 3) < 32, "{pose:?} at {scale}");
            }
        }
    }

    #[test]
    fn a_quick_turn_is_made_up_for_once_the_hand_has_changed() {
        let mut glove = Glove::new();
        assert_eq!(glove.picture(), Pose::Point as usize);
        glove.turn(Some(0.));
        glove.go(Pose::Turn);
        glove.turn(Some(45.));
        assert_eq!(glove.shown(), 0.);
        glove.since -= FRAME * (BETWEEN + 1) as u32;
        while glove.moves() {
            glove.settle();
        }
        assert_eq!(glove.picture(), turning(45.));
    }

    #[test]
    fn every_turn_has_a_picture() {
        let mut glove = Glove::new();
        let (mut chance, mut knob) = (1_u32, 0.);
        for _ in 0..100_000 {
            chance = chance.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let pick = chance >> 16;
            match pick % 8 {
                0 => glove.go(Pose::Round),
                1 => glove.go(Pose::Turn),
                2 => glove.since = Instant::now(),
                3 => glove.since -= FRAME * (BETWEEN + 1) as u32,
                4 | 5 => glove.settle(),
                _ => {
                    knob += (pick / 8 % 400) as f32 - 200.;
                    glove.turn(Some(knob));
                }
            }
            assert!(glove.shown().abs() <= FARTHEST + TURN / 4.);
            assert!(glove.picture() < COUNT);
        }
    }
}
