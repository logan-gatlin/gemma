use super::{
    super::{Tabs, tabs::Tab},
    art::{Art, picture},
    frame::{grip, window_keys},
    palette::{CREAM, CREASE, FADED, INK, ORANGE, SKY, WORD},
    *,
};

const TAB: f32 = 190.;
const HOME: f32 = BAR + 8.;
const INSET: f32 = 4.;
const NARROW: f32 = 72.;
const LOOSE: f32 = 14.;
const TIGHT: f32 = 8.;
const NAME: &str = "tab";

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Lies {
    Under,
    Front,
    Takes,
}

pub(super) fn piece(id: impl Into<gpui::ElementId>, lies: Lies) -> Part<gpui::Stateful<gpui::Div>> {
    let (face, ink) = match lies {
        Lies::Under => (None, FADED),
        Lies::Front => (Some(INK), CREAM),
        Lies::Takes => (Some(SKY), INK),
    };
    row()
        .id(id)
        .size_full()
        .min_w_0()
        .rounded_full()
        .text_color(rgb(ink))
        .when_some(face, |s, face| s.bg(rgb(face)))
        .when(lies == Lies::Under, |s| {
            s.group_hover(NAME, |s| s.bg(rgb(CREASE)).text_color(rgb(INK)))
        })
}

pub(super) fn cell() -> Div {
    row()
        .group(NAME)
        .relative()
        .h_full()
        .min_w_0()
        .px(px(INSET / 2.))
        .py(px(INSET))
}

fn tab(
    id: impl Into<gpui::ElementId>,
    name: String,
    width: f32,
    narrow: bool,
    lies: Lies,
    close: Option<Div>,
) -> Div {
    let name = if narrow {
        div()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .child(name)
    } else {
        one_line(div()).child(name)
    };
    let edge = px(if narrow { TIGHT } else { LOOSE });
    let piece = piece(id, lies)
        .overflow_hidden()
        .pl(edge)
        .when(lies != Lies::Front || narrow, |s| s.pr(edge))
        .font_family(fonts::TITLE)
        .font_weight(FontWeight::BOLD)
        .text_size(px(WORD))
        .child(name.flex_1())
        .children(close);
    cell().w(px(TAB * width)).child(piece)
}

impl Tabs {
    fn narrow(&self) -> bool {
        let room = self.room.get();
        room > px(0.) && room < px(NARROW)
    }

    fn tab(
        &self,
        Tab {
            id,
            path,
            width,
            shift,
            calls,
            ..
        }: &Tab,
        front: bool,
        now: Instant,
        cx: &mut Context<Self>,
    ) -> Part<gpui::Stateful<gpui::Div>> {
        let id = *id;
        let room = self.room.get();
        let narrow = self.narrow();
        let lies = match front {
            true => Lies::Front,
            false if self.takes(id) => Lies::Takes,
            false => Lies::Under,
        };
        let (face, ink) = match lies {
            Lies::Under => (CREASE, INK),
            Lies::Front => (INK, CREAM),
            Lies::Takes => (SKY, INK),
        };
        let close = cross(ink, cx, move |this: &mut Self, window, cx| {
            this.close_tab(id, window, cx);
        });
        let stays = front && !narrow;
        let close = row()
            .flex_none()
            .h_full()
            .pr(px(3.))
            .rounded_r_full()
            .when(!stays, |s| {
                s.absolute()
                    .right_0()
                    .when(narrow, |s| s.left_0().justify_end().rounded_full())
                    .bg(rgb(face))
                    .opacity(0.)
                    .group_hover(NAME, |s| s.opacity(1.))
            })
            .child(close);
        let close = (lies != Lies::Takes && (front || !narrow)).then_some(close);
        let name = files::known(path);
        let font = gpui::Font {
            weight: FontWeight::BOLD,
            ..gpui::font(fonts::TITLE)
        };
        let taken = INSET
            + match narrow {
                true => 2. * TIGHT,
                false if front => LOOSE + 23.,
                false => 2. * LOOSE,
            };
        let typography = &self.front.read(cx).typography;
        let wide = |name: &str| typography.line(name, WORD, font.clone()) + px(taken) > room;
        let cut = room > px(0.) && wide(&name);
        let mut short = name.clone();
        while narrow && short.chars().count() > 1 && wide(&short) {
            short.pop();
        }
        let hint = cut.then(|| {
            let area = div().absolute().inset_0();
            tipped(area, format!("tab:{id}"), &name)
        });
        let calls = calls.then(|| {
            let mark = row().absolute().left(px(INSET)).top_0().bottom_0();
            mark.child(dot(ORANGE).size(px(7.)))
        });
        tab(("piece", id), short, width.at(now), narrow, lies, close)
            .children(calls)
            .children(hint)
            .id((NAME, id))
            .left(room * shift.at(now))
            .on_hover(cx.listener(move |this, enters, window, cx| {
                this.hover(id, *enters, window, cx);
            }))
            .cursor_pointer()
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
    }

    fn panel_key(&self, cx: &mut Context<Self>) -> Option<Div> {
        let front = self.front.read(cx);
        if front.file().is_none() || front.authoring.editing() || front.film.is_some() {
            return None;
        }
        let up = front.panel_up();
        let hint = if up { "Canvas" } else { "Panel" };
        let hint = tipped(div().absolute().inset_0(), "panel".into(), hint);
        let key = piece("panel", if up { Lies::Front } else { Lies::Under })
            .justify_center()
            .child(picture(Art::Panel, 27.));
        let key = cell()
            .flex_none()
            .w(px(BAR + 8.))
            .pr(px(INSET))
            .cursor_pointer()
            .child(key)
            .child(hint);
        Some(key.on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, window, cx| {
                let front = this.front.clone();
                front.update(cx, |front, cx| front.press_panel(window, cx));
            }),
        ))
    }

    pub(in crate::editor) fn bar(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let now = Instant::now();
        self.ghosts.retain(|ghost| ghost.width.moving(now));
        let slides = |tab: &Tab| tab.width.moving(now) || tab.shift.moving(now);
        let moving = !self.ghosts.is_empty() || self.open.iter().any(slides);
        if moving {
            cx.on_next_frame(window, |_, _, cx| cx.notify());
        }
        if !self.has_bar(window) {
            return None;
        }
        let empty = self.open.is_empty() && self.ghosts.is_empty();
        let name = empty.then(|| "Gemma".to_owned());
        let lies = if self.at_home() {
            Lies::Front
        } else {
            Lies::Under
        };
        let hint = tipped(
            div().absolute().inset_0(),
            "start-page".into(),
            "Start page (Ctrl+T)",
        );
        let home = piece("home", lies)
            .justify_center()
            .child(picture(Art::Home, 27.));
        let home = cell()
            .flex_none()
            .w(px(HOME))
            .pl(px(INSET))
            .cursor_pointer()
            .child(home)
            .child(hint)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.show_home(window, cx)),
            );
        let mut lifted = None;
        let mut tabs = Vec::with_capacity(self.open.len());
        for (at, open) in self.open.iter().enumerate() {
            let shape = self.tab(open, self.shows(open), now, cx);
            if self.lifts(open, now) {
                let (room, shift) = (self.room.get(), open.shift.at(now));
                let shape = shape.absolute().w(room).left(room * (at as f32 + shift));
                lifted = Some(shape);
                tabs.push(cell().w(px(TAB)).into_any_element());
            } else {
                tabs.push(shape.into_any_element());
            }
        }
        for ghost in self.ghosts.iter().rev() {
            let name = ghost.name.clone();
            let shape = tab(
                ("ghost", ghost.at),
                name,
                ghost.width.at(now),
                self.narrow(),
                Lies::Under,
                None,
            );
            tabs.insert(ghost.at.min(tabs.len()), shape.into_any_element());
        }
        let room = self.room.clone();
        let front = self.front.clone();
        let at = self.open.iter().position(|open| self.shows(open));
        let hangs = px(HOME + INSET / 2.) + room.get() * at.unwrap_or(0) as f32;
        let notes = front.update(cx, |front, cx| {
            front.file_bar.update(cx, |bar, _| bar.hangs = hangs);
            front.state_of_things(cx)
        });
        let bar = row()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(BAR))
            .bg(rgb(CREAM))
            .text_color(rgb(INK))
            .text_size(px(13.))
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .children((!empty).then_some(home))
            .child(
                gpui::div()
                    .flex()
                    .relative()
                    .h_full()
                    .min_w_0()
                    .on_children_prepainted(move |tabs, _, _| {
                        let widths = tabs.iter().map(|tab| tab.size.width);
                        room.set(widths.fold(px(0.), Pixels::max));
                    })
                    .children(tabs)
                    .children(lifted),
            )
            .child(grip(name, window, cx))
            .child(notes.flex_none().max_w(gpui::relative(0.5)))
            .child(self.offer(false, cx))
            .children(self.panel_key(cx))
            .children(window_keys(window, cx, Self::quit));
        Some(bar)
    }
}
