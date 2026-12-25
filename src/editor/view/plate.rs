use super::{
    cards::{Slot, place, whole},
    marks::{Outline, Shape, stroke},
    menu::{Choice, Item, Page},
    *,
};
use crate::editor::{
    controls::Target,
    display::Face as Alone,
    layout::{self, WidgetLayout},
    motion::{self, Slide},
    plate::{Cell, Control, Plate, Stroke},
};
use gpui::{Hsla, LineCap, LineJoin, RenderImage, StrokeOptions, WeakEntity};
use serde_json::json;
use std::{collections::BTreeMap, sync::Arc};
use svgtypes::SimplePathSegment as Segment;

const FADE: u64 = 120;
const WAIT: Duration = Duration::from_millis(150);
const LARGEST: f32 = 1.3;
const EDGE: f32 = 24.;
const HALF: f32 = 130.;
const FLAT: f32 = 34.;
const LEGEND: f32 = 17.;
const WORD: f32 = 12.5;
const LOOSE: f32 = 0.88;
const GROWTH: f32 = 2.;

struct Coming {
    target: Target,
    wide: u16,
}

pub(in crate::editor) struct Slab {
    up: bool,
    since: Instant,
    open: Slide,
    corner: Pos,
    scale: f32,
    seen: f32,
    case: Option<Slot<Case>>,
    pieces: HashMap<Target, Slot<Piece>>,
    coming: Vec<Coming>,
}

impl Default for Slab {
    fn default() -> Self {
        Self {
            up: false,
            since: Instant::now(),
            open: Slide::rest(0.),
            corner: Pos::default(),
            scale: 1.,
            seen: 0.,
            case: None,
            pieces: HashMap::new(),
            coming: vec![],
        }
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
    icon: Option<Arc<RenderImage>>,
}

impl Title {
    fn draw(&self, scale: f32) -> Div {
        let icon = self.icon.as_ref();
        let icon = icon.map(|icon| image(icon).size(px(16. * scale)));
        place(row(), scaled(area(self.cell), scale))
            .gap(px(8. * scale))
            .children(icon.map(|icon| instruments::tile(icon, scale)))
            .child(instruments::title(&self.name, scale))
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
    plate: Plate,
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
        let lines: Arc<[Segment]> = cut(&self.plate.lines()).into();
        let engraved = drawing(scale, move |bounds, scale, pen| {
            engrave(&lines, bounds.origin, scale, pen);
        });
        let [width, height] = self.plate.size().map(|v| px(v * scale));
        let bounds = Bounds::new(corner, size(width, height));
        let empty = self.plate.zones.is_empty();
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
}

impl Render for Piece {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let piece = self
            .editor
            .update(cx, |editor, cx| editor.piece(self, cx))
            .ok();
        div().size_full().children(piece)
    }
}

fn room(wide: u16) -> f32 {
    let cell = Cell {
        x: 0,
        y: 0,
        w: wide.min(2),
        h: 1,
    };
    cell.extent()[0]
}

struct Fit {
    whole: f32,
    high: f32,
    print: f32,
}

impl Fit {
    fn of(face: &Alone, layout: &WidgetLayout) -> Self {
        Self {
            whole: (face.left + f32::from(layout.bounds.size.width)).max(1.),
            high: f32::from(layout.bounds.size.height).max(1.),
            print: if face.named { 0. } else { LEGEND },
        }
    }

    fn full(&self, cell: Cell) -> f32 {
        let most = GROWTH * f32::from(cell.w.max(2)) / 2.;
        (cell.extent()[0] / self.whole).min(most)
    }

    fn scale(&self, cell: Cell) -> f32 {
        let high = (cell.extent()[1] - self.print) / self.high;
        self.full(cell).min(high).max(0.1)
    }

    fn rows(&self, wide: u16) -> u16 {
        if self.print == 0. && self.high <= FLAT && wide <= 2 {
            return 1;
        }
        let cell = |h| Cell {
            x: 0,
            y: 0,
            w: wide,
            h,
        };
        let enough = |h: &u16| self.scale(cell(*h)) >= LOOSE * self.full(cell(*h));
        (1..=200).find(enough).unwrap_or(200)
    }
}

fn part_bounds(widgets: &[WidgetLayout], path: &[usize]) -> Option<Bounds<Pixels>> {
    let (first, rest) = path.split_first()?;
    let mut part = widgets.get(*first)?;
    let mut corner = part.bounds.origin;
    for at in rest {
        part = part.children.get(*at)?;
        corner += part.bounds.origin;
    }
    Some(Bounds::new(corner, part.bounds.size))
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
        let shape = Shape {
            outline: Outline::Drawn(
                [start, down, bend, Segment::LineTo { x, y }].into(),
                [1., 1.],
            ),
            stroke: Some(StrokeOptions {
                line_width: 2. * scale,
                line_cap: LineCap::Butt,
                line_join: LineJoin::Round,
                ..Default::default()
            }),
            nonzero: false,
            color: Hsla::from(rgb(instruments::INK)).into(),
        };
        pen.shape(at, shape);
    }
}

impl Editor {
    pub(in crate::editor) fn plated(&self) -> bool {
        self.slab.up
    }

    pub(in crate::editor) fn turn_plate(&mut self, cx: &mut Context<Self>) {
        self.drop_all();
        self.end_drag();
        self.slab.up = !self.slab.up;
        self.slab.since = Instant::now();
        self.update_hover();
        cx.notify();
    }

    pub(super) fn leave_plate(&mut self) {
        if std::mem::take(&mut self.slab.up) {
            self.slab.since = Instant::now();
            self.update_hover();
        }
    }

    pub(super) fn press_plate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let bar = self.file_bar.read(cx);
        if bar.gallery() || bar.filing() {
            self.file_bar
                .update(cx, |bar, cx| bar.shut_browser(window, cx));
        }
        if self.picker.is_some() {
            self.leave_picker();
            self.focus.focus(window, cx);
        }
        self.turn_plate(cx);
    }

    fn plate_title(&self, node: &str) -> Option<String> {
        let zone = self.plate.zones.iter().find(|zone| {
            let mut controls = zone.controls.iter();
            controls.any(|control| control.node == node)
        });
        let first = zone.and_then(|zone| zone.controls.first());
        self.node_title(first.map_or(node, |first| &first.node))
    }

    fn plate_name(&self, node: &str, key: &str) -> String {
        let display = self.worker.previews.displays.get(node);
        let part = display.and_then(|display| display.control(key));
        let name = part.and_then(|part| part.name.clone());
        name.or_else(|| self.node_title(node)).unwrap_or_default()
    }

    pub(super) fn ask_faces(&mut self, shown: bool) -> Vec<String> {
        let mut asks = BTreeMap::<&str, Vec<_>>::new();
        let mut ask = |node, key, wide| {
            let name = self.plate_name(node, key);
            let beside = self.plate_title(node).is_some_and(|title| title == name);
            let label = if beside { "" } else { &*name };
            let asked = json!({"key": key, "label": label, "room": room(wide)});
            asks.entry(node).or_default().push(asked);
        };
        if shown {
            for control in self.plate.controls() {
                ask(&control.node, &control.key, control.cell.w);
            }
        }
        for Coming { target, wide } in &self.slab.coming {
            ask(&target.node, &target.key, *wide);
        }
        let nodes = asks.keys().map(|node| (*node).to_owned()).collect();
        let asks = if asks.is_empty() {
            serde_json::Value::Null
        } else {
            json!(asks)
        };
        if *self.worker.faces != asks {
            self.worker.faces = Arc::new(asks);
        }
        nodes
    }

    fn plate_ready(&self) -> bool {
        self.plate.controls().all(|control| {
            let display = self.worker.previews.displays.get(&control.node);
            display.is_some_and(|display| {
                display.error.is_some()
                    || display.control(&control.key).is_none()
                    || display.face(&control.key, room(control.cell.w)).is_some()
            })
        })
    }

    pub(super) fn advance_plate(
        &mut self,
        now: Instant,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> f32 {
        self.seat_coming(cx);
        let ready = self.plate_ready();
        let Slab {
            up, since, open, ..
        } = &mut self.slab;
        let shown = f32::from(u8::from(*up));
        if !*up || ready || now.saturating_duration_since(*since) >= WAIT {
            open.go(shown, motion::span(FADE), now);
        }
        if open.moving(now) || open.end() != shown {
            cx.on_next_frame(window, |this, _, cx| this.redraw(cx));
        }
        open.at(now)
    }

    pub(super) fn mount(&mut self, target: Target, cx: &mut Context<Self>) {
        if self.plate.has(&target.node, &target.key) {
            return;
        }
        let part = self.part_of(&target);
        let half = part.is_some_and(|part| part.size.width <= px(HALF));
        let wide = if half { 1 } else { 2 };
        self.slab.coming.push(Coming { target, wide });
        cx.notify();
    }

    pub(super) fn unmount(&mut self, target: &Target, cx: &mut Context<Self>) {
        self.record_step("off panel", None);
        self.plate.take(&target.node, &target.key);
        self.canvas.owe([target.node.clone()]);
        self.save_workspace(cx);
        cx.notify();
    }

    fn seat_coming(&mut self, cx: &mut Context<Self>) {
        for coming in std::mem::take(&mut self.slab.coming) {
            let Target { node, key } = &coming.target;
            let spec = self.worker.snapshot.interfaces.get(node);
            let Some(spec) = spec.filter(|_| !self.plate.has(node, key)) else {
                continue;
            };
            let display = self.worker.previews.displays.get(node);
            let known = display.is_none_or(|display| display.control(key).is_some());
            let room = room(coming.wide);
            let Some(face) = display.and_then(|display| display.face(key, room)) else {
                if known {
                    self.slab.coming.push(coming);
                }
                continue;
            };
            let layout = layout::piece(spec, &face.widget, room - face.left);
            let rows = Fit::of(face, &layout).rows(coming.wide);
            self.record_step("to panel", None);
            self.plate.put(node, key, [coming.wide, rows]);
            self.canvas.owe([node.clone()]);
            self.save_workspace(cx);
        }
    }

    pub(super) fn slab_layer(
        &mut self,
        view: gpui::Size<Pixels>,
        now: Instant,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let shown = self.slab.open.at(now);
        if shown <= 0. {
            self.slab.seen = 0.;
            self.slab.case = None;
            self.slab.pieces.clear();
            return None;
        }
        let [width, height] = self.plate.size();
        let [across, down] = [
            f32::from(view.width) - 2. * EDGE,
            f32::from(view.height) - BAR - 2. * EDGE,
        ];
        let scale = LARGEST.min(across / width).min(down / height).max(0.1);
        let middle = point(view.width, view.height + px(BAR)) * 0.5;
        let corner = whole(middle - pos(width, height) * (scale * 0.5), window);
        let steady = std::mem::replace(&mut self.slab.seen, shown) == shown;
        (self.slab.corner, self.slab.scale) = (corner, scale);
        let titles = self.plate.zones.iter().flat_map(|zone| {
            let first = &zone.controls[0].node;
            let name = self.node_title(first).unwrap_or_default();
            let icon = self.node_definition(first).map(|kind| kind.icon.clone());
            zone.titles.iter().map(move |cell| Title {
                cell: *cell,
                name: name.clone(),
                icon: icon.clone(),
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
        let mut case = self.slab.case.take().unwrap_or_else(|| {
            let (scene, plate) = (scene.clone(), self.plate.clone());
            Slot::new(cx.new(|_| Case { scene, plate }))
        });
        let same = case.view.update(cx, |case, _| {
            let same = case.scene == scene && case.plate == self.plate;
            if !same {
                case.plate.clone_from(&self.plate);
                case.scene = scene;
            }
            same
        });
        let metal = case.show(same && steady, false);
        self.slab.case = Some(case);
        let mut old = std::mem::take(&mut self.slab.pieces);
        let mut pieces = Vec::with_capacity(old.len());
        for Control { node, key, cell } in self.plate.controls() {
            let target = Target::new(node, key);
            let name = self.plate_name(node, key);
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
                }))
            });
            slot.view.update(cx, |piece, _| {
                same &= piece.cell == *cell && piece.scale == scale && piece.name == name;
                (piece.cell, piece.scale, piece.name) = (*cell, scale, name);
            });
            let bounds = self.piece_bounds(*cell);
            let bounds = Bounds::new(whole(bounds.origin, window), bounds.size);
            pieces.push(place(div(), bounds).child(slot.show(same, true)));
            self.slab.pieces.insert(target, slot);
        }
        let layer = div()
            .absolute()
            .inset_0()
            .opacity(shown)
            .when(self.slab.up, |s| {
                s.occlude()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_mouse_down(MouseButton::Right, cx.listener(Self::right_click))
                    .on_mouse_move(cx.listener(Self::hover))
                    .on_scroll(cx.listener(|this, e: &ScrollEvent, _, _| {
                        this.turn_wheel(e);
                    }))
            })
            .child(metal)
            .children(pieces);
        Some(layer)
    }

    fn piece_bounds(&self, cell: Cell) -> Bounds<Pixels> {
        let Slab { corner, scale, .. } = self.slab;
        scaled(area(cell), scale) + corner
    }

    fn piece(&self, piece: &Piece, cx: &mut Context<Self>) -> Div {
        let Piece {
            target,
            cell,
            scale,
            name,
            ..
        } = piece;
        let area = div().relative().size_full();
        if !self.worker.snapshot.interfaces.contains_key(&target.node) {
            return area;
        }
        let data = self.card_data(&target.node);
        let display = data.display;
        let face = display.and_then(|display| display.face(&target.key, room(cell.w)));
        let Some(face) = face else {
            let name = Some(name.clone()).filter(|name| !name.is_empty());
            return area.child(written(instruments::blank(name, *scale), *scale));
        };
        let layout = layout::piece(data.spec, &face.widget, face.room - face.left);
        let fit = Fit::of(face, &layout);
        let grown = fit.scale(*cell);
        let scale = scale * grown;
        let [width, _] = cell.extent();
        let side = (width / grown - fit.whole) * 0.5;
        let at = |x, y, w, h| scaled(Bounds::new(pos(x, y), size(px(w), px(h))), scale);
        let own = CardData { scale, ..data };
        let widget = self.widget(own, &face.widget, &layout, "0", cx);
        let print = |bounds| {
            place(row(), bounds)
                .font_family(fonts::TEXT)
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(instruments::INK))
                .child(div().min_w_0().truncate().child(name.clone()))
        };
        let beside = (face.left > 0.)
            .then(|| print(at(side, 0., face.left - 12., fit.high)).text_size(px(WORD * scale)));
        let below = (!face.named).then(|| {
            let bounds = at(
                0.,
                fit.high + 3. / grown,
                width / grown,
                (LEGEND - 3.) / grown,
            );
            let print = print(bounds).justify_center();
            print.text_size(px(WORD * piece.scale))
        });
        let bounds = at(side + face.left, 0., fit.whole - face.left, fit.high);
        area.child(place(written(widget, scale), bounds))
            .children(beside)
            .children(below)
    }

    fn piece_at(&self, at: Pos) -> Option<&Control> {
        let mut controls = self.plate.controls();
        controls.find(|control| self.piece_bounds(control.cell).contains(&at))
    }

    fn part_of(&self, target: &Target) -> Option<Bounds<Pixels>> {
        let display = self.worker.previews.displays.get(&target.node)?;
        let part = display.control(&target.key)?;
        part_bounds(&self.layouts.get(&target.node)?.widgets, &part.path)
    }

    pub(in crate::editor) fn control_at(&self, at: Pos) -> Option<Target> {
        if self.plated() {
            let control = self.piece_at(at)?;
            return Some(Target::new(&control.node, &control.key));
        }
        let at = self.camera.unproject(at);
        let Some((id, None)) = self.node_at(at) else {
            return None;
        };
        let local = at - self.positions[id];
        let display = self.worker.previews.displays.get(id)?;
        let widgets = &self.layouts[id].widgets;
        let mut parts = display.parts.iter();
        let part = parts.find(|part| {
            let bounds = part_bounds(widgets, &part.path);
            bounds.is_some_and(|bounds| bounds.contains(&local))
        })?;
        Some(Target::new(id, &part.key))
    }

    pub(super) fn node_under(&self, at: Pos) -> Option<&str> {
        if self.plated() {
            return self.piece_at(at).map(|control| &*control.node);
        }
        self.node_at(self.camera.unproject(at)).map(|(id, _)| id)
    }

    pub(super) fn pointed_piece(&self) -> Option<String> {
        self.plated()
            .then(|| self.node_under(self.pointer))?
            .map(str::to_owned)
    }

    pub(super) fn chosen_marks(&self, card: CardData<'_>) -> Vec<Div> {
        let Some(display) = card.display else {
            return vec![];
        };
        let controls = self.plate.controls();
        let chosen = controls.filter(|control| control.node == card.id);
        let bounds = chosen.filter_map(|control| {
            let part = display.control(&control.key)?;
            part_bounds(&card.layout.widgets, &part.path)
        });
        let marks = bounds.map(|bounds| {
            let marks = drawing(card.scale, corners);
            place(div(), scaled(bounds.dilate(px(5.)), card.scale))
                .child(marks.absolute().size_full())
        });
        marks.collect()
    }

    pub(super) fn mount_choice(&self, target: &Target) -> Choice {
        if self.plate.has(&target.node, &target.key) {
            Choice::new(Item::Unmount(target.clone()), "Off panel")
        } else {
            Choice::new(Item::Mount(target.clone()), "Panel")
        }
    }

    pub(super) fn slab_choices(&self, target: Option<&Target>) -> Vec<Choice> {
        if let Some(target) = target {
            return vec![self.mount_choice(target)];
        }
        let mut list = self.way_choices();
        list.extend([
            Choice::new(Item::Plate, "Canvas").placed(
                art::Art::Canvas,
                palette::CREAM,
                flower::HUB,
            ),
            Choice::new(Item::AddNode, "New node")
                .placed(art::Art::Plus, palette::RED, 3)
                .keys("Tab"),
            Choice::new(Item::Turn(Page::Project), "Project"),
            self.clock_choice(),
        ]);
        list
    }
}
