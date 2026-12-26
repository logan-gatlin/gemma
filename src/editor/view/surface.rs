use super::{
    marks::{Outline, Pen, Shape},
    *,
};
use crate::editor::{
    controls::{Controls, Field, Frame, Gesture, Input, Target},
    display::{Display, legible},
    placement::Seat,
    pull::{Grip, Slide},
    surface::{Align, Anchor, Command, Drag as SurfaceDrag, Drawing, Fill, Press, Primitive},
    worker::Edit,
};
use gemma::Endpoint;
use gpui::{
    AnyElement, App, AvailableSpace, Element, ElementId, GlobalElementId, InspectorElementId,
    LayoutId, LineCap, LineJoin, MouseMoveEvent, Size, StrokeOptions,
};
use serde_json::Value;
use std::{cell::RefCell, rc::Rc, time::Instant};
use svgtypes::SimplePathSegment as Segment;

pub(super) type Locations = Rc<RefCell<Vec<(LayoutId, Vec<Anchor>)>>>;

struct Measure {
    child: AnyElement,
    locations: Locations,
    anchors: Vec<Anchor>,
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
            .push((id, std::mem::take(&mut self.anchors)));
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
    pub measuring: Option<Locations>,
    pub armed: bool,
    pub controls: Option<&'a Controls>,
    pub sent: Option<&'a super::cards::Sent>,
    pub sign: Option<super::radio::Sign>,
    pub frame: Frame,
}

impl Tree<'_> {
    pub fn root(&self, root: &Primitive, path: &str, cx: &mut Context<Editor>) -> Div {
        let slot = column().size_full().relative().overflow_hidden();
        let frame = (!printing()).then(|| {
            let frame = self.frame.clone();
            let place = canvas(move |bounds, _, _| frame.set(bounds), |_, (), _, _| {});
            place.absolute().inset_0()
        });
        let slot = slot.children(frame);
        slot.child(self.element(root, true, path, cx))
    }

    fn element(
        &self,
        part: &Primitive,
        root: bool,
        path: &str,
        cx: &mut Context<Editor>,
    ) -> AnyElement {
        let scale = self.scale;
        let mut el = div();
        *el.style() = part.style.project(scale);
        let armed = part.armed.as_ref().filter(|_| self.armed);
        let sent = part.sent.as_ref().filter(|part| {
            let control = part.control(self.node);
            self.sent.is_some_and(|sent| sent.contains_key(control))
        });
        for style in armed.into_iter().chain(sent.map(|sent| &sent.style)) {
            gpui::Refineable::refine(el.style(), &style.project(scale));
        }
        if let Some(family) = &mut el.style().text.font_family
            && *family == "monospace"
        {
            *family = fonts::CODE.into();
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
            el = el.child(super::image(&image.texture).size_full());
        }
        if let Some(Press::Channel { .. }) = &part.press {
            el = el.children(self.sign.as_ref().map(|sign| sign.draw(scale)));
        }
        if let Some(canvas) = &part.canvas {
            el = el.child(super::scene(canvas).absolute().inset_0().size_full());
        }
        let edit = part.edit.as_ref().map(|edit| {
            let field = Input::Field(Field::placed(self.node, edit));
            let written = self.controls.and_then(|all| all.written(&field));
            (field, edit, written)
        });
        if let Some((.., Some(written))) = &edit {
            let shown = part.text.as_deref().unwrap_or_default();
            el = Editor::typed(el, *written, shown, scale, cx);
        } else if let Some(text) = &part.text {
            el = if edit.is_some() {
                el.child(legible(text).0)
            } else {
                el.child(text.clone())
            };
        }
        let stated = matches!(edit, Some((.., Some((entry, _)))) if entry.states_unit());
        for (i, child) in part.children.iter().enumerate().filter(|_| !stated) {
            el = el.child(self.element(child, false, &format!("{path}.{i}"), cx));
        }
        if let Some(locations) = &self.measuring {
            return if part.anchors.is_empty() {
                el.into_any_element()
            } else {
                Measure {
                    child: el.into_any_element(),
                    locations: locations.clone(),
                    anchors: part.anchors.clone(),
                }
                .into_any_element()
            };
        }
        if super::print::printing() {
            return el.into_any_element();
        }
        let bound = part
            .press
            .as_ref()
            .and_then(Press::binding)
            .or(match &part.drag {
                Some(
                    SurfaceDrag::Slide { binding, .. }
                    | SurfaceDrag::Scrub { binding, .. }
                    | SurfaceDrag::Flick { binding },
                ) => Some(binding.as_str()),
                _ => None,
            })
            .or(part.edit.as_ref().map(|edit| edit.binding.as_str()));
        if part.locked || bound.is_some_and(|key| self.display.driven.contains_key(key)) {
            return controls::locked(el).into_any_element();
        }
        if let Some(style) = &part.hover {
            let style = style.project(scale);
            el = el.hover(move |_| style);
        }
        for (button, action) in [
            (MouseButton::Left, &part.press),
            (MouseButton::Right, &part.right_press),
        ] {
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
                    cx,
                );
            }
        }
        if let Some(Press::Open { name }) = &part.press {
            let target = Target::new(self.node, name);
            let place = Rc::new(std::cell::Cell::new(Bounds::default()));
            let (swatch, near) = (place.clone(), target.clone());
            el = el
                .child(
                    div()
                        .id(gpui::SharedString::from(format!("{} {name}", self.node)))
                        .absolute()
                        .inset_0()
                        .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                            this.near_popup(&near, *over, cx);
                        })),
                )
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
        if let Some(Press::Remove { input }) = &part.press {
            let row = Endpoint {
                node: self.node.to_owned(),
                port: input.clone(),
            };
            el = el.on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    window.prevent_default();
                    this.commit_entry();
                    this.worker.queue(Edit::RemoveInput(row.clone()));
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
                    let Some(old) = spec.config.get(&target.key) else {
                        return;
                    };
                    if let Press::File { filters, .. } = &action {
                        this.choose_file(target.clone(), filters, window, cx);
                        return;
                    }
                    if let Press::Folder { .. } = &action {
                        this.choose_folder(target.clone(), window, cx);
                        return;
                    }
                    if let Press::Target { endings, .. } = &action {
                        this.choose_target(target.clone(), endings, window, cx);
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
                    if let Press::Device { of, .. } = &action {
                        this.choose_device(target.clone(), *of, window, cx);
                        return;
                    }
                    let next = match &action {
                        Press::Set { value, .. } => {
                            this.controls.sliding = Some((target.clone(), Instant::now()));
                            value.clone()
                        }
                        Press::Flip { .. } => (!old.as_bool().unwrap_or_default()).into(),
                        Press::Hold { .. } => {
                            this.controls.pressed = Some(target.clone());
                            true.into()
                        }
                        Press::Window { monitor, .. } => {
                            this.worker.windows.press(&target.node, monitor);
                            monitor.clone().into()
                        }
                        Press::File { .. }
                        | Press::Folder { .. }
                        | Press::Target { .. }
                        | Press::Remove { .. }
                        | Press::Device { .. }
                        | Press::Channel { .. }
                        | Press::Learn { .. }
                        | Press::Open { .. }
                        | Press::Action { .. } => {
                            unreachable!()
                        }
                    };
                    this.worker.set_field(&target.node, &target.key, next);
                    cx.notify();
                }),
            );
        }
        if let Some(drag) = &part.drag {
            let field = |binding: &str, path: &str, rules: &Value| {
                let target = Target::new(self.node, binding);
                Field::new(target, path.into(), Some(rules.clone()))
            };
            let gesture = match drag {
                SurfaceDrag::Flick { binding } => Gesture::Flick {
                    target: Target::new(self.node, binding),
                    flick: Default::default(),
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
            el = controls::draggable(el, gesture, cx);
        }
        let hand = match (&part.drag, &part.press) {
            (Some(_), _) => Some(CursorStyle::OpenHand),
            (_, Some(_)) => Some(CursorStyle::PointingHand),
            _ => None,
        };
        if let Some(cursor) = hand {
            el.style().mouse_cursor.get_or_insert(cursor);
        }
        if let Some((Input::Field(field), edit, None | Some((_, false)))) = edit {
            let cursor = match field.rules {
                Some(_) => CursorStyle::ResizeLeftRight,
                None => CursorStyle::IBeam,
            };
            el.style().mouse_cursor.get_or_insert(cursor);
            el = Editor::editable(el, field, edit.text.clone(), cx);
        }
        if let Some(style) = &part.active {
            let style = style.project(scale);
            if let (Some(Press::Hold { binding }), Some(controls)) = (&part.press, self.controls)
                && controls.holds(self.node, binding)
            {
                gpui::Refineable::refine(el.style(), &style);
            }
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

fn measure(
    root: &Primitive,
    size: Size<Pixels>,
    display: &Display,
    window: &mut Window,
    cx: &mut Context<Editor>,
) -> Vec<(Anchor, f32)> {
    let locations = Locations::default();
    let tree = Tree {
        node: "",
        display,
        scale: 1.,
        measuring: Some(locations.clone()),
        armed: false,
        sent: None,
        sign: None,
        frame: Frame::default(),
        controls: None,
    };
    let mut element = tree
        .root(root, "", cx)
        .text_size(px(13.))
        .into_any_element();
    let id = element.request_layout(window, cx);
    window.compute_layout(id, size.map(AvailableSpace::Definite), cx);
    let top = window.layout_bounds(id).top();
    let mut out = vec![];
    for (id, anchors) in locations.take() {
        let rect = window.layout_bounds(id);
        for anchor in anchors {
            let y = rect.top() - top + rect.size.height * anchor.at.unwrap_or(0.5);
            out.push((anchor, f32::from(y)));
        }
    }
    out
}

impl Editor {
    pub(super) fn resolve_layout(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.measure_layout) {
            return;
        }
        let mut changed = false;
        for (id, layout) in self.layouts.iter_mut() {
            if let Some(display) = self.worker.previews.displays.get(id) {
                let interface = &self.worker.snapshot.interfaces[id];
                let before = layout.bounds;
                if layout.resolve_nested(interface, |root, size| {
                    measure(root, size, display, window, cx)
                }) {
                    self.canvas.owe([id.clone()]);
                    let seat = self.crowd.entry(id.clone());
                    seat.or_insert(Seat::Grown(before));
                    changed = true;
                }
            }
        }
        let mut resized = false;
        for (id, layout) in &mut self.library_layouts {
            let node = &self.worker.library[id];
            resized |= layout.resolve_nested(&node.interface, |root, size| {
                measure(root, size, &node.display, window, cx)
            });
        }
        for cast in self.stash.casts() {
            resized |= cast.measure(|display, layout, interface| {
                layout.resolve_nested(interface, |root, size| {
                    measure(root, size, display, window, cx)
                })
            });
        }
        if resized {
            self.meet_faces();
            self.showroom.restale();
        }
        if changed {
            self.update_hover();
        }
    }
}

impl Drawing {
    pub(super) fn draw(&self, b: Bounds<Pixels>, pen: &mut Pen) {
        let sx = f32::from(b.size.width) / self.width;
        let sy = f32::from(b.size.height) / self.height;
        let scale = sx.min(sy);
        if scale <= 0. {
            return;
        }
        let p = |x: f32, y: f32| b.origin + pos(x * sx, y * sy);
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
                    let background: gpui::Background = match color {
                        None => gpui::transparent_black().into(),
                        Some(Fill::Solid(c)) => (*c).into(),
                        Some(Fill::Linear { from, to, angle }) => linear_gradient(
                            *angle,
                            linear_color_stop(*from, 0.),
                            linear_color_stop(*to, 1.),
                        ),
                    };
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
                    let mut draw = |color: &Option<gpui::Hsla>, stroke| {
                        if let Some(color) = *color {
                            let shape = Shape {
                                outline: Outline::Drawn(d.clone(), stretch),
                                stroke,
                                nonzero: *nonzero,
                                color: color.into(),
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
                    if let (Some(color), false) = (*stroke, *round)
                        && let [
                            Segment::MoveTo { x: ax, y: ay },
                            Segment::LineTo { x: bx, y: by },
                        ] = **d
                    {
                        let ends = [[ax, ay], [bx, by]].map(|[x, y]| p(x as f32, y as f32));
                        pen.lines([ends], stroke_width * scale, color);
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
