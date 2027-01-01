use super::{
    marks::{Outline, Pen, Shape},
    *,
};
use crate::editor::{
    controls::{Controls, Field, Frame, Gesture, Input, Target},
    display::{Display, legible},
    hand::Grasp,
    layout::{Asked, Found, Lean, Shows, Slot, What},
    placement::Placement,
    pull::{Grip, Slide},
    stash::Cast,
    surface::{Align, Command, Drag as SurfaceDrag, Drawing, Fill, Press, Primitive},
};
use gpui::{
    AnyElement, App, AvailableSpace, Element, ElementId, GlobalElementId, InspectorElementId,
    LayoutId, LineCap, LineJoin, MouseMoveEvent, StrokeOptions,
};
use serde_json::Value;
use std::{cell::RefCell, cmp::Reverse, rc::Rc, time::Instant};
use svgtypes::SimplePathSegment as Segment;

type Locations = Rc<RefCell<Vec<(LayoutId, String)>>>;

struct Measure {
    child: AnyElement,
    locations: Locations,
    path: String,
}

impl Element for Measure {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let id = self.child.request_layout(window, cx);
        self.locations
            .borrow_mut()
            .push((id, std::mem::take(&mut self.path)));
        (id, ())
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }
}

pub(super) struct Tree<'a> {
    pub node: &'a str,
    pub display: &'a Display,
    pub scale: f32,
    pub measuring: Option<(Locations, &'a Asked<'a>)>,
    pub armed: bool,
    pub controls: Option<&'a Controls>,
    pub sent: Option<&'a super::cards::Sent>,
    pub sign: Option<super::radio::Sign>,
    pub frame: Frame,
    pub near: Option<&'a Socket>,
    pub base: usize,
    pub aimed: Option<&'a super::Aimed>,
    pub card: Option<(&'a Editor, CardData<'a>)>,
}

impl Editor {
    pub(super) fn held_style(&self, node: &str, part: &Primitive) -> Option<bool> {
        if part.hover.is_none() && part.active.is_none() {
            return None;
        }
        let Some(Drag::Control(drag)) = &self.drag else {
            return None;
        };
        let target = drag.gesture.target();
        let matches = match &drag.gesture {
            Gesture::Draw { field, .. } => part
                .edit
                .as_ref()
                .is_some_and(|edit| edit.binding == target.key && edit.path == field.path),
            Gesture::Slide { field, .. } => matches!(&part.drag,
                Some(SurfaceDrag::Slide { binding, path, .. }) if binding == &target.key && path == &field.path),
            _ => part
                .drag
                .as_ref()
                .is_some_and(|control| control.moves(&target.key)),
        };
        if node != target.node || !matches {
            return None;
        }
        let over = part.hover.is_some()
            && match part.shape() {
                Some(area) => {
                    let scale = f32::from(drag.bounds.size.width) / area.size[0];
                    let at = (drag.last.0 - drag.bounds.origin) / scale;
                    let [_, _, w, h] = area.bounds();
                    area.distance(at.x.into(), at.y.into()) * scale
                        <= targets::REACH.min(w.min(h) * scale * 0.5)
                }
                None => drag.bounds.contains(&drag.last.0),
            };
        (over || part.active.is_some()).then_some(over)
    }
}

impl<'a> Tree<'a> {
    pub fn plain(node: &'a str, display: &'a Display, scale: f32) -> Self {
        Self {
            node,
            display,
            scale,
            measuring: None,
            armed: false,
            controls: None,
            sent: None,
            sign: None,
            frame: Frame::default(),
            near: None,
            base: 0,
            card: None,
            aimed: None,
        }
    }

    fn lean(&self, place: &str) -> Option<&Lean> {
        self.card?.1.layout.leans.get(place)
    }

    fn own(&self) -> bool {
        self.card.is_some_and(|(_, card)| card.layout.own)
    }

    fn shown(
        &self,
        part: &Primitive,
        shows: &Shows,
        mut el: Div,
        idle: impl FnOnce(&mut Context<Editor>) -> Vec<AnyElement>,
        cx: &mut Context<Editor>,
    ) -> Div {
        if let Some((_, asked)) = &self.measuring {
            let line = |text: String| div().whitespace_nowrap().child(text);
            return match shows.what {
                What::Title => {
                    el.child(line(asked.title.0.to_owned()).w(asked.title.1 * self.scale))
                }
                What::State => el.children(idle(cx)),
                What::Icon => el,
                What::Words => el.children((asked.words)(shows).into_iter().map(line)),
            };
        }
        let Some((editor, card)) = self.card else {
            return el;
        };
        let kind = card.kind.expect("the card of a node");
        match shows.what {
            What::Title => el.child(editor.name(card, kind, cx)),
            What::State => el.children(editor.state(card, kind, |cx| idle(cx), cx)),
            What::Icon => el.child(super::image(&editor.worker.library[kind].icon).size_full()),
            What::Words => match shows.legend(card.spec, &card.layout.legends) {
                Some(legend) => {
                    if let Some(hover) = &part.hover
                        && editor.points_at(card, legend)
                    {
                        gpui::Refineable::refine(el.style(), &hover.project(self.scale));
                    }
                    editor.wording(card, legend, el)
                }
                None => el,
            },
        }
    }

    pub fn root(&self, root: &Primitive, path: &str, cx: &mut Context<Editor>) -> Div {
        let slot = column().size_full().relative();
        let rolls = self
            .lean(&path[self.base..])
            .is_some_and(|lean| lean.height.is_some());
        let slot = if self.own() && !rolls {
            slot
        } else {
            slot.overflow_hidden()
        };
        let frame = (!printing()).then(|| {
            let frame = self.frame.clone();
            let place = canvas(move |bounds, _, _| frame.set(bounds), |_, (), _, _| {});
            place.absolute().inset_0()
        });
        let slot = slot.children(frame);
        let marked = self.card.and_then(|(_, card)| card.marked);
        if marked.is_some_and(|control| !control.settings.is_empty()) {
            slot.child(self.element::<true>(root, Slot::Fill, path, cx))
        } else {
            slot.child(self.element::<false>(root, Slot::Fill, path, cx))
        }
    }

    fn noted(&self, child: AnyElement, path: &str) -> AnyElement {
        let Some((locations, _)) = &self.measuring else {
            return child;
        };
        Measure {
            child,
            locations: locations.clone(),
            path: path.to_owned(),
        }
        .into_any_element()
    }

    fn inside<const MARK: bool>(
        &self,
        part: &Primitive,
        path: &str,
        cx: &mut Context<Editor>,
    ) -> Vec<AnyElement> {
        let face = self.measuring.as_ref().and_then(|(_, asked)| asked.face);
        part.branches(path, face)
            .map(|(child, path, slot)| {
                let el = self.element::<MARK>(child, slot, &path, cx);
                self.rolled(el, child, &path[self.base..])
            })
            .collect()
    }

    fn rolled(&self, el: AnyElement, part: &Primitive, place: &str) -> AnyElement {
        let Some(lean) = self.lean(place) else {
            return el;
        };
        let Some([height, full]) = lean.height else {
            return el;
        };
        let push = self
            .card
            .and_then(|(_, card)| card.layout.pushes.get(place));
        let margin = top_margin(&part.style.project(self.scale));
        let above = margin + px(push.copied().unwrap_or_default() * self.scale);
        let slot = column().relative().w_full().flex_none().overflow_hidden();
        let slot = slot.top(px(lean.by * self.scale));
        let slot = slot.h(above + px(height * self.scale));
        let slot = slot.mb(px((full - height) * self.scale));
        slot.child(el).into_any_element()
    }

    fn element<const MARK: bool>(
        &self,
        part: &Primitive,
        slot: Slot,
        path: &str,
        cx: &mut Context<Editor>,
    ) -> AnyElement {
        let root = slot == Slot::Fill;
        let scale = self.scale;
        let mut el = div();
        *el.style() = part.style.project(scale);
        if root
            && let Some((editor, card)) = self.card
            && editor.worker.snapshot.parents.contains_key(card.id)
        {
            for shadow in el.style().box_shadow.iter_mut().flatten() {
                shadow.offset *= 0.55;
                shadow.blur_radius *= 0.55;
            }
        }
        if let Some(mount) = &part.mount {
            let bays = self
                .measuring
                .as_ref()
                .map(|(_, ask)| ask.bays)
                .or_else(|| self.card.map(|(_, card)| card.layout.bays.as_slice()));
            if let Some(bay) = bays.and_then(|bays| bays.iter().find(|b| b.mount == *mount)) {
                let room = bay.room.size;
                el = el.flex_none();
                if el.style().size.width.is_none() {
                    el = el.w(room.width * scale);
                }
                if el.style().size.height.is_none() {
                    el = el.h(room.height * scale);
                }
            }
        }
        if let Some(area) = part.shape() {
            let [x, y, width, height] = area.bounds().map(|n| px(n * scale));
            el = el.absolute().left(x).top(y).w(width).h(height);
            el = targets::shaped(el, area.clone(), scale);
        }
        let armed = part.armed.as_ref().filter(|_| self.armed);
        let sent = part.sent.as_ref().filter(|part| {
            let control = part.control(self.node);
            self.sent.is_some_and(|sent| sent.contains_key(control))
        });
        for style in armed.into_iter().chain(sent.map(|sent| &sent.style)) {
            gpui::Refineable::refine(el.style(), &style.project(scale));
        }
        if let Some(family) = &mut el.style().text.font_family {
            *family = match family.as_ref() {
                "monospace" => fonts::CODE.into(),
                "title" => fonts::TITLE.into(),
                _ => family.clone(),
            };
        }
        let place = &path[self.base..];
        let (push, top) = part.offsets(
            place,
            self.measuring.as_ref().map(|(_, asked)| *asked),
            self.card.map(|(_, card)| &card.layout.riders),
        );
        let push = push.or_else(|| self.card?.1.layout.pushes.get(place).copied());
        if let Some(push) = push {
            let margin = top_margin(el.style());
            el = el.mt(margin + px(push * scale));
        }
        if let Some(lean) = self.lean(place).filter(|_| !root) {
            el = match lean.height {
                Some(_) => el.flex_none(),
                None => el.top(px(lean.by * scale)),
            };
        }
        if let Some((editor, card)) = self.card {
            if let Some(top) = top {
                el = el.top(px(top * scale));
            }
            if let Some(port) = &part.port {
                let side = usize::from(!port.input);
                if let Some(dim) = card.layout.ports.dimmed[side].get(&port.name) {
                    el = el.opacity(Look::opacity(*dim));
                }
                if let Some(shut) = &part.shut
                    && editor.closed(self.node, card.spec, &port.name, port.input)
                {
                    gpui::Refineable::refine(el.style(), &shut.project(scale));
                }
            }
        }
        if root && self.own() {
            el = el.m_0().relative().inset_0().size_full();
            if let Some([_, full]) = self.lean(place).and_then(|lean| lean.height) {
                el = el.h(px(full * scale)).flex_none();
            }
        }
        if root {
            el.style()
                .size
                .width
                .get_or_insert(gpui::relative(1.).into());
            el.style()
                .size
                .height
                .get_or_insert(gpui::relative(1.).into());
        }
        if let Some(image) = &part.image {
            el = el.child(super::print::picture(&image.texture).size_full());
        }
        if let Some(Press::Channel { .. }) = &part.press {
            el = el.children(self.sign.as_ref().map(|sign| sign.draw(scale)));
        }
        if let Some(canvas) = &part.canvas {
            el = el.child(super::scene(canvas).absolute().inset_0().size_full());
        }
        if let (Some(sheet), Some((editor, card))) = (&part.words, self.card) {
            el = el.child(editor.long_text(card, sheet, cx).size_full());
        }
        let edit = part.edit.as_ref().map(|edit| {
            let field = Input::Field(Field::placed(self.node, edit, &self.display.source));
            let written = self.controls.and_then(|all| all.written(&field));
            (field, edit, written)
        });
        if let Some((.., Some(written))) = &edit {
            let shown = part.text.as_deref().unwrap_or_default();
            if matches!(part.drag, Some(SurfaceDrag::Slide { .. })) {
                let digits = div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(rgb(colors::CREAM))
                    .text_color(rgb(colors::INK))
                    .text_size(px(16. * scale))
                    .rounded(px(4. * scale));
                return el
                    .child(Editor::typed(digits, *written, shown, scale, cx))
                    .into_any_element();
            }
            el = Editor::typed(el, *written, shown, scale, cx);
        } else if let Some(text) = &part.text {
            el = if edit.is_some() {
                el.child(legible(text).0)
            } else {
                el.child(text.clone())
            };
        }
        let stated = matches!(edit, Some((.., Some((entry, _)))) if entry.states_unit());
        if let Some(shows) = &part.shows {
            el = self.shown(
                part,
                shows,
                el,
                |cx| self.inside::<MARK>(part, path, cx),
                cx,
            );
        } else if !stated {
            el = el.children(self.inside::<MARK>(part, path, cx));
        }
        if self.measuring.is_some() {
            let el = el.into_any_element();
            return if part.needs_bounds(slot) {
                self.noted(el, place)
            } else {
                el
            };
        }
        if super::print::printing() {
            if let Some((editor, _)) = self.card
                && let Some(over) = editor.held_style(self.node, part)
            {
                let hover = part.hover.iter().filter(|_| over);
                for style in hover.chain(&part.active) {
                    gpui::Refineable::refine(el.style(), &style.project(scale));
                }
            }
            return el.into_any_element();
        }
        if let Some(Press::Hand { name, .. }) = &part.scroll {
            let (id, name) = (self.node.to_owned(), name.clone());
            let source = self.display.source.clone();
            let bounds = Rc::new(Cell::new(Bounds::default()));
            let layout = bounds.clone();
            el.interactivity().on_hitboxes = Some(Box::new(move |area, hits| {
                layout.set(area);
                if let Some(hit) = hits.first_mut() {
                    hit.interactive = false;
                }
            }));
            el = el.on_scroll(cx.listener(move |editor, event: &ScrollEvent, _, cx| {
                let delta = event.delta;
                let lines = f32::from(delta.pixel_delta(px(1.)).y);
                if lines == 0. || event.modifiers.modified() || editor.authoring.editing() {
                    return;
                }
                cx.stop_propagation();
                let mut pull = Grip::new(scale).hand(event.position, bounds.get(), false, false);
                pull["gesture"] = "scroll".into();
                pull["dy"] = (lines / if delta.precise() { 84. } else { 3. }).into();
                editor.worker.act(&id, &name, pull, &source);
                cx.notify();
            }));
        }
        let aimed = self
            .aimed
            .or_else(|| self.card.map(|(editor, _)| &editor.aimed))
            .filter(|aimed| aimed.is(self.node));
        let pressed = |button| {
            aimed?;
            Grasp::of(part).find(|grasp| match button {
                Some(button) => matches!(grasp, Grasp::Button { .. }) && grasp.mouse() == button,
                None => matches!(grasp, Grasp::Knob { .. }),
            })
        };
        if let Some(aimed) = aimed {
            el = el.children(
                Grasp::of(part)
                    .filter(|g| !matches!(g, Grasp::Page(_, super::super::display::Language::Text)))
                    .map(|grasp| {
                        let area = grasp.hand(part).and_then(|(_, area)| area);
                        aimed.mark(grasp, area)
                    }),
            );
        }
        if self.card.is_some() && part.takes_left() {
            el = Editor::chooses(el, self.node, cx);
        }
        if let Some(port) = &part.port
            && let Some(style) = &part.hover
            && self
                .near
                .is_some_and(|near| near.matches(self.node, &port.name, port.input))
        {
            gpui::Refineable::refine(el.style(), &style.project(scale));
        }
        let bound = part
            .press
            .as_ref()
            .and_then(Press::binding)
            .or(match &part.drag {
                Some(SurfaceDrag::Slide { binding, .. } | SurfaceDrag::Scrub { binding, .. }) => {
                    Some(binding.as_str())
                }
                _ => None,
            })
            .or(part.edit.as_ref().map(|edit| edit.binding.as_str()));
        if MARK
            && let Some((_, card)) = self.card
            && let Some(control) = card.marked
        {
            let marked = |key: &str| control.settings.iter().any(|k| k == key);
            let hand = Grasp::of(part).any(|grasp| match grasp {
                Grasp::Button { place, .. } | Grasp::Knob { place, .. } => control
                    .hands
                    .as_ref()
                    .is_some_and(|hands| hands.contains(&place)),
                _ => control.settings.iter().any(|key| grasp.turns(key)),
            });
            if hand
                || bound.is_some_and(marked)
                || part
                    .words
                    .as_ref()
                    .is_some_and(|words| marked(&words.binding))
            {
                let light = gpui::Hsla::from(rgb(palette::YELLOW));
                let round = part.shape().is_some_and(|area| {
                    let [_, _, w, h] = area.bounds();
                    (w - h).abs() < 0.1
                });
                el = el.child(
                    div()
                        .absolute()
                        .inset(px(-1.))
                        .rounded(px(6.))
                        .when(round, |s| s.rounded_full())
                        .border_2()
                        .border_color(light)
                        .bg(light.opacity(0.045)),
                );
            }
        }
        for (button, action) in [
            (MouseButton::Right, &part.right_press),
            (MouseButton::Left, &part.press),
        ] {
            if button == MouseButton::Left
                && (part.locked || bound.is_some_and(|key| self.display.driven.contains_key(key)))
            {
                return controls::locked(el).into_any_element();
            }
            if let Some(Press::Hand { name, area, .. }) = action {
                let gesture = Gesture::Hand {
                    target: Target::new(self.node, name),
                    source: self.display.source.clone(),
                    press: Some(button),
                    grip: Grip::new(scale),
                };
                el = controls::draggable(
                    el,
                    gesture,
                    area.as_ref(),
                    pressed(Some(button)),
                    scale,
                    cx,
                );
            }
            if let Some(Press::Action { name, data, joins }) = action {
                el = controls::draggable(
                    el,
                    Gesture::Action {
                        target: Target::new(self.node, name),
                        data: data.clone(),
                        press: Some(button),
                        joins: *joins,
                        grip: Grip::new(scale),
                        frame: None,
                    },
                    None,
                    pressed(Some(button)),
                    scale,
                    cx,
                );
            }
        }
        if let Some(style) = &part.hover {
            let style = style.project(scale);
            el = el.hover(move |_| style);
        }
        if let Some(Press::Add { name }) = &part.press {
            let socket = Socket {
                endpoint: Endpoint {
                    node: self.node.to_owned(),
                    port: name.clone(),
                },
                input: true,
            };
            el = el.on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                    if this.drag.is_some() || this.wire_source.is_some() || this.shut(&socket) {
                        return;
                    }
                    window.prevent_default();
                    this.commit_entry();
                    this.drag = Some(Drag::Jack {
                        socket: socket.clone(),
                        press: e.position,
                    });
                    cx.notify();
                }),
            );
        }
        if let Some(Press::Open { name }) = &part.press {
            let target = Target::new(self.node, name);
            let place = Rc::new(std::cell::Cell::new(Bounds::default()));
            let (swatch, near) = (place.clone(), target.clone());
            let key = gpui::SharedString::from(format!("{} {name}", self.node));
            el.interactivity().element_id = Some(key.into());
            el.interactivity()
                .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                    this.near_popup(&near, *over, cx);
                }));
            el = el
                .child(
                    canvas(move |bounds, _, _| place.set(bounds), |_, _, _, _| {})
                        .absolute()
                        .inset_0(),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                        window.prevent_default();
                        this.commit_entry();
                        let face = super::popup::Face::Opened(target.clone(), swatch.get());
                        this.open_popup(e.position, face);
                        this.request_samples(cx);
                        cx.notify();
                    }),
                );
        }
        if let Some(press) = &part.press
            && let Some(key) = press.binding()
        {
            let target = Target::new(self.node, key);
            if let Press::Set { value, .. } = press {
                let (target, value) = (target.clone(), value.clone());
                el = el.on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _, cx| {
                    if let Some((held, start)) = &this.controls.sliding
                        && e.dragging()
                        && *held == target
                    {
                        this.worker
                            .scrub_field(&target.node, &target.key, value.clone(), *start);
                        cx.notify();
                    }
                }));
            }
            let action = press.clone();
            let clicked = pressed(Some(MouseButton::Left));
            el = el.on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    if window.default_prevented() {
                        return;
                    }
                    window.prevent_default();
                    let Some(spec) = this.worker.snapshot.interfaces.get(&target.node) else {
                        return;
                    };
                    if !spec.config.contains_key(&target.key) {
                        return;
                    }
                    if this.aimed.is(&target.node) {
                        this.aimed.pressed = clicked.clone();
                    }
                    if matches!(
                        action,
                        Press::File { .. } | Press::Folder { .. } | Press::Target { .. }
                    ) {
                        this.choose_for(target.clone(), &action, window, cx);
                        return;
                    }
                    if let Press::Learn { wish, .. } = &action {
                        this.learn(target.clone(), wish.clone(), cx);
                        return;
                    }
                    if let Press::Channel { .. } = &action {
                        this.choose_channel(target.clone(), window, cx);
                        return;
                    }
                    if let Press::Device { choices, .. } = &action {
                        this.choose_device(target.clone(), choices.clone(), window, cx);
                        return;
                    }
                    match &action {
                        Press::Set { value, .. } => {
                            this.worker.begin_drag(&target.node);
                            this.controls.sliding = Some((target.clone(), Instant::now()));
                            this.worker
                                .drag_field(&target.node, &target.key, value.clone());
                        }
                        Press::Window { monitor, .. } => {
                            let next = this.worker.windows.press(&target.node, monitor).into();
                            this.worker.set_field(&target.node, &target.key, next);
                        }
                        Press::File { .. }
                        | Press::Folder { .. }
                        | Press::Target { .. }
                        | Press::Device { .. }
                        | Press::Channel { .. }
                        | Press::Learn { .. }
                        | Press::Open { .. }
                        | Press::Add { .. }
                        | Press::Hand { .. }
                        | Press::Action { .. } => {
                            unreachable!()
                        }
                    };
                    cx.notify();
                }),
            );
        }
        if let Some(drag) = &part.drag {
            let field = |binding: &str, path: &str, rules: &Value| {
                let target = Target::new(self.node, binding);
                Field::new(target, path.into(), Some(rules.clone()))
            };
            let area = match drag {
                SurfaceDrag::Hand { area, .. } => area.as_ref(),
                _ => None,
            };
            let gesture = match drag {
                SurfaceDrag::Hand { name, .. } => Gesture::Hand {
                    target: Target::new(self.node, name),
                    source: self.display.source.clone(),
                    press: None,
                    grip: Grip::new(scale),
                },
                SurfaceDrag::Action {
                    name,
                    data,
                    follows,
                } => Gesture::Action {
                    target: Target::new(self.node, name),
                    data: data.clone(),
                    press: None,
                    joins: 0.,
                    grip: Grip::new(scale),
                    frame: (!follows).then(|| self.frame.clone()),
                },
                SurfaceDrag::Scrub { binding, rules } => Gesture::Scrub {
                    field: field(binding, "", rules),
                    scrub: Default::default(),
                },
                SurfaceDrag::Slide {
                    binding,
                    path,
                    rules,
                } => Gesture::Slide {
                    field: field(binding, path, rules),
                    slide: Slide::new(scale),
                },
            };
            el = controls::draggable(el, gesture, area, pressed(None), scale, cx);
        }
        if part.turn.is_some() {
            el.style().mouse_cursor = Some(glove::KNOB);
        }
        let hand = match (&part.drag, &part.press) {
            (Some(_), _) => Some(CursorStyle::OpenHand),
            (_, Some(_)) => Some(CursorStyle::PointingHand),
            _ => None,
        };
        if let Some(cursor) = hand {
            el.style().mouse_cursor.get_or_insert(cursor);
        }
        let mut draggable = part.drag.is_some();
        if let Some((Input::Field(field), edit, None | Some((_, false)))) = edit
            && !matches!(part.drag, Some(SurfaceDrag::Slide { .. }))
        {
            el.style().mouse_cursor.get_or_insert(CursorStyle::IBeam);
            draggable |= field.dial_rules().is_some();
            el = Editor::editable(el, field, edit.text.clone(), cx);
        }
        if draggable
            && let Some(aimed) = aimed
            && let Some(drag) = Grasp::of(part).filter(Grasp::drags).last()
        {
            aimed.mark_drag(&mut el, drag);
        }
        if let Some(style) = &part.active {
            let style = style.project(scale);
            let key = part
                .id
                .as_ref()
                .map_or_else(|| format!("path:{path}"), |id| format!("id:{id}"));
            el.id(gpui::SharedString::from(key))
                .active(move |_| style)
                .into_any_element()
        } else {
            el.into_any_element()
        }
    }
}

fn top_margin(style: &gpui::StyleRefinement) -> Pixels {
    match style.margin.top {
        Some(gpui::Length::Definite(gpui::DefiniteLength::Absolute(
            gpui::AbsoluteLength::Pixels(margin),
        ))) => margin,
        _ => px(0.),
    }
}

const FINE: f32 = 4.;

fn measure(
    asked: Asked<'_>,
    display: &Display,
    window: &mut Window,
    cx: &mut Context<Editor>,
) -> Found {
    let locations = Locations::default();
    let tree = Tree {
        measuring: Some((locations.clone(), &asked)),
        ..Tree::plain("", display, FINE)
    };
    let tree = tree.element::<false>(asked.root, Slot::Free, "", cx);
    let whole = div().flex().text_size(px(13. * FINE)).child(tree);
    let mut element = whole.into_any_element();
    let id = element.request_layout(window, cx);
    let room = size(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
    window.compute_layout(id, room, cx);
    let whole = window.layout_bounds(id);
    let rects = locations.take().into_iter();
    let rects = rects.map(|(id, path)| {
        let rect = window.layout_bounds(id) - whole.origin;
        (path, rect.map(|side| side / FINE))
    });
    Found {
        size: whole.size / FINE,
        rects: rects.collect(),
    }
}

impl Editor {
    pub(super) fn measure_cast(
        &mut self,
        cast: &mut Cast,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cast.lay(self, id);
        self.measure_faces(cast, window, cx);
    }

    pub(super) fn measure_faces(
        &self,
        cast: &mut Cast,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let width = &|text: &str, role| self.typography.width(text, role);
        cast.measure(|display, layout, spec| {
            layout.resolve_nested(spec, width, |asked| measure(asked, display, window, cx))
        });
    }

    pub(super) fn resolve_layout(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.measure_layout) {
            return;
        }
        let start = Instant::now();
        let share = if self.worker.placeholders() { 1 } else { 2 };
        let spare = self.canvas.purse / share;
        let over = || start.elapsed() > spare;
        let width = &|text: &str, role| self.typography.width(text, role);
        let mut settle = |display: &Display, layout: &mut CardLayout, spec: &gemma::Interface| {
            layout.resolve_nested(spec, width, |asked| measure(asked, display, window, cx))
        };
        let still = self.film.is_some() || self.canvas.preparing();
        let grabbed = self.drag.as_ref().and_then(Drag::control);
        let grabbed = grabbed.map(|held| held.node.clone());
        let time = self.pace.time;
        let snapshot = &self.worker.snapshot;
        let mut waiting = HashSet::new();
        for id in &self.unmeasured() {
            let Some(display) = self.worker.previews.displays.get(id) else {
                continue;
            };
            if waiting.contains(id.as_str()) || !self.canvas.holds(id) && over() {
                waiting.extend(snapshot.ancestors(id));
                self.measure_layout = true;
                continue;
            }
            let mut layout = self.layouts.remove(id).unwrap();
            let opening = self
                .dock
                .as_ref()
                .filter(|d| d.place.host == *id)
                .and_then(|d| Some((d.place.field.as_str(), d.opening?)));
            layout.size_bays(&self.layouts, opening);
            let before = layout.bounds;
            if settle(display, &mut layout, &snapshot.interfaces[id]) {
                layout.extend_rails(&snapshot.graph, &snapshot.parents);
                if still {
                    self.glides.leave(id, None, &layout);
                }
                self.glides
                    .meet(id, &layout, grabbed.as_ref() == Some(id), time);
                self.canvas.owe([id.clone()]);
                let seat = self.crowd.entry(id.clone());
                seat.or_insert(Placement::Grown(before));
            }
            self.layouts.insert(id.clone(), layout);
        }
        if !self.measure_layout {
            self.glides.measured();
        }
        let (mut resized, mut open) = (false, vec![]);
        for (id, layout) in &mut self.library_layouts {
            if !layout.needs_measurement() {
                continue;
            }
            if over() {
                self.measure_layout = true;
                continue;
            }
            let node = &self.worker.library[id];
            if settle(&node.display, layout, &node.interface) {
                resized = true;
                if !layout.places.is_empty() {
                    open.push((id.clone(), layout.places.clone()));
                }
            }
        }
        let mut cast_resized = false;
        for cast in self.stash.casts() {
            cast_resized |= cast.measure(&mut settle);
        }
        if resized {
            self.meet_faces();
        }
        if resized || cast_resized {
            self.showroom.restale();
        }
        for (kind, places) in open {
            self.draw_listed(kind, &places, cx);
        }
        if self.measure_layout {
            cx.on_next_frame(window, |this, _, cx| this.redraw(cx));
        }
    }

    fn unmeasured(&self) -> Vec<String> {
        let layouts = self.layouts.iter();
        let ids = layouts.filter(|(_, layout)| layout.needs_measurement());
        let mut ids: Vec<_> = ids.map(|(id, _)| id.clone()).collect();
        if ids.len() < 2 {
            return ids;
        }
        let snapshot = &self.worker.snapshot;
        let view = self.viewport.size().unwrap_or_default();
        let view = [Pos::default(), point(view.width, view.height)];
        let [from, to] = view.map(|at| self.camera.unproject(at));
        let view = Bounds::from_corners(from, to);
        ids.sort_by_cached_key(|id| {
            let around: Vec<_> = snapshot.ancestors(id).collect();
            let host = around.last().copied().unwrap_or(id);
            let at = self.positions.get(host).filter(|_| self.here(host));
            let turn = at.map(|at| {
                let size = self.layouts[host].bounds.size;
                super::cards::queue(Bounds::new(*at, size), view)
            });
            (
                turn.unwrap_or(u32::MAX),
                host.to_owned(),
                Reverse(around.len()),
            )
        });
        ids
    }

    fn draw_listed(&mut self, kind: String, places: &[gpui::Size<f32>], cx: &mut Context<Self>) {
        let old = self.worker.library[&kind].clone();
        let places: Vec<_> = places.iter().map(|at| [at.width, at.height]).collect();
        let key = kind.clone();
        let answer = self.worker.ask(move |live| {
            let (_, display) = live.template(&key, &places).ok()?;
            serde_json::from_value::<Display>(display).ok()
        });
        cx.spawn(async move |this, cx| {
            let drawn = cx.background_spawn(async move { answer.recv() }).await;
            let Ok(Some(display)) = drawn else { return };
            let _ = this.update(cx, |editor, cx| {
                let library = &mut editor.worker.library;
                let now = library.get_mut(&kind).filter(|now| Arc::ptr_eq(now, &old));
                if let Some(now) = now {
                    Arc::make_mut(now).display = Arc::new(display);
                    editor.measured.insert(kind, now.clone());
                    editor.showroom.restale();
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

fn corners_of(room: Bounds<Pixels>) -> Vec<Pos> {
    let (from, to) = (room.origin, room.bottom_right());
    vec![from, point(to.x, from.y), to, point(from.x, to.y)]
}

fn rounded(room: Bounds<Pixels>, radius: f32) -> Option<Arc<[Pos]>> {
    const PARTS: usize = 12;
    let radius = radius.min(f32::from(room.size.width.min(room.size.height)) / 2.);
    (radius > 0.5).then(|| {
        let corner = |quarter: usize, part: usize| {
            let turn = (quarter as f32 + part as f32 / PARTS as f32) * std::f32::consts::FRAC_PI_2;
            let (up, along) = turn.sin_cos();
            let [right, below] = [quarter == 0 || quarter == 3, quarter < 2];
            let side = |far, low: Pixels, high: Pixels| {
                if far {
                    high - px(radius)
                } else {
                    low + px(radius)
                }
            };
            let from = room.origin;
            let to = room.bottom_right();
            let hub = point(side(right, from.x, to.x), side(below, from.y, to.y));
            hub + pos(along * radius, up * radius)
        };
        (0..4)
            .flat_map(|quarter| {
                let span = if quarter % 2 == 0 {
                    room.size.height
                } else {
                    room.size.width
                };
                let start = usize::from(span == px(2. * radius));
                (start..=PARTS).map(move |part| corner(quarter, part))
            })
            .collect()
    })
}

fn holds(rim: &[Pos], room: Bounds<Pixels>) -> bool {
    corners_of(room).into_iter().all(|at| {
        rim.iter().zip(rim.iter().cycle().skip(1)).all(|(a, b)| {
            let (way, off) = (*b - *a, at - *a);
            f32::from(way.x) * f32::from(off.y) >= f32::from(way.y) * f32::from(off.x) - 0.01
        })
    })
}

impl Drawing {
    pub(super) fn draw(&self, b: Bounds<Pixels>, pen: &mut Pen) {
        let sx = f32::from(b.size.width) / self.width;
        let sy = f32::from(b.size.height) / self.height;
        let scale = sx.min(sy);
        if scale <= 0. {
            return;
        }
        if let Some([x, y, width, height, radius]) = self.clip {
            let room = Bounds::new(pos(x * sx, y * sy), size(px(width * sx), px(height * sy)));
            let rim = rounded(room, radius * scale);
            pen.within(room + b.origin, |pen| self.strokes(b, rim.as_ref(), pen));
        } else {
            self.strokes(b, None, pen);
        }
    }

    fn strokes(&self, b: Bounds<Pixels>, rim: Option<&Arc<[Pos]>>, pen: &mut Pen) {
        let sx = f32::from(b.size.width) / self.width;
        let sy = f32::from(b.size.height) / self.height;
        let scale = sx.min(sy);
        let p = |x: f32, y: f32| b.origin + pos(x * sx, y * sy);
        let shaped = |outline: Outline| match rim {
            Some(rim) => Outline::Within(Box::new(outline), rim.clone()),
            None => outline,
        };
        for cmd in &self.commands {
            match &**cmd {
                Command::Rect {
                    x,
                    y,
                    width,
                    height,
                    radius,
                    fill: color,
                    shadow,
                    stroke,
                    stroke_width,
                } => {
                    if *width <= 0. || *height <= 0. {
                        continue;
                    }
                    let rect = Bounds::new(p(*x, *y), size(px(width * sx), px(height * sy)));
                    let radius = px(radius * scale);
                    if let Some(shadow) = shadow {
                        pen.shadow(
                            rect,
                            radius,
                            gpui::BoxShadow {
                                color: shadow.color,
                                offset: pos(shadow.x * sx, shadow.y * sy),
                                blur_radius: px(shadow.blur * scale),
                                spread_radius: px(0.),
                                inset: false,
                            },
                        );
                    }
                    let ground = color.as_ref().map(Fill::ground);
                    if let Some(rim) = rim
                        && !holds(rim, rect - b.origin)
                    {
                        let line = stroke.map_or(0., |_| stroke_width * scale);
                        let ring = |inset: f32| {
                            let room = (rect - b.origin).inset(px(inset));
                            let corners = rounded(room, f32::from(radius) - inset);
                            let corners =
                                corners.map_or_else(|| corners_of(room), |rim| rim.to_vec());
                            shaped(Outline::Polygon(corners))
                        };
                        let mut lay = |outline, stroke, color| {
                            let shape = Shape {
                                outline,
                                stroke,
                                nonzero: true,
                                color,
                            };
                            pen.shape(b.origin, shape);
                        };
                        if let Some(ground) = ground {
                            lay(ring(line / 2.), None, ground);
                        }
                        if let Some(color) = stroke {
                            lay(ring(line / 2.), Some(marks::stroke(line)), (*color).into());
                        }
                        continue;
                    }
                    let background = ground.unwrap_or(gpui::transparent_black().into());
                    let mut quad = fill(rect, background).corner_radii(radius);
                    if let Some(color) = stroke {
                        quad = quad
                            .border_widths(px(stroke_width * scale))
                            .border_color(*color);
                    }
                    pen.quad(quad);
                }
                Command::Path {
                    d,
                    fill,
                    stroke,
                    stroke_width,
                    round,
                    nonzero,
                } => {
                    let stretch = [sx, sy];
                    let mut draw = |color: &Option<Fill>, stroke| {
                        if let Some(color) = color {
                            let shape = Shape {
                                outline: shaped(Outline::Drawn(d.clone(), stretch)),
                                stroke,
                                nonzero: *nonzero,
                                color: color.ground(),
                            };
                            pen.shape(b.origin, shape);
                        }
                    };
                    let (line_cap, line_join) = if *round {
                        (LineCap::Round, LineJoin::Round)
                    } else {
                        (LineCap::Butt, LineJoin::Miter)
                    };
                    draw(fill, None);
                    if let (Some(color), false, None) = (stroke, *round, rim)
                        && let [
                            Segment::MoveTo { x: ax, y: ay },
                            Segment::LineTo { x: bx, y: by },
                        ] = **d
                    {
                        let ends = [[ax, ay], [bx, by]].map(|[x, y]| p(x as f32, y as f32));
                        pen.lines([ends], stroke_width * scale, color.ground());
                        continue;
                    }
                    draw(
                        stroke,
                        Some(StrokeOptions {
                            line_width: stroke_width * scale,
                            line_cap,
                            line_join,
                            ..Default::default()
                        }),
                    );
                }
                Command::Text {
                    x,
                    y,
                    text,
                    color,
                    size,
                    max_width,
                    bold,
                    digits,
                    code,
                    align,
                } => {
                    let text = text.replace(['\n', '\r'], " ");
                    let mut run = pen.window.text_style().to_run(text.len());
                    if let Some(color) = color {
                        run.color = *color;
                    }
                    if *digits {
                        run.font = fonts::DIGITS.clone();
                    }
                    if *code {
                        run.font = gpui::font(fonts::CODE);
                    }
                    if *bold {
                        run.font.weight = FontWeight::BOLD;
                    }
                    let mut shape = |s: gpui::SharedString| {
                        run.len = s.len();
                        pen.window.text_system().shape_line(
                            s,
                            px(size.unwrap_or(13.) * scale),
                            std::slice::from_ref(&run),
                            None,
                        )
                    };
                    let mut line = shape(text.into());
                    if let Some(limit) = max_width.map(|width| px(width * sx))
                        && line.width > limit
                    {
                        let shown = crate::editor::layout::ellipsize(&line.text, limit, |s| {
                            shape(s.to_owned().into()).width
                        });
                        if shown.is_empty() {
                            continue;
                        }
                        line = shape(shown.into());
                    }
                    let dx = match align {
                        Align::Start => px(0.),
                        Align::Middle => line.width * 0.5,
                        Align::End => line.width,
                    };
                    let at = p(*x, *y) - point(dx, line.ascent);
                    pen.text(line, at, run.color);
                }
            }
        }
    }
}
