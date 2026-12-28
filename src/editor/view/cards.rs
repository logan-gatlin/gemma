use super::{
    backdrop::Backdrop,
    cables::{Jack, Ports},
    marks::Pose,
    print::{Keep, Placed, Print, Setting},
    radio::Beams,
    shift::{Seat, Sway, faded},
    sights::Sights,
    wires::{Course, Lights, Routes},
    *,
};
use crate::editor::{controls, display::Display, plan::Placed as Laid, ways};
use gemma::profiler;
use gpui::{
    AnyElement, App, AvailableSpace, Entity, Hitbox, HitboxBehavior, StyleRefinement, Task,
    WeakEntity,
};
use serde_json::json;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

const FLASH: Duration = Duration::from_millis(100);
const TURN: Duration = Duration::from_millis(4);
const SPARE: Duration = Duration::from_micros(2500);
const FRAME: Duration = Duration::from_millis(8);
const FRESH: Duration = Duration::from_millis(40);

#[derive(Clone, Copy, Default, PartialEq)]
struct Stand {
    room: gpui::Size<Pixels>,
    scale: f32,
    legend: f32,
    glide: f32,
}

impl Stand {
    fn fits(&self, other: Self) -> bool {
        self.room == other.room && self.glide == other.glide
    }

    fn size(&self) -> gpui::Size<Pixels> {
        self.room.map(|v| v * self.scale)
    }
}

#[derive(Default)]
struct Proof {
    stand: Stand,
    print: Keep<()>,
}

impl Proof {
    fn turn(&mut self, clean: bool, stand: Stand) {
        let old = std::mem::replace(&mut self.stand, stand);
        if !clean || !old.fits(stand) {
            self.print.clear();
        }
    }

    fn cost(&self) -> Duration {
        self.print
            .print()
            .map_or(Duration::ZERO, |print| print.cost())
    }

    fn show(
        &mut self,
        window: &mut Window,
        make: impl FnOnce(gpui::Size<Pixels>, f32, &mut Window) -> Option<Print>,
    ) -> Option<(Rc<Print>, Pose)> {
        let Stand {
            room,
            scale,
            legend,
            ..
        } = self.stand;
        let print = self
            .print
            .get((), window, |(), window| make(room, scale, window))?;
        Some((
            print,
            Pose {
                scale,
                legend,
                ..Pose::STILL
            },
        ))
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

#[derive(Default)]
pub(super) struct Runs {
    rests: Vec<u8>,
    runs: Vec<usize>,
}

impl Runs {
    const REST: u8 = 8;

    fn follow(&mut self, changed: &[bool]) -> bool {
        self.rests.resize(changed.len(), Self::REST);
        for (rests, changed) in self.rests.iter_mut().zip(changed) {
            *rests = if *changed { 0 } else { rests.saturating_add(1) };
        }
        let runs = self.rests.iter().scan(0, |run, rests| {
            *run += usize::from((*run % 2 == 1) != (*rests < Self::REST));
            Some(*run)
        });
        let runs = runs.collect();
        std::mem::replace(&mut self.runs, runs) == self.runs
    }

    pub(super) fn of(&self, part: usize) -> usize {
        let run = self.runs.get(part).or(self.runs.last());
        run.copied().unwrap_or_default()
    }

    pub(super) fn count(&self) -> usize {
        self.of(usize::MAX) + 1
    }
}

struct Source {
    display: Arc<Display>,
    sign: Option<Sign>,
}

#[derive(Default)]
struct Shown {
    lit: [bool; 4],
    beam: Option<u32>,
    jacks: Vec<Jack>,
    case: Proof,
    faces: Vec<Proof>,
    plugs: Proof,
    source: Option<Source>,
    runs: Runs,
    worn: bool,
    live: Option<Slot<Live>>,
    places: Option<(Bounds<Pixels>, targets::Places)>,
}

impl Shown {
    fn moving(&self) -> impl Iterator<Item = &Proof> {
        let first = usize::from(self.faces.len() > 1);
        self.faces.iter().skip(first).step_by(2)
    }

    fn proofs(&self) -> impl Iterator<Item = &Proof> {
        self.faces.iter().chain([&self.case, &self.plugs])
    }

    fn stands(&self) -> bool {
        let mut face = self.faces.iter().chain([&self.case]);
        !self.faces.is_empty() && face.all(|proof| !proof.print.blank())
    }

    fn weight(&self) -> usize {
        let prints = self.proofs().filter_map(|proof| proof.print.print());
        prints.map(|print| print.weight()).sum()
    }

    fn keeps(&mut self, now: Option<Source>, window: &Window) -> [bool; 3] {
        let old = std::mem::replace(&mut self.source, now);
        let Some((old, new)) = old.zip(self.source.as_ref()) else {
            return [false; 3];
        };
        let same = old.sign == new.sign;
        let faces = self.runs.follow(&old.display.changed(&new.display)) && same;
        let digits = faces
            && self.runs.count() == 2
            && old
                .display
                .digits(&new.display)
                .and_then(|(a, b)| self.faces.get_mut(1)?.print.rewrite(a, b, window))
                .is_some();
        [faces, old.display.same_card(&new.display), digits]
    }

    fn turn_faces(&mut self, stand: Stand, keep: bool, frame: bool) {
        self.faces.resize_with(self.runs.count(), Proof::default);
        for (run, face) in self.faces.iter_mut().enumerate() {
            face.turn(keep || frame && run % 2 == 0, stand);
        }
    }

    fn prints(
        &mut self,
        editor: &WeakEntity<Editor>,
        id: &str,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Vec<(Rc<Print>, Pose)>> {
        let known = |editor: &Editor, _: &App| editor.worker.snapshot.interfaces.contains_key(id);
        let known = editor.read_with(cx, known).unwrap_or_default();
        let mut part = |proof: &mut Proof, cut: Cut<'_>| {
            if !known {
                return Some((proof.print.print()?.clone(), Pose::STILL));
            }
            proof.show(window, |size, scale, window| {
                let _span = profiler::node_span("card: print", id);
                Print::new(size, scale, window, cx, |cx| {
                    let card = editor.update(cx, |editor, cx| {
                        editor.at_scale(1., |editor| editor.card(id, cut, cx))
                    });
                    Some(place(card.ok()?, Bounds::new(Pos::default(), size)))
                })
            })
        };
        let mut prints = vec![part(&mut self.case, Cut::Case)?];
        let old = self.faces[0].print.print().cloned();
        for (run, face) in self.faces.iter_mut().enumerate() {
            let (runs, seen) = (&self.runs, &Cell::new(0));
            prints.push(part(face, Cut::Face(Pick { runs, run, seen }))?);
        }
        if old.is_none_or(|old| !Rc::ptr_eq(&old, &prints[1].0)) {
            let source = editor.read_with(cx, |editor, _| editor.source(id));
            self.source = source.ok().flatten();
        }
        let jacks = &self.jacks;
        let plugs = self.plugs.show(window, |room, scale, window| {
            Print::new(room, scale, window, cx, |_| Some(plugs(jacks, room, 1.)))
        })?;
        prints.push(plugs);
        Some(prints)
    }
}

pub(super) fn plugs(jacks: &[Jack], size: gpui::Size<Pixels>, scale: f32) -> Div {
    let legs: Vec<_> = jacks.iter().flat_map(Jack::legs).cloned().collect();
    let legs = (!legs.is_empty()).then(|| {
        drawing(scale, move |bounds, scale, pen| {
            for (leg, look) in &legs {
                leg.grown(scale).paint(*look, bounds.origin, pen);
            }
        })
        .absolute()
        .size_full()
    });
    let jacks = jacks.iter().map(|jack| jack.draw(scale));
    let place = place(div(), Bounds::new(Pos::default(), size));
    place.children(legs).children(jacks)
}

struct Live {
    editor: WeakEntity<Editor>,
    id: String,
    stand: Stand,
    jacks: Vec<Jack>,
}

impl Live {
    fn draw(&self, cx: &mut App) -> Div {
        let (id, size) = (&self.id, self.stand.size());
        let build = profiler::node_span("card: build", id);
        let card = self.editor.update(cx, |editor, cx| {
            let card = editor.card(id, Cut::Whole, cx);
            let at = editor.seen_at(id).expect("a card");
            let seat = editor.seat(editor.shown(id).expect("a card").bounds + at);
            let places = targets::Places::default();
            if let Some(shown) = editor.canvas.cards.get_mut(id) {
                shown.places = Some((seat, places.clone()));
            }
            editor.targets(id, false).apply(card, places)
        });
        drop(build);
        let paint = Rc::new(Cell::new(None));
        let begin = profiler::recording().map(|_| {
            let (paint, id) = (paint.clone(), id.clone());
            canvas(
                |_, _, _| (),
                move |_, _, _, _| paint.set(profiler::node_span("card: paint", &id)),
            )
            .absolute()
        });
        let card = card.map(|card| place(card, Bounds::new(Pos::default(), size)));
        div()
            .w(size.width)
            .h(size.height)
            .children(begin)
            .children(card.ok())
            .child(canvas(|_, _, _| (), move |_, _, _, _| drop(paint.take())))
            .child(plugs(&self.jacks, size, self.stand.scale))
    }
}

impl Render for Live {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        free(self.draw(cx)).size_full()
    }
}

struct Resting {
    plan: Rc<Plan>,
    camera: Camera,
    viewport: Bounds<Pixels>,
    pixels: f32,
    pointer: Pos,
    ports: HashMap<String, Ports>,
    spots: Rc<[Spot]>,
    placed: Rc<RefCell<Placement>>,
}

#[derive(Default)]
struct Placement {
    at: Option<(Pos, Setting)>,
    cards: HashMap<String, PlacedCard>,
}

struct PlacedCard {
    size: gpui::Size<Pixels>,
    prints: Rc<[Placed]>,
}

struct Spot {
    id: String,
    corner: Pos,
    bare: bool,
    seat: Option<Seat>,
    ghost: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Deck {
    Under,
    Resting,
    Floating,
    Above,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Holds {
    Cards,
    Nothing,
}

pub(super) struct Guest {
    pub id: String,
    pub room: gpui::Size<Pixels>,
    pub seat: Seat,
    pub deck: Deck,
    pub holds: Holds,
}

#[derive(Default)]
struct Layer {
    cards: Vec<AnyElement>,
    spots: Vec<Spot>,
}

pub(super) struct Decks {
    pub under: Vec<AnyElement>,
    pub resting: Vec<AnyElement>,
    pub floating: Vec<AnyElement>,
    pub above: Vec<AnyElement>,
    pub plugs: AnyElement,
}

#[derive(Clone, Copy, PartialEq)]
enum Sheets {
    Whole,
    Plugs,
}

enum Drawn {
    Prints(Rc<[Placed]>, f32),
    Element(AnyElement),
}

fn set(
    editor: &WeakEntity<Editor>,
    spots: &[Spot],
    placed: Option<&RefCell<Placement>>,
    sheets: Sheets,
    origin: Pos,
    window: &mut Window,
    cx: &mut App,
) -> (Vec<Drawn>, Vec<(String, Hitbox)>) {
    let mut covers = vec![];
    let mut placed = placed.map(|cache| {
        let mut placed = cache.borrow_mut();
        let at = (origin, Setting::of(window));
        if placed.at.as_ref() != Some(&at) {
            placed.at = Some(at);
            placed.cards.clear();
        }
        placed
    });
    let cards = editor.update(cx, |editor, _| {
        let aloft = editor.aloft();
        let canvas = &mut editor.canvas;
        let cards = std::mem::take(&mut canvas.cards);
        (cards, canvas.opening, aloft, canvas.spent)
    });
    let (mut cards, opening, aloft, mut spent) = cards.unwrap_or_default();
    let (most, mut blank) = (room(cx), false);
    let drawn = spots.iter().filter_map(|spot| {
        let Spot {
            id,
            corner,
            bare,
            seat,
            ghost,
        } = spot;
        let corner = origin + *corner;
        if let Some(PlacedCard { size, prints }) = placed
            .as_ref()
            .and_then(|placement| placement.cards.get(id))
        {
            let behavior = HitboxBehavior::BlockMouseExceptScroll;
            let cover = window.insert_hitbox(Bounds::new(corner, *size), behavior);
            covers.push((id.clone(), cover));
            return Some(Drawn::Prints(prints.clone(), 1.));
        }
        let shown = cards.get_mut(id)?;
        if opening && shown.case.print.blank() {
            return None;
        }
        let stand = shown.case.stand;
        if let Some(seat) = seat {
            if !*ghost && !aloft {
                let behavior = HitboxBehavior::BlockMouseExceptScroll;
                let cover = window.insert_hitbox(Bounds::new(corner, stand.size()), behavior);
                covers.push((id.clone(), cover));
            }
            let start = (!shown.stands()).then(Instant::now);
            if start.is_some() && spent >= most {
                blank = true;
                return None;
            }
            let prints = shown.prints(editor, id, window, cx);
            spent += start.map_or(Duration::ZERO, |start| start.elapsed());
            let corner = origin + seat.corner;
            let pose = Pose {
                scale: seat.scale,
                legend: layout::PRINT.opacity(seat.scale),
                finest: stand.scale,
            };
            if *ghost || prints.is_some() {
                let prints = prints?.into_iter().map(|(print, _)| (print, corner, pose));
                return Some(Drawn::Prints(prints.collect(), seat.fade));
            }
        } else if let Some(mut prints) = shown.prints(editor, id, window, cx) {
            if sheets == Sheets::Plugs {
                prints.drain(..prints.len() - 1);
            } else if *bare {
                prints.pop();
            }
            if sheets == Sheets::Whole && !aloft {
                let behavior = HitboxBehavior::BlockMouseExceptScroll;
                let cover = window.insert_hitbox(Bounds::new(corner, stand.size()), behavior);
                covers.push((id.clone(), cover));
            }
            let prints = prints.into_iter();
            let prints = prints.map(|(print, pose)| (print, corner, pose));
            let prints: Rc<[Placed]> = prints.collect();
            if let Some(placement) = &mut placed {
                placement.cards.insert(
                    id.clone(),
                    PlacedCard {
                        size: stand.size(),
                        prints: prints.clone(),
                    },
                );
            }
            return Some(Drawn::Prints(prints, 1.));
        }
        if sheets == Sheets::Plugs {
            return None;
        }
        let (editor, jacks) = (editor.clone(), shown.jacks.clone());
        let key = gpui::SharedString::from(id.clone());
        let live = Live {
            editor,
            id: id.clone(),
            stand,
            jacks,
        };
        let mut element = live.draw(cx).id(key).into_any_element();
        let room = stand.size().map(AvailableSpace::Definite);
        window.with_free_size(|window| element.prepaint_as_root(corner, room, window, cx));
        Some(Drawn::Element(element))
    });
    let drawn = drawn.collect();
    let _ = editor.update(cx, |editor, _| {
        let canvas = &mut editor.canvas;
        (canvas.cards, canvas.spent) = (cards, spent);
        canvas.blank |= blank;
    });
    (drawn, covers)
}

pub(super) fn room(cx: &App) -> Duration {
    if ways::lead(cx) { SPARE } else { TURN }
}

fn rehearse(editor: &WeakEntity<Editor>, ids: Vec<String>, window: &mut Window, cx: &mut App) {
    let start = Instant::now();
    let room = room(cx);
    let cards = editor.update(cx, |editor, _| std::mem::take(&mut editor.canvas.cards));
    let mut cards = cards.unwrap_or_default();
    let mut done = true;
    for id in ids {
        let shown = cards.get_mut(&id);
        let Some(shown) = shown.filter(|shown| shown.case.print.blank()) else {
            continue;
        };
        if start.elapsed() > room {
            done = false;
            break;
        }
        shown.prints(editor, &id, window, cx);
    }
    let _ = editor.update(cx, |editor, cx| {
        editor.canvas.cards = cards;
        editor.canvas.opening = !done;
        cx.on_next_frame(window, |this, _, cx| this.redraw(cx));
    });
}

struct Left {
    id: String,
    shown: Shown,
    weight: usize,
}

#[derive(Default)]
struct Away(Vec<Left>);

impl Away {
    const MOST: usize = 128 << 20;

    fn ids(&self) -> impl Iterator<Item = &String> {
        self.0.iter().map(|left| &left.id)
    }

    fn put(&mut self, left: impl Iterator<Item = (String, Shown)>, worn: impl Fn(&String) -> bool) {
        self.0.extend(left.map(|(id, mut shown)| {
            shown.live = None;
            shown.places = None;
            let weight = shown.weight();
            Left { id, shown, weight }
        }));
        self.0.retain(|left| !worn(&left.id));
        let mut weight = 0;
        let kept = self.0.iter().rev().take_while(|left| {
            weight += left.weight;
            weight <= Self::MOST
        });
        let kept = kept.count();
        self.0.drain(..self.0.len() - kept);
    }

    fn wear(&mut self) {
        for left in &mut self.0 {
            left.shown.worn = true;
        }
    }

    fn take(&mut self, id: &str) -> Option<Shown> {
        let place = self.0.iter().position(|left| left.id == id)?;
        Some(self.0.remove(place).shown)
    }
}

struct Turn {
    id: String,
    until: Instant,
    cost: Duration,
}

struct Pulse;

impl Render for Pulse {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        gpui::Empty
    }
}

pub(in crate::editor) type Sent = HashMap<String, Instant>;

pub(in crate::editor) struct Canvas {
    resting: Option<Resting>,
    cards: HashMap<String, Shown>,
    away: Away,
    owed: HashSet<String>,
    aged: HashSet<String>,
    all: bool,
    opening: bool,
    resent: bool,
    pub(in crate::editor) blank: bool,
    pub(in crate::editor) still: bool,
    pub(super) spent: Duration,
    pub(in crate::editor) pixels: f32,
    stale: HashMap<String, Instant>,
    touched: Vec<String>,
    pulse: Entity<Pulse>,
    sampled: Vec<String>,
    due: bool,
    asking: bool,
    drawn: Option<Instant>,
    travel: Travel,
    cursor: Option<(String, CursorStyle)>,
    rest: Option<Task<()>>,
    clock: Clock,
    label: Option<Task<()>>,
    digits: Option<Task<()>>,
    again: Option<Task<()>>,
    lights: Lights,
    pub(in crate::editor) sent: Sent,
    dark: Option<Task<()>>,
    routes: Routes,
    plan: RefCell<Rc<Plan>>,
    requested: Option<(u64, u64, bool)>,
    pub(super) backdrop: Slot<Backdrop>,
    pub(super) sights: Sights,
    pub(super) beams: Beams,
}

impl Canvas {
    pub(super) fn targets(&self, id: &str, seat: Bounds<Pixels>) -> Option<&targets::Targets> {
        let (before, places) = self.cards.get(id)?.places.as_ref()?;
        (*before == seat).then_some(places)?.get().map(Rc::as_ref)
    }

    pub fn new(cx: &mut Context<Editor>) -> Self {
        cx.observe_self(|editor, _| {
            editor.canvas.resting = None;
            let Canvas {
                touched, owed, due, ..
            } = &mut editor.canvas;
            owed.extend(touched.iter().cloned());
            *due = true;
        })
        .detach();
        Self {
            cards: HashMap::new(),
            resting: None,
            away: Away::default(),
            owed: HashSet::new(),
            aged: HashSet::new(),
            all: false,
            opening: false,
            resent: false,
            blank: false,
            still: false,
            spent: Duration::ZERO,
            pixels: 1.,
            stale: HashMap::new(),
            touched: vec![],
            pulse: cx.new(|_| Pulse),
            sampled: vec![],
            due: true,
            asking: false,
            drawn: None,
            travel: Travel::default(),
            cursor: None,
            rest: None,
            clock: Clock::default(),
            label: None,
            digits: None,
            again: None,
            lights: Lights::default(),
            sent: Sent::default(),
            dark: None,
            routes: Routes::default(),
            plan: Default::default(),
            requested: None,
            sights: Sights::default(),
            beams: Beams::default(),
            backdrop: Slot::new(cx.new(|_| Backdrop::default())),
        }
    }

    pub fn open(&mut self) {
        self.opening = true;
    }

    pub fn preparing(&self) -> bool {
        self.opening
    }

    pub fn live(&self) -> impl Iterator<Item = &String> {
        let cards = self.cards.iter();
        let live = cards.filter(|(_, shown)| shown.live.is_some());
        live.map(|(id, _)| id)
    }

    pub fn ready(&self, id: &str) -> bool {
        let printed = |shown: &Shown| !shown.case.print.blank();
        !self.opening || self.cards.get(id).is_some_and(printed)
    }

    pub fn still(&self) -> bool {
        !self.due
            && !self.asking
            && self.owed.is_empty()
            && self.aged.is_empty()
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

    pub fn plan(&self) -> &RefCell<Rc<Plan>> {
        &self.plan
    }

    pub fn owe(&mut self, ids: impl IntoIterator<Item = String>) {
        self.owed.extend(ids);
    }

    fn wear_all(&mut self) {
        self.owed.extend(self.cards.keys().cloned());
        self.away.wear();
    }

    pub fn owe_all(&mut self) {
        self.all = true;
        self.owed.extend(self.cards.keys().cloned());
        self.away = Away::default();
    }
}

#[derive(Default)]
struct Travel {
    camera: Option<Camera>,
    moved: Option<Instant>,
}

impl Travel {
    const REST: Duration = Duration::from_millis(100);

    fn rests_in(&mut self, camera: Camera, held: bool, now: Instant) -> Option<Duration> {
        let last = self.camera.replace(camera);
        if held || last.is_some_and(|last| last != camera) {
            self.moved = Some(now);
        }
        self.moved = self.moved.filter(|&moved| now < moved + Self::REST);
        self.moved.map(|moved| moved + Self::REST - now)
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
    Bars,
    Cards(HashSet<String>),
    Values {
        faces: HashSet<String>,
        cards: HashSet<String>,
    },
    Graph,
    All,
}

pub(super) struct Wire {
    pub from: Endpoint,
    pub to: Endpoint,
    pub course: Course,
    pub look: Look,
    pub flow: Flow,
    pub seen: bool,
    pub afloat: bool,
    pub gathers: bool,
    pub sway: Option<Sway>,
}

impl Wire {
    pub fn shines(&self) -> bool {
        self.seen && self.look.live
    }

    pub fn deck(&self) -> usize {
        if self.gathers {
            2
        } else {
            usize::from(self.afloat)
        }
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
            Change::Graph => {
                self.canvas.wear_all();
                cx.notify();
            }
            Change::Bars => self.redraw(cx),
            Change::Values { faces, cards } => {
                let now = Instant::now();
                for id in faces {
                    self.canvas.stale.entry(id).or_insert(now);
                }
                self.canvas.owe(cards);
                self.pulse_cards(cx);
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
        self.canvas.resting = None;
        self.pulse_cards(cx);
    }

    fn pulse_cards(&mut self, cx: &mut Context<Self>) {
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
        let away = self.canvas.away.ids();
        let shown = self.canvas.cards.keys().chain(away);
        let shown = shown.filter(|id| {
            let display = self.worker.previews.displays.get(*id);
            let lamps = display.map(|display| display.lamps(id));
            lamps.is_some_and(|lamps| lamps.iter().any(|lamp| controls.contains(lamp)))
        });
        shown.cloned().collect()
    }

    pub(in crate::editor) fn finish_edits(&mut self, cx: &mut Context<Self>) {
        if self.hidden && self.worker.waits() {
            self.request_samples(cx);
        }
    }

    pub(super) fn request_samples(&mut self, cx: &mut Context<Self>) -> bool {
        self.depart(cx);
        let wire = self.hovered_wire.as_ref();
        let snapshot = &self.worker.snapshot;
        let wire = wire.filter(|wire| snapshot.misfit(&wire.to).is_none());
        let wire = wire.and_then(|wire| snapshot.traced(wire));
        let popup = self.plain_popup().and_then(Popup::opened);
        let popup = popup.or(self.near_popup.as_ref()).cloned();
        let seen = |id: &String| popup.as_ref().is_some_and(|popup| popup.node == *id);
        let later = self.canvas.stale.keys().filter(|id| !seen(id));
        self.worker.later = later.cloned().collect();
        let near = self.canvas.sampled.iter().filter(|id| seen(id));
        let held = self.canvas.touched.iter().chain(self.gripped());
        let near = near.chain(held.flat_map(|id| self.shown_by(id)));
        self.worker.pace.near = near.cloned().collect();
        self.worker.pace.whole = self.film.is_some();
        self.worker.unfold(popup);
        let hand = self.drag.as_ref().and_then(Drag::control);
        let hand = hand.map(|target| target.node.clone());
        let asked = self
            .worker
            .request_view(self.canvas.sampled.clone(), wire, hand);
        self.canvas.again = Self::redraw_after(self.worker.tries_again_in(), cx);
        asked
    }

    fn shown_by<'a>(&'a self, id: &'a String) -> impl Iterator<Item = &'a String> {
        let card = self.layouts.get(id);
        let doors = card.into_iter().flat_map(|card| &card.doors);
        doors.map(|end| &end.node).chain([id])
    }

    fn gripped(&self) -> Option<&String> {
        match &self.drag {
            Some(Drag::Move(carry)) => Some(carry.grip()),
            _ => None,
        }
    }

    pub(super) fn sample(&mut self, visible: Vec<String>, cx: &mut Context<Self>) {
        self.canvas.due = false;
        self.canvas.sampled = visible;
        if !self.hidden {
            self.request_samples(cx);
        }
    }

    pub(super) fn await_label(&mut self, wait: Option<Duration>, cx: &mut Context<Self>) {
        self.canvas.label = Self::redraw_after(wait, cx);
    }

    pub(super) fn await_digits(&mut self, now: Instant, cx: &mut Context<Self>) {
        let status = &self.worker.status;
        let wait = self.shows_clock(cx).then(|| status.next_time(now));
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

    pub(super) fn painted(&mut self, wires: &[Wire]) -> [Vec<Light>; 3] {
        let mut decks = [vec![], vec![], vec![]];
        if !self.worker.status.active || !wires.iter().any(Wire::shines) {
            return decks;
        }
        let routes = wires.iter().map(|w| (&w.course.path, w.look.live));
        self.canvas.lights.update(routes);
        let lit = wires.iter().enumerate().filter(|(_, wire)| wire.shines());
        for (i, wire) in lit {
            let trail = self.canvas.lights.along(i);
            let (trail, fade) = match wire.sway {
                Some(sway) => (Rc::new(trail.posed(sway.view)), sway.fade),
                None => (trail, 1.),
            };
            decks[wire.deck()].push((wire.flow, trail, fade));
        }
        decks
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
        tied: &HashSet<String>,
        moving: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Decks {
        let mut old = std::mem::take(&mut self.canvas.cards);
        let lives = |cards: &HashMap<String, Shown>, near: &controls::Target| {
            let shown = cards.get(&near.node);
            shown.is_some_and(|shown| shown.live.is_some())
        };
        let near = self.near_popup.as_ref();
        let hovers = near.is_some_and(|near| lives(&old, near));
        let scale = self.camera.scale();
        let now = Instant::now();
        let spare = if self.shifts.idle() {
            room(cx)
        } else {
            Duration::ZERO
        };
        let turns = self.turns(&old, now, spare);
        let plan = self.plan();
        let settled = !moving
            && self.shifts.idle()
            && self.drag.is_none()
            && !self.canvas.opening
            && self.afloat.is_empty()
            && tied.is_empty()
            && self.selected.is_empty()
            && self.wire_source.is_none()
            && self.hovered_port.is_none()
            && self.haul.is_none()
            && self.remark.is_none()
            && self.canvas.beams.unlit()
            && !self.aimed.listening
            && self.controls.entry.is_none()
            && self.controls.learning.is_none()
            && self.in_flight().is_none()
            && self.held_target().is_none();
        if let Some(resting) = self.canvas.resting.take()
            && settled
            && !self.canvas.all
            && self.canvas.owed.is_empty()
            && self.canvas.aged.is_empty()
            && Rc::ptr_eq(&plan, &resting.plan)
            && resting.viewport == viewport
            && resting.pointer == self.pointer
            && resting.camera == self.camera
            && resting.pixels == self.canvas.pixels
            && resting.ports == ports
            && self.canvas.stale.keys().all(|id| turns.contains(id))
        {
            for id in self.canvas.stale.keys() {
                resting.placed.borrow_mut().cards.remove(id);
                let shown = old.get_mut(id).unwrap();
                let [frame, case, keep] = shown.keeps(self.source(id), window);
                let stand = shown.case.stand;
                shown.turn_faces(stand, keep, frame);
                shown.case.turn(case, stand);
            }
            self.canvas.stale.clear();
            self.canvas.cards = old;
            self.canvas.drawn = None;
            return self.resting(resting, cx);
        }
        let held = matches!(self.drag, Some(Drag::Pan { still: false, .. }));
        let rests = self.canvas.travel.rests_in(self.camera, held, now);
        if rests.is_none() {
            self.canvas.cursor = None;
        }
        let mut stale = std::mem::take(&mut self.canvas.stale);
        let mut aged = std::mem::take(&mut self.canvas.aged);
        aged.extend(self.canvas.owed.drain());
        let mut layers = [(); 4].map(|()| Layer::default());
        let mut plugs = vec![];
        let mut touched = vec![];
        let flying = self.in_flight().map(str::to_owned);
        let near = self.camera.unproject_bounds(viewport).dilate(Plan::MARGIN);
        for card in &plan.cards {
            let id = &self.order[card.card];
            if flying.as_ref() == Some(id) {
                continue;
            }
            let (deck, moved) = self.moved_seat(id).unzip();
            let reach = moved.as_ref().is_some_and(|seat| {
                let size = self
                    .shown(id)
                    .expect("a card")
                    .bounds
                    .size
                    .map(|side| side * seat.scale);
                Bounds::new(seat.corner, size).intersects(&viewport)
            });
            if !card.extent.intersects(&near) && !self.in_use(id) && !reach {
                continue;
            }
            let bounds = self.card_bounds(id);
            let lit = [
                self.marks(id, || bounds),
                self.beckons(id),
                self.blames(id),
                self.hauls_to(id),
            ];
            let stand = Stand {
                room: self.shown(id).expect("a card").bounds.size,
                scale,
                legend: layout::PRINT.opacity(scale),
                glide: self.glides.at(id, self.pace.time),
            };
            let shown = old.remove(id).or_else(|| self.canvas.away.take(id));
            let new = shown.is_none();
            let mut shown = shown.unwrap_or_default();
            let used = !self.canvas.opening && self.in_use(id);
            let near = !self.canvas.opening && self.touches(card);
            if used || near {
                touched.push(id.clone());
            }
            let hovered = shown.live.is_some() && window.shows_hover_style();
            let still = self.canvas.still || moved.is_some();
            let live =
                !still && (used || near && (rests.is_none() || hovered || self.canvas.resent));
            let jacks = self.jacks(id, ports.get(id).unwrap_or(&Ports::default()));
            let first = live || new || !shown.case.stand.fits(stand);
            let gathers = matches!(deck, Some(Deck::Above));
            let goes = first || !gathers && turns.contains(id);
            let owed = aged.remove(id) | std::mem::take(&mut shown.worn);
            if owed && !goes {
                self.canvas.aged.insert(id.clone());
            }
            let owed = owed && goes;
            let mut worn = owed;
            if let Some(since) = stale.remove(id) {
                if goes {
                    worn = true;
                } else {
                    self.canvas.stale.insert(id.clone(), since);
                }
            }
            let beam = self.canvas.beams.lights(id);
            let same = std::mem::replace(&mut shown.beam, beam) == beam;
            let [was, is] = [&shown.jacks, &jacks].map(|jacks| jacks.iter().map(Jack::shut));
            let same = same && was.eq(is);
            let clean = std::mem::replace(&mut shown.lit, lit) == lit && same && !owed;
            let same = shown.jacks == jacks;
            let before = shown.case.stand;
            let [kept, still, digits] = match worn {
                true => shown
                    .keeps(self.source(id), window)
                    .map(|same| same && !owed),
                false => [true; 3],
            };
            let clean = clean && still;
            let holds = gathers && !first && !worn && shown.stands();
            shown.worn = holds && !clean;
            let clean = clean || holds;
            shown.turn_faces(stand, !worn || digits, kept);
            shown.case.turn(clean, stand);
            shown.plugs.turn(same, stand);
            shown.jacks = jacks;
            let corner = self.seat(card.extent).origin;
            let afloat = self.floats(id);
            let deck = deck.unwrap_or(if afloat {
                Deck::Floating
            } else {
                Deck::Resting
            });
            let layer = &mut layers[deck as usize];
            if live {
                let spots = std::mem::take(&mut layer.spots);
                layer
                    .cards
                    .push(self.printed(spots, None, Sheets::Whole, cx));
                let same = clean && !worn && same && before == stand && shown.live.is_some();
                let slot = shown.live.get_or_insert_with(|| {
                    let editor = cx.weak_entity();
                    Slot::new(cx.new(|_| Live {
                        editor,
                        id: id.clone(),
                        stand,
                        jacks: vec![],
                    }))
                });
                slot.view.update(cx, |view, _| {
                    view.stand = stand;
                    view.jacks.clone_from(&shown.jacks);
                });
                let spot = place(div(), Bounds::new(corner, bounds.size));
                let card = spot.child(slot.show(same, true)).into_any_element();
                layer.cards.push(card);
            } else {
                shown.places = None;
                if shown.live.take().is_some() && near {
                    let cursor = window.cursor_style();
                    self.canvas.cursor = cursor.map(|cursor| (id.clone(), cursor));
                }
                let bare = !afloat && tied.contains(id);
                let spot = |seat: Option<Seat>| Spot {
                    id: id.clone(),
                    corner,
                    bare,
                    seat,
                    ghost: false,
                };
                plugs.extend((bare && moved.is_none()).then(|| spot(None)));
                layer.spots.push(spot(moved));
            }
            self.canvas.cards.insert(id.clone(), shown);
        }
        let plugged = self.shifts.plugged();
        for guest in self.guests(viewport) {
            let shown = old.remove(&guest.id);
            let shown = shown.or_else(|| self.canvas.away.take(&guest.id));
            let mut shown = shown.unwrap_or_default();
            let stand = Stand {
                room: guest.room,
                scale,
                legend: layout::PRINT.opacity(scale),
                glide: self.glides.at(&guest.id, self.pace.time),
            };
            shown.worn |= aged.remove(&guest.id) | stale.remove(&guest.id).is_some();
            (shown.live, shown.places) = (None, None);
            let ports = ports.remove(&guest.id).unwrap_or_default();
            let jacks = match guest.holds {
                Holds::Cards => self.jacks(&guest.id, &ports),
                Holds::Nothing => {
                    let seats = plugged.get(guest.id.as_str());
                    let bare = |jack: &Jack| {
                        let mut seats = seats.into_iter().flatten();
                        if seats.any(|at| (*at - jack.seat.at).magnitude() < 1.) {
                            jack.clone()
                        } else {
                            jack.bare()
                        }
                    };
                    shown.jacks.iter().map(bare).collect()
                }
            };
            let same = shown.jacks == jacks;
            shown.jacks = jacks;
            if guest.holds != Holds::Cards && !shown.stands() {
                continue;
            }
            shown.faces.resize_with(shown.runs.count(), Proof::default);
            let Shown {
                case, faces, plugs, ..
            } = &mut shown;
            for proof in faces.iter_mut().chain([case]) {
                proof.turn(true, stand);
            }
            plugs.turn(same, stand);
            layers[guest.deck as usize].spots.push(Spot {
                id: guest.id.clone(),
                corner: guest.seat.corner,
                bare: false,
                seat: Some(guest.seat),
                ghost: true,
            });
            self.canvas.cards.insert(guest.id, shown);
        }
        let cards = &self.canvas.cards;
        let near = &mut self.near_popup;
        near.take_if(|near| hovers && !lives(cards, near));
        let left = old
            .into_iter()
            .filter(|(id, _)| self.layouts.contains_key(id));
        let away = &mut self.canvas.away;
        away.put(left, |id| aged.contains(id) || stale.contains_key(id));
        self.canvas.all = false;
        let printed = touched
            .iter()
            .any(|id| self.canvas.cards[id].live.is_none());
        self.canvas.rest = Self::redraw_after(rests.filter(|_| printed && !held), cx);
        self.canvas.touched = touched;
        let waits = !self.canvas.stale.is_empty() || !self.canvas.aged.is_empty();
        self.canvas.drawn = waits.then_some(now);
        if waits {
            cx.on_next_frame(window, |this, _, cx| this.redraw(cx));
        }
        if self.canvas.opening {
            let spots = layers.iter().flat_map(|layer| &layer.spots);
            let mut spots: Vec<_> = spots.collect();
            spots.sort_by_key(|spot| spot.corner.y);
            let ids = spots.into_iter().map(|spot| spot.id.clone());
            let rehearsed = Self::rehearsed(ids.collect(), cx);
            layers[Deck::Resting as usize].cards.push(rehearsed);
        }
        if settled
            && !waits
            && self.canvas.touched.is_empty()
            && layers[Deck::Resting as usize].spots.len() == self.canvas.cards.len()
        {
            let resting = Resting {
                plan,
                viewport,
                pixels: self.canvas.pixels,
                camera: self.camera,
                pointer: self.pointer,
                ports,
                placed: Rc::default(),
                spots: std::mem::take(&mut layers[Deck::Resting as usize].spots).into(),
            };
            return self.resting(resting, cx);
        }
        let [under, resting, floating, above] = layers.map(|layer| {
            let mut cards = layer.cards;
            cards.push(self.printed(layer.spots, None, Sheets::Whole, cx));
            cards
        });
        Decks {
            under,
            resting,
            floating,
            above,
            plugs: self.printed(plugs, None, Sheets::Plugs, cx),
        }
    }

    fn resting(&mut self, resting: Resting, cx: &mut Context<Self>) -> Decks {
        let cards = self.printed(
            resting.spots.clone(),
            Some(resting.placed.clone()),
            Sheets::Whole,
            cx,
        );
        self.canvas.resting = Some(resting);
        Decks {
            under: vec![],
            resting: vec![cards],
            floating: vec![],
            above: vec![],
            plugs: gpui::Empty.into_any_element(),
        }
    }

    pub(super) fn casts(&self) -> impl IntoElement + use<> {
        let scale = self.camera.scale();
        let plan = self.plan();
        let cards = plan.cards.iter();
        let cards = cards.map(|card| (card, &self.order[card.card]));
        let casts = cards.filter(|(_, id)| self.floats(id) && !self.shifts.holds(id));
        let casts = casts.map(|(card, id)| {
            let shadows = instruments::lifted(scale, self.height_of(id));
            (self.seat(card.extent), self.layouts[id].corner, shadows)
        });
        let casts: Vec<_> = casts.collect();
        canvas(
            |_, _, _| (),
            move |room, _, window, _| {
                for (bounds, corner, shadows) in casts {
                    let corners = gpui::Corners::all(px(corner * scale));
                    window.paint_drop_shadows(bounds + room.origin, corners, &shadows);
                }
            },
        )
        .absolute()
        .size_full()
    }

    fn turns(
        &self,
        cards: &HashMap<String, Shown>,
        now: Instant,
        spare: Duration,
    ) -> HashSet<String> {
        let Canvas { owed, aged, .. } = &self.canvas;
        let whole = |id: &&String| {
            let shown = cards.get(*id)?;
            Some(((*id).clone(), shown.proofs().map(Proof::cost).sum()))
        };
        let mut spent = Duration::ZERO;
        let mut due = HashSet::new();
        for (id, cost) in owed.iter().chain(aged).filter_map(|id| whole(&id)) {
            if spent >= spare {
                break;
            }
            spent += cost;
            due.insert(id);
        }
        let turn = |(id, since): (&String, &Instant)| {
            Some(Turn {
                id: id.clone(),
                until: *since + FRESH,
                cost: cards.get(id)?.moving().map(Proof::cost).sum(),
            })
        };
        let mut turns: Vec<_> = self.canvas.stale.iter().filter_map(turn).collect();
        turns.sort_by_key(|turn| turn.until);
        let passed = self
            .canvas
            .drawn
            .map_or(FRAME, |last| FRAME.max(now - last));
        let mut sum = spent;
        let mut room = spare;
        for turn in &turns {
            sum += turn.cost;
            let frames = turn
                .until
                .saturating_duration_since(now)
                .div_duration_f32(passed);
            room = room.max(sum.div_f32(frames.max(1.)));
        }
        let mut sum = spent;
        due.extend(turns.into_iter().map_while(|turn| {
            let goes = sum < room;
            sum += turn.cost;
            goes.then_some(turn.id)
        }));
        due
    }

    fn source(&self, id: &str) -> Option<Source> {
        let display = self.worker.previews.displays.get(id)?.clone();
        let sign = self.sign(id, &self.worker.snapshot.interfaces[id]);
        Some(Source { display, sign })
    }

    pub(super) fn needs_faces(&mut self) -> bool {
        let inputs = (
            self.layouts.edits(),
            self.worker.snapshot.edits(),
            self.aimed.listening,
        );
        self.canvas.requested.replace(inputs) != Some(inputs)
    }

    pub(super) fn ask_faces(&mut self) {
        if !self.aimed.listening
            && self
                .canvas
                .resting
                .as_ref()
                .is_some_and(|kept| Rc::ptr_eq(&kept.plan, &self.plan()))
        {
            return;
        }
        let mut asks = serde_json::Map::new();
        for (node, card) in self.layouts.iter() {
            let mut ask = serde_json::Map::new();
            if card.own
                && let Some(spec) = self.worker.snapshot.interfaces.get(node)
                && !spec.gone.is_empty()
            {
                ask.insert("gone".into(), json!(spec.gone));
            }
            if !card.places.is_empty() {
                ask.insert("places".into(), json!(card.places));
            }
            if !ask.is_empty() {
                asks.insert(node.clone(), ask.into());
            }
        }
        if self.aimed.listening {
            for node in &self.worker.snapshot.graph.nodes {
                asks.entry(&node.id).or_insert_with(|| json!({}))["guest"] = true.into();
            }
        }
        let asks = if asks.is_empty() {
            serde_json::Value::Null
        } else {
            asks.into()
        };
        if *self.worker.faces != asks {
            self.worker.faces = Arc::new(asks);
        }
    }

    pub(in crate::editor) fn seat(&self, face: Bounds<Pixels>) -> Bounds<Pixels> {
        seat(self.camera, face, self.canvas.pixels)
    }

    pub(in crate::editor) fn covering<'a>(
        &self,
        plan: &'a Plan,
        at: Pos,
    ) -> impl DoubleEndedIterator<Item = &'a Laid> + use<'a> {
        let (camera, pixels) = (self.camera, self.canvas.pixels);
        let far = px((targets::REACH + 2.) / camera.scale());
        let near = Bounds::centered_at(camera.unproject(at), size(far * 2., far * 2.));
        let cards = plan.cards.iter();
        let cards = cards.filter(move |card| card.footprint.intersects(&near));
        cards.filter(move |card| covers(camera, card, at, pixels))
    }

    pub(super) fn touches(&self, card: &Laid) -> bool {
        !self.aloft() && covers(self.camera, card, self.pointer, self.canvas.pixels)
    }

    pub(in crate::editor) fn touches_others(&self) -> bool {
        if self.aloft() {
            return false;
        }
        let old = &self.canvas.touched;
        let plan = self.plan();
        let near = self.covering(&plan, self.pointer);
        let used = plan.cards.iter();
        let used = used.filter(|card| self.in_use(&self.order[card.card]));
        near.chain(used)
            .any(|card| !old.contains(&self.order[card.card]))
    }

    fn rehearsed(ids: Vec<String>, cx: &mut Context<Self>) -> AnyElement {
        let editor = cx.weak_entity();
        let prints = canvas(
            move |_, window, cx| rehearse(&editor, ids, window, cx),
            |_, (), _, _| (),
        );
        prints.absolute().size_full().into_any_element()
    }

    fn printed(
        &self,
        spots: impl AsRef<[Spot]> + 'static,
        placed: Option<Rc<RefCell<Placement>>>,
        sheets: Sheets,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (editor, covered) = (cx.weak_entity(), cx.weak_entity());
        let cursor = self.canvas.cursor.clone();
        let prints = canvas(
            move |bounds, window, cx| {
                set(
                    &editor,
                    spots.as_ref(),
                    placed.as_deref(),
                    sheets,
                    bounds.origin,
                    window,
                    cx,
                )
            },
            move |_, (drawn, covers), window, cx| {
                for drawn in drawn {
                    match drawn {
                        Drawn::Prints(prints, fade) => faded(fade, window, |window| {
                            for (print, corner, pose) in prints.iter() {
                                print.paint(*corner, *pose, window, cx);
                            }
                        }),
                        Drawn::Element(mut element) => {
                            window.with_free_size(|window| element.paint(window, cx));
                        }
                    }
                }
                if let Some((card, cursor)) = cursor {
                    for (_, cover) in covers.iter().filter(|(id, _)| *id == card) {
                        window.set_cursor_style(cursor, cover);
                    }
                }
                let covers = covers.into_iter().map(|(_, cover)| cover);
                Self::cover(covered, covers.collect(), window);
            },
        );
        prints.absolute().size_full().into_any_element()
    }

    fn cover(editor: WeakEntity<Self>, covers: Vec<Hitbox>, window: &mut Window) {
        let covers: Rc<[Hitbox]> = covers.into();
        let over = move |window: &Window| covers.iter().any(|cover| cover.is_hovered(window));
        let (this, covered) = (editor.clone(), over.clone());
        window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
            if phase.bubble() && covered(window) {
                let _ = this.update(cx, |this, cx| this.hover(e, window, cx));
            }
        });
        window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
            if !phase.capture() || !over(window) {
                return;
            }
            let fresh = editor.update(cx, |this, cx| {
                this.pointer = e.position;
                this.press_on(e);
                this.redraw(cx);
                !this.canvas.resent && !this.shifts.missed
            });
            if !fresh.unwrap_or_default() {
                return;
            }
            cx.stop_propagation();
            let press = gpui::PlatformInput::MouseDown(e.clone());
            let editor = editor.clone();
            window.defer(cx, move |window, cx| {
                let _ = editor.update(cx, |this, _| this.canvas.resent = true);
                window.draw(cx).clear(cx);
                window.dispatch_event(press, cx);
                let _ = editor.update(cx, |this, _| this.canvas.resent = false);
            });
        });
    }

    fn in_use(&self, id: &str) -> bool {
        let controls = &self.controls;
        let held = |target: &crate::editor::controls::Target| {
            target.node == id || self.holder(&target.node) == id
        };
        self.aimed.is(id)
            || self.held_target().is_some_and(held)
            || controls
                .entry
                .as_ref()
                .is_some_and(|e| held(e.target.target()))
            || controls.learning.as_ref().is_some_and(held)
    }

    pub(in crate::editor) fn pulse(&self) -> impl IntoElement + use<> {
        self.canvas.pulse.clone()
    }
}

fn seat(camera: Camera, face: Bounds<Pixels>, pixels: f32) -> Bounds<Pixels> {
    let corner = rounded(camera.pan, pixels) + rounded(face.origin * camera.scale(), pixels);
    Bounds::new(corner, camera.project_size(face.size))
}

fn covers(camera: Camera, card: &Laid, at: Pos, pixels: f32) -> bool {
    let seat = seat(camera, card.extent, pixels);
    let edge = (card.footprint.origin - card.extent.origin) * camera.scale();
    let reach = camera.project_size(card.footprint.size);
    let extra = px(targets::REACH);
    seat.dilate(extra).contains(&at)
        || Bounds::new(seat.origin + edge, reach)
            .dilate(extra)
            .contains(&at)
}

pub(super) fn whole(at: Pos, window: &Window) -> Pos {
    rounded(at, window.scale_factor())
}

fn rounded(at: Pos, pixels: f32) -> Pos {
    at.map(|v| {
        let v = f32::from(v) * pixels;
        px((v.abs() - 0.5).ceil().copysign(v) / pixels)
    })
}

pub(super) fn freely(card: Div, bounds: Bounds<Pixels>) -> Div {
    let card = place(card, Bounds::new(Pos::default(), bounds.size));
    place(div(), bounds).child(free(card).size_full())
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
    fn a_face_is_cut_anew_only_when_a_part_starts_to_move_or_has_come_to_rest() {
        let mut runs = Runs::default();
        let mut cut = |changed: [bool; 4], times: u8| {
            let kept = (0..times).filter(|_| runs.follow(&changed)).count();
            (kept, runs.runs.clone(), runs.count())
        };
        let once = cut([false, true, true, false], 1);
        assert_eq!(once, (0, vec![0, 1, 1, 2], 3));
        let settled = cut([false, false, true, false], 20);
        assert_eq!(settled, (19, vec![0, 0, 1, 2], 3));
        assert_eq!(
            cut([true, false, false, false], 1),
            (0, vec![1, 2, 3, 4], 5)
        );
        assert_eq!(cut([false; 4], 20), (18, vec![0; 4], 1));
    }

    #[test]
    fn a_print_of_a_card_lasts_through_every_zoom_until_the_card_changes() {
        let stand = |width: f32, scale: f32| Stand {
            room: size(px(width), px(200.)),
            scale,
            legend: layout::PRINT.opacity(scale),
            glide: 1.,
        };
        let lasts = |clean: bool, width: f32| {
            let mut proof = Proof {
                stand: stand(300., 1.),
                print: Keep::holding((), Print::of(marks::Sheet::default())),
            };
            for step in -20..=20 {
                proof.turn(clean, stand(width, (step as f32 / 10.).exp2()));
            }
            proof.print.print().is_some()
        };
        assert_eq!(
            [lasts(true, 300.), lasts(false, 300.), lasts(true, 301.)],
            [true, false, false]
        );
    }

    #[test]
    fn a_card_that_comes_back_into_view_has_its_print_unless_it_changed() {
        let ids = ["same", "leaves changed", "changes away"].map(str::to_owned);
        let left = ids.iter().map(|id| (id.clone(), Shown::default()));
        let mut away = Away::default();
        away.put(left, |id| *id == ids[1]);
        away.put([].into_iter(), |id| *id == ids[2]);
        assert_eq!(ids.map(|id| away.take(&id).is_some()), [true, false, false]);
        assert!(away.0.is_empty());
    }

    #[test]
    fn a_press_on_the_outermost_row_of_pixels_of_a_card_touches_it() {
        let face = Bounds::new(pos(506., 198.), size(px(400.), px(270.)));
        let card = Laid {
            card: 0,
            extent: face,
            footprint: face,
        };
        let camera = Camera {
            pan: pos(140., 110.),
            log_zoom: 0.9_f32.log2(),
        };
        let press = pos(640., 288.);
        assert!(!face.contains(&camera.unproject(press)));
        assert!(seat(camera, face, 1.).contains(&press));
        assert!(covers(camera, &card, press, 1.));
    }

    #[test]
    fn the_view_rests_a_while_after_it_moved_or_was_held() {
        let start = Instant::now();
        let mut travel = Travel::default();
        let mut rests = |pan, held, ms| {
            let camera = Camera {
                pan: pos(pan, 0.),
                log_zoom: 0.,
            };
            let rests = travel.rests_in(camera, held, start + Duration::from_millis(ms));
            rests.map(|rest| rest.as_millis())
        };
        let steps = [
            (5., false, 0, None),
            (6., false, 10, Some(100)),
            (6., false, 70, Some(40)),
            (6., false, 110, None),
            (6., true, 500, Some(100)),
            (6., false, 550, Some(50)),
            (6., false, 600, None),
        ];
        for (pan, held, ms, expected) in steps {
            assert_eq!(rests(pan, held, ms), expected, "after {ms} ms");
        }
    }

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
