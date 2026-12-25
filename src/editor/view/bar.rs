use super::{
    super::{Tabs, tabs::Tab},
    library::one_line,
    *,
};

const TAB: f32 = 190.;
const NAME: &str = "tab";

fn cell(ground: Option<Div>) -> Div {
    let under = ground.is_none();
    row()
        .when(under, |s| s.border_b_1().border_color(paper::line()))
        .children(ground.map(paper::window_onto))
}

fn tab(name: String, width: f32, ground: Option<Div>) -> Div {
    let front = ground.is_some();
    cell(ground)
        .group(NAME)
        .relative()
        .h_full()
        .w(px(TAB * width))
        .min_w_0()
        .overflow_hidden()
        .pl(px(14.))
        .pr(px(6.))
        .gap(px(6.))
        .text_color(rgb(if front { TEXT } else { MUTED }))
        .child(one_line(div()).flex_1().child(name))
}

impl Tabs {
    fn tab(
        &self,
        Tab {
            id,
            path,
            width,
            shift,
            ..
        }: &Tab,
        front: bool,
        now: Instant,
        cx: &mut Context<Self>,
    ) -> Part<gpui::Stateful<gpui::Div>> {
        let id = *id;
        let close = cross(cx, move |this: &mut Self, window, cx| {
            this.close_tab(id, window, cx);
        });
        let close = close.when(!front, |s| {
            s.opacity(0.).group_hover(NAME, |s| s.opacity(1.))
        });
        let ground = front.then(|| self.front().read(cx).ground(cx));
        tab(files::known(path), width.at(now), ground)
            .id((NAME, id))
            .left(self.room.get() * shift.at(now))
            .on_hover(cx.listener(move |this, enters, window, cx| {
                this.hover(id, *enters, window, cx);
            }))
            .cursor_pointer()
            .when(!front, |s| s.hover(|s| s.bg(paper::lit())))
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
            .child(close)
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
        if self.open.is_empty() && self.ghosts.is_empty() {
            return None;
        }
        let ground = self.at_home().then(|| self.front().read(cx).ground(cx));
        let home = cell(ground)
            .relative()
            .flex_none()
            .h_full()
            .w(px(BAR + 8.))
            .justify_center()
            .cursor_pointer()
            .when(!self.at_home(), |s| s.hover(|s| s.bg(paper::lit())))
            .child(symbol(
                "home.svg",
                px(13.),
                if self.at_home() { TEXT } else { MUTED },
            ))
            .child(tipped(
                div().absolute().inset_0(),
                "home".into(),
                "Start page (Ctrl+T)",
            ))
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
                tabs.push(tab(String::new(), 1., None).into_any_element());
            } else {
                tabs.push(shape.into_any_element());
            }
        }
        for ghost in self.ghosts.iter().rev() {
            let name = ghost.name.clone();
            let shape = tab(name, ghost.width.at(now), None);
            tabs.insert(ghost.at.min(tabs.len()), shape.into_any_element());
        }
        let room = self.room.clone();
        let front = self.front().clone();
        let notes = front.update(cx, |front, cx| front.state_of_things(cx));
        let bar = row()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(BAR))
            .bg(rgb(paper::PATCH))
            .text_color(rgb(TEXT))
            .text_size(px(13.))
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .child(home)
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
            .child(cell(None).h_full().flex_1())
            .child(cell(None).h_full().child(notes));
        Some(bar)
    }
}
