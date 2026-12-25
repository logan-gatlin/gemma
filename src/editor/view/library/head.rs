use super::*;

const HINT: &str = "New node and packages";
const END: f32 = ADD_INSET + ADD_SIZE + 16.;

impl Editor {
    pub(super) fn tray_head(&self, live: bool, cx: &mut Context<Self>) -> Div {
        head()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .px(px(END))
            .justify_center()
            .child(self.tray_search(live, cx))
            .child(
                row()
                    .absolute()
                    .left(px(MENU_LEFT))
                    .top(px(ADD_INSET))
                    .h(px(ADD_SIZE))
                    .gap(px(14.))
                    .children(self.words(cx)),
            )
            .child(self.more_button("library-menu", HINT, || Whose::Library, cx))
    }

    fn tray_search(&self, live: bool, cx: &Context<Self>) -> Div {
        let swap = (self.swap_kind())
            .and_then(|kind| self.worker.library.get(kind))
            .map(|kind| format!("Replace {}", kind.metadata.name));
        let hint = "Search the library";
        wall::search(&self.tray.search, swap, hint, live, Self::clear_search, cx)
    }

    pub(super) fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_picker(window, cx);
        cx.notify();
    }

    pub(in crate::editor::view) fn more_button(
        &self,
        id: &'static str,
        hint: &'static str,
        whose: impl Fn() -> Whose + 'static,
        cx: &Context<Self>,
    ) -> Div {
        row()
            .absolute()
            .right(px(ADD_INSET))
            .top(px(ADD_INSET))
            .size(px(ADD_SIZE))
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            .hover(|s| s.bg(rgb(LIT)))
            .child(symbol("more.svg", px(18.), TEXT))
            .when(self.popup.is_none(), |s| {
                let area = div().absolute().inset_0();
                s.child(controls::full_label(area, id.into(), hint))
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    let right = this.tray.space.width - FRONT - ADD_INSET;
                    let at = pos(right - menu::WIDTH, ADD_INSET + ADD_SIZE + 7.);
                    this.open_choices(whose(), at, window, cx);
                }),
            )
    }
}
