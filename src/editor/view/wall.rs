mod grid;

use super::*;
use crate::editor::{
    motion::{self, Slide},
    view::{
        library::{blend, one_line},
        pictures::{Likeness, Picture},
    },
};
use gemma::ui_metrics::{AMBER, GLASS};
use gpui::{App, Entity};
use gpui_component::{
    input::{self, Input, InputState},
    scroll::{Scrollbar, ScrollbarHandle, ScrollbarMode},
};
use grid::Grid;
pub use grid::{Shape, Way};
use std::{cell::Cell, ops::Range};

pub const HEAD: f32 = 72.;
pub const SEARCH: f32 = 460.;
const BAR_INSET: f32 = 4.;
const LINE: f32 = 36.;
const RADIUS: f32 = 5.;
const FRAME: f32 = 6.;
const RIM: u32 = 0x4a6066;
const PLATE: u32 = 0x171b21;
const STEP: u64 = 160;
const SCROLL: u64 = 260;
const ARRIVE: u64 = 140;

#[derive(Clone, Default)]
struct Reel(Rc<Cell<Turn>>);

#[derive(Clone, Copy, Default)]
struct Turn {
    offset: f32,
    height: f32,
    pulled: bool,
}

impl ScrollbarHandle for Reel {
    fn viewport_bounds(&self) -> Bounds<Pixels> {
        Bounds::default()
    }

    fn offset(&self) -> Pos {
        pos(0., -self.0.get().offset)
    }

    fn set_offset(&self, offset: Pos) {
        self.0.set(Turn {
            offset: -f32::from(offset.y),
            pulled: true,
            ..self.0.get()
        });
    }

    fn content_size(&self) -> gpui::Size<Pixels> {
        size(px(0.), px(self.0.get().height))
    }
}

pub struct Scroll {
    travel: Slide,
    reel: Reel,
}

impl Scroll {
    pub fn new() -> Self {
        Self {
            travel: Slide::rest(0.),
            reel: Reel::default(),
        }
    }

    pub fn at(&self, now: Instant) -> f32 {
        self.travel.at(now)
    }

    pub fn end(&self) -> f32 {
        self.travel.end()
    }

    pub fn moving(&self, now: Instant) -> bool {
        self.travel.moving(now)
    }

    pub fn rest(&mut self, offset: f32) {
        self.travel = Slide::rest(offset);
    }

    pub fn go(&mut self, offset: f32, most: f32) {
        let span = motion::span(SCROLL);
        self.travel.go(offset.clamp(0., most), span, Instant::now());
    }

    pub fn wheel(&mut self, e: &ScrollEvent, most: f32) {
        let goal = self.end() - f32::from(e.delta.pixel_delta(px(LINE)).y);
        if e.delta.precise() {
            self.rest(goal.clamp(0., most));
        } else {
            self.go(goal, most);
        }
    }

    pub fn turn(&mut self, most: f32, room: f32, now: Instant) -> bool {
        let Turn { offset, pulled, .. } = self.reel.0.get();
        let offset = if pulled { offset } else { self.end() };
        let limited = offset.clamp(0., most);
        if pulled || limited != offset {
            self.rest(limited);
        }
        self.reel.0.set(Turn {
            offset: self.at(now),
            height: most + room - 2. * BAR_INSET,
            pulled: false,
        });
        pulled
    }

    pub fn bar(&self, most: f32) -> Option<Div> {
        (most > 0.).then(|| {
            div()
                .absolute()
                .top(px(BAR_INSET))
                .bottom(px(BAR_INSET))
                .right(px(2.))
                .w(px(14.))
                .child(
                    Scrollbar::vertical(&self.reel)
                        .mode(ScrollbarMode::Hover)
                        .viewport_from_layout(),
                )
        })
    }
}

pub struct Wall {
    shape: Shape,
    pub grid: Grid,
    pub origin: Pos,
    pub room: f32,
    pub scroll: Scroll,
    pub frame: [Slide; 2],
    pub pointer: Pos,
}

impl Wall {
    pub fn new(shape: Shape) -> Self {
        let rest = Slide::rest(0.);
        Self {
            shape,
            grid: Grid::new(shape, 0.),
            origin: Pos::default(),
            room: 0.,
            scroll: Scroll::new(),
            frame: [rest; 2],
            pointer: Pos::default(),
        }
    }

    pub fn fit(&mut self, origin: Pos, view: gpui::Size<Pixels>) -> bool {
        self.origin = origin;
        self.room = f32::from(view.height - origin.y).max(0.);
        let grid = Grid::new(self.shape, (view.width - origin.x).into());
        std::mem::replace(&mut self.grid, grid) != grid
    }

    fn most(&self, count: usize) -> f32 {
        self.grid.limit(f32::MAX, count, self.room)
    }

    pub fn turn(&mut self, count: usize, now: Instant) {
        self.scroll.turn(self.most(count), self.room, now);
    }

    pub fn moving(&self, now: Instant) -> bool {
        self.scroll.moving(now) || self.frame.iter().any(|slide| slide.moving(now))
    }

    pub fn place(&mut self, at: usize) {
        let goal = self.grid.picture(at).origin;
        self.frame = [Slide::rest(goal.x.into()), Slide::rest(goal.y.into())];
    }

    pub fn mark(&mut self, at: usize) {
        let goal = self.grid.picture(at).origin;
        let (now, span) = (Instant::now(), motion::span(STEP));
        self.frame[0].go(goal.x.into(), span, now);
        self.frame[1].go(goal.y.into(), span, now);
    }

    pub fn show(&mut self, at: usize, count: usize) {
        let offset = self.scroll.end();
        let goal = self.grid.reveal(at, offset, self.room, count);
        self.scroll.go(goal, self.most(count));
    }

    pub fn wheel(&mut self, e: &ScrollEvent, count: usize) {
        self.pointer = e.position;
        self.scroll.wheel(e, self.most(count));
    }

    pub fn under(&self, count: usize) -> Option<usize> {
        let offset = self.scroll.end();
        let local = self.pointer - self.origin + pos(0., offset);
        let mut near = self.grid.visible(offset, self.room, count);
        let inside = self.pointer.y > self.origin.y;
        near.find(|&at| inside && self.grid.tile(at).contains(&local))
    }

    pub fn near(&self, count: usize, now: Instant) -> Range<usize> {
        self.grid.visible(self.scroll.at(now), self.room, count)
    }

    pub fn extent(&self, pixels: f32) -> (u32, u32) {
        let extent = |v: f32| (v * pixels).round().max(1.) as u32;
        (extent(self.grid.width), extent(self.grid.height))
    }

    pub fn bar(&self, count: usize) -> Option<Div> {
        self.scroll.bar(self.most(count))
    }

    pub fn ring(&self, pixels: f32, now: Instant) -> Div {
        let whole = |v: f32| (v * pixels).round() / pixels;
        let [x, y] = self.frame.map(|slide| whole(slide.at(now)));
        let place = pos(x, y - whole(self.scroll.at(now)));
        ring(Bounds::new(place, self.grid.picture(0).size))
    }
}

pub fn arriving(since: Instant, now: Instant) -> bool {
    now < since + motion::span(ARRIVE)
}

fn ring(bounds: Bounds<Pixels>) -> Div {
    let line = |inset: f32, width: f32, color: u32| {
        div()
            .absolute()
            .inset(px(inset))
            .rounded(px(RADIUS + FRAME - inset))
            .border(px(width))
            .border_color(rgb(color))
    };
    div()
        .absolute()
        .left(bounds.left() - px(FRAME))
        .top(bounds.top() - px(FRAME))
        .w(bounds.size.width + px(2. * FRAME))
        .h(bounds.size.height + px(2. * FRAME))
        .child(line(0., 4., blend(BG, AMBER, 0.28)))
        .child(line(0.8, 2.4, AMBER))
}

pub fn print(
    known: Option<(Option<&Likeness>, Instant)>,
    bounds: Bounds<Pixels>,
    scale: f32,
    empty: impl FnOnce() -> gpui::AnyElement,
    now: Instant,
) -> Div {
    let likeness = known.and_then(|(likeness, since)| Some((likeness?, since)));
    let mat = likeness.and_then(|(likeness, _)| likeness.mat());
    let drawn = matches!(likeness, Some((Likeness::Picture(_), _)));
    let print = |picture: &Picture| {
        let extent = |v: u32| px(v as f32 * scale);
        let (width, height) = (extent(picture.extent.0), extent(picture.extent.1));
        let slack = |room: Pixels, own: Pixels| {
            let half = f32::from(room - own) / 2.;
            px((half / scale).floor().max(0.) * scale)
        };
        let (x, y) = (
            slack(bounds.size.width, width),
            slack(bounds.size.height, height),
        );
        image(&picture.image)
            .absolute()
            .left(x)
            .top(y)
            .w(width)
            .h(height)
            .when(x == px(0.) && y == px(0.), |s| s.rounded(px(RADIUS)))
    };
    let shown = |(likeness, since): (&Likeness, Instant)| {
        let shown = match likeness {
            Likeness::Picture(picture) => print(picture).into_any_element(),
            Likeness::Map(map) => map.show().size_full().into_any_element(),
        };
        div()
            .absolute()
            .inset_0()
            .overflow_hidden()
            .opacity(Slide::new(0., 1., motion::span(ARRIVE), since).at(now))
            .child(shown)
    };
    div()
        .absolute()
        .left(bounds.left())
        .top(bounds.top())
        .w(bounds.size.width)
        .h(bounds.size.height)
        .rounded(px(RADIUS))
        .bg(rgb(mat.unwrap_or(PLATE)))
        .when(known.is_some() && !drawn, |s| s.child(empty()))
        .children(likeness.map(shown))
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(px(RADIUS))
                .border_1()
                .border_color(rgba(0xffffff12)),
        )
}

fn frame() -> Div {
    row()
        .w_full()
        .min_w_0()
        .max_w(px(SEARCH))
        .h(px(36.))
        .pl(px(12.))
        .gap(px(9.))
        .rounded(px(6.))
        .bg(instruments::ramp(0x0d1517, GLASS))
        .border_1()
        .border_color(rgb(RIM))
        .text_size(px(14.))
}

fn line(input: &Entity<InputState>, hint: &'static str, live: bool, cx: &App) -> Div {
    let text = input.read(cx).value();
    let hint = row()
        .absolute()
        .inset_0()
        .text_color(rgb(0x92a3a6))
        .child(one_line(div()).child(hint));
    let line = div().relative().flex_1().min_w_0();
    let line = line.when(text.is_empty(), |s| s.child(hint));
    if live {
        let input = Input::new(input).appearance(false);
        line.child(input.pl_0().text_size(px(14.)))
    } else {
        line.child(row().h(px(34.)).truncate().child(text))
    }
}

pub fn field(input: &Entity<InputState>, hint: &'static str, live: bool, cx: &App) -> Div {
    frame().child(line(input, hint, live, cx))
}

pub fn search<T: 'static>(
    input: &Entity<InputState>,
    aim: Option<String>,
    hint: &'static str,
    live: bool,
    clear: fn(&mut T, &mut Window, &mut Context<T>),
    cx: &Context<T>,
) -> Div {
    let clear = (live && !input.read(cx).value().is_empty()).then(|| {
        row()
            .flex_none()
            .justify_center()
            .size(px(28.))
            .mr(px(3.))
            .rounded(px(5.))
            .cursor_pointer()
            .hover(|s| s.bg(rgb(0x2b3c40)))
            .child(symbol("close.svg", px(10.), 0xa9babc))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    clear(this, window, cx);
                }),
            )
    });
    frame()
        .child(symbol("search.svg", px(17.), 0xa9babc))
        .when_some(aim, |s, aim| {
            let aim = one_line(muted(aim)).flex_none().max_w(px(200.));
            s.child(aim.text_size(px(14.)))
                .child(div().flex_none().w(px(1.)).h(px(16.)).bg(rgb(RIM)))
        })
        .child(line(input, hint, live, cx))
        .children(clear)
}

pub fn keys<T: 'static>(
    wall: Div,
    free: bool,
    go: fn(&mut T, Way, &mut Context<T>),
    cx: &Context<T>,
) -> Div {
    fn on<T: 'static, A: 'static>(
        cx: &Context<T>,
        go: fn(&mut T, Way, &mut Context<T>),
        way: Way,
    ) -> impl Fn(&A, &mut Window, &mut App) + 'static {
        cx.listener(move |this, _, _, cx| {
            go(this, way, cx);
            cx.stop_propagation();
            cx.notify();
        })
    }
    wall.capture_action::<input::MoveUp>(on(cx, go, Way::Up))
        .capture_action::<input::MoveDown>(on(cx, go, Way::Down))
        .capture_action::<input::IndentInline>(on(cx, go, Way::On))
        .capture_action::<input::OutdentInline>(on(cx, go, Way::Back))
        .capture_action::<input::MovePageUp>(on(cx, go, Way::PageUp))
        .capture_action::<input::MovePageDown>(on(cx, go, Way::PageDown))
        .when(free, |s| {
            s.capture_action::<input::MoveLeft>(on(cx, go, Way::Back))
                .capture_action::<input::MoveRight>(on(cx, go, Way::On))
                .capture_action::<input::MoveHome>(on(cx, go, Way::First))
                .capture_action::<input::MoveEnd>(on(cx, go, Way::Last))
        })
}

pub fn nothing(room: f32) -> Div {
    column()
        .absolute()
        .top(px(room * 0.3))
        .left_0()
        .right_0()
        .items_center()
        .gap(px(14.))
}

pub fn dots() -> gpui::AnyElement {
    canvas(
        |_, _, _| (),
        |bounds, _, window, _| {
            const APART: f32 = 14.;
            let inside = bounds.size.map(|v| f32::from(v) - APART);
            window.paint_layer(|window| {
                let mut y = APART;
                while y <= inside.height {
                    let mut x = APART;
                    while x <= inside.width {
                        let place = bounds.origin + pos(x, y);
                        let dot = Bounds::new(place, size(px(1.), px(1.)));
                        window.paint_quad(fill(dot, rgb(0x343a45)));
                        x += APART;
                    }
                    y += APART;
                }
            });
        },
    )
    .absolute()
    .inset_0()
    .into_any_element()
}
