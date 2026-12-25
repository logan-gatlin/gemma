use super::{Drag, Editor, Pos, controls::Gesture};
use gpui::{
    Context, Entity, HitboxBehavior, IntoElement, LongPressEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, PlatformInput, Task, TouchDragEvent, TouchPhase, Window, canvas,
    prelude::*,
};
use std::time::{Duration, Instant};

#[cfg(target_os = "linux")]
mod wayland;

const HOLD: Duration = Duration::from_millis(480);
const STILL: f64 = 6.;
const AGAIN: Duration = Duration::from_millis(400);
const NEAR: f64 = 24.;

struct Press {
    button: MouseButton,
    from: Pos,
    clicks: usize,
    hold: Option<Task<()>>,
}

#[derive(Default)]
pub(super) struct Finger {
    press: Option<Press>,
    tapped: Option<(Instant, Pos, usize)>,
    #[cfg(target_os = "linux")]
    screen: Option<wayland::Screen>,
}

pub(super) fn touchable() -> impl IntoElement {
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        |_, hitbox, window, _| {
            window.on_mouse_event(move |e: &TouchDragEvent, phase, window, _| {
                let starts = phase.bubble() && e.phase == TouchPhase::Started;
                if starts && hitbox.should_handle_scroll(window) {
                    window.prevent_default();
                }
            });
        },
    )
    .absolute()
    .inset_0()
}

fn send(
    events: impl IntoIterator<Item = PlatformInput> + 'static,
    window: &Window,
    cx: &mut gpui::App,
) {
    window.defer(cx, |window, cx| {
        for event in events {
            window.dispatch_event(event, cx);
        }
    });
}

fn moved(position: Pos, pressed_button: Option<MouseButton>) -> PlatformInput {
    PlatformInput::MouseMove(MouseMoveEvent {
        position,
        pressed_button,
        ..Default::default()
    })
}

fn down(button: MouseButton, position: Pos, click_count: usize) -> PlatformInput {
    PlatformInput::MouseDown(MouseDownEvent {
        button,
        position,
        click_count,
        ..Default::default()
    })
}

fn up(button: MouseButton, position: Pos, click_count: usize) -> PlatformInput {
    PlatformInput::MouseUp(MouseUpEvent {
        button,
        position,
        click_count,
        ..Default::default()
    })
}

pub(super) trait Touched: Sized + 'static {
    fn finger(&mut self) -> &mut Finger;
    fn front(&self) -> &Entity<Editor>;

    #[cfg(target_os = "linux")]
    fn feel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.finger().screen = wayland::Screen::open(window);
        self.look_for_touch(window, cx);
        cx.observe_window_activation(window, Self::look_for_touch)
            .detach();
        cx.on_app_quit(|this, _| {
            this.finger().screen = None;
            async {}
        })
        .detach();
    }

    #[cfg(target_os = "linux")]
    fn look_for_touch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use futures::StreamExt as _;
        let screen = self.finger().screen.as_mut();
        let Some(mut touches) = screen.and_then(wayland::Screen::listen) else {
            return;
        };
        cx.spawn_in(window, async move |_, cx| {
            while let Some(touch) = touches.next().await {
                let ends = matches!(touch.phase, TouchPhase::Ended | TouchPhase::Cancelled);
                let events = [PlatformInput::Touch(touch)]
                    .into_iter()
                    .chain(ends.then(|| PlatformInput::MouseExited(Default::default())));
                for event in events {
                    if cx
                        .update(|window, cx| window.dispatch_event(event, cx))
                        .is_err()
                    {
                        return;
                    }
                }
            }
        })
        .detach();
    }

    fn fingers(cx: &Context<Self>) -> impl IntoElement + use<Self> {
        let tabs = cx.weak_entity();
        canvas(
            |_, _, _| (),
            move |_, (), window, _| {
                let held = tabs.clone();
                window.on_mouse_event(move |e: &TouchDragEvent, phase, window, cx| {
                    let known = e.phase != TouchPhase::Started || window.default_prevented();
                    if phase.bubble() && known {
                        let _ = tabs.update(cx, |tabs, cx| {
                            tabs.touch(e.phase, e.position, MouseButton::Left, window, cx);
                        });
                    }
                });
                window.on_mouse_event(move |e: &LongPressEvent, phase, window, cx| {
                    if phase.bubble() {
                        window.prevent_default();
                        let _ = held.update(cx, |tabs, cx| {
                            tabs.touch(e.phase, e.position, MouseButton::Right, window, cx);
                        });
                    }
                });
            },
        )
        .absolute()
        .size_0()
    }

    fn touch(
        &mut self,
        phase: TouchPhase,
        at: Pos,
        button: MouseButton,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match phase {
            TouchPhase::Started => {
                let again = self.finger().tapped.take().filter(|(since, place, _)| {
                    since.elapsed() < AGAIN && (at - *place).magnitude() < NEAR
                });
                let clicks = again.map_or(1, |(.., clicks)| clicks + 1);
                let hold = (button == MouseButton::Left).then(|| {
                    cx.spawn_in(window, async move |this, cx| {
                        cx.background_executor().timer(HOLD).await;
                        let _ = this.update_in(cx, Self::hold);
                    })
                });
                self.front()
                    .clone()
                    .update(cx, |front, _| front.cursor.touched = true);
                self.finger().press = Some(Press {
                    button,
                    from: at,
                    clicks,
                    hold,
                });
                send([moved(at, None), down(button, at, clicks)], window, cx);
            }
            TouchPhase::Moved => {
                let Some(press) = &mut self.finger().press else {
                    return;
                };
                if (at - press.from).magnitude() > STILL {
                    press.hold = None;
                }
                send([moved(at, Some(press.button))], window, cx);
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                let Some(press) = self.finger().press.take() else {
                    return;
                };
                let tap = press.hold.is_some() && phase == TouchPhase::Ended;
                self.finger().tapped = tap.then(|| (Instant::now(), press.from, press.clicks));
                self.front()
                    .clone()
                    .update(cx, |front, _| front.cursor.touched = false);
                send([up(press.button, at, press.clicks)], window, cx);
            }
        }
    }

    fn hold(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(press) = &mut self.finger().press else {
            return;
        };
        press.hold = None;
        let front = self.front().clone();
        if front.update(cx, |front, _| front.let_press_go())
            && let Some(press) = &mut self.finger().press
        {
            press.button = MouseButton::Right;
            let at = press.from;
            let left = up(MouseButton::Left, at, press.clicks);
            send([left, down(MouseButton::Right, at, 1)], window, cx);
        }
    }
}

impl Editor {
    fn let_press_go(&mut self) -> bool {
        let held = &self.controls;
        let operates = held.pressed.is_some()
            || held.sliding.is_some()
            || self.panel_view.carries()
            || match &self.drag {
                Some(Drag::Control(drag)) => {
                    !matches!(&drag.gesture, Gesture::Draw { draw, .. } if draw.clicks())
                }
                Some(Drag::Create { .. } | Drag::Wire { .. } | Drag::Item { .. }) => true,
                _ => false,
            };
        if !operates {
            self.drag = None;
        }
        !operates
    }
}
