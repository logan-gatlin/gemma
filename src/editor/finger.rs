use super::{
    Drag, Editor, Pos,
    controls::{Gesture, Grasp},
};
#[cfg(target_os = "linux")]
use gpui::{AsyncWindowContext, TouchEvent, WeakEntity};
use gpui::{
    Context, Entity, HitboxBehavior, IntoElement, LongPressEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, PlatformInput, Task, TouchDragEvent, TouchId, TouchPhase, Window,
    canvas, prelude::*,
};
use std::time::{Duration, Instant};

#[cfg(target_os = "linux")]
mod screen;
#[cfg(target_os = "linux")]
mod wayland;
#[cfg(target_os = "linux")]
mod x11;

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
    first: Option<TouchId>,
    others: Vec<TouchId>,
    #[cfg(target_os = "linux")]
    screen: Option<screen::Screen>,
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
        self.finger().screen = screen::Screen::open(window);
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
    fn admit(&mut self, touch: &TouchEvent, cx: &mut Context<Self>) -> Option<Hand> {
        let begins = touch.phase == TouchPhase::Started;
        let front = self.front().clone();
        let finger = self.finger();
        let opens = finger.press.as_ref();
        let opens = opens.is_some_and(|press| press.button == MouseButton::Right);
        if begins && finger.first.is_none() {
            finger.first = Some(touch.id);
        } else if begins && !opens && front.read(cx).takes_finger(touch.position) {
            finger.others.push(touch.id);
        }
        if finger.first == Some(touch.id) {
            Some(Hand::First)
        } else {
            finger.others.contains(&touch.id).then_some(Hand::Other)
        }
    }

    #[cfg(target_os = "linux")]
    fn lift(&mut self, id: TouchId, cx: &mut Context<Self>) -> bool {
        let finger = self.finger();
        finger.first.take_if(|first| *first == id);
        finger.others.retain(|other| *other != id);
        let free = finger.first.is_none() && finger.others.is_empty();
        if free {
            self.front()
                .clone()
                .update(cx, |front, _| front.cursor.touched = false);
        }
        free
    }

    #[cfg(target_os = "linux")]
    fn look_for_touch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use futures::StreamExt as _;
        let Some(screen) = &mut self.finger().screen else {
            return;
        };
        let physical = screen.physical();
        let Some(mut touches) = screen.listen() else {
            return;
        };
        cx.spawn_in(window, async move |this, cx| {
            while let Some(mut touch) = touches.next().await {
                let scale = cx.update(|window, _| window.scale_factor());
                let Ok(scale) = scale else { break };
                if physical {
                    touch.position = touch.position.map(|at| at / scale);
                }
                if feed(&this, touch, cx).is_err() {
                    break;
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
                let others = !self.finger().others.is_empty();
                self.front()
                    .clone()
                    .update(cx, |front, _| front.cursor.touched = others);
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

#[cfg(target_os = "linux")]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Hand {
    First,
    Other,
}

#[cfg(target_os = "linux")]
fn feed<T: Touched>(
    this: &WeakEntity<T>,
    touch: TouchEvent,
    cx: &mut AsyncWindowContext,
) -> gpui::Result<()> {
    let TouchEvent {
        id,
        phase,
        position: at,
        ..
    } = touch;
    let Some(hand) = this.update(cx, |this, cx| this.admit(&touch, cx))? else {
        return Ok(());
    };
    let front = this.read_with(cx, |this, _| this.front().clone())?;
    let left = MouseButton::Left;
    let events = match (hand, phase) {
        (Hand::First, _) => vec![PlatformInput::Touch(touch)],
        (Hand::Other, TouchPhase::Started) => vec![moved(at, None), down(left, at, 1)],
        (Hand::Other, TouchPhase::Moved) => {
            let holds = front.read_with(cx, |front, _| front.controls.grasps(id));
            holds.then(|| moved(at, Some(left))).into_iter().collect()
        }
        (Hand::Other, _) => vec![up(left, at, 1)],
    };
    let trade = |lent, cx: &mut AsyncWindowContext| {
        if hand == Hand::Other {
            front.update(cx, |front, _| front.trade(id, lent));
        }
    };
    trade(true, cx);
    let sent = events
        .into_iter()
        .try_for_each(|event| cx.update(|window, cx| _ = window.dispatch_event(event, cx)));
    if phase == TouchPhase::Started {
        front.update(cx, |front, cx| front.grasp_anew(hand == Hand::Other, cx));
    }
    trade(false, cx);
    sent?;
    let ends = matches!(phase, TouchPhase::Ended | TouchPhase::Cancelled);
    if ends && this.update(cx, |this, cx| this.lift(id, cx))? {
        let away = PlatformInput::MouseExited(Default::default());
        cx.update(|window, cx| _ = window.dispatch_event(away, cx))?;
    }
    Ok(())
}

impl Editor {
    #[cfg(target_os = "linux")]
    fn takes_finger(&self, at: Pos) -> bool {
        self.panel_takes(at)
            && self.popup.is_none()
            && self.picker.is_none()
            && self.controls.learning.is_none()
            && !self.authoring.editing()
            && !self.shows_choices()
    }

    #[cfg(target_os = "linux")]
    fn trade(&mut self, id: TouchId, lent: bool) {
        let controls = &mut self.controls;
        let grasp = Grasp {
            drag: self.drag.take(),
            pressed: controls.pressed.take(),
            sliding: controls.sliding.take(),
        };
        let other = controls.others.insert(id, grasp).unwrap_or_default();
        self.drag = other.drag;
        controls.pressed = other.pressed;
        controls.sliding = other.sliding;
        controls.lent = lent;
        if !lent && !controls.grasps(id) {
            controls.others.remove(&id);
        }
    }

    #[cfg(target_os = "linux")]
    fn grasp_anew(&mut self, other: bool, cx: &mut Context<Self>) {
        if other && !matches!(self.drag, None | Some(Drag::Control(_))) {
            self.drag = None;
        }
        let mut others = std::mem::take(&mut self.controls.others);
        others.retain(|_, grasp| !self.regrasps(grasp));
        self.controls.others = others;
        cx.notify();
    }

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
