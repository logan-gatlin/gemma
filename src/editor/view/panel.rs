use super::{
    cards::{Slot, place, whole},
    marks::{Outline, Shape, stroke},
    menu::{Choice, Item},
    wall::Scroll,
    *,
};
use crate::editor::{
    Drag,
    controls::{Entry, Input, Target},
    display::{self, Face as Alone, Widget},
    fit::{Fit, HEAD, HEADING, LEAST_SMALL, NAME, NAME_HIGH, NAME_TOP, columns, room},
    layout::{self, CardLayout, WidgetLayout},
    motion::{self, Slide},
    names::{Name, told_apart},
    panel::{Cell, Control, Landing, Panel, Stroke, UNIT, Zone},
    surface::Primitive,
};
use gpui::{Hsla, LineCap, LineJoin, StrokeOptions, WeakEntity};
use serde_json::json;
use std::{
    collections::{BTreeMap, hash_map::DefaultHasher},
    hash::{Hash, Hasher},
    sync::Arc,
};
use svgtypes::SimplePathSegment as Segment;

const FADE: u64 = 120;
const WAIT: Duration = Duration::from_millis(150);
const LARGEST: f32 = 1.3;
const EDGE: f32 = 24.;
const SLIM: f32 = 10.;
const SMALL: f32 = 900.;
const LEAST: f32 = 0.5;
const AMPLE: f32 = 1.1;
const STILL: Duration = Duration::from_millis(60);
const HALF: f32 = 130.;
const STRIP_PAD: f32 = 7.;
const FULL: &str = "No room left";
const LANDING: u32 = 0x6f777a;

struct Coming {
    target: Target,
    wide: u16,
    name: Option<String>,
}

#[derive(Default)]
struct Names {
    from: u64,
    names: HashMap<Target, String>,
}

struct Flow {
    columns: u16,
    tall: Vec<u16>,
    source: Panel,
    panel: Panel,
}

struct Hold {
    corner: Pos,
    view: gpui::Size<Pixels>,
    scale: f32,
}

#[derive(Clone, Copy)]
pub(in crate::editor) struct Tow {
    at: Pixels,
    since: Instant,
    speed: f32,
}

pub(in crate::editor) struct PanelView {
    up: bool,
    since: Instant,
    open: Slide,
    corner: Pos,
    scale: f32,
    hold: Option<Hold>,
    seen: f32,
    case: Option<Slot<Case>>,
    pieces: HashMap<Target, Slot<Piece>>,
    coming: Vec<Coming>,
    names: Names,
    lifted: Option<Target>,
    offset: Pos,
    pressed: bool,
    changed: bool,
    flow: Option<Flow>,
    draft: Option<Panel>,
    scroll: Scroll,
    most: f32,
    head: f32,
}

impl PanelView {
    pub fn put_up(&mut self) {
        self.up = true;
        self.since = Instant::now();
    }

    pub fn below(&mut self, head: f32) {
        self.head = head;
    }

    pub(in crate::editor) fn carries(&self) -> bool {
        self.lifted.is_some()
    }

    pub(in crate::editor) fn let_go(&mut self, tow: &Tow) {
        if tow.since.elapsed() < STILL {
            self.scroll.glide(tow.speed, self.most);
        }
    }
}

pub(in crate::editor) enum Spot {
    Ground,
    Piece(Target),
    Title(Target),
}

impl Default for PanelView {
    fn default() -> Self {
        Self {
            up: false,
            since: Instant::now(),
            open: Slide::rest(0.),
            corner: Pos::default(),
            scale: 1.,
            hold: None,
            seen: 0.,
            case: None,
            pieces: HashMap::new(),
            coming: vec![],
            names: Names::default(),
            lifted: None,
            offset: Pos::default(),
            pressed: false,
            changed: false,
            flow: None,
            draft: None,
            scroll: Scroll::new(),
            most: 0.,
            head: BAR,
        }
    }
}

struct Frame {
    across: f32,
    down: f32,
    edge: f32,
    least: f32,
}

pub(super) fn window(panel: &Panel, head: f32) -> gpui::Size<Pixels> {
    let [width, height] = panel.size();
    let edge = if width + 2. * SLIM < SMALL {
        SLIM
    } else {
        EDGE
    };
    size(px(width + 2. * edge), px(height + 2. * edge + head))
}

impl Frame {
    fn of(view: gpui::Size<Pixels>, head: f32) -> Self {
        let (edge, least) = if view.width < px(SMALL) {
            (SLIM, LEAST_SMALL)
        } else {
            (EDGE, LEAST)
        };
        let [across, down] = [view.width, view.height - px(head)].map(|v| f32::from(v) - 2. * edge);
        Self {
            across,
            down,
            edge,
            least,
        }
    }

    fn fits(&self, [width, height]: [f32; 2]) -> f32 {
        (self.across / width).min(self.down / height)
    }

    fn scale(&self, panel: &Panel) -> f32 {
        let sizes = Panel::sizes().map(|size| self.fits(size));
        let ample = sizes.filter(|scale| *scale >= AMPLE);
        let most = ample.fold(LARGEST, f32::min);
        self.fits(panel.size()).min(most)
    }
}

fn area(cell: Cell) -> Bounds<Pixels> {
    let ([x, y], [width, height]) = (cell.spot(), cell.extent());
    Bounds::new(pos(x, y), size(px(width), px(height)))
}

#[derive(Clone, PartialEq)]
struct Title {
    cell: Cell,
    name: String,
}

impl Title {
    fn draw(&self, scale: f32) -> Div {
        let title = instruments::title(&self.name, scale);
        let place = place(row(), scaled(area(self.cell), scale));
        place.child(title.text_size(px(HEADING * scale)))
    }
}

#[derive(Clone, PartialEq)]
struct Scene {
    ground: (Pos, f32, bool),
    corner: Pos,
    scale: f32,
    titles: Vec<Title>,
}

struct Case {
    scene: Scene,
    panel: Panel,
}

fn cut(lines: &[Stroke]) -> Vec<Segment> {
    let point = |[x, y]: [f32; 2]| (f64::from(x), f64::from(y));
    let mut path = vec![];
    for line in lines {
        let (start, bend, end) = match *line {
            Stroke::Line(from, to) => (from, None, to),
            Stroke::Bend(from, bend, to) => (from, Some(bend), to),
        };
        let (x, y) = point(start);
        path.push(Segment::MoveTo { x, y });
        let (x, y) = point(end);
        path.push(match bend.map(point) {
            Some((x1, y1)) => Segment::Quadratic { x1, y1, x, y },
            None => Segment::LineTo { x, y },
        });
    }
    path
}

fn dial() -> Vec<Segment> {
    const ROUND: f64 = 44.;
    const TICKS: [f64; 2] = [52., 59.];
    let at = |turn: f64, far: f64| (far * turn.sin(), -far * turn.cos());
    let (x, y) = at(0., ROUND);
    let mut path = vec![Segment::MoveTo { x, y }];
    let pull = ROUND * (std::f64::consts::PI / 8.).tan() * 4. / 3.;
    for quarter in 0..4 {
        let turn = f64::from(quarter) * std::f64::consts::FRAC_PI_2;
        let next = turn + std::f64::consts::FRAC_PI_2;
        let ([sin, cos], [sine, cosine]) = ([turn.sin(), turn.cos()], [next.sin(), next.cos()]);
        let ((x1, y1), (x, y)) = (at(turn, ROUND), at(next, ROUND));
        path.push(Segment::CurveTo {
            x1: x1 + pull * cos,
            y1: y1 + pull * sin,
            x2: x - pull * cosine,
            y2: y - pull * sine,
            x,
            y,
        });
    }
    for tick in -5..=5 {
        let turn = f64::from(tick) * 0.15 * std::f64::consts::PI;
        let [(x, y), (far, high)] = TICKS.map(|tall| at(turn, tall));
        path.push(Segment::MoveTo { x, y });
        path.push(Segment::LineTo { x: far, y: high });
    }
    path
}

fn engrave(path: &Arc<[Segment]>, at: Pos, scale: f32, pen: &mut Pen) {
    for (depth, color) in [(scale, 0xffffffcf), (0., 0x999f9fff)] {
        let shape = Shape {
            outline: Outline::Drawn(path.clone(), [scale, scale]),
            stroke: Some(stroke(1.5 * scale)),
            nonzero: false,
            color: rgba(color).into(),
        };
        pen.shape(at + pos(depth, depth), shape);
    }
}

fn invitation(middle: Pos, scale: f32) -> Div {
    const AROUND: f32 = 76.;
    const MOUSE: f32 = 44.;
    let dial: Arc<[Segment]> = dial().into();
    let sign = drawing(scale, move |bounds, scale, pen| {
        engrave(&dial, bounds.center(), scale, pen);
        corners(bounds, scale, pen);
    });
    let far = pos(AROUND, AROUND) * scale;
    let bounds = Bounds::from_corners(middle - far, middle + far);
    place(row(), bounds)
        .justify_center()
        .child(sign.absolute().size_full())
        .child(symbol("mouse.svg", px(MOUSE * scale), instruments::INK))
}

impl Render for Case {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let Scene {
            ground: (pan, zoom, inside),
            corner,
            scale,
            ref titles,
        } = self.scene;
        let lines: Arc<[Segment]> = cut(&self.panel.lines()).into();
        let engraved = drawing(scale, move |bounds, scale, pen| {
            engrave(&lines, bounds.origin, scale, pen);
        });
        let [width, height] = self.panel.size().map(|v| px(v * scale));
        let bounds = Bounds::new(corner, size(width, height));
        let empty = self.panel.zones.is_empty();
        let case = place(instruments::chassis(scale), bounds);
        let case = case
            .child(engraved.absolute().size_full())
            .children(empty.then(|| invitation(point(width, height) * 0.5, scale)))
            .children(titles.iter().map(|title| title.draw(scale)));
        div()
            .size_full()
            .child(paper::sheet(pan, zoom, inside))
            .child(case)
    }
}

struct Piece {
    editor: WeakEntity<Editor>,
    target: Target,
    cell: Cell,
    scale: f32,
    name: String,
    sight: Option<[u32; 2]>,
    low: bool,
}

impl Render for Piece {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let editor = self.editor.clone();
        let (piece, sight, low) = editor
            .update(cx, |editor, cx| editor.piece(self, window, cx))
            .unwrap_or_default();
        (self.sight, self.low) = (sight, low);
        div().size_full().children(piece)
    }
}

fn sight(widget: &Widget, scale: f32) -> Option<[u32; 2]> {
    const MOST: f32 = 2048.;
    let mut sight = None;
    widget.visit_surfaces(&mut |part| {
        if let Some(image) = &part.image {
            let [width, height] = sight.unwrap_or_default();
            let shown = |side: u32| (side as f32 * scale).ceil().min(MOST) as u32;
            sight = Some([
                shown(image.width).max(width),
                shown(image.height).max(height),
            ]);
        }
    });
    sight
}

fn part_bounds(card: &CardLayout, part: &display::Control) -> Option<Bounds<Pixels>> {
    if let Some(bounds) = card.parts.get(&part.key) {
        return Some(*bounds);
    }
    let (widgets, path) = (&card.widgets, &part.path);
    let (first, rest) = path.split_first()?;
    let mut part = widgets.get(*first)?;
    let mut corner = part.bounds.origin;
    for at in rest {
        part = part.children.get(*at)?;
        corner += part.bounds.origin;
    }
    Some(Bounds::new(corner, part.bounds.size))
}

fn part_of<'a>(widgets: &'a [Widget], path: &[usize]) -> Option<&'a Widget> {
    let (first, rest) = path.split_first()?;
    let widget = widgets.get(*first)?.content();
    if rest.is_empty() {
        return Some(widget);
    }
    match widget {
        Widget::Row { children, .. } | Widget::Column { children, .. } => part_of(children, rest),
        _ => None,
    }
}

fn corners(bounds: Bounds<Pixels>, scale: f32, pen: &mut Pen) {
    const LONG: f32 = 10.;
    const ROUND: f32 = 4.;
    let [from, to] = [bounds.origin, bounds.bottom_right()];
    for (at, way) in [(from, scale), (to, -scale)] {
        let mut path = gpui::point(0., 0.);
        let mut to = |x: f32, y: f32| {
            path = gpui::point(f64::from(x * way), f64::from(y * way));
            (path.x, path.y)
        };
        let (x, y) = to(0., LONG);
        let start = Segment::MoveTo { x, y };
        let (x, y) = to(0., ROUND);
        let down = Segment::LineTo { x, y };
        let (x, y) = to(ROUND, 0.);
        let bend = Segment::Quadratic {
            x1: 0.,
            y1: 0.,
            x,
            y,
        };
        let (x, y) = to(LONG, 0.);
        let line: Arc<[Segment]> = [start, down, bend, Segment::LineTo { x, y }].into();
        for (width, color) in [(3.6, instruments::IVORY), (2., instruments::INK)] {
            let shape = Shape {
                outline: Outline::Drawn(line.clone(), [1., 1.]),
                stroke: Some(StrokeOptions {
                    line_width: width * scale,
                    line_cap: LineCap::Square,
                    line_join: LineJoin::Round,
                    ..Default::default()
                }),
                nonzero: false,
                color: Hsla::from(rgb(color)).into(),
            };
            pen.shape(at, shape);
        }
    }
}

impl Editor {
    pub(in crate::editor) fn panel_up(&self) -> bool {
        self.panel_view.up
    }

    #[cfg(target_os = "linux")]
    pub(in crate::editor) fn panel_takes(&self, at: Pos) -> bool {
        let PanelView {
            up, lifted, head, ..
        } = &self.panel_view;
        *up && lifted.is_none() && f32::from(at.y) >= *head
    }

    pub(in crate::editor) fn turn_panel(&mut self, cx: &mut Context<Self>) {
        self.drop_all();
        self.all_let_go(cx);
        self.end_drag();
        self.commit_entry();
        self.panel_view.lifted = None;
        self.panel_view.up = !self.panel_view.up;
        self.panel_view.since = Instant::now();
        self.update_hover();
        cx.notify();
    }

    pub(super) fn leave_panel(&mut self) {
        if std::mem::take(&mut self.panel_view.up) {
            self.panel_view.since = Instant::now();
            self.update_hover();
        }
    }

    pub(super) fn press_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.opening() {
            return;
        }
        let bar = self.file_bar.read(cx);
        if bar.filing() {
            self.file_bar
                .update(cx, |bar, cx| bar.shut_browser(window, cx));
        }
        if self.picker.is_some() {
            self.leave_picker();
            self.focus.focus(window, cx);
        }
        self.turn_panel(cx);
    }

    fn name_controls(&mut self) {
        let controls = self.panel.controls();
        let controls = controls.map(
            |Control {
                 node, key, name, ..
             }| (node, key, name),
        );
        let coming = self.panel_view.coming.iter();
        let coming = coming.map(|Coming { target, name, .. }| (&target.node, &target.key, name));
        let all: Vec<_> = controls.chain(coming).collect();
        let mut from = DefaultHasher::new();
        self.worker.snapshot.edits().hash(&mut from);
        for (node, key, name) in &all {
            let display = self.worker.previews.displays.get(*node);
            let part = display.and_then(|display| display.control(key));
            (
                node,
                key,
                name,
                part.map(|part| (&part.name, part.sets.is_empty())),
            )
                .hash(&mut from);
        }
        let from = from.finish();
        if self.panel_view.names.from == from {
            return;
        }
        let targets = all.iter().map(|(node, key, _)| Target::new(node, key));
        let targets: Vec<_> = targets.collect();
        let names = all.iter().zip(&targets).map(|((.., name), target)| {
            name.as_ref().map_or_else(
                || self.worker.control_name(target),
                |name| Name {
                    text: name.clone(),
                    thing: None,
                },
            )
        });
        let names = told_apart(names.collect());
        let names = targets.into_iter().zip(names).collect();
        self.panel_view.names = Names { from, names };
    }

    pub(super) fn panel_name(&self, target: &Target) -> &str {
        let name = self.panel_view.names.names.get(target);
        name.map_or("", String::as_str)
    }

    pub(super) fn ask_faces(&mut self, shown: bool) -> Vec<String> {
        let mut asks = BTreeMap::<&str, Vec<_>>::new();
        let mut ask = |node, key, wide| {
            let asked = json!({"key": key, "room": room(wide)});
            asks.entry(node).or_default().push(asked);
        };
        for control in self.panel.controls().filter(|_| shown) {
            ask(&control.node, &control.key, control.cell.w);
        }
        for Coming { target, wide, .. } in &self.panel_view.coming {
            ask(&target.node, &target.key, *wide);
        }
        let nodes = asks.keys().map(|node| (*node).to_owned()).collect();
        let parts = asks.into_iter();
        let mut asks: serde_json::Map<_, _> = parts
            .map(|(node, parts)| (node.to_owned(), json!({ "parts": parts })))
            .collect();
        for (node, card) in self.layouts.iter() {
            if card.own
                && let Some(spec) = self.worker.snapshot.interfaces.get(node)
                && !spec.gone.is_empty()
            {
                asks.entry(node.clone()).or_insert_with(|| json!({}))["gone"] = json!(spec.gone);
            }
            if !card.places.is_empty() {
                asks.entry(node.clone()).or_insert_with(|| json!({}))["places"] =
                    json!(card.places);
            }
        }
        let asks = if asks.is_empty() {
            serde_json::Value::Null
        } else {
            asks.into()
        };
        if *self.worker.faces != asks {
            self.worker.faces = Arc::new(asks);
        }
        nodes
    }

    fn panel_ready(&self) -> bool {
        self.panel.controls().all(|control| {
            let display = self.worker.previews.displays.get(&control.node);
            display.is_some_and(|display| {
                display.error.is_some()
                    || display.control(&control.key).is_none()
                    || display.face(&control.key, room(control.cell.w)).is_some()
            })
        })
    }

    pub(super) fn advance_panel(
        &mut self,
        now: Instant,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> f32 {
        self.seat_coming(cx);
        self.raise_low(cx);
        self.name_controls();
        let ready = self.panel_ready();
        let PanelView {
            up, since, open, ..
        } = &mut self.panel_view;
        let shown = f32::from(u8::from(*up));
        if !*up || ready || now.saturating_duration_since(*since) >= WAIT {
            open.go(shown, motion::span(FADE), now);
        }
        let shown = if open.moving(now) || open.end() != shown {
            cx.on_next_frame(window, |this, _, cx| this.redraw(cx));
            open.at(now)
        } else {
            shown
        };
        let rooms = (shown >= 1.).then(|| {
            let pieces = self.panel_view.pieces.iter();
            let mut rooms = BTreeMap::<String, [u32; 2]>::new();
            for (target, slot) in pieces {
                if let Some([width, height]) = slot.view.read(cx).sight {
                    let room = rooms.entry(target.node.clone()).or_default();
                    *room = [room[0].max(width), room[1].max(height)];
                }
            }
            rooms
        });
        if self.worker.rooms.as_deref() != rooms.as_ref() {
            self.worker.rooms = rooms.map(Arc::new);
        }
        if std::mem::take(&mut self.panel_view.changed) {
            self.save_workspace(cx);
        }
        shown
    }

    pub(super) fn mount(&mut self, target: Target, cx: &mut Context<Self>) {
        if self.panel.has(&target.node, &target.key) {
            return;
        }
        self.commit_entry();
        let part = self.part_of(&target);
        let half = part.is_some_and(|part| part.size.width <= px(HALF));
        let wide = if half { 1 } else { 2 };
        let name = self.door_to(&target.node, &target.key);
        let name = name.map(str::to_owned);
        self.panel_view.coming.push(Coming { target, wide, name });
        cx.notify();
    }

    pub(super) fn unmount(&mut self, target: &Target, cx: &mut Context<Self>) {
        self.commit_entry();
        self.record_step("off panel");
        self.panel.take(&target.node, &target.key);
        self.canvas.owe([target.node.clone()]);
        self.save_workspace(cx);
        cx.notify();
    }

    fn change_panel(
        &mut self,
        step: &'static str,
        target: &Target,
        change: impl FnOnce(&mut Panel),
        cx: &mut Context<Self>,
    ) {
        self.record_step(step);
        change(&mut self.panel);
        self.canvas.owe([target.node.clone()]);
        self.save_workspace(cx);
        cx.notify();
    }

    pub(super) fn clear_zone(&mut self, target: &Target, cx: &mut Context<Self>) {
        if let Some((zone, _)) = self.panel.find(&target.node, &target.key) {
            let controls = self.panel.zones[zone].controls.iter();
            let nodes: Vec<_> = controls.map(|control| control.node.clone()).collect();
            self.canvas.owe(nodes);
            self.change_panel("off panel", target, |panel| panel.clear(zone), cx);
        }
    }

    pub(super) fn tidy_panel(&mut self, cx: &mut Context<Self>) {
        self.record_step("tidy panel");
        let controls = self.panel.controls();
        let rows = controls.map(|control| self.piece_rows(control, control.cell.w));
        let rows: Vec<_> = rows.collect();
        let controls = self
            .panel
            .zones
            .iter_mut()
            .flat_map(|zone| &mut zone.controls);
        for (control, rows) in controls.zip(rows) {
            control.cell.h = rows.unwrap_or(control.cell.h);
        }
        self.panel.tidy();
        self.panel_view.hold = None;
        self.save_workspace(cx);
        cx.notify();
    }

    pub(super) fn resize_piece(&mut self, target: Target, wide: u16, cx: &mut Context<Self>) {
        let name = None;
        self.panel_view.coming.push(Coming { target, wide, name });
        cx.notify();
    }

    pub(super) fn lift(&mut self, target: Target, cx: &mut Context<Self>) {
        self.panel_view.offset = Pos::default();
        self.panel_view.lifted = Some(target);
        self.panel_view.pressed = false;
        cx.notify();
    }

    pub(in crate::editor) fn lift_at(
        &mut self,
        target: Target,
        press: Pos,
        cx: &mut Context<Self>,
    ) {
        let Some((_, control)) = self.panel.get(&target.node, &target.key) else {
            return;
        };
        let bounds = self.piece_bounds(control.cell);
        let scale = self.panel_view.scale;
        let grip = point(bounds.center().x, bounds.top() + px(UNIT * scale * 0.5));
        self.lift(target, cx);
        self.panel_view.offset = (grip - press) / scale;
        self.panel_view.pressed = true;
    }

    pub(in crate::editor) fn lower(&mut self) -> bool {
        self.panel_view.lifted.take().is_some()
    }

    fn on_panel(&self, at: Pos) -> [f32; 2] {
        let at = (at - self.panel_view.corner) / self.panel_view.scale;
        [at.x, at.y].map(f32::from)
    }

    fn landing(&self, at: Pos) -> Option<Landing> {
        let Target { node, key } = self.panel_view.lifted.as_ref()?;
        let most = self.panel_most();
        let grip = at + self.panel_view.offset * self.panel_view.scale;
        self.panel.landing(node, key, self.on_panel(grip), most)
    }

    fn shown_panel(&self) -> &Panel {
        let entry = self.controls.entry.as_ref();
        let heads = entry.is_some_and(|entry| matches!(entry.target, Input::Heading(_)));
        let draft = self.panel_view.draft.as_ref();
        let draft = draft.filter(|_| heads || self.panel_view.lifted.is_some());
        let flow = self.panel_view.flow.as_ref().map(|flow| &flow.panel);
        flow.or(draft).unwrap_or(&self.panel)
    }

    fn piece_rows(&self, control: &Control, wide: u16) -> Option<u16> {
        let Control {
            node, key, cell, ..
        } = control;
        let display = self.worker.previews.displays.get(node)?;
        let face = display.face(key, room(cell.w))?;
        let layout = self.piece_layout(node, face)?;
        Some(Fit::of(&layout).rows(wide))
    }

    fn piece_layout(&self, node: &str, face: &Alone) -> Option<WidgetLayout> {
        let spec = self.worker.snapshot.interfaces.get(node)?;
        let card = self.layouts.get(node);
        let own = card.and_then(|card| Some(card.parts.get(&face.key)?.size));
        layout::piece(spec, &face.widget, face.room, own)
    }

    fn panel_most(&self) -> [u16; 2] {
        let view = self
            .viewport
            .size()
            .filter(|_| self.panel_view.flow.is_none());
        Panel::most(view.map_or([f32::INFINITY; 2], |view| {
            let frame = Frame::of(view, self.panel_view.head);
            let scale = frame.scale(&self.panel);
            [frame.across, frame.down].map(|v| v / scale)
        }))
    }

    fn lay_panel(&mut self, view: gpui::Size<Pixels>, now: Instant) -> (f32, Pos) {
        let frame = Frame::of(view, self.panel_view.head);
        let Frame {
            across,
            down,
            edge,
            least,
        } = frame;
        if frame.scale(&self.panel) < least {
            let columns = columns(across);
            let wide = self.panel.controls().filter(|control| control.cell.w > 2);
            let half = |control: &Control| control.cell.h.div_ceil(2);
            let tall =
                wide.map(|control| self.piece_rows(control, 2).unwrap_or_else(|| half(control)));
            let tall: Vec<_> = tall.take_while(|_| columns < 2).collect();
            let flow = self.panel_view.flow.take().filter(|flow| {
                (flow.columns, &flow.tall, &flow.source) == (columns, &tall, &self.panel)
            });
            self.panel_view.lifted = None;
            self.panel_view.flow = Some(flow.unwrap_or_else(|| Flow {
                columns,
                source: self.panel.clone(),
                panel: self.panel.flowed(columns, &tall),
                tall,
            }));
        } else {
            self.panel_view.flow = None;
            if let Some(Target { node, key }) = &self.panel_view.lifted {
                self.panel_view.draft = Some(self.panel.roomy(node, key, self.panel_most()));
            }
        }
        let laid = self.shown_panel();
        let [width, height] = laid.size();
        let mut scale = frame.scale(laid);
        if self.panel_view.flow.is_some() && scale < least {
            scale = LARGEST.min(across / width);
        }
        let scale = scale.max(0.1);
        let most = (height * scale - down).max(0.);
        self.panel_view.scroll.turn(most, down + 2. * edge, now);
        self.panel_view.most = most;
        let room = point(across - width * scale, down - height * scale);
        let first = pos(edge, self.panel_view.head + edge);
        let same = |hold: &Hold| hold.view == view && hold.scale == scale && most <= 0.;
        let hold = self.panel_view.hold.take().filter(same);
        let corner = if most > 0. {
            first + pos(room.x * 0.5, -self.panel_view.scroll.at(now))
        } else {
            let far = hold.map_or(pos(room.x, room.y) * 0.5, |hold| hold.corner - first);
            let within = |v: Pixels, most: f32| px(f32::from(v).clamp(0., most.max(0.)));
            first + point(within(far.x, room.x), within(far.y, room.y))
        };
        self.panel_view.hold = Some(Hold {
            corner,
            view,
            scale,
        });
        (scale, corner)
    }

    fn take_metal(&mut self, at: Pos) {
        if self.panel_view.most > 0. && self.drag.is_none() {
            let rest = self.panel_view.scroll.at(Instant::now());
            self.panel_view.scroll.rest(rest);
            self.drag = Some(Drag::Tow(Tow {
                at: at.y,
                since: Instant::now(),
                speed: 0.,
            }));
        }
    }

    pub(in crate::editor) fn tow_panel(&mut self, tow: Tow, at: Pos) -> Tow {
        let now = Instant::now();
        let way = f32::from(tow.at - at.y);
        let passed = now.saturating_duration_since(tow.since).as_secs_f32();
        let PanelView { scroll, most, .. } = &mut self.panel_view;
        scroll.rest((scroll.end() + way).clamp(0., *most));
        let speed = way / passed.max(0.004);
        Tow {
            at: at.y,
            since: now,
            speed: tow.speed + (speed - tow.speed) * 0.4,
        }
    }

    fn set_piece(&mut self, at: Pos, cx: &mut Context<Self>) {
        let [x, y] = self.on_panel(at);
        let [width, height] = self.shown_panel().size();
        let inside = (0. ..width).contains(&x) && (0. ..height).contains(&y);
        if let Some(landing) = self.landing(at) {
            let target = self.panel_view.lifted.take().unwrap();
            let move_it = |panel: &mut Panel| panel.land(&target.node, &target.key, landing);
            self.change_panel("move control", &target, move_it, cx);
        } else if !inside {
            self.panel_view.lifted = None;
        }
        cx.notify();
    }

    pub(super) fn begin_print(&mut self, target: Target, heading: bool) {
        self.commit_entry();
        let Some((at, _)) = self.panel.find(&target.node, &target.key) else {
            return;
        };
        let (input, text) = if heading {
            let title = self.panel.zones[at].name.clone().unwrap_or_default();
            let mut draft = self.panel.clone();
            draft.entitle(at, Some(title.clone()));
            self.panel_view.draft = Some(draft);
            (Input::Heading(target), title)
        } else {
            let name = self.panel_name(&target).to_owned();
            (Input::Print(target), name)
        };
        self.controls.entry = Some(Entry::new(input, text));
    }

    pub(in crate::editor) fn name_piece(&mut self, target: &Target, heading: bool, text: &str) {
        let Some((zone, at)) = self.panel.find(&target.node, &target.key) else {
            return;
        };
        let name = Some(text.trim().to_owned()).filter(|name| !name.is_empty());
        self.record_step("rename");
        if heading {
            self.panel.entitle(zone, name);
        } else {
            self.panel.zones[zone].controls[at].name = name;
        }
        self.panel_view.changed = true;
    }

    fn seat_coming(&mut self, cx: &mut Context<Self>) {
        for coming in std::mem::take(&mut self.panel_view.coming) {
            let Target { node, key } = &coming.target;
            let spec = self.worker.snapshot.interfaces.get(node);
            let own = self.panel.get(node, key).map(|(_, control)| control.cell.w);
            if spec.is_none() || own == Some(coming.wide) {
                continue;
            }
            let display = self.worker.previews.displays.get(node);
            let known = display.is_none_or(|display| display.control(key).is_some());
            let room = room(coming.wide);
            let Some(face) = display.and_then(|display| display.face(key, room)) else {
                let faulty = match display {
                    Some(display) => display.error.is_some(),
                    None => self.worker.previews.errors.contains_key(node),
                };
                if faulty {
                    let snapshot = &self.worker.snapshot;
                    let title = snapshot
                        .node(node)
                        .map(|node| self.worker.title(snapshot, node));
                    let title = title.unwrap_or_default().to_owned();
                    self.refuse(format!("{title} has a mistake"));
                } else if known {
                    self.panel_view.coming.push(coming);
                }
                continue;
            };
            let Some(layout) = self.piece_layout(node, face) else {
                self.panel_view.coming.push(coming);
                continue;
            };
            let size = [coming.wide, Fit::of(&layout).rows(coming.wide)];
            let (node, key) = (node.clone(), key.clone());
            if own.is_some() {
                match self.panel.resized(&node, &key, size, self.panel_most()) {
                    Some(next) => {
                        let resize = |panel: &mut Panel| *panel = next;
                        self.change_panel("resize", &coming.target, resize, cx);
                    }
                    None => self.refuse(FULL),
                }
            } else {
                let put = |panel: &mut Panel| {
                    panel.put(&node, &key, size);
                    if let Some((zone, at)) = panel.find(&node, &key) {
                        panel.zones[zone].controls[at].name = coming.name.clone();
                    }
                };
                self.change_panel("add to panel", &coming.target, put, cx);
            }
        }
    }

    fn raise_low(&mut self, cx: &mut Context<Self>) {
        let pieces = self.panel_view.pieces.iter();
        let low = pieces.filter(|(_, slot)| slot.view.read(cx).low);
        let low: Vec<_> = low.map(|(target, _)| target.clone()).collect();
        for Target { node, key } in low {
            let Some((_, control)) = self.panel.get(&node, &key) else {
                continue;
            };
            let Cell { w, h, .. } = control.cell;
            if let Some(rows) = self.piece_rows(control, w).filter(|rows| *rows > h) {
                self.panel.raise(&node, &key, rows);
                self.panel_view.changed = true;
            }
        }
    }

    pub(super) fn panel_layer(
        &mut self,
        view: gpui::Size<Pixels>,
        now: Instant,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let shown = self.panel_view.open.at(now);
        if shown <= 0. {
            self.panel_view.seen = 0.;
            self.panel_view.hold = None;
            self.panel_view.case = None;
            self.panel_view.pieces.clear();
            return None;
        }
        let (scale, corner) = self.lay_panel(view, now);
        let corner = whole(corner, window);
        if self.panel_view.scroll.moving(now) {
            cx.on_next_frame(window, |this, _, cx| this.redraw(cx));
        }
        let steady = std::mem::replace(&mut self.panel_view.seen, shown) == shown;
        (self.panel_view.corner, self.panel_view.scale) = (corner, scale);
        let titles = self.shown_panel().zones.iter().flat_map(|zone| {
            zone.titles.iter().map(|cell| Title {
                cell: *cell,
                name: zone.name.clone().unwrap_or_default(),
            })
        });
        let scene = Scene {
            ground: (
                whole(self.camera.pan, window),
                self.camera.scale(),
                self.open_group().is_some(),
            ),
            corner,
            scale,
            titles: titles.collect(),
        };
        let mut case = self.panel_view.case.take().unwrap_or_else(|| {
            let (scene, panel) = (scene.clone(), self.shown_panel().clone());
            Slot::new(cx.new(|_| Case { scene, panel }))
        });
        let laid = self.shown_panel();
        let same = case.view.update(cx, |case, _| {
            let same = case.scene == scene && case.panel == *laid;
            if !same {
                case.panel.clone_from(laid);
                case.scene = scene;
            }
            same
        });
        let metal = case.show(same && steady, false);
        self.panel_view.case = Some(case);
        let mut old = std::mem::take(&mut self.panel_view.pieces);
        let mut pieces = Vec::with_capacity(old.len());
        let mut slots = HashMap::with_capacity(old.len());
        let mut hanging = None;
        let landing = self.landing(self.pointer);
        let seen = Bounds::from_corners(
            pos(0., self.panel_view.head),
            point(view.width, view.height),
        );
        for control in self.shown_panel().controls() {
            let Control {
                node, key, cell, ..
            } = control;
            if !self.piece_bounds(*cell).intersects(&seen) {
                continue;
            }
            let target = Target::new(node, key);
            let name = self.panel_name(&target).to_owned();
            let kept = old.remove(&target);
            let mut same = kept.is_some() && steady && !self.canvas.worn(node);
            let mut slot = kept.unwrap_or_else(|| {
                let (editor, target) = (cx.weak_entity(), target.clone());
                Slot::new(cx.new(|_| Piece {
                    editor,
                    target,
                    cell: *cell,
                    scale,
                    name: name.clone(),
                    sight: None,
                    low: false,
                }))
            });
            slot.view.update(cx, |piece, _| {
                same &= piece.cell == *cell && piece.scale == scale && piece.name == name;
                (piece.cell, piece.scale, piece.name) = (*cell, scale, name);
            });
            let mut bounds = self.piece_bounds(*cell);
            let hangs = self.panel_view.lifted.as_ref() == Some(&target);
            if hangs {
                let grip = point(bounds.size.width * 0.5, px(UNIT * 0.5 * scale));
                bounds.origin = self.pointer + self.panel_view.offset * scale - grip;
            }
            let bounds = Bounds::new(whole(bounds.origin, window), bounds.size);
            let piece = place(div(), bounds)
                .when(!self.alone && self.panel_view.flow.is_none(), |s| {
                    s.cursor(CursorStyle::OpenHand)
                })
                .child(slot.show(same, true));
            if hangs {
                hanging = Some(piece);
            } else {
                pieces.push(piece);
            }
            slots.insert(target, slot);
        }
        self.panel_view.pieces = slots;
        let held = hanging.map(|piece| {
            let outline = landing.map(|landing| {
                let rounded = px(9. * scale);
                place(
                    div(),
                    self.piece_bounds(landing.cell).dilate(px(3. * scale)),
                )
                .rounded(rounded)
                .border(px(1.5 * scale))
                .border_color(rgb(LANDING))
            });
            let hand = div()
                .absolute()
                .inset_0()
                .occlude()
                .cursor(CursorStyle::ClosedHand)
                .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                    this.pointer = e.position;
                    cx.notify();
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.panel_view.pressed = true;
                    }),
                )
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|this, e: &MouseUpEvent, _, cx| {
                        if std::mem::take(&mut this.panel_view.pressed) {
                            this.set_piece(e.position, cx);
                        }
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.lower();
                        cx.notify();
                    }),
                );
            let area = div().absolute().inset_0();
            area.children(outline)
                .child(piece)
                .child(hand.child(touchable()))
        });
        let naming = self.name_strip(cx);
        let bar = self.panel_view.scroll.bar(self.panel_view.most);
        let bar = bar.map(|bar| place(div(), seen).child(bar));
        let layer = div()
            .absolute()
            .inset_0()
            .opacity(shown)
            .when(self.panel_view.up, |s| {
                s.occlude()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, e: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            if e.click_count == 2 && this.print_at(e.position) {
                                cx.notify();
                            } else if !this.alone
                                && this.panel_view.flow.is_none()
                                && let Spot::Piece(target) = this.spot_at(e.position)
                                && this.drag.is_none()
                            {
                                this.drag = Some(Drag::Piece {
                                    target,
                                    press: e.position,
                                });
                            } else {
                                this.take_metal(e.position);
                            }
                        }),
                    )
                    .on_mouse_down(MouseButton::Right, cx.listener(Self::right_click))
                    .on_mouse_move(cx.listener(Self::hover))
                    .on_scroll(cx.listener(|this, e: &ScrollEvent, _, cx| {
                        if !this.turn_wheel(e) && this.popup.is_none() {
                            this.panel_view.scroll.wheel(e, this.panel_view.most);
                            cx.notify();
                        }
                    }))
                    .child(touchable())
            })
            .child(metal)
            .children(pieces)
            .children(naming)
            .children(bar)
            .children(held);
        Some(layer)
    }

    fn name_strip(&self, cx: &mut Context<Self>) -> Option<Div> {
        let input = &self.controls.entry.as_ref()?.target;
        let (Input::Print(target) | Input::Heading(target)) = input else {
            return None;
        };
        let (zone, control) = self.shown_panel().get(&target.node, &target.key)?;
        let heads = matches!(input, Input::Heading(_));
        let title = zone.titles.first().filter(|_| heads);
        let mut bounds = area(*title.unwrap_or(&control.cell));
        bounds.origin.x -= px(STRIP_PAD);
        if title.is_none() {
            bounds.origin.y += px(NAME_TOP - 1.);
            bounds.size.height = px(NAME_HIGH + 2.);
        }
        let PanelView { corner, scale, .. } = self.panel_view;
        let field = self.name_field(
            input,
            if title.is_some() { HEADING } else { NAME },
            scale,
            cx,
        )?;
        let bounds = scaled(bounds, scale) + corner;
        Some(place(div(), bounds).child(field.size_full()))
    }

    fn piece_bounds(&self, cell: Cell) -> Bounds<Pixels> {
        let PanelView { corner, scale, .. } = self.panel_view;
        scaled(area(cell), scale) + corner
    }

    fn piece(
        &self,
        piece: &Piece,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> (Option<Div>, Option<[u32; 2]>, bool) {
        let Piece {
            target,
            cell,
            scale,
            name,
            ..
        } = piece;
        let area = div().relative().size_full();
        if !self.worker.snapshot.interfaces.contains_key(&target.node) {
            return (None, None, false);
        }
        let data = self.card_data(&target.node);
        let display = data.display;
        let face = display.and_then(|display| display.face(&target.key, room(cell.w)));
        let [width, high] = cell.extent();
        let print = Bounds::new(pos(0., NAME_TOP), size(px(width), px(NAME_HIGH)));
        let print = place(row(), scaled(print, *scale));
        let area =
            area.child(print.child(instruments::title(name, *scale).text_size(px(NAME * scale))));
        let face = face.and_then(|face| Some((face, self.piece_layout(&target.node, face)?)));
        let Some((face, layout)) = face else {
            let bounds = Bounds::new(pos(0., HEAD), size(px(width), px(high - HEAD)));
            let blank = written(instruments::blank(None, *scale), *scale);
            return (
                Some(area.child(place(blank, scaled(bounds, *scale)))),
                None,
                false,
            );
        };
        let fit = Fit::of(&layout);
        let grown = fit.scale(*cell);
        let low = !fit.fills(*cell);
        let corner = pos(0., HEAD) * *scale;
        let scale = scale * grown;
        let bounds = Bounds::new(corner, size(fit.whole, fit.high).map(|v| px(v * scale)));
        let sight = sight(&face.widget, scale * window.scale_factor());
        let own = CardData { scale, ..data };
        let widget = self
            .widget(own, &face.widget, &layout, "0", cx)
            .unwrap_or_else(div);
        let whole = area.child(place(written(widget, scale), bounds));
        let whole = targets::Targets::default().apply(whole, Default::default());
        (Some(whole), sight, low)
    }

    fn print_at(&mut self, at: Pos) -> bool {
        if self.alone {
            return false;
        }
        let heading = match self.spot_at(at) {
            Spot::Ground => return false,
            Spot::Title(_) => true,
            Spot::Piece(_) => false,
        };
        let (Spot::Title(target) | Spot::Piece(target)) = self.spot_at(at) else {
            return false;
        };
        let cell = self.shown_panel().get(&target.node, &target.key);
        let named = cell.is_some_and(|(_, control)| {
            let down = at.y - self.piece_bounds(control.cell).top();
            down < px(HEAD * self.panel_view.scale)
        });
        if heading || named {
            self.begin_print(target, heading);
        }
        heading || named
    }

    pub(in crate::editor) fn spot_at(&self, at: Pos) -> Spot {
        if let Some(control) = self.piece_at(at) {
            return Spot::Piece(Target::new(&control.node, &control.key));
        }
        let mut zones = self.shown_panel().zones.iter();
        let titled = |zone: &&Zone| {
            let mut titles = zone.titles.iter();
            titles.any(|title| self.piece_bounds(*title).contains(&at))
        };
        zones.find(titled).map_or(Spot::Ground, |zone| {
            let first = &zone.controls[0];
            Spot::Title(Target::new(&first.node, &first.key))
        })
    }

    fn piece_at(&self, at: Pos) -> Option<&Control> {
        let mut controls = self.shown_panel().controls();
        controls.find(|control| self.piece_bounds(control.cell).contains(&at))
    }

    fn part_of(&self, target: &Target) -> Option<Bounds<Pixels>> {
        let display = self.worker.previews.displays.get(&target.node)?;
        let part = display.control(&target.key)?;
        part_bounds(self.layouts.get(&target.node)?, part)
    }

    pub(super) fn closed_part(&self, id: &str) -> Option<Target> {
        let display = self.worker.previews.displays.get(id)?;
        let mut parts = display.parts.iter();
        let part = parts.find(|part| {
            let mut closed = false;
            let mut turns = |part: &Primitive| closed |= part.right_press.is_some();
            for widget in &display.widgets {
                widget.visit_surfaces(&mut |own| {
                    if own.part.as_ref() == Some(&part.key) {
                        own.visit(&mut turns);
                    }
                });
            }
            if let Some(widget) = part_of(&display.widgets, &part.path) {
                widget.visit_surfaces(&mut turns);
            }
            closed
        })?;
        Some(Target::new(id, &part.key))
    }

    pub(in crate::editor) fn control_at(&self, at: Pos) -> Option<Target> {
        if self.panel_up() {
            let control = self.piece_at(at)?;
            return Some(Target::new(&control.node, &control.key));
        }
        let Some((id, None)) = self.node_at(at) else {
            return None;
        };
        let at = self.camera.unproject(at);
        let local = at - self.positions[id];
        let mut doors = self.layouts[id].lines();
        if let Some((end, _)) = doors.find(|(_, item)| item.bounds.contains(&local)) {
            let display = self.worker.previews.displays.get(&end.node)?;
            let mut parts = display.parts.iter();
            let part = parts.find(|part| part.key == end.port || part.sets.contains(&end.port))?;
            return Some(Target::new(&end.node, &part.key));
        }
        let display = self.worker.previews.displays.get(id)?;
        let card = &self.layouts[id];
        let mut parts = display.parts.iter();
        let part = parts.find(|part| {
            let bounds = part_bounds(card, part);
            bounds.is_some_and(|bounds| bounds.contains(&local))
        })?;
        Some(Target::new(id, &part.key))
    }

    pub(super) fn node_under(&self, at: Pos) -> Option<&str> {
        if self.panel_up() {
            return self.piece_at(at).map(|control| &*control.node);
        }
        self.node_at(at).map(|(id, _)| id)
    }

    pub(super) fn pointed_piece(&self) -> Option<String> {
        self.panel_up()
            .then(|| self.node_under(self.pointer))?
            .map(str::to_owned)
    }

    pub(super) fn chosen_marks(&self, card: CardData<'_>) -> Vec<Div> {
        let Some(display) = card.display else {
            return vec![];
        };
        let controls = self.panel.controls();
        let chosen = controls.filter(|control| control.node == card.id);
        let bounds = chosen.filter_map(|control| {
            let part = display.control(&control.key)?;
            part_bounds(card.layout, part)
        });
        let marks = bounds.map(|bounds| {
            let marks = drawing(card.scale, corners);
            place(div(), scaled(bounds.dilate(px(5.)), card.scale))
                .child(marks.absolute().size_full())
        });
        marks.collect()
    }

    pub(super) fn mount_choice(&self, target: &Target) -> Choice {
        if self.panel.has(&target.node, &target.key) {
            Choice::new(Item::Unmount(target.clone()), "Take off panel")
        } else {
            Choice::new(Item::Mount(target.clone()), "Put on panel")
        }
    }

    fn has_room(&self, target: &Target, wide: u16) -> bool {
        let Target { node, key } = target;
        let Some((_, control)) = self.panel.get(node, key) else {
            return false;
        };
        let high = self.piece_rows(control, wide);
        let next = high.and_then(|high| {
            let most = self.panel_most();
            self.panel.resized(node, key, [wide, high], most)
        });
        next.is_some()
    }

    fn piece_choices(&self, target: &Target, title: bool) -> Vec<Choice> {
        let Some((zone, control)) = self.panel.get(&target.node, &target.key) else {
            return vec![];
        };
        let rename = Choice::new(Item::Print(target.clone(), title), "Rename");
        if title {
            let clear = Choice::new(Item::Clear(target.clone()), "Take off panel");
            return vec![
                rename.placed(art::Art::Rename, palette::PINK, flower::TOP),
                clear,
            ];
        }
        let wide = control.cell.w;
        let slim = |face: &Alone| face.least > 0. && face.least <= room(1);
        let display = self.worker.previews.displays.get(&target.node);
        let face = display.and_then(|display| display.face(&target.key, room(wide)));
        let flow = self.panel_view.flow.as_ref();
        let most = if flow.is_some_and(|flow| flow.columns < 2) {
            2
        } else {
            4
        };
        let less = wide == 4 && most == 4 || wide == 2 && face.is_some_and(slim);
        let sized = |wide, name| Choice::new(Item::Size(target.clone(), wide), name);
        let mut list = vec![
            self.mount_choice(target),
            rename,
            Choice::new(Item::Card(target.node.clone()), "Node"),
        ];
        let group = zone.controls.len() > 1 && zone.name.is_none();
        list.extend(group.then(|| Choice::new(Item::Print(target.clone(), true), "Title")));
        list.extend((flow.is_none()).then(|| Choice::new(Item::Lift(target.clone()), "Move")));
        list.extend((wide < most).then(|| {
            let bigger = sized(wide * 2, "Bigger");
            let bigger = bigger.placed(art::Art::Bigger, palette::GREEN, 5);
            bigger.able(self.has_room(target, wide * 2))
        }));
        list.extend(less.then(|| {
            let smaller = sized(wide / 2, "Smaller");
            smaller.placed(art::Art::Smaller, palette::ORANGE, 8)
        }));
        list
    }

    pub(super) fn panel_choices(&self, spot: &Spot) -> Vec<Choice> {
        match spot {
            Spot::Piece(target) => return self.piece_choices(target, false),
            Spot::Title(target) => return self.piece_choices(target, true),
            Spot::Ground => {}
        }
        let mut list = self.way_choices();
        let several = self.panel_view.flow.is_none() && self.panel.controls().nth(1).is_some();
        list.extend(several.then(|| Choice::new(Item::Tidy, "Tidy")));
        list.extend([
            Choice::new(Item::Panel, "Canvas").placed(art::Art::Canvas, palette::CREAM, 3),
            Choice::new(Item::AddNode, "New node").keys("Tab"),
            self.clock_choice(),
        ]);
        list
    }
}
