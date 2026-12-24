use super::{
    files::{EDGE, buttons, panel, small},
    menu::{Choices, Item, WIDTH, Whose},
    stash::Naming,
    *,
};
use gpui_component::input;

const MARGIN: f32 = 8.;

pub(in crate::editor) struct Popup {
    pub(super) at: Pos,
    pub(super) face: Face,
}

pub(super) enum Face {
    Choices(Choices),
    Naming(Naming),
    Asking(String, Item),
}

pub(super) fn popup_panel() -> Div {
    column()
        .p(px(7.))
        .rounded(px(10.))
        .bg(rgb(PANEL))
        .border_1()
        .border_color(rgb(EDGE))
        .shadow_lg()
        .text_size(px(13.))
        .occlude()
}

impl Editor {
    pub(super) fn object_to_name(&mut self, reason: &str) -> bool {
        match self.popup.as_mut().map(|popup| &mut popup.face) {
            Some(Face::Naming(naming)) => naming.object(reason),
            Some(Face::Choices(choices)) => choices.object(reason),
            _ => false,
        }
    }

    pub(super) fn drop_all(&mut self) {
        self.commit_entry();
        self.cancel_wire();
        self.hovered_port = None;
        self.hovered_wire = None;
        self.inspector = None;
        self.remark = None;
        self.popup = None;
    }

    pub(super) fn open_popup(&mut self, at: Pos, face: Face) {
        self.remark = None;
        self.popup = Some(Popup { at, face });
    }

    pub(super) fn shut_popup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.popup = None;
        if self.file_bar.read(cx).choosing() {
            self.browser
                .update(cx, |browser, cx| browser.focus(window, cx));
        } else if self.file_bar.read(cx).browsing() {
            self.gallery
                .update(cx, |gallery, cx| gallery.focus(window, cx));
        } else if self.picker.is_some() {
            self.focus_search(window, cx);
        } else {
            self.focus.focus(window, cx);
        }
        cx.notify();
    }

    pub(super) fn popup_key(
        &mut self,
        e: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match self.popup.as_ref().map(|popup| &popup.face) {
            None => false,
            Some(Face::Choices(_)) => self.choices_key(&e.keystroke, window, cx),
            Some(Face::Naming(_)) => self.naming_key(&e.keystroke.key, window, cx),
            Some(Face::Asking(_, item)) => {
                let item = item.clone();
                match e.keystroke.key.as_str() {
                    "escape" => self.shut_popup(window, cx),
                    "enter" | "return" if !self.held_key.repeats => {
                        self.take_choice(item, window, cx);
                    }
                    _ => {}
                }
                true
            }
        }
    }

    pub(super) fn popup_shortcuts(surface: Div, cx: &Context<Self>) -> Div {
        surface
            .key_context("Input")
            .capture_action::<input::IndentInline>(cx.listener(|this, _, window, cx| {
                this.popup_tab("tab", "down", window, cx);
                cx.stop_propagation();
            }))
            .capture_action::<input::OutdentInline>(cx.listener(|this, _, window, cx| {
                this.popup_tab("shift-tab", "up", window, cx);
                cx.stop_propagation();
            }))
    }

    fn popup_tab(
        &mut self,
        key: &'static str,
        way: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.popup.as_ref().map(|popup| &popup.face) {
            Some(Face::Choices(_)) => {
                let key = gpui::Keystroke::parse(key).expect("a key");
                if !self.choices_key(&key, window, cx) {
                    self.move_mark(way, window, cx);
                }
            }
            Some(Face::Naming(_)) => _ = self.naming_key(way, window, cx),
            _ => {}
        }
        cx.notify();
    }

    pub(super) fn ask_first(&mut self, question: String, item: Item, at: Pos) {
        self.open_popup(at, Face::Asking(question, item));
    }

    fn question(text: &str, item: &Item, cx: &mut Context<Self>) -> gpui::AnyElement {
        let item = item.clone();
        let cancel = cx.listener(|this, _: &MouseDownEvent, window, cx| {
            cx.stop_propagation();
            this.shut_popup(window, cx);
        });
        let agree = cx.listener(move |this, _: &MouseDownEvent, window, cx| {
            cx.stop_propagation();
            this.take_choice(item.clone(), window, cx);
        });
        panel(WIDTH)
            .child(label(text.to_owned()))
            .child(muted("The old one goes to the trash."))
            .child(
                buttons()
                    .child(small("Cancel", false).on_mouse_down(MouseButton::Left, cancel))
                    .child(small("Replace", true).on_mouse_down(MouseButton::Left, agree)),
            )
            .into_any_element()
    }

    pub(super) fn popup(
        &mut self,
        view: gpui::Size<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let popup = self.popup.as_ref()?;
        let at = popup.at;
        let most = view.height - px(2. * MARGIN);
        let (ring, panel) = match &popup.face {
            Face::Choices(choices) if matches!(choices.whose, Whose::Main) => {
                (None, self.choices_panel(most - at.y, window, cx))
            }
            Face::Choices(_) => (None, self.choices_panel(most, window, cx)),
            Face::Naming(naming) => (self.ring(naming), Some(self.naming_panel(naming, cx))),
            Face::Asking(text, item) => (None, Some(Self::question(text, item, cx))),
        };
        let Some(panel) = panel else {
            self.popup = None;
            return None;
        };
        let shut = || {
            cx.listener(|this: &mut Self, _: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                if !this.popup_busy() && !this.leave_title(window, cx) {
                    this.shut_popup(window, cx);
                }
            })
        };
        let beside = div()
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(MouseButton::Left, shut())
            .on_mouse_down(MouseButton::Middle, shut())
            .on_mouse_down(MouseButton::Right, shut());
        let place = gpui::anchored()
            .position(at)
            .snap_to_window_with_margin(px(MARGIN))
            .child(panel);
        Some(
            div()
                .absolute()
                .inset_0()
                .children(ring)
                .child(beside)
                .child(place),
        )
    }
}
