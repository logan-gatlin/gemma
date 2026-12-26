use super::{super::controls::Target, *};
use gemma::devices::{POINTER, Wish};
use gpui::{DispatchPhase, Keystroke, ScrollEvent};
use serde_json::json;

const MOUSE_WHEEL: &str = "Mouse wheel";
const LINE: f32 = 1. / 60.;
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
    at: Option<[f32; 4]>,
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
        if let Some([x, y, width, height]) = self.hands.at {
            let down = self.hands.down;
            self.touch(POINTER, json!([x, y, down, width, height]));
        }
    }

    fn point(&mut self, at: Pos, window: &Window) {
        if self.turning() {
            return;
        }
        let room = window.viewport_size();
        let (x, y) = (room.width / 2., room.height / 2.);
        let place = [(at.x - x).clamp(-x, x), (y - at.y).clamp(-y, y)];
        let [x, y] = place.map(|part| (f32::from(part) * 10.).round() / 10.);
        self.hands.at = Some([x, y, room.width.into(), room.height.into()]);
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
        if e.modifiers.modified() || !self.wheel_at(e.position) {
            return false;
        }
        let delta = e.delta;
        let lines = f32::from(delta.pixel_delta(px(1.)).y);
        let lines = if delta.precise() { lines / 28. } else { lines };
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
        if key.modifiers.modified() {
            return;
        }
        if learning {
            cx.stop_propagation();
        }
        let Some(name) = key_name(&key.key) else {
            return;
        };
        let typing = self.controls.entry.is_some() || !self.canvas_focused(cx);
        if learning || !typing && self.worker.devices.takes(&name) {
            self.hands.released.remove(&name);
            self.touch(&name, json!(1));
        }
    }

    pub(super) fn release_key(&mut self, key: &Keystroke, cx: &mut Context<Self>) {
        let Some(name) = key_name(&key.key) else {
            return;
        };
        if self.worker.devices.last(&name) != Some(json!(1)) {
            return;
        }
        let control = name.clone();
        let release = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(BOUNCE).await;
            let _ = this.update(cx, |this, _| {
                this.hands.released.remove(&control);
                this.touch(&control, json!(0));
            });
        });
        self.hands.released.insert(name, release);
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
