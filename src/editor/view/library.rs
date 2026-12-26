mod board;
mod films;
mod flight;
mod packages;
mod plan;
mod search;
mod sheet;
mod stock;

use super::{menu::Whose, stash::Thing, *};
use crate::editor::{
    motion::{self, MOVE, QUICK, Slide},
    plugs::Want,
    stash::{Card, Cast, Saved},
};
use board::ROUND;
use films::{Demo, Demos, Extent, Reel, Wanted};
use flight::Flight;
use gemma::profiler;
use gpui::{
    AnyView, App, Entity, Focusable, RenderImage, ScrollHandle, StyleRefinement, Task, WeakEntity,
};
use gpui_component::input::{self, InputEvent, InputState};
use marks::Pose;
use palette::{
    ASH, CHALK, CORNER, CREAM, CREASE, FADED, HAZE, INK, INSIDE, MIST, ORANGE, PATCH, RED, SEAM,
    SHADE, TILE, YELLOW, fade, ink, tint,
};
use plan::{HEAD, Plan, Space};
use print::{Keep, Print};
use search::Search;
pub(in crate::editor) use sheet::facts;
use std::{cell::RefCell, sync::Arc};
use stock::{Item, Rack, Row, Shelf, Sign, Wish};
pub(super) use stock::{OWN, Ware, shelved};
use wall::{Escape, Scroll, Way};

gpui::actions!(gemma, [OpenLibrary, ReplaceNode]);
pub(super) const CANVAS_CONTEXT: &str = "GemmaCanvas";

const HOVER: Duration = Duration::from_millis(70);
const RESTED: Duration = Duration::from_millis(900);
const AT_ONCE: usize = 4;
const FAR: f32 = 5.;
const STANDS: usize = 160;

#[derive(Clone, PartialEq)]
enum Page {
    Cover,
    Node(String),
    Lost,
    Packages,
    Package(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum On {
    Wall,
    Hero,
    Card,
    Sheet,
    Part,
}

type Spot = (On, String);
type Places = (HashMap<String, Pos>, Vec<(plan::Mark, f32)>);
type Drawn = Rc<RefCell<HashMap<Spot, Bounds<Pixels>>>>;

struct Press {
    key: String,
    from: Bounds<Pixels>,
    at: Pos,
    opens: bool,
}

#[derive(Clone, PartialEq)]
struct Order {
    query: String,
    swap: Option<String>,
    want: Option<Want>,
    channels: Vec<gemma::Channel>,
    space: Space,
}

impl Order {
    fn blank(&self) -> bool {
        self.query.trim().is_empty()
    }
}

pub(in crate::editor) struct Showroom {
    search: Entity<InputState>,
    open: Slide,
    space: Space,
    signs: Vec<Sign>,
    plan: Plan,
    rack: Rack,
    count: usize,
    misfits: bool,
    order: Option<Order>,
    stale: bool,
    version: usize,
    scroll: Scroll,
    rail: ScrollHandle,
    standing: Option<String>,
    page: Page,
    told: bool,
    read: Page,
    aside: Slide,
    places: Places,
    shift: Slide,
    clicked: Option<(String, Pos)>,
    before: Option<(Page, bool, f32)>,
    turned: Slide,
    leaf: ScrollHandle,
    travel: Scroll,
    leafed: f32,
    seen: HashMap<String, f32>,
    kin: Option<(String, Vec<Item>)>,
    over: Option<(Spot, Instant)>,
    press: Option<Press>,
    drawn: Drawn,
    demos: Demos,
    reading: Option<Task<()>>,
    unread: bool,
    wanted: Vec<Wanted>,
    coming: usize,
    photos: Vec<Arc<Saved>>,
    stands: HashMap<(String, On), Entity<Stand>>,
    reel: Option<Reel>,
    tick: Option<Task<()>>,
    flight: Option<Flight>,
    published: Option<String>,
    lead: Option<String>,
    ahead: u8,
}

impl Showroom {
    pub(in crate::editor) fn new(window: &mut Window, cx: &mut Context<Editor>) -> Self {
        let search = cx.new(|cx| line_input(window, cx));
        cx.subscribe(&search, |this, _, e: &InputEvent, cx| {
            if matches!(e, InputEvent::Change) {
                this.restock(cx);
                cx.notify();
            }
        })
        .detach();
        Self {
            search,
            open: Slide::rest(0.),
            space: Space::default(),
            signs: vec![],
            plan: Plan::default(),
            rack: Rack::default(),
            count: 0,
            misfits: false,
            order: None,
            stale: true,
            version: 1,
            scroll: Scroll::new(),
            rail: ScrollHandle::new(),
            standing: None,
            page: Page::Cover,
            told: false,
            read: Page::Cover,
            aside: Slide::rest(0.),
            places: Places::default(),
            shift: Slide::rest(1.),
            clicked: None,
            before: None,
            turned: Slide::rest(1.),
            leaf: ScrollHandle::new(),
            travel: Scroll::new(),
            leafed: 0.,
            seen: HashMap::new(),
            kin: None,
            over: None,
            press: None,
            drawn: Drawn::default(),
            demos: Demos::default(),
            reading: None,
            unread: true,
            wanted: vec![],
            coming: 0,
            photos: vec![],
            stands: HashMap::new(),
            reel: None,
            tick: None,
            flight: None,
            published: None,
            lead: None,
            ahead: 0,
        }
    }

    pub(in crate::editor) fn outdate(&mut self) {
        self.stale = true;
        self.unread = true;
    }

    pub(in crate::editor) fn restale(&mut self) {
        self.outdate();
        self.version += 1;
    }

    pub(super) fn publish(&mut self, kind: Option<String>) {
        self.published = kind;
    }

    fn chosen(&self) -> Option<&str> {
        match &self.page {
            Page::Node(key) => Some(key),
            _ => None,
        }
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

    fn anchor(&self) -> Option<&str> {
        let offset = self.scroll.end();
        let read = match (&self.page, &self.read) {
            (Page::Node(key), _) | (_, Page::Node(key)) => Some(key.as_str()),
            _ => None,
        };
        let kind = |key: &str| key.split('\n').next().map(str::len);
        let read = read.and_then(|key| {
            let at = self.plan.find(key);
            at.or_else(|| self.plan.find(&key[..kind(key)?]))
        });
        let seen = read.filter(|at| {
            let picture = self.plan.tiles[*at].picture;
            let (top, bottom) = (picture.top().into(), picture.bottom().into());
            plan::visible(top, bottom, offset, &self.space)
        });
        let at = seen.unwrap_or_else(|| self.plan.first_seen(offset));
        self.plan.tiles.get(at).map(|tile| &*tile.item.key)
    }

    fn rewrap(&mut self, plan: Plan, space: &Space) {
        let now = Instant::now();
        let offset = self.scroll.at(now);
        let key = self.anchor().map(str::to_owned);
        let at = |plan: &Plan| {
            let at = plan.find(key.as_ref()?)?;
            Some(f32::from(plan.tiles[at].picture.top()))
        };
        let moved = at(&plan).zip(at(&self.plan));
        let moved = moved.map_or(0., |(new, old)| new - old);
        let left = space.left();
        let tiles = self.plan.tiles.iter().map(|tile| {
            let place = tile.picture.origin + pos(left, HEAD - offset);
            (tile.item.key.clone(), place)
        });
        let heads = self.plan.heads.iter();
        let heads = heads.map(|head| (head.mark, HEAD + head.top - offset));
        self.places = (tiles.collect(), heads.collect());
        self.shift = Slide::new(0., 1., motion::span(MOVE), now);
        self.scroll
            .rest((offset + moved).clamp(0., plan.most(space)));
        self.plan = plan;
        if space.aside
            && let Some(key) = self.chosen().map(str::to_owned)
        {
            self.reveal(&key, true);
        }
    }

    fn most(&self) -> f32 {
        self.plan.most(&self.space)
    }

    fn show(&mut self, page: Page) {
        if matches!(page, Page::Cover | Page::Lost) {
            self.told = false;
        }
        if self.page != page {
            self.page = page;
            self.travel.rest(0.);
        }
    }

    fn turn_to(&mut self, page: Page) {
        if self.page != page {
            let stays = self.space.aside && !matches!(page, Page::Cover | Page::Lost);
            self.show(page);
            let from = if stays { 0. } else { 1. };
            self.turned = Slide::new(from, 1., motion::span(QUICK), Instant::now());
        }
    }

    fn reveal(&mut self, key: &str, glide: bool) {
        let kind = key.split('\n').next().unwrap_or(key);
        let at = self.plan.find(key).or_else(|| self.plan.find(kind));
        let Some(at) = at else {
            return;
        };
        let goal = self.plan.reveal(at, self.scroll.end(), &self.space);
        if glide {
            self.scroll.go(goal, self.most());
        } else {
            self.scroll.rest(goal);
        }
    }

    fn under(&self, pointer: Pos, now: Instant) -> Option<Spot> {
        let (x, y) = (f32::from(pointer.x), f32::from(pointer.y));
        let space = &self.space;
        if x >= space.wall() {
            let drawn = self.drawn.borrow();
            let mut spots = drawn.iter().filter(|((on, _), _)| *on != On::Wall);
            let leaf = self.leaf.bounds();
            let inside =
                |bounds: &Bounds<Pixels>| bounds.contains(&pointer) && leaf.contains(&pointer);
            let spot = spots.find(|((on, _), bounds)| *on != On::Part && inside(bounds));
            return spot.map(|(spot, _)| spot.clone());
        }
        if y < BAR + plan::SEARCH {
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

    fn bounds_of(&self, key: &str) -> Option<Bounds<Pixels>> {
        let drawn = self.drawn.borrow();
        let mut places = [On::Card, On::Hero, On::Wall, On::Sheet].into_iter();
        places.find_map(|on| drawn.get(&(on, key.to_owned())).copied())
    }

    fn parts(&self) -> HashMap<String, f32> {
        let top = f32::from(self.leaf.bounds().top()) - self.leafed;
        let drawn = self.drawn.borrow();
        let parts = drawn.iter().filter(|((on, _), _)| *on == On::Part);
        let parts = parts.map(|((_, name), at)| (name.clone(), f32::from(at.top()) - top));
        parts.collect()
    }

    fn end_reel(&mut self, cx: &mut App) {
        self.tick = None;
        if let Some(reel) = self.reel.take() {
            reel.end(cx);
        }
    }

    fn advance(&mut self, open: bool, now: Instant) -> bool {
        let open = f32::from(u8::from(open));
        self.open.go(open, motion::span(QUICK), now);
        let aside = f32::from(u8::from(self.space.aside));
        self.aside.go(aside, motion::span(MOVE), now);
        if self.speaks() {
            self.read = self.page.clone();
        }
        let (most, room) = (self.most(), self.space.height);
        self.scroll.turn(most, room, now);
        let leaf = f32::from(self.leaf.max_offset().y);
        let room = f32::from(self.leaf.bounds().size.height);
        if self.leaf.max_offset().y > px(0.) || self.travel.end() == 0. {
            self.travel.turn(leaf, room, now);
        }
        self.open.moving(now)
            || self.aside.moving(now)
            || self.shift.moving(now)
            || self.turned.moving(now)
            || self.scroll.moving(now)
            || self.travel.moving(now)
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
    room: gpui::Size<Pixels>,
    bounds: Bounds<Pixels>,
    scale: f32,
    version: usize,
}

impl Stand {
    fn card(editor: &WeakEntity<Editor>, kind: &str, look: &Look, cx: &mut App) -> Option<Div> {
        let card = editor.update(cx, |editor, cx| {
            editor.at_scale(look.scale, |editor| {
                editor.held_card(kind, look.saved.as_deref(), true, Guise::Stocked, cx)
            })
        });
        Some(cards::place(card.ok().flatten()?, look.bounds))
    }
}

impl Render for Stand {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let whole = div().size_full();
        let (editor, kind) = (&self.editor, &self.kind);
        let print = self.print.get(self.look.clone(), window, |look, window| {
            let _span = profiler::node_span("library: print", kind);
            Print::new(look.room, window, cx, |cx| {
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
    let picture = image(picture).size_full().rounded(px(ROUND));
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
        room.aside = Slide::rest(0.);
        room.shift = Slide::rest(1.);
        room.space.aside = false;
        room.clicked = None;
        room.before = None;
        room.order = None;
        room.press = None;
        room.over = None;
        room.travel.rest(0.);
        self.rescan_stash(cx);
        self.focus_picker(window, cx);
        self.restock(cx);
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
        for saved in self.all_saved() {
            let ware = Ware {
                saved: saved.clone(),
                trouble: kinds.trouble(saved),
                ends: self.ends(saved),
            };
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
        let mut config = asked.chosen(&node.metadata.choices);
        config.retain(|key, value| {
            let own = own.and_then(|own| own.config.get(key));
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
            channels: self.worker.snapshot.graph.channels.clone(),
            space: self.showroom.space,
        };
        let stale = self.showroom.stale;
        if !stale && self.showroom.order.as_ref() == Some(&order) {
            return;
        }
        let mut rack = self.rack();
        let library = &self.worker.library;
        let labels = &self.worker.snapshot.project.labels;
        let wish = match &order.want {
            Some(want) => Wish::Seat(want),
            None => Wish::Any,
        };
        let found = stock::stock(library, labels, &rack, wish, &order.query);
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
        if stale || self.showroom.signs.is_empty() {
            let blank = stock::stock(library, labels, &rack, Wish::Any, "").shelves;
            self.showroom.signs = blank.into_iter().filter_map(|shelf| shelf.sign).collect();
        }
        let kinds = self.kinds();
        let tile = |key: &String| kinds.tile(key).to_owned();
        let swap = order.swap.as_ref().map(tile);
        let published = self.showroom.published.as_ref().map(tile);
        let count = stock::fitting(library, wish);
        let plan = Plan::new(shelves, &order.space);
        let known = |key: &str| rack.find(key, library).is_some();
        let kept = self.showroom.chosen().is_none_or(known);
        let first = plan.tiles.first().map(|tile| tile.item.key.clone());
        let room = &mut self.showroom;
        let former = room.plan.tiles.first().map(|tile| &*tile.item.key);
        let led = former.is_some() && former == room.chosen();
        let last = room.order.replace(order.clone());
        let turned = last
            .as_ref()
            .is_some_and(|last| last.space.aside != order.space.aside && last.query == order.query);
        room.rack = rack;
        room.count = count;
        room.misfits = misfits;
        room.stale = false;
        room.kin = None;
        if turned {
            room.rewrap(plan, &order.space);
        } else {
            room.plan = plan;
            room.shift = Slide::rest(1.);
        }
        if !kept {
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
                room.before = Some((room.page.clone(), room.told, room.scroll.end()));
            }
            if !same || !kept {
                room.scroll.rest(0.);
                room.show(match first.filter(|_| !lost) {
                    Some(first) => Page::Node(first),
                    None => Page::Lost,
                });
            }
        } else if asked {
            let before = room.before.take();
            let (page, told, scroll) = before.unwrap_or((Page::Cover, false, 0.));
            room.scroll.rest(scroll);
            room.show(page);
            room.told = told;
        } else if order.want.is_some() && last.as_ref().is_none_or(|last| last.want != order.want) {
            room.scroll.rest(0.);
            room.show(first.map_or(Page::Cover, Page::Node));
        } else if let Some(swap) = swap
            && last.as_ref().is_none_or(|last| last.swap != order.swap)
        {
            room.show(Page::Node(swap.clone()));
            room.reveal(&swap, false);
        } else if led && let Some(first) = first {
            room.show(Page::Node(first));
        }
    }

    pub(super) fn show_published(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.showroom.published.is_some()
            && self.picker.is_some()
            && !self.showroom.search.read(cx).value().is_empty()
        {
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
        let aside = self.showroom.speaks();
        self.showroom.space = Space::new(view, window.scale_factor(), aside);
        self.read_demos(cx);
        self.restock(cx);
        let moving = self.showroom.advance(self.picker.is_some(), now);
        if self.advance_flight(now) || moving {
            cx.on_next_frame(window, |this, _, cx| this.redraw(cx));
        }
    }

    fn read_demos(&mut self, cx: &mut Context<Self>) {
        let room = &mut self.showroom;
        if !room.unread || room.reading.is_some() || self.worker.library.is_empty() {
            return;
        }
        room.unread = false;
        let saved = self.all_saved().iter().map(|saved| saved.path.clone());
        let saved = saved.collect();
        let packages = self.worker.snapshot.project.packages.iter();
        let packages = packages.map(|(name, package)| (name.clone(), package.dir.clone()));
        let packages = packages.collect();
        let found = cx.background_spawn(async move { Demos::read(packages, saved) });
        self.showroom.reading = Some(cx.spawn(async move |this, cx| {
            let found = found.await;
            let _ = this.update(cx, |this, cx| {
                this.showroom.demos = found;
                this.showroom.reading = None;
                this.redraw(cx);
            });
            cx.background_executor().timer(RESTED).await;
            let _ = this.update(cx, |this, cx| {
                this.foresee_stills();
                this.fetch_stills(cx);
            });
        }));
    }

    fn still(&mut self, demo: &Demo, size: gpui::Size<Pixels>) -> Option<Div> {
        let pixels = self.showroom.space.pixels;
        let wanted = (demo.still.clone(), films::extent(size, pixels));
        let still = films::still(&wanted, Instant::now());
        self.showroom.wanted.push(wanted);
        still.as_ref().map(filled)
    }

    fn foresee_stills(&mut self) {
        let room = &mut self.showroom;
        let (size, pixels) = (room.space.wall_grid().picture, room.space.pixels);
        let library = self.worker.library.values().filter(|node| node.listed);
        let demos = library.filter_map(|node| room.demos.of(&node.stem));
        let wanted = demos.map(|demo| (demo.still.clone(), films::extent(size, pixels)));
        room.wanted.extend(wanted);
    }

    fn fetch_stills(&mut self, cx: &mut Context<Self>) {
        let room = &mut self.showroom;
        while room.coming < AT_ONCE {
            let Some(at) = room.wanted.iter().position(films::claim) else {
                return;
            };
            let wanted: Wanted = room.wanted.drain(..=at).next_back().expect("a picture");
            room.coming += 1;
            let file = wanted.clone();
            let made = cx.background_spawn(async move { films::develop(&file) });
            cx.spawn(async move |this, cx| {
                let made = made.await;
                cx.update(|cx| films::keep(wanted, made, cx));
                let _ = this.update(cx, |this, cx| {
                    this.showroom.coming -= 1;
                    this.fetch_stills(cx);
                    if this.showroom.open.end() > 0. {
                        this.redraw(cx);
                    }
                });
            })
            .detach();
        }
    }

    fn stand(
        &mut self,
        (on, kind): (On, &str),
        room: gpui::Size<Pixels>,
        pad: f32,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let saved = self.showroom.rack.chosen.get(kind);
        let saved = saved.filter(|saved| self.cast(saved).is_some()).cloned();
        let layout = self.held_layout(kind, saved.as_deref(), true)?;
        let whole = Bounds::new(Pos::default(), room);
        let fit = match on {
            On::Hero | On::Card => plan::inside,
            On::Wall | On::Sheet | On::Part => plan::from_top,
        };
        let (bounds, scale) = fit(whole, layout.bounds.size, pad);
        let look = Look {
            saved,
            room,
            bounds,
            scale,
            version: self.showroom.version,
        };
        let stands = &mut self.showroom.stands;
        if stands.len() > STANDS {
            stands.clear();
        }
        let editor = cx.weak_entity();
        let stand = stands.entry((kind.to_owned(), on)).or_insert_with(|| {
            cx.new(|_| Stand {
                editor,
                kind: kind.to_owned(),
                look: look.clone(),
                print: Keep::default(),
            })
        });
        if stand.read(cx).look != look {
            stand.update(cx, |stand, _| stand.look = look);
        }
        let view = AnyView::from(stand.clone());
        let view = view.cached(StyleRefinement::default().size_full());
        Some(div().absolute().inset_0().child(view))
    }

    fn demo_picture(
        &mut self,
        spot: &Spot,
        item: &Item,
        size: gpui::Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> Div {
        let (on, _) = spot;
        if let Some(chosen) = self.showroom.rack.chosen.get(&item.kind).cloned() {
            self.ask_cast(&chosen, cx);
        }
        let whole = div().relative().w(size.width).h(size.height);
        let whole = whole.flex_none().overflow_hidden();
        let Some(demo) = self.demo_of(item).cloned() else {
            let Some(ware) = &item.ware else {
                let pad = f32::from(size.width) * 0.06;
                let card = self.stand((*on, &item.kind), size, pad, cx);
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
        let over = self.showroom.over.as_ref();
        let plays = over.is_some_and(|(over, _)| over == spot) || *on == On::Hero;
        let film = self.showroom.reel.as_ref().filter(|reel| {
            plays
                && Some(&reel.film) == demo.film.as_ref()
                && reel.size == self.reel_size(size, &demo)
        });
        let film = film.and_then(Reel::shown).cloned();
        let still = self.still(&demo, size);
        whole.children(still).children(film.as_ref().map(filled))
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
        let live = self.picker.is_some() && motion::enabled();
        let room = &self.showroom;
        let still = !room.scroll.moving(now) && !room.travel.moving(now) && room.press.is_none();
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
            let seen = room.drawn.borrow().get(spot).map(|bounds| bounds.size)?;
            film(&find(&spot.1)?, seen)
        });
        let due = over.map_or(Duration::ZERO, |(_, since)| {
            (*since + HOVER).saturating_duration_since(now)
        });
        let hero = || {
            let item = find(room.chosen().filter(|_| room.speaks())?)
                .filter(|item| self.hero_shown(item))?;
            film(&item, sheet::hero(&room.space))
        };
        let ready = still && due.is_zero();
        let waits = pointed.is_some() && !ready;
        let goal = if waits { None } else { pointed.or_else(hero) };
        let room = &mut self.showroom;
        let same = |reel: &Reel| goal.as_ref() == Some(&(reel.film.clone(), reel.size));
        if !live || !(waits && still) && !room.reel.as_ref().is_some_and(same) {
            room.end_reel(cx);
            let goal = goal.filter(|_| live);
            room.reel = goal.map(|(film, size)| Reel::new(film, size));
        }
        if let Some(reel) = &mut room.reel {
            reel.turn(now, window, cx);
        }
        let next = room.reel.as_ref().and_then(|reel| reel.wait(now));
        let next = next
            .into_iter()
            .chain((waits && still).then_some(due))
            .min();
        room.tick = next.filter(|_| live).map(|next| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(next).await;
                let _ = this.update(cx, |this, cx| this.redraw(cx));
            })
        });
    }

    pub(super) fn library_travel(&self, now: Instant) -> f32 {
        self.showroom.open.at(now)
    }

    pub(super) fn library_shortcuts(surface: Div, cx: &Context<Self>) -> Div {
        surface
            .key_context(CANVAS_CONTEXT)
            .on_action(cx.listener(|this, _: &OpenLibrary, window, cx| {
                if !this.next_answer(false, cx) {
                    this.toggle_library(false, Some(this.pointer), window, cx);
                }
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ReplaceNode, window, cx| {
                if !this.next_answer(true, cx) && !this.panel_up() {
                    this.toggle_library(true, Some(this.pointer), window, cx);
                }
                cx.notify();
            }))
    }

    pub(super) fn toggle_library(
        &mut self,
        swap: bool,
        aim: Option<Pos>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let bar = self.file_bar.read(cx);
        if bar.gallery() || bar.filing() {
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
            None => Picker::Add {
                aim: aim.filter(|_| !self.panel_up()),
            },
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
    }

    fn page_back(&mut self) -> bool {
        let page = match &self.showroom.page {
            _ if self.authoring.drop_report() => return true,
            Page::Package(_) => Page::Packages,
            Page::Packages => Page::Cover,
            _ => return false,
        };
        self.showroom.turn_to(page);
        true
    }

    pub(super) fn library_key(
        &mut self,
        key: &str,
        cmd: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.restock(cx);
        let item = self.chosen_item();
        match key {
            "escape" => match Escape::of(&self.showroom.search, self.held_key.repeats, cx) {
                Escape::Stay => {}
                _ if self.page_back() => {}
                Escape::Clear => self.clear_search(window, cx),
                Escape::Close => self.shut_library(window, cx),
            },
            "enter" | "return" => {
                if let Some(item) = item {
                    self.place(&item.key, None, window, cx);
                }
            }
            "e" if cmd => {
                if let Some(item) = item.filter(|item| !item.kind.is_empty()) {
                    self.edit_node(&item.kind, None, window, cx);
                }
            }
            "f2" => {
                if let Some((thing, at)) = self.chosen_own() {
                    self.rename_thing(thing, at, window, cx);
                }
            }
            _ => return false,
        }
        true
    }

    fn item(&self, key: &str) -> Option<Item> {
        self.showroom.rack.find(key, &self.worker.library)
    }

    fn chosen_item(&self) -> Option<Item> {
        self.item(self.showroom.chosen()?)
    }

    fn thing(item: &Item) -> Thing {
        match &item.ware {
            Some(ware) => Thing::Saved(ware.saved.clone()),
            None => Thing::Node(item.kind.clone()),
        }
    }

    fn chosen_own(&self) -> Option<(Thing, Pos)> {
        let item = self.chosen_item()?;
        let thing = Some(Self::thing(&item)).filter(|thing| self.owns_thing(thing))?;
        let bounds = self.showroom.bounds_of(&item.key);
        let at = bounds.map_or(self.pointer, |bounds| bounds.bottom_left() + pos(8., 4.));
        Some((thing, at))
    }

    pub(super) fn place_thing(
        &mut self,
        thing: &Thing,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = match thing {
            Thing::Node(kind) => kind.clone(),
            Thing::Saved(saved) => {
                let kind = self.kinds().home(saved).filter(|_| !saved.is_group());
                let kind = kind.map(|kind| self.kinds().tile(kind).to_owned());
                Item::key(kind.as_deref().unwrap_or_default(), saved)
            }
            Thing::Project(_) => return,
        };
        self.place(&key, None, window, cx);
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
        let kind = item.kind.as_str();
        let usable = match &item.ware {
            Some(ware) => ware.trouble.is_none(),
            None => true,
        };
        let swaps = matches!(self.picker, Some(Picker::Swap(_)));
        let same = swaps && self.is_itself(&item);
        let saved = self.showroom.rack.state(&item).cloned();
        if !usable || same && saved.is_none() {
            return;
        }
        self.leave_panel();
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
                if let Some(press) = press {
                    self.drag = Some(Drag::Create {
                        kind: kind.into(),
                        saved: saved.clone(),
                        initial,
                        press: press.at,
                    });
                    self.take_out(kind, saved, from, None);
                } else {
                    self.take_out(kind, saved.clone(), from, Some(initial));
                    self.reveal_new(kind, saved.as_deref(), initial, view);
                    self.add_node(kind.into(), saved, initial);
                }
            }
            Some(Picker::Swap(id)) => {
                let position = self.positions[&id];
                self.take_out(kind, saved.clone(), from, Some(position));
                if let Some(flight) = &mut self.showroom.flight {
                    flight.alone = true;
                }
                self.reveal_new(kind, saved.as_deref(), position, view);
                self.worker.queue(match saved {
                    Some(saved) if same => Edit::Set {
                        id,
                        values: saved.config.clone().unwrap_or_default(),
                        scrub: None,
                    },
                    Some(saved) => {
                        let goal = Goal::Swap(id, position);
                        Edit::Fit(Box::new(Fit { saved, goal }))
                    }
                    None => Edit::Swap(id, kind.into(), position),
                });
            }
            None => {}
        }
        cx.notify();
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
        saved: Arc<Saved>,
        press: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(kind) = self.receiver().map(str::to_owned) else {
            return;
        };
        self.ask_cast(&saved, cx);
        self.leave_panel();
        self.focus.focus(window, cx);
        let view = window.viewport_size();
        let initial = self.block_position(Some(&saved), &kind, self.aim(Some(press), view), view);
        let from = Bounds::centered_at(press, size(px(190.), px(120.)));
        self.take_out(&kind, Some(saved.clone()), Some(from), None);
        self.drag = Some(Drag::Create {
            kind,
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
        let room = &self.showroom;
        let at = room.chosen().and_then(|key| room.plan.find(key));
        let at = match at {
            Some(at) => room.plan.step(at, way),
            None => room.plan.first_seen(room.scroll.end()),
        };
        let Some(tile) = room.plan.tiles.get(at) else {
            return;
        };
        let key = tile.item.key.clone();
        let room = &mut self.showroom;
        room.show(Page::Node(key.clone()));
        room.told = true;
        if room.space.aside {
            room.reveal(&key, true);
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
        let shown = self.library_travel(now).max(self.raised(now, cx));
        let open = self.picker.is_some() || bar.gallery() || bar.filing();
        let button = row()
            .absolute()
            .left(px(ADD_INSET))
            .top(px(ADD_TOP))
            .size(px(ADD_SIZE))
            .justify_center()
            .rounded_full()
            .hover(|s| s.bg(paper::lit()))
            .occlude()
            .cursor_pointer()
            .opacity(shown)
            .child(symbol("close.svg", px(18.), CHALK))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    this.toggle_library(false, None, window, cx);
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(Self::hover));
        open.then_some(button)
    }

    pub(super) fn library(
        &mut self,
        now: Instant,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let t = self.showroom.open.at(now);
        if t <= 0. {
            self.showroom.drawn.borrow_mut().clear();
            self.showroom.end_reel(cx);
            return None;
        }
        let live = self.picker.is_some();
        let pointer = self.pointer;
        self.showroom.point(pointer, now);
        self.play_demo(now, window, cx);
        self.showroom.seen = self.showroom.parts();
        self.showroom.drawn.borrow_mut().clear();
        if self.showroom.reach_variants() {
            cx.on_next_frame(window, |this, _, cx| this.redraw(cx));
        }
        self.showroom.wanted.clear();
        let board = self.board(live, now, cx);
        let sheet = self.showroom.aside.at(now);
        let sheet = (sheet > 0.).then(|| self.sheet(sheet, live, now, cx));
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
            .overflow_hidden()
            .opacity(t)
            .bg(rgb(INSIDE))
            .text_color(rgb(CHALK))
            .child(board)
            .children(sheet)
            .child(under_bar(Some(self.under(cx))));
        if !live {
            let through = Self::part_of_canvas(div().absolute().inset_0(), cx);
            return Some(whole.child(through));
        }
        let whole = whole
            .occlude()
            .on_mouse_move(cx.listener(Self::move_in_library))
            .capture_any_mouse_down(cx.listener(Self::press_again))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::press_library))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::ask_library))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::let_go_in_library))
            .on_scroll(cx.listener(Self::scroll_library));
        Some(self.wall_keys(whole, cx))
    }

    fn move_in_library(&mut self, e: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.pointer = e.position;
        if e.pressed_button != Some(MouseButton::Left) {
            self.showroom.press = None;
        }
        if let Some(press) = &self.showroom.press {
            let away = e.position - press.at;
            if away.x.abs().max(away.y.abs()) > px(FAR) {
                let press = self.showroom.press.take().expect("a press");
                let key = press.key.clone();
                self.place(&key, Some(press), window, cx);
                return;
            }
        }
        if self.showroom.point(e.position, Instant::now()) {
            self.redraw(cx);
        }
    }

    fn press_again(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let clicked = self.showroom.clicked.take();
        let clicked = clicked.filter(|(_, at)| {
            let away = e.position - *at;
            e.click_count == 2
                && e.button == MouseButton::Left
                && away.x.abs().max(away.y.abs()) <= px(FAR)
        });
        if let Some((key, _)) = clicked {
            cx.stop_propagation();
            self.place(&key, None, window, cx);
        }
    }

    fn press_library(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        self.pointer = e.position;
        self.focus_search(window, cx);
        self.showroom.point(e.position, Instant::now());
        let spot = self.showroom.over.as_ref().map(|(spot, _)| spot.clone());
        let Some((on, key)) = spot else {
            if f32::from(e.position.x) < self.showroom.space.wall() {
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
        self.showroom.press = from.map(|from| Press {
            key,
            from,
            at: e.position,
            opens: matches!(on, On::Wall | On::Sheet),
        });
        self.redraw(cx);
    }

    fn let_go_in_library(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        let room = &mut self.showroom;
        if let Some(press) = room.press.take().filter(|press| press.opens) {
            if room.space.aside {
                room.reveal(&press.key, true);
            }
            room.clicked = Some((press.key.clone(), press.at));
            room.tell(press.key);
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
            Some(item) => Whose::Thing(Self::thing(&item)),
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
        let x = f32::from(e.position.x);
        if x >= room.space.wall() {
            let most = f32::from(room.leaf.max_offset().y);
            room.travel.wheel(e, most);
        } else if x >= room.space.left() || room.rail.max_offset().y <= px(0.) {
            let most = room.most();
            room.scroll.wheel(e, most);
        }
        self.redraw(cx);
    }
}
