mod board;
mod films;
mod flight;
mod packages;
mod plan;
mod search;
mod sheet;
pub(super) mod stock;

use super::{menu::Whose, stash::Thing, *};
use crate::editor::{
    catalog::Library,
    motion::{self, Glide, QUICK},
    plugs::Want,
    stash::{Card, Cast, Saved},
};
use films::{Demo, Demos, Extent, Reel, Wanted};
use flight::Flight;
use gemma::profiler;
use gpui::{
    AnyView, App, Entity, Focusable, RenderImage, ScrollHandle, StyleRefinement, Task, WeakEntity,
};
use gpui_component::input::{self, InputState};
use marks::Pose;
use palette::{
    BLUE, CHALK, CREAM, CREASE, FADED, FOCUS, INK, IVORY, MIST, ORANGE, RULE, TILE, YELLOW, tint,
};
use plan::{HEAD, Plan, Space};
use print::{Keep, Print, Setting};
use search::Search;
pub(in crate::editor) use sheet::facts;
use std::{cell::RefCell, ops::Range, path::PathBuf, sync::Arc};
use stock::{Item, Rack, Row, Shelf, Sign, Wish, kind_of};
pub(super) use stock::{OWN, Ware, shelved};
use wall::{Escape, Scroll, Way};

gpui::actions!(gemma, [Tab, ShiftTab]);
pub(super) const CANVAS_CONTEXT: &str = "GemmaCanvas";

const HOVER: Duration = Duration::from_millis(70);
const RESTED: Duration = Duration::from_millis(900);
const AT_ONCE: usize = 4;
const STANDS: usize = 160;
const OPEN: Duration = Duration::from_millis(320);
const PARKED: usize = 4;
const RESTING: usize = 32;

#[derive(Clone, PartialEq)]
enum Page {
    Cover,
    Node(String),
    Lost,
    Packages,
    Package(String),
}

#[derive(Clone, Copy, Default)]
struct Pages {
    board: f32,
    sheet: f32,
}

impl Pages {
    fn at(width: f32, open: f32, node: bool) -> Self {
        let left = width * (1. - open.clamp(0., 1.));
        if node {
            Self {
                board: left - width,
                sheet: left,
            }
        } else {
            Self {
                board: 0.,
                sheet: -left,
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum On {
    Wall,
    Hero,
    Example,
    Card,
    Sheet,
    Entry,
    Part,
}

type Spot = (On, String);
type Drawn = Rc<RefCell<HashMap<Spot, Bounds<Pixels>>>>;

struct Press {
    key: String,
    from: Bounds<Pixels>,
    at: Pos,
    click: bool,
    example: Option<Arc<Saved>>,
    drag: bool,
}

#[derive(Clone, PartialEq)]
struct Order {
    query: String,
    swap: Option<String>,
    want: Option<Want>,
    space: Space,
}

#[derive(Clone)]
struct Hold {
    key: String,
    above: f32,
    at: f32,
    ringed: bool,
}

impl Order {
    fn blank(&self) -> bool {
        self.query.trim().is_empty()
    }
}

pub(in crate::editor) struct Showroom {
    search: Entity<InputState>,
    space: Space,
    packages: Vec<(Sign, Vec<Item>)>,
    plan: Plan,
    board: board::Cache,
    rack: Rack,
    count: usize,
    misfits: bool,
    order: Option<Order>,
    channels: Vec<gemma::Channel>,
    counted: u64,
    stale: bool,
    version: usize,
    scroll: Scroll,
    hold: Option<Hold>,
    rail: ScrollHandle,
    standing: Option<String>,
    page: Page,
    ring: Option<String>,
    package_cursor: Option<String>,
    shown: Option<String>,
    told: bool,
    read: Page,
    lost: bool,
    open: Glide,
    pages: Pages,
    previous: Option<Rc<gpui::FrozenPaint>>,
    gone: Option<Rc<gpui::FrozenPaint>>,
    due: bool,
    clicked: Option<(String, Pos)>,
    before: Option<(Page, Option<Hold>)>,
    turned: Glide,
    leaf: ScrollHandle,
    travel: Scroll,
    leafed: f32,
    seen: HashMap<String, f32>,
    rows: HashMap<String, Range<f32>>,
    sound: Option<(String, bool)>,
    alarm: bool,
    kin: Option<(String, Vec<Item>)>,
    over: Option<(Spot, Instant)>,
    press: Option<Press>,
    drawn: Drawn,
    demos: Demos,
    reading: Option<Task<()>>,
    unread: bool,
    wanted: Vec<Wanted>,
    later: Vec<Wanted>,
    foreseen: Option<(Extent, usize)>,
    coming: usize,
    photos: Vec<Arc<Saved>>,
    stands: HashMap<(String, On), Entity<Stand>>,
    reels: Vec<Reel>,
    tick: Option<Task<()>>,
    flight: Option<Flight>,
    published: Option<String>,
    lead: Option<String>,
    ahead: u8,
}

impl Showroom {
    pub(in crate::editor) fn new(window: &mut Window, cx: &mut Context<Editor>) -> Self {
        let search = cx.new(|cx| line_input(window, cx));
        on_change(&search, window, cx, |this, _, cx| {
            this.restock(cx);
            cx.notify();
        });
        Self {
            search,
            space: Space::default(),
            packages: vec![],
            plan: Plan::default(),
            board: board::Cache::default(),
            rack: Rack::default(),
            count: 0,
            misfits: false,
            order: None,
            channels: vec![],
            counted: 0,
            stale: true,
            version: 1,
            scroll: Scroll::new(),
            hold: None,
            rail: ScrollHandle::new(),
            standing: None,
            page: Page::Cover,
            ring: None,
            package_cursor: None,
            shown: None,
            told: false,
            read: Page::Cover,
            lost: false,
            open: Glide::rest(0.),
            pages: Pages::default(),
            previous: None,
            gone: None,
            due: false,
            clicked: None,
            before: None,
            turned: Glide::rest(1.),
            leaf: ScrollHandle::new(),
            travel: Scroll::new(),
            leafed: 0.,
            seen: HashMap::new(),
            rows: HashMap::new(),
            sound: None,
            alarm: false,
            kin: None,
            over: None,
            press: None,
            drawn: Drawn::default(),
            demos: Demos::default(),
            reading: None,
            unread: true,
            wanted: vec![],
            later: vec![],
            foreseen: None,
            coming: 0,
            photos: vec![],
            stands: HashMap::new(),
            reels: vec![],
            tick: None,
            flight: None,
            published: None,
            lead: None,
            ahead: 0,
        }
    }

    pub(super) fn refresh_tiles(&mut self) {
        self.board.invalidate();
    }

    pub(super) fn sockets_ready(&mut self) {
        self.stale = true;
    }

    pub(in crate::editor) fn outdate(&mut self) {
        self.packages.clear();
        self.stale = true;
        self.unread = true;
    }

    pub(in crate::editor) fn restale(&mut self) {
        self.outdate();
        self.version += 1;
    }

    pub(super) const fn version(&self) -> usize {
        self.version
    }

    pub(super) fn publish(&mut self, kind: Option<String>) {
        self.published = kind;
    }

    pub(in crate::editor) fn follow(&mut self, old: &Library, new: &Library) {
        let stems = new.iter().map(|(key, node)| (&*node.stem, &**key));
        let stems: HashMap<_, _> = stems.collect();
        let follow = |key: &mut String| {
            let kind = kind_of(key);
            let now = old.get(kind).and_then(|node| stems.get(&*node.stem));
            if let Some(now) = now.filter(|now| **now != kind) {
                *key = format!("{now}{}", &key[kind.len()..]);
            }
        };
        let before = self.before.as_mut();
        let (before, held) = before.map(|(page, hold)| (page, hold.as_mut())).unzip();
        let pages = [Some(&mut self.page), Some(&mut self.read), before];
        let pages = pages.into_iter().flatten().filter_map(|page| match page {
            Page::Node(key) => Some(key),
            _ => None,
        });
        let holds = [self.hold.as_mut(), held.flatten()].into_iter().flatten();
        let swap = self.order.as_mut().and_then(|order| order.swap.as_mut());
        let spots = [self.ring.as_mut(), self.lead.as_mut(), swap];
        let tiles = self.plan.tiles.iter_mut().map(|tile| &mut tile.item.key);
        let over = self.over.as_mut().map(|((_, key), _)| key);
        let hand = [
            self.press.as_mut().map(|press| &mut press.key),
            self.clicked.as_mut().map(|(key, _)| key),
            over,
        ];
        pages
            .chain(holds.map(|hold| &mut hold.key))
            .chain(spots.into_iter().flatten())
            .chain(hand.into_iter().flatten())
            .chain(tiles)
            .for_each(follow);
    }

    fn chosen(&self) -> Option<&str> {
        match &self.page {
            Page::Node(key) if self.told => Some(key),
            Page::Node(key) => self.plan.ring(key),
            _ => None,
        }
    }

    fn settled(&self, now: Instant) -> Option<&str> {
        let key = self.chosen()?;
        let still = !self.due && !self.open.moving(now);
        let shown = if self.speaks() {
            self.read == self.page && self.open.end() == 1. && !self.turned.moving(now)
        } else {
            let picture = self.plan.tiles[self.plan.find(key)?].picture;
            let middle = HEAD + f32::from(picture.center().y) - self.scroll.end();
            let seen = (plan::SEARCH..self.space.height).contains(&middle);
            seen && self.open.end() == 0. && !self.scroll.moving(now)
        };
        (still && shown).then_some(key)
    }

    fn stands_at(&self) -> Option<usize> {
        let Page::Node(key) = &self.page else {
            return None;
        };
        let ringed = |key: &String| self.plan.find(self.plan.ring(key)?);
        ringed(key).or_else(|| ringed(self.ring.as_ref()?))
    }

    fn close_page(&mut self) {
        self.told = false;
        let ring = self
            .ring
            .clone()
            .filter(|key| self.plan.ring(key).is_some());
        self.page = ring.map_or(Page::Cover, Page::Node);
    }

    fn hold(&self) -> Option<Hold> {
        let at = self.scroll.end();
        let space = self
            .order
            .as_ref()
            .map_or(&self.space, |order| &order.space);
        let ring = self.stands_at();
        let ring = ring.filter(|ring| self.plan.reveal(*ring, at, space) == at);
        let ringed = ring.map(|ring| &self.plan.tiles[ring].item.key);
        let kept = self.hold.as_ref().filter(|hold| hold.at == at);
        if let Some(hold) = kept.filter(|hold| ringed.is_none_or(|key| hold.key == *key)) {
            return Some(hold.clone());
        }
        let first = || (at > 0.).then(|| self.plan.first_seen(at));
        let tile = self.plan.tiles.get(ring.or_else(first)?)?;
        Some(Hold {
            key: tile.item.key.clone(),
            above: f32::from(tile.picture.top()) - at,
            at,
            ringed: ring.is_some(),
        })
    }

    fn stay(&mut self, hold: Option<Hold>) {
        let at = hold.as_ref().map_or(0., |hold| hold.at);
        let found = hold.and_then(|hold| {
            let tile = self.plan.find(self.plan.ring(&hold.key)?)?;
            Some((hold, tile))
        });
        let Some((mut hold, tile)) = found else {
            self.hold = None;
            if at != self.scroll.end() {
                self.scroll.rest(at);
            }
            return;
        };
        let top = f32::from(self.plan.tiles[tile].picture.top());
        let goal = if at > 0. { top - hold.above } else { 0. };
        let mut goal = goal.clamp(0., self.most());
        if hold.ringed {
            goal = self.plan.reveal(tile, goal, &self.space);
        }
        if goal != self.scroll.end() {
            self.scroll.rest(goal);
        }
        hold.at = goal;
        self.hold = Some(hold);
    }

    fn speaks(&self) -> bool {
        match &self.page {
            Page::Node(_) => self.told,
            Page::Packages | Page::Package(_) => true,
            Page::Cover | Page::Lost => false,
        }
    }

    fn tell(&mut self, key: String) {
        self.turn_to(Page::Node(key));
        self.told = true;
    }

    fn most(&self) -> f32 {
        self.plan.most(&self.space)
    }

    fn show(&mut self, page: Page) {
        if matches!(page, Page::Cover | Page::Lost) {
            self.told = false;
        }
        if !self.told
            && let Page::Node(key) = &page
            && let Some(ring) = self.plan.ring(key)
        {
            self.ring = Some(ring.to_owned());
        }
        self.page = page;
    }

    fn turn_to(&mut self, page: Page) {
        if self.page != page {
            let stays = self.speaks() && matches!(page, Page::Package(_) | Page::Packages);
            self.show(page);
            let from = if stays { 0. } else { 1. };
            self.turned = Glide::coast(from, 1., QUICK, Instant::now());
        }
    }

    fn reveal(&mut self, key: &str, glide: bool) {
        let at = self.plan.ring(key).and_then(|key| self.plan.find(key));
        let Some(at) = at else {
            return;
        };
        let goal = self.plan.reveal(at, self.scroll.end(), &self.space);
        if glide {
            self.scroll.leap(goal, self.most(), self.space.height);
        } else {
            self.scroll.rest(goal);
        }
    }

    fn covers(&self, x: f32) -> bool {
        (0. ..self.space.width).contains(&(x - self.pages.sheet))
    }

    fn board_x(&self, pointer: Pos) -> Option<f32> {
        let x = f32::from(pointer.x);
        let free = !self.speaks() && !self.covers(x);
        free.then_some(x - self.pages.board)
    }

    fn faint(&self, now: Instant) -> bool {
        !matches!(self.read, Page::Node(_)) && self.turned.at(now) < 0.5
    }

    fn under(&self, pointer: Pos, now: Instant) -> Option<Spot> {
        if self.speaks() {
            if self.faint(now) {
                return None;
            }
            let drawn = self.drawn.borrow();
            let leaf = self.leaf.bounds();
            if self.page == Page::Packages || pointer.y < leaf.top() && sheet::stacked(&self.space)
            {
                return None;
            }
            return drawn.iter().find_map(|((on, key), bounds)| {
                if !bounds.contains(&pointer) {
                    return None;
                }
                match on {
                    On::Hero | On::Card => Some((*on, key.clone())),
                    On::Entry if leaf.contains(&pointer) => Some((On::Sheet, key.clone())),
                    _ => None,
                }
            });
        }
        let x = self.board_x(pointer)?;
        let y = f32::from(pointer.y);
        let space = &self.space;
        if y < BAR + plan::SEARCH || !self.scroll.landed(now) {
            return None;
        }
        let local = pos(x - space.left(), y - BAR - HEAD + self.scroll.at(now));
        let at = self.plan.under(local, space)?;
        Some((On::Wall, self.plan.tiles[at].item.key.clone()))
    }

    fn point(&mut self, pointer: Pos, now: Instant) -> bool {
        let spot = self.under(pointer, now);
        if self.over.as_ref().map(|(spot, _)| spot) == spot.as_ref() {
            return false;
        }
        self.over = spot.map(|spot| (spot, now));
        true
    }

    fn on_plus(&self, key: &str, at: Pos) -> bool {
        self.drawn
            .borrow()
            .get(&(On::Example, key.into()))
            .is_some_and(|bounds| bounds.contains(&at))
    }

    fn bounds_of(&self, key: &str) -> Option<Bounds<Pixels>> {
        let drawn = self.drawn.borrow();
        let places = [On::Card, On::Hero, On::Wall, On::Sheet].into_iter();
        let places = places.filter_map(|on| Some((on, *drawn.get(&(on, key.to_owned()))?)));
        let places: Vec<_> = places.collect();
        let seen = |(on, bounds): &&(On, Bounds<Pixels>)| {
            let x = f32::from(bounds.center().x);
            self.covers(x) == (*on != On::Wall) && (0. ..self.space.width).contains(&x)
        };
        if let Some((_, bounds)) = places.iter().find(seen) {
            return Some(*bounds);
        }
        let (_, mut bounds) = *places.first()?;
        let most = px(self.space.width) - bounds.size.width;
        bounds.origin.x = bounds.origin.x.min(most).max(px(0.));
        Some(bounds)
    }

    fn seen(&self, on: On, bounds: Bounds<Pixels>) -> bool {
        match on {
            On::Wall => bounds.bottom() > px(BAR + plan::SEARCH),
            On::Sheet => bounds.intersects(&self.leaf.bounds()),
            _ => true,
        }
    }

    fn marked(&self, on: On) -> HashMap<String, Range<f32>> {
        let top = f32::from(self.leaf.bounds().top()) - self.leafed;
        let drawn = self.drawn.borrow();
        let marked = drawn.iter().filter(|((spot, _), _)| *spot == on);
        let marked = marked.map(|((_, name), at)| {
            let [from, to] = [at.top(), at.bottom()].map(|at| f32::from(at) - top);
            (name.clone(), from..to)
        });
        marked.collect()
    }

    fn parts(&self) -> HashMap<String, f32> {
        let parts = self.marked(On::Part).into_iter();
        parts.map(|(name, at)| (name, at.start)).collect()
    }

    pub(super) fn rest_films(&mut self, cx: &mut App) {
        self.tick = None;
        let playing = self.reels.iter().rposition(Reel::plays_on);
        let kept = playing.map(|at| self.reels.swap_remove(at));
        self.drop_films(cx);
        self.reels.extend(kept.map(|mut reel| {
            reel.stop();
            reel
        }));
    }

    fn drop_films(&mut self, cx: &mut App) {
        self.tick = None;
        for reel in self.reels.drain(..) {
            reel.end(cx);
        }
    }

    fn play(&mut self, goal: Option<(PathBuf, Extent)>, now: Instant, cx: &mut App) {
        let goal = goal.as_ref();
        let asked =
            |reel: &Reel| goal.is_some_and(|(film, size)| *film == reel.film && *size == reel.size);
        self.reels.retain(|reel| reel.begun() || asked(reel));
        for reel in &mut self.reels {
            let on = asked(reel);
            reel.plays(on, now);
        }
        if let Some((film, size)) = goal
            && !self.reels.iter().any(|reel| asked(reel) && reel.winds())
        {
            let last = self.reels.iter().rfind(|reel| asked(reel));
            let from = last.map_or(0., Reel::reached);
            self.reels.push(Reel::new(film.clone(), *size, from));
        }
        let mut still: Vec<_> = self.reels.iter_mut().collect();
        still.retain(|reel| reel.winds() && !reel.moving(now));
        let spare = still.len().saturating_sub(PARKED);
        still.into_iter().take(spare).for_each(Reel::stop);
        let whole = |reel: &Reel| reel.shown(now).is_some_and(|(_, shown)| shown >= 1.);
        let covered = |at: usize| {
            let (under, over) = (&self.reels[at], &self.reels[at + 1..]);
            let same = |reel: &&Reel| reel.film == under.film && reel.size == under.size;
            over.iter().filter(same).any(whole)
        };
        if let Some(at) = (0..self.reels.len()).find(|at| covered(*at)) {
            self.reels.remove(at).end(cx);
        }
        let spare = self.reels.len().saturating_sub(RESTING);
        for reel in self.reels.drain(..spare) {
            reel.end(cx);
        }
    }

    fn open_at_once(&mut self) {
        self.open = Glide::rest(f32::from(self.speaks()));
        self.previous = None;
        self.due = false;
    }

    fn slide(&mut self, now: Instant, library: &mut Passage, window: &Window) -> bool {
        if !self.turned.moving(now) {
            self.previous = None;
        }
        if std::mem::take(&mut self.lost) {
            self.gone = library.take_last(window);
        }
        if self.speaks() {
            self.gone = None;
            if self.read != self.page {
                self.travel.rest(0.);
                self.drawn.borrow_mut().retain(|(on, _), _| *on == On::Wall);
                self.previous = None;
                if matches!(self.page, Page::Node(_)) && self.open.end() == 1. {
                    self.turned = Glide::coast(0., 1., OPEN, now);
                    if self.turned.moving(now) {
                        self.previous = library.take_last(window);
                    }
                    self.open = Glide::rest(1.);
                }
            }
            self.read = self.page.clone();
        } else if self.open.at(now) <= 0. {
            self.read = Page::Cover;
            self.gone = None;
        }
        self.due = self.open.reveal(self.speaks(), OPEN, now, !self.due);
        self.pages = Pages::at(
            self.space.width,
            self.open.at(now),
            matches!(self.read, Page::Node(_)),
        );
        self.due || self.open.moving(now)
    }

    fn advance(&mut self, now: Instant, library: &mut Passage, window: &Window) -> bool {
        let slides = self.slide(now, library, window);
        let (most, room) = (self.most(), self.space.height);
        self.scroll.turn(most, room, now);
        let leaf = f32::from(self.leaf.max_offset().y);
        let room = f32::from(self.leaf.bounds().size.height);
        if self.leaf.max_offset().y > px(0.) || self.travel.end() == 0. {
            self.travel.turn(leaf, room, now);
        }
        slides || self.turned.moving(now) || self.scroll.moving(now) || self.travel.moving(now)
    }
}

struct Stand {
    editor: WeakEntity<Editor>,
    kind: String,
    look: Look,
    print: Keep<Look>,
}

#[derive(Clone, PartialEq)]
struct Look {
    saved: Option<Arc<Saved>>,
    alone: bool,
    room: gpui::Size<Pixels>,
    bounds: Bounds<Pixels>,
    scale: f32,
    version: usize,
}

impl Stand {
    fn card(editor: &WeakEntity<Editor>, kind: &str, look: &Look, cx: &mut App) -> Option<Div> {
        let card = editor.update(cx, |editor, cx| {
            editor.at_scale(look.scale, |editor| {
                editor.held_card(kind, look.saved.as_deref(), look.alone, Guise::Stocked, cx)
            })
        });
        Some(cards::place(card.ok().flatten()?, look.bounds))
    }
}

impl Render for Stand {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let whole = div().size_full();
        let (editor, kind) = (&self.editor, &self.kind);
        let setting = Rc::new(Setting::of(window));
        let print = self
            .print
            .get(self.look.clone(), &setting, window, |look, window| {
                let _span = profiler::node_span("library: print", kind);
                Print::new(look.room, 1., window, cx, |cx| {
                    Self::card(editor, kind, look, cx)
                })
            });
        match print {
            Some(print) => whole.child(print.show(Pose::STILL)),
            None => {
                let card = Self::card(editor, kind, &self.look, cx);
                whole.children(card.map(|card| free(card).size_full()))
            }
        }
    }
}

fn filled(picture: &Arc<RenderImage>) -> Div {
    let picture = image(picture).size_full().rounded(px(SHEET_RADIUS));
    div().absolute().inset_0().child(picture)
}

fn nothing(query: &str, misfits: bool, near: &[Item]) -> Sign {
    let query = query.trim();
    let names = near.iter().map(|item| item.name.clone());
    let matches = if near.len() == 1 { "matches" } else { "match" };
    let about = match gemma::words::all(names.collect::<Vec<_>>(), 3) {
        Some(names) if misfits => {
            format!("{names} {matches} what you typed, but not the cable.")
        }
        _ => "Try a word for what it should do, like glow or random.".into(),
    };
    let name = if misfits {
        format!("No “{query}” fits here")
    } else {
        format!("No node for “{query}”")
    };
    Sign {
        package: stock::NONE.into(),
        name,
        about,
        twin: false,
    }
}

impl Editor {
    pub(super) fn at_scale<T>(&mut self, scale: f32, draw: impl FnOnce(&mut Self) -> T) -> T {
        let (camera, pointer) = (self.camera, self.pointer);
        self.camera = Camera {
            pan: Pos::default(),
            log_zoom: scale.log2(),
        };
        self.pointer = self.camera.project(camera.unproject(pointer));
        let part = draw(self);
        (self.camera, self.pointer) = (camera, pointer);
        part
    }

    fn swap_kind(&self) -> Option<&str> {
        let Picker::Swap(id) = self.picker.as_ref()? else {
            return None;
        };
        self.node_kind(id)
    }

    pub(super) fn focus_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.picker.is_none() {
            self.focus.focus(window, cx);
        } else {
            self.showroom.search.update(cx, |input, cx| {
                input.set_value("", window, cx);
                input.focus(window, cx);
            });
        }
    }

    pub(super) fn focus_search(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.showroom.search.focus_handle(cx), cx);
    }

    fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_picker(window, cx);
        cx.notify();
    }

    pub(super) fn shut_library(&mut self, window: &mut Window, cx: &mut App) {
        self.leave_picker();
        self.focus.focus(window, cx);
    }

    fn show_library(&mut self, picker: Picker, window: &mut Window, cx: &mut Context<Self>) {
        self.picker = Some(picker);
        let room = &mut self.showroom;
        room.show(Page::Cover);
        room.read = Page::Cover;
        room.open_at_once();
        room.clicked = None;
        room.before = None;
        room.order = None;
        room.press = None;
        room.over = None;
        room.ring = None;
        room.shown = None;
        room.travel.rest(0.);
        self.rescan_stash(cx);
        self.focus_picker(window, cx);
        self.restock(cx);
        self.showroom.open_at_once();
        cx.notify();
    }

    pub(in crate::editor) fn offer_seats(
        &mut self,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_library(Picker::Add { aim: Some(at) }, window, cx);
    }

    fn drop_aim(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Picker::Swap(_)) = self.picker {
            self.picker = Some(Picker::Add { aim: None });
        } else {
            self.cancel_wire();
        }
        self.showroom.show(Page::Cover);
        self.focus_search(window, cx);
        self.restock(cx);
        cx.notify();
    }

    fn aim_words(&self) -> Option<String> {
        if let Some(kind) = self.swap_kind() {
            let kind = self.worker.library.get(kind)?;
            return Some(format!("Replace {}", kind.metadata.name));
        }
        self.laid?;
        let wire = self.wire_source.as_ref()?;
        let name = |end: &Endpoint| self.worker.thing(&end.node);
        let from = name(wire.anchor())?;
        Some(match wire {
            WireSource::Insert(wire) => format!("Between {from} and {}", name(&wire.to)?),
            _ if wire.from_input() => format!("Before {from}"),
            _ => format!("After {from}"),
        })
    }

    pub(super) fn rack(&self) -> Rack {
        let kinds = self.kinds();
        let mut rack = Rack::default();
        let swaps = matches!(self.picker, Some(Picker::Swap(_)));
        let fits = |saved: &&Arc<Saved>| !(swaps && saved.is_group());
        for saved in self.all_saved().iter().filter(fits) {
            let ware = Ware {
                saved: saved.clone(),
                trouble: kinds.trouble(saved),
                broken: saved.stems().find_map(|stem| {
                    let key = kinds.key(stem)?;
                    self.fault_of(self.worker.library.get(key)?)
                }),
                ends: self.ends(saved),
            };
            if self.laid.is_some() && self.wire_source.is_some() && ware.ends.is_none() {
                continue;
            }
            match kinds.home(saved) {
                _ if saved.is_group() => rack.groups.push(ware),
                Some(key) => {
                    let key = kinds.tile(key).to_owned();
                    rack.kinds.entry(key).or_default().push(ware);
                }
                None => rack.lost.push(ware),
            }
        }
        if let Some(key) = self.receiver() {
            let tuned = self.receivers().into_iter().map(|saved| Ware {
                saved,
                trouble: None,
                broken: None,
                ends: None,
            });
            rack.kinds.entry(key.to_owned()).or_default().extend(tuned);
        }
        rack
    }

    fn chosen_state(&self, asked: &Search, kind: &str) -> Option<(String, Arc<Saved>)> {
        let node = self.worker.library.get(kind)?;
        let swap = match &self.picker {
            Some(Picker::Swap(id)) => self.worker.snapshot.node(id),
            _ => None,
        };
        let own = swap.filter(|own| self.kinds().tile(&own.kind) == kind);
        let mut config = asked.chosen(&node.metadata.name, &node.metadata.choices);
        config.retain(|key, value| {
            let own = own.and_then(|own| own.saved(key));
            own.or_else(|| node.metadata.config.get(key)) != Some(value)
        });
        let state = (!config.is_empty()).then(|| Saved::standing(node, config));
        Some((kind.to_owned(), Arc::new(state?)))
    }

    fn restock(&mut self, cx: &App) {
        if self.picker.is_none() {
            return;
        }
        let order = Order {
            query: self.showroom.search.read(cx).value().to_string(),
            swap: self.swap_kind().map(str::to_owned),
            want: self.wanted().filter(|_| self.laid.is_some()),
            space: self.showroom.space,
        };
        let stale = self.showroom.stale;
        let same = !stale && self.showroom.order.as_ref() == Some(&order);
        let edits = self.worker.snapshot.edits();
        if same && self.showroom.counted == edits {
            return;
        }
        self.showroom.counted = edits;
        let channels: Vec<_> = self.worker.snapshot.channels().collect();
        if same && self.showroom.channels == channels {
            return;
        }
        let reusable = !stale
            && self.showroom.channels == channels
            && self
                .showroom
                .order
                .as_ref()
                .is_some_and(|last| last.want == order.want && last.swap == order.swap);
        self.showroom.channels = channels;
        let mut rack = if reusable {
            std::mem::take(&mut self.showroom.rack)
        } else {
            self.rack()
        };
        let library = &self.worker.library;
        let labels = &self.worker.snapshot.project.labels;
        let wish = match &order.want {
            Some(want) => Wish::Seat(want),
            None => Wish::Any,
        };
        let found = stock::stock(library, labels, &rack, wish, &order.query);
        if self.showroom.packages.is_empty() || !reusable {
            self.showroom.packages = if order.blank() && matches!(wish, Wish::Any) {
                found.packages()
            } else {
                stock::stock(library, labels, &rack, Wish::Any, "").packages()
            };
        }
        let asked = Search::new(&order.query);
        let hits = found.shelves.iter().flat_map(|shelf| &shelf.rows);
        let hits = hits.flat_map(|row| &row.items);
        let hits = hits.filter(|item| item.ware.is_none());
        let chosen = hits.filter_map(|item| self.chosen_state(&asked, &item.kind));
        rack.chosen = chosen.collect();
        let misfits = !found.fits;
        let lost = misfits || !found.sure;
        let mut shelves = found.shelves;
        let more = |name: String, items: Vec<Item>| Shelf {
            sign: None,
            rows: vec![Row {
                name: Some(name),
                items,
            }],
        };
        let columns = order.space.wall_grid().columns;
        if lost {
            let near = shelves.into_iter().flat_map(|shelf| shelf.rows);
            let near: Vec<_> = near.flat_map(|row| row.items).take(2 * columns).collect();
            let name = if misfits {
                "Without this cable"
            } else {
                "Closest"
            };
            let sign = Shelf {
                sign: Some(nothing(&order.query, misfits, &near)),
                rows: vec![],
            };
            shelves = vec![sign];
            if !near.is_empty() {
                shelves.push(more(name.into(), near));
            }
        } else if !order.blank() {
            let hits = || shelves.iter().flat_map(|shelf| &shelf.rows);
            let hits = || hits().flat_map(|row| &row.items);
            let best = hits().next().filter(|item| !item.kind.is_empty());
            if let Some(best) = best.filter(|_| hits().count() <= 2 * columns) {
                let kin = stock::kin(library, labels, wish, &best.kind).into_iter();
                let kin = kin.filter(|item| hits().all(|hit| hit.key != item.key));
                let kin: Vec<_> = kin.take(2 * columns).collect();
                let name = library.get(&best.kind);
                let name = name.map_or(&best.name, |node| &node.metadata.name);
                let name = format!("Close to {name}");
                if !kin.is_empty() {
                    shelves.push(more(name, kin));
                }
            }
        }
        let kinds = self.kinds();
        let tile = |key: &String| kinds.tile(key).to_owned();
        let swap = order.swap.as_ref().map(tile);
        let published = self.showroom.published.as_ref().map(tile);
        let count = stock::fitting(library, wish);
        let plan = Plan::new(shelves, &order.space);
        let known = |key: &str| rack.find(key, library).is_some();
        let kept = self.showroom.chosen().is_none_or(known);
        let hold = self.showroom.hold();
        let first = plan.tiles.first().map(|tile| tile.item.key.clone());
        let room = &mut self.showroom;
        let former = room.plan.tiles.first().map(|tile| &*tile.item.key);
        let led = former.is_some() && former == room.chosen();
        let last = room.order.replace(order.clone());
        room.rack = rack;
        room.count = count;
        room.misfits = misfits;
        room.stale = false;
        room.kin = None;
        room.plan = plan;
        room.board = board::Cache::default();
        if !kept {
            room.lost = room.told;
            room.show(Page::Cover);
        }
        let asked = last.as_ref().is_some_and(|last| !last.blank());
        let same = (last.as_ref()).is_some_and(|last| last.query == order.query);
        if let Some(new) = published {
            room.published = None;
            room.show(Page::Node(new.clone()));
            room.reveal(&new, false);
        } else if let Some(lead) = room.lead.take() {
            room.tell(lead.clone());
            room.reveal(&lead, false);
            room.ahead = 2;
        } else if !order.blank() {
            if !asked {
                room.before = Some((room.page.clone(), hold.clone()));
            }
            if !same || !kept || !lost && room.page == Page::Lost {
                room.told = false;
                room.scroll.rest(0.);
                room.show(match first.filter(|_| !lost) {
                    Some(first) => Page::Node(first),
                    None => Page::Lost,
                });
            } else {
                room.stay(hold);
            }
        } else if asked {
            let before = room.before.take();
            let (page, hold) = before.unwrap_or((Page::Cover, None));
            room.stay(hold);
            room.told = false;
            room.show(match page {
                Page::Node(key) => Page::Node(key),
                _ => Page::Cover,
            });
        } else if order.want.is_some() && last.as_ref().is_none_or(|last| last.want != order.want) {
            room.scroll.rest(0.);
            room.show(first.map_or(Page::Cover, Page::Node));
        } else if let Some(swap) = swap
            && last.as_ref().is_none_or(|last| last.swap != order.swap)
        {
            room.show(Page::Node(swap.clone()));
            room.reveal(&swap, false);
        } else {
            room.stay(hold);
            if led && let Some(first) = first {
                room.show(Page::Node(first));
            }
        }
    }

    pub(super) fn show_published(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.picker.is_none() {
            return;
        }
        let Some(new) = self.showroom.published.take() else {
            return;
        };
        self.restock(cx);
        let kinds = self.kinds();
        let shown = self.showroom.chosen().map(kind_of);
        if shown.map(|shown| kinds.tile(shown)) == Some(kinds.tile(&new)) {
            return;
        }
        self.showroom.published = Some(new);
        self.showroom.stale = true;
        if !self.showroom.search.read(cx).value().is_empty() {
            self.focus_picker(window, cx);
        }
    }

    pub(super) fn advance_library(
        &mut self,
        view: gpui::Size<Pixels>,
        now: Instant,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.showroom.space = Space::new(view, window.scale_factor());
        self.read_demos(cx);
        self.restock(cx);
        let moving = self
            .showroom
            .advance(now, &mut self.passages.library, window);
        if self.advance_flight(window) || moving {
            cx.on_next_frame(window, |this, _, cx| this.redraw(cx));
        }
    }

    fn read_demos(&mut self, cx: &mut Context<Self>) {
        let room = &mut self.showroom;
        if !room.unread || room.reading.is_some() || self.worker.library.is_empty() {
            return;
        }
        room.unread = false;
        let saved = self.all_saved().to_vec();
        let project = self.worker.snapshot.project.clone();
        let library = self.worker.library.clone();
        let found = cx.background_spawn(async move { Demos::read(&project, &library, &saved) });
        self.showroom.reading = Some(cx.spawn(async move |this, cx| {
            let found = found.await;
            let _ = this.update(cx, |this, cx| {
                this.showroom.demos = found;
                this.showroom.board = board::Cache::default();
                this.showroom.reading = None;
                this.showroom.foreseen = None;
                this.redraw(cx);
            });
            cx.background_executor().timer(RESTED).await;
            let _ = this.update(cx, |this, cx| {
                this.foresee_stills();
                this.fetch_stills(cx);
            });
        }));
    }

    fn still(&mut self, demo: &Demo, size: gpui::Size<Pixels>) -> Option<Arc<RenderImage>> {
        let pixels = self.showroom.space.still_pixels();
        let wanted = (demo.still.clone(), films::extent(size, pixels));
        let still = films::still(&wanted, Instant::now());
        self.showroom.wanted.push(wanted);
        still
    }

    fn foresee_stills(&mut self) {
        let room = &mut self.showroom;
        let (size, pixels) = (room.space.wall_grid().picture, room.space.still_pixels());
        let extent = films::extent(size, pixels);
        if room.reading.is_some() || room.foreseen == Some((extent, room.version)) {
            return;
        }
        room.foreseen = Some((extent, room.version));
        let library = self.worker.library.values().filter(|node| node.listed);
        let demos = library.filter_map(|node| room.demos.of(&node.stem));
        let wanted = demos.map(|demo| (demo.still.clone(), extent));
        room.later = wanted.take(films::spare(extent)).collect();
    }

    fn fetch_stills(&mut self, cx: &mut Context<Self>) {
        let room = &mut self.showroom;
        while room.coming < AT_ONCE {
            let next = |wanted: &mut Vec<Wanted>| {
                let at = wanted.iter().position(films::claim);
                let mut passed = wanted.drain(..at.map_or(wanted.len(), |at| at + 1));
                at.and_then(|_| passed.next_back())
            };
            let Some(wanted) = next(&mut room.wanted)
                .or_else(|| next(&mut room.board.pending))
                .or_else(|| next(&mut room.later))
            else {
                return;
            };
            room.coming += 1;
            let file = wanted.clone();
            let made = cx.background_spawn(async move { films::develop(&file) });
            cx.spawn(async move |this, cx| {
                let made = made.await;
                cx.update(|cx| films::keep(wanted.clone(), made, cx));
                let _ = this.update(cx, |this, cx| {
                    this.showroom.coming -= 1;
                    let visible = this.showroom.board.developed(&wanted);
                    this.fetch_stills(cx);
                    if this.picker.is_some()
                        && (visible || this.showroom.open.at(Instant::now()) > 0.)
                    {
                        this.redraw(cx);
                    }
                });
            })
            .detach();
        }
    }

    fn stand(
        &mut self,
        (on, item): (On, &Item),
        room: gpui::Size<Pixels>,
        pad: f32,
        cx: &mut Context<Self>,
    ) -> Option<(Div, Bounds<Pixels>)> {
        let kind = item.kind.as_str();
        let saved = self.showroom.rack.state(item);
        let saved = saved.filter(|saved| self.cast(saved).is_some()).cloned();
        let alone = on != On::Card || matches!(self.picker, Some(Picker::Swap(_)));
        let layout = self.held_layout(kind, saved.as_deref(), alone)?;
        let whole = Bounds::new(Pos::default(), room);
        let (bounds, scale) = if on == On::Card {
            plan::inside(
                whole,
                layout.bounds.size,
                pad,
                self.showroom.space.preview_scale(),
            )
        } else {
            plan::from_top(whole, layout.bounds.size, pad)
        };
        let look = Look {
            saved,
            alone,
            room,
            bounds,
            scale,
            version: self.showroom.version,
        };
        let stands = &mut self.showroom.stands;
        if stands.len() > STANDS {
            stands.clear();
        }
        let spot = (kind.to_owned(), on);
        let known = stands.get(&spot);
        let known = known.filter(|stand| stand.read(cx).look == look).cloned();
        let stand = known.unwrap_or_else(|| {
            let editor = cx.weak_entity();
            let new = cx.new(|_| Stand {
                editor,
                kind: kind.to_owned(),
                look,
                print: Keep::default(),
            });
            stands.insert(spot, new.clone());
            new
        });
        let view = AnyView::from(stand.clone());
        let view = view.cached(StyleRefinement::default().size_full());
        Some((div().absolute().inset_0().child(view), bounds))
    }

    fn demo_picture(
        &mut self,
        spot: &Spot,
        item: &Item,
        size: gpui::Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> Div {
        let now = Instant::now();
        let (on, _) = spot;
        if let Some(chosen) = self.showroom.rack.chosen.get(&item.kind).cloned() {
            self.ask_cast(&chosen, cx);
        }
        let whole = div().relative().w(size.width).h(size.height);
        let whole = whole.flex_none().overflow_hidden();
        let Some(demo) = self.demo_of(item).cloned() else {
            let Some(ware) = &item.ware else {
                let pad = f32::from(size.width) * 0.06;
                let card = self.stand((*on, item), size, pad, cx).map(|(card, _)| card);
                return whole.child(paper::scrap()).children(card);
            };
            if let Some(sign) = self.channel_sign(&ware.saved) {
                let extent = size.map(|v| v * 0.84);
                let tall = extent.width * 0.24;
                let sign = sign.draw(f32::from(tall) / 34.).w(extent.width).h(tall);
                let whole = whole.flex().items_center().justify_center();
                return whole.bg(rgb(TILE)).child(sign);
            }
            self.showroom.photos.push(ware.saved.clone());
            return self.photo(&ware.saved, size).relative();
        };
        let whole = whole.bg(rgb(TILE));
        let extent = self.reel_size(size, &demo);
        let ours =
            |film: &PathBuf, size: Extent| Some(film) == demo.film.as_ref() && size == extent;
        let reels = self.showroom.reels.iter();
        let reels = reels.filter(|reel| ours(&reel.film, reel.size));
        let layers = reels.filter_map(|reel| reel.shown(now));
        let layers = layers.map(|(frame, shown)| filled(frame).opacity(shown));
        let layers: Vec<_> = layers.collect();
        let still = self.still(&demo, size);
        whole.children(still.as_ref().map(filled)).children(layers)
    }

    fn example_of(&self, item: &Item) -> Option<&Arc<Saved>> {
        if !matches!(self.picker, Some(Picker::Add { .. }))
            || self.laid.is_some()
            || self.placement_issue(item).is_some()
        {
            return None;
        }
        self.demo_of(item)?.example.as_ref()
    }

    fn demo_of(&self, item: &Item) -> Option<&Demo> {
        let Showroom { demos, rack, .. } = &self.showroom;
        match &item.ware {
            Some(ware) => demos.of_saved(&ware.saved.path),
            None if (rack.state(item)).is_some_and(|state| self.cast(state).is_some()) => None,
            None => demos.of(&self.worker.library.get(&item.kind)?.stem),
        }
    }

    fn reel_size(&self, size: gpui::Size<Pixels>, demo: &Demo) -> Extent {
        let (width, height) = films::extent(size, self.showroom.space.pixels);
        let share = (demo.size.0 as f32 / width as f32).min(1.);
        let even = |v: u32| ((v as f32 * share / 2.).round() as u32).max(1) * 2;
        (even(width), even(height))
    }

    fn play_demo(&mut self, now: Instant, window: &mut Window, cx: &mut Context<Self>) {
        let covered = self.authoring.editing() || self.raised(cx) >= 1.;
        let live = self.picker.is_some() && motion::enabled() && !covered;
        let room = &self.showroom;
        let still = !room.scroll.moving(now)
            && !room.travel.moving(now)
            && !room.open.moving(now)
            && !room.due
            && room.press.is_none();
        let film = |item: &Item, size: gpui::Size<Pixels>| {
            let demo = self.demo_of(item)?;
            Some((demo.film.clone()?, self.reel_size(size, demo)))
        };
        let over = room
            .over
            .as_ref()
            .filter(|((on, _), _)| matches!(on, On::Wall | On::Sheet));
        let find = |key: &str| room.rack.find(key, &self.worker.library);
        let pointed = over.and_then(|(spot, _)| {
            let bounds = room.drawn.borrow().get(spot).copied();
            let bounds = bounds.filter(|bounds| room.seen(spot.0, *bounds))?;
            film(&find(&spot.1)?, bounds.size)
        });
        let due = over.map_or(Duration::ZERO, |(_, since)| {
            (*since + HOVER).saturating_duration_since(now)
        });
        let hero = || {
            let key = room.chosen().filter(|_| room.speaks())?;
            let size = room.drawn.borrow().get(&(On::Hero, key.into()))?.size;
            film(&find(key)?, size)
        };
        let ready = still && due.is_zero();
        let waits = pointed.is_some() && !ready;
        let goal = if waits { None } else { pointed.or_else(hero) };
        let room = &mut self.showroom;
        room.play(goal.filter(|_| live), now, cx);
        for reel in &mut room.reels {
            reel.turn(now, window, cx);
        }
        let next = room.reels.iter().filter_map(|reel| reel.wait(now));
        let next = next.chain((waits && still).then_some(due)).min();
        room.tick = next.filter(|_| live).map(|next| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(next).await;
                let _ = this.update(cx, |this, cx| this.redraw(cx));
            })
        });
    }

    pub(in crate::editor) fn library_margin(&self) -> Pos {
        let space = &self.showroom.space;
        pos(space.left() + space.search_width() / 2., BAR + plan::TOP)
    }

    pub(in crate::editor) fn scroll_to_tile(&self, kind: &str) -> Option<(Pos, f32)> {
        let room = &self.showroom;
        let at = room.plan.find(self.kinds().tile(kind))?;
        let goal = room.plan.reveal(at, room.scroll.end(), &room.space);
        let middle = pos(
            room.space.left() + room.space.room() / 2.,
            BAR + room.space.height / 2.,
        );
        Some((middle, room.scroll.lines_to(goal)))
    }

    pub(in crate::editor) fn tile_waits(&self, kind: &str, at: Pos) -> bool {
        let clicked = self.showroom.clicked.as_ref();
        clicked.is_some_and(|(key, spot)| {
            key == self.kinds().tile(kind) && !placement::dragged(at - *spot)
        })
    }

    pub(in crate::editor) fn tile_seat(&self, kind: &str) -> Option<Pos> {
        let room = &self.showroom;
        let at = room.plan.find(self.kinds().tile(kind))?;
        let now = Instant::now();
        if room.scroll.moving(now) {
            return None;
        }
        let corner = pos(
            room.space.left() + room.pages.board,
            BAR + HEAD - room.scroll.at(now),
        );
        Some(corner + room.plan.tiles[at].picture.center())
    }

    pub(super) fn library_travel(&self, now: Instant) -> f32 {
        if motion::enabled() {
            self.passages.library.at(now)
        } else {
            f32::from(self.picker.is_some())
        }
    }

    pub(super) fn library_shortcuts(surface: Div, cx: &Context<Self>) -> Div {
        surface
            .key_context(CANVAS_CONTEXT)
            .on_action(cx.listener(|this, _: &Tab, window, cx| this.tab_key("tab", window, cx)))
            .on_action(cx.listener(|this, _: &ShiftTab, window, cx| {
                this.tab_key("shift-tab", window, cx);
            }))
    }

    fn tab_key(&mut self, key: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let stroke = gpui::Keystroke::parse(key).expect("a key");
        self.held_key.press(&stroke, false, Instant::now());
        if !self.next_answer(stroke.modifiers.shift, cx) {
            self.canvas_key(&stroke, window, cx);
        }
        cx.notify();
    }

    pub(super) fn toggle_library(
        &mut self,
        swap: bool,
        aim: Option<Pos>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let bar = self.file_bar.read(cx);
        if bar.filing() {
            self.file_bar
                .update(cx, |bar, cx| bar.shut_browser(window, cx));
            return;
        }
        self.drop_all();
        if self.picker.take().is_some() {
            return self.focus_picker(window, cx);
        }
        let mut nodes = self.selected.iter();
        let node = match (nodes.next(), nodes.next()) {
            (Some(id), None) => self.node_kind(id).map(|_| id.clone()),
            _ => None,
        };
        let picker = match node.filter(|_| swap) {
            Some(id) => Picker::Swap(id),
            None if swap && !self.selected.is_empty() => {
                let error = "Select a single node to replace it.";
                return self.refuse_at(aim.or(self.place), error);
            }
            None => Picker::Add { aim },
        };
        self.show_library(picker, window, cx);
    }

    pub(super) fn browse_variants(
        &mut self,
        kind: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let kind = self.kinds().tile(&kind).to_owned();
        self.showroom.lead = Some(kind);
        self.showroom.outdate();
        if self.picker.is_none() {
            self.drop_all();
            let aim = Some(self.pointer);
            self.show_library(Picker::Add { aim }, window, cx);
        } else {
            self.focus_picker(window, cx);
        }
    }

    pub(in crate::editor::view) fn open_packages(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.picker.is_none() {
            let aim = Some(self.pointer);
            self.show_library(Picker::Add { aim }, window, cx);
        }
        self.show_package(None, cx);
        if self.library_travel(Instant::now()) <= 0. {
            self.showroom.open_at_once();
        }
    }

    pub(super) fn page_back(&mut self) -> bool {
        if self.authoring.drop_report() {
            return true;
        }
        if !self.showroom.speaks() {
            return false;
        }
        match self.showroom.page {
            Page::Package(_) => {
                self.showroom.package_cursor = None;
                self.showroom.turn_to(Page::Packages);
            }
            Page::Packages => self.showroom.show(Page::Cover),
            _ => self.showroom.close_page(),
        }
        true
    }

    fn leave_page(&mut self, _: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        if !self.page_back() {
            self.shut_library(window, cx);
        }
        self.redraw(cx);
    }

    pub(super) fn library_key(
        &mut self,
        stroke: &gpui::Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.restock(cx);
        let item = self
            .chosen_item()
            .filter(|item| self.stands_shown(&item.key));
        match keys::library(stroke) {
            Some(keys::Library::About) => {
                if let Some(item) = item {
                    self.showroom.tell(item.key);
                }
                return true;
            }
            Some(keys::Library::Code) => {
                if let Some(item) = item.filter(|item| !item.kind.is_empty()) {
                    self.edit_node(&item.kind, None, window, cx);
                }
                return true;
            }
            None => {}
        }
        if keys::things(stroke) == Some(keys::Things::Rename) {
            if let Some((thing, at)) = self.chosen_own() {
                self.rename_thing(thing, at, window, cx);
            }
            return true;
        }
        match stroke.key.as_str() {
            "escape" => match Escape::of(&self.showroom.search, self.held_key.repeats, cx) {
                Escape::Stay => {}
                _ if self.page_back() => self.redraw(cx),
                Escape::Clear => self.clear_search(window, cx),
                Escape::Close => self.shut_library(window, cx),
            },
            "enter" | "return" if self.showroom.page == Page::Packages => {
                if let Some(name) = self.showroom.package_cursor.clone() {
                    self.show_package(Some(name), cx);
                }
            }
            "enter" | "return" => {
                if let Some(item) = item {
                    self.place_node(&item.key, window, cx);
                }
            }
            _ => return false,
        }
        true
    }

    fn item(&self, key: &str) -> Option<Item> {
        self.showroom.rack.find(key, &self.worker.library)
    }

    pub(in crate::editor) fn placed_state(&self, key: &str) -> Option<Arc<Saved>> {
        self.picker.as_ref()?;
        self.showroom.rack.state(&self.item(key)?).cloned()
    }

    fn chosen_item(&self) -> Option<Item> {
        self.item(self.showroom.chosen()?)
    }

    fn stands_shown(&self, key: &str) -> bool {
        self.showroom.shown.as_deref() == Some(key)
    }

    fn thing(item: &Item) -> Thing {
        match &item.ware {
            Some(ware) => Thing::Saved(ware.saved.clone()),
            None => Thing::Node(item.kind.clone()),
        }
    }

    fn chosen_own(&self) -> Option<(Thing, Pos)> {
        let item = self
            .chosen_item()
            .filter(|item| self.stands_shown(&item.key))?;
        let thing = Some(Self::thing(&item)).filter(|thing| self.owns_thing(thing))?;
        let bounds = self.showroom.bounds_of(&item.key);
        let at = bounds.map_or(self.pointer, |bounds| bounds.bottom_left() + pos(8., 4.));
        Some((thing, at))
    }

    fn placement_issue(&self, item: &Item) -> Option<&'static str> {
        if item
            .ware
            .as_ref()
            .is_some_and(|ware| ware.trouble.is_some())
        {
            Some("It cannot be placed here.")
        } else if self.is_itself(item) && self.showroom.rack.state(item).is_none() {
            Some("Choose what replaces it.")
        } else {
            None
        }
    }

    pub(super) fn place_node(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.place(key, None, window, cx);
    }

    fn place(
        &mut self,
        key: &str,
        press: Option<Press>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = self.item(key) else {
            return;
        };
        if self.placement_issue(&item).is_some() {
            return;
        }
        let example = press.as_ref().and_then(|press| press.example.clone());
        let kind = if example.is_some() {
            ""
        } else {
            item.kind.as_str()
        };
        let saved = example.or_else(|| self.showroom.rack.state(&item).cloned());
        let same = self.is_itself(&item);
        self.focus.focus(window, cx);
        if let Some(saved) = &saved {
            self.ask_cast(saved, cx);
        }
        let view = window.viewport_size();
        let from = press.as_ref().map(|press| press.from);
        let from = from.or_else(|| self.showroom.bounds_of(key));
        match self.picker.take() {
            Some(Picker::Add { aim }) => {
                let aim = self.aim_new(kind, saved.as_deref(), aim, view);
                let initial = self.block_position(saved.as_deref(), kind, aim, view);
                if let Some(press) = press.filter(|press| press.drag) {
                    self.drag = Some(Drag::Create {
                        kind: kind.into(),
                        saved: saved.clone(),
                        initial,
                        press: press.at,
                    });
                    self.take_out((kind, saved), false, from, None);
                } else {
                    self.take_out((kind, saved.clone()), false, from, Some(initial));
                    self.reveal_new(kind, saved.as_deref(), initial, view);
                    self.add_node(kind.into(), saved, initial);
                }
            }
            Some(Picker::Swap(id)) => {
                let goal = self.positions.get(&id).copied();
                let goal = goal.filter(|_| press.is_none());
                self.take_out((kind, saved.clone()), true, from, goal);
                let swap = Swap {
                    id,
                    kind: kind.into(),
                    saved,
                    same,
                };
                match press {
                    Some(press) => self.drag = Some(Drag::Swap(Box::new(swap), press.at)),
                    None => self.replace(swap, view),
                }
            }
            None => {}
        }
        cx.notify();
    }

    pub(in crate::editor) fn replace(&mut self, swap: Swap, view: gpui::Size<Pixels>) {
        let Swap {
            id,
            kind,
            saved,
            same,
        } = swap;
        let Some(position) = self.positions.get(&id).copied() else {
            return;
        };
        self.reveal_new(&kind, saved.as_deref(), position, view);
        self.worker.queue(match saved {
            Some(saved) if same => Edit::Set {
                id,
                values: saved.edits(),
                scrub: None,
            },
            Some(saved) => {
                let goal = Goal::Swap(id, position);
                Edit::Fit(Box::new(Fit { saved, goal }))
            }
            None => Edit::Swap(id, kind, position),
        });
    }

    fn is_itself(&self, item: &Item) -> bool {
        let swap = self.swap_kind();
        item.ware.is_none() && swap.map(|kind| self.kinds().tile(kind)) == Some(&*item.kind)
    }

    pub(in crate::editor) fn block_position(
        &self,
        saved: Option<&Saved>,
        kind: &str,
        aim: Pos,
        view: gpui::Size<Pixels>,
    ) -> Pos {
        if saved.is_none() {
            return self.initial_position(kind, aim, view);
        }
        self.block_near(self.block_of(kind, saved), aim, view)
    }

    pub(in crate::editor) fn block_of(&self, kind: &str, saved: Option<&Saved>) -> Bounds<Pixels> {
        let Some(saved) = saved else {
            return self.shape_of(kind, None).1;
        };
        let kinds = self.kinds();
        let extent = |card: &Card| {
            let own = card.kind.as_deref().and_then(|stem| kinds.key(stem));
            self.shape_of(own.unwrap_or_default(), None).1 + card.offset
        };
        let cast = self.cast(saved).and_then(Cast::block);
        let block = cast.or_else(|| {
            let cards = saved.cards.iter().map(extent);
            cards.reduce(|a, b| a.union(&b))
        });
        block.unwrap_or_else(|| self.shape_of(kind, None).1)
    }

    pub(super) fn photo_room(&self) -> Extent {
        let room = &self.showroom;
        let (space, pixels) = (&room.space, room.space.pixels.max(1.));
        let large = room.chosen().is_some_and(|key| key.contains('\n')) && room.speaks();
        let extent = if large && self.picker.is_some() {
            sheet::hero(space)
        } else {
            let width = f32::from(space.wall_grid().picture.width).max(150.);
            size(px(width), px(width * 2. / 3.))
        };
        films::extent(extent, pixels)
    }

    pub(super) fn pull_out(
        &mut self,
        kind: &str,
        saved: Arc<Saved>,
        press: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.ask_cast(&saved, cx);
        self.focus.focus(window, cx);
        let view = window.viewport_size();
        let initial = self.block_position(Some(&saved), kind, self.aim(Some(press), view), view);
        let from = Bounds::centered_at(press, size(px(190.), px(120.)));
        self.take_out((kind, Some(saved.clone())), false, Some(from), None);
        self.drag = Some(Drag::Create {
            kind: kind.to_owned(),
            saved: Some(saved),
            initial,
            press,
        });
    }

    pub(super) fn insert_node(
        &mut self,
        wire: Connection,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.drop_all();
        self.pointer = at;
        self.pick_up(WireSource::Insert(wire));
        self.drag = None;
        self.laid = Some(self.camera.unproject(at));
        self.offer_seats(at, window, cx);
    }

    fn step_wall(&mut self, way: Way, cx: &mut Context<Self>) {
        let room = &mut self.showroom;
        if room.page == Page::Packages {
            self.step_package(way);
            return self.redraw(cx);
        }
        if room.speaks() {
            let most = f32::from(room.leaf.max_offset().y);
            let height = f32::from(room.leaf.bounds().size.height);
            let at = room.travel.end();
            let goal = match way {
                Way::First => 0.,
                Way::Last => most,
                Way::PageUp => at - height,
                Way::PageDown => at + height,
                Way::Up | Way::Back => at - FIELD,
                Way::Down | Way::On => at + FIELD,
            };
            room.travel.go(goal, most);
            return self.redraw(cx);
        }
        let at = match room.stands_at() {
            Some(at) => room.plan.step(at, way),
            None if matches!(way, Way::Last | Way::First) => room.plan.step(0, way),
            None => room.plan.first_seen(room.scroll.end()),
        };
        let Some(tile) = room.plan.tiles.get(at) else {
            return;
        };
        let key = tile.item.key.clone();
        let room = &mut self.showroom;
        room.turn_to(Page::Node(key.clone()));
        match way {
            Way::First => room.scroll.leap(0., room.most(), room.space.height),
            Way::Last => room
                .scroll
                .leap(room.most(), room.most(), room.space.height),
            _ => room.reveal(&key, true),
        }
        self.redraw(cx);
    }

    fn wall_keys(&self, whole: Div, cx: &Context<Self>) -> Div {
        let browsing = self.showroom.search.read(cx).value().is_empty();
        wall::keys(whole, browsing, Self::step_wall, cx).when(browsing, |s| {
            s.capture_action::<input::Delete>(cx.listener(|this, _, _, cx| {
                if let Some((thing, at)) = this.chosen_own() {
                    this.throw_away(thing, at, cx);
                }
                cx.stop_propagation();
            }))
        })
    }

    pub(super) fn leave_button(&self, now: Instant, cx: &mut Context<Self>) -> Option<Div> {
        let bar = self.file_bar.read(cx);
        let shown = self.library_travel(now).max(self.raised(cx));
        let paged = self.picker.is_some() && !bar.filing();
        let covered = if paged {
            self.showroom.open.at(now)
        } else {
            0.
        };
        let shift = if paged { self.showroom.pages.board } else { 0. };
        let shown = if shift < 0. {
            shown
        } else {
            shown * (1. - covered)
        };
        let open = self.picker.is_some() || bar.filing();
        let open = open && !(paged && self.showroom.speaks());
        let button = row()
            .absolute()
            .left(px(ADD_INSET + shift))
            .top(px(ADD_TOP))
            .size(px(ADD_SIZE))
            .justify_center()
            .rounded_full()
            .opacity(shown)
            .child(symbol("close.svg", px(18.), CHALK));
        let press = cx.listener(|this, _, window, cx| {
            cx.stop_propagation();
            this.toggle_library(false, None, window, cx);
            cx.notify();
        });
        let hover = cx.listener(Self::hover);
        let button = button.when(open, |s| {
            s.child(bar::measured(self.aimed.leave.clone()))
                .occlude()
                .cursor_pointer()
                .hover(|s| s.bg(paper::lit()))
                .on_mouse_down(MouseButton::Left, press)
                .on_mouse_move(hover)
        });
        (shown > 0.).then_some(button)
    }

    pub(super) fn library(
        &mut self,
        now: Instant,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        if self.picker.is_none() {
            self.showroom.drawn.borrow_mut().clear();
            self.showroom.drop_films(cx);
            self.showroom.shown = None;
            return None;
        }
        let shown = self.showroom.settled(now).map(str::to_owned);
        self.showroom.shown = shown.filter(|_| self.library_travel(now) >= 1.);
        let pointer = self.pointer;
        self.showroom.point(pointer, now);
        self.play_demo(now, window, cx);
        self.showroom.seen = self.showroom.parts();
        self.showroom.rows = self.showroom.marked(On::Entry);
        self.showroom
            .drawn
            .borrow_mut()
            .retain(|(on, _), _| *on == On::Wall);
        if self.showroom.show_trouble() | self.showroom.reach_variants() {
            cx.on_next_frame(window, |this, _, cx| this.redraw(cx));
        }
        self.showroom.wanted.clear();
        let open = self.showroom.open.at(now);
        let board = if open < 1. {
            self.board_frame(now, cx)
        } else {
            let ear = written_line(&self.showroom.search, |line| line);
            div().absolute().size_0().overflow_hidden().child(ear)
        };
        let sheet = open > 0. || self.showroom.due;
        let sheet = sheet.then(|| self.sheet(now, cx));
        if self.showroom.alarm {
            cx.on_next_frame(window, |this, _, cx| this.redraw(cx));
        }
        let speaks = self.showroom.speaks();
        let sheet = sheet.map(|sheet| passage::fading(sheet, 1.).heard(speaks));
        let shade = (open > 0. && !speaks).then(|| {
            div()
                .absolute()
                .top(px(BAR))
                .bottom_0()
                .left(px(self.showroom.pages.sheet))
                .w_full()
                .occlude()
        });
        let photos = std::mem::take(&mut self.showroom.photos);
        self.develop_photos(&photos, self.photo_room(), cx);
        if let Some(ware) = self.chosen_item().and_then(|item| item.ware) {
            self.ask_cast(&ware.saved, cx);
        }
        self.foresee_stills();
        self.fetch_stills(cx);
        let whole = div()
            .absolute()
            .inset_0()
            .bg(rgb(CREAM))
            .text_color(rgb(INK))
            .font_family(fonts::TITLE)
            .child(passage::fading(board, 1.).heard(!speaks))
            .children(shade)
            .children(sheet);
        let whole = whole
            .occlude()
            .on_mouse_move(cx.listener(Self::move_in_library))
            .capture_any_mouse_down(cx.listener(Self::press_again))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::press_library))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::ask_library))
            .on_mouse_down(
                MouseButton::Navigate(gpui::NavigationDirection::Back),
                cx.listener(Self::leave_page),
            )
            .on_mouse_up(MouseButton::Left, cx.listener(Self::let_go_in_library))
            .on_scroll(cx.listener(Self::scroll_library));
        Some(self.wall_keys(whole, cx))
    }

    fn move_in_library(&mut self, e: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.pointer = e.position;
        if e.pressed_button != Some(MouseButton::Left) {
            self.showroom.press = None;
        }
        if let Some(press) = &self.showroom.press
            && placement::dragged(e.position - press.at)
        {
            let mut press = self.showroom.press.take().expect("a press");
            press.drag = true;
            let key = press.key.clone();
            self.place(&key, Some(press), window, cx);
            return;
        }
        if self.showroom.point(e.position, Instant::now()) {
            self.redraw(cx);
        }
    }

    fn press_again(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let clicked = self.showroom.clicked.take();
        let clicked = clicked.filter(|(_, at)| {
            e.click_count == 2
                && e.button == MouseButton::Left
                && !placement::dragged(e.position - *at)
        });
        if let Some((key, _)) = clicked {
            cx.stop_propagation();
            self.place_node(&key, window, cx);
        }
    }

    fn press_library(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        self.pointer = e.position;
        self.focus_search(window, cx);
        self.showroom.point(e.position, Instant::now());
        let spot = self.showroom.over.as_ref().map(|(spot, _)| spot.clone());
        let Some((on, key)) = spot else {
            if !self.showroom.speaks() {
                self.showroom.turn_to(Page::Cover);
            }
            return self.redraw(cx);
        };
        let from = self
            .showroom
            .drawn
            .borrow()
            .get(&(on, key.clone()))
            .copied();
        let example = if on == On::Hero {
            self.item(&key)
                .and_then(|item| self.example_of(&item).cloned())
        } else {
            None
        };
        let click = matches!(on, On::Wall | On::Sheet)
            || example.is_some() && self.showroom.on_plus(&key, e.position);
        self.showroom.press = from.map(|from| Press {
            key,
            from,
            at: e.position,
            click,
            example,
            drag: false,
        });
        self.redraw(cx);
    }

    fn let_go_in_library(&mut self, e: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(press) = self.showroom.press.take().filter(|press| press.click) {
            if press.example.is_some() {
                let here = self.showroom.under(e.position, Instant::now());
                if here == Some((On::Hero, press.key.clone()))
                    && self.showroom.on_plus(&press.key, e.position)
                {
                    self.place(&press.key.clone(), Some(press), window, cx);
                }
            } else {
                self.showroom.clicked = Some((press.key.clone(), press.at));
                self.showroom.tell(press.key);
            }
        }
        self.redraw(cx);
    }

    fn ask_library(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        self.pointer = e.position;
        self.showroom.press = None;
        let now = Instant::now();
        self.showroom.point(e.position, now);
        let over = self.showroom.over.as_ref();
        let item = over.and_then(|((_, key), _)| self.item(key));
        let whose = match item {
            Some(item) => {
                let thing = Self::thing(&item);
                let key = self.placement_issue(&item).is_none().then_some(item.key);
                Whose::Thing(thing, key)
            }
            None => match self.showroom.sign_under(e.position, now) {
                Some(package) => Whose::Package(String::new(), package),
                None => Whose::Library,
            },
        };
        self.raise_choices(whose, e.position, window, cx);
    }

    fn scroll_library(&mut self, e: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        self.pointer = e.position;
        let room = &mut self.showroom;
        room.press = None;
        room.clicked = None;
        let x = f32::from(e.position.x);
        if room.speaks() {
            let most = f32::from(room.leaf.max_offset().y);
            room.package_cursor = None;
            room.travel.wheel(e, most);
        } else if x >= room.space.left() || room.rail.max_offset().y <= px(0.) {
            let most = room.most();
            room.scroll.wheel(e, most);
        }
        self.redraw(cx);
    }
}
