mod buffer;
mod cable;
mod catalog;
mod clipboard;
mod controls;
mod disk;
mod display;
mod document;
mod files;
mod film;
mod groups;
mod held_key;
mod history;
mod layout;
mod lists;
mod motion;
mod packages;
mod parts;
mod placement;
mod playback;
mod profiling;
mod project_preview;
mod projects;
mod pull;
mod sources;
mod speaker;
mod stash;
mod surface;
mod trace;
mod typing;
mod view;
mod wires;
mod worker;
mod workspace;
mod wrap;
use layout::CardLayout;
use placement::GroupMove;
use view::Change;
use wires::{PortLayout, WirePath};

use crate::shot::Scene;
use document::{NEW_PORT, TOO_FEW};
use futures::{StreamExt, channel::mpsc::UnboundedReceiver};
use gemma::{Connection, Endpoint, words};
use gpui::{
    Bounds, Context, FocusHandle, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Pixels, Point, ScrollDelta, Window, point, px, size,
};
use stash::{Fit, Goal, Saved};
pub use stash::{NODES as OWN_NODES, nodes::stem as own_kind};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};
use worker::{Edit, Edited, Reply, Worker};

type Pos = Point<Pixels>;
fn pos(x: f32, y: f32) -> Pos {
    point(px(x), px(y))
}

const LEAST_ZOOM: f32 = -2.;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Camera {
    pan: Pos,
    log_zoom: f32,
}

impl Camera {
    fn scale(self) -> f32 {
        self.log_zoom.exp2()
    }

    fn home(self) -> Self {
        Self {
            pan: Pos::default(),
            ..self
        }
    }

    fn project(self, graph: Pos) -> Pos {
        graph * self.scale() + self.pan
    }

    fn project_size(self, extent: gpui::Size<Pixels>) -> gpui::Size<Pixels> {
        size(extent.width * self.scale(), extent.height * self.scale())
    }

    fn unproject(self, screen: Pos) -> Pos {
        (screen - self.pan) / self.scale()
    }

    fn scroll(
        &mut self,
        pointer: Pos,
        scroll: ScrollDelta,
        [shift, zoom]: [bool; 2],
        least: f32,
    ) -> bool {
        let way = scroll.pixel_delta(px(28.));
        let sideways = shift || way.x.abs() > way.y.abs();
        if zoom || !scroll.precise() && !sideways {
            self.zoom_at(pointer, scroll, least);
            return true;
        }
        self.pan += match (scroll, shift) {
            (_, true) => point(way.x + way.y, px(0.)),
            (ScrollDelta::Lines(_), _) => point(way.x, px(0.)),
            _ => way,
        };
        false
    }

    fn zoom_at(&mut self, pointer: Pos, scroll: ScrollDelta, least: f32) {
        let log_delta = match scroll {
            ScrollDelta::Lines(delta) => delta.y / 18.,
            ScrollDelta::Pixels(delta) => f32::from(delta.y) / 324.,
        };
        let next = (self.log_zoom + log_delta).clamp(least.min(self.log_zoom), -LEAST_ZOOM);
        if next != self.log_zoom {
            let anchor = self.unproject(pointer);
            self.log_zoom = next;
            self.pan = pointer - anchor * self.scale();
        }
    }
}

const FALLBACK_WIDTH: f32 = layout::FIELD + 2. * INSET;
const HEADER: f32 = 32.;
const BODY_MARGIN: f32 = 17.;
const BODY_TOP: f32 = HEADER + BODY_MARGIN;
const ROW: f32 = 46.;
const PORT_RADIUS: f32 = 14.;
const FACE_INSET: f32 = 3.;
const PORT_DIVIDER: f32 = 38.;
const INSET: f32 = PORT_DIVIDER + layout::GAP;

const fn side_rail(housing: gemma::Housing) -> f32 {
    match housing {
        gemma::Housing::Console => 5.,
        _ => 0.,
    }
}

const fn port_inset(housing: gemma::Housing) -> f32 {
    (PORT_DIVIDER + FACE_INSET + side_rail(housing)) * 0.5
}

fn lay_out(layouts: &mut HashMap<String, CardLayout>, id: String, layout: CardLayout) -> bool {
    let size = layout.bounds.size;
    layouts.insert(id, layout).is_none_or(|old| {
        let old = old.bounds.size;
        size.width > old.width || size.height > old.height
    })
}

const GRID: f32 = 22.;

fn snap_to_grid(p: Pos) -> Pos {
    p.map(|v| (v / GRID).round() * GRID)
}

const ADD_INSET: f32 = 16.;
const ADD_SIZE: f32 = 40.;
const MENU_LEFT: f32 = ADD_INSET + ADD_SIZE + 10.;

enum Picker {
    Add { aim: Option<Pos> },
    Swap(String),
}

#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
struct Socket {
    endpoint: Endpoint,
    input: bool,
}

impl Socket {
    fn stands(&self, snapshot: &worker::Snapshot) -> bool {
        let Endpoint { node, port } = &self.endpoint;
        snapshot.interfaces.get(node).is_some_and(|spec| {
            port == NEW_PORT
                || self.input && spec.variadic.contains_key(port)
                || if self.input {
                    spec.inputs.contains_key(port)
                } else {
                    spec.outputs.contains_key(port)
                }
        })
    }

    fn matches(&self, node: &str, port: &str, input: bool) -> bool {
        self.input == input && self.endpoint.node == node && self.endpoint.port == port
    }

    fn can_close(&self, snapshot: &worker::Snapshot) -> bool {
        let Endpoint { node, port } = &self.endpoint;
        let Some(spec) = snapshot.interfaces.get(node) else {
            return false;
        };
        if !matches!(
            snapshot.graph.place(node),
            Some(gemma::Place::Node(_) | gemma::Place::Group(_))
        ) {
            return false;
        }
        if self.input {
            spec.inputs.contains_key(port)
                && !spec
                    .variadic
                    .values()
                    .any(|group| group.members.contains(port))
                && !snapshot
                    .graph
                    .connections
                    .iter()
                    .any(|wire| wire.to == self.endpoint)
        } else {
            spec.outputs.contains_key(port)
                && !snapshot
                    .graph
                    .connections
                    .iter()
                    .any(|wire| wire.from == self.endpoint)
        }
    }
}

#[derive(Clone, PartialEq)]
enum WireSource {
    Output(Endpoint),
    EmptyInput(Endpoint),
    Move(Connection),
}

impl WireSource {
    #[allow(clippy::wrong_self_convention)]
    fn from_input(&self) -> bool {
        matches!(self, Self::EmptyInput(_))
    }

    fn anchor(&self) -> &Endpoint {
        match self {
            Self::Output(from) | Self::EmptyInput(from) => from,
            Self::Move(wire) => &wire.from,
        }
    }

    fn socket(&self) -> Socket {
        Socket {
            endpoint: self.anchor().clone(),
            input: self.from_input(),
        }
    }

    fn input_end<'a>(&'a self, target: &'a Endpoint) -> &'a Endpoint {
        match self {
            Self::EmptyInput(to) => to,
            _ => target,
        }
    }

    fn original(&self) -> Option<&Connection> {
        match self {
            Self::Output(_) | Self::EmptyInput(_) => None,
            Self::Move(wire) => Some(wire),
        }
    }
}

fn selection_box(a: Pos, b: Pos) -> Bounds<Pixels> {
    Bounds::from_corners(
        point(a.x.min(b.x), a.y.min(b.y)),
        point(a.x.max(b.x), a.y.max(b.y)),
    )
}

enum Drag {
    Create {
        kind: String,
        saved: Option<Arc<Saved>>,
        initial: Pos,
        press: Pos,
    },
    Move(GroupMove),
    Marquee {
        anchor: Pos,
        kept: HashSet<String>,
    },
    Pan {
        offset: Pos,
    },
    Wire {
        again: bool,
    },
    Jack {
        socket: Socket,
        press: Pos,
    },
    Control(Box<controls::ControlDrag>),
    Item {
        level: usize,
        first: usize,
        count: usize,
        press: Pixels,
    },
}

#[derive(Clone, Copy)]
struct CardData<'a> {
    id: &'a str,
    spec: &'a gemma::Interface,
    display: Option<&'a display::Display>,
    layout: &'a CardLayout,
}

impl CardData<'_> {
    fn role(&self, input: &str) -> gemma::Role {
        self.display
            .and_then(|display| display.role(input))
            .unwrap_or_else(|| self.spec.role(input))
    }
}

pub fn remember() {
    sources::remember_program();
    gemma::Kit::shipped();
}

pub fn release() {
    sources::release();
}

pub fn project_root() -> std::path::PathBuf {
    sources::Paths::local().root
}

pub fn graph(path: &std::path::Path) -> Result<gemma::Graph, String> {
    Ok(workspace::Workspace::read(path)?.graph)
}

pub struct Editor {
    worker: Worker,
    focus: FocusHandle,
    layouts: HashMap<String, CardLayout>,
    library_layouts: HashMap<String, CardLayout>,
    measure_layout: bool,
    crowded: bool,
    typography: layout::Typography,
    positions: HashMap<String, Pos>,
    placed: HashMap<String, Pos>,
    order: Vec<String>,
    selected: HashSet<String>,
    selected_wire: Option<Connection>,
    hovered_wire: Option<Connection>,
    hovered_port: Option<Socket>,
    port_entered: std::time::Instant,
    controls: controls::Controls,
    hands: view::Hands,
    cursor: wrap::Cursor,
    camera: Camera,
    viewport: workspace::Viewport,
    levels: groups::Levels,
    held_key: held_key::HeldKey,
    history: history::History,
    cables: cable::Cables,
    canvas: view::Canvas,
    drag: Option<Drag>,
    wire_source: Option<WireSource>,
    file_bar: gpui::Entity<view::FileBar>,
    gallery: gpui::Entity<view::Gallery>,
    browser: gpui::Entity<view::Browser>,
    picker: Option<Picker>,
    tray: view::Tray,
    popup: Option<view::Popup>,
    stash: view::Stash,
    warning_away: Option<String>,
    authoring: view::Authoring,
    files: files::Files,
    remembered: Option<std::path::PathBuf>,
    pointer: Pos,
    place: Option<Pos>,
    remark: Option<view::Remark>,
    inspector: Option<String>,
    film: Option<film::Film>,
    album: project_preview::Camera,
    faces: Arc<view::Faces>,
}

impl Editor {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::serve_profile(cx);
        motion::ask(cx);
        let mut editor = Self::with_worker(Worker::start(), window, cx);
        editor.rescan_stash(cx);
        if editor.file().is_none() {
            editor.browse(window, cx);
        }
        editor
    }

    pub fn filming(scenes: Vec<Scene>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let film = film::Film::new(scenes);
        let mut editor = Self::with_worker(Worker::start_scene(film.first()), window, cx);
        editor.film = Some(film);
        editor.roll(window, cx);
        editor
    }

    fn with_worker(
        (worker, mut events): (Worker, UnboundedReceiver<Reply>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        cx.observe_window_activation(window, |this, window, cx| {
            if !window.is_window_active() {
                this.held_key = Default::default();
                this.hands_off(cx);
                this.release_button(cx);
                if matches!(&this.drag, Some(Drag::Control(drag)) if drag.relative()) {
                    this.drag = None;
                }
            } else {
                this.rescan_stash(cx);
            }
        })
        .detach();
        cx.on_app_quit(|this, _| {
            this.drag = None;
            this.cursor = Default::default();
            gemma::sound::end();
            this.worker.devices.play(false);
            async {}
        })
        .detach();
        cx.on_release(|this, _| this.worker.part()).detach();
        cx.spawn_in(window, async move |this, cx| {
            while let Some(reply) = events.next().await {
                match this
                    .update_in(cx, |editor, window, cx| {
                        let _span = gemma::profiler::span("main thread: reply");
                        let setting = matches!(&reply,
                            Reply::Edited(Edited { checked, error: None, layout: None, .. }) if !checked.is_empty()
                        );
                        let change = editor.receive(reply, cx);
                        let more = editor.worker.dispatch_controls();
                        editor.show(change, setting && more, window, cx);
                        editor
                            .advance_files(cx)
                            .map(|arrival| editor.turn_to(*arrival, window, cx))
                    }) {
                    Ok(None) => (),
                    Ok(Some(next)) => events = next,
                    Err(_) => return,
                }
            }
            let _ = this.update(cx, |editor, cx| {
                if !editor.worker.stopped() {
                    let reason = "Gemma's engine crashed. Open the project again to go on.";
                    let _ = editor.worker.receive(Reply::Failed(reason.into()));
                }
                editor.canvas.owe_all();
                cx.notify();
            });
        })
        .detach();
        Self {
            worker,
            focus,
            selected: HashSet::new(),
            selected_wire: None,
            hovered_wire: None,
            hovered_port: None,
            port_entered: std::time::Instant::now(),
            controls: Default::default(),
            hands: Default::default(),
            cursor: Default::default(),
            layouts: HashMap::new(),
            library_layouts: HashMap::new(),
            measure_layout: false,
            crowded: false,
            typography: layout::Typography::new(window),
            positions: HashMap::new(),
            placed: HashMap::new(),
            order: Vec::new(),
            camera: Camera::default(),
            viewport: Default::default(),
            levels: Default::default(),
            held_key: Default::default(),
            history: Default::default(),
            cables: Default::default(),
            canvas: view::Canvas::new(cx),
            drag: None,
            wire_source: None,
            file_bar: Self::new_file_bar(window, cx),
            gallery: Self::new_gallery(window, cx),
            browser: Self::new_browser(window, cx),
            picker: None,
            tray: view::Tray::new(window, cx),
            popup: None,
            stash: Default::default(),
            warning_away: None,
            authoring: view::Authoring::new(window, cx),
            files: Default::default(),
            remembered: None,
            pointer: Pos::default(),
            place: None,
            remark: None,
            inspector: None,
            film: None,
            album: Default::default(),
            faces: Default::default(),
        }
    }

    fn effect(&self, reply: &Reply) -> Change {
        let (old, before) = (&self.worker.previews, &self.worker.snapshot);
        let (new, status) = match reply {
            Reply::Frame(Ok((frame, status))) => (frame, status),
            Reply::Layout {
                result: Ok(frame), ..
            } => (frame, &self.worker.status),
            Reply::Edited(Edited {
                snapshot,
                checked,
                library: None,
                layout: None,
                package: None,
                added: None,
                ..
            }) if !checked.is_empty()
                && snapshot.graph.connections == before.graph.connections
                && snapshot.interfaces.keys().eq(before.interfaces.keys()) =>
            {
                let specs = snapshot.interfaces.iter();
                let changed = specs.filter(|(id, spec)| before.interfaces[*id] != **spec);
                let ids = changed.map(|(id, _)| id).chain(checked);
                return Change::Cards(ids.cloned().collect());
            }
            Reply::Ahead(face) => {
                let ids = face.displays.iter().flat_map(|displays| displays.keys());
                return Change::Cards(ids.cloned().collect());
            }
            _ => return Change::All,
        };
        let same = |id: &String| {
            let shown = old.displays.get(id).zip(new.displays.get(id));
            shown.is_none_or(|(a, b)| std::sync::Arc::ptr_eq(a, b))
                && old.errors.get(id) == new.errors.get(id)
        };
        let mut ids: HashSet<_> = (new.displays.keys())
            .chain(old.errors.keys())
            .chain(new.errors.keys())
            .filter(|id| !same(id))
            .chain(self.worker.scrubbed())
            .cloned()
            .collect();
        let mut groups = self.group_cards().peekable();
        if groups.peek().is_some() && (old.flowing != new.flowing || old.errors != new.errors) {
            ids.extend(groups.map(str::to_owned));
        }
        if !ids.is_empty() {
            Change::Cards(ids)
        } else if old.flowing != new.flowing
            || old.sample != new.sample
            || !self.worker.status.looks_like(status)
            || self.shows_menu() && self.worker.status.position != status.position
        {
            Change::Panels
        } else {
            Change::Nothing
        }
    }

    fn receive(&mut self, mut reply: Reply, cx: &mut Context<Self>) -> Change {
        if self.worker.obsolete(&reply) {
            let _ = self.worker.receive(reply);
            return Change::Nothing;
        }
        if let Reply::Ahead(face) = &reply
            && !self.worker.leads(face)
        {
            let _ = self.worker.receive(reply);
            return Change::Nothing;
        }
        if let Reply::Opened(number, result) = reply {
            self.files.arrive(&self.worker, number, result);
            cx.notify();
            return Change::Nothing;
        }
        if let Reply::Learned(target, control) = reply {
            self.learned(&target, control, cx);
            return Change::Nothing;
        }
        if let Reply::Sent(controls) = reply {
            return self.flash(controls, cx);
        }
        self.files.hear(&reply);
        if matches!(reply, Reply::SourcesChanged(_)) {
            self.authoring.follow_files(cx);
        }
        if matches!(reply, Reply::Disk(_, workspace::Event::Saved(..))) {
            let state = |editor: &Self| (editor.unsaved(), editor.worker.save_error.clone());
            let before = state(self);
            let _ = self.worker.receive(reply);
            self.picture_later(cx);
            return if state(self) == before {
                Change::Nothing
            } else {
                Change::Panels
            };
        }
        if matches!(
            reply,
            Reply::Scrub(..)
                | Reply::Disk(..)
                | Reply::RestoreFailed(_)
                | Reply::SourcesChanged(_)
                | Reply::ReloadStatus(_)
                | Reply::ReloadAgain
                | Reply::SimulationDue
                | Reply::Nudge
                | Reply::Transport(_)
        ) {
            let change = match reply {
                Reply::SimulationDue | Reply::SourcesChanged(_) | Reply::Nudge => Change::Nothing,
                Reply::Transport(_) => Change::Panels,
                Reply::Scrub(..) => Change::Cards(HashSet::new()),
                _ => Change::All,
            };
            let disk = matches!(reply, Reply::Disk(..));
            let _ = self.worker.receive(reply);
            if disk {
                self.picture_later(cx);
            }
            return match change {
                Change::Cards(_) => {
                    Change::Cards(self.worker.scrubbed().cloned().into_iter().collect())
                }
                change => change,
            };
        }
        let mut change = self.effect(&reply);
        let first_run = matches!(
            reply,
            Reply::Ready {
                first_run: true,
                ..
            }
        );
        let restored = match &mut reply {
            Reply::Ready {
                workspace: Ok(layout),
                ..
            }
            | Reply::Canvas(layout)
            | Reply::Edited(Edited {
                layout: Some((layout, _)),
                ..
            }) => Some(std::mem::take(layout)),
            _ => None,
        };
        let former = restored.as_ref().map(|_| self.before_file());
        let mut landing = None;
        if let Reply::Edited(edited) = &reply {
            let done = edited.error.is_none();
            if self.worker.travels() {
                landing = self.arrive(done);
                change = Change::All;
            } else if done {
                self.record_edit(&edited.snapshot);
            }
        }
        let save = match &reply {
            Reply::Edited(edited) => edited.layout.is_none() && edited.error.is_none(),
            _ => first_run,
        };
        let library_changed = match &reply {
            Reply::Edited(edited) => edited.library.is_some(),
            reply => matches!(reply, Reply::Ready { .. } | Reply::Ui { .. }),
        };
        let mut published = None;
        if let Reply::Edited(Edited {
            library: Some(next),
            ..
        }) = &reply
        {
            published = next.iter().find_map(|(kind, definition)| {
                (definition.listed && !self.worker.library.contains_key(kind)).then(|| kind.clone())
            });
            for (kind, definition) in &self.worker.library {
                if let Some(moved) = next.get(kind).filter(|other| other.stem != definition.stem) {
                    self.history.rename(&definition.stem, &moved.stem);
                }
                if !next
                    .get(kind)
                    .is_some_and(|other| std::sync::Arc::ptr_eq(other, definition))
                {
                    self.library_layouts.remove(kind);
                }
            }
        }
        let package = matches!(&reply, Reply::Edited(e) if e.package.is_some());
        let submitted = self.worker.publishing();
        let stopped = self.worker.submission_stopped(&reply);
        let updates = match &reply {
            Reply::Frame(Ok((frame, _)))
            | Reply::Layout {
                result: Ok(frame), ..
            } => Some(&frame.displays),
            Reply::Edited(Edited { faces, .. }) => Some(faces),
            Reply::Ui { displays, .. } => Some(displays),
            Reply::Ahead(face) => face.displays.as_ref(),
            _ => None,
        };
        let mut changed = HashSet::new();
        let full_layout = match &reply {
            Reply::Edited(Edited {
                snapshot,
                checked,
                library: None,
                layout: None,
                ..
            }) if !checked.is_empty() => {
                changed.extend(checked.iter().cloned());
                for (id, spec) in &snapshot.interfaces {
                    if self.worker.snapshot.interfaces.get(id).is_none_or(|old| {
                        !old.inputs.keys().eq(spec.inputs.keys())
                            || !old.outputs.keys().eq(spec.outputs.keys())
                            || old.variadic != spec.variadic
                    }) {
                        changed.insert(id.clone());
                    }
                }
                false
            }
            Reply::Ready { .. } | Reply::Edited(_) | Reply::Canvas(_) => true,
            _ => false,
        };
        if let Reply::Ui { library, .. } = &reply {
            let same_header = |kind: &str| {
                self.worker
                    .library
                    .get(kind)
                    .zip(library.get(kind))
                    .is_some_and(|(old, new)| {
                        old.metadata.name == new.metadata.name
                            && old.metadata.housing == new.metadata.housing
                    })
            };
            for node in &self.worker.snapshot.graph.nodes {
                if !same_header(&node.kind) {
                    changed.insert(node.id.clone());
                }
            }
            self.library_layouts.retain(|kind, _| {
                same_header(kind)
                    && self.worker.library[kind]
                        .display
                        .same_layout(&library[kind].display)
            });
        }
        if let Some(updates) = updates {
            for (id, next) in updates {
                let previous = self.worker.previews.displays.get(id);
                if previous.is_some_and(|prev| std::sync::Arc::ptr_eq(prev, next)) {
                    continue;
                }
                if previous.is_none_or(|prev| !prev.same_layout(next)) {
                    changed.insert(id.clone());
                }
            }
        }
        let (mut pasted, mut fitted, note) = match &mut reply {
            Reply::Edited(e) => (e.pasted.take(), e.fitted.take(), e.note.take()),
            Reply::Ready { note, .. } => (None, None, note.take()),
            _ => (None, None, None),
        };
        if let Reply::Edited(Edited { moved, .. }) = &mut reply
            && let Some((from, to)) = moved.take().map(|moved| *moved)
        {
            self.move_drafts(&from, &to, cx);
        }
        let mut dissolved = Vec::new();
        let mut grouped = None;
        let mut named = None;
        if let Reply::Edited(Edited {
            snapshot,
            added,
            port,
            error,
            ..
        }) = &reply
        {
            self.follow_ports(&snapshot.graph);
            if restored.is_none() && landing.is_none() {
                self.cable_edit(snapshot, error.is_none());
                dissolved = self.dissolved(snapshot);
            }
            grouped = (added.clone()).filter(|(id, _)| snapshot.graph.group(id).is_some());
            named = port.as_deref().cloned();
            if let Some(Picker::Swap(id)) = &self.picker
                && !snapshot.interfaces.contains_key(id)
            {
                self.picker = None;
            }
            self.order.retain(|id| snapshot.interfaces.contains_key(id));
            for places in [&mut self.positions, &mut self.placed] {
                places.retain(|id, _| snapshot.interfaces.contains_key(id));
            }
            let open = self.levels.groups().next_back();
            self.selected.retain(|id| {
                snapshot.interfaces.contains_key(id) && snapshot.routes.home(id) == open
            });
            if added.is_some()
                || self
                    .selected_wire
                    .as_ref()
                    .is_some_and(|wire| !snapshot.graph.connections.contains(wire))
            {
                self.selected_wire = None;
            }
            self.controls
                .dark
                .retain(|target, _| snapshot.interfaces.contains_key(&target.node));
            self.controls
                .expanded
                .retain(|target| snapshot.interfaces.contains_key(&target.node));
            if let Some(source) = &self.wire_source
                && match source {
                    WireSource::Output(_) => !source.socket().stands(snapshot),
                    WireSource::EmptyInput(to) => {
                        !source.socket().stands(snapshot)
                            || snapshot.graph.connections.iter().any(|w| w.to == *to)
                    }
                    WireSource::Move(wire) => !snapshot.graph.connections.contains(wire),
                }
            {
                self.cancel_wire();
            }
            if let Some(pasted) = &mut pasted {
                self.add_layout(std::mem::take(&mut pasted.layout));
            }
            if let Some(fitted) = &mut fitted {
                self.add_layout(std::mem::take(&mut fitted.layout));
                if let Some((id, at)) = fitted.arrival() {
                    self.arrived(id, at);
                }
            }
            if let Some((id, position)) = added {
                self.arrived(id, *position);
                self.positions.insert(id.clone(), *position);
                self.order.push(id.clone());
                if snapshot.routes.home(id) == self.open_group() {
                    self.selected = HashSet::from([id.clone()]);
                }
            }
        }
        let edited = matches!(reply, Reply::Edited(_));
        let result = self.worker.receive(reply);
        if let Some(landing) = &landing {
            self.place_trip(landing);
        }
        self.check_levels();
        if package {
            self.package_result(cx);
        }
        if stopped {
            self.resume_draft(cx);
        } else if submitted {
            self.finish_submission(result.map_err(String::from), published, cx);
        } else if let Err(refusal) = result {
            self.refuse(refusal);
            cx.notify();
        } else if edited && self.turning() {
            self.dismiss_remark(cx);
        }
        if edited || library_changed || restored.is_some() {
            self.picture_later(cx);
        }
        if library_changed {
            self.tray.restale();
            self.library_layouts
                .retain(|kind, _| self.worker.library.get(kind).is_some_and(|t| t.listed));
            for (kind, t) in &self.worker.library {
                if !t.listed || self.library_layouts.contains_key(kind) {
                    continue;
                }
                let layout = CardLayout::measured(
                    kind,
                    &t.interface,
                    &t.display.widgets,
                    &HashSet::new(),
                    &t.metadata.name,
                    &|label, role| self.typography.width(label, role),
                )
                .with_housing(t.metadata.housing);
                self.measure_layout |= layout.needs_measurement();
                self.library_layouts.insert(kind.clone(), layout);
            }
            self.meet_faces();
        }
        let refresh_ports = edited || restored.is_some();
        if let Some(layout) = restored {
            self.restore_layout(layout);
            if let Some(former) = former {
                self.record_file(former);
            }
            if first_run {
                self.selected.extend(self.order.last().cloned());
            }
        }
        if let Some(note) = note {
            self.say(self.place.filter(|_| edited), note, cx);
        }
        if refresh_ports {
            self.controls
                .closed
                .retain(|socket| socket.can_close(&self.worker.snapshot));
        }
        if full_layout {
            self.relayout();
        } else if !changed.is_empty() {
            self.relayout_cards(Some(&changed));
        }
        for group in dissolved {
            self.place_contents(group);
        }
        if let Some((id, center)) = grouped {
            self.place_group(&id, center);
        }
        if let Some(pasted) = pasted {
            self.settle_paste(*pasted);
        }
        if let Some(fitted) = fitted {
            self.settle_fit(*fitted);
        }
        if let Some(port) = named {
            self.begin_port_name(&port);
        }
        if let Some(landing) = landing {
            self.show_trip(landing);
        }
        if self.part_cards() {
            change = Change::All;
        }
        if save && (!package || library_changed) {
            self.save_workspace();
        }
        if full_layout || !changed.is_empty() {
            self.update_hover();
        }
        if let Change::Cards(ids) = &mut change
            && !changed.is_empty()
        {
            ids.extend(self.group_cards().map(str::to_owned));
            ids.extend(changed);
        }
        change
    }

    fn relayout(&mut self) {
        self.relayout_cards(None);
    }

    fn relayout_cards(&mut self, changed: Option<&HashSet<String>>) {
        self.layouts
            .retain(|id, _| self.worker.snapshot.interfaces.contains_key(id));
        for node in &self.worker.snapshot.graph.nodes {
            let id = &node.id;
            let Some(spec) = self.worker.snapshot.interfaces.get(id) else {
                continue;
            };
            if changed.is_some_and(|set| !set.contains(id)) {
                continue;
            }
            let displays = &self.worker.previews.displays;
            let widgets = displays.get(id).map_or(&[][..], |d| &d.widgets);
            for widget in widgets {
                let display::Widget::Details {
                    id: key,
                    label,
                    children,
                    components: true,
                } = widget
                else {
                    continue;
                };
                if self.patched(id, children) {
                    let target = layout::details_target(id, key, label);
                    if self.controls.expanded.insert(target.clone())
                        && self
                            .controls
                            .pull
                            .as_ref()
                            .is_some_and(|p| p.target == target)
                    {
                        self.controls.pull = None;
                    }
                }
            }
            let mut layout = self.measured(node, spec, self.openings(id));
            self.cables.reserve_rows(id, &mut layout);
            self.measure_layout |= layout.needs_measurement();
            self.canvas.owe([id.clone()]);
            self.crowded |= lay_out(&mut self.layouts, id.clone(), layout);
        }
        for group in &self.worker.snapshot.graph.groups {
            let spare = |input, caption| Some(layout::Spare { input, caption });
            for (id, title, window, spare) in [
                (group.id.clone(), group.name.as_str(), true, None),
                (
                    group.inlet(),
                    "Inputs",
                    false,
                    spare(false, view::ADD_INPUT),
                ),
                (
                    group.outlet(),
                    "Outputs",
                    false,
                    spare(true, view::ADD_OUTPUT),
                ),
            ] {
                if changed.is_some_and(|set| !set.contains(&id)) {
                    continue;
                }
                let spec = &self.worker.snapshot.interfaces[&id];
                let width = |label: &str, role| self.typography.width(label, role);
                let mut layout = CardLayout::terminals(spec, title, window, spare, &width);
                self.cables.reserve_rows(&id, &mut layout);
                self.canvas.owe([id.clone()]);
                self.crowded |= lay_out(&mut self.layouts, id, layout);
            }
        }
    }

    fn widgets(&self, id: &str) -> &[display::Widget] {
        let displays = &self.worker.previews.displays;
        displays.get(id).map_or(&[][..], |display| &display.widgets)
    }

    fn measured<'a>(
        &'a self,
        node: &'a gemma::Node,
        spec: &'a gemma::Interface,
        openings: impl Into<layout::Openings<'a>>,
    ) -> CardLayout {
        let definition = self.worker.library.get(&node.kind);
        let title = definition.map_or(node.kind.as_str(), |t| t.metadata.name.as_str());
        let housing = definition.map(|t| t.metadata.housing).unwrap_or_default();
        let openings: layout::Openings = openings.into();
        let width = |label: &str, role| self.typography.width(label, role);
        let widgets = self.widgets(&node.id);
        CardLayout::measured(&node.id, spec, widgets, openings, title, &width).with_housing(housing)
    }

    fn shut_card(&self, id: &str) -> Option<CardLayout> {
        let mut nodes = self.worker.snapshot.graph.nodes.iter();
        let node = nodes.find(|node| node.id == id)?;
        let held = self.widgets(id).iter().filter_map(|widget| match widget {
            display::Widget::Details {
                id: key,
                label,
                children,
                components: true,
            } if self.patched(id, children) => Some(layout::details_target(id, key, label)),
            _ => None,
        });
        let held = held.collect();
        let spec = self.worker.snapshot.interfaces.get(id)?;
        Some(self.measured(node, spec, &held))
    }

    fn card_data<'a>(&'a self, id: &'a str) -> CardData<'a> {
        CardData {
            id,
            spec: &self.worker.snapshot.interfaces[id],
            display: self.worker.previews.displays.get(id).map(|d| &**d),
            layout: &self.layouts[id],
        }
    }

    fn library_card<'a>(&'a self, kind: &'a str) -> Option<CardData<'a>> {
        let definition = self.worker.library.get(kind)?;
        Some(CardData {
            id: kind,
            spec: &definition.interface,
            display: Some(&definition.display),
            layout: self.library_layouts.get(kind)?,
        })
    }

    fn socket_point(&self, endpoint: &Endpoint, input: bool) -> Pos {
        self.try_socket_point(endpoint, input)
            .expect("connected port in current graph")
    }

    fn node_at(&self, p: Pos) -> Option<(&str, Option<Socket>)> {
        for id in self.order.iter().rev().filter(|id| self.here(id)) {
            let local = p - self.positions[id];
            let card = self.card_data(id);
            if !card.layout.footprint().contains(&local) {
                continue;
            }
            let spec = card.spec;
            let layout = &card.layout.ports;
            for (input, ports) in [(true, &spec.inputs), (false, &spec.outputs)] {
                let ghosts = spec.variadic.keys().filter(|_| input);
                let spare = card.layout.has_spare(spec, input).then_some(NEW_PORT);
                let names = ports.keys().chain(ghosts).map(String::as_str);
                for (i, port) in names.chain(spare).enumerate() {
                    if card.layout.hidden.contains(&(input, i)) {
                        continue;
                    }
                    let delta = local - layout.offset(input, i);
                    let add_port = i >= ports.len();
                    if delta.y.abs() > px(PORT_RADIUS) {
                        continue;
                    }
                    let holding = self
                        .wire_source
                        .as_ref()
                        .is_some_and(|w| input != w.from_input());
                    let inside = if add_port {
                        let edge = px(if holding {
                            cable::APPROACH
                        } else {
                            -PORT_RADIUS
                        });
                        if input {
                            delta.x >= edge && local.x < card.layout.bounds.size.width - px(INSET)
                        } else {
                            delta.x <= -edge && local.x >= px(INSET)
                        }
                    } else {
                        let attached = self.worker.snapshot.graph.connections.iter().any(|link| {
                            let end = if input { &link.to } else { &link.from };
                            end.node == *id && end.port == port
                        });
                        let (left, right) =
                            cable::Port::new(input, attached).hit_span(input, holding);
                        let right =
                            if input && spec.pinned_input(port) == Some(gemma::PinnedInput::Open) {
                                f32::from(card.layout.bounds.size.width) - INSET - layout.inset
                            } else {
                                right
                            };
                        (px(left)..=px(right)).contains(&delta.x)
                    };
                    if inside {
                        return Some((
                            id,
                            Some(Socket {
                                endpoint: Endpoint {
                                    node: id.clone(),
                                    port: port.to_owned(),
                                },
                                input,
                            }),
                        ));
                    }
                }
            }
            if card.layout.bounds.contains(&local) {
                return Some((id, None));
            }
        }
        None
    }

    fn card_bounds(&self, id: &str) -> Bounds<Pixels> {
        self.card_bounds_at(self.card_data(id), self.positions[id])
    }

    fn card_bounds_at(&self, card: CardData<'_>, position: Pos) -> Bounds<Pixels> {
        Bounds::new(
            self.camera.project(position),
            self.camera.project_size(card.layout.bounds.size),
        )
    }

    fn marquee(&self) -> Option<Bounds<Pixels>> {
        match self.drag {
            Some(Drag::Marquee { anchor, .. }) => {
                Some(selection_box(self.camera.project(anchor), self.pointer))
            }
            _ => None,
        }
    }

    fn marks(&self, id: &str, bounds: impl FnOnce() -> Bounds<Pixels>) -> bool {
        match (&self.drag, self.marquee()) {
            (Some(Drag::Marquee { kept, .. }), Some(rect)) => {
                kept.contains(id) || rect.intersects(&bounds())
            }
            _ => self.selected.contains(id),
        }
    }

    fn select_card(&mut self, id: &str, more: bool) {
        if !more {
            self.selected.clear();
        }
        self.selected.insert(id.to_owned());
        self.order.sort_by_key(|node| self.selected.contains(node));
    }

    fn pick_up(&mut self, source: WireSource) {
        self.hovered_port = None;
        let connections = &self.worker.snapshot.graph.connections;
        self.cables.pick_up(&source, connections, self.pointer);
        self.wire_source = Some(source);
        self.drag = Some(Drag::Wire { again: false });
    }

    fn adds(&self, socket: &Socket) -> Option<Edit> {
        let end = &socket.endpoint;
        if end.port == NEW_PORT {
            return Some(Edit::AddPort(end.node.clone()));
        }
        let spec = self.worker.snapshot.interfaces.get(&end.node)?;
        (socket.input && spec.variadic.contains_key(&end.port))
            .then(|| Edit::OpenInput(end.clone()))
    }

    fn cancel_wire(&mut self) {
        self.release_held();
        self.wire_source = None;
        if matches!(self.drag, Some(Drag::Wire { .. })) {
            self.drag = None;
        }
    }

    fn grips(&self, end: &Socket) -> bool {
        let held = self.wire_source.as_ref();
        held.is_some_and(|wire| wire.socket() == *end)
    }

    fn shut(&self, socket: &Socket) -> bool {
        self.controls.closed.contains(socket) || self.capped(socket)
    }

    fn capped(&self, socket: &Socket) -> bool {
        self.unused(socket) && !self.wired(socket)
    }

    fn unused(&self, socket: &Socket) -> bool {
        let spec = self.worker.snapshot.interfaces.get(&socket.endpoint.node);
        socket.input && spec.is_some_and(|spec| spec.unused.contains(&socket.endpoint.port))
    }

    fn wired(&self, socket: &Socket) -> bool {
        let wires = &self.worker.snapshot.graph.connections;
        wires.iter().any(|wire| wire.to == socket.endpoint)
    }

    fn toggle_port(&mut self, socket: Socket) {
        let mut ports = self.controls.closed.iter();
        if let Some(at) = ports.position(|port| *port == socket) {
            self.record_step("open port", None);
            self.controls.closed.remove(at);
        } else {
            self.record_step("close port", None);
            self.controls.closed.push(socket);
        }
        self.save_workspace();
    }

    fn complete_wire(&mut self, end: Socket, on_release: bool) {
        let Some(start) = self.wire_source.as_ref() else {
            return;
        };
        if self.shut(&end) {
            self.cancel_wire();
            return;
        }
        if end.input && start.original().is_some_and(|wire| wire.to == end.endpoint) {
            if !on_release {
                self.cancel_wire();
            }
            return;
        }
        if end.input == start.from_input() {
            self.refuse("Link an output to an input.");
            self.cancel_wire();
            return;
        }
        self.drop_head(&end.endpoint);
        let from = self.wire_source.take().unwrap();
        self.worker.queue(Edit::Connect(from, end.endpoint));
    }

    fn start(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.drag.is_some() || self.authoring.editing() {
            return;
        }
        self.settle_view();
        self.pointer = e.position;
        let p = self.camera.unproject(self.pointer);
        self.inspector = None;
        if e.button == MouseButton::Left {
            self.selected_wire = None;
        }
        if e.button == MouseButton::Middle {
            self.drag = Some(Drag::Pan { offset: p });
        } else if self.wire_source.is_some() {
            match self.node_at(p) {
                Some((_, Some(end))) if self.grips(&end) => {
                    self.drag = Some(Drag::Wire { again: true });
                }
                Some((_, Some(end))) => self.complete_wire(end, false),
                _ => self.cancel_wire(),
            }
        } else if let Some((id, socket)) = self.node_at(p) {
            let id = id.to_owned();
            if socket.is_none() && e.click_count == 2 && !e.modifiers.modified() {
                let view = window.viewport_size();
                if self.worker.snapshot.graph.group(&id).is_some() {
                    self.enter_group(&id, view);
                    cx.notify();
                    return;
                }
            }
            let more = socket.is_none() && e.modifiers.shift;
            if !self.selected.contains(&id) || socket.is_some() {
                self.select_card(&id, more);
            } else if more {
                self.selected.remove(&id);
            }
            if let Some(socket) = socket {
                if self.shut(&socket) {
                    cx.stop_propagation();
                    cx.notify();
                    return;
                }
                if self.adds(&socket).is_some() {
                    let press = self.pointer;
                    self.drag = Some(Drag::Jack { socket, press });
                    cx.notify();
                    return;
                }
                let source = if !socket.input {
                    Some(WireSource::Output(socket.endpoint))
                } else if let Some(wire) = self
                    .worker
                    .snapshot
                    .graph
                    .connections
                    .iter()
                    .find(|wire| wire.to == socket.endpoint)
                {
                    (!self.lifted(wire)).then(|| WireSource::Move(wire.clone()))
                } else if self
                    .worker
                    .pending_connections()
                    .any(|(start, end)| start.input_end(end) == &socket.endpoint)
                {
                    None
                } else {
                    Some(WireSource::EmptyInput(socket.endpoint))
                };
                if let Some(source) = source {
                    self.pick_up(source);
                }
            } else if self.selected.contains(&id)
                && self.layouts[&id]
                    .header
                    .contains(&(p - self.positions[&id]))
            {
                self.drag = Some(Drag::Move(GroupMove {
                    anchor: p,
                    origins: self
                        .selected
                        .iter()
                        .map(|id| (id.clone(), self.positions[id]))
                        .collect(),
                }));
            }
        } else if let Some(wire) = self.wire_at(e.position).cloned() {
            self.selected.clear();
            self.selected_wire = Some(wire);
        } else {
            let kept = if e.modifiers.shift {
                self.selected.clone()
            } else {
                HashSet::new()
            };
            self.drag = Some(Drag::Marquee { anchor: p, kept });
        }
        self.update_hover();
        cx.notify();
    }

    fn update_hover(&mut self) -> bool {
        let mut port = None;
        let mut wire = None;
        let launcher = Bounds::new(pos(ADD_INSET, ADD_INSET), size(px(ADD_SIZE), px(ADD_SIZE)));
        if self.drag.is_none()
            && self.wire_source.is_none()
            && self.picker.is_none()
            && !self.authoring.editing()
            && !launcher.contains(&self.pointer)
        {
            if let Some((_, socket)) = self.node_at(self.camera.unproject(self.pointer)) {
                port = socket;
            } else {
                wire = self.wire_at(self.pointer).cloned();
            }
        }
        let changed_port = self.hovered_port != port;
        if changed_port {
            self.port_entered = std::time::Instant::now();
            let sockets = [&self.hovered_port, &port].into_iter().flatten();
            self.canvas.owe(sockets.map(|s| s.endpoint.node.clone()));
        }
        let repaint =
            changed_port || self.hovered_wire.is_some() || wire.is_some() || self.touches_others();
        self.hovered_port = port;
        self.hovered_wire = wire;
        repaint
    }

    fn reveal_components(&mut self) {
        let Some(source) = self
            .wire_source
            .as_ref()
            .filter(|w| !w.from_input())
            .map(WireSource::anchor)
        else {
            return;
        };
        let pointer = self.camera.unproject(self.pointer);
        let Some((id, None)) = self.node_at(pointer) else {
            return;
        };
        let Some(shape) = self
            .worker
            .snapshot
            .interfaces
            .get(&source.node)
            .and_then(|s| s.outputs.get(&source.port))
        else {
            return;
        };
        let card = self.card_data(id);
        let Some(display) = card.display else { return };
        let local = pointer - self.positions[id];
        let target = display
            .widgets
            .iter()
            .zip(&card.layout.widgets)
            .find_map(|(widget, rect)| {
                let display::Widget::Details {
                    id: name,
                    label,
                    children,
                    components: true,
                } = widget
                else {
                    return None;
                };
                if !rect.children.is_empty() {
                    return None;
                }
                let over = rect.bounds.contains(&local)
                    || card.layout.colors.iter().any(|(c, bounds)| {
                        bounds.contains(&local)
                            && name.as_deref() == Some(&format!("components:{}", c.binding))
                    });
                let accepts = over
                    && children.iter().any(|child| {
                        let display::Widget::Ports {
                            input: Some(key), ..
                        } = child
                        else {
                            return false;
                        };
                        card.spec
                            .inputs
                            .get(key)
                            .is_some_and(|port| port.takes(shape))
                    });
                accepts.then(|| layout::details_target(id, name, label))
            });
        if let Some(target) = target {
            self.slide_section(target, 0., true);
        }
    }

    fn hover(&mut self, e: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.pointer = e.position;
        let held = self.drag.is_some() || self.wire_source.is_some();
        if !held && self.picker.is_none() && self.update_hover() {
            self.redraw(cx);
        }
    }

    fn motion(&mut self, e: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        let held = self.drag.is_some() || self.wire_source.is_some();
        if !held || self.picker.is_some() || self.authoring.editing() {
            return;
        }
        self.pointer = e.position;
        if let Some(Drag::Jack { socket, press }) = &self.drag
            && (self.pointer - *press).magnitude() >= 3.
        {
            let end = socket.endpoint.clone();
            self.pick_up(if socket.input {
                WireSource::EmptyInput(end)
            } else {
                WireSource::Output(end)
            });
            cx.notify();
        }
        self.reveal_components();
        match &self.drag {
            Some(Drag::Control(drag)) => {
                let mut drag = drag.clone();
                let pointer = if e.dragging() && drag.relative() {
                    drag.travel.motion(
                        e.position,
                        matches!(drag.gesture, controls::Gesture::Rotary { .. }),
                        window,
                        cx,
                    )
                } else {
                    e.position
                };
                let typing = self.controls.entry.is_some();
                self.update_control(&mut drag, pointer, e.modifiers.shift);
                let node = drag.gesture.target().node.clone();
                let ahead = drag.gesture.shows_ahead();
                self.drag = Some(Drag::Control(drag));
                if typing == self.controls.entry.is_some() {
                    self.canvas.owe([node]);
                    if ahead {
                        self.redraw(cx);
                    } else {
                        self.ask(window, cx);
                    }
                    return;
                }
            }
            Some(Drag::Move(_)) => self.move_selection(),
            Some(Drag::Pan { offset }) => {
                self.camera.pan = self.pointer - *offset * self.camera.scale()
            }
            &Some(Drag::Item {
                level,
                first,
                count,
                press,
            }) => {
                let steps = f32::from(self.pointer.x - press) * (count as f32 / 300.).max(0.125);
                let item = (first as f32 + steps).clamp(0., count as f32 - 1.) as usize;
                self.pick(level, item);
                self.ask(window, cx);
                return;
            }
            _ => (),
        }
        self.redraw(cx);
    }

    fn finish(&mut self, e: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.act_at(e.position);
        if e.button == MouseButton::Left {
            self.release_button(cx);
        }
        if self.authoring.editing() {
            return;
        }
        let button = match self.drag {
            Some(Drag::Pan { .. }) => MouseButton::Middle,
            _ => MouseButton::Left,
        };
        if e.button != button {
            return;
        }
        self.pointer = e.position;
        if self.marquee().is_some() {
            let cards = self.order.iter();
            let cards = cards.filter(|id| self.here(id) && self.marks(id, || self.card_bounds(id)));
            self.selected = cards.cloned().collect();
        }
        self.move_selection();
        let Some(drag) = self.drag.take() else { return };
        if let Drag::Move(group) = &drag {
            self.record_move(group);
        }
        if matches!(drag, Drag::Move(_) | Drag::Wire { .. }) {
            self.save_workspace();
        }
        let view = window.viewport_size();
        if e.position.x >= px(0.)
            && e.position.x < view.width
            && e.position.y >= px(0.)
            && e.position.y < view.height
        {
            match drag {
                Drag::Control(control) => self.finish_control(*control, e.position),
                Drag::Create {
                    kind,
                    saved,
                    initial,
                    press,
                } => {
                    let position = self.drop_position(&kind, initial, press);
                    self.let_go(position);
                    if position == initial {
                        self.reveal_new(&kind, position, view);
                    }
                    self.add_node(kind, saved, position);
                }
                Drag::Wire { again } => {
                    let under = self.node_at(self.camera.unproject(self.pointer));
                    let end = under.and_then(|(_, end)| end);
                    let back = end.as_ref().is_some_and(|end| self.grips(end));
                    let shut = end.as_ref().is_some_and(|end| self.shut(end));
                    if let Some(end) = self.target_port() {
                        self.complete_wire(end, true);
                    } else if again && back || shut {
                        self.cancel_wire();
                    }
                }
                Drag::Jack { socket, .. } => {
                    if let Some(edit) = self.adds(&socket) {
                        self.worker.queue(edit);
                    }
                }
                _ => (),
            }
        }
        self.update_hover();
        cx.notify();
    }

    fn right_click(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        if self.authoring.editing() {
            return;
        }
        if self.wire_source.is_some() {
            self.cancel_wire();
        } else if self.drag.is_none() {
            let edit = match self.node_at(self.camera.unproject(e.position)) {
                Some((_, Some(socket))) if socket.endpoint.port == NEW_PORT => return,
                Some((_, Some(socket))) if self.unused_port(&socket) => {
                    Edit::RemovePort(socket.endpoint)
                }
                Some((_, Some(socket))) if self.capped(&socket) => return,
                Some((_, Some(socket))) if socket.can_close(&self.worker.snapshot) => {
                    if self.worker.pending_connections().any(|(source, target)| {
                        let end = if socket.input {
                            source.input_end(target)
                        } else if source.from_input() {
                            target
                        } else {
                            source.anchor()
                        };
                        *end == socket.endpoint
                    }) {
                        return;
                    }
                    self.toggle_port(socket);
                    cx.notify();
                    return;
                }
                Some((id, Some(socket))) if socket.input => {
                    let spec = &self.worker.snapshot.interfaces[id];
                    if spec.variadic.contains_key(&socket.endpoint.port) {
                        return;
                    }
                    if spec.pinned_input(&socket.endpoint.port).is_some()
                        || spec.removable_item(&socket.endpoint.port)
                    {
                        Edit::RemoveInput(socket.endpoint)
                    } else {
                        Edit::Disconnect(socket)
                    }
                }
                Some((_, Some(socket))) => Edit::Disconnect(socket),
                Some((_, None)) if self.controls.claims_press => return,
                Some((id, None)) => {
                    let id = id.to_owned();
                    return self.open_card_menu(&id, e.position, window, cx);
                }
                None => {
                    let Some(wire) = self.wire_at(e.position) else {
                        return self.open_canvas_menu(e.position, window, cx);
                    };
                    Edit::Disconnect(Socket {
                        endpoint: wire.to.clone(),
                        input: true,
                    })
                }
            };
            self.worker.queue(edit);
        }
        cx.notify();
    }

    fn add_node(&mut self, kind: String, saved: Option<Arc<Saved>>, at: Pos) {
        let canvas = self.open_group().map(str::to_owned);
        self.worker.queue(match (saved, canvas) {
            (Some(saved), canvas) => {
                let goal = Goal::Add { canvas, kind, at };
                Edit::Fit(Box::new(Fit { saved, goal }))
            }
            (None, Some(group)) => Edit::AddTo(group, kind, at),
            (None, None) => Edit::Add(kind, at),
        });
    }

    fn delete(&mut self) {
        if matches!(self.drag, Some(Drag::Marquee { .. })) {
            return;
        }
        self.controls.entry = None;
        let held = self.wire_source.clone();
        self.cancel_wire();
        self.end_drag();
        if let Some(held) = held {
            if let Some(wire) = held.original() {
                self.worker.queue(Edit::Disconnect(Socket {
                    input: true,
                    endpoint: wire.to.clone(),
                }));
            }
        } else if let Some(wire) = self.selected_wire.take() {
            self.worker.queue(Edit::Disconnect(Socket {
                input: true,
                endpoint: wire.to,
            }));
        } else if !self.selected.is_empty() {
            let cards = self.selected.iter().filter(|id| !self.is_panel(id));
            let cards: HashSet<_> = cards.cloned().collect();
            if cards.is_empty() {
                self.refuse("Inputs and Outputs stay with their group.");
            } else {
                self.worker.queue(Edit::Delete(cards));
            }
        }
    }
}

#[cfg(test)]
mod camera_tests {
    use super::*;

    fn close(a: Pos, b: Pos) {
        let d = a - b;
        assert!(
            d.x.abs() < px(0.001) && d.y.abs() < px(0.001),
            "{a:?} != {b:?}"
        );
    }

    #[test]
    fn picker_places_cards_in_view_and_avoids_occupied_space() {
        let view = size(px(1180.), px(760.));
        for log_zoom in [-2., -0.5, 0.] {
            let camera = Camera {
                pan: pos(513., -89.),
                log_zoom,
            };
            let footprint = Bounds::new(pos(-62., 0.), size(px(FALLBACK_WIDTH + 99.), px(184.)));
            let middle = snap_to_grid(camera.unproject(view.center()) - footprint.center());
            let mut occupied = vec![];
            while occupied.len() < 9
                && let Some(origin) =
                    placement::place_in_view(camera, view, footprint, &occupied, middle)
            {
                assert_eq!(origin, snap_to_grid(origin));
                let card = footprint + origin;
                let next = Bounds::new(camera.project(card.origin), camera.project_size(card.size));
                if occupied.is_empty() {
                    let delta = next.center() - view.center();
                    assert!(delta.x.abs().max(delta.y.abs()) <= px(GRID * camera.scale() / 2.));
                }
                assert!(occupied.iter().all(|other| !other.intersects(&card)));
                assert!(next.is_contained_within(&placement::window(view)));
                occupied.push(card);
            }
            assert_eq!(occupied.len(), if log_zoom < 0. { 9 } else { 3 });
        }
    }

    #[test]
    fn fingers_move_the_canvas_and_a_wheel_zooms() {
        let pointer = pos(300., 200.);
        let none = [false, false];
        let shift = [true, false];
        let zoom = [false, true];
        let fingers = |x, y| ScrollDelta::Pixels(pos(x, y));
        let wheel = |x, y| ScrollDelta::Lines(point(x, y));
        for (scroll, held, pan) in [
            (fingers(7., -5.), none, Some(pos(7., -5.))),
            (fingers(7., -5.), shift, Some(pos(2., 0.))),
            (fingers(0., 5.), zoom, None),
            (wheel(0., 3.), none, None),
            (wheel(0., 3.), zoom, None),
            (wheel(0., 3.), shift, Some(pos(84., 0.))),
            (wheel(-3., 0.), none, Some(pos(-84., 0.))),
        ] {
            let before = Camera {
                pan: pos(35., -62.),
                log_zoom: 0.5,
            };
            let mut camera = before;
            let fixed = camera.unproject(pointer);
            let zoomed = camera.scroll(pointer, scroll, held, -2.);
            assert_eq!(zoomed, pan.is_none(), "{scroll:?} {held:?}");
            if let Some(pan) = pan {
                assert_eq!(camera.log_zoom, before.log_zoom);
                close(camera.pan, before.pan + pan);
            } else {
                assert!(camera.log_zoom > before.log_zoom);
                close(camera.unproject(pointer), fixed);
            }
        }
    }

    #[test]
    fn snap_uses_nearest_grid_point_on_both_sides_of_the_origin() {
        assert_eq!(snap_to_grid(pos(-10.9, 10.9)), Pos::default());
        assert_eq!(snap_to_grid(pos(-11.1, 11.1)), pos(-22., 22.));
        assert_eq!(snap_to_grid(pos(65., -45.)), pos(66., -44.));
    }

    #[test]
    fn marquee_selects_partially_covered_cards_in_all_drag_directions() {
        let card = |x, y| Bounds::new(pos(x, y), size(px(FALLBACK_WIDTH), px(146.)));
        let cards = [card(107., 193.), card(107., 421.), card(583., 291.)];
        for (a, b) in [
            (pos(230., 250.), pos(400., 500.)),
            (pos(400., 250.), pos(230., 500.)),
        ] {
            for rect in [selection_box(a, b), selection_box(b, a)] {
                assert_eq!(
                    cards.map(|card| rect.intersects(&card)),
                    [true, true, false]
                );
            }
        }
    }

    #[test]
    fn moving_a_selection_preserves_spacing_and_leaves_other_nodes_in_place() {
        let camera = Camera {
            pan: pos(35., -62.),
            log_zoom: -1.,
        };
        let mut positions = HashMap::from([
            ("a".to_owned(), pos(88., 0.)),
            ("b".to_owned(), pos(-22., 44.)),
            ("c".to_owned(), pos(308., 110.)),
        ]);
        let before = positions.clone();
        let press = pos(70., 10.);
        let group = GroupMove {
            anchor: camera.unproject(press),
            origins: ["a", "b"].map(|id| (id.to_owned(), positions[id])).into(),
        };
        for (delta, snapped) in [
            (pos(5., -5.), Pos::default()),
            (pos(-25., 12.), pos(-22., 11.)),
            (pos(90., -45.), pos(88., -44.)),
            (Pos::default(), Pos::default()),
        ] {
            group.apply(
                camera.unproject(press + delta),
                &mut positions,
                |_| Bounds::new(Pos::default(), size(px(152.), px(102.))),
                &[],
            );
            for id in ["a", "b"] {
                close(
                    camera.project(positions[id]),
                    camera.project(before[id]) + snapped,
                );
            }
            assert_eq!(positions["c"], before["c"]);
        }
    }

    #[test]
    fn equal_scroll_distances_give_equal_ratios_about_the_pointer() {
        let mut camera = Camera {
            pan: pos(137., -51.),
            ..Default::default()
        };
        let pointer = pos(284., 368.);
        let anchor = camera.unproject(pointer);
        let initial = camera;
        for _ in 0..6 {
            let before = camera.scale();
            camera.zoom_at(pointer, ScrollDelta::Lines(point(0., 3.)), LEAST_ZOOM);
            assert!((camera.scale() / before - 2_f32.powf(1. / 6.)).abs() < 1e-6);
            close(camera.project(anchor), pointer);
        }
        assert!((camera.scale() - 2.).abs() < 1e-6);
        camera.zoom_at(pointer, ScrollDelta::Pixels(pos(0., -324.)), LEAST_ZOOM);
        close(camera.pan, initial.pan);
    }

    #[test]
    fn zoom_limits_preserve_port_hits_and_drag_offsets() {
        let mut camera = Camera::default();
        let node = pos(-85., 230.);
        let mut layout = PortLayout::new(FALLBACK_WIDTH, 0, 2);
        layout.finish(160.);
        let socket = layout.offset(false, 1);
        let pointer = pos(222., 55.);
        for (delta, expected) in [(48., 4.), (3., 4.), (-90., 0.25), (-3., 0.25)] {
            let anchor = camera.unproject(pointer);
            camera.zoom_at(pointer, ScrollDelta::Lines(point(0., delta)), LEAST_ZOOM);
            assert_eq!(camera.scale(), expected);
            close(camera.project(anchor), pointer);
            let port = camera.project(node) + socket * expected;
            close(camera.unproject(port) - node, socket);
            let drag = pos(12., -39.);
            camera.pan += drag;
            close(camera.project(node + socket), port + drag);
        }
    }

    #[test]
    fn a_large_canvas_can_be_seen_whole_and_never_jumps_back() {
        let view = size(px(1180.), px(760.));
        let card = |x, y| Bounds::new(pos(x, y), size(px(302.), px(200.)));
        let near = [card(0., 0.), card(400., 0.)];
        let wide = [card(0., 0.), card(10_400., 0.)];
        assert_eq!(Camera::least_zoom(&[], view), LEAST_ZOOM);
        assert_eq!(Camera::least_zoom(&near, view), LEAST_ZOOM);
        let least = Camera::least_zoom(&wide, view);
        assert!((least.exp2() * 10_702. - 1068.).abs() < 0.01);
        let mut camera = Camera::default();
        camera.zoom_at(pos(0., 0.), ScrollDelta::Lines(point(0., -900.)), least);
        assert_eq!(camera.log_zoom, least);
        camera.zoom_at(pos(0., 0.), ScrollDelta::Lines(point(0., -3.)), LEAST_ZOOM);
        assert_eq!(camera.log_zoom, least);
        camera.zoom_at(pos(0., 0.), ScrollDelta::Lines(point(0., 1.8)), LEAST_ZOOM);
        assert!((camera.log_zoom - least - 0.1).abs() < 1e-6);
    }
}
