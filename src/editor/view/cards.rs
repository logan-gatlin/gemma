use super::{
    cables::Ports,
    wires::{Jacket, Lights},
    *,
};
use gemma::profiler;
use gpui::{AnyView, App, Entity, StyleRefinement, Task, WeakEntity};
use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};

struct Card {
    editor: WeakEntity<Editor>,
    id: String,
    face: Face,
}

#[derive(Default, PartialEq)]
struct Face {
    ports: Ports,
    bounds: Bounds<Pixels>,
}

impl Render for Card {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let build = profiler::node_span("card: build", &self.id);
        let card = self
            .editor
            .update(cx, |editor, cx| editor.card(&self.id, &self.face.ports, cx));
        drop(build);
        let (editor, id) = (self.editor.clone(), self.id.clone());
        let paint = Rc::new(Cell::new(None));
        let begin = profiler::recording().map(|_| {
            let (paint, id) = (paint.clone(), id.clone());
            canvas(
                |_, _, _| (),
                move |_, _, _, _| paint.set(profiler::node_span("card: paint", &id)),
            )
            .absolute()
        });
        div()
            .size_full()
            .children(begin)
            .children(card.ok().map(|card| place(card, self.face.bounds)))
            .child(canvas(
                |_, _, _| (),
                move |_, _, _, cx| {
                    drop(paint.take());
                    if mesh::take_restless() {
                        let _ = editor.update(cx, |editor, cx| editor.settle(id, cx));
                    }
                },
            ))
    }
}

struct Pulse;

impl Render for Pulse {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        gpui::Empty
    }
}

pub(in crate::editor) struct Canvas {
    cards: HashMap<String, Entity<Card>>,
    owed: HashSet<String>,
    pulse: Entity<Pulse>,
    sampled: Vec<String>,
    due: bool,
    asking: bool,
    clock: Clock,
    label: Option<Task<()>>,
    restless: HashSet<String>,
    settling: Option<Task<()>>,
    jackets: HashMap<Endpoint, Rc<Jacket>>,
    lights: Lights,
}

impl Canvas {
    pub fn new(cx: &mut Context<Editor>) -> Self {
        cx.observe_self(|editor, cx| {
            editor.canvas.owed.clear();
            editor.canvas.due = true;
            for card in editor.canvas.cards.values() {
                App::notify(cx, card.entity_id());
            }
        })
        .detach();
        Self {
            cards: HashMap::new(),
            owed: HashSet::new(),
            pulse: cx.new(|_| Pulse),
            sampled: vec![],
            due: true,
            asking: false,
            clock: Clock::default(),
            label: None,
            restless: HashSet::new(),
            settling: None,
            jackets: HashMap::new(),
            lights: Lights::default(),
        }
    }

    pub fn still(&self) -> bool {
        !self.due
            && !self.asking
            && self.owed.is_empty()
            && self.restless.is_empty()
            && self.settling.is_none()
            && self.clock.next.is_none()
    }

    pub fn owe(&mut self, ids: impl IntoIterator<Item = String>) {
        self.owed.extend(ids);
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
    Nothing,
    Panels,
    Cards(HashSet<String>),
    All,
}

pub(super) struct Wire {
    pub path: WirePath,
    pub to: Endpoint,
    pub look: Look,
    pub flow: Flow,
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
            Change::All => cx.notify(),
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
        for id in self.canvas.owed.drain() {
            if let Some(card) = self.canvas.cards.get(&id) {
                App::notify(cx, card.entity_id());
            }
        }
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

    fn settle(&mut self, id: String, cx: &mut Context<Self>) {
        self.canvas.restless.insert(id);
        if self.canvas.settling.is_none() {
            self.canvas.settling = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(mesh::STILL).await;
                let _ = this.update(cx, |this, cx| {
                    this.canvas.settling = None;
                    let ids = std::mem::take(&mut this.canvas.restless);
                    this.canvas.owe(ids);
                    this.redraw(cx);
                });
            }));
        }
    }

    pub(super) fn painted(
        &mut self,
        wires: Vec<Wire>,
        view: gpui::Size<Pixels>,
    ) -> Vec<PaintedWire> {
        let mut old = std::mem::take(&mut self.canvas.jackets);
        if wires.iter().any(|wire| wire.look.live) {
            let routes = wires.iter().map(|w| (w.path.clone(), w.look.live));
            self.canvas.lights.update(routes.collect(), view);
        }
        let painted = wires.into_iter().enumerate().map(|(i, wire)| {
            let Wire {
                path,
                to,
                look,
                flow,
            } = wire;
            let start = path.start();
            let light = look.live.then(|| Light {
                flow,
                points: self.canvas.lights.along(i),
                width: path.light_width(),
            });
            let jacket = old
                .remove(&to)
                .filter(|jacket| jacket.fits(&path, look))
                .unwrap_or_else(|| Rc::new(Jacket::new(path, look)));
            self.canvas.jackets.insert(to, jacket.clone());
            PaintedWire {
                jacket,
                start,
                light,
            }
        });
        painted.collect()
    }

    pub(super) fn animation_time(&self) -> f64 {
        self.canvas.clock.seconds
    }

    pub(super) fn advance_animation(&mut self, now: Instant) {
        self.canvas.clock.advance(now, self.worker.status.running);
    }

    pub(super) fn animate_lights(&mut self, cx: &mut Context<Self>) {
        if !self.worker.status.running || self.canvas.clock.next.is_some() {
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
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        let pixels = window.scale_factor();
        let whole = |at: Pixels| px((f32::from(at) * pixels).floor() / pixels);
        let mut old = std::mem::take(&mut self.canvas.cards);
        let mut shown = vec![];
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
            let reach = px(160. * self.camera.scale());
            if !bounds.dilate(reach).intersects(&viewport) && !self.in_use(id) {
                continue;
            }
            let corner = bounds.origin.map(whole);
            let face = Face {
                ports: ports.remove(id).unwrap_or_default(),
                bounds: Bounds::new(bounds.origin - corner, bounds.size),
            };
            let card = old.remove(id);
            let kept = card.is_some();
            let card = card.unwrap_or_else(|| {
                let editor = cx.weak_entity();
                cx.new(|_| Card {
                    editor,
                    id: id.clone(),
                    face: Face::default(),
                })
            });
            let view = AnyView::from(card.clone());
            let same = kept && !self.canvas.owed.contains(id) && card.read(cx).face == face;
            let place = place(div(), Bounds::new(corner, bounds.size));
            shown.push(place.child(if same {
                view.cached(StyleRefinement::default().size_full())
            } else {
                card.update(cx, |card, _| card.face = face);
                view
            }));
            self.canvas.cards.insert(id.clone(), card);
        }
        self.canvas.owed.clear();
        shown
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
