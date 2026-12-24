mod cabinet;
mod flight;
mod head;
mod shelves;
mod tiles;

use super::*;
use crate::editor::{
    layout::Type,
    motion::{self, Slide},
    stash::{Saved, nodes::SHELF},
};
use flight::Flight;
use gemma::profiler;
use gpui::{AnyView, App, Entity, Focusable, ScrollHandle, StyleRefinement, Task, WeakEntity};
use gpui_component::{
    ActiveTheme,
    input::{self, Input, InputEvent, InputState},
    scroll::{Scrollbar, ScrollbarHandle, ScrollbarShow},
};
use head::Menu;
use print::{Pose, Print};
pub(super) use shelves::OWN;
use shelves::{Arrangement, PROJECT, Pile, Rack, Sign, Spot, Ware};
use std::{cell::Cell, sync::Arc};

gpui::actions!(gemma, [OpenLibrary, ReplaceNode]);
const CANVAS_CONTEXT: &str = "GemmaCanvas";

const HEAD: f32 = 72.;
const CAPTION: f32 = 96.;
const CAPTION_GAP: f32 = 28.;
const SIDE: f32 = 26.;
const SOCKET: f32 = 11.;
const SOCKET_GAP: f32 = 6.;
const SOCKET_WIDTH: f32 = 230.;
const SOCKETS_GAP: f32 = 16.;
const BANNER: f32 = 44.;
const INDEX_WIDTH: f32 = 134.;
const INDEX_PAD: f32 = 12.;
const SHELVES: f32 = ADD_INSET + INDEX_WIDTH + 24.;
const PAD: f32 = 24.;
const FRONT: f32 = 18.;
const CANVAS: f32 = 72.;
const CHOICE: f32 = 31.;
const LIFT: f32 = 2.5;
const GROWTH: f32 = 0.07;
const GROWTH_HEIGHT: f32 = 4.;
const BAR_INSET: f32 = 4.;

const OPEN: u64 = 260;
const SHUT: u64 = 200;
const RISE: u64 = 130;
const FRAME: u64 = 200;
const SCROLL: u64 = 260;
const SHUFFLE: u64 = 240;
const TURN: u64 = 240;

const GLASS: u32 = 0x142326;
const AMBER: u32 = 0xffb45c;
const WARNING: u32 = 0xffc570;
const SAID: u32 = 0xc3cbcd;
pub(super) const FAINT: u32 = 0x5f6460;
const FAULT: u32 = 0xa53527;
const PACKAGE: f32 = 120.;
const CODE: f32 = 24.;

#[derive(Clone, Copy, Default, PartialEq)]
struct Space {
    scale: f32,
    width: f32,
    top: f32,
    height: f32,
}

impl Space {
    fn new(view: gpui::Size<Pixels>, banner: bool) -> Self {
        let large = view.width >= px(1500.) && view.height >= px(900.);
        let (scale, shelf) = if large { (0.52, 1016.) } else { (0.41, 836.) };
        let around = SHELVES + PAD + FRONT;
        let top = HEAD + if banner { BANNER } else { 0. };
        Self {
            scale,
            width: (f32::from(view.width) - CANVAS).min(shelf + around),
            top,
            height: (f32::from(view.height) - top - CAPTION).max(0.),
        }
    }

    fn shelf(&self) -> f32 {
        self.width - SHELVES - PAD - FRONT
    }
}

#[derive(Clone, Default)]
pub(super) struct Reel(pub Rc<Cell<Turn>>);

#[derive(Clone, Copy, Default)]
pub(super) struct Turn {
    pub offset: f32,
    pub height: f32,
    pub pulled: bool,
}

impl ScrollbarHandle for Reel {
    fn offset(&self) -> Pos {
        pos(0., -self.0.get().offset)
    }

    fn set_offset(&self, offset: Pos) {
        self.0.set(Turn {
            offset: -f32::from(offset.y),
            pulled: true,
            ..self.0.get()
        });
    }

    fn content_size(&self) -> gpui::Size<Pixels> {
        size(px(0.), px(self.0.get().height))
    }
}

#[derive(Clone, Copy)]
struct Trace {
    bounds: Bounds<Pixels>,
    opacity: f32,
    most: Pixels,
}

#[derive(Default)]
struct Scene {
    devices: Vec<(Spot, Trace)>,
    signs: Vec<(Sign, Trace)>,
    posts: Vec<(Sign, Trace)>,
    rails: Vec<Trace>,
}

struct Shuffle {
    from: Scene,
    slide: Slide,
}

impl Trace {
    fn still(bounds: Bounds<Pixels>) -> Self {
        Self {
            bounds,
            opacity: 1.,
            most: bounds.size.width,
        }
    }

    fn next(old: Option<Self>, bounds: Bounds<Pixels>, t: f32, time: f32) -> Self {
        let new = Self::still(bounds);
        let Some(old) = old else {
            return Self {
                opacity: ((time - 0.35) / 0.65).clamp(0., 1.),
                ..new
            };
        };
        Self {
            bounds: flight::between(old.bounds, bounds, t),
            opacity: old.opacity + (1. - old.opacity) * t,
            most: old.most.max(new.most),
        }
    }

    fn leave(self, time: f32) -> Option<Self> {
        let opacity = self.opacity * (1. - time / 0.4);
        (opacity > 0.).then_some(Self { opacity, ..self })
    }
}

impl Scene {
    fn new(plan: &Arrangement, shuffle: Option<&Shuffle>, now: Instant) -> Self {
        let none = Self::default();
        let (from, t, time) = shuffle.map_or((&none, 1., 1.), |s| {
            (&s.from, s.slide.at(now), s.slide.progress(now))
        });
        let still = shuffle.is_none();
        let trace = |old: Option<Trace>, bounds| {
            if still {
                Trace::still(bounds)
            } else {
                Trace::next(old, bounds, t, time)
            }
        };
        let mut new = Self::default();
        for (spot, old) in &from.devices {
            if plan.find(&spot.key).is_none()
                && let Some(old) = old.leave(time)
            {
                new.devices.push((spot.clone(), old));
            }
        }
        for spot in &plan.spots {
            let old = from.devices.iter().find(|(old, _)| old.key == spot.key);
            let mut trace = trace(old.map(|(_, trace)| *trace), spot.device);
            trace.bounds.size = spot.device.size;
            new.devices.push((spot.clone(), trace));
        }
        let placed = |old: &[(Sign, Trace)], place: fn(&shelves::Group) -> Option<_>| {
            let mut new = vec![];
            for (sign, old) in old {
                let stays =
                    |g: &shelves::Group| g.sign.package == sign.package && place(g).is_some();
                if !plan.groups.iter().any(stays) {
                    new.extend(old.leave(time).map(|old| (sign.clone(), old)));
                }
            }
            for group in &plan.groups {
                if let Some(bounds) = place(group) {
                    let mut old = old.iter();
                    let old = old.find(|(sign, _)| sign.package == group.sign.package);
                    let trace = trace(old.map(|(_, trace)| *trace), bounds);
                    new.push((group.sign.clone(), trace));
                }
            }
            new
        };
        new.signs = placed(&from.signs, |g| (g.count > 0).then_some(g.heading));
        new.posts = placed(&from.posts, |g| g.post);
        for (i, bounds) in plan.edges.iter().enumerate() {
            new.rails.push(trace(from.rails.get(i).copied(), *bounds));
        }
        let more = from.rails.iter().skip(plan.edges.len());
        new.rails.extend(more.filter_map(|old| old.leave(time)));
        new
    }

    fn shift(&mut self, y: f32) {
        let devices = self.devices.iter_mut().map(|(_, trace)| trace);
        let placed = self.signs.iter_mut().chain(&mut self.posts);
        let placed = placed.map(|(_, trace)| trace);
        for trace in devices.chain(placed).chain(&mut self.rails) {
            trace.bounds.origin.y += px(y);
        }
    }
}

#[derive(PartialEq)]
struct Order {
    query: String,
    swap: Option<String>,
    unfolded: Option<String>,
    space: Space,
}

pub(in crate::editor) struct Tray {
    search: Entity<InputState>,
    open: Slide,
    turned: Slide,
    space: Space,
    plan: Arrangement,
    order: Option<Order>,
    stale: bool,
    version: usize,
    shuffle: Option<Shuffle>,
    reel: Reel,
    travel: Slide,
    frame: Slide,
    index: ScrollHandle,
    followed: (f32, Pixels),
    lifted: Option<String>,
    lifts: HashMap<String, Slide>,
    devices: HashMap<String, Entity<Device>>,
    drawn: HashMap<String, Bounds<Pixels>>,
    restless: HashSet<String>,
    settling: Option<Task<()>>,
    flight: Option<Flight>,
    published: Option<String>,
    unfolded: Option<String>,
    lead: Option<String>,
    menu: Option<Menu>,
}

impl Tray {
    pub(in crate::editor) fn new(window: &mut Window, cx: &mut Context<Editor>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx));
        cx.subscribe(&search, |this, _, e: &InputEvent, cx| {
            if matches!(e, InputEvent::Change) {
                this.restock(cx);
                cx.notify();
            }
        })
        .detach();
        cx.background_spawn(async {
            instruments::picker::color_wheel();
        })
        .detach();
        Self {
            search,
            open: Slide::rest(0.),
            turned: Slide::rest(0.),
            space: Space::default(),
            plan: Arrangement::default(),
            order: None,
            stale: true,
            version: 0,
            shuffle: None,
            reel: Reel::default(),
            travel: Slide::rest(0.),
            frame: Slide::rest(0.),
            index: ScrollHandle::new(),
            followed: (0., px(0.)),
            lifted: None,
            lifts: HashMap::new(),
            devices: HashMap::new(),
            drawn: HashMap::new(),
            restless: HashSet::new(),
            settling: None,
            flight: None,
            published: None,
            unfolded: None,
            lead: None,
            menu: None,
        }
    }

    pub(in crate::editor) fn outdate(&mut self) {
        self.stale = true;
    }

    pub(in crate::editor) fn restale(&mut self) {
        self.stale = true;
        self.version += 1;
    }

    pub(super) fn publish(&mut self, kind: Option<String>) {
        self.published = kind;
    }

    fn at(&self) -> usize {
        let lifted = self.lifted.as_ref();
        lifted.and_then(|key| self.plan.find(key)).unwrap_or(0)
    }

    fn spot(&self) -> Option<&Spot> {
        self.plan.spots.get(self.at())
    }

    fn lift(&mut self, at: usize) {
        let Some(spot) = self.plan.spots.get(at) else {
            return;
        };
        let now = Instant::now();
        let (key, group) = (spot.key.clone(), spot.group);
        if self.frame.end() != group as f32 {
            self.frame.go(group as f32, motion::span(FRAME), now);
        }
        if self.lifted.as_ref() == Some(&key) {
            return;
        }
        let mut go = |key: String, to| {
            let lift = self.lifts.entry(key).or_insert(Slide::rest(0.));
            lift.go(to, motion::span(RISE), now);
        };
        if let Some(old) = self.lifted.take() {
            go(old, 0.);
        }
        go(key.clone(), 1.);
        self.lifted = Some(key);
    }

    fn show(&mut self, at: usize) {
        self.lift(at);
        let goal = self.plan.reveal(at, self.travel.end(), self.space.height);
        self.scroll(goal, motion::span(SCROLL));
    }

    fn turn_to(&mut self, at: usize) {
        self.lift(at);
        let (top, _) = self.plan.band(at);
        self.scroll(top, motion::span(SCROLL));
    }

    fn scroll(&mut self, offset: f32, span: Duration) {
        let offset = self.plan.limit(offset, self.space.height);
        self.travel.go(offset, span, Instant::now());
    }

    fn follow(&mut self, pointer: Pos) {
        let offset = self.travel.end();
        let local = pointer - pos(SHELVES, self.space.top - offset);
        let inside =
            (px(self.space.top)..px(self.space.top + self.space.height)).contains(&pointer.y);
        let under = self.plan.at(local).filter(|_| inside);
        let near = || self.plan.in_view(self.at(), offset, self.space.height);
        self.lift(under.unwrap_or_else(near));
    }

    fn show_pile(&self, at: usize, offset: f32) -> f32 {
        let spots = &self.plan.spots;
        let Some(kind) = spots.get(at).map(|spot| &spot.kind) else {
            return offset;
        };
        let last = spots.iter().rposition(|spot| spot.kind == *kind);
        let below = last.map(|last| self.plan.band(last).1 - offset);
        if self.unfolded.as_ref() == Some(kind) && below > Some(self.space.height) {
            return self.plan.limit(self.plan.band(at).0, self.space.height);
        }
        offset
    }

    fn arrange(&mut self, plan: Arrangement, order: Order, start: Option<usize>) {
        let now = Instant::now();
        let same = |old: &Order| old.space == order.space;
        let visible = self.open.at(now) > 0. && self.order.as_ref().is_some_and(same);
        let searched = !order.query.trim().is_empty()
            && self
                .order
                .as_ref()
                .is_none_or(|old| old.query != order.query);
        let before = self.travel.at(now);
        let mut from = Scene::new(&self.plan, self.shuffle.as_ref(), now);
        let kept = self.lifted.as_ref().and_then(|key| plan.find(key));
        let near = self.at().min(plan.spots.len().saturating_sub(1));
        let at = start.or(kept).unwrap_or(near);
        self.plan = plan;
        self.order = Some(order);
        self.stale = false;
        let spots = &self.plan.spots;
        self.lifts
            .retain(|key, _| spots.iter().any(|spot| spot.key == *key));
        self.lift(at);
        let after = self.plan.reveal(
            at,
            if searched { 0. } else { self.travel.end() },
            self.space.height,
        );
        let after = start.map_or(after, |at| self.show_pile(at, after));
        self.travel = Slide::rest(after);
        if visible {
            from.shift(after - before);
            self.shuffle = Some(Shuffle {
                from,
                slide: Slide::new(0., 1., motion::span(SHUFFLE), now),
            });
        } else {
            self.shuffle = None;
            self.frame = Slide::rest(self.frame.end());
            for lift in self.lifts.values_mut() {
                *lift = Slide::rest(lift.end());
            }
        }
    }

    fn follow_frame(&mut self, now: Instant) {
        let length = self.index.bounds().size.height;
        let followed = (self.frame.at(now), length);
        if length <= px(0.) || followed == self.followed {
            return;
        }
        self.followed = followed;
        let top = 4. + followed.0 * CHOICE;
        let hidden = 8. + self.plan.groups.len() as f32 * CHOICE - f32::from(length);
        let offset = -f32::from(self.index.offset().y);
        let offset = offset
            .max(top + 2. * CHOICE + 4. - f32::from(length))
            .min(top - CHOICE - 4.)
            .clamp(0., hidden.max(0.));
        self.index.set_offset(pos(0., -offset));
    }

    fn advance(&mut self, open: bool, packages: bool, now: Instant) -> bool {
        let span = if open { OPEN } else { SHUT };
        self.open
            .go(f32::from(u8::from(open)), motion::span(span), now);
        let packages = f32::from(u8::from(packages));
        if self.open.at(now) > 0. {
            self.turned.go(packages, motion::span(TURN), now);
        } else {
            self.turned = Slide::rest(packages);
        }
        let turn = self.reel.0.get();
        if turn.pulled {
            let offset = self.plan.limit(turn.offset, self.space.height);
            self.travel = Slide::rest(offset);
            self.lift(self.plan.in_view(self.at(), offset, self.space.height));
        }
        let hidden = self.plan.limit(f32::MAX, self.space.height);
        self.reel.0.set(Turn {
            offset: self.travel.at(now),
            height: hidden + self.space.height - 2. * BAR_INSET,
            pulled: false,
        });
        self.follow_frame(now);
        if (self.shuffle.as_ref()).is_some_and(|shuffle| !shuffle.slide.moving(now)) {
            self.shuffle = None;
        }
        self.lifts
            .retain(|_, lift| lift.moving(now) || lift.end() > 0.);
        [&self.open, &self.turned, &self.travel, &self.frame]
            .into_iter()
            .chain(self.lifts.values())
            .any(|slide| slide.moving(now))
            || self.shuffle.is_some()
    }
}

struct Device {
    editor: WeakEntity<Editor>,
    kind: String,
    look: Look,
    rest: Option<Edition>,
    lifted: Option<Edition>,
}

#[derive(Clone, Copy, PartialEq)]
struct Look {
    place: Pos,
    scale: f32,
    lift: f32,
    opacity: f32,
    text: f32,
    stand: Stand,
    version: usize,
}

#[derive(Clone, Copy, PartialEq)]
struct Stand {
    bounds: Bounds<Pixels>,
    scale: f32,
    lifted: bool,
}

impl Stand {
    fn new(size: gpui::Size<Pixels>, scale: f32, lifted: bool, pixels: f32) -> Self {
        let home = settled(Bounds::new(Pos::default(), size), pixels);
        let (home, growth) = risen(home, f32::from(u8::from(lifted)));
        let whole = |v: Pixels| px((f32::from(v) * pixels).floor() / pixels);
        Self {
            bounds: home - home.origin.map(whole),
            scale: scale * growth,
            lifted,
        }
    }
}

struct Edition {
    stand: Stand,
    version: usize,
    pixels: f32,
    rem: Pixels,
    text: gpui::TextStyle,
    print: Option<Rc<Print>>,
}

impl Device {
    fn card(
        editor: &WeakEntity<Editor>,
        kind: &str,
        bounds: Bounds<Pixels>,
        scale: f32,
        lift: f32,
        cx: &mut App,
    ) -> Option<Div> {
        let card = editor.update(cx, |editor, cx| {
            editor.at_scale(scale, |editor| {
                let data = editor.library_card(kind)?;
                let guise = Guise::Stocked(lift);
                Some(editor.render_card(data, kind, guise, cx))
            })
        });
        Some(cards::place(card.ok().flatten()?, bounds))
    }

    fn print(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Rc<Print>> {
        let Look { stand, version, .. } = self.look;
        let (pixels, rem) = (window.scale_factor(), window.rem_size());
        let text = window.text_style();
        let edition = if stand.lifted {
            &mut self.lifted
        } else {
            &mut self.rest
        };
        if let Some(old) = edition
            && old.stand == stand
            && old.version == version
            && (old.pixels, old.rem) == (pixels, rem)
            && old.text == text
        {
            return old.print.clone();
        }
        let _span = profiler::node_span("library: print", &self.kind);
        let (editor, kind) = (&self.editor, &self.kind);
        let lift = f32::from(u8::from(stand.lifted));
        let print = Print::new(stand.bounds.size, window, cx, |cx| {
            Self::card(editor, kind, stand.bounds, stand.scale, lift, cx)
        });
        let print = print.map(Rc::new);
        *edition = Some(Edition {
            stand,
            version,
            pixels,
            rem,
            text,
            print: print.clone(),
        });
        if let Some(print) = &print {
            Self::develop(print, cx);
        }
        print
    }

    fn develop(print: &Rc<Print>, cx: &mut Context<Self>) {
        let paths = print.paths();
        if paths.is_empty() {
            return;
        }
        let pictures = cx.background_spawn(async move {
            let _span = profiler::span("library: pictures");
            paths.iter().map(mesh::Group::picture).collect()
        });
        let print = Rc::downgrade(print);
        cx.spawn(async move |this, cx| {
            let pictures = pictures.await;
            let Some(print) = print.upgrade() else {
                return;
            };
            print.develop(pictures);
            let _ = this.update(cx, |this, cx| {
                cx.notify();
                let _ = this.editor.update(cx, |editor, cx| editor.redraw(cx));
            });
        })
        .detach();
    }
}

impl Render for Device {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = self.look;
        let whole = div().size_full().opacity(look.opacity);
        let Look { stand, scale, .. } = look;
        let growth = scale / stand.scale;
        if let Some(print) = self.print(window, cx) {
            let pose = if growth == 1. {
                Pose::STILL
            } else {
                Pose {
                    shift: look.place - stand.bounds.origin * growth,
                    scale: growth,
                    text: look.text / stand.scale,
                    glow: look.lift,
                }
            };
            return whole.child(print.show(pose));
        }
        let _span = profiler::node_span("library: no print", &self.kind);
        let (editor, kind) = (self.editor.clone(), self.kind.clone());
        let bounds = Bounds::new(look.place, stand.bounds.size.map(|v| v * growth));
        whole
            .children(Self::card(&editor, &kind, bounds, scale, look.lift, cx))
            .child(canvas(
                |_, _, _| (),
                move |_, _, _, cx| {
                    if mesh::take_restless() {
                        let _ = editor.update(cx, |editor, cx| editor.settle_device(kind, cx));
                    }
                },
            ))
    }
}

fn settled(device: Bounds<Pixels>, pixels: f32) -> Bounds<Pixels> {
    let whole = |v: Pixels| px((f32::from(v) * pixels).round() / pixels);
    let corner = point(whole(device.left()), whole(device.bottom()));
    Bounds::new(corner - point(px(0.), device.size.height), device.size)
}

fn risen(rest: Bounds<Pixels>, lift: f32) -> (Bounds<Pixels>, f32) {
    let growth = GROWTH.min(GROWTH_HEIGHT / f32::from(rest.size.height).max(1.)) * lift;
    let grown = rest.size.map(|v| v * growth);
    let bounds = Bounds::new(
        rest.origin - point(grown.width * 0.5, grown.height + px(LIFT * lift)),
        rest.size + grown,
    );
    (bounds, 1. + growth)
}

fn over(bounds: Bounds<Pixels>) -> Div {
    let level = canvas(
        |_, _, _| (),
        |bounds, _, window, _| window.paint_layer(bounds, |_| ()),
    );
    cards::place(div(), bounds).child(level.size_full())
}

pub(super) fn blend(from: u32, to: u32, t: f32) -> u32 {
    let part = |shift: u32| {
        let at = |color: u32| (color >> shift & 0xff) as f32;
        ((at(from) + (at(to) - at(from)) * t).round() as u32) << shift
    };
    part(16) | part(8) | part(0)
}

pub(super) fn fade(angle: f32, from: u32, to: u32) -> gpui::Background {
    linear_gradient(
        angle,
        linear_color_stop(rgba(from), 0.),
        linear_color_stop(rgba(to), 1.),
    )
}

pub(super) fn one_line(text: Div) -> Div {
    text.min_w_0().line_clamp(1).text_ellipsis()
}

const HEAVY: &str = "Noto Sans";

fn heavy(text: impl Into<String>) -> Div {
    div()
        .when(cfg!(target_os = "linux"), |s| s.font_family(HEAVY))
        .font_weight(FontWeight::BOLD)
        .child(text.into())
}

pub(super) fn head() -> Div {
    row()
        .h(px(HEAD))
        .pl(px(ADD_INSET + ADD_SIZE + 16.))
        .pr(px(PAD))
        .gap(px(10.))
        .bg(instruments::ramp(0x2b3134, 0x22272a))
        .border_b_1()
        .border_color(rgb(0x0b0d0e))
}

pub(super) fn tool() -> Div {
    row()
        .flex_none()
        .h(px(36.))
        .px(px(13.))
        .gap(px(7.))
        .rounded(px(6.))
        .border_1()
        .border_color(rgb(0x121618))
        .bg(rgb(0x363e42))
        .hover(|s| s.bg(rgb(0x465056)))
        .cursor_pointer()
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
}

impl Editor {
    fn at_scale<T>(&mut self, scale: f32, draw: impl FnOnce(&mut Self) -> T) -> T {
        let camera = Camera {
            pan: Pos::default(),
            log_zoom: scale.log2(),
        };
        let camera = std::mem::replace(&mut self.camera, camera);
        let part = draw(self);
        self.camera = camera;
        part
    }

    fn settle_device(&mut self, kind: String, cx: &mut Context<Self>) {
        self.tray.restless.insert(kind);
        if self.tray.settling.is_none() {
            self.tray.settling = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(mesh::STILL).await;
                let _ = this.update(cx, |this, cx| {
                    this.tray.settling = None;
                    for kind in std::mem::take(&mut this.tray.restless) {
                        if let Some(device) = this.tray.devices.get(&kind) {
                            App::notify(cx, device.entity_id());
                        }
                    }
                    this.redraw(cx);
                });
            }));
        }
    }

    fn swap_kind(&self) -> Option<&str> {
        let Picker::Swap(id) = self.picker.as_ref()? else {
            return None;
        };
        self.node_kind(id)
    }

    pub(super) fn focus_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.authoring.close_packages();
        if self.picker.is_none() {
            self.focus.focus(window);
        } else {
            self.tray.search.update(cx, |input, cx| {
                input.set_value("", window, cx);
                input.focus(window, cx);
            });
        }
    }

    pub(super) fn shut_library(&mut self, window: &mut Window) {
        self.picker = None;
        self.focus.focus(window);
    }

    pub(super) fn focus_search(&self, window: &mut Window, cx: &App) {
        window.focus(&self.tray.search.focus_handle(cx));
    }

    fn restock(&mut self, cx: &App) {
        if self.picker.is_none() {
            return;
        }
        let order = Order {
            query: self.tray.search.read(cx).value().to_string(),
            swap: self.swap_kind().map(str::to_owned),
            unfolded: self.tray.unfolded.clone(),
            space: self.tray.space,
        };
        if !self.tray.stale && self.tray.order.as_ref() == Some(&order) {
            return;
        }
        let library = &self.worker.library;
        let fonts = &self.typography;
        let ticket =
            |name: &str, origin: Option<&str>| cabinet::ticket_width(name, origin, fonts, cx);
        let extent = |kind: &str| {
            let fallback = size(px(FALLBACK_WIDTH), px(HEADER));
            let layout = self.library_layouts.get(kind);
            let natural = layout.map_or(fallback, |layout| layout.bounds.size);
            natural.map(|v| v * order.space.scale)
        };
        let labels = &self.worker.snapshot.project.labels;
        let swap = order.swap.as_deref();
        let rack = self.rack(order.space.scale);
        let shelves = shelves::stock(library, labels, &rack, swap, &order.query, extent, ticket);
        let plan = Arrangement::new(shelves, order.space.shelf(), |sign| {
            cabinet::plate(sign, fonts, cx)
        });
        let last = self.tray.order.as_ref();
        let bare = self.tray.plan.spots.is_empty();
        let searched = |last: &Order| last.query == order.query && !bare;
        let lead = self.tray.lead.take().and_then(|key| plan.find(&key));
        let kinds = self.kinds();
        let published = self.tray.published.as_ref();
        let published = published.and_then(|key| plan.find(kinds.tile(key)));
        let start = if let Some(new) = published {
            self.tray.published = None;
            Some(new)
        } else if lead.is_some() {
            lead
        } else if !order.query.trim().is_empty() && !last.is_some_and(searched) {
            Some(plan.best)
        } else if let Some(swap) = &order.swap
            && last.is_none_or(|last| last.swap != order.swap)
        {
            let package = shelves::package(&library[kinds.tile(swap)].stem);
            let mut groups = plan.groups.iter();
            let group = groups.position(|group| group.sign.package == package);
            group.and_then(|group| plan.first_of(group))
        } else {
            None
        };
        self.tray.arrange(plan, order, start);
    }

    pub(super) fn show_published(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.tray.published.is_some()
            && self.picker.is_some()
            && !self.tray.search.read(cx).value().is_empty()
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
        self.tray.space = Space::new(view, self.worker.code_trouble().is_some());
        self.restock(cx);
        let open = self.picker.is_some();
        let packages = self.authoring.packages_open();
        self.settle_menu(window, cx);
        let packages = packages || !open && self.tray.turned.end() > 0.;
        let moving = self.tray.advance(open, packages, now);
        if self.advance_flight(now) || moving {
            cx.on_next_frame(window, |this, _, cx| this.redraw(cx));
        }
    }

    pub(super) fn library_key(
        &mut self,
        key: &str,
        cmd: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.tray.menu.is_some() {
            return self.library_menu_key(key, window, cx);
        }
        let spot = self.tray.spot().cloned();
        match key {
            "escape" => self.shut_library(window),
            "enter" | "return" => {
                if let Some(spot) = spot {
                    self.place(&spot.key, None, window, cx);
                }
            }
            "e" if cmd => {
                if let Some(spot) = spot.filter(|spot| !spot.kind.is_empty()) {
                    self.edit_source(catalog::Destination::Kind(spot.kind), window, cx);
                }
            }
            "down" | "up" if cmd => {
                if let Some(spot) = spot {
                    self.unfold(&spot.kind, key == "down", cx);
                }
            }
            "f2" => {
                if let Some((thing, at)) = self.lifted_thing() {
                    self.rename_thing(thing, at, window, cx);
                }
            }
            _ => return false,
        }
        true
    }

    pub(super) fn place(
        &mut self,
        key: &str,
        press: Option<Pos>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let spot = self.tray.plan.find(key).map(|at| &self.tray.plan.spots[at]);
        let kind = spot.map_or(key, |spot| &spot.kind).to_owned();
        let kind = kind.as_str();
        let ware = spot.and_then(|spot| spot.ware.as_ref());
        let usable = match ware {
            Some(ware) => ware.trouble.is_none(),
            None => self.worker.library.contains_key(kind),
        };
        let saved = ware.map(|ware| ware.saved.clone());
        if !usable {
            return;
        }
        self.focus.focus(window);
        let view = window.viewport_size();
        match self.picker.take() {
            Some(Picker::Add { aim }) => {
                let initial = match &saved {
                    Some(saved) => self.block_position(saved, kind, aim, view),
                    None => self.initial_position(kind, aim, view),
                };
                if let Some(press) = press {
                    self.pointer = press;
                    self.drag = Some(Drag::Create {
                        kind: kind.into(),
                        saved: saved.clone(),
                        initial,
                        press,
                    });
                    self.take_out(key, kind, saved, None);
                } else {
                    self.take_out(key, kind, saved.clone(), Some(initial));
                    self.reveal_new(kind, initial, view);
                    self.add_node(kind.into(), saved, initial);
                }
            }
            Some(Picker::Swap(id)) => {
                let position = self.positions[&id];
                self.take_out(key, kind, saved.clone(), Some(position));
                self.reveal_new(kind, position, view);
                self.worker.queue(match saved {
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

    fn tray_keys(&self, tray: Div, cx: &Context<Self>) -> Div {
        fn go<A: 'static>(
            cx: &Context<Editor>,
            next: impl Fn(&Arrangement, usize) -> usize + 'static,
        ) -> impl Fn(&A, &mut Window, &mut App) + 'static {
            cx.listener(move |this, _, _, cx| {
                let at = next(&this.tray.plan, this.tray.at());
                this.tray.show(at);
                cx.stop_propagation();
                this.redraw(cx);
            })
        }
        fn leap<A: 'static>(
            cx: &Context<Editor>,
            back: bool,
        ) -> impl Fn(&A, &mut Window, &mut App) + 'static {
            cx.listener(move |this, _, _, cx| {
                let at = this.tray.plan.leap(this.tray.at(), back);
                this.tray.turn_to(at);
                cx.stop_propagation();
                this.redraw(cx);
            })
        }
        let browsing = self.tray.search.read(cx).value().is_empty();
        tray.capture_action::<input::MoveUp>(go(cx, move |plan, at| {
            if browsing {
                plan.across(at, true)
            } else {
                plan.step(at, true)
            }
        }))
        .capture_action::<input::MoveDown>(go(cx, move |plan, at| {
            if browsing {
                plan.across(at, false)
            } else {
                plan.step(at, false)
            }
        }))
        .capture_action::<input::IndentInline>(go(cx, |plan, at| plan.step(at, false)))
        .capture_action::<input::OutdentInline>(go(cx, |plan, at| plan.step(at, true)))
        .capture_action::<input::MoveToEnd>(cx.listener(|this, _, _, cx| {
            this.unfold_lifted(true, cx);
            cx.stop_propagation();
        }))
        .capture_action::<input::MoveToStart>(cx.listener(|this, _, _, cx| {
            this.unfold_lifted(false, cx);
            cx.stop_propagation();
        }))
        .capture_action::<input::MovePageUp>(leap(cx, true))
        .capture_action::<input::MovePageDown>(leap(cx, false))
        .when(browsing, |s| {
            s.capture_action::<input::MoveLeft>(go(cx, |plan, at| plan.step(at, true)))
                .capture_action::<input::MoveRight>(go(cx, |plan, at| plan.step(at, false)))
                .capture_action::<input::Delete>(cx.listener(|this, _, _, cx| {
                    if let Some((thing, at)) = this.lifted_thing() {
                        this.throw_away(thing, at, cx);
                    }
                    cx.stop_propagation();
                }))
        })
    }

    pub(super) fn library_travel(&self, now: Instant) -> f32 {
        self.tray.open.at(now)
    }

    pub(crate) fn bind_library_keys(cx: &mut App) {
        cx.bind_keys([
            gpui::KeyBinding::new("tab", OpenLibrary, Some(CANVAS_CONTEXT)),
            gpui::KeyBinding::new("shift-tab", ReplaceNode, Some(CANVAS_CONTEXT)),
        ]);
    }

    pub(super) fn library_shortcuts(surface: Div, cx: &Context<Self>) -> Div {
        surface
            .key_context(CANVAS_CONTEXT)
            .on_action(cx.listener(|this, _: &OpenLibrary, window, cx| {
                this.toggle_library(false, Some(this.pointer), window, cx);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ReplaceNode, window, cx| {
                this.toggle_library(true, Some(this.pointer), window, cx);
                cx.notify();
            }))
    }

    fn toggle_library(
        &mut self,
        swap: bool,
        aim: Option<Pos>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.file_bar.read(cx).gallery() {
            self.file_bar
                .update(cx, |bar, cx| bar.shut_gallery(window, cx));
            return;
        }
        self.drop_all();
        self.menu.shut();
        let mut nodes = self.selected.iter();
        let node = match (nodes.next(), nodes.next()) {
            (Some(id), None) => self.node_kind(id).map(|_| id.clone()),
            _ => None,
        };
        self.picker = match node.filter(|_| swap) {
            _ if self.picker.is_some() => None,
            Some(id) => Some(Picker::Swap(id)),
            None if swap && !self.selected.is_empty() => {
                let error = "Select a single node to replace it.";
                self.action_error = Some((aim.unwrap_or(self.pointer), error.into()));
                return;
            }
            None => Some(Picker::Add { aim }),
        };
        if self.picker.is_some() {
            let lifted = self.tray.spot().map(|spot| &spot.kind);
            if self.tray.unfolded.as_ref() != lifted {
                self.tray.unfolded = None;
            }
            self.rescan_stash(cx);
        }
        self.focus_picker(window, cx);
    }

    pub(super) fn add_button(&self, now: Instant, cx: &mut Context<Self>) -> Div {
        let gallery = self.file_bar.read(cx).gallery();
        let t = self
            .library_travel(now)
            .max(self.gallery.read(cx).travel(now));
        let open = self.picker.is_some() || gallery;
        row()
            .absolute()
            .left(px(ADD_INSET))
            .top(px(ADD_INSET))
            .size(px(ADD_SIZE))
            .justify_center()
            .rounded_full()
            .border_1()
            .border_color(rgb(blend(0xa5d3ff, 0x4d575c, t)))
            .bg(rgb(blend(BLUE, 0x2f373b, t)))
            .hover(move |s| s.bg(rgb(if open { 0x465056 } else { 0x98ccff })))
            .shadow_lg()
            .occlude()
            .cursor_pointer()
            .child(
                symbol("plus.svg", px(18.), blend(BG, TEXT, t)).with_transformation(
                    gpui::Transformation::rotate(gpui::radians(t * std::f32::consts::FRAC_PI_4)),
                ),
            )
            .when(!open, |s| {
                let area = div().absolute().inset_0();
                s.child(controls::full_label(
                    area,
                    "add".into(),
                    "Node library (Tab) · Replace selection (Shift+Tab)",
                ))
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.toggle_library(e.modifiers.shift, None, window, cx);
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(Self::hover))
    }

    pub(super) fn library(
        &mut self,
        now: Instant,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        self.tray.drawn.clear();
        let t = self.tray.open.at(now);
        if t <= 0. {
            return None;
        }
        let live = self.picker.is_some();
        let pixels = window.scale_factor();
        let whole = |v: f32| (v * pixels).round() / pixels;
        let width = self.tray.space.width;
        let left = whole((t - 1.) * (width + 12.));
        let turned = self.tray.turned.at(now);
        let inner = width - FRONT;
        let mut deck = div()
            .absolute()
            .top_0()
            .bottom_0()
            .left_0()
            .w(px(inner))
            .overflow_hidden()
            .bg(rgb(cabinet::WALL));
        if turned < 1. {
            let slip = whole(-turned * inner);
            let face = self.shelves_face(left + slip, live && turned == 0., now, window, cx);
            deck = deck.child(face.absolute().inset_0().left(px(slip)).right(px(-slip)));
        }
        if turned > 0. {
            let slip = whole((1. - turned) * inner);
            let face = self.packages_panel(cx);
            deck = deck.child(face.absolute().inset_0().left(px(slip)).right(px(-slip)));
        }
        let tray = div()
            .absolute()
            .top_0()
            .bottom_0()
            .left(px(left))
            .w(px(width))
            .shadow(vec![gpui::BoxShadow {
                color: rgba(0x000000a0).into(),
                offset: pos(4., 0.),
                blur_radius: px(26.),
                spread_radius: px(0.),
            }])
            .child(deck)
            .child(self.tray_front(cx));
        let whole_window = div().absolute().inset_0().overflow_hidden();
        if !live {
            let through = Self::part_of_canvas(div().absolute().inset_0(), cx);
            return Some(whole_window.child(tray.child(through)));
        }
        let dismiss = || {
            cx.listener(|this, _: &MouseDownEvent, window, cx| {
                this.shut_library(window);
                cx.stop_propagation();
                cx.notify();
            })
        };
        let canvas = div()
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(MouseButton::Left, dismiss())
            .on_mouse_down(MouseButton::Right, dismiss())
            .on_mouse_down(
                MouseButton::Middle,
                cx.listener(|this, e, window, cx| {
                    this.shut_library(window);
                    this.start(e, window, cx);
                }),
            );
        let tray = tray.occlude();
        let tray = if self.authoring.packages_open() {
            tray
        } else {
            self.tray_keys(tray, cx)
        };
        let menu = self.tray_menu(left + inner, cx);
        Some(whole_window.child(canvas).child(tray).children(menu))
    }

    fn tray_front(&self, cx: &Context<Self>) -> Div {
        let rib = || {
            div()
                .w(px(6.))
                .h(px(1.5))
                .bg(rgb(0x1d2226))
                .shadow(vec![instruments::shadow(1., 1., 0., 0xffffff38)])
        };
        row()
            .absolute()
            .top_0()
            .bottom_0()
            .right_0()
            .w(px(FRONT))
            .justify_center()
            .cursor_pointer()
            .bg(instruments::ramp(0x656c70, 0x33393e))
            .hover(|s| s.bg(instruments::ramp(0x757d81, 0x42494e)))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left_0()
                    .w(px(1.))
                    .bg(rgb(0x0b0d0e)),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(px(1.))
                    .w(px(1.))
                    .bg(rgba(0xffffff30)),
            )
            .child(column().gap(px(3.)).children((0..7).map(|_| rib())))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.shut_library(window);
                    cx.stop_propagation();
                    cx.notify();
                }),
            )
    }

    fn shelves_face(
        &mut self,
        left: f32,
        live: bool,
        now: Instant,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let space = self.tray.space;
        let shelves = self.shelves(left, live, now, window, cx);
        div()
            .bg(rgb(cabinet::FACE))
            .child(shelves)
            .child(self.tray_index(now, cx).top(px(space.top + 8.)))
            .child(self.tray_caption(window, cx))
            .child(self.tray_head(live, cx))
            .when_some(self.worker.code_trouble(), |s, (_, message)| {
                s.child(
                    row()
                        .absolute()
                        .top(px(HEAD))
                        .left_0()
                        .right_0()
                        .h(px(BANNER))
                        .px(px(PAD))
                        .bg(rgb(0x36291e))
                        .text_size(px(13.))
                        .text_color(rgb(WARNING))
                        .child(div().line_clamp(2).child(message)),
                )
            })
    }

    fn tray_index(&self, now: Instant, cx: &Context<Self>) -> Div {
        let tray = &self.tray;
        let groups = &tray.plan.groups;
        let choice = |(i, group): (usize, &shelves::Group)| {
            let (ink, faint) = if group.count > 0 {
                (0x292e32, 0x5f6460)
            } else {
                (0xa9a798, 0xa9a798)
            };
            let count = group.count.to_string();
            row()
                .relative()
                .flex_none()
                .h(px(CHOICE))
                .px(px(INDEX_PAD))
                .gap(px(8.))
                .cursor_pointer()
                .text_size(px(13.))
                .text_color(rgb(ink))
                .when(i > 0, |s| {
                    s.child(
                        div()
                            .absolute()
                            .top(px(-0.5))
                            .left(px(9.))
                            .right(px(9.))
                            .h(px(1.))
                            .bg(rgb(0xc9c5b2)),
                    )
                })
                .child(self.index_name(&group.sign, &count, faint, cx))
                .child(div().text_size(px(12.)).text_color(rgb(faint)).child(count))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.focus_search(window, cx);
                        let tray = &mut this.tray;
                        if let Some(first) = tray.plan.first_of(i) {
                            tray.turn_to(first);
                        }
                        this.redraw(cx);
                    }),
                )
        };
        let frame = || {
            let ring = |inset: f32, width: f32, color: u32| {
                div()
                    .absolute()
                    .inset(px(inset))
                    .rounded(px(5. - inset))
                    .border(px(width))
                    .border_color(rgb(color))
            };
            div()
                .absolute()
                .left(px(-3.))
                .right(px(-3.))
                .top(px(4. + tray.frame.at(now) * CHOICE - 2.))
                .h(px(CHOICE + 4.))
                .child(ring(0., 4., 0x523a1d))
                .child(ring(0.8, 2.4, AMBER))
                .child(
                    div()
                        .absolute()
                        .left(px(5.))
                        .right(px(5.))
                        .top(px(0.8))
                        .h(px(1.2))
                        .bg(rgb(0xffe3c1)),
                )
        };
        let strip = px(CHOICE * groups.len() as f32 + 8.);
        let more = f32::from(tray.index.max_offset().height + tray.index.offset().y);
        column()
            .absolute()
            .left(px(ADD_INSET - 4.))
            .w(px(INDEX_WIDTH + 8.))
            .bottom(px(CAPTION + 8.))
            .child(
                cabinet::holder()
                    .min_h_0()
                    .child(
                        div()
                            .id("library-index")
                            .min_h_0()
                            .overflow_y_scroll()
                            .track_scroll(&tray.index)
                            .px(px(4.))
                            .child(
                                column()
                                    .relative()
                                    .flex_none()
                                    .h(strip)
                                    .py(px(4.))
                                    .bg(rgb(cabinet::PAPER))
                                    .children(groups.iter().enumerate().map(choice))
                                    .when(!tray.plan.spots.is_empty(), |s| s.child(frame())),
                            ),
                    )
                    .child(cabinet::lips().absolute().inset_0())
                    .when(more > 0., |s| s.child(cabinet::more((more / 12.).min(1.)))),
            )
    }

    fn line_width(&self, text: &str, size: f32, weight: FontWeight, cx: &App) -> f32 {
        let mut font = gpui::font(cx.theme().font_family.clone());
        font.weight = weight;
        self.typography.line(text, size, font).into()
    }

    pub(super) fn brief(
        &self,
        id: &str,
        room: f32,
        size: f32,
        weight: FontWeight,
        cx: &App,
    ) -> String {
        shelves::brief(id, room, |text| self.line_width(text, size, weight, cx))
    }

    fn index_name(&self, sign: &Sign, count: &str, faint: u32, cx: &App) -> Div {
        let (name, origin) = sign.lines();
        let count = self.line_width(count, 12., FontWeight::NORMAL, cx);
        let room = INDEX_WIDTH - 2. * INDEX_PAD - 8. - count;
        let id = sign.name == sign.package;
        let name = if id {
            self.brief(name, room, 13., FontWeight::SEMIBOLD, cx)
        } else {
            name.to_owned()
        };
        let lines = if id || origin.is_some() { 1 } else { 2 };
        column()
            .flex_1()
            .min_w_0()
            .child(
                label(name)
                    .line_height(px(14.))
                    .line_clamp(lines)
                    .text_ellipsis(),
            )
            .children(origin.map(|origin| {
                let origin = self.brief(origin, room, 10.5, FontWeight::NORMAL, cx);
                div()
                    .text_size(px(10.5))
                    .line_height(px(12.))
                    .text_color(rgb(faint))
                    .child(one_line(div().child(origin)))
            }))
    }

    fn tray_caption(&self, window: &Window, cx: &App) -> Div {
        let plate = row()
            .absolute()
            .bottom_0()
            .left_0()
            .right_0()
            .h(px(CAPTION))
            .items_start()
            .px(px(PAD))
            .py(px(13.))
            .gap(px(CAPTION_GAP))
            .bg(instruments::ramp(0x262c2f, 0x1e2326))
            .border_t_1()
            .border_color(rgb(0x3b4347));
        let Some(spot) = self.tray.spot() else {
            return plate;
        };
        let ware = spot.ware.as_ref();
        let Some(kind) = self.worker.library.get(&spot.kind) else {
            return plate.children(ware.map(|ware| self.bare_caption(ware)));
        };
        let meta = &kind.metadata;
        let trouble = match ware {
            Some(ware) => ware.trouble.clone(),
            None => (kind.rejected.as_ref())
                .map(|_| "Validation failed. Edit its code to see the error.".into()),
        };
        let bad = trouble.is_some();
        let text = trouble.unwrap_or_else(|| match ware {
            Some(ware) => self.ware_caption(&ware.saved),
            None => meta.description.clone(),
        });
        let title = ware.map_or(&meta.name, |ware| &ware.saved.name);
        let interface = &kind.interface;
        let mut style = window.text_style();
        style.font_family = cx.theme().font_family.clone();
        let width = |text: &str, size: f32, weight| {
            let mut run = style.to_run(text.len());
            run.font.weight = weight;
            let line = window
                .text_system()
                .layout_line(text, px(size), &[run], None);
            f32::from(line.width)
        };
        let socket = |ring: Ring, name: &str, shape: &gemma::Shape| {
            let shape = socket_label(shape, false);
            let room = SOCKET
                + 2. * SOCKET_GAP
                + width(name, 13., FontWeight::SEMIBOLD)
                + width(&shape, 12., FontWeight::NORMAL);
            let color = ring.color().unwrap_or(0x8d979b);
            (color, name.to_owned(), shape, room.ceil().min(SOCKET_WIDTH))
        };
        let inputs: Vec<_> = (interface.inputs.iter())
            .map(|(name, shape)| socket(Ring::input(interface.role(name), false), name, shape))
            .collect();
        let outputs: Vec<_> = (interface.outputs.iter())
            .map(|(name, shape)| socket(Ring::output(false), name, shape))
            .collect();
        let half = (self.tray.space.width - FRONT - 2. * PAD - CAPTION_GAP) / 2.;
        let name = f32::from(self.typography.width(title, Type::Title)) + 10.;
        let pile = spot.pile.map(tiles::pile_caption);
        let taken = pile
            .as_ref()
            .map_or(0., |pile| 10. + width(pile, 12., FontWeight::NORMAL));
        let origin = match ware {
            Some(_) => format!("Variant of {}", meta.name),
            None => self.brief(
                match shelves::package(&kind.stem) {
                    SHELF => OWN,
                    "" => PROJECT,
                    package => package,
                },
                (half - name - taken).max(PACKAGE),
                12.,
                FontWeight::NORMAL,
                cx,
            ),
        };
        let room = half - SIDE - 10.;
        let rooms = |sockets: &[(_, _, _, f32)]| -> Vec<f32> {
            sockets.iter().map(|&(.., room)| room).collect()
        };
        let lines = |sockets| shelves::pack(&rooms(sockets), SOCKETS_GAP, room, usize::MAX, 0.).1;
        let (ins, outs) = shelves::share(lines(&inputs), lines(&outputs), 3);
        let side = |title: &str, sockets: Vec<(u32, String, String, f32)>, lines: usize| {
            let more = |n: usize| format!("{n} more");
            let rest = width(&more(sockets.len()), 12., FontWeight::NORMAL);
            let (shown, _) = shelves::pack(&rooms(&sockets), SOCKETS_GAP, room, lines, rest);
            let hidden = sockets.len() - shown;
            let line = || row().flex_none().h(px(23.));
            let socket = |(color, name, shape, room): (u32, String, String, f32)| {
                line()
                    .w(px(room))
                    .gap(px(SOCKET_GAP))
                    .child(
                        div()
                            .flex_none()
                            .size(px(SOCKET))
                            .rounded_full()
                            .border(px(2.5))
                            .border_color(rgb(color))
                            .bg(rgb(0x0c0f10)),
                    )
                    .child(one_line(label(name).text_size(px(13.))))
                    .child(one_line(muted(shape)).flex_1())
            };
            (!sockets.is_empty()).then(|| {
                row()
                    .items_start()
                    .gap(px(10.))
                    .child(line().w(px(SIDE)).child(muted(title)))
                    .child(
                        row()
                            .w(px(room))
                            .flex_wrap()
                            .gap_x(px(SOCKETS_GAP))
                            .children(sockets.into_iter().take(shown).map(socket))
                            .when(hidden > 0, |s| s.child(line().child(muted(more(hidden))))),
                    )
            })
        };
        plate
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .gap(px(4.))
                    .child(
                        row()
                            .items_baseline()
                            .gap(px(10.))
                            .child(one_line(heavy(title).text_size(px(16.))))
                            .child(muted(origin).flex_none())
                            .children(pile.map(|pile| muted(pile).flex_none())),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .line_height(px(19.))
                            .text_color(rgb(if bad { WARNING } else { SAID }))
                            .line_clamp(2)
                            .text_ellipsis()
                            .child(text),
                    ),
            )
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_hidden()
                    .children(side("In", inputs, ins))
                    .children(side("Out", outputs, outs)),
            )
    }

    fn shelves(
        &mut self,
        left: f32,
        live: bool,
        now: Instant,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        use cabinet::REACH;
        let space = self.tray.space;
        let pixels = window.scale_factor();
        let offset = (self.tray.travel.at(now) * pixels).round() / pixels;
        let origin = pos(left + SHELVES, space.top - offset);
        let clip = Bounds::new(
            pos(left + SHELVES - REACH, space.top),
            size(px(space.width - FRONT - SHELVES + REACH), px(space.height)),
        );
        let scene = Scene::new(&self.tray.plan, self.tray.shuffle.as_ref(), now);
        let inside = |bounds: Bounds<Pixels>| bounds + (origin - clip.origin);
        let view = cabinet::room(space.shelf(), space.height);
        let on_show = |bounds: &Bounds<Pixels>| bounds.dilate(px(4. * REACH)).intersects(&view);
        let mut walls: Vec<Div> = vec![];
        let mut boards: Vec<Div> = vec![];
        let mut lips: Vec<Div> = vec![];
        let mut above = px(-offset);
        for trace in &scene.rails {
            let mut rail = inside(trace.bounds);
            rail.origin.x = px(0.);
            rail.size.width = view.size.width;
            let wall = Bounds::from_corners(point(px(0.), above), point(view.right(), rail.top()));
            above = rail.bottom();
            if wall.size.height > px(0.) && on_show(&wall) {
                walls.push(cabinet::wall(wall).opacity(trace.opacity));
            }
            if on_show(&rail) {
                boards.push(cabinet::board(rail).opacity(trace.opacity));
                lips.push(cards::place(cabinet::lips(), rail).opacity(trace.opacity));
            }
        }
        let faint = scene.rails.iter().position(|rail| rail.opacity < 1.);
        let last = faint.unwrap_or(scene.rails.len()).checked_sub(1);
        let above = last.map_or(px(-offset), |i| inside(scene.rails[i].bounds).bottom());
        let bare = faint.map_or(1., |i| 1. - scene.rails[i].opacity);
        if above < view.bottom() {
            let end = view.bottom_right() + pos(0., 4. * REACH);
            let wall = Bounds::from_corners(point(px(0.), above), end);
            walls.push(cabinet::wall(wall).opacity(bare));
        }
        for (sign, trace) in &scene.signs {
            let bounds = inside(trace.bounds);
            if on_show(&bounds) {
                let sign = cabinet::sign(sign, trace.most.into(), &self.typography, cx);
                walls.push(cards::place(sign, bounds).opacity(trace.opacity));
            }
        }
        for (_, trace) in &scene.posts {
            let bounds = inside(trace.bounds);
            if on_show(&bounds) {
                boards.push(cabinet::post(bounds).opacity(trace.opacity));
            }
        }
        let away = self.tray.flight.as_ref().map(|flight| flight.key.clone());
        let mut photos = vec![];
        let mut old = std::mem::take(&mut self.tray.devices);
        let mut kept = HashMap::new();
        let (mut tickets, mut feet) = (vec![], vec![]);
        let (mut devices, mut covers) = (vec![], vec![]);
        for (spot, trace) in scene.devices {
            let rest = inside(trace.bounds);
            let slot = Bounds::new(rest.origin, spot.slot.size);
            let device = old.remove(&spot.key);
            if !on_show(&slot) {
                kept.extend(device.map(|device| (spot.key, device)));
                continue;
            }
            let lifts = self.tray.lifts.get(&spot.key);
            let lift = lifts.map_or(0., |lift| lift.at(now));
            let here = self.tray.plan.find(&spot.key).is_some();
            let taken = away.as_ref() == Some(&spot.key);
            let rail = slot.bottom() - px(shelves::EDGE);
            tickets.push(
                self.ticket(&spot, lift)
                    .absolute()
                    .left(slot.left())
                    .top(rail + px(1.))
                    .w(slot.size.width)
                    .opacity(trace.opacity),
            );
            let rest = settled(rest + clip.origin, pixels) - clip.origin;
            let (bounds, growth) = risen(rest, lift);
            let deck = Bounds::from_corners(
                rest.origin - pos(2. * REACH, 2. * REACH),
                point(rest.right() + px(2. * REACH), rail),
            );
            let base = Bounds::new(rest.origin - deck.origin, rest.size);
            feet.push(
                cards::place(div(), deck)
                    .overflow_hidden()
                    .opacity(trace.opacity)
                    .child(cabinet::foot(base, lift, !taken))
                    .when(!taken && lift > 0., |s| {
                        let raised = flight::raised(space.scale * growth, lift);
                        s.child(cards::place(raised, bounds - deck.origin))
                    }),
            );
            if taken {
                kept.extend(device.map(|device| (spot.key, device)));
                continue;
            }
            self.tray
                .drawn
                .insert(spot.key.clone(), bounds + clip.origin);
            let stand = Stand::new(rest.size, space.scale, lift > 0., pixels);
            let corner = (bounds.origin + clip.origin - stand.bounds.origin)
                .map(|v| px((f32::from(v) * pixels).round() / pixels))
                - clip.origin;
            let look = Look {
                place: bounds.origin - corner,
                scale: space.scale * growth,
                lift,
                opacity: trace.opacity,
                text: space.scale * risen(rest, (lift * 4.).ceil() / 4.).1,
                stand,
                version: self.tray.version,
            };
            if live && here {
                covers.push(self.device_cover(&spot, slot, cx));
                let strip = |s: Div, right: f32, width: f32| {
                    s.absolute()
                        .occlude()
                        .left(slot.right() - px(right))
                        .w(px(width))
                        .top(rail)
                        .h(px(shelves::EDGE))
                        .opacity(trace.opacity)
                };
                if self.tray.lifted.as_ref() == Some(&spot.key) {
                    let button = match self.thing(&spot) {
                        Some(thing) => self.tile_button(thing, cx),
                        None => self.source_button(spot.kind.clone(), cx),
                    };
                    covers.push(strip(button, CODE + 1., CODE));
                }
                if let Some(pile) = spot.pile {
                    let button = self.pile_button(&spot.kind, pile, cx);
                    covers.push(strip(button, CODE + 1. + shelves::PILE, shelves::PILE));
                }
            }
            let front = Bounds::from_corners(Pos::default(), point(view.right(), rail));
            if let Some(ware) = &spot.ware {
                photos.push(ware.saved.clone());
                let shade = if ware.trouble.is_some() { 0.45 } else { 1. };
                let tile = self.tile(&ware.saved, bounds.size);
                let tile = tile.opacity(trace.opacity * shade);
                if rail > px(0.) {
                    let tile = cards::place(tile, bounds);
                    devices.push(cards::place(div(), front).overflow_hidden().child(tile));
                }
                continue;
            }
            let known = device.is_some();
            let device = device.unwrap_or_else(|| {
                let editor = cx.weak_entity();
                cx.new(|_| Device {
                    editor,
                    kind: spot.key.clone(),
                    look,
                    rest: None,
                    lifted: None,
                })
            });
            let same = known && device.read(cx).look == look;
            let picture = AnyView::from(device.clone());
            let picture = cards::place(div(), Bounds::new(corner, bounds.size)).child(if same {
                picture.cached(StyleRefinement::default().size_full())
            } else {
                device.update(cx, |device, _| device.look = look);
                picture
            });
            if rail > px(0.) {
                devices.push(cards::place(div(), front).overflow_hidden().child(picture));
            }
            kept.insert(spot.key.clone(), device);
        }
        self.develop_photos(&photos, self.photo_room(window), cx);
        let library = &self.worker.library;
        kept.extend(
            (old.into_iter()).filter(|(kind, _)| library.get(kind).is_some_and(|kind| kind.listed)),
        );
        self.tray.devices = kept;
        if self.tray.plan.spots.is_empty()
            && let Some(rail) = scene.rails.first()
        {
            let any = self.worker.library.values().any(|kind| kind.listed);
            let rail = inside(rail.bounds);
            let key = Bounds::new(
                rail.origin - pos(0., shelves::FOOT + 36.),
                size(px(152.), px(36.)),
            );
            let time = self.tray.shuffle.as_ref();
            let time = time.map_or(1., |shuffle| shuffle.slide.progress(now));
            let opacity = Trace::next(None, key, 1., time).opacity;
            let text = if any {
                "No matching nodes"
            } else if self.worker.starting() {
                "Loading nodes"
            } else {
                "No nodes available"
            };
            tickets.push(
                cabinet::ticket(text, None, 0., cabinet::TICKET)
                    .absolute()
                    .left(rail.left())
                    .top(rail.top() + px(1.))
                    .w(key.size.width)
                    .opacity(opacity),
            );
            if any {
                let foot = cabinet::foot(key, 0., true);
                feet.push(div().absolute().inset_0().opacity(opacity).child(foot));
                covers.push(cards::place(self.clear_key(cx), key).opacity(opacity));
            }
        }
        let more = self.tray.plan.limit(f32::MAX, space.height);
        let shade = |angle, strength: f32| {
            let strength = (strength / 24.).clamp(0., 1.);
            div().absolute().left_0().right_0().h(px(12.)).bg(fade(
                angle,
                (0x90 as f32 * strength) as u32,
                0,
            ))
        };
        div()
            .absolute()
            .left(px(SHELVES - REACH))
            .top(px(space.top))
            .w(clip.size.width)
            .h(clip.size.height)
            .overflow_hidden()
            .on_scroll_wheel(cx.listener(Self::scroll_shelves))
            .bg(rgb(cabinet::FACE))
            .child(
                cards::place(div(), view)
                    .overflow_hidden()
                    .bg(rgb(cabinet::WALL))
                    .children(walls)
                    .children(boards)
                    .children(tickets)
                    .children(lips)
                    .child(cabinet::sides(view))
                    .children(feet),
            )
            .child(over(view))
            .children(devices)
            .children(covers)
            .child(shade(180., offset).top_0())
            .child(shade(0., more - offset).bottom_0())
            .child(
                div()
                    .absolute()
                    .top(px(BAR_INSET))
                    .bottom(px(BAR_INSET))
                    .right(px(2.))
                    .w(px(16.))
                    .child(
                        Scrollbar::vertical(&self.tray.reel).scrollbar_show(ScrollbarShow::Always),
                    ),
            )
    }

    fn scroll_shelves(&mut self, e: &ScrollWheelEvent, _: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        self.pointer = e.position;
        let delta = f32::from(e.delta.pixel_delta(px(28.)).y);
        let tray = &mut self.tray;
        let goal = tray.travel.end() - delta;
        let span = if e.delta.precise() {
            Duration::ZERO
        } else {
            motion::span(SCROLL)
        };
        tray.scroll(goal, span);
        tray.follow(e.position);
        self.redraw(cx);
    }

    fn clear_key(&self, cx: &Context<Self>) -> Div {
        tool()
            .justify_center()
            .child("Clear search")
            .on_mouse_down(MouseButton::Left, cx.listener(Self::clear_search))
    }

    fn ticket(&self, spot: &Spot, lift: f32) -> Div {
        let lifted = self.tray.lifted.as_ref() == Some(&spot.key);
        let kind = self.worker.library.get(&spot.kind);
        let rejected = match &spot.ware {
            Some(ware) => ware.trouble.is_some(),
            None => kind.is_some_and(|kind| kind.rejected.is_some()),
        };
        let paper = if spot.ware.is_some() {
            cabinet::SLIP
        } else {
            cabinet::TICKET
        };
        cabinet::ticket(&spot.name, spot.origin.as_deref(), lift, paper)
            .when(lifted, |s| s.pr(px(CODE + 2.)))
            .when(spot.pile.is_some(), |s| s.pr(px(CODE + 2. + shelves::PILE)))
            .when(rejected, |s| s.text_color(rgb(FAULT)))
    }

    fn device_cover(&self, spot: &Spot, slot: Bounds<Pixels>, cx: &mut Context<Self>) -> Div {
        let key = spot.key.clone();
        let (own, thing) = (spot.key.clone(), self.thing(spot));
        cards::place(div(), slot)
            .block_mouse_except_scroll()
            .cursor_pointer()
            .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _, cx| {
                let moved = std::mem::replace(&mut this.pointer, e.position) != e.position;
                if moved
                    && this.tray.lifted.as_ref() != Some(&key)
                    && let Some(at) = this.tray.plan.find(&key)
                {
                    this.tray.lift(at);
                    this.redraw(cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.place(&own, Some(e.position), window, cx);
                }),
            )
            .when_some(thing, |s, thing| {
                s.on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        this.open_thing_menu(thing.clone(), e.position, window, cx);
                    }),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_looks_the_same_wherever_it_stands() {
        let extent = size(px(116.44), px(101.27));
        for pixels in [1., 1.25, 2.] {
            let off = |v: Pixels| {
                let v = f32::from(v) * pixels;
                (v - v.round()).abs()
            };
            for lift in [0., 1.] {
                let stand = Stand::new(extent, 0.52, lift > 0., pixels);
                let inset = stand.bounds.origin;
                assert!(inset.x >= px(0.) && f32::from(inset.x) * pixels < 1.);
                assert!(inset.y >= px(0.) && f32::from(inset.y) * pixels < 1.);
                for place in [pos(0., 0.), pos(171.31, 334.6), pos(803.77, -52.18)] {
                    let rest = settled(Bounds::new(place, extent), pixels);
                    assert!(off(rest.bottom()) < 1e-3);
                    let moved = rest.origin - place;
                    assert!(moved.x.abs().max(moved.y.abs()) <= px(0.501 / pixels));
                    let (bounds, growth) = risen(rest, lift);
                    assert!((0.52 * growth - stand.scale).abs() < 1e-6);
                    assert!((bounds.size.height - stand.bounds.size.height).abs() < px(1e-3));
                    let corner = bounds.origin - inset;
                    assert!(off(corner.x) < 1e-3 && off(corner.y) < 1e-3, "{corner:?}");
                }
            }
        }
    }
}
