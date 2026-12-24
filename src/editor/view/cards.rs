use super::{
    backdrop::{Backdrop, Cable},
    cables::{Jack, Ports},
    marks::Pose,
    print::{Keep, Print},
    wires::{Lights, Routes},
    *,
};
use gemma::profiler;
use gpui::{AnyElement, App, Entity, StyleRefinement, Task, WeakEntity};
use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};

const FLASH: Duration = Duration::from_millis(100);
const PRINTS: usize = 4;
const FRAMES: usize = 8;
const STRETCH: f32 = 0.25;

struct Card {
    editor: WeakEntity<Editor>,
    id: String,
    lit: [bool; 2],
    proof: Proof,
}

#[derive(Default)]
struct Jacks {
    jacks: Vec<Jack>,
    proof: Proof,
}

#[derive(Clone, Copy, Default, PartialEq)]
struct Stand {
    room: gpui::Size<Pixels>,
    scale: f32,
    legend: f32,
    live: bool,
}

#[derive(Default)]
struct Proof {
    stand: Stand,
    renew: bool,
    print: Keep<f32>,
}

impl Proof {
    fn turn(&mut self, clean: bool, stand: Stand, renew: bool) -> bool {
        let old = std::mem::replace(&mut self.stand, stand);
        if !clean || old.room != stand.room {
            self.print.clear();
        }
        self.renew = renew || old.live;
        clean && old == stand && !(renew && self.strain(stand.scale) > 0.)
    }

    fn strain(&self, scale: f32) -> f32 {
        let made = self.print.key().filter(|_| !self.stand.live);
        made.map_or(0., |made| (scale / made).ln().abs())
    }

    fn strained(&self) -> bool {
        !self.renew && self.strain(self.stand.scale) > 0.
    }

    fn size(&self) -> gpui::Size<Pixels> {
        self.stand.room.map(|v| v * self.stand.scale)
    }

    fn show(
        &mut self,
        window: &mut Window,
        make: impl FnOnce(gpui::Size<Pixels>, &mut Window) -> Option<Print>,
    ) -> Option<gpui::Canvas<()>> {
        let Stand {
            scale,
            legend,
            live,
            ..
        } = self.stand;
        if live {
            return None;
        }
        let still = Pose {
            legend,
            ..Pose::STILL
        };
        if !self.renew
            && let Some((made, print)) = self.print.last(window)
        {
            let growth = scale / made;
            return Some(print.show(Pose {
                scale: growth,
                text: growth,
                whole_text: growth != 1.,
                ..still
            }));
        }
        let size = self.size();
        let print = self
            .print
            .get(scale, window, |_, window| make(size, window))?;
        Some(print.show(still))
    }
}

pub(super) struct Slot<V> {
    pub view: Entity<V>,
    edition: u64,
}

impl<V: Render> Slot<V> {
    pub fn new(view: Entity<V>) -> Self {
        Self { view, edition: 0 }
    }

    pub fn show(&mut self, same: bool, live: bool) -> AnyElement {
        self.edition += u64::from(!same);
        let edition = if live { 0 } else { self.edition };
        let whole = div().id(("edition", edition)).absolute().size_full();
        let view = self.view.clone();
        let whole = if same || !live {
            whole.child(view.cached(StyleRefinement::default().size_full()))
        } else {
            whole.child(view)
        };
        whole.into_any_element()
    }
}

struct Shown {
    card: Slot<Card>,
    jacks: Slot<Jacks>,
}

impl Render for Card {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (editor, id) = (&self.editor, &self.id);
        let print = self.proof.show(window, |size, window| {
            let _span = profiler::node_span("card: print", id);
            Print::new(size, window, cx, |cx| {
                let card = editor.update(cx, |editor, cx| editor.card(id, cx));
                Some(place(card.ok()?, Bounds::new(Pos::default(), size)))
            })
        });
        if let Some(print) = print {
            let cover = self.editor.update(cx, |_, cx| Editor::cover(cx));
            return div()
                .size_full()
                .children(cover.ok().map(|cover| cover.size_full()))
                .child(print.absolute().inset_0());
        }
        let build = profiler::node_span("card: build", &self.id);
        let card = self
            .editor
            .update(cx, |editor, cx| editor.card(&self.id, cx));
        drop(build);
        let paint = Rc::new(Cell::new(None));
        let begin = profiler::recording().map(|_| {
            let (paint, id) = (paint.clone(), self.id.clone());
            canvas(
                |_, _, _| (),
                move |_, _, _, _| paint.set(profiler::node_span("card: paint", &id)),
            )
            .absolute()
        });
        div()
            .size_full()
            .children(begin)
            .children(card.ok().map(|card| {
                let bounds = Bounds::new(Pos::default(), self.proof.size());
                place(card, bounds)
            }))
            .child(canvas(|_, _, _| (), move |_, _, _, _| drop(paint.take())))
    }
}

impl Render for Jacks {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (jacks, size) = (&self.jacks, self.proof.size());
        let scale = self.proof.stand.scale;
        let draw = || {
            let jacks = jacks.iter().map(|jack| jack.draw(scale));
            place(div(), Bounds::new(Pos::default(), size)).children(jacks)
        };
        let print = self.proof.show(window, |size, window| {
            Print::new(size, window, cx, |_| Some(draw()))
        });
        match print {
            Some(print) => print.into_any_element(),
            None => draw().into_any_element(),
        }
    }
}

struct Pulse;

impl Render for Pulse {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        gpui::Empty
    }
}

pub(in crate::editor) type Sent = HashMap<String, Instant>;

pub(in crate::editor) struct Canvas {
    cards: HashMap<String, Shown>,
    owed: HashSet<String>,
    touched: Vec<String>,
    pulse: Entity<Pulse>,
    sampled: Vec<String>,
    due: bool,
    asking: bool,
    strained: bool,
    scale: f32,
    clock: Clock,
    label: Option<Task<()>>,
    lights: Lights,
    pub(in crate::editor) sent: Sent,
    dark: Option<Task<()>>,
    routes: Routes,
    pub(super) backdrop: Slot<Backdrop>,
    pub(super) cables: HashMap<Endpoint, Slot<Cable>>,
}

impl Canvas {
    pub fn new(cx: &mut Context<Editor>) -> Self {
        cx.observe_self(|editor, _| {
            let Canvas {
                touched, owed, due, ..
            } = &mut editor.canvas;
            owed.extend(touched.iter().cloned());
            *due = true;
        })
        .detach();
        Self {
            cards: HashMap::new(),
            owed: HashSet::new(),
            touched: vec![],
            pulse: cx.new(|_| Pulse),
            sampled: vec![],
            due: true,
            asking: false,
            strained: false,
            scale: 0.,
            clock: Clock::default(),
            label: None,
            lights: Lights::default(),
            sent: Sent::default(),
            dark: None,
            routes: Routes::default(),
            cables: HashMap::new(),
            backdrop: Slot::new(cx.new(|_| Backdrop::default())),
        }
    }

    pub fn still(&self) -> bool {
        !self.due
            && !self.asking
            && !self.strained
            && self.owed.is_empty()
            && self.clock.next.is_none()
    }

    pub fn hold(&mut self, mut controls: Vec<String>, time: Duration) -> Vec<String> {
        let until = Instant::now() + time;
        controls.retain(|control| self.sent.insert(control.clone(), until).is_none());
        controls
    }

    pub fn routes(&self) -> &Routes {
        &self.routes
    }

    pub fn owe(&mut self, ids: impl IntoIterator<Item = String>) {
        self.owed.extend(ids);
    }

    pub fn owe_all(&mut self) {
        self.owed.extend(self.cards.keys().cloned());
    }
}

#[derive(Default)]
struct Clock {
    seconds: f64,
    last: Option<Instant>,
    next: Option<Task<()>>,
}

impl Clock {
    const FRAME: Duration = Duration::from_millis(33);

    fn advance(&mut self, now: Instant, running: bool) {
        if let Some(last) = self.last {
            self.seconds += now.saturating_duration_since(last).as_secs_f64();
        }
        self.last = running.then_some(now);
    }
}

pub(in crate::editor) enum Change {
    Still,
    Nothing,
    Panels,
    Cards(HashSet<String>),
    All,
}

pub(super) struct Wire {
    pub to: Endpoint,
    pub path: Rc<WirePath>,
    pub look: Look,
    pub flow: Flow,
    pub seen: bool,
}

impl Wire {
    pub fn shines(&self) -> bool {
        self.seen && self.look.live
    }
}

impl Editor {
    pub(in crate::editor) fn show(
        &mut self,
        change: Change,
        later: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match change {
            Change::Still => (),
            Change::All => {
                self.canvas.owe_all();
                cx.notify();
            }
            Change::Panels => self.redraw(cx),
            Change::Cards(ids) => {
                self.canvas.owe(ids);
                if later {
                    self.ask(window, cx);
                } else {
                    self.redraw(cx);
                }
            }
            Change::Nothing => self.ask(window, cx),
        }
    }

    pub(in crate::editor) fn redraw(&mut self, cx: &mut Context<Self>) {
        self.canvas.due = true;
        App::notify(cx, self.canvas.pulse.entity_id());
    }

    pub(in crate::editor) fn ask(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !std::mem::replace(&mut self.canvas.asking, true) {
            cx.on_next_frame(window, |this, _, cx| {
                this.canvas.asking = false;
                if !this.canvas.due && !this.request_samples() {
                    this.redraw(cx);
                }
            });
        }
    }

    pub(in crate::editor) fn flash(
        &mut self,
        controls: Vec<String>,
        cx: &mut Context<Self>,
    ) -> Change {
        let fresh = self.canvas.hold(controls, FLASH);
        if self.canvas.dark.is_none() {
            self.darken(cx);
        }
        let ids = self.senders(&fresh);
        if ids.is_empty() {
            Change::Still
        } else {
            Change::Cards(ids)
        }
    }

    fn darken(&mut self, cx: &mut Context<Self>) {
        let first = self.canvas.sent.values().min().copied();
        self.canvas.dark = first.map(|first| {
            cx.spawn(async move |this, cx| {
                let wait = first.saturating_duration_since(Instant::now());
                cx.background_executor().timer(wait).await;
                let _ = this.update(cx, |this, cx| {
                    let now = Instant::now();
                    let old = this.canvas.sent.extract_if(|_, until| *until <= now);
                    let old: Vec<_> = old.map(|(control, _)| control).collect();
                    let ids = this.senders(&old);
                    if !ids.is_empty() {
                        this.canvas.owe(ids);
                        this.redraw(cx);
                    }
                    this.darken(cx);
                });
            })
        });
    }

    fn senders(&self, controls: &[String]) -> HashSet<String> {
        if controls.is_empty() {
            return HashSet::new();
        }
        let shown = self.canvas.cards.keys().filter(|id| {
            let display = self.worker.previews.displays.get(*id);
            let lamps = display.map(|display| display.lamps(id));
            lamps.is_some_and(|lamps| lamps.iter().any(|lamp| controls.contains(lamp)))
        });
        shown.cloned().collect()
    }

    fn request_samples(&mut self) -> bool {
        self.depart();
        let wire = self.hovered_wire.as_ref();
        let source = wire.and_then(|wire| self.worker.snapshot.routes.source(&wire.from));
        let source = source.cloned();
        self.worker.request_view(
            self.canvas.sampled.clone(),
            source,
            self.controls.entry.as_ref().and_then(|e| e.number_face()),
            matches!(self.drag, Some(Drag::Control(_))),
        )
    }

    pub(super) fn sample(&mut self, visible: Vec<String>) {
        self.canvas.due = false;
        self.canvas.sampled = visible;
        self.request_samples();
    }

    pub(super) fn await_label(&mut self, wait: Option<Duration>, cx: &mut Context<Self>) {
        self.canvas.label = wait.map(|wait| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(wait).await;
                let _ = this.update(cx, |this, cx| this.redraw(cx));
            })
        });
    }

    pub(super) fn painted(&mut self, wires: &[Wire]) -> Vec<Light> {
        if !wires.iter().any(Wire::shines) {
            return vec![];
        }
        let routes = wires.iter().map(|w| (&w.path, w.look.live));
        self.canvas.lights.update(routes);
        let lit = wires.iter().enumerate().filter(|(_, wire)| wire.shines());
        let lights = lit.map(|(i, wire)| (wire.flow, self.canvas.lights.along(i)));
        lights.collect()
    }

    pub(super) fn animation_time(&self) -> f64 {
        self.canvas.clock.seconds
    }

    pub(super) fn advance_animation(&mut self, now: Instant) {
        self.canvas.clock.advance(now, self.worker.status.runs());
    }

    pub(super) fn animate_lights(&mut self, cx: &mut Context<Self>) {
        if !self.worker.status.runs() || self.canvas.clock.next.is_some() {
            return;
        }
        self.canvas.clock.next = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Clock::FRAME).await;
            let _ = this.update(cx, |this, cx| {
                this.canvas.clock.next = None;
                this.redraw(cx);
            });
        }));
    }

    pub(super) fn cards(
        &mut self,
        viewport: Bounds<Pixels>,
        mut ports: HashMap<String, Ports>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        let pixels = window.scale_factor();
        let whole = |at: Pixels| {
            let at = f32::from(at) * pixels;
            px((at.abs() - 0.5).ceil().copysign(at) / pixels)
        };
        let mut old = std::mem::take(&mut self.canvas.cards);
        let scale = self.camera.scale();
        let strain = |shown: &Shown| {
            let (card, jacks) = (shown.card.view.read(cx), shown.jacks.view.read(cx));
            card.proof.strain(scale).max(jacks.proof.strain(scale))
        };
        let mut worst: Vec<_> = old.iter().map(|(id, shown)| (strain(shown), id)).collect();
        worst.sort_by(|a, b| b.0.total_cmp(&a.0));
        let still = std::mem::replace(&mut self.canvas.scale, scale) == scale;
        let least = if still { 0. } else { STRETCH };
        let most = PRINTS.max(worst.len().div_ceil(FRAMES));
        let worst = worst.into_iter().take(most).filter(|(n, _)| *n > least);
        let renew: HashSet<_> = worst.map(|(_, id)| id.clone()).collect();
        let mut strained = false;
        let mut cards = vec![];
        let mut touched = vec![];
        let flying = self.in_flight().map(str::to_owned);
        let (routes, open) = (
            &self.worker.snapshot.routes,
            self.levels.groups().next_back(),
        );
        for id in self.order.iter().filter(|id| routes.home(id) == open) {
            if flying.as_ref() == Some(id) {
                continue;
            }
            let bounds = self.card_bounds(id);
            let reach = px(160. * scale);
            if !bounds.dilate(reach).intersects(&viewport) && !self.in_use(id) {
                continue;
            }
            let lit = [self.marks(id, || bounds), self.beckons(id)];
            let live = self.touches(id) || self.in_use(id);
            let stand = Stand {
                room: self.layouts[id].bounds.size,
                scale,
                legend: layout::PRINT.opacity(scale),
                live,
            };
            if live {
                touched.push(id.clone());
            }
            let mut shown = old.remove(id).unwrap_or_else(|| {
                let editor = cx.weak_entity();
                let card = cx.new(|_| Card {
                    editor,
                    id: id.clone(),
                    lit,
                    proof: Proof::default(),
                });
                Shown {
                    card: Slot::new(card),
                    jacks: Slot::new(cx.new(|_| Jacks::default())),
                }
            });
            let ports = ports.remove(id).unwrap_or_default();
            let jacks = self.jacks(id, &ports);
            let owed = self.canvas.owed.contains(id);
            let renew = renew.contains(id);
            let card = shown.card.view.update(cx, |card, _| {
                let clean = !owed && card.lit == lit;
                card.lit = lit;
                let same = card.proof.turn(clean, stand, renew);
                strained |= card.proof.strained();
                same
            });
            let jacks = shown.jacks.view.update(cx, |old, _| {
                let clean = old.jacks == jacks;
                old.jacks = jacks;
                let same = old.proof.turn(clean, stand, renew);
                strained |= old.proof.strained();
                same
            });
            cards.push(
                place(div(), Bounds::new(bounds.origin.map(whole), bounds.size))
                    .child(shown.card.show(card, live))
                    .child(shown.jacks.show(jacks, live)),
            );
            self.canvas.cards.insert(id.clone(), shown);
        }
        self.canvas.owed.clear();
        self.canvas.touched = touched;
        self.canvas.strained = strained;
        if strained {
            cx.on_next_frame(window, |this, _, cx| this.redraw(cx));
        }
        cards
    }

    fn touches(&self, id: &str) -> bool {
        let local = self.camera.unproject(self.pointer) - self.positions[id];
        self.layouts[id].footprint().contains(&local)
    }

    pub(in crate::editor) fn touches_others(&self) -> bool {
        let old = &self.canvas.touched;
        let cards = self.order.iter().filter(|id| self.here(id));
        cards
            .filter(|id| self.touches(id) || self.in_use(id))
            .any(|id| !old.contains(id))
    }

    fn cover(cx: &mut Context<Self>) -> Div {
        div()
            .block_mouse_except_scroll()
            .on_mouse_move(cx.listener(Self::hover))
            .capture_any_mouse_down(cx.listener(|this, e: &MouseDownEvent, window, cx| {
                this.pointer = e.position;
                this.redraw(cx);
                cx.stop_propagation();
                let press = gpui::PlatformInput::MouseDown(e.clone());
                window.defer(cx, |window, cx| {
                    window.draw(cx).clear(cx);
                    window.dispatch_event(press, cx);
                });
            }))
    }

    fn in_use(&self, id: &str) -> bool {
        let controls = &self.controls;
        let held = |target: &crate::editor::controls::Target| target.node == id;
        matches!(&self.drag, Some(Drag::Control(drag)) if held(drag.gesture.target()))
            || controls
                .entry
                .as_ref()
                .is_some_and(|e| held(e.target.target()))
            || controls.pressed.as_ref().is_some_and(held)
            || controls.learning.as_ref().is_some_and(held)
            || controls.sliding.as_ref().is_some_and(|(t, _)| held(t))
    }

    pub(super) fn pulse(&self) -> impl IntoElement + use<> {
        self.canvas.pulse.clone()
    }
}

pub(super) fn place(part: Div, bounds: Bounds<Pixels>) -> Div {
    part.absolute()
        .left(bounds.origin.x)
        .top(bounds.origin.y)
        .w(bounds.size.width)
        .h(bounds.size.height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lights_move_only_while_the_simulation_runs() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut clock = Clock::default();
        clock.advance(at(0), true);
        clock.advance(at(500), true);
        assert_eq!(clock.seconds, 0.5);
        clock.advance(at(600), false);
        clock.advance(at(5000), false);
        clock.advance(at(9000), true);
        assert_eq!(clock.seconds, 0.6);
        clock.advance(at(9250), true);
        assert_eq!(clock.seconds, 0.85);
    }
}
