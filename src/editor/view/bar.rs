use super::{
    super::{
        Tabs,
        project_preview::{contents, preview},
        projects,
        tabs::{Naming, Tab},
        ways::{Pose, Seen, Stage, bar_name},
    },
    art::{Art, picture},
    files::{NamePlace, margin},
    frame::{grip, keys_width, window_keys},
    kit::written_line,
    lettering::Name,
    look::{Face, INSET, LABEL, Look, SMALL, START},
    palette::{CREAM, INK, ORANGE, RED, ROYAL, SKY, VIOLET, YELLOW},
    pictures::{Likeness, Pictures, likeness},
    *,
};
use gpui::{App, ContentMask, Entity, Stateful};
use gpui_component::input::Input;
use std::path::Path;

pub(super) const DROP: f32 = 7.;
pub(super) const TEXT: f32 = 15.;
pub(super) const PATCH: u32 = 0xead9b8;
const PRESSED: u32 = 0xdfcb9f;
const TALL: f32 = 34.;
const BROAD: f32 = 1100.;
const WHITE: u32 = 0xffffff;
const CROSS: f32 = 24.;
const LETTERS: f32 = 1.6;
const SHADES: [u32; 2] = [0x7d5512, 0x020c1f];
const KEY: f32 = 142.;
const SEARCH: f32 = 220.;
const MOST: f32 = 220.;
const FRONT: f32 = 150.;
const LEAST: f32 = SMALL.width + 2. * INSET;
const APART: f32 = 10.;
const EDGE: f32 = 4.;

type Tool = Stateful<gpui::Div>;

pub(super) fn broad(window: &Window) -> bool {
    window.viewport_size().width >= px(BROAD)
}

pub(super) fn key(
    id: &'static str,
    art: Art,
    on: bool,
    hint: &str,
) -> Part<gpui::Stateful<gpui::Div>> {
    row()
        .id(id)
        .relative()
        .flex_none()
        .size(px(TALL))
        .justify_center()
        .rounded(px(DROP))
        .cursor_pointer()
        .map(|s| match on {
            true => s.bg(rgb(INK)),
            false => s.hover(|s| s.bg(rgb(PATCH))),
        })
        .child(picture(art, 27.))
        .child(tipped(
            div().absolute().inset_0(),
            format!("{id}-hint"),
            hint,
        ))
}

impl Editor {
    fn ground(&self, bounds: Bounds<Pixels>, by: Pos, window: &mut Window) {
        let pan = cards::whole(self.camera.pan + by, window) - bounds.origin;
        let inside = self.open_group().is_some();
        paper::paint(pan, self.camera.scale(), inside, bounds, window);
        let library = self.library_travel(Instant::now());
        let over = rgb(palette::INSIDE).opacity(library);
        window.paint_quad(fill(bounds, over));
    }
}

fn small(path: &Path, faces: &Faces, room: (u32, u32)) -> Option<Likeness> {
    likeness(preview(path), || contents(path), faces, room, 1.)
}

struct Row {
    seats: Vec<(usize, [f32; 2])>,
    most: f32,
}

struct Label {
    look: Look,
    face: Face,
    short: bool,
}

impl Label {
    fn paint(&self, ink: u32, window: &mut Window, cx: &mut App) {
        self.face.paint(self.look.picture, window, cx);
        if ink == WHITE && self.face.bare() {
            let ring = fill(self.look.picture, rgb(WHITE).opacity(0.)).corner_radii(px(3.));
            window.paint_quad(ring.border_widths(px(1.)).border_color(rgba(0xffffff70)));
        }
        self.look.write(rgb(ink).into(), window, cx);
    }
}

fn measured(seat: Gap) -> impl IntoElement {
    let measure = move |bounds: Bounds<Pixels>, window: &mut Window, _: &mut App| {
        if seat.replace(bounds) != bounds {
            window.on_next_frame(|window, _| window.refresh());
        }
    };
    canvas(measure, |_, (), _, _| ()).absolute().inset_0()
}

fn squares() -> impl IntoElement {
    let paint = |bounds: Bounds<Pixels>, (), window: &mut Window, _: &mut App| {
        let unit = bounds.size.width / 18.;
        for (at, color) in [ROYAL, RED, YELLOW, VIOLET].into_iter().enumerate() {
            let corner = point(
                unit * (9.8 * (at % 2) as f32),
                unit * (9.8 * (at / 2) as f32),
            );
            let side = Bounds::new(bounds.origin + corner, size(unit * 8.2, unit * 8.2));
            window.paint_quad(fill(side, rgb(color)).corner_radii(unit * 2.));
        }
    };
    canvas(|_, _, _| (), paint).size(px(20.))
}

fn cross(ink: u32, paper: u32) -> Div {
    row()
        .group("close")
        .absolute()
        .top(px((BAR - CROSS) / 2.))
        .size(px(CROSS))
        .justify_center()
        .rounded(px(INSET))
        .cursor_pointer()
        .hover(move |s| s.bg(rgb(ink)))
        .child(
            symbol("close.svg", px(10.), ink)
                .group_hover("close", move |s| s.text_color(rgb(paper))),
        )
}

impl Tabs {
    pub(in crate::editor) fn strip(&self, window: &Window, cx: &App) -> [f32; 2] {
        let edge = margin(window.viewport_size().width.into());
        [edge + KEY + 22., self.till(window, cx)]
    }

    fn named(&self) -> Option<usize> {
        self.naming.as_ref().map(|naming| naming.id)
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

    pub(in crate::editor) fn reveal(&mut self, id: usize, window: &Window, cx: &App) {
        let [from, till] = self.strip(window, cx);
        let row = self.row([from, till]);
        let wide = |id: usize| {
            let seat = row.seats.iter().find(|(own, _)| *own == id);
            seat.map(|(_, seat)| *seat)
        };
        let Some([left, own]) = wide(id) else { return };
        let front = self.open.iter().find(|tab| self.shows(tab));
        let beside = front.filter(|tab| tab.id != id);
        let beside = beside.and_then(|tab| wide(tab.id));
        let room = APART + beside.map_or(LEAST, |[_, wide]| wide);
        let least = left + own + room - till;
        let rolled = self.rolled.max(least).min(left - room - from);
        self.rolled = rolled.min(row.most).max(0.);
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
            wide - Self::side(window, cx) - 28.
        };
        left - 18.
    }

    pub(in crate::editor) fn photo(&self, path: &Path, cx: &App) -> Face {
        if let Some((Some(likeness), _)) = self.pictures.get(path) {
            return Face::of(Some(likeness));
        }
        match self.gallery(cx).map(|gallery| gallery.read(cx).face(path)) {
            Some(Face::Coming) | None => Face::Blank,
            Some(face) => face,
        }
    }

    fn gone(&self, tab: &Tab) -> bool {
        self.ghosts.iter().any(|ghost| ghost.id == tab.id)
    }

    fn label(
        &self,
        tab: &Tab,
        [left, wide]: [f32; 2],
        closes: bool,
        window: &Window,
        cx: &App,
    ) -> Label {
        let wide = if self.gone(tab) { MOST } else { wide };
        let gallery = self.gallery(cx).map(|gallery| gallery.read(cx));
        let known = gallery.and_then(|gallery| gallery.known(&tab.path));
        let origin = known.and_then(|project| project.origin.as_deref());
        let name = Name::of(&projects::title(&tab.path), origin, window);
        let till = wide - if closes { 32. } else { 10. };
        let room = (till - START) / LABEL;
        let row = if room > LETTERS {
            name.set(room, 1, window).pop().unwrap_or_default()
        } else {
            vec![]
        };
        let said = row.into_iter().map(|(word, x)| {
            let at = pos(left + START + x * LABEL, look::BASE);
            (word, at, LABEL)
        });
        let picture = size(
            px(SMALL.width.min(wide - 2. * INSET).max(0.)),
            px(SMALL.height),
        );
        Label {
            look: Look {
                picture: Bounds::new(pos(left + INSET, (BAR - SMALL.height) / 2.), picture),
                said: said.collect(),
                patch: None,
                till: left + wide,
            },
            face: self.photo(&tab.path, cx),
            short: name.width() > room,
        }
    }

    fn close_key(&self, id: usize, ink: u32, paper: u32, cx: &mut Context<Self>) -> Div {
        cross(ink, paper).on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.close_tab(id, window, cx);
            }),
        )
    }

    fn tab(&self, tab: &Tab, seat: [f32; 2], window: &Window, cx: &mut Context<Self>) -> Tool {
        let (id, [left, wide]) = (tab.id, seat);
        let front = self.shows(tab);
        let named = self.naming.as_ref().filter(|naming| naming.id == id);
        let covered = front && self.front.read(cx).authoring.editing();
        let takes = self.takes(id);
        let over = self.under == Some(id) && !takes;
        let leaf = front && !covered && !self.at_home();
        let rests = self.ways.stage() == Stage::Work || self.ways.emerges();
        let flown = self.ways.flies(id);
        let face = match () {
            () if takes => SKY,
            () if covered || over => PRESSED,
            () => PATCH,
        };
        let closes = named.is_none() && (front || over) && wide > 60.;
        let label = self.label(tab, seat, closes, window, cx);
        let short = label.short;
        let written = named.is_none() || leaf;
        let calls = tab.calls;
        let paint = move |bounds: Bounds<Pixels>, (), window: &mut Window, cx: &mut App| {
            let by = bounds.origin - pos(left, 0.);
            if flown || leaf && rests {
                return;
            }
            let area = Bounds::new(pos(left, DROP), size(px(wide), px(TALL))) + by;
            window.paint_quad(fill(area, rgb(face)).corner_radii(px(DROP)));
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                let look = label.look.moved(by);
                let label = Label { look, ..label };
                match written {
                    true => label.paint(INK, window, cx),
                    false => label.face.paint(label.look.picture, window, cx),
                }
            });
            if calls {
                let at = area.origin + pos(3., 1.);
                let dot = Bounds::centered_at(at, size(px(11.), px(11.)));
                let dot = fill(dot, rgb(ORANGE)).corner_radii(px(5.5));
                window.paint_quad(dot.border_widths(px(2.)).border_color(rgb(CREAM)));
            }
        };
        let hint = (short && named.is_none()).then(|| {
            let area = div().absolute().inset_0();
            tipped(area, format!("tab:{id}"), &projects::title(&tab.path))
        });
        let cross = (closes && !leaf).then(|| self.close_key(id, INK, CREAM, cx).right(px(6.)));
        let field = named.filter(|_| !leaf).map(Self::naming);
        let place = gpui::div()
            .id(("tab", id))
            .absolute()
            .top_0()
            .left(px(left))
            .w(px(wide))
            .h(px(BAR))
            .child(canvas(|_, _, _| (), paint).absolute().size_full());
        if self.gone(tab) {
            return place;
        }
        place
            .children(hint)
            .children(cross)
            .children(field)
            .on_hover(cx.listener(move |this, enters, window, cx| {
                this.hover(id, *enters, window, cx);
            }))
            .when(named.is_none(), |s| s.cursor_pointer())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                    this.press_tab(id, e.position.x, window, cx);
                }),
            )
            .on_mouse_down(
                MouseButton::Middle,
                cx.listener(move |this, _, window, cx| this.close_tab(id, window, cx)),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.ask_tab(id, e.position, window, cx);
                }),
            )
    }

    fn tabs(&self, window: &Window, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let [from, till] = self.strip(window, cx);
        let front = self.open.iter().position(|tab| self.shows(tab));
        let front = front.map(|at| (at, &self.open[at]));
        let seat = front.and_then(|(_, tab)| self.ways.seat(tab.id));
        let seat = seat.filter(|_| !front.is_some_and(|(_, tab)| self.lifts(tab)));
        let before = seat.map_or(till, |[left, _]| left - APART);
        let after = seat.map_or(from, |[left, wide]| left + wide + APART);
        let cut = |tab: &Tab, room: [f32; 2], cx: &mut Context<Self>| {
            let [left, wide] = self.ways.seat(tab.id)?;
            let [from, till] = [room[0] - EDGE, room[1] + EDGE];
            let shown = left < till && left + wide > from;
            let room = div()
                .absolute()
                .top_0()
                .left(px(from))
                .w(px(till - from))
                .h(px(BAR))
                .overflow_x_hidden();
            shown.then(|| room.child(self.tab(tab, [left, wide], window, cx).ml(px(-from))))
        };
        let ghosts = self.ghosts.iter();
        let mut tabs: Vec<_> = ghosts
            .filter_map(|tab| cut(tab, [from, till], cx))
            .map(IntoElement::into_any_element)
            .collect();
        for (at, tab) in self.open.iter().enumerate() {
            let room = match front {
                Some((front, _)) if at < front => [from, before],
                Some((front, _)) if at > front => [after, till],
                Some(_) => continue,
                None => [from, till],
            };
            tabs.extend(cut(tab, room, cx).map(IntoElement::into_any_element));
        }
        let front = front.and_then(|(_, tab)| Some((tab, self.ways.seat(tab.id)?)));
        let front = front.map(|(tab, seat)| self.tab(tab, seat, window, cx));
        tabs.extend(front.map(IntoElement::into_any_element));
        tabs
    }

    fn naming(naming: &Naming) -> Div {
        let high = px(SMALL.height + 2.);
        let look = |line: Input| {
            let line = line.p_0().text_size(px(LABEL)).text_color(rgb(INK));
            line.line_height(high).min_h(high)
        };
        let line = written_line(&naming.field, look);
        let trouble = naming.trouble.clone().map(|text| {
            let place = div().absolute().left_0().top(px(BAR - DROP));
            place.child(tip().whitespace_nowrap().child(text))
        });
        row()
            .absolute()
            .left(px(START - 5.))
            .right(px(INSET))
            .top(px((BAR - SMALL.height) / 2. - 1.))
            .h(high)
            .px(px(5.))
            .rounded(px(3.))
            .bg(rgb(CREAM))
            .text_color(rgb(INK))
            .font_family(fonts::SLAB)
            .font_weight(fonts::NAME)
            .child(line.flex_1().min_w_0())
            .children(trouble)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
    }

    fn front_tools(&self, cx: &mut Context<Self>) -> Option<Div> {
        let tab = self.open.iter().find(|tab| self.shows(tab))?;
        let [left, wide] = self.ways.seat(tab.id)?;
        let place = div()
            .absolute()
            .top_0()
            .left(px(left))
            .w(px(wide))
            .h(px(BAR));
        let naming = self.naming.as_ref().filter(|naming| naming.id == tab.id);
        Some(match naming {
            Some(naming) => place.child(Self::naming(naming)),
            None => place.child(self.close_key(tab.id, WHITE, INK, cx).right(px(6.))),
        })
    }

    fn home_key(
        &self,
        pose: &Pose,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let here = self.at_home();
        let edge = margin(window.viewport_size().width.into());
        let name = bar_name(window.viewport_size());
        let folders = self
            .gallery(cx)
            .and_then(|gallery| gallery.read(cx).folders());
        let (top, stands) = (pose.top, pose.name.is_none());
        let word = move |_: Bounds<Pixels>, (), window: &mut Window, _: &mut App| {
            if let Some(folders) = folders.filter(|_| stands) {
                let mut name = name;
                name.at.y += px(top);
                folders.paint_name(name, f32::MAX, window);
            }
        };
        div()
            .id("home")
            .absolute()
            .left(px(edge - 10.))
            .top(px(6.))
            .w(px(KEY + 10.))
            .h(px(36.))
            .rounded(px(DROP))
            .when(!here, |s| s.cursor_pointer().hover(|s| s.bg(rgb(PATCH))))
            .child(div().absolute().left(px(10.)).top(px(8.)).child(squares()))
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

    fn panel_key(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let front = self.front.read(cx);
        if front.at_home() || front.authoring.editing() || front.film.is_some() {
            return None;
        }
        let up = front.panel_up();
        let hint = if up { "Canvas" } else { "Panel" };
        let press = cx.listener(|this: &mut Self, _: &MouseDownEvent, window, cx| {
            let front = this.front.clone();
            front.update(cx, |front, cx| front.press_panel(window, cx));
        });
        let key = key("panel", Art::Panel, up, hint).mr(px(-6.));
        Some(key.on_mouse_down(MouseButton::Left, press))
    }

    fn develop(&mut self, window: &Window, cx: &mut Context<Self>) {
        let pixels = window.scale_factor();
        let side = |side: f32| (side * pixels).round() as u32;
        let room = (side(SMALL.width), side(SMALL.height));
        let wanted = self.open.iter();
        let wanted: Vec<_> = wanted
            .map(|tab| (tab.path.clone(), tab.edition(cx), room))
            .collect();
        let faces = self.faces.clone();
        self.pictures
            .develop(&wanted, &faces, small, Self::developed, cx);
    }

    fn developed<'a>(this: &'a mut Self, cx: &mut Context<Self>) -> &'a mut Pictures<u64> {
        cx.notify();
        &mut this.pictures
    }

    pub(in crate::editor) fn uncovered(
        &self,
        alone: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let offer = alone.then(|| self.offer(true, cx));
        let open = offer.as_ref().is_some_and(|offer| offer.read(cx).is_open());
        let layer = || div().absolute().inset_0();
        let bare = window.is_bare();
        let keys = window_keys(CREAM, window, cx, Self::quit);
        let bar = row().absolute().top_0().left_0().right_0().h(px(BAR));
        let bar = bar
            .when(bare, |s| s.child(grip(None, window, cx)))
            .when(!bare, |s| s.justify_end())
            .children(offer)
            .children(keys);
        let shade = open.then(|| layer().occlude());
        layer().children(shade).child(bar).into_any_element()
    }

    pub(in crate::editor) fn bar(
        &mut self,
        pose: &Pose,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        self.develop(window, cx);
        let home = self.at_home();
        let (broad, side) = (broad(window), Self::side(window, cx));
        let drum = pose.drum;
        let gallery = self.gallery(cx);
        let scrolled = pose.stage == Stage::Home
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
        let line = || row().absolute().right(px(side)).h(px(BAR)).gap(px(18.));
        let rest = (drum < 1.).then(|| {
            let seat = gallery.filter(|_| home);
            let seat = seat.and_then(|gallery| gallery.read(cx).seat());
            let seat = seat.map(|seat| {
                let place = div().relative().flex_none().w(px(SEARCH)).h(px(TALL));
                place.child(measured(seat))
            });
            line()
                .top(px(-BAR * drum))
                .children(home.then(|| state(self, &self.front, cx)))
                .children(home.then(|| self.offer(false, cx)))
                .children(seat)
        });
        let tools = (drum > 0.).then(|| {
            let tabs = self.tabs(window, cx);
            let end = (!home).then(|| {
                let notes = state(self, &self.front, cx).flex_none();
                line()
                    .child(notes)
                    .child(self.offer(false, cx))
                    .children(self.panel_key(cx))
                    .child(measured(self.end.clone()))
            });
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(px(BAR * (1. - drum)))
                .h(px(BAR))
                .on_scroll(cx.listener(|this, e: &ScrollEvent, window, cx| {
                    this.roll(e, window, cx);
                }))
                .children(tabs)
                .children(end)
        });
        let keys = window_keys(INK, window, cx, Self::quit);
        let mark = div().absolute().left_0().right_0().top(px(BAR)).h(px(2.));
        div()
            .absolute()
            .top(px(pose.top))
            .left_0()
            .right_0()
            .h(px(BAR))
            .bg(rgb(CREAM))
            .text_color(rgb(INK))
            .font_family(fonts::TITLE)
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(TEXT))
            .occlude()
            .when(0. < drum && drum < 1., |s| s.overflow_hidden())
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .child(row().absolute().inset_0().child(grip(None, window, cx)))
            .child(self.home_key(pose, window, cx))
            .children(rest)
            .children(tools)
            .children(keys.map(|keys| keys.absolute().right_0().top_0()))
            .when(scrolled, |s| s.child(mark.bg(rgb(INK))))
            .into_any_element()
    }

    fn labels(&self, pose: &Pose, window: &Window, cx: &App) -> Vec<Label> {
        let turns = pose.stage == Stage::Way && self.ways.turns();
        let named = self.naming.as_ref().map(|naming| naming.id);
        let gone = self.ghosts.iter().filter(|_| turns);
        let tabs = self.open.iter().filter(|tab| {
            let shown = turns || self.shows(tab);
            shown && !self.ways.flies(tab.id)
        });
        let labels = gone.chain(tabs).filter_map(|tab| {
            let seat = self.ways.seat(tab.id)?;
            let closes = self.shows(tab) && seat[1] > 60.;
            let mut label = self.label(tab, seat, closes, window, cx);
            if named == Some(tab.id) {
                label.look.said.clear();
            }
            label.look.till = seat[0] + seat[1];
            let by = if turns { pose.leaf.edge - BAR } else { 0. };
            label.look = label.look.moved(pos(0., by));
            Some(label)
        });
        labels.collect()
    }

    fn papers(&self) -> Vec<Seen> {
        let desks = self.ways.desks();
        let last = |seen: &Seen| seen.editor == self.front;
        let (last, first): (Vec<_>, Vec<_>) = desks.into_iter().partition(last);
        first.into_iter().chain(last).collect()
    }

    pub(in crate::editor) fn under_leaf(&self, pose: &Pose, cx: &App) -> gpui::AnyElement {
        let gallery = self.gallery(cx);
        let folders = gallery.and_then(|gallery| gallery.read(cx).folders());
        let (leaf, stack, slid) = (pose.leaf, pose.stack, pos(0., pose.slid));
        let (high, under, sheet) = (pose.high, pose.under, pose.sheet);
        let files = self.files(cx);
        let (flights, papers) = (self.ways.flights(), self.papers());
        let paint = move |view: Bounds<Pixels>, (), window: &mut Window, cx: &mut App| {
            for flown in &flights {
                let mut mask = view;
                mask.size.width = px(flown.look.till);
                window.with_content_mask(Some(ContentMask { bounds: mask }), |window| {
                    if let Some(bounds) = flown.look.patch {
                        let round = (f32::from(bounds.size.height) / 5.).clamp(4., 10.);
                        window.paint_quad(fill(bounds, rgb(flown.tint)).corner_radii(px(round)));
                    }
                    flown.face.paint(flown.look.picture, window, cx);
                    flown.look.write(rgb(INK).into(), window, cx);
                });
            }
            if let Some(folders) = folders {
                if under {
                    folders.paint(0..1, &stack, window, cx);
                }
                if high > 0.01 && leaf.open() {
                    let page = !files && sheet > -f32::from(view.size.height);
                    let dark = SHADES[usize::from(!page)];
                    leaf.cast(dark, folders.plan.tall * 0.3 * high, window);
                }
            }
            if !leaf.open() {
                return;
            }
            let cx = &*cx;
            let paper = |bounds: Bounds<Pixels>, window: &mut Window| {
                for (at, seen) in papers.iter().enumerate() {
                    let clear = if at == 0 { 1. } else { seen.clear };
                    window.with_element_opacity(Some(clear), |window| {
                        seen.editor.read(cx).ground(bounds, slid, window);
                    });
                }
            };
            leaf.lay(true, &paper, window);
        };
        canvas(|_, _, _| (), paint)
            .absolute()
            .inset_0()
            .into_any_element()
    }

    pub(in crate::editor) fn on_leaf(
        &self,
        pose: &Pose,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let way = pose.stage == Stage::Way;
        if !way && self.front.read(cx).authoring.editing() {
            return vec![];
        }
        let (leaf, near) = (pose.leaf, pose.near);
        let labels = self.labels(pose, window, cx);
        let flights = self.ways.flights();
        let front = self.front.clone();
        let paint = move |view: Bounds<Pixels>, (), window: &mut Window, cx: &mut App| {
            if !leaf.open() {
                return;
            }
            if !way {
                let app = &*cx;
                let paper = |bounds: Bounds<Pixels>, window: &mut Window| {
                    front.read(app).ground(bounds, Pos::default(), window);
                };
                leaf.lay(false, &paper, window);
            }
            leaf.rim(near, window);
            let tab = ContentMask { bounds: leaf.tab() };
            if leaf.stands() {
                window.with_content_mask(Some(tab), |window| {
                    for label in &labels {
                        let mut bounds = view;
                        bounds.size.width = px(label.look.till);
                        window.with_content_mask(Some(ContentMask { bounds }), |window| {
                            label.paint(WHITE, window, cx);
                        });
                    }
                });
            }
            let band = ContentMask {
                bounds: leaf.band(view.size.width.into()),
            };
            for mask in [tab, band] {
                window.with_content_mask(Some(mask), |window| {
                    for flown in &flights {
                        let mut mask = view;
                        mask.size.width = px(flown.look.till);
                        window.with_content_mask(Some(ContentMask { bounds: mask }), |window| {
                            flown.face.paint(flown.look.picture, window, cx);
                            flown.look.write(rgb(WHITE).into(), window, cx);
                        });
                    }
                });
            }
        };
        let canvas = canvas(|_, _, _| (), paint).absolute().inset_0();
        let mut layers = vec![canvas.into_any_element()];
        if !way {
            layers.extend(self.front_tools(cx).map(IntoElement::into_any_element));
        }
        layers
    }

    pub(in crate::editor) fn over_leaf(&self, pose: &Pose, cx: &App) -> Option<gpui::AnyElement> {
        let gallery = self.gallery(cx)?.read(cx);
        let folders = gallery.folders()?;
        let (stack, line) = (pose.stack, pose.line);
        let name = pose.name.map(|name| {
            if pose.stage != Stage::Home || !gallery.parts() {
                return name;
            }
            let own = bar_name(folders.plan.view);
            NamePlace {
                at: own.at + pos(0., pose.top),
                ..own
            }
        });
        let from = match pose.stage {
            Stage::Way => usize::from(pose.under),
            _ => 3,
        };
        let paint = move |_: Bounds<Pixels>, (), window: &mut Window, cx: &mut App| {
            folders.paint(from..3, &stack, window, cx);
            if let Some(name) = name {
                folders.paint_name(name, line, window);
            }
        };
        let canvas = canvas(|_, _, _| (), paint).absolute().inset_0();
        Some(canvas.into_any_element())
    }
}
