use super::Pos;
use gpui::{App, Window, px};

#[cfg(target_os = "linux")]
mod wayland;

const X11_STRETCH: f64 = 65536. / 65535.;

#[derive(Default)]
pub(super) struct Cursor {
    #[cfg(target_os = "linux")]
    wayland: Option<std::rc::Rc<wayland::Session>>,
}

impl Cursor {
    pub fn begin(&mut self, window: &Window, cx: &App) -> Travel {
        #[cfg(target_os = "linux")]
        if cx.compositor_name() == "Wayland" {
            if self.wayland.is_none() {
                self.wayland = wayland::Session::open(window);
            }
            return Travel {
                grab: self.wayland.as_ref().and_then(|wl| wl.begin(window)),
                ..Default::default()
            };
        }
        #[cfg(not(target_os = "linux"))]
        let _ = window;
        Travel {
            x11: cx.compositor_name() == "X11",
            ..Default::default()
        }
    }
}

#[derive(Clone, Default)]
pub(super) struct Travel {
    #[cfg(target_os = "linux")]
    grab: Option<std::rc::Rc<wayland::Grab>>,
    x11: bool,
    offset: Pos,
    pending: Option<(Pos, Pos)>,
}

impl Travel {
    fn stretch(&self) -> f64 {
        if self.x11 { X11_STRETCH } else { 1. }
    }

    pub fn distance(&self, way: gpui::Pixels) -> f64 {
        f64::from(f32::from(way)) / self.stretch()
    }

    fn jump(&mut self, from: Pos, to: Pos) {
        self.pending = Some((from, to * self.stretch() as f32));
    }

    fn observe(&mut self, cursor: Pos) -> Pos {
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
        let continuous = self.observe(cursor);
        if self.pending.is_none()
            && let Some(to) = warp(self, window, cx, cursor, vertical)
        {
            self.jump(cursor, to);
        }
        continuous
    }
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
        _travel.grab.as_ref()?.warp(window, to)?;
        return Some(to);
    }

    let display = window.display(cx)?;
    let screen = display.bounds();
    let origin = window.bounds().origin - screen.origin;
    #[cfg(target_os = "macos")]
    let origin = origin
        + super::pos(
            0.,
            f32::from(window.bounds().size.height - window.viewport_size().height),
        );
    let next = destination(
        cursor + origin,
        gpui::point(screen.size.width, screen.size.height),
        vertical,
    )?;
    #[cfg(target_os = "macos")]
    {
        use core_graphics::{display::CGDisplay, geometry::CGPoint};
        CGDisplay::new(display.id().into())
            .move_cursor_to_point(CGPoint::new(
                f32::from(next.x) as f64,
                f32::from(next.y) as f64,
            ))
            .ok()?;
        Some(next - origin)
    }
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    {
        let scale = window.scale_factor();
        let physical = (next + screen.origin).map(|p| (f32::from(p) * scale).round() as i32);
        move_pointer(physical.x, physical.y)?;
        Some(physical.map(|n| px(n as f32 / scale)) - window.bounds().origin)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    None
}

#[cfg(target_os = "linux")]
fn move_pointer(x: i32, y: i32) -> Option<()> {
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
fn move_pointer(x: i32, y: i32) -> Option<()> {
    (unsafe { windows_sys::Win32::UI::WindowsAndMessaging::SetCursorPos(x, y) } != 0).then_some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::pos;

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
    fn long_drags_of_an_x11_pointer_match_exact_travel() {
        use crate::editor::controls::calibrated_scrub;
        let x11 = || Travel {
            x11: true,
            ..Default::default()
        };
        let check = |travel: &Travel, way, exact: f64| {
            for rate in [1., 0.25, 0.025, 0.0025] {
                assert_eq!(
                    calibrated_scrub(1920., travel.distance(way), rate),
                    calibrated_scrub(1920., exact, rate),
                    "{exact} px times {rate}"
                );
            }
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
        assert_eq!(Travel::default().distance(px(163.5)), 163.5);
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
