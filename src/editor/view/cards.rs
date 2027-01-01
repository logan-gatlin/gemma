use super::{
    backdrop::Backdrop,
    cables::Jack,
    calm::{Laid, Mounts},
    marks::Pose,
    plot::{Draft, Ink, Plot, sweep},
    print::{Keep, Pile, Print, Setting},
    radio::Beams,
    shift::{Seat, Sway, faded},
    sights::Sights,
    wires::{Course, Lights, Routes},
    *,
};
use crate::editor::{controls, display::Display, plan::Placed, ways};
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
const MOST: Duration = Duration::from_millis(12);
const LONGEST: Duration = Duration::from_millis(40);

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
        setting: &Rc<Setting>,
        window: &mut Window,
        make: impl FnOnce(gpui::Size<Pixels>, f32, &mut Window) -> Option<Print>,
    ) -> Option<Rc<Print>> {
        let Stand { room, scale, .. } = self.stand;
        let make = |(): &(), window: &mut Window| make(room, scale, window);
        self.print.get((), setting, window, make)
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

enum Source {
    Card(CardSource),
    Group(group::Inks),
}

struct CardSource {
    display: Arc<Display>,
    sign: Option<Sign>,
    piece: Option<Bounds<Pixels>>,
}

#[derive(Default)]
struct Shown {
    held: Option<(controls::Target, bool)>,
    lit: [bool; 4],
    beam: Option<u32>,
    jacks: Vec<Jack>,
    case: Proof,
    faces: Vec<Proof>,
    plugs: Proof,
    source: Option<Source>,
    runs: Runs,
    worn: bool,
    stood: bool,
    draft: Draft,
    live: Option<Slot<Live>>,
    places: Option<(Bounds<Pixels>, targets::Places)>,
    piles: [Option<Rc<Pile>>; 3],
    turn: u64,
}

#[derive(Clone, Copy)]
enum Part {
    Whole,
    Bare,
    Plugs,
}

impl Shown {
    fn moving(&self) -> impl Iterator<Item = &Proof> {
        let first = usize::from(self.faces.len() > 1);
        self.faces.iter().skip(first).step_by(2)
    }

    fn proofs(&self) -> impl Iterator<Item = &Proof> {
        self.faces.iter().chain([&self.case, &self.plugs])
    }

    fn proofs_mut(&mut self) -> impl Iterator<Item = &mut Proof> {
        let others = [&mut self.case, &mut self.plugs];
        self.faces.iter_mut().chain(others)
    }

    fn same_detail(&self, stand: Stand) -> bool {
        !matches!(self.source, Some(Source::Group(_)))
            || envelope::small(self.case.stand.scale) == envelope::small(stand.scale)
    }

    fn rests(&self, stand: Stand) -> bool {
        self.same_detail(stand)
            && self.live.is_none()
            && self.held.is_none()
            && !self.worn
            && self.proofs().all(|proof| proof.stand.fits(stand))
    }

    fn stands(&self) -> bool {
        let mut face = self.faces.iter().chain([&self.case]);
        !self.faces.is_empty() && face.all(|proof| !proof.print.blank())
    }

    fn park(&mut self) -> usize {
        self.live = None;
        self.draft = Draft::default();
        self.places = None;
        self.source = None;
        self.piles = Default::default();
        let prints = self.proofs_mut().map(|proof| proof.print.park());
        prints.sum::<usize>()
            + size_of_val(self.jacks.as_slice())
            + size_of_val(self.faces.as_slice())
    }

    fn keeps(&mut self, now: Option<Source>, window: &Window) -> [bool; 3] {
        self.piles = Default::default();
        let old = std::mem::replace(&mut self.source, now);
        let Some((old, new)) = old.zip(self.source.as_ref()) else {
            return [false; 3];
        };
        let (old, new) = match (old, new) {
            (Source::Card(a), Source::Card(b)) => (a, b),
            (Source::Group(a), Source::Group(b)) => {
                let same = a.grids == b.grids;
                if a.lines.len() != b.lines.len() {
                    self.runs = Runs::default();
                    return [false, same, false];
                }
                let changed: Vec<_> = a.lines.iter().zip(&b.lines).map(|(a, b)| a != b).collect();
                let keep = self.runs.follow(&changed);
                return [keep, same, keep && !changed.iter().any(|v| *v)];
            }
            _ => return [false; 3],
        };
        let same = old.sign == new.sign;
        let faces = self.runs.follow(&old.display.changed(&new.display)) && same;
        let digits = faces
            && self.runs.count() == 2
            && old.piece.is_some()
            && old.piece == new.piece
            && old
                .display
                .digits(&new.display)
                .filter(|(a, b)| a != b)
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

    fn printed(&self, setting: &Rc<Setting>) -> bool {
        let made = |proof: &Proof| proof.print.made_in(setting).is_some();
        self.piles[0].is_some() && !self.faces.is_empty() && self.proofs().all(made)
    }

    fn print(
        &mut self,
        editor: &WeakEntity<Editor>,
        id: &str,
        setting: &Rc<Setting>,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<()> {
        if self.printed(setting) {
            return Some(());
        }
        let known = |editor: &Editor, _: &App| {
            editor
                .worker
                .snapshot
                .interfaces
                .contains_key(id)
                .then_some(editor.worker.owner)
        };
        let owner = editor.read_with(cx, known).ok().flatten();
        let mut part = |proof: &mut Proof, cut: Cut<'_>| {
            let Some(owner) = owner else {
                return proof.print.print().cloned();
            };
            proof.show(setting, window, |size, scale, window| {
                let _span = owner.card_span("card: print", id);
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
        if old.is_none_or(|old| !Rc::ptr_eq(&old, &prints[1])) {
            let source = editor.read_with(cx, |editor, _| editor.source(id));
            self.source = source.ok().flatten();
        }
        let jacks = &self.jacks;
        let plugs = self.plugs.show(setting, window, |room, scale, window| {
            Print::new(room, scale, window, cx, |_| Some(plugs(jacks, room, 1.)))
        })?;
        prints.push(plugs);
        self.piles = [Some(Rc::new(Pile::new(prints))), None, None];
        Some(())
    }

    fn pile(&mut self, part: Part) -> Rc<Pile> {
        let made = self.piles[part as usize].get_or_insert_with(|| {
            let plugs = [&self.plugs].into_iter();
            let prints: Vec<_> = match part {
                Part::Whole => self.faces.iter().chain(plugs).collect(),
                Part::Bare => self.faces.iter().collect(),
                Part::Plugs => plugs.collect(),
            };
            let case = (!matches!(part, Part::Plugs)).then_some(&self.case);
            let proofs = case.into_iter().chain(prints);
            let prints = proofs.filter_map(|proof| proof.print.print().cloned());
            Rc::new(Pile::new(prints.collect()))
        });
        made.clone()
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
        let mut owner = None;
        let card = self.editor.update(cx, |editor, cx| {
            let build = editor.worker.owner.card_span("card: build", id);
            if build.is_some() {
                owner = Some(editor.worker.owner);
            }
            editor.aimed.redraw(id);
            let card = if self.stand.scale == editor.camera.scale() {
                editor.card(id, Cut::Whole, cx)
            } else {
                editor.at_scale(self.stand.scale, |editor| editor.card(id, Cut::Whole, cx))
            };
            let at = editor.seen_at(id).expect("a card");
            let seat = editor.seat(Bounds::new(
                at,
                editor
                    .shown(id)
                    .expect("a card")
                    .bounds
                    .size
                    .map(|v| v * editor.card_scale(id)),
            ));
            let places = targets::Places::default();
            if let Some(shown) = editor.canvas.cards.get_mut(id) {
                shown.places = Some((seat, places.clone()));
            }
            editor.targets(id, false).apply(card, places)
        });
        let paint = Rc::new(Cell::new(None));
        let begin = owner.map(|owner| {
            let (paint, id) = (paint.clone(), id.clone());
            canvas(
                |_, _, _| (),
                move |_, _, _, _| paint.set(owner.card_span("card: paint", &id)),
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
    pointer: Pos,
    setting: Setting,
    spots: Rc<[Spot]>,
}

#[derive(Clone)]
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
    Pile(Rc<Pile>, Pos, Pose, f32, Option<Bounds<Pixels>>),
    Element(AnyElement, Option<Bounds<Pixels>>),
}

fn set(
    editor: &WeakEntity<Editor>,
    spots: &[Spot],
    sheets: Sheets,
    origin: Pos,
    window: &mut Window,
    cx: &mut App,
) -> (Vec<Drawn>, Vec<(String, Hitbox)>) {
    let mut covers = vec![];
    let fresh = Setting::of(window);
    let cards = editor.update(cx, |editor, _| {
        let aloft = editor.aloft();
        let lit = editor.value_trace().map(|trace| trace.cards.clone());
        let canvas = &mut editor.canvas;
        let cards = std::mem::take(&mut canvas.cards);
        let setting = canvas.setting(fresh);
        (cards, setting, canvas.opening, aloft, canvas.spent, lit)
    });
    let (mut cards, setting, opening, aloft, mut spent, lit) = cards.unwrap_or_default();
    let (most, mut blank) = (room(cx), false);
    let drawn = spots.iter().filter_map(|spot| {
        let Spot {
            id,
            corner,
            bare,
            seat,
            ghost,
        } = spot;
        let fade = if lit.as_ref().is_some_and(|lit| !lit.contains_key(id)) {
            0.68
        } else {
            1.
        };
        let corner = origin + *corner;
        let shown = cards.get_mut(id)?;
        if seat.is_none() && shown.draft.ink == Ink::Line
            || !shown.stood && (opening || seat.is_none())
        {
            return None;
        }
        shown.stood = true;
        let stand = shown.case.stand;
        if let Some(seat) = seat {
            if !*ghost && !aloft {
                let behavior = HitboxBehavior::BlockMouseExceptScroll;
                let cover = window.insert_hitbox(Bounds::new(corner, stand.size()), behavior);
                covers.push((id.clone(), cover));
            }
            let start = (!shown.stands()).then(Instant::now);
            if seat.fade == 0. && start.is_some() && spent >= most {
                blank = true;
                return None;
            }
            let printed = shown.print(editor, id, &setting, window, cx);
            spent += start.map_or(Duration::ZERO, |start| start.elapsed());
            let corner = origin + seat.corner;
            let pose = Pose {
                scale: seat.scale,
                legend: layout::PRINT.opacity(seat.scale),
                finest: stand.scale,
            };
            if *ghost || printed.is_some() {
                printed?;
                return Some(Drawn::Pile(
                    shown.pile(Part::Whole),
                    corner,
                    pose,
                    seat.fade * fade,
                    None,
                ));
            }
        } else if shown.print(editor, id, &setting, window, cx).is_some() {
            let pile = shown.pile(match sheets {
                Sheets::Plugs => Part::Plugs,
                Sheets::Whole if *bare => Part::Bare,
                Sheets::Whole => Part::Whole,
            });
            if sheets == Sheets::Whole && !aloft {
                let behavior = HitboxBehavior::BlockMouseExceptScroll;
                let cover = window.insert_hitbox(Bounds::new(corner, stand.size()), behavior);
                covers.push((id.clone(), cover));
            }
            let pose = Pose {
                scale: stand.scale,
                legend: stand.legend,
                ..Pose::STILL
            };
            let clip = shown.draft.clip(Bounds::new(corner, stand.size()));
            return Some(Drawn::Pile(pile, corner, pose, fade, clip));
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
        let mut element = live.draw(cx).opacity(fade).id(key).into_any_element();
        let room = stand.size().map(AvailableSpace::Definite);
        window.with_free_size(|window| element.prepaint_as_root(corner, room, window, cx));
        let clip = shown.draft.clip(Bounds::new(corner, stand.size()));
        Some(Drawn::Element(element, clip.filter(|_| seat.is_none())))
    });
    let drawn = drawn.collect();
    let _ = editor.update(cx, |editor, _| {
        let canvas = &mut editor.canvas;
        (canvas.cards, canvas.spent) = (cards, spent);
        canvas.blank |= blank;
    });
    (drawn, covers)
}

pub(super) fn queue(room: Bounds<Pixels>, view: Bounds<Pixels>) -> u32 {
    if room.intersects(&view) {
        return (1e3 * sweep(room.origin, view)) as u32;
    }
    1000 + (room.center() - view.center()).magnitude() as u32
}

pub(super) fn room(cx: &App) -> Duration {
    if ways::lead(cx) { SPARE } else { TURN }
}

fn rehearse(
    editor: &WeakEntity<Editor>,
    ids: Vec<String>,
    mut done: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let start = Instant::now();
    let fresh = Setting::of(window);
    let cards = editor.update(cx, |editor, _| {
        let (setting, room) = (editor.canvas.setting(fresh), editor.canvas.purse);
        (std::mem::take(&mut editor.canvas.cards), setting, room)
    });
    let (mut cards, setting, room) = cards.unwrap_or_default();
    for id in ids {
        let Some(shown) = cards.get_mut(&id) else {
            continue;
        };
        if start.elapsed() > room {
            done = false;
            shown.draft.late = true;
            continue;
        }
        shown.print(editor, &id, &setting, window, cx);
        shown.stood = true;
    }
    let _ = editor.update(cx, |editor, cx| {
        editor.canvas.rested = Some(Instant::now());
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
    const CARDS: usize = 512;

    fn ids(&self) -> impl Iterator<Item = &String> {
        self.0.iter().map(|left| &left.id)
    }

    fn put(
        &mut self,
        left: impl Iterator<Item = (String, Shown)>,
        gone: impl Fn(&String) -> bool,
        worn: impl Fn(&String) -> bool,
    ) {
        self.0.extend(left.map(|(id, mut shown)| {
            let weight = shown.park() + size_of::<Left>() + id.capacity();
            Left { id, shown, weight }
        }));
        self.0.retain(|left| !gone(&left.id));
        for left in &mut self.0 {
            left.shown.worn |= worn(&left.id);
        }
        let mut weight = 0;
        let kept = self.0.iter().rev().take(Self::CARDS).take_while(|left| {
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
    turn: u64,
    setting: Rc<Setting>,
    away: Away,
    owed: HashSet<String>,
    aged: HashSet<String>,
    all: bool,
    opening: bool,
    resent: bool,
    pub(in crate::editor) blank: bool,
    pub(in crate::editor) still: bool,
    pub(super) spent: Duration,
    pub(super) purse: Duration,
    rested: Option<Instant>,
    pub(in crate::editor) plot: Plot,
    pub(in crate::editor) pixels: f32,
    stale: HashMap<String, Instant>,
    touched: Vec<String>,
    pulse: Entity<Pulse>,
    sampled: Arc<[String]>,
    pub(in crate::editor) due: bool,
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
    beyond: (RefCell<Rc<Plan>>, Lights),
    requested: Option<(u64, u64, bool)>,
    pub(super) laid: Laid,
    pub(super) backdrop: Slot<Backdrop>,
    pub(super) sights: Sights,
    pub(super) beams: Beams,
}

impl Canvas {
    pub(super) fn painted(&self, id: &str) -> Option<&targets::Targets> {
        self.cards.get(id)?.places.as_ref()?.1.get().map(Rc::as_ref)
    }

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
            turn: 0,
            setting: Rc::default(),
            away: Away::default(),
            owed: HashSet::new(),
            aged: HashSet::new(),
            all: false,
            opening: false,
            resent: false,
            blank: false,
            still: false,
            spent: Duration::ZERO,
            purse: TURN,
            rested: None,
            plot: Plot::default(),
            pixels: 1.,
            stale: HashMap::new(),
            touched: vec![],
            pulse: cx.new(|_| Pulse),
            sampled: Arc::default(),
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
            beyond: Default::default(),
            requested: None,
            laid: Laid::default(),
            sights: Sights::default(),
            beams: Beams::default(),
            backdrop: Slot::new(cx.new(|_| Backdrop::default())),
        }
    }

    fn setting(&mut self, fresh: Setting) -> Rc<Setting> {
        if *self.setting != fresh {
            self.setting = Rc::new(fresh);
        }
        self.setting.clone()
    }

    pub(super) fn fill_purse(&mut self, film: bool, cx: &App) {
        let passed = self
            .rested
            .take()
            .map(|at| at.elapsed())
            .unwrap_or_default();
        let most = (passed / 4).clamp(MOST, LONGEST);
        let purse = (passed / 2).clamp(room(cx), most);
        self.purse = if film { Duration::MAX } else { purse };
    }

    pub fn open(&mut self) {
        self.requested = None;
        self.resting = None;
        self.plan = Default::default();
        self.laid = Laid::default();
        self.routes = Routes::default();
        self.lights = Lights::default();
        self.beams = Beams::default();
        self.sights = Sights::default();
        self.cards.clear();
        self.away = Away::default();
        self.sampled = Arc::default();
        self.touched.clear();
        self.owed.clear();
        self.aged.clear();
        self.stale.clear();
        self.plot.open();
        self.opening = true;
    }

    pub(super) fn shows(&self, id: &str) -> bool {
        self.cards.contains_key(id)
    }

    pub(in crate::editor) fn in_sight(&self) -> &[String] {
        &self.sampled
    }

    pub(super) fn sampled(&mut self) -> Arc<[String]> {
        std::mem::take(&mut self.sampled)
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
        let shown = self.cards.get(id);
        shown.map_or(!self.opening, |shown| shown.stood)
    }

    pub fn holds(&self, id: &str) -> bool {
        self.cards.get(id).is_some_and(|shown| shown.stood)
    }

    pub fn inked(&self, ends: &[Endpoint; 2], now: Instant) -> f32 {
        let fade = |end: &Endpoint| match self.cards.get(&end.node) {
            Some(shown) if self.awaits(&end.node) => shown.draft.ink.part(now),
            Some(_) => 0.,
            None => f32::from(!self.opening),
        };
        fade(&ends[0]).min(fade(&ends[1]))
    }

    pub fn pen(&self, id: &str) -> Option<f32> {
        self.cards.get(id).map(|shown| shown.draft.pen)
    }

    fn lies(&self, id: &str) -> bool {
        let shown = self.cards.get(id);
        self.ready(id) || shown.is_some_and(|shown| shown.draft.ink == Ink::Line)
    }

    pub fn uncovered(&self, id: &str) -> Pixels {
        let shown = self.cards.get(id);
        shown.map_or(Pixels::MAX, |shown| shown.draft.uncovered())
    }

    pub fn awaits(&self, id: &str) -> bool {
        !self.opening || self.purse == Duration::MAX || self.ready(id)
    }

    pub fn links(&self, ends: &[Endpoint; 2]) -> bool {
        ends.iter().all(|end| self.ready(&end.node))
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

    pub fn step_over(&mut self) {
        std::mem::swap(&mut self.plan, &mut self.beyond.0);
        std::mem::swap(&mut self.lights, &mut self.beyond.1);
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

#[derive(Clone)]
pub(super) struct Wire {
    pub ends: Rc<[Endpoint; 2]>,
    pub course: Course,
    pub look: Look,
    pub flow: Flow,
    pub seen: Cell<bool>,
    pub afloat: bool,
    pub gathers: bool,
    pub sway: Option<Sway>,
}

impl Wire {
    pub fn shines(&self) -> bool {
        self.seen.get() && self.look.live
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
        if self.worker.waits() {
            self.request_samples(cx);
        }
        let Some(mut wait) = self.worker.tries_again_in() else {
            self.canvas.again = None;
            return;
        };
        if self.canvas.again.is_none() {
            self.canvas.again = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(wait).await;
                    let next = this.update(cx, |this, cx| {
                        let due = this.worker.tries_again_in();
                        if let Some(left) = due.filter(|left| !left.is_zero()) {
                            return Some(left);
                        }
                        this.canvas.again = None;
                        if due.is_some() && !this.worker.retired() {
                            this.request_samples(cx);
                        }
                        None
                    });
                    let Ok(Some(left)) = next else { break };
                    wait = left;
                }
            }));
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
        let paused = !self.worker.status.running && self.drag.is_none() && self.shifts.idle();
        let later = self.canvas.stale.keys().filter(|id| !paused && !seen(id));
        self.worker.later = later.cloned().collect();
        let near = popup.iter().map(|target| &target.node);
        let held = self.canvas.touched.iter().chain(self.gripped());
        let near = near.chain(held.flat_map(|id| self.shown_by(id)));
        self.worker.pace.near = near.cloned().collect();
        self.worker.pace.whole = self.film.is_some() || paused;
        self.worker.unfold(popup);
        if self.canvas.rest.is_none() || self.film.is_some() {
            self.worker.density = self.camera.scale() * self.canvas.pixels;
        }
        let hand = self.drag.as_ref().and_then(Drag::control);
        let hand = hand.map(|target| target.node.clone());
        self.worker
            .request_view(self.canvas.sampled.clone(), wire, hand)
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

    pub(super) fn sample(&mut self, visible: Arc<[String]>, cx: &mut Context<Self>) {
        self.canvas.due = false;
        self.canvas.sampled = visible;
        if let Some(visit) = &self.visit {
            if !self.hidden {
                visit.watch.see(Some(self.canvas.sampled.clone()))
            }
            return;
        }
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

    pub(super) fn painted(&mut self, wires: &[Rc<Wire>]) -> [Vec<Light>; 3] {
        let mut decks = [vec![], vec![], vec![]];
        if self.value_trace().is_some()
            || !self.worker.status.active
            || !wires.iter().any(|wire| wire.shines())
        {
            self.canvas.lights.clear();
            return decks;
        }
        let routes = wires.iter().map(|w| (&w.course, w.look.live));
        self.canvas.lights.update(routes);
        let time = self.animation_time();
        let now = self.pace.time;
        let shown = |wire: &Wire| wire.shines() && self.canvas.inked(&wire.ends, now) > 0.;
        let lit = wires.iter().enumerate().filter(|(_, wire)| shown(wire));
        for (i, wire) in lit {
            let flow = wire.flow.at(time);
            let Some(mut light) = self.canvas.lights.along(i, &wire.course, flow) else {
                continue;
            };
            if let Some(sway) = wire.sway {
                light = light.posed(sway.view);
                light.fade = sway.fade;
            }
            light.fade *= (1. - wire.look.dim) * self.canvas.inked(&wire.ends, now);
            decks[wire.deck()].push(light);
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
        mut mounts: Mounts,
        tied: &HashSet<String>,
        moving: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Decks {
        let lives = |cards: &HashMap<String, Shown>, near: &controls::Target| {
            let shown = cards.get(&near.node);
            shown.is_some_and(|shown| shown.live.is_some())
        };
        let near = self.near_popup.as_ref();
        let hovers = near.is_some_and(|near| lives(&self.canvas.cards, near));
        let scale = self.camera.scale();
        let now = Instant::now();
        let spare = if self.shifts.idle() {
            room(cx)
        } else {
            Duration::ZERO
        };
        let turns = self.turns(now, spare);
        let plan = self.plan();
        let settled = !moving
            && mounts.calm()
            && self.canvas.rest.is_none()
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
            && mounts.unchanged()
            && resting.setting == Setting::of(window)
            && self.canvas.stale.keys().all(|id| turns.contains(id))
        {
            for id in self.canvas.stale.keys() {
                let source = self.source(id);
                let shown = self.canvas.cards.get_mut(id).unwrap();
                let [frame, case, keep] = shown.keeps(source, window);
                let stand = shown.case.stand;
                shown.turn_faces(stand, keep, frame);
                shown.case.turn(case, stand);
            }
            self.canvas.stale.clear();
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
        let legend = layout::PRINT.opacity(scale);
        let calm = mounts.calm();
        let turning = matches!(self.drag, Some(Drag::Control(_)))
            && !self.canvas.resent
            && self.controls.entry.is_none()
            && self.controls.learning.is_none()
            && self.popup.is_none()
            && self.near_popup.is_none()
            && self.aimed.card().is_none();
        let mut feedback = None;
        if let Some(target) = self.held_target()
            && let Some(display) = self.worker.previews.displays.get(&target.node)
        {
            display.visit_controls(&mut |part| {
                if let Some(over) = self.held_style(&target.node, part) {
                    feedback = Some((target.clone(), over));
                }
            });
        }
        let used: HashSet<_> = self.used().map(str::to_owned).collect();
        self.canvas.turn += 1;
        let turn = self.canvas.turn;
        let opening = self.canvas.opening;
        let mut blank = vec![];
        for (spot, card) in plan.cards.iter().enumerate() {
            let id = &self.order[card.card];
            if flying.as_ref() == Some(id) {
                continue;
            }
            let scale = scale * self.card_scale(id);
            let used = !used.is_empty() && used.contains(id);
            let (deck, moved) = match calm {
                true => (None, None),
                false => self.moved_seat(id).unzip(),
            };
            let reach = moved.as_ref().is_some_and(|seat| {
                let size = card.extent.size.map(|side| side * seat.scale);
                Bounds::new(seat.corner, size).intersects(&viewport)
            });
            if !card.extent.intersects(&near) && !used && !reach {
                continue;
            }
            let ready = self.canvas.ready(id);
            let near = self.value_trace().is_none() && ready && self.touches(card);
            let afloat = !self.afloat.is_empty() && self.floats(id);
            let bare = !afloat && !tied.is_empty() && tied.contains(id);
            if calm && !used && !near && !mounts.fresh(spot) {
                let due = aged.contains(id) || stale.contains_key(id);
                let stand = Stand {
                    room: self.shown(id).expect("a card").bounds.size,
                    scale,
                    legend,
                    glide: 1.,
                };
                let shown = self.canvas.cards.get_mut(id);
                if let Some(shown) = shown.filter(|shown| !due && shown.rests(stand)) {
                    shown.turn = turn;
                    for proof in shown.proofs_mut() {
                        proof.stand = stand;
                    }
                    let corner = seat(self.camera, card.extent, self.canvas.pixels).origin;
                    if opening || !shown.stood || !shown.draft.dry() {
                        blank.push((id.clone(), corner));
                    }
                    let deck = if afloat {
                        Deck::Floating
                    } else {
                        Deck::Resting
                    };
                    let spot = Spot {
                        id: id.clone(),
                        corner,
                        bare,
                        seat: None,
                        ghost: false,
                    };
                    plugs.extend(bare.then(|| spot.clone()));
                    layers[deck as usize].spots.push(spot);
                    continue;
                }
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
                legend,
                glide: self.glides.at(id, self.pace.time),
            };
            let shown = self.canvas.cards.remove(id);
            let shown = shown.or_else(|| self.canvas.away.take(id));
            let new = shown.is_none();
            let mut shown = shown.unwrap_or_default();
            if let Some(draft) = self.canvas.plot.left.remove(id) {
                shown.draft = draft;
            }
            shown.turn = turn;
            shown.stood |= near || ready && used;
            let used = ready && used;
            let near = near && shown.draft.ink == Ink::Dry;
            if used || near {
                touched.push(id.clone());
            }
            let hovered = shown.live.is_some() && window.shows_hover_style();
            let still = self.canvas.still || moved.is_some() || turning;
            let live =
                !still && (used || near && (rests.is_none() || hovered || self.canvas.resent));
            let jacks = match mounts.fresh(spot) {
                true => self.jacks(id, &mounts.take(id)),
                false => shown.jacks.clone(),
            };
            let held = if used { feedback.clone() } else { None };
            let changed = shown.held != held;
            shown.held = held;
            let detail = shown.same_detail(stand) && !changed;
            let first = live || turning && used || new || !detail || !shown.case.stand.fits(stand);
            let gathers = matches!(deck, Some(Deck::Above));
            let goes = first || !gathers && turns.contains(id);
            let owed = aged.remove(id) | std::mem::take(&mut shown.worn);
            if owed && !goes {
                self.canvas.aged.insert(id.clone());
            }
            let owed = owed && goes;
            let mut worn = owed || changed;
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
                true => shown.keeps(self.source(id), window),
                false => [true; 3],
            };
            let clean = clean && still && detail;
            let holds = gathers && !first && !worn && shown.stands();
            shown.worn = holds && !clean;
            let clean = clean || holds;
            shown.turn_faces(stand, detail && (!worn || digits), detail && kept && !owed);
            shown.case.turn(clean, stand);
            shown.plugs.turn(same, stand);
            shown.jacks = jacks;
            let corner = self.seat(card.extent).origin;
            if (opening || !shown.stood || !shown.draft.dry()) && moved.is_none() {
                blank.push((id.clone(), corner));
            }
            let deck = deck.unwrap_or(if afloat {
                Deck::Floating
            } else {
                Deck::Resting
            });
            let layer = &mut layers[deck as usize];
            if live {
                let spots = std::mem::take(&mut layer.spots);
                layer.cards.push(self.printed(spots, Sheets::Whole, cx));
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
            let shown = self.canvas.cards.remove(&guest.id);
            let shown = shown.or_else(|| self.canvas.away.take(&guest.id));
            let mut shown = shown.unwrap_or_default();
            shown.turn = turn;
            let stand = Stand {
                room: guest.room,
                scale,
                legend,
                glide: self.glides.at(&guest.id, self.pace.time),
            };
            shown.worn |= aged.remove(&guest.id) | stale.remove(&guest.id).is_some();
            (shown.live, shown.places) = (None, None);
            let ports = mounts.take(&guest.id);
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
        let cards = &mut self.canvas.cards;
        let left = cards.extract_if(|_, shown| shown.turn != turn);
        let mut left: Vec<_> = left.collect();
        for (id, shown) in &mut left {
            let draft = std::mem::take(&mut shown.draft);
            if draft.ink == Ink::Line {
                self.canvas.plot.left.insert(id.clone(), draft);
            }
        }
        let near = &mut self.near_popup;
        near.take_if(|near| hovers && !lives(cards, near));
        let away = &mut self.canvas.away;
        let hidden = std::mem::take(&mut self.worker.previews.hidden);
        let gone = |id: &String| {
            let guest = || {
                self.shifts
                    .fades
                    .get(id)
                    .is_some_and(|fade| fade.leaves.is_some())
                    || self
                        .shifts
                        .gathers
                        .iter()
                        .any(|gather| !gather.inward && gather.group == *id)
            };
            !self.layouts.contains_key(id) && !guest()
        };
        let worn = |id: &String| hidden.contains(id) || aged.contains(id) || stale.contains_key(id);
        away.put(left.into_iter(), gone, worn);
        self.canvas.all = false;
        let printed = !turning
            && touched
                .iter()
                .any(|id| self.canvas.cards[id].live.is_none());
        let resized = self.worker.density != scale * self.canvas.pixels;
        self.canvas.rest = Self::redraw_after(rests.filter(|_| (printed || resized) && !held), cx);
        self.canvas.touched = touched;
        let waits = !self.canvas.stale.is_empty() || !self.canvas.aged.is_empty();
        self.canvas.drawn = waits.then_some(now);
        if waits {
            cx.on_next_frame(window, |this, _, cx| this.redraw(cx));
        }
        let dry = self.plot(&blank, viewport, window, cx);
        blank.retain(|(id, _)| !self.canvas.cards[id].stood);
        let whole = blank.is_empty();
        if (self.canvas.opening || !whole) && !self.worker.placeholders() {
            let blank = blank.into_iter().map(|(id, corner)| {
                let shown = &self.canvas.cards[&id];
                let place = queue(Bounds::new(corner, shown.case.stand.size()), viewport);
                ((shown.draft.ink != Ink::Dry, place), id)
            });
            let mut blank: Vec<_> = blank.collect();
            blank.sort();
            let known = |(_, id): &((bool, u32), String)| !self.measures(id);
            let ahead = blank.iter().position(|card| !known(card));
            for (_, id) in blank.split_off(ahead.unwrap_or(blank.len())) {
                let shown = self.canvas.cards.get_mut(&id);
                shown.into_iter().for_each(|shown| shown.draft.late = true);
            }
            let ids = blank.into_iter().map(|(_, id)| id).collect();
            let rehearsed = Self::rehearsed(ids, ahead.is_none(), cx);
            layers[Deck::Resting as usize].cards.push(rehearsed);
        }
        if settled
            && whole
            && dry
            && !waits
            && self.canvas.touched.is_empty()
            && layers[Deck::Resting as usize].spots.len() == self.canvas.cards.len()
        {
            let resting = Resting {
                plan,
                viewport,
                camera: self.camera,
                pointer: self.pointer,
                setting: Setting::of(window),
                spots: std::mem::take(&mut layers[Deck::Resting as usize].spots).into(),
            };
            return self.resting(resting, cx);
        }
        let [under, resting, floating, above] = layers.map(|layer| {
            let mut cards = layer.cards;
            cards.push(self.printed(layer.spots, Sheets::Whole, cx));
            cards
        });
        Decks {
            under,
            resting,
            floating,
            above,
            plugs: self.printed(plugs, Sheets::Plugs, cx),
        }
    }

    fn plot(
        &mut self,
        rest: &[(String, Pos)],
        viewport: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let opening = self.canvas.opening && self.film.is_none();
        let mut plot = std::mem::take(&mut self.canvas.plot);
        let mut cards = std::mem::take(&mut self.canvas.cards);
        let rest: HashMap<_, _> = rest.iter().map(|(id, corner)| (id, *corner)).collect();
        let own = cards.iter_mut().filter_map(|(id, shown)| {
            let stand = shown.case.stand;
            let room = Bounds::new(*rest.get(id)?, stand.size());
            Some((
                id.as_str(),
                room,
                stand.scale,
                shown.stood,
                &mut shown.draft,
            ))
        });
        if self.plot_cards(&mut plot, opening, own.collect(), viewport, window) {
            cx.on_next_frame(window, |this, _, cx| this.redraw(cx));
        }
        plot.rest(cx);
        let dry = cards.values().all(|shown| shown.draft.dry());
        self.canvas.cards = cards;
        self.canvas.plot = plot;
        dry
    }

    fn resting(&mut self, resting: Resting, cx: &mut Context<Self>) -> Decks {
        let cards = self.printed(resting.spots.clone(), Sheets::Whole, cx);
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
        let casts = cards.filter(|(_, id)| {
            self.afloat.contains_key(*id) && self.canvas.awaits(id) && !self.shifts.holds(id)
        });
        let casts = casts.map(|(card, id)| {
            let lift = self.height_of(id);
            let nested = self.worker.snapshot.parents.contains_key(id);
            let shadows = if nested || self.dock.is_some() || self.clamps.landing.is_some() {
                let level = scale * lift * if nested { 1.55 } else { 1.1 };
                [
                    instruments::shadow(level, 3., 4., 0x0000009c),
                    instruments::shadow(level, 9., 15., 0x00000070),
                ]
            } else {
                instruments::lifted(scale, lift)
            };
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

    fn turns(&self, now: Instant, spare: Duration) -> HashSet<String> {
        let Canvas {
            cards, owed, aged, ..
        } = &self.canvas;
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
        let costs = self.canvas.stale.keys().filter_map(|id| {
            let proofs = cards.get(id)?.moving();
            Some(proofs.map(Proof::cost).sum::<Duration>())
        });
        let brief = || !self.canvas.opening && costs.sum::<Duration>() < 2 * MOST;
        if self.film.is_some() || self.worker.pace.whole && brief() {
            let stale = self.canvas.stale.keys();
            due.extend(stale.filter(|id| cards.contains_key(*id)).cloned());
            return due;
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
        let most = if self.canvas.opening {
            spare
        } else {
            MOST.max(self.canvas.purse)
        };
        let room = room.min(most);
        let mut sum = spent;
        due.extend(turns.into_iter().map_while(|turn| {
            let goes = sum < room;
            sum += turn.cost;
            goes.then_some(turn.id)
        }));
        due
    }

    fn source(&self, id: &str) -> Option<Source> {
        if let Some(group) = self.worker.snapshot.graph.group(id) {
            return Some(Source::Group(self.group_inks(group)));
        }
        let display = self.worker.previews.displays.get(id)?.clone();
        let sign = self.sign(id, &self.worker.snapshot.interfaces[id]);
        let piece = match self.layouts.get(id)?.pieces.as_slice() {
            [piece] => Some(*piece),
            _ => None,
        };
        Some(Source::Card(CardSource {
            display,
            sign,
            piece,
        }))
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
        let mut asks = serde_json::Map::new();
        for (node, card) in self.layouts.iter() {
            let mut ask = serde_json::Map::new();
            if card.own
                && let Some(spec) = self.worker.snapshot.interfaces.get(node)
                && !spec.gone.is_empty()
            {
                ask.insert("gone".into(), json!(spec.gone));
            }
            let scale = self.card_scale(node);
            if scale != 1. {
                ask.insert("scale".into(), json!(scale));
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
        } else if let Some(controls) = self.compared_controls() {
            for id in controls.keys() {
                asks.entry(id).or_insert_with(|| json!({}))["guest"] = true.into();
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
    ) -> impl DoubleEndedIterator<Item = &'a Placed> + use<'a> {
        let (camera, pixels) = (self.camera, self.canvas.pixels);
        let far = px((targets::REACH + 2.) / camera.scale());
        let near = Bounds::centered_at(camera.unproject(at), size(far * 2., far * 2.));
        let cards = plan.cards.iter();
        let cards = cards.filter(|card| card.footprint.intersects(&near));
        let cards = cards.filter(|card| self.canvas.lies(&self.order[card.card]));
        let cards: Vec<_> = cards.collect();
        let cards = cards.into_iter();
        cards.filter(move |card| covers(camera, card, at, pixels))
    }

    pub(super) fn touches(&self, card: &Placed) -> bool {
        !self.aloft() && covers(self.camera, card, self.pointer, self.canvas.pixels)
    }

    pub(in crate::editor) fn touches_others(&self) -> bool {
        if self.aloft() {
            return false;
        }
        let old = &self.canvas.touched;
        let plan = self.plan();
        let near = self.covering(&plan, self.pointer);
        let mut near = near.map(|card| &self.order[card.card]);
        near.any(|id| !old.contains(id) && self.canvas.ready(id))
            || self.used().any(|id| {
                let mut cards = plan.cards.iter().map(|card| &self.order[card.card]);
                !old.iter().any(|old| old == id) && cards.any(|card| card == id)
            })
    }

    fn rehearsed(ids: Vec<String>, whole: bool, cx: &mut Context<Self>) -> AnyElement {
        let editor = cx.weak_entity();
        let prints = canvas(
            move |_, window, cx| rehearse(&editor, ids, whole, window, cx),
            |_, (), _, _| (),
        );
        prints.absolute().size_full().into_any_element()
    }

    fn printed(
        &self,
        spots: impl AsRef<[Spot]> + 'static,
        sheets: Sheets,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (editor, covered) = (cx.weak_entity(), cx.weak_entity());
        let cursor = self.canvas.cursor.clone();
        let prints = canvas(
            move |bounds, window, cx| {
                set(&editor, spots.as_ref(), sheets, bounds.origin, window, cx)
            },
            move |_, (drawn, covers), window, cx| {
                for drawn in drawn {
                    match drawn {
                        Drawn::Pile(pile, corner, pose, fade, clip) => {
                            let clip = clip.map(|bounds| gpui::ContentMask { bounds });
                            window.with_content_mask(clip, |window| {
                                faded(fade, window, |window| pile.paint(corner, pose, window, cx));
                            });
                        }
                        Drawn::Element(mut element, clip) => {
                            let clip = clip.map(|bounds| gpui::ContentMask { bounds });
                            window.with_content_mask(clip, |window| {
                                window.with_free_size(|window| element.paint(window, cx));
                            });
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

    fn used(&self) -> impl Iterator<Item = &str> {
        let controls = &self.controls;
        let entry = controls.entry.as_ref().map(|entry| entry.target.target());
        let targets = [self.held_target(), entry, controls.learning.as_ref()];
        let targets = targets.into_iter().flatten();
        targets
            .flat_map(|target| [target.node.as_str(), self.holder(&target.node)])
            .chain(self.aimed.card())
    }

    pub(in crate::editor) fn pulse(&self) -> impl IntoElement + use<> {
        self.canvas.pulse.clone()
    }
}

fn seat(camera: Camera, face: Bounds<Pixels>, pixels: f32) -> Bounds<Pixels> {
    let corner = rounded(camera.pan, pixels) + rounded(face.origin * camera.scale(), pixels);
    Bounds::new(corner, camera.project_size(face.size))
}

fn covers(camera: Camera, card: &Placed, at: Pos, pixels: f32) -> bool {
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

pub(super) fn cropped(whole: Div, view: gpui::Size<Pixels>, room: Bounds<Pixels>) -> Div {
    let whole = place(whole, Bounds::new(-room.origin, view));
    place(div(), room).overflow_hidden().child(whole)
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
    fn a_card_that_comes_back_into_view_has_its_print_and_a_changed_one_is_printed_again() {
        let ids = ["same", "leaves changed", "changes away", "gone"].map(str::to_owned);
        let left = ids.iter().map(|id| (id.clone(), Shown::default()));
        let mut away = Away::default();
        away.put(left.into_iter(), |_| false, |id| *id == ids[1]);
        away.put([].into_iter(), |id| *id == ids[3], |id| *id == ids[2]);
        let worn = ids.map(|id| away.take(&id).map(|shown| shown.worn));
        assert_eq!(worn, [Some(false), Some(true), Some(true), None]);
        assert!(away.0.is_empty());
    }

    #[test]
    fn a_press_on_the_outermost_row_of_pixels_of_a_card_touches_it() {
        let face = Bounds::new(pos(506., 198.), size(px(400.), px(270.)));
        let card = Placed {
            card: 0,
            at: face.origin,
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
