use super::{super::controls::Target, *};
use gemma::devices::Wish;
use gpui::{DispatchPhase, Keystroke, ScrollEvent};
use serde_json::json;
use std::sync::atomic::Ordering;

const MOUSE_WHEEL: &str = "Mouse wheel";
const LINE: f32 = 1. / 60.;
const NOTCH: f32 = 3.;
const SIGNS: [(&str, &str); 21] = [
    ("Digit1", "1!"),
    ("Digit2", "2@"),
    ("Digit3", "3#"),
    ("Digit4", "4$"),
    ("Digit5", "5%"),
    ("Digit6", "6^"),
    ("Digit7", "7&"),
    ("Digit8", "8*"),
    ("Digit9", "9("),
    ("Digit0", "0)"),
    ("Minus", "-_"),
    ("Equal", "=+"),
    ("BracketLeft", "[{"),
    ("BracketRight", "]}"),
    ("Backslash", "\\|"),
    ("Semicolon", ";:"),
    ("Quote", "'\""),
    ("Backquote", "`~"),
    ("Comma", ",<"),
    ("Period", ".>"),
    ("Slash", "/?"),
];
const BOUNCE: Duration = Duration::from_millis(25);

fn key_name(key: &str) -> Option<String> {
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
    let mut letters = key.chars();
    let first = letters.next()?.to_uppercase();
    Some(format!("Key {first}{}", letters.as_str()))
}

fn key_code(key: &str) -> Option<String> {
    let mut letters = key.chars();
    let (first, rest) = (letters.next()?.to_ascii_uppercase(), letters.as_str());
    if rest.is_empty() && first.is_ascii_alphabetic() {
        return Some(format!("Key{first}"));
    }
    let whole = format!("{first}{rest}");
    Some(match key {
        "left" | "right" | "up" | "down" => format!("Arrow{whole}"),
        "pageup" => "PageUp".into(),
        "pagedown" => "PageDown".into(),
        "menu" => "ContextMenu".into(),
        _ if rest.is_empty() => {
            let found = SIGNS.iter().find(|(_, signs)| signs.contains(first));
            found.map(|(name, _)| (*name).to_owned())?
        }
        _ => whole,
    })
}

fn button_name(button: MouseButton) -> &'static str {
    match button {
        MouseButton::Left => "Left mouse button",
        MouseButton::Right => "Right mouse button",
        MouseButton::Middle => "Middle mouse button",
        MouseButton::Navigate(gpui::NavigationDirection::Back) => "Back mouse button",
        MouseButton::Navigate(gpui::NavigationDirection::Forward) => "Forward mouse button",
    }
}

#[derive(Default)]
pub(in crate::editor) struct Hands {
    at: Option<[[f64; 2]; 2]>,
    down: bool,
    released: HashMap<String, gpui::Task<()>>,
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
                        if phase == DispatchPhase::Capture && window.is_window_active() {
                            this.point(e.position, window);
                        }
                    });
                });
                let on = editor.clone();
                window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture {
                        let _ = on.update(cx, |this, cx| this.press_hand(e, window, cx));
                    }
                });
                window.on_mouse_event(move |e: &MouseUpEvent, phase, _, cx| {
                    let _ = editor.update(cx, |this, _| {
                        if phase == DispatchPhase::Capture && !this.controls.lent {
                            this.touch(button_name(e.button), json!(0));
                            if e.button == MouseButton::Left {
                                this.hands.down = false;
                                this.touch_pointer();
                            }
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
            self.worker.devices.point(at, self.hands.down, size);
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
        let button = e.button;
        if let Some(target) = &self.controls.learning {
            if self
                .node_under(e.position)
                .is_some_and(|node| *node == target.node)
            {
                window.prevent_default();
                cx.stop_propagation();
                self.touch(button_name(button), json!(1));
            } else {
                self.stop_learning(cx);
            }
            return;
        }
        let position = e.position;
        cx.defer_in(window, move |this, window, _| {
            if this.turning() || this.controls.pressed.is_some() || this.controls.learning.is_some()
            {
                return;
            }
            this.point(position, window);
            this.touch(button_name(button), json!(1));
            if button == MouseButton::Left {
                this.hands.down = true;
                this.touch_pointer();
            }
        });
    }

    fn wheel_at(&self, at: Pos) -> bool {
        let Some(id) = self.node_under(at) else {
            return false;
        };
        let learning = self.controls.learning.as_ref();
        learning.is_some_and(|target| target.node == id)
            || self.worker.devices.takes(MOUSE_WHEEL)
                && self.worker.snapshot.interfaces.get(id).is_some_and(|spec| {
                    let mut values = spec.config.values();
                    values.any(|value| value == MOUSE_WHEEL)
                })
    }

    pub(super) fn turn_wheel(&mut self, e: &ScrollEvent) -> bool {
        let delta = e.delta;
        let lines = f32::from(delta.pixel_delta(px(1.)).y);
        let lines = if delta.precise() { lines / 28. } else { lines };
        self.worker.devices.wheel(f64::from(lines / NOTCH));
        if e.modifiers.modified() || !self.wheel_at(e.position) {
            return false;
        }
        self.touch(MOUSE_WHEEL, json!({ "by": f64::from(lines * LINE) }));
        true
    }

    pub(super) fn press_key(&mut self, key: &Keystroke, cx: &mut Context<Self>) {
        let learning = self.controls.learning.is_some();
        if learning && key.key == "escape" {
            self.stop_learning(cx);
            cx.stop_propagation();
            return;
        }
        let name = key_name(&key.key);
        if !learning
            && !self.typing(cx)
            && let Some(code) = key_code(&key.key)
        {
            self.hands.released.remove(&key.key);
            self.worker.devices.press(&code, true);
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
        if learning || !self.typing(cx) && self.worker.devices.takes(&name) {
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
        let name = key_name(&key.key).filter(down);
        let (code, key) = (key_code(&key.key), key.key.clone());
        let released = key.clone();
        let release = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(BOUNCE).await;
            let _ = this.update(cx, |this, _| {
                this.hands.released.remove(&released);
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
        self.hands.down = false;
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
