#[cfg(target_os = "linux")]
mod desk;
#[cfg(target_os = "linux")]
mod direct;
#[cfg(not(target_os = "linux"))]
mod direct {
    use super::pages::Map;
    use std::{fs::File, sync::Arc};

    pub fn open(
        _: &wgpu::Adapter,
        _: &wgpu::DeviceDescriptor,
    ) -> Option<(wgpu::Device, wgpu::Queue)> {
        None
    }

    pub fn lend(_: &wgpu::Device, _: &Arc<Map>, _: &File) -> Option<wgpu::Buffer> {
        None
    }
}
mod mark;
mod pages;
mod paint;

use gemma_shared::system;
use mark::ROUND;
use paint::{Gpu, Link};
use serde::{Deserialize, Serialize};
use std::{
    any::Any,
    collections::{BTreeMap, HashMap},
    fs::File,
    io::{self, Write},
    path::PathBuf,
    sync::{Arc, MutexGuard, PoisonError, atomic::Ordering::Relaxed, mpsc},
    thread,
    time::{Duration, Instant},
};
#[cfg(target_os = "linux")]
use winit::platform::wayland::{ActiveEventLoopExtWayland, WindowAttributesWayland};
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalPosition,
    event::{ButtonSource, ElementState, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    icon::{Icon, RgbaIcon},
    keyboard::{Key, NamedKey},
    monitor::{Fullscreen, MonitorHandle},
    window::{Window, WindowAttributes, WindowId},
};

const LOOK: Duration = Duration::from_secs(1);
const REST: Duration = Duration::from_secs(2);

pub type Place = [f64; 4];
pub type Wanted = BTreeMap<String, Option<PathBuf>>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Monitor {
    pub id: String,
    pub name: String,
    pub place: Place,
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub gone: bool,
}

impl Monitor {
    pub fn overlaps(&self, other: &Self) -> bool {
        let ([x, y, w, h], [left, top, wide, high]) = (self.place, other.place);
        x < left + wide && left < x + w && y < top + high && top < y + h
    }
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Word {
    Monitors(Vec<Monitor>),
    Alive(bool),
    Quit,
    Sized {
        monitor: String,
        width: u32,
        height: u32,
    },
    Missed(String),
    Presented(String),
    Pointed {
        at: [f64; 2],
        size: [f64; 2],
        buttons: u8,
        wheel: f64,
    },
    Closed(String),
    Escaped(String),
}

fn leave(code: i32) -> ! {
    unsafe { libc::_exit(code) }
}

fn say(word: &Word) {
    let line = serde_json::to_string(word).expect("a word");
    if writeln!(io::stdout().lock(), "{line}").is_err() {
        leave(0);
    }
}

pub fn command() -> i32 {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        usual(panic);
        leave(1);
    }));
    match run() {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("gemma windows: {error}");
            1
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let events = EventLoop::new()?;
    let (orders, wanted) = mpsc::channel();
    let proxy = events.create_proxy();
    thread::spawn(move || {
        for line in io::stdin().lines().map_while(Result::ok) {
            let Ok(next) = serde_json::from_str::<Option<Wanted>>(&line) else {
                break;
            };
            let _ = orders.send(next);
            proxy.wake_up();
        }
        leave(0);
    });
    events.run_app(Box::new(Screens {
        orders: wanted,
        wanted: Wanted::new(),
        seen: vec![],
        monitors: vec![],
        shown: HashMap::new(),
        gpu: None,
        stage: None,
    }))?;
    Ok(())
}

struct Shown {
    awake: Option<Box<dyn Any>>,
    window: Arc<dyn Window>,
    link: Arc<Link>,
    rests: Option<Instant>,
    pointer: [f64; 2],
    over: bool,
    buttons: u8,
}

#[derive(Clone, Copy, Default)]
struct Menu {
    from: [f64; 2],
    middle: [f64; 2],
    scale: f64,
    open: bool,
    lit: bool,
}

impl Menu {
    fn new(from: [f64; 2], room: [f64; 2], scale: f64) -> Self {
        let edge = (ROUND + 10.) * scale;
        let inside = |n: usize| from[n].min(room[n] - edge).max(edge);
        Self {
            from,
            middle: [inside(0), inside(1)],
            scale,
            open: true,
            lit: true,
        }
    }

    fn holds(&self, [x, y]: [f64; 2]) -> bool {
        let near = |to: [f64; 2], far: f64| (x - to[0]).hypot(y - to[1]) < far * self.scale;
        self.open && (near(self.middle, ROUND) || near(self.from, 4.))
    }
}

impl Shown {
    fn room(&self) -> [f64; 2] {
        let room = self.window.surface_size();
        [room.width, room.height].map(f64::from)
    }

    fn menu(&self) -> MutexGuard<'_, Menu> {
        self.link
            .menu
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn wake(&mut self) {
        if self.rests.is_none() {
            self.window.set_cursor_visible(true);
        }
        self.rests = Some(Instant::now() + REST);
    }

    fn sleep(&mut self) {
        self.rests = None;
        self.window.set_cursor_visible(false);
        self.menu().open = false;
    }

    fn point(&mut self, to: PhysicalPosition<f64>) {
        (self.pointer, self.over) = ([to.x, to.y], true);
        self.tell(0.);
    }

    fn tell(&self, wheel: f64) {
        let picture = *self
            .link
            .picture
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let (at, size) = placed(self.pointer, self.room(), picture);
        say(&Word::Pointed {
            at,
            size,
            buttons: self.buttons,
            wheel,
        });
    }
}

fn placed([x, y]: [f64; 2], room: [f64; 2], picture: Option<[f64; 2]>) -> ([f64; 2], [f64; 2]) {
    let size = picture.unwrap_or(room);
    let scale = (room[0] / size[0]).min(room[1] / size[1]);
    let at = [x - room[0] / 2., room[1] / 2. - y];
    (at.map(|n| n / scale), size)
}

impl Drop for Shown {
    fn drop(&mut self) {
        if self.buttons != 0 {
            self.buttons = 0;
            self.tell(0.);
        }
        self.awake = None;
        self.link.closed.store(true, Relaxed);
    }
}

type Seen = (String, Option<(i32, i32)>, (u32, u32), f64);

struct Screens {
    orders: mpsc::Receiver<Option<Wanted>>,
    wanted: Wanted,
    seen: Vec<Seen>,
    monitors: Vec<Monitor>,
    shown: HashMap<String, Shown>,
    gpu: Option<Arc<Gpu>>,
    stage: Option<File>,
}

fn known(events: &dyn ActiveEventLoop) -> impl Iterator<Item = MonitorHandle> {
    let handles = events.available_monitors();
    handles.filter(|handle| handle.current_video_mode().is_some())
}

fn connector(handle: &MonitorHandle) -> String {
    let name = handle.name().map(|name| name.into_owned());
    name.unwrap_or_else(|| format!("Monitor {}", handle.id()))
}

fn seen(handle: &MonitorHandle) -> Seen {
    let size = handle.current_video_mode().map(|mode| mode.size());
    (
        connector(handle),
        handle.position().map(Into::into),
        size.map_or((0, 0), Into::into),
        handle.scale_factor(),
    )
}

fn named(mut monitors: Vec<Monitor>) -> Vec<Monitor> {
    let models: Vec<_> = monitors.iter().map(|m| m.name.clone()).collect();
    for monitor in &mut monitors {
        let alike = models.iter().filter(|model| **model == monitor.name);
        let nameless = matches!(monitor.name.as_str(), "" | "Unknown" | "unknown");
        if nameless || monitor.name.starts_with("0x") || alike.count() > 1 {
            monitor.name.clone_from(&monitor.id);
        }
    }
    monitors
}

fn describe(events: &dyn ActiveEventLoop, seen: &[Seen]) -> Vec<Monitor> {
    #[cfg(target_os = "linux")]
    let mut outputs = desk::outputs(events.is_wayland());
    #[cfg(not(target_os = "linux"))]
    let _ = events;
    let monitors = seen.iter().map(|(id, at, (width, height), scale)| {
        let (x, y) = at.unwrap_or_default();
        let scale = system::pixels_per_step(*scale);
        #[allow(unused_mut)]
        let mut monitor = Monitor {
            id: id.clone(),
            name: String::new(),
            place: [x.into(), y.into(), (*width).into(), (*height).into()].map(|n: f64| n / scale),
            width: *width,
            height: *height,
            gone: false,
        };
        #[cfg(target_os = "linux")]
        if let Some(output) = outputs.remove(id) {
            monitor.name = output.model;
            monitor.place = output.place.unwrap_or(monitor.place);
        }
        let [_, _, w, h] = monitor.place;
        if (w > h) != (width > height) {
            std::mem::swap(&mut monitor.width, &mut monitor.height);
        }
        monitor
    });
    named(monitors.collect())
}

impl Screens {
    fn look(&mut self, events: &dyn ActiveEventLoop) {
        let seen: Vec<_> = known(events).map(|m| seen(&m)).collect();
        if seen == self.seen {
            return;
        }
        let monitors = describe(events, &seen);
        self.seen = seen;
        if monitors != self.monitors {
            say(&Word::Monitors(monitors.clone()));
            self.monitors = monitors;
        }
        self.settle(events);
    }

    fn settle(&mut self, events: &dyn ActiveEventLoop) {
        let (wanted, monitors) = (&self.wanted, &self.monitors);
        self.shown
            .retain(|id, _| wanted.contains_key(id) && monitors.iter().any(|m| m.id == *id));
        let missing: Vec<_> = known(events)
            .filter(|handle| {
                let id = connector(handle);
                wanted.contains_key(&id) && !self.shown.contains_key(&id)
            })
            .collect();
        for handle in missing {
            if let Err(error) = self.open(events, handle) {
                eprintln!("gemma windows: {error}");
                leave(1);
            }
        }
        for (id, page) in &mut self.wanted {
            let Some(page) = page.take() else { continue };
            if let Some(shown) = self.shown.get(id) {
                *shown
                    .link
                    .page
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner) = Some(page);
            } else {
                let _ = std::fs::remove_file(page);
            }
        }
        if self.shown.is_empty() {
            self.stage = None;
        } else if self.stage.is_none() {
            self.stage = gemma_shared::perform();
        }
    }

    fn open(
        &mut self,
        events: &dyn ActiveEventLoop,
        handle: MonitorHandle,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let monitor = connector(&handle);
        let logo = crate::icons::program();
        let (width, height) = logo.dimensions();
        let icon = Icon::from(RgbaIcon::new(logo.into_raw(), width, height)?);
        #[allow(unused_mut)]
        let mut look = WindowAttributes::default().with_title("Gemma");
        #[cfg(target_os = "windows")]
        {
            let taskbar = winit::platform::windows::WindowAttributesWindows::default()
                .with_taskbar_icon(Some(icon.clone()));
            look = look.with_platform_attributes(Box::new(taskbar));
        }
        #[cfg(target_os = "linux")]
        if events.is_wayland() {
            let named = WindowAttributesWayland::default().with_name("gemma", "");
            look = look.with_platform_attributes(Box::new(named));
        } else {
            if let Some(mode) = handle.current_video_mode() {
                look = look.with_surface_size(mode.size());
            }
            if let Some(position) = handle.position() {
                look = look.with_position(position);
            }
        }
        let look = look.with_fullscreen(Some(Fullscreen::Borderless(Some(handle))));
        let window: Arc<dyn Window> = events
            .create_window(look.with_window_icon(Some(icon)))?
            .into();
        #[cfg(windows)]
        if let winit::raw_window_handle::RawWindowHandle::Win32(handle) =
            window.rwh_06_window_handle().window_handle()?.as_raw()
        {
            unsafe {
                windows_sys::Win32::UI::Shell::SetWindowSubclass(
                    handle.hwnd.get() as _,
                    Some(ending),
                    0,
                    0,
                );
            }
        }
        window.set_cursor_visible(false);
        window.focus_window();
        let (gpu, surface) = Gpu::open(
            self.gpu.as_ref(),
            events.owned_display_handle(),
            window.clone(),
        )?;
        self.gpu = Some(gpu.clone());
        let link = Arc::new(Link::default());
        let proxy = events.create_proxy();
        paint::start(
            gpu,
            surface,
            window.clone(),
            link.clone(),
            monitor.clone(),
            proxy,
        );
        #[cfg(target_os = "linux")]
        let awake = desk::keep_awake(&*window)
            .inspect_err(|error| eprintln!("gemma windows: the monitor may go to sleep: {error}"))
            .ok();
        #[cfg(not(target_os = "linux"))]
        let awake = None;
        let shown = Shown {
            awake,
            window,
            link,
            rests: None,
            pointer: [0., 0.],
            over: false,
            buttons: 0,
        };
        self.shown.insert(monitor, shown);
        Ok(())
    }

    fn close(&mut self, monitor: String, word: fn(String) -> Word) {
        self.shown.remove(&monitor);
        self.wanted.remove(&monitor);
        say(&word(monitor));
    }
}

#[cfg(windows)]
unsafe extern "system" fn ending(
    window: windows_sys::Win32::Foundation::HWND,
    message: u32,
    first: usize,
    second: isize,
    _: usize,
    _: usize,
) -> isize {
    use windows_sys::Win32::UI::{Shell::DefSubclassProc, WindowsAndMessaging::WM_ENDSESSION};
    if message == WM_ENDSESSION && first != 0 {
        say(&Word::Quit);
    }
    unsafe { DefSubclassProc(window, message, first, second) }
}

#[cfg(target_os = "macos")]
impl Drop for Screens {
    fn drop(&mut self) {
        say(&Word::Quit);
    }
}

impl ApplicationHandler for Screens {
    fn can_create_surfaces(&mut self, events: &dyn ActiveEventLoop) {
        self.look(events);
        if self.monitors.is_empty() {
            say(&Word::Monitors(vec![]));
        }
    }

    fn proxy_wake_up(&mut self, events: &dyn ActiveEventLoop) {
        while let Ok(wanted) = self.orders.try_recv() {
            if let Some(wanted) = wanted {
                self.wanted = wanted;
                self.settle(events);
            } else {
                let ready = self.shown.values().any(|s| s.link.painted.load(Relaxed));
                say(&Word::Alive(ready));
            }
        }
    }

    fn about_to_wait(&mut self, events: &dyn ActiveEventLoop) {
        self.look(events);
        let now = Instant::now();
        for shown in self.shown.values_mut() {
            if shown.rests.is_some_and(|rests| rests <= now) {
                shown.sleep();
            }
        }
        let rests = self.shown.values().filter_map(|shown| shown.rests).min();
        let next = rests.into_iter().fold(now + LOOK, Instant::min);
        events.set_control_flow(ControlFlow::WaitUntil(next));
    }

    fn window_event(&mut self, _: &dyn ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some((monitor, shown)) = self.shown.iter_mut().find(|(_, s)| s.window.id() == id)
        else {
            return;
        };
        let word: fn(String) -> Word = match event {
            WindowEvent::CloseRequested => Word::Closed,
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed
                    && event.logical_key == Key::Named(NamedKey::Escape) =>
            {
                Word::Escaped
            }
            WindowEvent::PointerMoved {
                position,
                primary: true,
                ..
            } => {
                shown.point(position);
                shown.wake();
                let mut menu = shown.menu();
                menu.lit = menu.holds(position.into());
                return;
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let wheel = match delta {
                    MouseScrollDelta::LineDelta(_, lines) => f64::from(lines) / 3.,
                    MouseScrollDelta::PixelDelta(by) => by.y / 84.,
                    _ => return,
                };
                shown.tell(wheel);
                return;
            }
            WindowEvent::PointerButton {
                state,
                position,
                primary: true,
                button,
                ..
            } => {
                let pressed = state == ElementState::Pressed;
                let bit = match button {
                    ButtonSource::Mouse(MouseButton::Left) | ButtonSource::Touch { .. } => 1,
                    ButtonSource::Mouse(MouseButton::Right) => 2,
                    ButtonSource::Mouse(MouseButton::Middle) => 4,
                    ButtonSource::Mouse(MouseButton::Back) => 8,
                    ButtonSource::Mouse(MouseButton::Forward) => 16,
                    _ => return,
                };
                if pressed {
                    shown.buttons |= bit;
                } else {
                    shown.buttons &= !bit;
                }
                shown.point(position);
                let right = bit == 2;
                let open = shown.menu().open;
                if pressed && shown.menu().holds(position.into()) {
                    let monitor = monitor.clone();
                    return self.close(monitor, Word::Closed);
                }
                if pressed && (open || right) {
                    if right {
                        let scale = shown.window.scale_factor();
                        *shown.menu() = Menu::new(position.into(), shown.room(), scale);
                    } else {
                        shown.menu().open = false;
                    }
                    return shown.wake();
                }
                if right {
                    return;
                }
                if pressed {
                    shown.window.focus_window();
                }
                return;
            }
            WindowEvent::PointerLeft { primary: true, .. } => {
                shown.over = false;
                return;
            }
            WindowEvent::RedrawRequested => {
                shown.link.uncovered.store(true, Relaxed);
                if shown.over {
                    shown.tell(0.);
                }
                return;
            }
            _ => return,
        };
        let monitor = monitor.clone();
        self.close(monitor, word);
    }
}

#[test]
fn the_mouse_counts_in_pixels_of_the_picture() {
    let room = [1920., 1080.];
    assert_eq!(
        placed([0., 0.], room, None),
        ([-960., 540.], [1920., 1080.])
    );
    let square = Some([540., 540.]);
    assert_eq!(
        placed([1500., 1080.], room, square),
        ([270., -270.], [540., 540.])
    );
}

#[test]
fn one_right_click_never_closes_and_two_in_one_place_do() {
    let room = [1920., 1080.];
    let corner = [1., 1079.];
    assert!(!Menu::default().holds(corner));
    let menu = Menu::new(corner, room, 1.);
    assert_eq!(menu.middle, [57., 1023.]);
    assert!(menu.holds(corner) && menu.holds([90., 1000.]));
    assert!(!menu.holds([20., 1060.]) && !menu.holds([200., 900.]));
}

#[test]
fn monitors_are_named_by_their_model_unless_two_share_it() {
    let names = |list: &[(&str, &str)]| {
        let monitors = list.iter().map(|(id, name)| Monitor {
            id: (*id).into(),
            name: (*name).into(),
            place: [0.; 4],
            width: 1,
            height: 1,
            gone: false,
        });
        named(monitors.collect())
            .into_iter()
            .map(|m| m.name)
            .collect::<Vec<_>>()
    };
    assert_eq!(names(&[("DP-1", "Dell"), ("DP-2", "LG")]), ["Dell", "LG"]);
    assert_eq!(names(&[("DP-1", "LG"), ("DP-2", "LG")]), ["DP-1", "DP-2"]);
    assert_eq!(
        names(&[("DP-1", "Unknown"), ("DP-2", "LG")]),
        ["DP-1", "LG"]
    );
}
