use super::{
    super::{
        Tabs,
        projects::{
            self,
            tints::{self, Tint},
        },
        tabs::{self, Tab},
        ways::{Stage, bar_name},
    },
    ear::{self, CROSS, EDGE, Ear, LEAN, MIDDLE},
    files::{NameSeat, margin},
    frame::{grip, keys_width, window_keys},
    lettering::Name,
    look::{Face, Said},
    palette::{CREAM, INK, blend},
    *,
};
use gpui::{App, Entity, Stateful};
use std::path::Path;

pub(super) const DROP: f32 = 7.;
pub(super) const TEXT: f32 = 15.;
pub(super) const PATCH: u32 = 0xead9b8;
const TALL: f32 = 34.;
const BROAD: f32 = 1100.;
const MARK: f32 = 10.;
const LABEL: f32 = 16.;
const BASE: f32 = 28.;
const PAD: f32 = 7.;
const SHORT: f32 = 4.5;
const DIM: f32 = 0.09;
const KEY: f32 = 142.;
const SEARCH: f32 = 220.;
const MOST: f32 = 204.;
const FRONT: f32 = 150.;
const LEAST: f32 = 44.;
const APART: f32 = 2. * LEAN - 2.;
const SPREAD: f32 = 18.;

pub(super) fn broad(window: &Window) -> bool {
    window.viewport_size().width >= px(BROAD)
}

struct Row {
    seats: Vec<(usize, [f32; 2])>,
    most: f32,
}

pub(in crate::editor) struct Flap {
    pub ear: Ear,
    pub tint: Tint,
    said: Vec<Said>,
    room: [f32; 2],
    dim: f32,
    calls: bool,
    closes: Option<bool>,
    pub short: bool,
}

impl Flap {
    fn card(&self, room: Bounds<Pixels>, window: &mut Window) {
        let face = blend(self.tint.face, INK, self.dim);
        let rim = blend(self.tint.rim, INK, self.dim);
        self.ear.paint(room, 0., [face, rim], window);
    }

    fn under(&self, [from, till]: [f32; 2]) -> bool {
        self.said.iter().any(|(word, at, size)| {
            let left = f32::from(at.x);
            left < till && left + word.reach * size > from
        })
    }

    fn write(&self, window: &mut Window, cx: &mut App) {
        self.write_at(self.ear, 1., window, cx);
    }

    pub fn write_at(&self, ear: Ear, clear: f32, window: &mut Window, cx: &mut App) {
        let by = pos(ear.from - self.ear.from, ear.up - self.ear.up);
        let ink = blend(INK, self.tint.face, self.dim * 2.);
        let [from, till] = self.room.map(|x| x + f32::from(by.x));
        let room = Bounds::from_corners(pos(from, ear.up), pos(till, ear.edge));
        ear::within(room, window, |window| {
            for (word, at, size) in &self.said {
                let clear = clear * if word.aside() { 0.55 } else { 1. };
                word.paint(*at + by, *size, rgb(ink).opacity(clear).into(), window, cx);
            }
        });
        if let Some(lit) = self.closes {
            let key = ear.cross();
            if lit {
                window.paint_quad(fill(key, rgb(ink).opacity(clear)).corner_radii(px(5.)));
            }
            let cross = Bounds::centered_at(key.center(), size(px(MARK), px(MARK)));
            let color = rgb(if lit { self.tint.face } else { ink }).opacity(clear);
            let whole = gpui::TransformationMatrix::default();
            let _ = window.paint_svg(cross, "close.svg".into(), None, whole, color.into(), cx);
        }
        if self.calls {
            ear::calls(pos(ear.from + 1., ear.up + 4.), clear, window);
        }
    }
}

pub(super) fn measured(seat: Gap) -> impl IntoElement {
    let measure = move |bounds: Bounds<Pixels>, window: &mut Window, _: &mut App| {
        if seat.replace(bounds) != bounds {
            window.on_next_frame(|window, _| window.refresh());
        }
    };
    canvas(measure, |_, (), _, _| ()).absolute().inset_0()
}

impl Tabs {
    pub(in crate::editor) fn strip(&self, window: &Window, cx: &App) -> [f32; 2] {
        let edge = margin(window.viewport_size().width.into());
        [edge + KEY + 18. + LEAN, self.till(window, cx) - LEAN]
    }

    pub(in crate::editor) fn tab_sign(&self, window: &Window, cx: &App) -> Option<Pos> {
        let tab = self.open.iter().find(|tab| self.shows(tab))?;
        self.sign_of_tab(tab.id, window, cx)
    }

    pub(in crate::editor) fn sign_of_tab(
        &self,
        id: usize,
        window: &Window,
        cx: &App,
    ) -> Option<Pos> {
        let [left, wide] = self.ways.seat(id)?;
        let [from, till] = self.strip(window, cx);
        let spots = [0.4, 0.2, 0.6].map(|share| pos(left + share * wide, MIDDLE));
        let mut spots = spots.into_iter();
        let within = |at: &Pos| (px(from)..px(till)).contains(&at.x);
        spots.find(|at| within(at) && self.tab_at(*at, window, cx) == Some((id, false)))
    }

    pub(in crate::editor) fn home_sign(window: &Window) -> Pos {
        pos(margin(window.viewport_size().width.into()) + 10., MIDDLE)
    }

    fn named(&self) -> Option<usize> {
        self.shown[1]
    }

    fn row(&self, [from, till]: [f32; 2]) -> Row {
        let named = self.named();
        let named = |tab: &Tab| named == Some(tab.id);
        let mut count = self.open.len().max(1) as f32;
        let mut whole = till - from - APART * (count - 1.);
        if self.open.iter().any(|tab| named(tab) && !self.shows(tab)) {
            (whole, count) = (whole - MOST, (count - 1.).max(1.));
        }
        let front = match self.open.iter().any(|tab| named(tab) && self.shows(tab)) {
            true => MOST,
            false => (whole / count).clamp(FRONT, MOST),
        };
        let other = ((whole - front) / (count - 1.).max(1.)).clamp(LEAST, MOST);
        let mut left = from;
        let seats = self.open.iter().map(|tab| {
            let wide = match () {
                () if named(tab) => MOST,
                () if self.shows(tab) => front,
                () => other,
            };
            let seat = [left, wide];
            left += wide + APART;
            (tab.id, seat)
        });
        let seats = seats.collect();
        Row {
            seats,
            most: (left - APART - till).max(0.),
        }
    }

    pub(in crate::editor) fn slots(&self, window: &Window, cx: &App) -> Vec<(usize, [f32; 2])> {
        let row = self.row(self.strip(window, cx));
        let by = self.rolled.min(row.most);
        let seats = row.seats.into_iter();
        let seats = seats.map(|(id, [left, wide])| (id, [left - by, wide]));
        seats.collect()
    }

    pub(in crate::editor) fn goals(&self, window: &Window, cx: &App) -> Vec<(usize, [f32; 2])> {
        let [from, till] = self.strip(window, cx);
        let front = self.open.iter().find(|tab| self.shows(tab));
        let front = front.map(|tab| tab.id);
        let mut goals = self.slots(window, cx);
        if let Some((_, [left, wide])) = goals.iter_mut().find(|(id, _)| Some(*id) == front) {
            *left = left.min(till - *wide).max(from);
        }
        goals
    }

    fn offset_for(&self, id: usize, window: &Window, cx: &App) -> Option<f32> {
        let [from, till] = self.strip(window, cx);
        let row = self.row([from, till]);
        let wide = |id: usize| {
            let seat = row.seats.iter().find(|(own, _)| *own == id);
            seat.map(|(_, seat)| *seat)
        };
        let [left, own] = wide(id)?;
        let front = self.open.iter().find(|tab| self.shows(tab));
        let beside = front.filter(|tab| tab.id != id);
        let beside = beside.and_then(|tab| wide(tab.id));
        let room = APART + beside.map_or(LEAST, |[_, wide]| wide);
        let least = left + own + room - till;
        let rolled = self.rolled.max(least).min(left - room - from);
        Some(rolled.clamp(0., row.most))
    }

    pub(in crate::editor) fn reveal(&mut self, id: usize, window: &Window, cx: &App) {
        if let Some(offset) = self.offset_for(id, window, cx) {
            self.rolled = offset;
        }
    }

    pub(in crate::editor) fn scroll_to_tab(
        &self,
        id: usize,
        window: &Window,
        cx: &App,
    ) -> Option<(Pos, f32)> {
        if self.sign_of_tab(id, window, cx).is_some() {
            return None;
        }
        let [from, till] = self.strip(window, cx);
        let lines = (self.rolled - self.offset_for(id, window, cx)?) / (LEAST + APART);
        Some((pos((from + till) / 2., MIDDLE), lines))
    }

    pub(in crate::editor) fn roll(
        &mut self,
        e: &ScrollEvent,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        cx.stop_propagation();
        let row = self.row(self.strip(window, cx));
        let by = e.delta.pixel_delta(px(LEAST + APART));
        let by = if by.x.abs() > by.y.abs() { by.x } else { by.y };
        self.rolled = (self.rolled.min(row.most) - f32::from(by)).clamp(0., row.most);
        self.swift |= e.delta.precise();
        cx.notify();
    }

    fn side(window: &Window, cx: &App) -> f32 {
        let edge = margin(window.viewport_size().width.into());
        if window.is_bare() {
            keys_width(window, cx) + 6.
        } else {
            edge
        }
    }

    fn till(&self, window: &Window, cx: &App) -> f32 {
        let end = self.end.get();
        let wide = f32::from(window.viewport_size().width);
        let known = end.size.width > px(0.)
            && (f32::from(end.right()) + Self::side(window, cx) - wide).abs() < 1.;
        let left = if known {
            f32::from(end.left())
        } else {
            wide - Self::side(window, cx)
        };
        left - SPREAD
    }

    pub(in crate::editor) fn photo(&self, path: &Path, cx: &App) -> (Face, f32) {
        self.gallery(cx).map_or((Face::Blank, 1.), |gallery| {
            let gallery = gallery.read(cx);
            (gallery.face(path), gallery.shape(path))
        })
    }

    pub(in crate::editor) fn tint(&self, path: &Path, cx: &App) -> Tint {
        let gallery = self.gallery(cx);
        let known = gallery.map(|gallery| gallery.read(cx).tint(path));
        known.unwrap_or_else(|| tints::of(&[path]))
    }

    fn gone(&self, tab: &Tab) -> bool {
        self.ghosts.iter().any(|ghost| ghost.id == tab.id)
    }

    pub(in crate::editor) fn flap(
        &self,
        tab: &Tab,
        [left, own]: [f32; 2],
        closes: Option<bool>,
        window: &Window,
        cx: &App,
    ) -> Flap {
        let rise = self.ways.risen(tab.id);
        let ear = Ear::seated([left, own], rise);
        let named = self.named() == Some(tab.id);
        let wide = if self.gone(tab) { MOST } else { own };
        let gallery = self.gallery(cx).map(|gallery| gallery.read(cx));
        let known = gallery.and_then(|gallery| gallery.known(&tab.path));
        let origin = known.and_then(|project| project.origin.as_deref());
        let title_of = |tab: &Tab| {
            tab.editor
                .as_ref()
                .and_then(|editor| editor.read(cx).visit.as_ref())
                .map(|visit| visit.title.clone())
                .unwrap_or_else(|| projects::title(&tab.path))
        };
        let title = title_of(tab);
        let name = Name::of(&title, origin, window);
        let clear = wide - closes.map_or(0., |_| CROSS + 5.);
        let till = if self.on_paper(tab) {
            clear
        } else {
            wide - PAD
        };
        let room = (till - PAD) / LABEL;
        let row = if named || room <= 0. {
            vec![]
        } else {
            let others = self
                .open
                .iter()
                .filter(|other| other.id != tab.id)
                .map(title_of);
            name.tab(&title, others, room, room > SHORT, window)
        };
        let base = BASE + ear.up - Ear::seated([left, own], 1.).up;
        let said = row.into_iter().map(|(word, x)| {
            let at = pos(left + PAD + x * LABEL, base);
            (word, at, LABEL)
        });
        Flap {
            ear,
            tint: self.tint(&tab.path, cx),
            said: said.collect(),
            room: [left, left + clear.min(own)],
            dim: DIM * (1. - rise.clamp(0., 1.)),
            calls: tab.calls,
            closes,
            short: name.width() > (till.min(clear) - PAD) / LABEL,
        }
    }

    pub(in crate::editor) fn crossed(wide: f32) -> bool {
        wide > 60.
    }

    fn closes(&self, tab: &Tab, wide: f32) -> Option<bool> {
        let under = self
            .under
            .filter(|(id, _)| *id == tab.id && !self.takes(*id));
        let shown = self.on_paper(tab) || under.is_some();
        let shown = shown && self.named() != Some(tab.id) && !self.gone(tab);
        (shown && Self::crossed(wide)).then(|| under.is_some_and(|(_, cross)| cross))
    }

    fn heap(&self) -> Vec<&Tab> {
        let front = self.open.iter().position(|tab| self.on_paper(tab));
        let (left, right) = self.open.split_at(front.unwrap_or(self.open.len()));
        left.iter().chain(right.iter().rev()).collect()
    }

    pub(in crate::editor) fn hides(
        &self,
        id: usize,
        flap: &Flap,
        window: &Window,
        cx: &App,
    ) -> bool {
        let front = self.open.iter().find(|tab| self.on_paper(tab));
        let front = front.filter(|front| front.id != id);
        let front = front.and_then(|front| self.ways.seat(front.id));
        let front = front.map(|[left, wide]| [left - LEAN, left + wide + LEAN]);
        let [from, till] = self.room(window, cx);
        let around = [[f32::MIN, from], [till, f32::MAX]];
        around.into_iter().chain(front).any(|by| flap.under(by))
    }

    fn room(&self, window: &Window, cx: &App) -> [f32; 2] {
        let [from, till] = self.strip(window, cx);
        [from - 2. * LEAN, till + 2. * LEAN]
    }

    pub(in crate::editor) fn tab_at(
        &self,
        at: Pos,
        window: &Window,
        cx: &App,
    ) -> Option<(usize, bool)> {
        let [from, till] = self.room(window, cx).map(px);
        let mut heap = self.heap().into_iter().rev();
        heap.find_map(|tab| {
            let seat = self.ways.seat(tab.id)?;
            let ear = Ear::seated(seat, self.ways.risen(tab.id));
            let on = point(at.x, at.y.max(px(ear.up)));
            let own = (from..till).contains(&at.x) && ear.holds(on);
            let closes = || self.closes(tab, seat[1]).is_some() && ear.cross().contains(&at);
            own.then(|| (tab.id, closes()))
        })
    }

    fn tab_pressed(&self, at: Pos, window: &Window, cx: &App) -> Option<(usize, bool)> {
        let hit = self.tab_at(at, window, cx);
        hit.filter(|(id, closes)| self.hand.sought.is_none_or(|own| own == *id && !closes))
    }

    fn tabs(&self, window: &Window, cx: &App) -> gpui::Canvas<()> {
        let [from, till] = self.room(window, cx);
        let covered = self.ways.stage() == Stage::Sheet;
        let tabs = self.ghosts.iter().chain(self.heap());
        let tabs = tabs.filter(|tab| !covered || !self.on_paper(tab));
        let flaps = tabs.filter_map(|tab| {
            let seat = self.ways.seat(tab.id)?;
            let shown = seat[0] - LEAN < till && seat[0] + seat[1] + LEAN > from && seat[1] > 0.5;
            shown.then(|| self.flap(tab, seat, self.closes(tab, seat[1]), window, cx))
        });
        let flaps: Vec<_> = flaps.collect();
        let paint = move |_, (), window: &mut Window, cx: &mut App| {
            let room = Bounds::from_corners(pos(from, 0.), pos(till, EDGE));
            ear::within(room, window, |window| {
                for flap in &flaps {
                    flap.card(flap.ear.alone(), window);
                    flap.write(window, cx);
                }
            });
        };
        canvas(|_, _, _| (), paint).absolute().inset_0()
    }

    fn grasp(&self, window: &Window, cx: &mut Context<Self>) -> Stateful<gpui::Div> {
        let [from, till] = self.room(window, cx);
        gpui::div()
            .id("tabs")
            .absolute()
            .top_0()
            .left(px(from))
            .w(px(till - from))
            .h(px(EDGE))
            .when(self.under.is_some(), |s| s.cursor_pointer())
            .on_hover(cx.listener(|this, over, window, cx| {
                this.pointed = *over;
                this.point(window, cx);
            }))
            .on_mouse_move(cx.listener(|this, _, window, cx| this.point(window, cx)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &MouseDownEvent, window, cx| {
                    let Some((id, closes)) = this.tab_pressed(e.position, window, cx) else {
                        return;
                    };
                    cx.stop_propagation();
                    window.prevent_default();
                    if closes {
                        this.close_tab(id, window, cx);
                    } else {
                        this.press_tab(id, e.position.x, window, cx);
                    }
                }),
            )
            .on_mouse_down(
                MouseButton::Middle,
                cx.listener(|this, e: &MouseDownEvent, window, cx| {
                    if let Some((id, _)) = this.tab_pressed(e.position, window, cx) {
                        cx.stop_propagation();
                        this.close_tab(id, window, cx);
                    }
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, e: &MouseDownEvent, window, cx| {
                    if let Some((id, _)) = this.tab_pressed(e.position, window, cx) {
                        cx.stop_propagation();
                        this.ask_tab(id, e.position, window, cx);
                    }
                }),
            )
    }

    fn cards(&self, window: &Window, cx: &App) -> gpui::Canvas<()> {
        let wide = f32::from(window.viewport_size().width);
        let desks = self.ways.desks().into_iter().filter_map(|desk| {
            let own = desk.editor.entity_id();
            let tab = self
                .open
                .iter()
                .chain(&self.ghosts)
                .find(|tab| tab.of(own))?;
            let seat = self.ways.seat(tab.id)?;
            let mut flap = self.flap(tab, seat, self.closes(tab, seat[1]), window, cx);
            flap.ear.up = flap.ear.up.min(EDGE);
            Some((desk.by, flap))
        });
        let desks: Vec<_> = desks.collect();
        let paint = move |_, (), window: &mut Window, cx: &mut App| {
            for (by, flap) in &desks {
                let side = [by.max(0.), (by + wide).min(wide)];
                let room = Bounds::from_corners(pos(side[0], 0.), pos(side[1], BAR));
                ear::within(room, window, |window| {
                    ear::behind(side, window);
                    flap.card(flap.ear.across(window), window);
                    flap.write(window, cx);
                    ear::lip(side, BAR, window);
                });
            }
        };
        canvas(|_, _, _| (), paint).absolute().inset_0()
    }

    pub(in crate::editor) fn name_seat(&self, id: usize) -> Option<NameSeat> {
        let seat = self.ways.seat(id)?;
        let sunk = Ear::seated(seat, self.ways.risen(id)).up - Ear::seated(seat, 1.).up;
        let [left, wide] = seat;
        let corner = pos(left + PAD - 5., sunk + MIDDLE - 12.5);
        Some(NameSeat {
            bounds: Bounds::new(corner, size(px(wide - 2. * (PAD - 5.)), px(25.))),
            inset: px(5.),
            size: LABEL,
            background: CREAM,
        })
    }

    pub(in crate::editor) fn rename_tab(
        &self,
        id: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tab = self
            .open
            .iter()
            .find(|tab| !tab.watch && tab.id == id && tabs::may_rename(&tab.path, cx));
        let Some((tab, seat)) = tab.zip(self.name_seat(id)) else {
            return;
        };
        self.front.update(cx, |front, cx| {
            let project = stash::Thing::Project(projects::Target::new(tab.path.clone()));
            front.rename_thing(project, seat.bounds.origin, window, cx);
            front.seat_name(seat, cx);
        });
    }

    fn home_key(
        &self,
        here: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let edge = margin(window.viewport_size().width.into());
        let name = bar_name(window.viewport_size());
        let folders = self
            .gallery(cx)
            .and_then(|gallery| gallery.read(cx).folders());
        let word = move |_: Bounds<Pixels>, (), window: &mut Window, _: &mut App| {
            if let Some(folders) = folders {
                folders.paint_name(name, INK, window);
            }
        };
        div()
            .id("home")
            .absolute()
            .left(px(edge - 10.))
            .top(px(MIDDLE - 16.))
            .w(px(KEY + 10.))
            .h(px(32.))
            .rounded(px(DROP))
            .when(!here, |s| s.cursor_pointer().hover(|s| s.bg(rgb(PATCH))))
            .child(
                image(&crate::icons::TAB_LOGO)
                    .absolute()
                    .left(px(10.))
                    .top(px(6.))
                    .size(px(20.)),
            )
            .child(canvas(|_, _, _| (), word).absolute().inset_0())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.press_home(window, cx)),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, e: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.ask_about(e.position, window, cx);
                }),
            )
    }

    pub(in crate::editor) fn uncovered(
        &self,
        alone: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let offer = alone.then(|| self.offer(true, f32::MAX, window, cx));
        let open = offer.as_ref().is_some_and(|offer| offer.read(cx).is_open());
        let layer = || div().absolute().inset_0();
        let bare = window.is_bare();
        let keys = window_keys(CREAM, window, cx, Self::quit);
        let bar = row().absolute().top_0().left_0().right_0().h(px(BAR));
        let bar = bar
            .when(bare, |s| s.child(grip(window, cx)))
            .when(!bare, |s| s.justify_end())
            .children(offer)
            .children(keys);
        let shade = open.then(|| layer().occlude());
        layer().children(shade).child(bar).into_any_element()
    }

    fn room_to_offer(&self, window: &Window, cx: &App) -> f32 {
        let [from, till] = self.strip(window, cx);
        let taken = self.offer.read(cx).wide();
        let count = self.open.len() as f32;
        let tabs = count * FRONT + (count - 1.).max(0.) * APART;
        let own = if taken > 0. { taken } else { -SPREAD };
        till - from + own - tabs
    }

    fn offer_place(&self, room: f32, window: &Window, cx: &mut Context<Self>) -> Div {
        let offer = self.offer(false, room, window, cx);
        let says = offer.read(cx).says();
        let place = div().flex_none().when(!says, |s| s.ml(px(-SPREAD)));
        if self.ways.stage() == Stage::Sheet {
            place.child(offer.update(cx, |offer, cx| offer.signs(cx)))
        } else {
            place.child(offer)
        }
    }

    pub(in crate::editor) fn bar(
        &mut self,
        home: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let (broad, side) = (broad(window), Self::side(window, cx));
        let gallery = self.gallery(cx);
        let scrolled = home
            && gallery
                .as_ref()
                .is_some_and(|gallery| gallery.read(cx).scrolled());
        let state = |this: &Self, editor: &Entity<Editor>, cx: &mut Context<Self>| {
            let cut = this.cut.clone();
            editor.clone().update(cx, |editor, cx| {
                editor.file_bar.update(cx, |bar, _| bar.gap = cut);
                editor.state_of_things(broad, cx)
            })
        };
        let line = || {
            let line = row().absolute().right(px(side)).gap(px(SPREAD));
            line.h(px(2. * MIDDLE))
        };
        let rest = home.then(|| {
            let seat = gallery.and_then(|gallery| gallery.read(cx).seat());
            let seat = seat.map(|seat| {
                let place = div().relative().flex_none().w(px(SEARCH)).h(px(TALL));
                place.child(measured(seat))
            });
            line()
                .children(self.home.as_ref().map(|editor| state(self, editor, cx)))
                .children(seat)
                .child(self.offer_place(f32::MAX, window, cx))
        });
        let tools = (!home).then(|| {
            let tabs = self.tabs(window, cx);
            let flat = self.ways.stage() != Stage::Sheet;
            let cards = flat.then(|| self.cards(window, cx));
            let opening = self.ways.stage() == Stage::Sheet && !self.at_home();
            let notes = (!opening).then(|| state(self, self.paper(), cx).flex_none());
            let offer = self.offer_place(self.room_to_offer(window, cx), window, cx);
            let end = line()
                .children(notes)
                .child(offer)
                .child(measured(self.end.clone()));
            div()
                .absolute()
                .inset_0()
                .on_scroll(cx.listener(|this, e: &ScrollEvent, window, cx| {
                    this.roll(e, window, cx);
                }))
                .child(tabs)
                .children(cards)
                .child(self.grasp(window, cx))
                .child(end)
        });
        let keys = window_keys(INK, window, cx, Self::quit);
        let mark = div().absolute().left_0().right_0().top(px(BAR)).h(px(2.));
        div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(BAR))
            .bg(rgb(CREAM))
            .text_color(rgb(INK))
            .font_family(fonts::TITLE)
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(TEXT))
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .child(row().absolute().inset_0().child(grip(window, cx)))
            .child(self.home_key(home, window, cx))
            .children(rest)
            .children(tools)
            .children(keys.map(|keys| keys.absolute().right_0().top_0()))
            .when(scrolled, |s| s.child(mark.bg(rgb(INK))))
            .into_any_element()
    }
}
