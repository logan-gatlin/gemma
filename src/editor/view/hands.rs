use super::{super::controls::Target, *};
use gemma::devices::Wish;
use gpui::{DispatchPhase, Keystroke, ScrollEvent};
use serde_json::json;
use std::sync::{LazyLock, atomic::Ordering};

const MOUSE_WHEEL: &str = "Mouse wheel";
const LINE: f32 = 1. / 60.;
const BOUNCE: Duration = Duration::from_millis(25);

type Keys = HashMap<String, (String, u32, u32)>;

static KEYS: LazyLock<Keys> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../../page/keys.json")).unwrap());

fn key_name(key: &str, code: &str) -> Option<String> {
    let kept = [
        "",
        "space",
        "escape",
        "tab",
        "delete",
        "backspace",
        "f",
        "home",
    ];
    let numbered = key.strip_prefix('f').unwrap_or_default();
    if kept.contains(&key) || numbered.parse::<u8>().is_ok() {
        return None;
    }
    Some(format!("Key {}", code.strip_prefix("Key").unwrap_or(code)))
}

#[cfg(target_os = "linux")]
fn scan_code(_: &str) -> u32 {
    gpui::SCAN_CODE.load(Ordering::Relaxed)
}

#[cfg(target_os = "macos")]
fn scan_code(_: &str) -> u32 {
    let event = objc2::MainThreadMarker::new()
        .and_then(|main| objc2_app_kit::NSApplication::sharedApplication(main).currentEvent());
    event.map_or(0, |event| event.keyCode().into())
}

#[cfg(target_os = "windows")]
fn scan_code(key: &str) -> u32 {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
    let mut units = key.encode_utf16();
    let (Some(unit), None) = (units.next(), units.next()) else {
        return 0;
    };
    match unsafe { VkKeyScanW(unit) } {
        -1 => 0,
        typed => unsafe { MapVirtualKeyW(typed as u32 & 0xff, MAPVK_VK_TO_VSC) },
    }
}

fn key_code(key: &str, scan: u32) -> Option<String> {
    let mut places = KEYS.iter();
    let place = places.find(|(_, (_, code, mac))| {
        let code = if cfg!(target_os = "macos") { mac } else { code };
        *code == scan
    });
    let place = place.map(|(name, _)| name.clone());
    let mut letters = key.chars();
    let (first, rest) = (letters.next()?.to_ascii_uppercase(), letters.as_str());
    let whole = format!("{first}{rest}");
    Some(match key {
        "left" | "right" | "up" | "down" => format!("Arrow{whole}"),
        "pageup" => "PageUp".into(),
        "pagedown" => "PageDown".into(),
        "menu" => "ContextMenu".into(),
        "print" | "sys_req" => "PrintScreen".into(),
        "scroll_lock" => "ScrollLock".into(),
        "space" | "escape" | "tab" | "enter" | "delete" | "backspace" | "insert" | "home"
        | "end" | "pause" | "help" | "add" | "subtract" | "multiply" | "divide" | "decimal"
        | "equal" => whole,
        _ if first == 'F' && rest.parse::<u8>().is_ok() => whole,
        _ if !rest.is_empty() => place?,
        _ if first.is_ascii_alphabetic() => format!("Key{first}"),
        _ => match place {
            Some(place) if place.starts_with("Digit") => place,
            place => {
                let mut signs = KEYS.iter();
                let sign = signs.find(|(_, (typed, ..))| typed.contains(first));
                sign.map(|(name, _)| name.clone()).or(place)?
            }
        },
    })
}

fn button_name(button: MouseButton) -> (u8, &'static str) {
    match button {
        MouseButton::Left => (1, "Left mouse button"),
        MouseButton::Right => (2, "Right mouse button"),
        MouseButton::Middle => (4, "Middle mouse button"),
        MouseButton::Navigate(gpui::NavigationDirection::Back) => (8, "Back mouse button"),
        MouseButton::Navigate(gpui::NavigationDirection::Forward) => (16, "Forward mouse button"),
    }
}

#[derive(Default)]
pub(in crate::editor) struct Hands {
    at: Option<[[f64; 2]; 2]>,
    buttons: u8,
    released: HashMap<String, gpui::Task<()>>,
    down: HashMap<u32, String>,
}

impl Editor {
    pub(super) fn hands(cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let editor = cx.entity().downgrade();
        canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                let on = editor.clone();
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                    let _ = on.update(cx, |this, _| {
                        if phase == DispatchPhase::Capture
                            && !window.keeps_input()
                            && window.is_window_active()
                        {
                            this.point(e.position, window);
                        }
                    });
                });
                let on = editor.clone();
                window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture && !window.keeps_input() {
                        let _ = on.update(cx, |this, cx| this.press_hand(e, window, cx));
                    }
                });
                window.on_mouse_event(move |e: &MouseUpEvent, phase, window, cx| {
                    let _ = editor.update(cx, |this, _| {
                        if phase == DispatchPhase::Capture && !window.keeps_input() {
                            let (bit, name) = button_name(e.button);
                            this.touch(name, json!(0));
                            this.hands.buttons &= !bit;
                            this.point(e.position, window);
                        }
                    });
                });
            },
        )
        .absolute()
    }

    fn touch(&self, control: &str, value: serde_json::Value) {
        self.worker.devices.touch(control, value);
    }

    fn touch_pointer(&self) {
        if let Some([at, size]) = self.hands.at {
            self.worker.devices.point(at, self.hands.buttons, size);
        }
    }

    fn point(&mut self, at: Pos, window: &Window) {
        if self.turning() {
            return;
        }
        let room = window.viewport_size();
        let (x, y) = (room.width / 2., room.height / 2.);
        let place = [(at.x - x).clamp(-x, x), (y - at.y).clamp(-y, y)];
        let exact = |part: Pixels| (f64::from(f32::from(part)) * 10.).round() / 10.;
        self.hands.at = Some([place, [room.width, room.height]].map(|pair| pair.map(exact)));
        self.touch_pointer();
    }

    fn press_hand(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let (bit, name) = button_name(e.button);
        if let Some(target) = &self.controls.learning {
            if self
                .node_at(e.position)
                .is_some_and(|(node, _)| *node == target.node)
            {
                window.prevent_default();
                cx.stop_propagation();
                self.touch(name, json!(1));
            } else {
                self.stop_learning(cx);
            }
            return;
        }
        let position = e.position;
        cx.defer_in(window, move |this, window, _| {
            if window.keeps_input() || this.turning() || this.controls.learning.is_some() {
                return;
            }
            this.hands.buttons |= bit;
            this.point(position, window);
        });
    }

    fn wheel_at(&self, at: Pos) -> bool {
        let Some((id, _)) = self.node_at(at) else {
            return false;
        };
        let learning = self.controls.learning.as_ref();
        learning.is_some_and(|target| target.node == id)
            || self.worker.devices.takes("mouse:")
                && self.worker.snapshot.interfaces.get(id).is_some_and(|spec| {
                    let mut values = spec.config.values();
                    values.any(|value| value == MOUSE_WHEEL)
                })
    }

    pub(super) fn turn_wheel(&mut self, e: &ScrollEvent) -> bool {
        let delta = e.delta;
        let lines = f32::from(delta.pixel_delta(px(1.)).y);
        let lines = if delta.precise() { lines / 28. } else { lines };
        self.worker.devices.wheel(f64::from(lines / WHEEL_NOTCH));
        if e.modifiers.modified() || !self.wheel_at(e.position) {
            return false;
        }
        self.touch(MOUSE_WHEEL, json!({ "by": f64::from(lines * LINE) }));
        true
    }

    pub(super) fn press_key(&mut self, key: &Keystroke, repeats: bool, cx: &mut Context<Self>) {
        let learning = self.controls.learning.is_some();
        if learning && key.key == "escape" {
            self.stop_learning(cx);
            cx.stop_propagation();
            return;
        }
        let scan = scan_code(&key.key);
        let code = key_code(&key.key, scan).filter(|_| !repeats);
        let name = code.as_ref().and_then(|code| key_name(&key.key, code));
        if let Some(code) = code {
            let counts = learning || !self.typing(cx);
            if !learning && counts {
                self.hands.released.remove(&key.key);
                self.worker.devices.press(&code, true);
            }
            if scan != 0 && counts {
                self.hands.down.insert(scan, code);
            }
        }
        if key.modifiers.modified() {
            return;
        }
        if learning {
            cx.stop_propagation();
        }
        let Some(name) = name else {
            return;
        };
        if learning {
            self.hands.released.remove(&key.key);
            self.touch(&name, json!(1));
        }
    }

    pub(super) fn press_modifiers(&self, held: gpui::Modifiers, cx: &gpui::App) {
        let types = self.typing(cx);
        let held = [held.control, held.shift, held.alt, held.platform];
        let keys = ["Control", "Shift", "Alt", "Meta"].into_iter().zip(held);
        for ((key, down), right) in keys.zip(&gpui::RIGHT_SIDE) {
            let right = right.load(Ordering::Relaxed);
            for (side, here) in [("Left", !right), ("Right", right)] {
                let down = down && here && !types;
                self.worker.devices.press(&format!("{key}{side}"), down);
            }
        }
    }

    fn typing(&self, cx: &gpui::App) -> bool {
        self.controls.entry.is_some() || !self.canvas_focused(cx)
    }

    pub(super) fn release_key(&mut self, key: &Keystroke, cx: &mut Context<Self>) {
        let down = |name: &String| self.worker.devices.last(name) == Some(json!(1));
        let scan = scan_code(&key.key);
        let code = self.hands.down.remove(&scan);
        let code = code.or_else(|| key_code(&key.key, scan));
        let name = code.as_ref().and_then(|code| key_name(&key.key, code));
        let (name, key) = (name.filter(down), key.key.clone());
        let released = key.clone();
        let release = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(BOUNCE).await;
            let _ = this.update(cx, |this, _| {
                this.hands.released.remove(&released);
                let mut held = this.hands.down.values();
                if held.any(|held| Some(held) == code.as_ref()) {
                    return;
                }
                if let Some(name) = name {
                    this.touch(&name, json!(0));
                }
                if let Some(code) = code {
                    this.worker.devices.press(&code, false);
                }
            });
        });
        self.hands.released.insert(key, release);
    }

    pub(in crate::editor) fn hands_off(&mut self, cx: &mut Context<Self>) {
        self.hands.buttons = 0;
        self.hands.down.clear();
        self.touch_pointer();
        self.worker.devices.let_go();
        self.stop_learning(cx);
    }

    pub(super) fn learn(&mut self, target: Target, wish: Wish, cx: &mut Context<Self>) {
        self.worker.learn(target.clone(), wish);
        self.controls.learning = Some(target);
        cx.notify();
    }

    fn stop_learning(&mut self, cx: &mut Context<Self>) {
        if self.controls.learning.take().is_some() {
            self.worker.devices.stop_learning();
            cx.notify();
        }
    }

    pub(in crate::editor) fn learned(
        &mut self,
        target: &Target,
        value: String,
        asked: bool,
        cx: &mut Context<Self>,
    ) {
        let learning = self.controls.learning.take_if(|held| held == target);
        if learning.is_some() || !asked {
            self.worker
                .set_field(&target.node, &target.key, value.into());
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_has_the_name_that_a_web_page_gives_it() {
        let scan = |name: &str| {
            let (_, scan, mac) = KEYS[name];
            if cfg!(target_os = "macos") { mac } else { scan }
        };
        for (key, place, name) in [
            ("a", 0, Some("KeyA")),
            ("m", scan("Semicolon"), Some("KeyM")),
            ("&", scan("Digit1"), Some("Digit1")),
            ("!", scan("Digit1"), Some("Digit1")),
            ("eacute", scan("Digit2"), Some("Digit2")),
            ("é", scan("Digit2"), Some("Digit2")),
            ("/", scan("Digit7"), Some("Digit7")),
            ("#", scan("Backslash"), Some("Backslash")),
            ("-", scan("Slash"), Some("Minus")),
            ("1", 0, Some("Digit1")),
            ("?", 0, Some("Slash")),
            ("ß", scan("Minus"), Some("Minus")),
            ("eacute", 0, None),
            ("xf86audioplay", 0, None),
            ("space", 0, Some("Space")),
            ("enter", 0, Some("Enter")),
            ("f12", 0, Some("F12")),
            ("left", 0, Some("ArrowLeft")),
            ("pageup", 0, Some("PageUp")),
            ("menu", 0, Some("ContextMenu")),
            ("print", 0, Some("PrintScreen")),
            ("scroll_lock", 0, Some("ScrollLock")),
            ("add", 0, Some("Add")),
        ] {
            assert_eq!(key_code(key, place).as_deref(), name, "{key}");
        }
    }
}
