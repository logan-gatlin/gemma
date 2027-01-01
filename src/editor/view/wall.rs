mod grid;

use super::*;
use crate::editor::{
    motion::{Glide, MOVE, Slide},
    view::{
        look::{Face, Fit},
        palette::{INK, SKY, blend},
        pictures::Likeness,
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

const BAR_INSET: f32 = 4.;
const LINE: f32 = 36.;
pub(super) const RADIUS: f32 = 6.;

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

const LEAP: Duration = Duration::from_millis(460);
const STRIDE: f32 = 110.;

struct Leap {
    left: Glide,
    since: Slide,
    from: f32,
}

pub struct Scroll {
    travel: Glide,
    leap: Option<Leap>,
    reel: Reel,
}

impl Scroll {
    pub fn new() -> Self {
        Self {
            travel: Glide::rest(0.),
            leap: None,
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
        self.travel.moving(now) || self.leap.is_some()
    }

    pub fn rest(&mut self, offset: f32) {
        self.leap = None;
        self.travel = Glide::rest(offset);
    }

    pub fn leap(&mut self, offset: f32, most: f32, room: f32) {
        let now = Instant::now();
        let (goal, at) = (offset.clamp(0., most), self.at(now));
        let since = Slide::appear(LEAP, now);
        if (goal - at).abs() < room * 0.7 || !since.moving(now) {
            self.travel = Glide::coast(at, goal, LEAP, now);
            return;
        }
        let stride = STRIDE.copysign(goal - at);
        let from = self.shown(now);
        self.travel = Glide::coast(goal - stride, goal, LEAP, now);
        self.leap = Some(match self.leap.take() {
            Some(leap) if from < 0.3 => Leap {
                from: leap.leaving(now),
                left: leap.left,
                since,
            },
            _ => Leap {
                left: Glide::coast(at, at + stride, LEAP, now),
                since,
                from,
            },
        });
    }

    pub fn shown(&self, now: Instant) -> f32 {
        let shown = |leap: &Leap| ((leap.since.linear(now) - 0.28) / 0.6).clamp(0., 1.);
        self.leap.as_ref().map_or(1., shown)
    }

    pub fn landed(&self, now: Instant) -> bool {
        self.shown(now) >= 0.5
    }

    pub fn leaving(&self, now: Instant) -> Option<(f32, f32)> {
        let leap = self.leap.as_ref()?;
        let shown = leap.leaving(now);
        (shown > 0.).then(|| (leap.left.at(now), shown))
    }

    pub fn go(&mut self, offset: f32, most: f32) {
        self.travel
            .coast_to(offset.clamp(0., most), MOVE, Instant::now());
    }

    pub fn lines_to(&self, goal: f32) -> f32 {
        (self.end() - goal) / LINE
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
        self.leap.take_if(|leap| !leap.since.moving(now));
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
        self.bar_with(most, ScrollbarMode::Hover)
    }

    pub fn bar_with(&self, most: f32, mode: ScrollbarMode) -> Option<Div> {
        (most > 0.).then(|| {
            div()
                .absolute()
                .top(px(BAR_INSET))
                .bottom(px(BAR_INSET))
                .right(px(2.))
                .w(px(14.))
                .child(
                    Scrollbar::vertical(&self.reel)
                        .mode(mode)
                        .viewport_from_layout(),
                )
        })
    }
}

impl Leap {
    fn leaving(&self, now: Instant) -> f32 {
        self.from * (1. - self.since.linear(now) / 0.34).max(0.)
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
    pub pointer: Pos,
}

impl Wall {
    pub fn new(shape: Shape) -> Self {
        Self {
            shape,
            grid: Grid::new(shape, 0., 0),
            origin: Pos::default(),
            room: 0.,
            scroll: Scroll::new(),
            pointer: Pos::default(),
        }
    }

    pub fn fit(&mut self, area: Bounds<Pixels>, early: usize) -> bool {
        self.origin = area.origin;
        self.room = f32::from(area.size.height).max(0.);
        let mut grid = Grid::new(self.shape, area.size.width.into(), early);
        grid.foot = self.grid.foot;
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
}

pub fn likeness(
    known: Option<(Option<&Likeness>, Instant)>,
    fit: Fit,
    now: Instant,
) -> impl IntoElement {
    let (face, slide) = Face::of(known);
    let paint = move |bounds, _, window: &mut Window, cx: &mut App| {
        if slide.moving(now) {
            window.request_animation_frame();
        }
        window.with_element_opacity(Some(slide.at(now)), |window| {
            face.draw(bounds, fit, window, cx);
        });
    };
    canvas(|_, _, _| (), paint).absolute().inset_0()
}

pub fn print(
    known: Option<(Option<&Likeness>, Instant)>,
    bounds: Bounds<Pixels>,
    scale: f32,
    empty: impl FnOnce() -> gpui::AnyElement,
    now: Instant,
) -> Div {
    let drawn = matches!(known, Some((Some(Likeness::Picture(_)), _)));
    div()
        .absolute()
        .left(bounds.left())
        .top(bounds.top())
        .w(bounds.size.width)
        .h(bounds.size.height)
        .rounded(px(RADIUS))
        .overflow_hidden()
        .when(!drawn, |s| s.bg(rgb(blend(SKY, INK, 0.1))))
        .when(known.is_some() && !drawn, |s| s.child(empty()))
        .child(likeness(known, Fit::File(scale), now))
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
