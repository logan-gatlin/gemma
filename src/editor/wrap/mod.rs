use super::Pos;
use gemma_shared::system;
use gpui::{App, Window, px};
use hold::{Hold, State, Told};
use std::rc::Rc;

mod hold;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "linux")]
mod wayland;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "linux")]
mod x11;

#[derive(Clone)]
struct Held {
    hold: Rc<Hold>,
    start: Pos,
    at: Pos,
    drift: Option<Pos>,
}

const X11_STRETCH: f64 = 65536. / 65535.;
const STILL: f64 = 2.;

#[derive(Default)]
pub(super) struct Cursor {
    pub touched: bool,
    #[cfg(target_os = "linux")]
    wayland: Option<Rc<wayland::Session>>,
}

impl Cursor {
    pub fn hold(&mut self, start: Pos, window: &Window, cx: &App) -> Option<Travel> {
        if self.touched || window.keeps_input() {
            return None;
        }
        let x11 = cx.compositor_name() == "X11";
        Some(Travel {
            held: Some(Held {
                hold: self.holding(start, x11, window)?,
                start,
                at: start,
                drift: None,
            }),
            steers: true,
            warps: true,
            x11,
            measure: measure(window, x11),
            ..Default::default()
        })
    }

    #[cfg(target_os = "linux")]
    fn holding(&mut self, start: Pos, x11: bool, window: &Window) -> Option<Rc<Hold>> {
        if x11 {
            let scale = window.scale_factor();
            return Hold::new(|_| {}, move |line| x11::Fence::around(scale, line));
        }
        if self.wayland.is_none() {
            self.wayland = wayland::Session::open(window);
        }
        self.wayland.as_ref()?.hold(start, window)
    }

    #[cfg(target_os = "macos")]
    fn holding(&mut self, _: Pos, _: bool, _: &Window) -> Option<Rc<Hold>> {
        macos::hold()
    }

    #[cfg(target_os = "windows")]
    fn holding(&mut self, _: Pos, _: bool, window: &Window) -> Option<Rc<Hold>> {
        let press = windows::Press::new(window.scale_factor());
        Hold::new(|_| {}, move |line| windows::Hook::new(press, line))
    }

    pub fn begin(&mut self, window: &Window, cx: &App) -> Travel {
        if self.touched || window.keeps_input() {
            return Travel::default();
        }
        #[cfg(target_os = "linux")]
        if cx.compositor_name() == "Wayland" {
            if self.wayland.is_none() {
                self.wayland = wayland::Session::open(window);
            }
            return Travel {
                warps: true,
                grab: self.wayland.as_ref().and_then(|wl| wl.begin(window)),
                measure: measure(window, false),
                ..Default::default()
            };
        }
        #[cfg(not(target_os = "linux"))]
        let _ = window;
        Travel {
            warps: true,
            x11: cx.compositor_name() == "X11",
            ..Default::default()
        }
    }
}

#[derive(Clone, Default)]
pub(super) struct Travel {
    #[cfg(target_os = "linux")]
    grab: Option<Rc<wayland::Grab>>,
    held: Option<Held>,
    pub steers: bool,
    warps: bool,
    x11: bool,
    measure: Option<f32>,
    offset: Pos,
    seen: Pos,
    pending: Option<(Pos, Pos)>,
}

impl Travel {
    pub fn stretch(&self) -> f64 {
        if self.x11 { X11_STRETCH } else { 1. }
    }

    pub fn holds(&self) -> bool {
        self.held.as_ref().is_some_and(|held| held.drift.is_none())
    }

    pub fn news(&self) -> bool {
        self.held.as_ref().is_some_and(|held| {
            let told = held.hold.told();
            match told.state {
                State::Waits => false,
                State::Holds => held.start + self.way(told) != held.at,
                State::Free => held.drift != Some(self.drift(told)),
            }
        })
    }

    fn way(&self, told: Told) -> Pos {
        self.told(told.way)
    }

    fn drift(&self, told: Told) -> Pos {
        let pinned = told.pinned.unwrap_or(told.way);
        self.way(told) - self.told(pinned)
    }

    fn follow(&mut self, held: &mut Held, told: Told) {
        let drift = self.drift(told);
        self.offset += drift - held.drift.replace(drift).unwrap_or_default();
    }

    fn steered(&mut self) -> Option<Pos> {
        let mut held = self.held.take()?;
        let told = held.hold.told();
        match told.state {
            State::Waits => {}
            State::Holds => held.at = held.start + self.way(told),
            State::Free => self.follow(&mut held, told),
        }
        let at = held.at;
        self.held = Some(held);
        (told.state == State::Holds).then_some(at)
    }

    pub fn finish(&mut self, cursor: Option<Pos>) -> Option<Pos> {
        let mut held = self.held.take()?;
        let told = held.hold.end();
        if held.drift.is_some() {
            self.follow(&mut held, told);
            let cursor = cursor.filter(|cursor| (*cursor - self.seen).magnitude() >= STILL);
            return Some(self.observe(cursor.unwrap_or(self.seen)));
        }
        let Some(pinned) = told.pinned else {
            return cursor;
        };
        let pinned = held.start + self.told(pinned);
        let moved = cursor.map(|cursor| cursor - pinned);
        let moved = moved.filter(|way| way.magnitude() >= STILL);
        Some(pinned + self.drift(told) + moved.unwrap_or_default())
    }

    fn told(&self, way: [f64; 2]) -> Pos {
        self.stretched(hold::point(way)) / self.measure.unwrap_or(1.)
    }

    fn stretched(&self, way: Pos) -> Pos {
        way * self.stretch() as f32
    }

    fn jump(&mut self, from: Pos, to: Pos) {
        self.pending = Some((from, self.stretched(to)));
    }

    fn observe(&mut self, cursor: Pos) -> Pos {
        self.seen = cursor;
        if let Some((from, to)) = self.pending {
            let crossed = |p: gpui::Pixels, a: gpui::Pixels, b: gpui::Pixels| {
                (a - b).abs() < px(1.) || (p - b).abs() < (b - a).abs() * 0.5
            };
            if crossed(cursor.x, from.x, to.x) && crossed(cursor.y, from.y, to.y) {
                let landing = |p: gpui::Pixels, target: gpui::Pixels| {
                    if (p - target).abs() < px(0.125) {
                        p
                    } else {
                        target
                    }
                };
                self.offset += from - gpui::point(landing(cursor.x, to.x), landing(cursor.y, to.y));
                self.pending = None;
            } else if (cursor.x - from.x).abs().max((cursor.y - from.y).abs()) > px(16.) {
                self.pending = None;
            }
        }
        cursor + self.offset
    }

    pub fn motion(&mut self, cursor: Pos, vertical: bool, window: &Window, cx: &App) -> Pos {
        #[cfg(target_os = "linux")]
        if let Some(grab) = &self.grab {
            grab.dispatch();
        }
        if let Some(at) = self.steered() {
            return at;
        }
        let continuous = self.observe(cursor);
        if self.warps
            && self.pending.is_none()
            && let Some(to) = warp(self, window, cx, cursor, vertical)
        {
            self.jump(cursor, to);
        }
        continuous
    }
}

fn measure(window: &Window, x11: bool) -> Option<f32> {
    (!x11 && !cfg!(windows)).then(|| window.magnification())
}

fn destination(cursor: Pos, extent: Pos, vertical: bool) -> Option<Pos> {
    let wrap = |p, span| {
        if p <= px(1.) {
            span - px(8.)
        } else if p >= span - px(1.) {
            px(8.)
        } else {
            p
        }
    };
    if extent.x < px(32.) || extent.y < px(32.) {
        return None;
    }
    let next = gpui::point(
        wrap(cursor.x, extent.x),
        if vertical {
            wrap(cursor.y, extent.y)
        } else {
            cursor.y
        },
    );
    (next != cursor).then_some(next)
}

fn warp(_travel: &Travel, window: &Window, cx: &App, cursor: Pos, vertical: bool) -> Option<Pos> {
    #[cfg(target_os = "linux")]
    if cx.compositor_name() == "Wayland" {
        let size = window.viewport_size();
        let to = destination(cursor, gpui::point(size.width, size.height), vertical)?;
        if to.y < px(0.) || to.y >= size.height {
            return None;
        }
        let place = to * window.magnification();
        _travel.grab.as_ref()?.warp(window, place)?;
        return Some(to);
    }

    let display = window.display(cx)?;
    let larger = window.magnification();
    let own = |bounds: gpui::Bounds<gpui::Pixels>| bounds.map(|side| side / larger);
    let (screen, frame) = (own(display.bounds()), own(window.bounds()));
    let origin = frame.origin - screen.origin;
    #[cfg(target_os = "macos")]
    let origin = origin
        + super::pos(
            0.,
            f32::from(frame.size.height - window.viewport_size().height),
        );
    let next = destination(
        cursor + origin,
        gpui::point(screen.size.width, screen.size.height),
        vertical,
    )?;
    let scale = window.scale_factor();
    let scale = scale / system::pixels_per_step((scale / larger).into()) as f32;
    let physical = (next + screen.origin).map(|p| (f32::from(p) * scale).round() as i32);
    move_pointer(physical.x, physical.y)?;
    Some(physical.map(|n| px(n as f32 / scale)) - screen.origin - origin)
}

#[cfg(target_os = "macos")]
pub(super) fn move_pointer(x: i32, y: i32) -> Option<()> {
    use core_graphics::{display::CGDisplay, geometry::CGPoint};
    CGDisplay::warp_mouse_cursor_position(CGPoint::new(x.into(), y.into())).ok()
}

#[cfg(target_os = "linux")]
pub(super) fn move_pointer(x: i32, y: i32) -> Option<()> {
    use x11rb::{connection::Connection, protocol::xproto::ConnectionExt};
    let (connection, index) = x11rb::connect(None).ok()?;
    let root = connection.setup().roots[index].root;
    connection
        .warp_pointer(
            x11rb::NONE,
            root,
            0,
            0,
            0,
            0,
            x.try_into().ok()?,
            y.try_into().ok()?,
        )
        .ok()?
        .check()
        .ok()
}

#[cfg(target_os = "windows")]
pub(super) fn move_pointer(x: i32, y: i32) -> Option<()> {
    (unsafe { windows_sys::Win32::UI::WindowsAndMessaging::SetCursorPos(x, y) } != 0).then_some(())
}

#[cfg(test)]
mod tests {
    use super::super::pos;
    use super::*;

    fn edge(travel: &mut Travel, cursor: Pos, vertical: bool) -> Pos {
        let next = destination(cursor, pos(800., 550.), vertical).unwrap();
        let value = travel.observe(cursor);
        travel.pending = Some((cursor, next));
        value
    }

    #[test]
    fn horizontal_wrap_preserves_travel_across_multiple_crossings_and_reversals() {
        let mut travel = Travel::default();
        let start = travel.observe(pos(580., 40.));
        assert_eq!(
            edge(&mut travel, pos(799., 40.), false) - start,
            pos(219., 0.)
        );
        assert_eq!(travel.observe(pos(8., 40.)) - start, pos(219., 0.));
        assert_eq!(
            edge(&mut travel, pos(799., 40.), false) - start,
            pos(1010., 0.)
        );
        assert_eq!(travel.observe(pos(28., 40.)) - start, pos(1030., 0.));
        assert_eq!(
            edge(&mut travel, pos(0., 40.), false) - start,
            pos(1002., 0.)
        );
        assert_eq!(travel.observe(pos(772., 40.)) - start, pos(982., 0.));
    }

    #[test]
    fn movements_told_after_the_pointer_was_let_go_still_count_once() {
        struct Gone;
        impl hold::Grasp for Gone {
            fn tend(&mut self, _: &hold::Line) -> bool {
                false
            }
        }
        let told = Rc::new(std::cell::Cell::new(None));
        let late = told.clone();
        let hears = move |line: &hold::Line| {
            if let Some((way, pinned)) = late.take() {
                line.dragged([way, 0.], pinned);
            }
        };
        let grasp = |line: &hold::Line| {
            line.holds();
            Some(Gone)
        };
        let start = pos(100., 40.);
        let mut travel = Travel {
            held: Some(Held {
                hold: Hold::new(hears, grasp).unwrap(),
                start,
                at: start,
                drift: None,
            }),
            steers: true,
            ..Default::default()
        };
        travel.held.as_ref().unwrap().hold.end();
        let mut drag = |way, pinned, cursor| {
            told.set(Some((way, pinned)));
            assert_eq!(travel.steered(), None);
            travel.observe(cursor)
        };
        assert_eq!(drag(5., false, pos(105., 40.)), pos(105., 40.));
        assert_eq!(drag(30., true, pos(105., 40.)), pos(135., 40.));
        assert_eq!(drag(20., true, pos(105., 40.)), pos(155., 40.));
        assert_eq!(drag(0., true, pos(115., 40.)), pos(165., 40.));
        told.set(Some((10., true)));
        assert_eq!(travel.finish(Some(pos(115., 40.))), Some(pos(175., 40.)));
    }

    #[test]
    fn long_drags_of_an_x11_pointer_match_exact_travel() {
        let x11 = || Travel {
            x11: true,
            ..Default::default()
        };
        let check = |travel: &Travel, way: gpui::Pixels, exact: f64| {
            let off = f64::from(f32::from(way)) / travel.stretch() - exact;
            assert!(off.abs() < 1. / 64., "{exact} px and {off}");
        };
        let at = |n: i32, scale: f32| px((n * 65536) as f32 / u16::MAX as f32 / scale);
        for scale in [1., 1.25, 1.5, 2.] {
            for start in [2, 580, 3839] {
                for end in (0..3840).step_by(7).chain([start + 163, start - 280]) {
                    let exact = f64::from(end - start) / f64::from(scale);
                    check(&x11(), at(end, scale) - at(start, scale), exact);
                }
            }
        }
        let mut travel = x11();
        let point = |x| gpui::point(at(x, 1.), px(40.));
        assert_eq!(travel.observe(point(0)), point(0));
        travel.jump(point(0), pos(3832., 40.));
        let end = travel.observe(point(3700));
        check(&travel, end.x - at(580, 1.), -712.);
        assert_eq!(Travel::default().stretch(), 1.);
    }

    #[test]
    fn fractional_warp_and_delayed_or_declined_requests_do_not_spike() {
        let mut travel = Travel::default();
        let from = pos(799.0122, 393.006);
        travel.pending = Some((from, pos(8., 393.)));
        assert_eq!(travel.observe(from), from);
        assert_eq!(travel.observe(pos(8.000122, 393.006)), from);
        let mut refused = Travel::default();
        edge(&mut refused, from, false);
        for x in [798., 770., 410., 220.] {
            assert_eq!(refused.observe(pos(x, 393.)), pos(x, 393.));
        }
    }

    #[test]
    fn only_rotary_drags_wrap_vertically_and_preserve_diagonal_motion() {
        let screen = pos(800., 550.);
        assert_eq!(destination(pos(120., 0.), screen, false), None);
        assert_eq!(
            destination(pos(0., 120.), screen, false),
            Some(pos(792., 120.))
        );
        assert_eq!(
            destination(pos(799., 0.), screen, true),
            Some(pos(8., 542.))
        );
        let mut travel = Travel::default();
        let before = edge(&mut travel, pos(799., 0.), true);
        assert_eq!(travel.observe(pos(15., 535.)) - before, pos(7., -7.));
    }
}
