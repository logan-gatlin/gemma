use super::{
    menu::{Choices, Item, Whose},
    stash::Naming,
    surface::Tree,
    *,
};
use crate::editor::{
    clipboard::Transfer,
    controls::{Field, Target},
    history::Way,
    surface::{Press, Primitive, Surface},
};
use gpui_component::input;

const MARGIN: f32 = 8.;
pub(super) const APART: f32 = 4.;

pub(in crate::editor) struct Popup {
    pub(super) at: Pos,
    pub(super) face: Face,
}

pub(super) enum Face {
    Choices(Choices),
    Naming(Naming),
    Asking(String, Item),
    Panel(Target, Bounds<Pixels>),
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
            Some(Face::Panel(..)) => self.panel_key(&e.keystroke, window, cx),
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
            Some(Face::Panel(..)) => self.commit_entry(),
            _ => {}
        }
        cx.notify();
    }

    pub(super) fn ask_first(&mut self, question: String, item: Item, at: Pos) {
        self.open_popup(at, Face::Asking(question, item));
    }

    pub(super) fn panel_open(&self) -> bool {
        let face = self.popup.as_ref().map(|popup| &popup.face);
        matches!(face, Some(Face::Panel(..)))
    }

    fn held_panel(&self, target: &Target) -> Option<Surface> {
        let mut found = None;
        for widget in &self.worker.previews.displays.get(&target.node)?.widgets {
            widget.visit_surfaces(&mut |part| {
                if let Some(Press::Open { name, panel }) = &part.press
                    && *name == target.key
                {
                    found = Some(panel.clone());
                }
            });
        }
        found
    }

    pub(super) fn panel_place(&self, view: gpui::Size<Pixels>) -> Option<Bounds<Pixels>> {
        let Some(Face::Panel(target, swatch)) = self.popup.as_ref().map(|popup| &popup.face) else {
            return None;
        };
        let (panel, margin) = (self.held_panel(target)?, px(MARGIN));
        let size = size(px(panel.width + 2.), px(panel.height + 2.));
        let below = swatch.bottom() + px(APART);
        let above = swatch.top() - px(APART) - size.height;
        let fits = below + size.height <= view.height - margin || above < margin;
        let most = view - size - gpui::size(margin, margin);
        let left = swatch.left().min(most.width).max(margin);
        let top = if fits { below } else { above };
        Some(Bounds::new(
            gpui::point(left, top.min(most.height).max(margin)),
            size,
        ))
    }

    fn panel(&self, target: &Target, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let panel = self.held_panel(target)?;
        let tree = Tree {
            node: &target.node,
            display: &self.worker.previews.displays[&target.node],
            scale: 1.,
            measuring: None,
            key_rows: None,
            armed: false,
            entry: self.controls.entry.as_ref().filter(|entry| !entry.ahead),
            sent: None,
        };
        let plate = div()
            .occlude()
            .rounded(px(instruments::CONTROL_RADIUS + 5.))
            .border_1()
            .border_color(rgb(0x3f484c))
            .bg(instruments::ramp(0xe9eae7, 0xc1c6c7))
            .shadow_lg()
            .overflow_hidden()
            .text_size(px(13.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                tree.root(&panel.root, "panel", cx)
                    .w(px(panel.width))
                    .h(px(panel.height)),
            );
        Some(plate.into_any_element())
    }

    fn panel_key(
        &mut self,
        stroke: &gpui::Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.controls.entry.is_some() || Way::of(stroke).is_some() {
            return false;
        }
        if matches!(stroke.key.as_str(), "escape" | "enter" | "return") {
            self.shut_popup(window, cx);
        } else if Transfer::of(stroke) == Some(Transfer::Paste) {
            self.paste_into_panel(cx);
        }
        true
    }

    fn paste_into_panel(&mut self, cx: &mut Context<Self>) {
        let Some(Face::Panel(target, _)) = self.popup.as_ref().map(|popup| &popup.face) else {
            return;
        };
        let (mut field, text) = (None, cx.read_from_clipboard().and_then(|item| item.text()));
        let mut find = |part: &Primitive| {
            if let Some(edit) = part.edit.as_ref().filter(|edit| edit.binding == target.key) {
                field = Some(Field::placed(&target.node, edit));
            }
        };
        if let Some(display) = self.worker.previews.displays.get(&target.node) {
            let widgets = display.widgets.iter();
            widgets.for_each(|widget| widget.visit_surfaces(&mut find));
        }
        if let Some(panel) = self.held_panel(target) {
            panel.root.visit(&mut find);
        }
        if let Some((field, text)) = field.zip(text) {
            self.begin_step();
            self.worker.hand_over(&field, "type", text.trim());
            self.begin_step();
        }
    }

    fn asking(text: &str, item: &Item, cx: &mut Context<Self>) -> gpui::AnyElement {
        let item = item.clone();
        let cancel = button("Cancel", false, cx, Self::shut_popup);
        let agree = button("Replace", false, cx, move |this: &mut Self, window, cx| {
            this.take_choice(item.clone(), window, cx);
        });
        let answers = [answer(cancel, false, false), answer(agree, true, true)];
        let note = "The old one goes to the trash.".to_owned();
        kit::question(text, [note], answers).into_any_element()
    }

    pub(super) fn popup(
        &mut self,
        view: gpui::Size<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let popup = self.popup.as_ref()?;
        let at = self
            .panel_place(view)
            .map_or(popup.at, |place| place.origin);
        let most = view.height - px(2. * MARGIN);
        let (ring, panel) = match &popup.face {
            Face::Choices(choices) if matches!(choices.whose, Whose::Main) => {
                (None, self.choices_panel(most - at.y, window, cx))
            }
            Face::Choices(_) => (None, self.choices_panel(most, window, cx)),
            Face::Naming(naming) => (self.ring(naming), Some(self.naming_panel(naming, cx))),
            Face::Asking(text, item) => (None, Some(Self::asking(text, item, cx))),
            Face::Panel(target, _) => (None, self.panel(target, cx)),
        };
        let Some(panel) = panel else {
            self.popup = None;
            return None;
        };
        let shut = || {
            cx.listener(|this: &mut Self, _: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                this.commit_entry();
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
