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
const TURN: Duration = Duration::from_millis(4);
const FRAME: Duration = Duration::from_millis(8);
const FRESH: Duration = Duration::from_millis(40);
const SHARP: Duration = Duration::from_millis(120);
const STRETCH: f32 = 0.25;

struct Card {
    editor: WeakEntity<Editor>,
    id: String,
    cut: Cut,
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

    fn cost(&self) -> Duration {
        self.print
            .print()
            .map_or(Duration::ZERO, |print| print.cost())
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
    lit: [bool; 4],
    case: Slot<Card>,
    face: Slot<Card>,
    jacks: Slot<Jacks>,
}

impl Shown {
    fn proofs<'a>(&self, cx: &'a App) -> [&'a Proof; 3] {
        let [case, face] = [&self.case, &self.face].map(|card| &card.view.read(cx).proof);
        [case, face, &self.jacks.view.read(cx).proof]
    }
}

struct Turn {
    id: String,
    until: Instant,
    cost: Duration,
}

impl Render for Card {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (editor, id, cut) = (&self.editor, &self.id, self.cut);
        let print = self.proof.show(window, |size, window| {
            let _span = profiler::node_span("card: print", id);
            Print::new(size, window, cx, |cx| {
                let card = editor.update(cx, |editor, cx| editor.card(id, cut, cx));
                Some(place(card.ok()??, Bounds::new(Pos::default(), size)))
            })
        });
        if let Some(print) = print {
            let cover = (cut == Cut::Case)
                .then(|| self.editor.update(cx, |_, cx| Editor::cover(cx)).ok())
                .flatten();
            return div()
                .size_full()
                .children(cover.map(|cover| cover.size_full()))
                .child(print.absolute().inset_0());
        }
        let build = profiler::node_span("card: build", &self.id);
        let cut = if self.proof.stand.live {
            Cut::Whole
        } else {
            cut
        };
        let card = self
            .editor
            .update(cx, |editor, cx| editor.card(&self.id, cut, cx));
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
            .children(card.ok().flatten().map(|card| {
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
    stale: HashMap<String, Instant>,
    touched: Vec<String>,
    pulse: Entity<Pulse>,
    sampled: Vec<String>,
    due: bool,
    asking: bool,
    strained: Option<Instant>,
    scale: f32,
    drawn: Option<Instant>,
    clock: Clock,
    label: Option<Task<()>>,
    digits: Option<Task<()>>,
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
            stale: HashMap::new(),
            touched: vec![],
            pulse: cx.new(|_| Pulse),
            sampled: vec![],
            due: true,
            asking: false,
            strained: None,
            scale: 0.,
            drawn: None,
            clock: Clock::default(),
            label: None,
            digits: None,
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
            && self.strained.is_none()
            && self.owed.is_empty()
            && self.stale.is_empty()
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
    Values {
        faces: HashSet<String>,
        cards: HashSet<String>,
    },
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
            Change::Values { faces, cards } => {
                let now = Instant::now();
                for id in faces {
                    self.canvas.stale.entry(id).or_insert(now);
                }
                self.canvas.owe(cards);
                self.redraw(cx);
            }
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
                if !this.canvas.due && !this.request_samples(cx) {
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

    fn request_samples(&mut self, cx: &mut Context<Self>) -> bool {
        self.depart(cx);
        let wire = self.hovered_wire.as_ref();
        let source = wire.and_then(|wire| self.worker.snapshot.routes.source(&wire.from));
        let source = source.cloned();
        self.worker.request_view(
            self.canvas.sampled.clone(),
            source,
            matches!(self.drag, Some(Drag::Control(_))),
        )
    }

    pub(super) fn sample(&mut self, visible: Vec<String>, cx: &mut Context<Self>) {
        self.canvas.due = false;
        self.canvas.sampled = visible;
        self.request_samples(cx);
    }

    pub(super) fn await_label(&mut self, wait: Option<Duration>, cx: &mut Context<Self>) {
        self.canvas.label = Self::redraw_after(wait, cx);
    }

    pub(super) fn await_digits(&mut self, now: Instant, cx: &mut Context<Self>) {
        let status = &self.worker.status;
        let wait = self.shows_menu().then(|| status.next_time(now));
        self.canvas.digits = Self::redraw_after(wait.flatten(), cx);
    }

    fn redraw_after(wait: Option<Duration>, cx: &mut Context<Self>) -> Option<Task<()>> {
        wait.map(|wait| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(wait).await;
                let _ = this.update(cx, |this, cx| this.redraw(cx));
            })
        })
    }

    pub(super) fn painted(&mut self, wires: &[Wire]) -> Vec<Light> {
        if !self.worker.status.active || !wires.iter().any(Wire::shines) {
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
        self.canvas.clock.advance(now, self.worker.status.moves());
    }

    pub(super) fn animate_lights(&mut self, cx: &mut Context<Self>) {
        if !self.worker.status.moves() || self.canvas.clock.next.is_some() {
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
        let still = std::mem::replace(&mut self.canvas.scale, scale) == scale;
        let least = if still { 0. } else { STRETCH };
        let now = Instant::now();
        let since = self.canvas.strained.filter(|_| still).unwrap_or(now);
        let turns = self.turns(&old, least, now, since + SHARP, cx);
        let mut stale = std::mem::take(&mut self.canvas.stale);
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
            let lit = [
                self.marks(id, || bounds),
                self.beckons(id),
                self.blames(id),
                self.hauls_to(id),
            ];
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
            let new = !old.contains_key(id);
            let mut shown = old.remove(id).unwrap_or_else(|| {
                let editor = cx.weak_entity();
                let card = |cut, cx: &mut Context<Self>| {
                    Slot::new(cx.new(|_| Card {
                        editor: editor.clone(),
                        id: id.clone(),
                        cut,
                        proof: Proof::default(),
                    }))
                };
                Shown {
                    lit,
                    case: card(Cut::Case, cx),
                    face: card(Cut::Face, cx),
                    jacks: Slot::new(cx.new(|_| Jacks::default())),
                }
            });
            let ports = ports.remove(id).unwrap_or_default();
            let jacks = self.jacks(id, &ports);
            let renew = turns.contains(id);
            let owed = self.canvas.owed.contains(id);
            let mut worn = owed;
            if let Some(since) = stale.remove(id) {
                if renew || live || new {
                    worn = true;
                } else if !owed {
                    self.canvas.stale.insert(id.clone(), since);
                }
            }
            let clean = std::mem::replace(&mut shown.lit, lit) == lit && !owed;
            let mut turn = |proof: &mut Proof, clean| {
                let same = proof.turn(clean, stand, renew);
                strained |= proof.strained();
                same
            };
            let same = clean && !(live && worn);
            let case = (shown.case.view).update(cx, |card, _| turn(&mut card.proof, same));
            let face = (shown.face.view).update(cx, |card, _| turn(&mut card.proof, !worn));
            let jacks = shown.jacks.view.update(cx, |old, _| {
                let clean = old.jacks == jacks;
                old.jacks = jacks;
                turn(&mut old.proof, clean)
            });
            cards.push(
                place(div(), Bounds::new(bounds.origin.map(whole), bounds.size))
                    .child(shown.case.show(case, live))
                    .children((!live).then(|| shown.face.show(face, live)))
                    .child(shown.jacks.show(jacks, live)),
            );
            self.canvas.cards.insert(id.clone(), shown);
        }
        self.canvas.owed.clear();
        self.canvas.touched = touched;
        self.canvas.strained = strained.then_some(since);
        let waits = strained || !self.canvas.stale.is_empty();
        self.canvas.drawn = waits.then_some(now);
        if waits {
            cx.on_next_frame(window, |this, _, cx| this.redraw(cx));
        }
        cards
    }

    fn turns(
        &self,
        cards: &HashMap<String, Shown>,
        least: f32,
        now: Instant,
        sharp: Instant,
        cx: &App,
    ) -> HashSet<String> {
        let turn = |(id, shown): (&String, &Shown)| {
            let proofs = shown.proofs(cx);
            let fresh = self.canvas.stale.get(id).map(|since| *since + FRESH);
            let strained = proofs
                .iter()
                .any(|proof| proof.strain(self.canvas.scale) > least);
            let until = fresh.into_iter().chain(strained.then_some(sharp)).min()?;
            Some(Turn {
                id: id.clone(),
                until,
                cost: match strained {
                    true => proofs.iter().map(|proof| proof.cost()).sum(),
                    false => proofs[1].cost(),
                },
            })
        };
        let mut turns: Vec<_> = cards.iter().filter_map(turn).collect();
        turns.sort_by_key(|turn| turn.until);
        let passed = self
            .canvas
            .drawn
            .map_or(FRAME, |last| FRAME.max(now - last));
        let mut sum = Duration::ZERO;
        let mut room = TURN;
        for turn in &turns {
            sum += turn.cost;
            let frames = turn
                .until
                .saturating_duration_since(now)
                .div_duration_f32(passed);
            room = room.max(sum.div_f32(frames.max(1.)));
        }
        let mut sum = Duration::ZERO;
        let due = turns.into_iter().take_while(|turn| {
            let goes = sum < room;
            sum += turn.cost;
            goes
        });
        due.map(|turn| turn.id).collect()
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
