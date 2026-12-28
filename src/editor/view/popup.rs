use super::{
    menu::{Choices, Whose},
    radio::Channels,
    stash::Naming,
    surface::Tree,
    writing::Writing,
    *,
};
use crate::editor::{
    clipboard::Transfer,
    controls::{Field, Target},
    history::Way,
    packages::Action,
    surface::{Primitive, Surface},
};
use gpui_component::input;

const MARGIN: f32 = SPACE;
pub(super) const APART: f32 = TIGHT;

pub(in crate::editor) struct Popup {
    pub(super) at: Pos,
    pub(super) face: Face,
    pub(super) under: Option<Box<Popup>>,
}

impl Popup {
    pub(super) fn new(at: Pos, face: Face) -> Self {
        Self {
            at,
            face,
            under: None,
        }
    }

    pub(super) fn opened(&self) -> Option<&Target> {
        match &self.face {
            Face::Opened(target, _) => Some(target),
            _ => None,
        }
    }
}

pub(super) enum Face {
    Choices(Box<Choices>),
    Naming(Naming),
    Question(Action, usize),
    Opened(Target, Bounds<Pixels>),
    Channels(Box<Channels>),
}

impl Editor {
    pub(super) fn drop_all(&mut self) {
        self.commit_entry();
        self.cancel_wire();
        self.hovered_port = None;
        self.hovered_wire = None;
        self.inspector = None;
        self.drop_remark();
        self.fold(None);
        self.popup = None;
    }

    fn stands(&self, face: &Face) -> bool {
        let snapshot = &self.worker.snapshot;
        let known = |id: &String| snapshot.interfaces.contains_key(id);
        match face {
            Face::Naming(naming) => naming.stands(snapshot),
            Face::Question(..) => true,
            Face::Opened(target, _) => known(&target.node),
            Face::Channels(channels) => channels.card().is_none_or(known),
            Face::Choices(choices) => match &choices.whose {
                Whose::Cards(cards) => cards.iter().all(known),
                Whose::Port(socket) => socket.stands(snapshot),
                Whose::Cable(wire) => snapshot.graph.connections.contains(wire),
                Whose::Between(wire, end, _) => {
                    let end = Socket {
                        endpoint: end.clone(),
                        input: !wire.from_input(),
                    };
                    wire.socket().stands(snapshot) && end.stands(snapshot)
                }
                Whose::Device(target, ..) => known(&target.node),
                Whose::Text(Writing::Entry) => self.controls.entry.is_some(),
                _ => true,
            },
        }
    }

    pub(in crate::editor) fn keep_popup(&mut self) {
        while let Some(popup) = &self.popup
            && !self.stands(&popup.face)
        {
            self.fold(None);
            self.keep_channel();
            let popup = self.popup.take();
            self.popup = popup.and_then(|popup| Some(*popup.under?));
        }
    }

    pub(super) fn open_popup(&mut self, at: Pos, face: Face) {
        self.drop_remark();
        let under = self.popup.take();
        let under = under.filter(|popup| matches!(popup.face, Face::Channels(_)));
        self.popup = Some(Popup::new(at, face));
        if let Some(popup) = &mut self.popup {
            popup.under = under.map(Box::new);
        }
    }

    pub(super) fn shut_popup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.fold(None);
        self.keep_channel();
        if let Some(popup) = self.popup.take() {
            self.popup = popup.under.map(|under| *under);
            match popup.face {
                Face::Choices(choices) => match choices.whose {
                    Whose::Text(writing) => return self.return_to(&writing, window, cx),
                    Whose::Canvas => self.laid = None,
                    _ => {}
                },
                Face::Naming(naming) => {
                    if naming.in_place() {
                        self.drop_remark();
                    }
                    self.trust(&naming, cx);
                }
                _ => {}
            }
        }
        if self.channels().is_some() {
            self.focus_channels(window, cx);
        } else if self.authoring.editing() {
            self.authoring.refocus();
        } else if self.file_bar.read(cx).choosing() {
            self.focus_browser(window, cx);
        } else if self.file_bar.read(cx).browsing() {
            self.focus_gallery(window, cx);
        } else if self.picker.is_some() {
            self.focus_search(window, cx);
        } else {
            self.focus.focus(window, cx);
        }
        cx.notify();
    }

    pub(in crate::editor) fn shut_choices(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.shows_choices() {
            self.shut_popup(window, cx);
        }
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
            Some(Face::Question(..)) => self.question_key(&e.keystroke.key, window, cx),
            Some(Face::Opened(..)) => self.opened_key(&e.keystroke, window, cx),
            Some(Face::Channels(_)) => self.list_key(&e.keystroke.key, window, cx),
        }
    }

    fn question_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(Face::Question(action, _)) = self.popup.as_ref().map(|popup| &popup.face) else {
            return false;
        };
        let count = self.package_answers(action);
        let Some(Face::Question(_, at)) = self.popup.as_mut().map(|popup| &mut popup.face) else {
            return false;
        };
        let chosen = answered(key, at, count).filter(|_| !self.held_key.repeats);
        if let Some(chosen) = chosen {
            self.answer_package(chosen, window, cx);
        }
        true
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
                    self.move_mark(way);
                }
            }
            Some(Face::Naming(_)) => _ = self.naming_key(way, window, cx),
            Some(Face::Channels(_)) => self.next_channel_field(way == "up", window, cx),
            Some(Face::Question(..)) => _ = self.question_key(way, window, cx),
            Some(Face::Opened(..)) => self.commit_entry(),
            _ => {}
        }
        cx.notify();
    }

    pub(super) fn has_opened(&self) -> bool {
        self.popup.as_ref().and_then(Popup::opened).is_some()
    }

    pub(super) fn near_popup(&mut self, target: &Target, over: bool, cx: &mut Context<Self>) {
        if over || self.near_popup.as_ref() == Some(target) {
            self.near_popup = (over && self.drag.is_none()).then(|| target.clone());
            self.request_samples(cx);
        }
    }

    pub(super) fn plain_popup(&self) -> Option<&Popup> {
        let popup = self.popup.as_ref()?;
        match popup.face {
            Face::Choices(_) => popup.under.as_deref(),
            _ => Some(popup),
        }
    }

    pub(super) fn plain_popup_mut(&mut self) -> Option<&mut Popup> {
        let popup = self.popup.as_mut()?;
        match popup.face {
            Face::Choices(_) => popup.under.as_deref_mut(),
            _ => Some(popup),
        }
    }

    fn held_popup(&self, target: &Target) -> Option<&Surface> {
        let display = self.worker.previews.displays.get(&target.node)?;
        let popup = display.popup.as_ref().filter(|it| it.name == target.key);
        popup?.surface.as_ref()
    }

    fn unfolding(&self, target: &Target) -> bool {
        let display = self.worker.previews.displays.get(&target.node);
        display.is_some_and(|display| {
            let popup = display.popup.as_ref();
            display.error.is_none() && popup.is_none_or(|it| it.name != target.key)
        })
    }

    pub(super) fn popup_place(&self, view: gpui::Size<Pixels>) -> Option<Bounds<Pixels>> {
        let Some(Face::Opened(target, swatch)) = self.plain_popup().map(|popup| &popup.face) else {
            return None;
        };
        let (popup, margin) = (self.held_popup(target)?, px(MARGIN));
        let size = size(px(popup.width + 2.), px(popup.height + 2.));
        let most = view - size - gpui::size(margin, margin);
        let beside = || {
            self.layouts.get(&target.node)?;
            self.seen_at(&target.node)?;
            let card = self.card_bounds(&target.node);
            let right = card.right() + px(APART);
            let left = card.left() - px(APART) - size.width;
            let left = if right <= most.width { right } else { left };
            let free = card.contains(&swatch.center()) && left >= margin;
            free.then_some((left, swatch.center().y - size.height / 2.))
        };
        let (left, top) = beside().unwrap_or_else(|| {
            let below = swatch.bottom() + px(APART);
            let above = swatch.top() - px(APART) - size.height;
            let fits = below <= most.height;
            if !fits && above < margin + px(BAR) {
                let right = swatch.right() + px(APART);
                let left = swatch.left() - px(APART) - size.width;
                if right <= most.width || left >= margin {
                    return (
                        if right <= most.width { right } else { left },
                        swatch.center().y - size.height / 2.,
                    );
                }
            }
            let left = swatch.left().min(most.width).max(margin);
            (left, if fits { below } else { above })
        });
        Some(Bounds::new(
            gpui::point(left, top.min(most.height).max(margin + px(BAR))),
            size,
        ))
    }

    fn opened(&self, target: &Target, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let popup = self.held_popup(target)?;
        let display = &self.worker.previews.displays[&target.node];
        let tree = Tree {
            controls: Some(&self.controls),
            aimed: Some(&self.aimed),
            ..Tree::plain(&target.node, display, 1.)
        };
        let slip = slip()
            .p(px(1.))
            .overflow_hidden()
            .text_size(px(SAYING))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(touchable())
            .child(
                tree.root(&popup.root, "popup", cx)
                    .w(px(popup.width))
                    .h(px(popup.height)),
            );
        Some(slip.into_any_element())
    }

    fn opened_key(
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
            self.paste_into_popup(cx);
        }
        true
    }

    fn paste_into_popup(&mut self, cx: &mut Context<Self>) {
        let Some(target) = self.popup.as_ref().and_then(Popup::opened) else {
            return;
        };
        let (mut field, text) = (None, cx.read_from_clipboard().and_then(|item| item.text()));
        if let Some(display) = self.worker.previews.displays.get(&target.node) {
            let mut find = |part: &Primitive| {
                if let Some(edit) = part.edit.as_ref().filter(|edit| edit.binding == target.key) {
                    field = Some(Field::placed(&target.node, edit, &display.source));
                }
            };
            display.visit(&mut find);
            if let Some(popup) = self.held_popup(target) {
                popup.root.visit(&mut find);
            }
        }
        if let Some((field, text)) = field.zip(text) {
            self.begin_step();
            self.worker.hand_over(&field, "type", &text);
            self.begin_step();
        }
    }

    pub(super) fn popup(
        &mut self,
        view: gpui::Size<Pixels>,
        now: Instant,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let flower = self.choices_layer(view, window, cx);
        let plain = self.plain_layer(view, flower.is_none(), cx);
        if flower.is_none() && plain.is_none() {
            self.popup = (self.popup.take()).and_then(|popup| Some(*popup.under?));
        }
        let (at_once, plain) = match plain {
            Some((None, layer)) => (Some(layer), None),
            Some((Some(key), layer)) => (None, Some((key, layer.into_any_element()))),
            None => (None, None),
        };
        let shown = self.passages.popup.show(plain, now, window, cx);
        if let Some(layer) = at_once {
            let layer = layer.children(shown).children(flower);
            return vec![gpui::deferred(layer).into_any_element()];
        }
        shown
            .into_iter()
            .map(IntoElement::into_any_element)
            .chain(flower.map(IntoElement::into_any_element))
            .collect()
    }

    fn plain_layer(
        &self,
        view: gpui::Size<Pixels>,
        front: bool,
        cx: &mut Context<Self>,
    ) -> Option<(Option<String>, Div)> {
        let popup = self.plain_popup()?;
        let at = self
            .popup_place(view)
            .map_or(popup.at, |place| place.origin);
        let from = popup.at;
        let (key, ring, slip) = match &popup.face {
            Face::Choices(_) => return None,
            Face::Naming(naming) => {
                let key = (!naming.in_place()).then(|| format!("name {from:?}"));
                (key, self.ring(naming), Some(self.naming_slip(naming, cx)))
            }
            Face::Question(action, at) => {
                let question = self.package_question(action, *at, cx);
                let key = format!("question {from:?}");
                (Some(key), None, Some(question.into_any_element()))
            }
            Face::Opened(target, _) => {
                let slip = self.opened(target, cx);
                let key = format!("opened {} {}", target.node, target.key);
                (slip.is_some().then_some(key), None, slip)
            }
            Face::Channels(list) => {
                let slip = self.channels_slip(list, list.width(at, view), view, cx);
                (Some("channels".into()), None, Some(slip))
            }
        };
        let opens = popup.opened().is_some_and(|target| self.unfolding(target));
        if slip.is_none() && !opens {
            return None;
        }
        let note = front.then(|| self.popup_note(cx)).flatten();
        let shut = || {
            cx.listener(|this: &mut Self, _: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                this.commit_entry();
                if !this.leave_name(window, cx) {
                    this.shut_popup(window, cx);
                }
            })
        };
        let backdrop = div()
            .absolute()
            .inset_0()
            .when(!self.at_home() && self.renames_in_place().is_some(), |s| {
                s.top(px(BAR))
            })
            .occlude()
            .on_mouse_down(MouseButton::Left, shut())
            .on_mouse_down(MouseButton::Middle, shut())
            .on_mouse_down(MouseButton::Right, shut());
        let place = column().gap(px(APART)).children(slip).children(note);
        let place = if let Face::Channels(list) = &popup.face {
            let bounds = Bounds::centered_at(at, size(px(FIELD), px(FIELD)));
            by_card(bounds, view, px(list.width(at, view)))
                .child(place.items_start())
                .into_any_element()
        } else if matches!(&popup.face, Face::Naming(naming) if !naming.in_place())
            || matches!(popup.face, Face::Question(..))
        {
            by_card(
                Bounds::centered_at(at, size(px(FIELD), px(FIELD))),
                view,
                px(QUESTION),
            )
            .child(place.items_start())
            .into_any_element()
        } else {
            gpui::anchored()
                .position(at)
                .snap_to_window_with_margin(px(MARGIN))
                .child(place.items_start())
                .into_any_element()
        };
        let layer = div()
            .absolute()
            .inset_0()
            .children(ring)
            .child(backdrop)
            .child(place);
        Some((key, layer))
    }
}
