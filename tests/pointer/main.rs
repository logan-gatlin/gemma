use gpui::{
    AppContext, AsyncWindowContext, Bounds, Context, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Render, Styled, WeakEntity,
    Window, WindowBounds, WindowOptions, div, point, px, rgb, size,
};
use patience::pause;
use std::{process::exit, thread::spawn, time::Duration};

#[allow(dead_code, unused_imports)]
#[path = "../../src/editor/wrap/mod.rs"]
mod wrap;

#[path = "../patience.rs"]
mod patience;

#[cfg(target_os = "linux")]
mod meter {
    pub fn pause(_: u64) {}
}

type Pos = gpui::Point<gpui::Pixels>;

#[allow(dead_code)]
fn pos(x: f32, y: f32) -> Pos {
    point(px(x), px(y))
}

const PATIENCE: u64 = 60_000;
const HELD: u64 = 120;
const STEP: i32 = 10;

#[cfg(target_os = "linux")]
mod hand {
    use x11rb::{
        connection::Connection,
        protocol::{
            xproto::{BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT, MOTION_NOTIFY_EVENT},
            xtest::ConnectionExt,
        },
        wrapper::ConnectionExt as _,
    };

    const RELATIVE: u8 = 1;
    pub const EXACT: bool = true;

    fn send(kind: u8, detail: u8, [x, y]: [i32; 2]) {
        let (connection, _) = x11rb::connect(None).unwrap();
        let [x, y] = [x, y].map(|n| n as i16);
        let sent = connection.xtest_fake_input(kind, detail, 0, x11rb::NONE, x, y, 0);
        sent.unwrap().check().unwrap();
        connection.sync().unwrap();
    }

    pub fn button(down: bool) {
        let kind = [BUTTON_RELEASE_EVENT, BUTTON_PRESS_EVENT][usize::from(down)];
        send(kind, 1, [0; 2]);
    }

    pub fn push(x: i32) {
        send(MOTION_NOTIFY_EVENT, RELATIVE, [x, 0]);
    }

    pub fn report(place: [i32; 2]) -> bool {
        send(MOTION_NOTIFY_EVENT, 0, place);
        true
    }

    pub fn at() -> [i32; 2] {
        use x11rb::protocol::xproto::ConnectionExt as _;
        let (connection, screen) = x11rb::connect(None).unwrap();
        let root = connection.setup().roots[screen].root;
        let at = connection.query_pointer(root).unwrap().reply().unwrap();
        [at.root_x.into(), at.root_y.into()]
    }

    pub fn take_away() -> Option<i32> {
        let [x, y] = at();
        super::wrap::move_pointer(x + 40, y).map(|()| 40)
    }
}

#[cfg(target_os = "windows")]
mod hand {
    use std::mem::{size_of, zeroed};
    use windows_sys::Win32::{
        Foundation::POINT,
        UI::{
            Input::KeyboardAndMouse::{
                INPUT, INPUT_MOUSE, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
                MOUSEEVENTF_MOVE, ReleaseCapture, SendInput,
            },
            WindowsAndMessaging::{GetCursorPos, GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN},
        },
    };

    pub const EXACT: bool = false;

    fn send(flags: u32, [x, y]: [i32; 2]) {
        let mut input = unsafe { zeroed::<INPUT>() };
        input.r#type = INPUT_MOUSE;
        input.Anonymous.mi.dwFlags = flags;
        input.Anonymous.mi.dx = x;
        input.Anonymous.mi.dy = y;
        let sent = unsafe { SendInput(1, &input, size_of::<INPUT>() as i32) };
        assert_eq!(sent, 1, "Windows took no movement");
    }

    pub fn button(down: bool) {
        send(
            [MOUSEEVENTF_LEFTUP, MOUSEEVENTF_LEFTDOWN][usize::from(down)],
            [0; 2],
        );
    }

    pub fn push(x: i32) {
        send(MOUSEEVENTF_MOVE, [x, 0]);
    }

    pub fn report([x, y]: [i32; 2]) -> bool {
        let [wide, high] = [SM_CXSCREEN, SM_CYSCREEN].map(|n| unsafe { GetSystemMetrics(n) });
        let [x, y] = [(x, wide), (y, high)].map(|(at, most)| (at * 65536 + 32768) / most);
        send(MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE, [x, y]);
        true
    }

    pub fn at() -> [i32; 2] {
        let mut at = POINT { x: 0, y: 0 };
        unsafe { GetCursorPos(&mut at) };
        [at.x, at.y]
    }

    pub fn take_away() -> Option<i32> {
        (unsafe { ReleaseCapture() } != 0).then_some(0)
    }
}

#[cfg(target_os = "macos")]
mod hand {
    use core_graphics::{
        event::{CGEvent, CGEventTapLocation, CGEventType, CGMouseButton, EventField},
        event_source::{CGEventSource, CGEventSourceStateID},
        geometry::CGPoint,
    };
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

    pub fn front() {
        use objc2::MainThreadMarker;
        use objc2_app_kit::{NSApplication, NSPopUpMenuWindowLevel};

        let app = NSApplication::sharedApplication(MainThreadMarker::new().unwrap());
        for window in app.windows().iter() {
            if window.level() == NSPopUpMenuWindowLevel {
                window.setHidesOnDeactivate(false);
                window.orderFrontRegardless();
            }
        }
    }

    pub const EXACT: bool = true;
    static DOWN: AtomicBool = AtomicBool::new(false);

    fn source() -> CGEventSource {
        CGEventSource::new(CGEventSourceStateID::CombinedSessionState).unwrap()
    }

    fn place() -> CGPoint {
        CGEvent::new(source()).unwrap().location()
    }

    fn send(kind: CGEventType, x: i32) {
        let mut to = place();
        if !DOWN.load(Relaxed) {
            to.x += f64::from(x);
        }
        let event = CGEvent::new_mouse_event(source(), kind, to, CGMouseButton::Left).unwrap();
        event.set_integer_value_field(EventField::MOUSE_EVENT_DELTA_X, x.into());
        event.post(CGEventTapLocation::HID);
    }

    pub fn button(down: bool) {
        DOWN.store(down, Relaxed);
        send(
            match down {
                true => CGEventType::LeftMouseDown,
                false => CGEventType::LeftMouseUp,
            },
            0,
        );
    }

    pub fn push(x: i32) {
        send(
            match DOWN.load(Relaxed) {
                true => CGEventType::LeftMouseDragged,
                false => CGEventType::MouseMoved,
            },
            x,
        );
    }

    pub fn at() -> [i32; 2] {
        let at = place();
        [at.x as i32, at.y as i32]
    }

    pub fn report(_: [i32; 2]) -> bool {
        false
    }

    pub fn take_away() -> Option<i32> {
        None
    }
}

struct Knob {
    cursor: wrap::Cursor,
    travel: Option<wrap::Travel>,
    pointer: Option<Pos>,
    start: Pos,
    value: Pos,
}

impl Knob {
    fn turn(&mut self, window: &Window, cx: &Context<Self>) {
        if let Some((travel, pointer)) = self.travel.as_mut().zip(self.pointer) {
            self.value = travel.motion(pointer, false, window, cx);
        }
    }

    fn way(&self) -> f32 {
        f32::from(self.value.x - self.start.x)
    }
}

impl Render for Knob {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let press =
            |this: &mut Self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>| {
                this.start = e.position;
                this.value = e.position;
                this.travel = this.cursor.hold(e.position, window, cx);
            };
        let glide =
            |this: &mut Self, e: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>| {
                this.pointer = Some(e.position);
                this.turn(window, cx);
            };
        let release = |this: &mut Self, e: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>| {
            let end = this
                .travel
                .take()
                .and_then(|mut travel| travel.finish(Some(e.position)));
            this.value = end.unwrap_or(this.value);
        };
        div()
            .size_full()
            .bg(rgb(0x808080))
            .on_mouse_down(MouseButton::Left, cx.listener(press))
            .on_mouse_move(cx.listener(glide))
            .on_mouse_up(MouseButton::Left, cx.listener(release))
            .child("Gemma tries the pointer")
    }
}

struct Trial {
    knob: WeakEntity<Knob>,
    cx: AsyncWindowContext,
}

impl Trial {
    fn with<T>(&mut self, act: impl FnOnce(&mut Knob, &mut Window, &mut Context<Knob>) -> T) -> T {
        self.knob.update_in(&mut self.cx, act).unwrap()
    }

    async fn wait(&mut self, ms: u64) {
        let beat = 8;
        for _ in 0..ms / beat {
            self.cx
                .background_executor()
                .timer(Duration::from_millis(beat))
                .await;
            self.with(|knob, window, cx| {
                if knob.travel.as_ref().is_some_and(wrap::Travel::news) {
                    knob.turn(window, cx);
                }
            });
        }
    }

    async fn press(&mut self) -> [i32; 2] {
        hand::button(true);
        self.wait(HELD).await;
        let held = self.with(|knob, _, _| knob.travel.as_ref().map(wrap::Travel::holds));
        assert_eq!(held, Some(true), "the knob does not hold the pointer");
        hand::at()
    }

    async fn push(&mut self, times: i32) {
        for _ in 0..times {
            hand::push(STEP);
            self.wait(16).await;
        }
        self.wait(HELD).await;
    }

    fn way(&mut self) -> f32 {
        self.with(|knob, _, _| knob.way())
    }

    fn is_exactly(&mut self, way: i32) {
        let scale = self.with(|_, window, _| window.scale_factor());
        let scale = if cfg!(target_os = "macos") { 1. } else { scale };
        let measured = self.way() * scale;
        println!("The knob moved {measured} px for {way} px.");
        let off = measured - way as f32;
        assert!(!hand::EXACT || off.abs() < 0.1, "the knob is {off} px off");
    }

    async fn moves_freely(&mut self, when: &str) {
        let before = hand::at();
        self.push(3).await;
        assert_ne!(hand::at(), before, "the pointer is still held {when}");
        for _ in 0..3 {
            hand::push(-STEP);
        }
        self.wait(HELD).await;
    }

    async fn turns_and_keeps_the_last_movement(&mut self) {
        let pinned = self.press().await;
        self.push(5).await;
        assert_eq!(hand::at(), pinned, "the pointer moved while it was held");
        let way = self.way();
        assert!(way > 0., "the knob did not turn");
        hand::push(STEP);
        hand::button(false);
        self.wait(HELD).await;
        let whole = self.way();
        assert!(whole > way, "the last movement was lost: {way} and {whole}");
        self.is_exactly(6 * STEP);
        self.moves_freely("after the release").await;
        println!("Held still, kept the last movement, then moved freely.");
    }

    async fn lets_go_while_the_editor_hangs(&mut self) {
        let pinned = self.press().await;
        let hand = spawn(|| {
            pause(HELD);
            for _ in 0..5 {
                hand::push(STEP);
            }
            hand::button(false);
            pause(HELD);
            hand::push(3 * STEP);
            pause(HELD);
            hand::at()
        });
        self.with(|_, _, _| pause(4 * HELD));
        let at = hand.join().unwrap();
        assert_ne!(
            at, pinned,
            "a hanging editor held the pointer without a button"
        );
        self.wait(HELD).await;
        let way = self.way();
        assert!(way > 0., "the knob missed what happened meanwhile");
        self.is_exactly(5 * STEP);
        hand::push(-3 * STEP);
        self.wait(HELD).await;
        println!("Released while the editor was busy.");
    }

    async fn goes_on_without_the_hold(&mut self) {
        self.press().await;
        self.push(5).await;
        let before = self.way();
        if let Some(shift) = self.with(|_, _, _| hand::take_away()) {
            self.wait(HELD).await;
            self.moves_freely("after it was taken away").await;
            let shift = shift as f32 / self.with(|_, window, _| window.scale_factor());
            let jump = self.way() - before - shift;
            assert!(jump.abs() < 15., "the knob jumped by {jump}");
            hand::push(STEP);
            self.wait(HELD).await;
            assert!(self.way() - before - shift > jump, "the knob turns no more");
            println!("Kept turning after losing the hold.");
        }
        hand::button(false);
        self.wait(HELD).await;
    }

    async fn follows_a_device_that_reports_places(&mut self) {
        let [x, y] = self.press().await;
        let mut told = true;
        for step in 1..=4 {
            told &= hand::report([x + step * STEP, y]);
            self.wait(16).await;
        }
        self.wait(HELD).await;
        let way = self.way() * self.with(|_, window, _| window.scale_factor());
        let right = (30. ..60.).contains(&way);
        assert!(!told || right, "40 px became {way}");
        if told {
            println!("Absolute positions moved the knob by {way} px for 40 px.");
        }
        hand::button(false);
        self.wait(HELD).await;
    }

    async fn reaches(&mut self) -> bool {
        for _ in 0..20 {
            let middle = self.with(|_, window, cx| {
                cx.activate(true);
                window.activate_window();
                #[cfg(target_os = "macos")]
                hand::front();
                let scale = if cfg!(target_os = "macos") {
                    1.
                } else {
                    window.scale_factor()
                };
                window
                    .bounds()
                    .center()
                    .map(|n| (f32::from(n) * scale) as i32)
            });
            let there = wrap::move_pointer(middle.x, middle.y).is_some();
            if !there || (hand::at()[0] - middle.x).abs() > 1 {
                if cfg!(target_os = "macos") {
                    self.wait(HELD).await;
                    continue;
                }
                return false;
            }
            hand::push(1);
            self.wait(HELD).await;
            if self.with(|knob, _, _| knob.pointer.is_some()) {
                return true;
            }
        }
        panic!("the window does not see the pointer");
    }

    async fn all(&mut self) {
        if !self.reaches().await {
            println!("No pointer to try here.");
            return;
        }
        self.turns_and_keeps_the_last_movement().await;
        self.lets_go_while_the_editor_hangs().await;
        self.goes_on_without_the_hold().await;
        self.follows_a_device_that_reports_places().await;
        self.turns_and_keeps_the_last_movement().await;
        println!("The pointer is held and let go.");
    }
}

fn main() {
    let here = std::env::args().any(|arg| arg == "here");
    if cfg!(target_os = "linux") && !here {
        println!("Say \"here\" to try the pointer of this screen.");
        return;
    }
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        usual(panic);
        let _ = std::panic::catch_unwind(|| hand::button(false));
        exit(1);
    }));
    spawn(|| {
        pause(PATIENCE);
        panic!("the pointer was not tried in time");
    });
    gpui_platform::application().run(|cx| {
        let bounds = Bounds::new(pos(200., 200.), size(px(400.), px(300.)));
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            #[cfg(target_os = "macos")]
            kind: gpui::WindowKind::PopUp,
            ..Default::default()
        };
        let window = cx.open_window(options, |window, cx| {
            cx.new(|cx| {
                cx.spawn_in(window, async move |knob, cx| {
                    let cx = cx.clone();
                    Trial { knob, cx }.all().await;
                    exit(0);
                })
                .detach();
                Knob {
                    cursor: Default::default(),
                    travel: None,
                    pointer: None,
                    start: Pos::default(),
                    value: Pos::default(),
                }
            })
        });
        cx.spawn(async move |_| window.await.map(drop).unwrap())
            .detach();
    });
}
