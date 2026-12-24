use super::*;
use crate::editor::{
    controls::{Field, FieldPart, Gesture, Target},
    display::Display,
    layout::KeyRows,
    surface::{Align, Anchor, Command, Drag as SurfaceDrag, Drawing, Fill, Press, Primitive},
};
use gpui::{
    AnyElement, App, AvailableSpace, Element, ElementId, FillOptions, FillRule, GlobalElementId,
    InspectorElementId, LayoutId, LineCap, LineJoin, MouseMoveEvent, PathBuilder, PathStyle, Size,
    StrokeOptions, TextAlign,
};
use gpui_component::ActiveTheme;
use std::{cell::RefCell, rc::Rc, sync::Arc, time::Instant};
use svgtypes::SimplePathSegment as Segment;

type Locations = Rc<RefCell<Vec<(LayoutId, Vec<Anchor>)>>>;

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

struct Tree<'a> {
    node: &'a str,
    display: &'a Display,
    scale: f32,
    measuring: Option<Locations>,
    key_rows: Option<&'a KeyRows>,
}

impl Tree<'_> {
    fn root(&self, root: &Primitive, path: &str, cx: &mut Context<Editor>) -> Div {
        let slot = column().size_full().overflow_hidden();
        if let Some(keys) = self.key_rows {
            return slot
                .gap(keys.gap * self.scale)
                .children(keys.beds().map(|bed| {
                    let mut group = div();
                    *group.style() = root.style.project(self.scale);
                    group
                        .w(bed.width * self.scale)
                        .h(bed.height * self.scale)
                        .flex_none()
                        .flex_col()
                        .children(
                            root.children[bed.keys.clone()]
                                .chunks(bed.columns)
                                .enumerate()
                                .map(|(r, parts)| {
                                    row()
                                        .w_full()
                                        .flex_1()
                                        .min_h_0()
                                        .gap(keys.gap * self.scale)
                                        .children(parts.iter().enumerate().map(|(c, key)| {
                                            let i = bed.keys.start + r * bed.columns + c;
                                            self.element(key, false, &format!("{path}.{i}"), cx)
                                        }))
                                }),
                        )
                }));
        }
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
        if let Some(family) = &mut el.style().text.font_family
            && *family == "monospace"
        {
            *family = cx.theme().mono_font_family.clone();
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
        if let Some(text) = &part.text {
            el = if let Some(short) = self.key_rows.and_then(|keys| keys.short_labels.get(text)) {
                el.child(controls::full_label(
                    div().child(short.clone()),
                    format!("key:{path}"),
                    text,
                ))
            } else {
                el.child(text.clone())
            };
        }
        if let Some(source) = &part.source {
            let id = source.id();
            if let Some(number) = self.display.numeric.get(&id) {
                el = el
                    .font_family("monospace")
                    .text_right()
                    .child(number.clone());
            } else {
                let reading = self.display.readouts.get(&id).filter(|s| *s != "null");
                el = el.child(reading.cloned().unwrap_or_else(|| "—".into()));
            }
        }
        if let Some(image) = &part.image {
            el = el.child(super::image(&image.texture).size_full());
        }
        if let Some(canvas) = &part.canvas {
            el = el.child(super::scene(canvas).absolute().inset_0().size_full());
        }
        for (i, child) in part.children.iter().enumerate() {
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
        let bound = part
            .press
            .as_ref()
            .and_then(Press::binding)
            .or(match &part.drag {
                Some(SurfaceDrag::DragX(axis) | SurfaceDrag::DragY(axis)) => {
                    Some(axis.binding.as_str())
                }
                Some(
                    SurfaceDrag::Direction { binding }
                    | SurfaceDrag::Flick { binding }
                    | SurfaceDrag::Scrub { binding, .. },
                ) => Some(binding.as_str()),
                _ => None,
            });
        if bound.is_some_and(|key| self.display.driven.contains_key(key)) {
            return el
                .cursor(CursorStyle::OperationNotAllowed)
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .into_any_element();
        }
        if let Some(style) = &part.hover {
            let style = style.project(scale);
            el = el.hover(move |_| style);
        }
        for (button, action) in [
            (MouseButton::Left, &part.press),
            (MouseButton::Right, &part.right_press),
        ] {
            if let Some(Press::Action { name, data }) = action {
                el = controls::draggable(
                    el,
                    Gesture::Action {
                        target: Target::new(self.node, name),
                        data: data.clone(),
                        press: Some(button),
                        grip: Default::default(),
                    },
                    cx,
                );
            }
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
            el = controls::claimed(el, cx).on_mouse_down(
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
                    if let Press::File { title, filters, .. } = &action {
                        this.choose_file(target.clone(), title, filters, window, cx);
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
                        Press::Increment { .. } => {
                            old.as_i64().unwrap_or_default().saturating_add(1).into()
                        }
                        Press::File { .. } | Press::Action { .. } => unreachable!(),
                    };
                    this.worker.set_field(&target.node, &target.key, next);
                    cx.notify();
                }),
            );
        }
        if let Some(drag) = &part.drag {
            let gesture = match drag {
                SurfaceDrag::Flick { binding } => Gesture::Flick {
                    target: Target::new(self.node, binding),
                    state: Default::default(),
                },
                SurfaceDrag::Direction { binding } => {
                    Gesture::Direction(Target::new(self.node, binding))
                }
                SurfaceDrag::Action { name, data } => Gesture::Action {
                    target: Target::new(self.node, name),
                    data: data.clone(),
                    press: None,
                    grip: Default::default(),
                },
                SurfaceDrag::Scrub {
                    binding,
                    min,
                    max,
                    step,
                } => Gesture::Rotary {
                    field: Field {
                        target: Target::new(self.node, binding),
                        path: String::new(),
                        part: FieldPart::Scalar,
                        min: *min,
                        max: *max,
                        profile: None,
                        increment: Some(*step),
                        inline_entry: false,
                        integer: false,
                        precise: false,
                    },
                    start: Pos::default(),
                    initial: 0.,
                },
                SurfaceDrag::DragX(axis) | SurfaceDrag::DragY(axis) => Gesture::Axis {
                    field: Field {
                        target: Target::new(self.node, &axis.binding),
                        path: String::new(),
                        part: FieldPart::Scalar,
                        min: Some(axis.min),
                        max: Some(axis.max),
                        profile: None,
                        increment: axis.step,
                        inline_entry: false,
                        integer: false,
                        precise: false,
                    },
                    vertical: matches!(drag, SurfaceDrag::DragY(_)),
                    reverse: axis.reverse,
                },
            };
            el = controls::draggable(el, gesture, cx);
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

pub(super) fn content(
    node: &str,
    display: &Display,
    root: &Primitive,
    key_rows: Option<&KeyRows>,
    path: &str,
    scale: f32,
    cx: &mut Context<Editor>,
) -> Div {
    Tree {
        node,
        display,
        scale,
        measuring: None,
        key_rows,
    }
    .root(root, path, cx)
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
        key_rows: None,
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
        for (id, layout) in &mut self.layouts {
            if let Some(display) = self.worker.previews.displays.get(id) {
                changed |= layout
                    .resolve_nested(&self.worker.snapshot.interfaces[id], |root, size| {
                        measure(root, size, display, window, cx)
                    });
            }
        }
        let mut resized = false;
        for (id, layout) in &mut self.library_layouts {
            let node = &self.worker.library[id];
            resized |= layout.resolve_nested(&node.interface, |root, size| {
                measure(root, size, &node.display, window, cx)
            });
        }
        if resized {
            self.meet_faces();
            self.tray.restale();
        }
        if changed {
            self.crowded = true;
            self.update_hover();
        }
    }
}

#[derive(Clone)]
pub(super) struct Shape {
    outline: Arc<[Segment]>,
    stretch: [f32; 2],
    stroke: Option<StrokeOptions>,
    nonzero: bool,
    pub color: gpui::Hsla,
}

impl Shape {
    pub fn paint(&self, origin: Pos, scale: f32, window: &mut Window) {
        let [sx, sy] = self.stretch.map(|v| v * scale);
        let p = |x: f64, y: f64| origin + pos(x as f32 * sx, y as f32 * sy);
        let style = match self.stroke {
            Some(stroke) => PathStyle::Stroke(StrokeOptions {
                line_width: stroke.line_width * scale,
                ..stroke
            }),
            None if self.nonzero => PathStyle::Fill(FillOptions {
                fill_rule: FillRule::NonZero,
            }),
            None => PathStyle::Fill(FillOptions::default()),
        };
        let mut path = PathBuilder::default().with_style(style);
        for part in &*self.outline {
            match *part {
                Segment::MoveTo { x, y } => path.move_to(p(x, y)),
                Segment::LineTo { x, y } => path.line_to(p(x, y)),
                Segment::CurveTo {
                    x1,
                    y1,
                    x2,
                    y2,
                    x,
                    y,
                } => path.cubic_bezier_to(p(x, y), p(x1, y1), p(x2, y2)),
                Segment::Quadratic { x1, y1, x, y } => path.curve_to(p(x, y), p(x1, y1)),
                Segment::ClosePath => path.close(),
            }
        }
        if let Ok(path) = path.build() {
            window.paint_path(path, self.color);
        }
    }
}

pub(super) trait Pen {
    fn window(&mut self) -> &mut Window;
    fn shadow(&mut self, bounds: Bounds<Pixels>, radius: Pixels, shadow: gpui::BoxShadow);
    fn quad(&mut self, quad: gpui::PaintQuad);
    fn shape(&mut self, bounds: Bounds<Pixels>, shape: Shape);
    fn line(&mut self, line: gpui::ShapedLine, at: Pos, color: gpui::Hsla);
}

struct Paint<'a> {
    window: &'a mut Window,
    cx: &'a mut App,
}

impl Pen for Paint<'_> {
    fn window(&mut self) -> &mut Window {
        self.window
    }

    fn shadow(&mut self, bounds: Bounds<Pixels>, radius: Pixels, shadow: gpui::BoxShadow) {
        self.window
            .paint_drop_shadows(bounds, radius.into(), &[shadow]);
    }

    fn quad(&mut self, quad: gpui::PaintQuad) {
        self.window.paint_quad(quad);
    }

    fn shape(&mut self, bounds: Bounds<Pixels>, shape: Shape) {
        shape.paint(bounds.origin, 1., self.window);
    }

    fn line(&mut self, line: gpui::ShapedLine, at: Pos, _: gpui::Hsla) {
        let height = line.ascent + line.descent;
        let _ = line.paint(at, height, TextAlign::Left, None, self.window, self.cx);
    }
}

impl Drawing {
    pub(super) fn paint(&self, b: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        self.compose(b, &mut Paint { window, cx });
    }

    pub(super) fn compose(&self, b: Bounds<Pixels>, pen: &mut impl Pen) {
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
                                outline: d.clone(),
                                stretch,
                                stroke,
                                nonzero: *nonzero,
                                color,
                            };
                            pen.shape(b, shape);
                        }
                    };
                    let (line_cap, line_join) = if *round {
                        (LineCap::Round, LineJoin::Round)
                    } else {
                        (LineCap::Butt, LineJoin::Miter)
                    };
                    draw(fill, None);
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
                    align,
                } => {
                    let text = text.replace(['\n', '\r'], " ");
                    let mut run = pen.window().text_style().to_run(text.len());
                    if let Some(color) = color {
                        run.color = *color;
                    }
                    if *bold {
                        run.font.weight = FontWeight::BOLD;
                    }
                    let mut shape = |s: gpui::SharedString| {
                        run.len = s.len();
                        pen.window().text_system().shape_line(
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
                    pen.line(line, at, run.color);
                }
            }
        }
    }
}
