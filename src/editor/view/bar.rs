use super::{
    super::{
        Tabs,
        project_preview::{contents, preview},
        tabs::{Naming, Tab},
    },
    art::{Art, picture},
    frame::{bare_bar, window_bar},
    kit::written_line,
    palette::{CREAM, INK, ORANGE, SKY},
    pictures::{Likeness, Pictures, likeness},
    *,
};
use gpui::{ContentMask, Entity, PathBuilder, SharedString, TextRun};
use gpui_component::input::Input;
use std::path::Path;

const TAB: f32 = 220.;
const OPEN: f32 = 176.;
const LEAST: f32 = 14.;
const NARROW: f32 = 84.;
const LETTERS: f32 = 30.;
const GAP: f32 = 6.;
pub(super) const DROP: f32 = 7.;
const TALL: f32 = 34.;
const INSET: f32 = 5.;
const PHOTO: gpui::Size<f32> = gpui::Size {
    width: 36.,
    height: 24.,
};
pub(super) const TEXT: f32 = 15.;
const FADE: usize = 7;
pub(super) const PATCH: u32 = 0xead9b8;
const PRESSED: u32 = 0xdfcb9f;
const BROAD: f32 = 1100.;
const RIM: f32 = 17.;

pub(super) fn broad(window: &Window) -> bool {
    window.viewport_size().width >= px(BROAD)
}

fn font(weight: FontWeight) -> gpui::Font {
    gpui::Font {
        weight,
        ..gpui::font(fonts::TITLE)
    }
}

fn fading(text: String, weight: FontWeight, ink: u32) -> Div {
    let paint = move |bounds: Bounds<Pixels>, (), window: &mut Window, cx: &mut gpui::App| {
        let line = |clear: f32, window: &Window| {
            let run = TextRun {
                len: text.len(),
                font: font(weight),
                color: gpui::Hsla::from(rgb(ink)).opacity(clear),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let text = SharedString::from(text.clone());
            let system = window.text_system();
            system.shape_line(text, px(TEXT), &[run], None)
        };
        let whole = line(1., window);
        let mut show = |line: gpui::ShapedLine, mask, window: &mut Window| {
            window.with_content_mask(Some(ContentMask { bounds: mask }), |window| {
                let left = gpui::TextAlign::Left;
                let _ = line.paint(bounds.origin, bounds.size.height, left, None, window, cx);
            });
        };
        if whole.width <= bounds.size.width {
            return show(whole, bounds.dilate(px(4.)), window);
        }
        if bounds.size.width < px(LETTERS) {
            return;
        }
        let step = px(2.);
        let clear = (bounds.size.width - step * FADE as f32).max(px(0.));
        let mut mask = bounds;
        mask.size.width = clear;
        show(whole, mask, window);
        for at in 0..FADE {
            let part = line(1. - (at as f32 + 0.5) / FADE as f32, window);
            let from = point(bounds.left() + clear + step * at as f32, bounds.top());
            show(
                part,
                Bounds::new(from, size(step, bounds.size.height)),
                window,
            );
        }
    };
    div().child(canvas(|_, _, _| (), paint).size_full())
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

fn hole(front: Entity<Editor>, cut: Gap) -> Div {
    let paint = move |bounds: Bounds<Pixels>, _, window: &mut Window, cx: &mut gpui::App| {
        let ends = [bounds.origin, bounds.bottom_right()];
        let [from, to] = ends.map(|at| cards::whole(at, window));
        let bounds = Bounds::from_corners(from, to);
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            front.read(cx).ground(bounds, window);
        });
        let round = px(9.);
        for (corner, way) in [(bounds.origin, 1.), (bounds.top_right(), -1.)] {
            let mut path = PathBuilder::fill();
            path.move_to(corner);
            path.line_to(corner + point(round * way, px(0.)));
            let near = pos(0., 0.448 * 9.);
            path.cubic_bezier_to(
                corner + point(px(0.), round),
                corner + point(near.y * way, px(0.)),
                corner + near,
            );
            path.close();
            if let Ok(path) = path.build() {
                window.paint_path(path, rgb(CREAM));
            }
        }
    };
    let place = move |bounds: Bounds<Pixels>, _: &mut Window, _: &mut gpui::App| cut.set(bounds);
    let paper = canvas(place, paint).size_full();
    let hole = div().absolute().left_0().right_0().bottom_0();
    hole.top(px(DROP)).child(paper)
}

#[derive(Clone, Copy, PartialEq)]
enum Lies {
    Under,
    Front,
    Covered,
    Takes,
}

impl Lies {
    fn ink(self) -> u32 {
        match self {
            Self::Front => CREAM,
            Self::Under | Self::Covered | Self::Takes => INK,
        }
    }
}

fn cell(width: f32, front: bool) -> Div {
    let mut cell = div()
        .relative()
        .h_full()
        .min_w(px(if front { OPEN } else { LEAST } * width))
        .mr(px(GAP * width));
    let style = cell.style();
    style.flex_grow = Some(0.);
    style.flex_shrink = Some(1.);
    style.flex_basis = Some(px(TAB * width).into());
    cell
}

fn patch(face: u32) -> Div {
    let patch = div().absolute().left_0().right_0().top(px(DROP));
    patch.h(px(TALL)).rounded(px(DROP)).bg(rgb(face))
}

impl Editor {
    fn covered(&self, cx: &gpui::App) -> bool {
        self.file_bar.read(cx).filing() || self.authoring.editing()
    }

    fn ground(&self, bounds: Bounds<Pixels>, window: &mut Window) {
        let pan = cards::whole(self.camera.pan, window) - bounds.origin;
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

impl Tabs {
    fn narrow(&self) -> bool {
        let room = self.room.get();
        room > px(0.) && room < px(NARROW)
    }

    fn photo(&self, path: &Path, front: bool) -> Div {
        let likeness = self.pictures.get(path).and_then(|(likeness, _)| likeness);
        let photo = match likeness {
            Some(Likeness::Picture(picture)) => {
                let print = image(&picture.image).flex_none();
                let print = print.w(px(PHOTO.width)).h(px(PHOTO.height));
                let print = row().absolute().inset_0().justify_center().child(print);
                print.into_any_element()
            }
            Some(Likeness::Map(map)) => {
                let map = map.show().flex_none().w(px(PHOTO.width));
                let paper = row().absolute().inset_0().justify_center();
                let paper = paper.bg(rgb(palette::PATCH));
                paper.child(map.h_full()).into_any_element()
            }
            None => paper::scrap().into_any_element(),
        };
        div()
            .absolute()
            .left(px(INSET))
            .right(px(INSET))
            .top(px(DROP + INSET))
            .max_w(px(PHOTO.width))
            .h(px(PHOTO.height))
            .rounded(px(3.))
            .overflow_hidden()
            .child(photo)
            .when(front && likeness.is_none(), |s| {
                let ring = div().absolute().inset_0().rounded(px(3.));
                s.child(ring.border_1().border_color(rgba(0xffffff60)))
            })
    }

    fn name(&self, text: String, lies: Lies, room: f32) -> Div {
        let weight = match lies {
            Lies::Front | Lies::Covered => FontWeight::BOLD,
            _ => FontWeight::MEDIUM,
        };
        fading(text, weight, lies.ink())
            .absolute()
            .left(px(2. * INSET + PHOTO.width + 4.))
            .right(px(room))
            .top(px(DROP))
            .h(px(TALL))
            .overflow_hidden()
    }

    fn tab(
        &self,
        tab: &Tab,
        front: bool,
        now: Instant,
        cx: &mut Context<Self>,
    ) -> Part<gpui::Stateful<gpui::Div>> {
        let id = tab.id;
        let room = self.room.get();
        let narrow = self.narrow();
        let naming = self.naming.as_ref().filter(|naming| naming.id == id);
        let lies = match front {
            true if self.front.read(cx).covered(cx) => Lies::Covered,
            true => Lies::Front,
            false if self.takes(id) => Lies::Takes,
            false => Lies::Under,
        };
        let under = self.under == Some(id) && lies != Lies::Takes;
        let face = match lies {
            Lies::Takes => SKY,
            Lies::Covered => PRESSED,
            _ if under => PRESSED,
            _ => PATCH,
        };
        let close = (naming.is_none() && (front || under && !narrow)).then(|| {
            let (face, ink) = match lies {
                Lies::Front => (CREAM, INK),
                _ => (INK, CREAM),
            };
            row()
                .group("close")
                .absolute()
                .right(px(INSET))
                .top(px(DROP + INSET))
                .size(px(PHOTO.height))
                .justify_center()
                .rounded(px(INSET))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(face)))
                .child(
                    symbol("close.svg", px(10.), lies.ink())
                        .group_hover("close", |s| s.text_color(rgb(ink))),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.close_tab(id, window, cx);
                    }),
                )
        });
        let name = files::known(&tab.path);
        let spare = if close.is_some() {
            INSET + PHOTO.height + 4.
        } else {
            2. * INSET
        };
        let typography = &self.front.read(cx).typography;
        let own = typography.line(&name, TEXT, font(FontWeight::MEDIUM));
        let hint = (narrow || own + px(70.) > room).then(|| {
            let area = div().absolute().inset_0();
            tipped(area, format!("tab:{id}"), &name)
        });
        let calls = tab.calls.then(|| {
            let mark = dot(ORANGE).absolute().left(px(1.)).top(px(DROP - 3.));
            mark.size(px(11.)).border_2().border_color(rgb(CREAM))
        });
        let text = match naming {
            Some(naming) => Self::naming(naming),
            None => self.name(name, lies, spare),
        };
        cell(tab.width.at(now), front || naming.is_some())
            .map(|s| match lies {
                Lies::Front => s.child(hole(self.front.clone(), self.cut.clone())),
                _ => s.child(patch(face)),
            })
            .child(self.photo(&tab.path, front))
            .child(text)
            .children(calls)
            .children(hint)
            .children(close)
            .id(("tab", id))
            .left(room * tab.shift.at(now))
            .on_hover(cx.listener(move |this, enters, window, cx| {
                this.hover(id, *enters, window, cx);
            }))
            .when(naming.is_none(), |s| s.cursor_pointer())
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

    fn naming(naming: &Naming) -> Div {
        let look = |line: Input| line.pl_0().pr_0().text_size(px(TEXT)).text_color(rgb(INK));
        let line = written_line(&naming.field, look);
        let trouble = naming.trouble.clone().map(|text| {
            let place = div().absolute().left_0().top(px(BAR - DROP));
            place.child(tip().whitespace_nowrap().child(text))
        });
        row()
            .absolute()
            .left(px(2. * INSET + PHOTO.width))
            .right(px(INSET))
            .top(px(DROP + INSET))
            .h(px(PHOTO.height))
            .px(px(4.))
            .rounded(px(3.))
            .bg(rgb(CREAM))
            .text_color(rgb(INK))
            .font_family(fonts::TITLE)
            .font_weight(FontWeight::MEDIUM)
            .child(line.flex_1().min_w_0())
            .children(trouble)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
    }

    fn home_key(&self, whole: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let here = self.at_home();
        let word = whole.then(|| {
            let word = div().font_family(fonts::SLAB).text_size(px(23.));
            word.font_weight(FontWeight::BOLD).child("Gemma")
        });
        row()
            .id("home")
            .flex_none()
            .h(px(36.))
            .px(px(10.))
            .gap(px(4.))
            .rounded(px(DROP))
            .when(!here, |s| s.cursor_pointer().hover(|s| s.bg(rgb(PATCH))))
            .child(picture(Art::Home, 33.))
            .children(word)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.show_home(window, cx)),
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
        if front.file().is_none() || front.authoring.editing() || front.film.is_some() {
            return None;
        }
        let up = front.panel_up();
        let hint = if up { "Canvas" } else { "Panel" };
        let press = cx.listener(|this: &mut Self, _: &MouseDownEvent, window, cx| {
            let front = this.front.clone();
            front.update(cx, |front, cx| front.press_panel(window, cx));
        });
        Some(key("panel", Art::Panel, up, hint).on_mouse_down(MouseButton::Left, press))
    }

    fn develop(&mut self, window: &Window, cx: &mut Context<Self>) {
        let faces = &self.front.read(cx).faces;
        if !self.faces.known() && faces.known() {
            self.faces = faces.clone();
        }
        let wanted: Vec<_> = (self.open.iter())
            .map(|tab| (tab.path.clone(), tab.edition(cx)))
            .collect();
        let pixels = window.scale_factor();
        let side = |side: f32| (side * pixels).round() as u32;
        let room = (side(PHOTO.width), side(PHOTO.height));
        let faces = self.faces.clone();
        self.pictures
            .develop(&wanted, room, &faces, small, Self::developed, cx);
    }

    fn developed<'a>(this: &'a mut Self, cx: &mut Context<Self>) -> &'a mut Pictures<u64> {
        cx.notify();
        &mut this.pictures
    }

    fn uncovered(&self, window: &mut Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        let offer = self.offer(true, cx);
        let open = offer.read(cx).is_open();
        let layer = || div().absolute().inset_0();
        let layer = layer().children(open.then(|| layer().occlude()));
        if window.is_bare() {
            let after = vec![offer.into_any_element()];
            let bar = bare_bar(after, Self::quit, window, cx);
            return layer.child(bar).into_any_element();
        }
        let place = div().absolute().top_0().right_0().child(offer);
        layer.child(place).into_any_element()
    }

    pub(in crate::editor) fn bar(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let now = Instant::now();
        self.ghosts.retain(|ghost| ghost.width.moving(now));
        let slides = |tab: &Tab| tab.width.moving(now) || tab.shift.moving(now);
        let moving = !self.ghosts.is_empty() || self.open.iter().any(slides);
        if moving {
            cx.on_next_frame(window, |_, _, cx| cx.notify());
        }
        if !self.has_bar(cx) {
            return self.uncovered(window, cx);
        }
        self.develop(window, cx);
        let own = self.cut.take().size.width;
        let wide = f32::from(window.viewport_size().width);
        let broad = broad(window);
        let slim = wide < 640.;
        let crowded = self.open.len() as f32 * (PHOTO.width + 2. * INSET + GAP) > wide - 480.;
        let home = self.home_key(broad || !crowded, cx);
        let mut lifted = None;
        let mut tabs = Vec::with_capacity(self.open.len());
        for (at, open) in self.open.iter().enumerate() {
            let front = self.shows(open);
            let shape = self.tab(open, front, now, cx);
            if self.lifts(open, now) {
                let (room, shift) = (self.room.get(), open.shift.at(now));
                let shape = shape.absolute().w(own.max(px(LEAST)));
                lifted = Some(shape.left(room * (at as f32 + shift)));
                tabs.push(cell(1., front).into_any_element());
            } else {
                tabs.push(shape.into_any_element());
            }
        }
        let mut front = self.open.iter().position(|open| self.shows(open));
        for ghost in self.ghosts.iter().rev() {
            let shape = cell(ghost.width.at(now), false);
            let shape = shape.child(patch(PATCH));
            let at = ghost.at.min(tabs.len());
            tabs.insert(at, shape.into_any_element());
            front = front.map(|front| front + usize::from(front >= at));
        }
        let widths = self.open.iter().map(|open| open.width.at(now));
        let widths = widths.chain(self.ghosts.iter().map(|ghost| ghost.width.at(now)));
        let full = widths.sum::<f32>() * (TAB + GAP);
        let (room, count) = (self.room.clone(), tabs.len());
        let tabs = gpui::div()
            .flex()
            .relative()
            .h_full()
            .w(px(full))
            .min_w_0()
            .ml(px(if slim { 10. } else { 20. }))
            .on_children_prepainted(move |tabs, _, _| {
                let tabs = tabs.iter().enumerate().take(count);
                let tabs = tabs.filter(|(at, _)| count < 2 || Some(*at) != front);
                let widths = tabs.map(|(_, tab)| tab.size.width + px(GAP));
                room.set(widths.fold(px(0.), Pixels::max));
            })
            .children(tabs)
            .children(lifted);
        let edge = if slim {
            18.
        } else {
            (wide * 0.025).clamp(24., 56.)
        };
        let side = px(edge - RIM);
        let before = vec![
            div().flex_none().w(side).into_any_element(),
            home.into_any_element(),
            tabs.into_any_element(),
        ];
        let cut = self.cut.clone();
        let notes = self.front.clone().update(cx, |front, cx| {
            front.file_bar.update(cx, |bar, _| bar.gap = cut);
            front.state_of_things(broad, cx)
        });
        let notes = notes.flex_none().max_w(gpui::relative(0.5));
        let mut after = vec![
            notes.into_any_element(),
            self.offer(false, cx).into_any_element(),
        ];
        after.extend(self.panel_key(cx).map(IntoElement::into_any_element));
        let margin = if window.is_bare() {
            px(0.)
        } else {
            px(edge - 6.)
        };
        after.push(div().flex_none().w(margin).into_any_element());
        window_bar(None, [before, after], Self::quit, window, cx)
            .opacity(self.bar_shows(cx))
            .font_family(fonts::TITLE)
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(TEXT))
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .into_any_element()
    }
}
