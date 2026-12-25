mod grid;

use super::*;
use crate::editor::{
    motion::{self, MOVE, QUICK, Slide},
    view::{
        palette::{CREAM, LOW, PATCH},
        pictures::{Likeness, Picture},
    },
};
use gpui::{App, Entity};
use gpui_component::{
    input::{self, InputState},
    scroll::{Scrollbar, ScrollbarHandle, ScrollbarMode},
};
use grid::Grid;
pub use grid::{Shape, Way};
use std::{cell::Cell, ops::Range};

pub const SEARCH: f32 = 460.;
const BAR_INSET: f32 = 4.;
const LINE: f32 = 36.;
const GLIDE: u64 = 500;
const RADIUS: f32 = 6.;
const FRAME: f32 = 6.;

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
        let span = motion::span(MOVE);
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

    pub fn glide(&mut self, speed: f32, most: f32) {
        let span = motion::span(GLIDE);
        let goal = self.end() + speed * span.as_secs_f32() / 3.;
        self.travel.go(goal.clamp(0., most), span, Instant::now());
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

pub enum Escape {
    Stay,
    Clear,
    Close,
}

impl Escape {
    pub fn of(search: &Entity<InputState>, held: bool, cx: &App) -> Self {
        match search.read(cx).value().is_empty() {
            _ if held => Self::Stay,
            false => Self::Clear,
            true => Self::Close,
        }
    }
}

pub struct Wall {
    shape: Shape,
    pub grid: Grid,
    pub origin: Pos,
    pub room: f32,
    pub scroll: Scroll,
    pub marked: usize,
    pub pointer: Pos,
}

impl Wall {
    pub fn new(shape: Shape) -> Self {
        Self {
            shape,
            grid: Grid::new(shape, 0.),
            origin: Pos::default(),
            room: 0.,
            scroll: Scroll::new(),
            marked: 0,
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
        self.scroll.moving(now)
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
        let picture = self.grid.picture(self.marked);
        ring(picture - pos(0., whole(self.scroll.at(now))))
    }
}

pub fn arriving(since: Instant, now: Instant) -> bool {
    now < since + motion::span(QUICK)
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
        .child(line(0., FRAME, PATCH))
        .child(line(0., 3., CREAM))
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
            .opacity(Slide::new(0., 1., motion::span(QUICK), since).at(now))
            .child(shown)
    };
    div()
        .absolute()
        .left(bounds.left())
        .top(bounds.top())
        .w(bounds.size.width)
        .h(bounds.size.height)
        .rounded(px(RADIUS))
        .shadow(cast(LOW))
        .bg(rgb(mat.unwrap_or(PATCH)))
        .when(known.is_some() && !drawn, |s| s.child(empty()))
        .children(likeness.map(shown))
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
