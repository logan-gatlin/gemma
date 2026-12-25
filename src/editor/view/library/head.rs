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
            .child(self.more_button("library-menu", HINT, || Whose::Library, cx))
    }

    fn tray_search(&self, live: bool, cx: &Context<Self>) -> Div {
        let swap = (self.swap_kind())
            .and_then(|kind| self.worker.library.get(kind))
            .map(|kind| format!("Replace {}", kind.metadata.name));
        let aim = swap.or_else(|| self.seat_aim());
        let hint = "Search the library";
        wall::search(&self.tray.search, aim, hint, live, Self::clear_search, cx)
    }

    fn seat_aim(&self) -> Option<String> {
        self.laid?;
        let wire = self.wire_source.as_ref()?;
        let end = wire.anchor();
        let snapshot = &self.worker.snapshot;
        let kind = self.node_kind(&end.node);
        let kind = kind.and_then(|kind| self.worker.library.get(kind));
        let group = || Some(snapshot.graph.group(&end.node)?.name.clone());
        let name = kind.map(|kind| kind.metadata.name.clone()).or_else(group);
        let side = if wire.from_input() { "Before" } else { "After" };
        name.map(|name| format!("{side} {name}"))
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
            .top(px(ADD_TOP))
            .size(px(ADD_SIZE))
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            .hover(|s| s.bg(rgb(LIT)))
            .child(symbol("more.svg", px(18.), TEXT))
            .when(self.popup.is_none(), |s| {
                let area = div().absolute().inset_0();
                s.child(tipped(area, id.into(), hint))
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_choices(whose(), e.position, window, cx);
                }),
            )
    }
}
