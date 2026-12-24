use super::*;

const SEARCH: f32 = 460.;
const END: f32 = ADD_INSET + ADD_SIZE + 16.;
const LIT: u32 = 0x343d42;

impl Editor {
    pub(super) fn tray_head(&self, live: bool, cx: &mut Context<Self>) -> Div {
        head()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .px(px(END))
            .justify_center()
            .child(self.tray_search(live, cx).w_full().max_w(px(SEARCH)))
            .child(self.menu_button(cx))
    }

    fn tray_search(&self, live: bool, cx: &Context<Self>) -> Div {
        let query = self.tray.search.read(cx).value();
        let empty = query.is_empty();
        let swap = (self.swap_kind())
            .and_then(|kind| self.worker.library.get(kind))
            .map(|kind| format!("Replace {}", kind.metadata.name));
        row()
            .min_w_0()
            .h(px(36.))
            .pl(px(12.))
            .gap(px(9.))
            .rounded(px(6.))
            .bg(instruments::ramp(0x0d1517, GLASS))
            .border_1()
            .border_color(rgb(0x4a6066))
            .text_size(px(14.))
            .child(symbol("search.svg", px(17.), 0xa9babc))
            .when_some(swap, |s, swap| {
                s.child(
                    one_line(muted(swap))
                        .flex_none()
                        .max_w(px(200.))
                        .text_size(px(14.)),
                )
                .child(div().flex_none().w(px(1.)).h(px(16.)).bg(rgb(0x4a6066)))
            })
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .when(empty, |s| {
                        s.child(
                            row()
                                .absolute()
                                .inset_0()
                                .text_color(rgb(0x92a3a6))
                                .child("Search the library"),
                        )
                    })
                    .map(|s| {
                        if live {
                            s.child(
                                Input::new(&self.tray.search)
                                    .appearance(false)
                                    .pl_0()
                                    .text_size(px(14.)),
                            )
                        } else {
                            s.child(row().h(px(34.)).truncate().child(query))
                        }
                    }),
            )
            .when(!empty, |s| {
                s.child(
                    row()
                        .flex_none()
                        .justify_center()
                        .size(px(28.))
                        .mr(px(3.))
                        .rounded(px(5.))
                        .cursor_pointer()
                        .hover(|s| s.bg(rgb(0x2b3c40)))
                        .child(symbol("close.svg", px(10.), 0xa9babc))
                        .on_mouse_down(MouseButton::Left, cx.listener(Self::clear_search)),
                )
            })
    }

    pub(super) fn clear_search(
        &mut self,
        _: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.stop_propagation();
        self.focus_picker(window, cx);
        cx.notify();
    }

    fn menu_button(&self, cx: &Context<Self>) -> Div {
        row()
            .absolute()
            .right(px(ADD_INSET))
            .top(px(ADD_INSET))
            .size(px(ADD_SIZE))
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            .hover(|s| s.bg(rgb(LIT)))
            .child(symbol("more.svg", px(18.), 0xa9babc))
            .when(self.popup.is_none(), |s| {
                let area = div().absolute().inset_0();
                let hint = "New node and packages";
                s.child(controls::full_label(area, "library-menu".into(), hint))
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    let right = this.tray.space.width - FRONT - ADD_INSET;
                    let at = pos(right - menu::WIDTH, ADD_INSET + ADD_SIZE + 7.);
                    this.open_choices(Whose::Library, at, window, cx);
                }),
            )
    }
}
