use super::hold::{Grasp, Hold, Line};
use core_graphics::display::CGDisplay;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSEventType};
use std::{
    cell::Cell,
    rc::Rc,
    sync::{Arc, OnceLock},
};

const SESSION: i32 = 0;
const LEFT: u32 = 0;

unsafe extern "C" {
    fn CGEventSourceButtonState(state: i32, button: u32) -> bool;
}

fn now() -> f64 {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    unsafe { libc::clock_gettime(libc::CLOCK_UPTIME_RAW, &mut time) };
    time.tv_sec as f64 + time.tv_nsec as f64 / 1e9
}

#[derive(Default)]
struct Span {
    start: OnceLock<f64>,
    end: OnceLock<f64>,
}

pub(super) fn hold() -> Option<Rc<Hold>> {
    let app = MainThreadMarker::new()?;
    let span = Arc::new(Span::default());
    let held = span.clone();
    let heard = Cell::new(0.);
    let hears = move |line: &Line| {
        let event = NSApplication::sharedApplication(app).currentEvent();
        let Some(event) = event.filter(|event| event.r#type() == NSEventType::LeftMouseDragged)
        else {
            return;
        };
        let time = event.timestamp();
        let late = held.end.get().is_some_and(|end| time > *end);
        if heard.replace(time) != time && !late {
            let pinned = held.start.get().is_some_and(|start| time >= *start);
            line.dragged([event.deltaX(), event.deltaY()], pinned);
        }
    };
    Hold::new(hears, move |line| Parting::new(span, line))
}

struct Parting(Arc<Span>);

impl Parting {
    fn new(span: Arc<Span>, line: &Line) -> Option<Self> {
        CGDisplay::associate_mouse_and_mouse_cursor_position(false).ok()?;
        span.start.get_or_init(now);
        line.holds();
        Some(Self(span))
    }
}

impl Grasp for Parting {
    fn tend(&mut self, _: &Line) -> bool {
        unsafe { CGEventSourceButtonState(SESSION, LEFT) }
    }
}

impl Drop for Parting {
    fn drop(&mut self) {
        self.0.end.get_or_init(now);
        let _ = CGDisplay::associate_mouse_and_mouse_cursor_position(true);
    }
}
