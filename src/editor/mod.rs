mod buffer;
mod cable;
mod carry;
mod catalog;
mod clipboard;
mod controls;
mod digits;
mod disk;
mod display;
mod document;
mod files;
mod film;
mod finger;
mod fit;
mod groups;
mod guests;
mod held_key;
mod helper;
mod history;
mod layout;
mod lists;
pub mod motion;
mod names;
mod packages;
mod panel;
mod parcel;
mod parts;
mod placement;
mod plan;
mod playback;
mod plugs;
mod ports;
mod profiling;
mod project_preview;
mod projects;
mod pull;
#[cfg(test)]
mod samples;
mod ship;
mod shoot;
mod sources;
mod speaker;
mod stash;
mod surface;
mod tabs;
mod trace;
mod typing;
mod view;
mod ways;
mod web;
mod widget;
mod windows;
mod wires;
mod worker;
mod workspace;
mod wrap;
use carry::{Carry, Flight};
pub use disk::{FULL, blank, plain, stage};
pub use helper::{serve, tell};
use layout::CardLayout;
pub use parcel::amount;
use placement::Seat;
use plan::{Plan, Tracked};
use ports::*;
pub use projects::home::{folder as projects, share, unshare};
use view::Change;
pub(crate) use view::files::inspect;
use wires::{Lane, WirePath};

use crate::shot::Scenes;
use document::{NEW_PORT, TOO_FEW};
use futures::{FutureExt as _, StreamExt, channel::mpsc::UnboundedReceiver};
use gemma::{Connection, Endpoint, ui_metrics::PORT_RADIUS, words};
use gpui::{
    Bounds, Context, FocusHandle, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Pixels, Point, ScrollDelta, Window, point, px, size,
};
use stash::{Fit, Goal, Saved};
pub use stash::{NODES as OWN_NODES, nodes::stem as own_kind};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::Arc,
};
pub use tabs::Tabs;
pub use view::{Front, Told};
pub use worker::{Act, Ended, pack, play};
use worker::{Edit, Edited, Reply, Snapshot, Worker};

type Pos = Point<Pixels>;
type Layouts = HashMap<String, CardLayout>;
type Measured = (catalog::Library, Layouts);
fn middle(window: &Window) -> Pos {
    let view = window.viewport_size();
    pos(f32::from(view.width) / 2., f32::from(view.height) / 2.)
}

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

    fn unproject_bounds(self, screen: Bounds<Pixels>) -> Bounds<Pixels> {
        Bounds::from_corners(
            self.unproject(screen.origin),
            self.unproject(screen.bottom_right()),
        )
    }

    fn scroll(&mut self, pointer: Pos, scroll: ScrollDelta, [shift, zoom]: [bool; 2], least: f32) {
        let way = scroll.pixel_delta(px(28.));
        let sideways = shift || way.x.abs() > way.y.abs();
        if zoom || !scroll.precise() && !sideways {
            return self.zoom_at(pointer, scroll, least);
        }
        self.pan += match (scroll, shift) {
            (_, true) => point(way.x + way.y, px(0.)),
            (ScrollDelta::Lines(_), _) => point(way.x, px(0.)),
            _ => way,
        };
    }

    fn zoom_at(&mut self, pointer: Pos, scroll: ScrollDelta, least: f32) {
        let log_delta = match scroll {
            ScrollDelta::Lines(delta) => delta.y / 18.,
            ScrollDelta::Pixels(delta) => f32::from(delta.y) / 324.,
        };
        let next = (self.log_zoom + log_delta).clamp(least.min(self.log_zoom), -LEAST_ZOOM);
        if next != self.log_zoom {
            self.zoom_to(pointer, next);
        }
    }

    fn zoom_to(&mut self, pointer: Pos, log_zoom: f32) {
        let anchor = self.unproject(pointer);
        self.log_zoom = log_zoom;
        self.pan = pointer - anchor * self.scale();
    }
}

const FALLBACK_WIDTH: f32 = layout::FIELD + 2. * (RAIL + layout::GAP);
fn lay_out(
    layouts: &mut HashMap<String, CardLayout>,
    id: String,
    layout: CardLayout,
) -> Option<Seat> {
    let size = layout.bounds.size;
    let Some(old) = layouts.insert(id, layout) else {
        return Some(Seat::New);
    };
    let old = old.bounds;
    let grown = size.width > old.size.width || size.height > old.size.height;
    grown.then_some(Seat::Grown(old))
}

const GRID: f32 = 22.;
const CENTIMETER: f32 = GRID;

fn snap_to_grid(p: Pos) -> Pos {
    p.map(|v| (v / GRID).round() * GRID)
}

const BAR: f32 = 48.;
const SLACK: f64 = 24.;
const TWICE: std::time::Duration = std::time::Duration::from_millis(600);
const ADD_INSET: f32 = 16.;
const ADD_TOP: f32 = BAR + ADD_INSET;
const ADD_SIZE: f32 = 40.;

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
                || self.input && spec.groups.contains_key(port)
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

    fn wired(&self, snapshot: &worker::Snapshot) -> bool {
        let mut wires = snapshot.graph.connections.iter();
        wires.any(|wire| self.endpoint == *if self.input { &wire.to } else { &wire.from })
    }

    fn can_close(&self, snapshot: &worker::Snapshot) -> bool {
        let missing = snapshot.node(&self.endpoint.node).is_some() && !self.stands(snapshot);
        (missing || self.closes(snapshot)) && !self.wired(snapshot)
    }

    fn closes(&self, snapshot: &worker::Snapshot) -> bool {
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
                    .groups
                    .values()
                    .any(|group| group.members.contains(port))
        } else {
            spec.outputs.contains_key(port)
        }
    }
}

#[derive(Clone, PartialEq)]
enum WireSource {
    Output(Endpoint),
    EmptyInput(Endpoint),
    Move(Connection),
    Insert(Connection),
}

impl WireSource {
    #[allow(clippy::wrong_self_convention)]
    fn from_input(&self) -> bool {
        matches!(self, Self::EmptyInput(_))
    }

    fn anchor(&self) -> &Endpoint {
        match self {
            Self::Output(from) | Self::EmptyInput(from) => from,
            Self::Move(wire) | Self::Insert(wire) => &wire.from,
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

    fn answer(&self, end: Endpoint) -> Self {
        if self.from_input() {
            Self::Output(end)
        } else {
            Self::EmptyInput(end)
        }
    }

    fn original(&self) -> Option<&Connection> {
        match self {
            Self::Output(_) | Self::EmptyInput(_) => None,
            Self::Move(wire) | Self::Insert(wire) => Some(wire),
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
    Move(Carry),
    Marquee {
        anchor: Pos,
        kept: HashSet<String>,
    },
    Pan {
        offset: Pos,
        still: bool,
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
    Tow(view::Tow),
}

impl Drag {
    fn control(&self) -> Option<&controls::Target> {
        match self {
            Self::Control(drag) => Some(drag.gesture.target()),
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
struct CardData<'a> {
    id: &'a str,
    spec: &'a gemma::Interface,
    display: Option<&'a display::Display>,
    layout: &'a CardLayout,
    scale: f32,
    sign: Option<&'a view::Sign>,
    pick: Option<view::Pick<'a>>,
}

impl CardData<'_> {
    fn role(&self, input: &str) -> gemma::Role {
        self.spec.role(input)
    }
}

pub fn remember() {
    sources::remember_program();
    gemma::Kit::shipped();
}

pub fn describe_kinds(tell: bool) -> i32 {
    let sources = sources::Paths::bare_home().read();
    let done = sources.and_then(|sources| {
        catalog::Catalog::describe(&sources)?;
        if tell {
            let (_, catalog) = catalog::Catalog::open(sources)?;
            let labels = &catalog.sources.project.labels;
            println!("{}", view::facts(&catalog.entries, labels));
        }
        Ok(())
    });
    done.map_or_else(
        |error| {
            eprintln!("{error}");
            1
        },
        |()| 0,
    )
}

pub fn release() {
    workspace::Store::settle();
    projects::Bar::settle();
    sources::release();
}

pub fn project_root() -> std::path::PathBuf {
    sources::Paths::local().root
}

pub fn load_project(
    file: std::path::PathBuf,
) -> Result<(std::path::PathBuf, std::path::PathBuf, gemma::Graph), String> {
    let (file, paths, workspace) = workspace::Workspace::project(file)?;
    Ok((file, paths.root, workspace.graph))
}

pub fn graph(path: &std::path::Path) -> Result<gemma::Graph, String> {
    Ok(workspace::Workspace::read(path)?.graph)
}

pub struct Editor {
    worker: Worker,
    focus: FocusHandle,
    layouts: Tracked<HashMap<String, CardLayout>>,
    library_layouts: Layouts,
    measured: catalog::Library,
    measure_layout: bool,
    crowd: HashMap<String, Seat>,
    typography: layout::Typography,
    positions: Tracked<HashMap<String, Pos>>,
    afloat: Tracked<HashMap<String, Flight>>,
    order: Tracked<Vec<String>>,
    selected: HashSet<String>,
    selected_wire: Option<Connection>,
    hovered_wire: Option<Connection>,
    hovered_port: Option<Socket>,
    away: bool,
    hovered_since: std::time::Instant,
    controls: controls::Controls,
    hands: view::Hands,
    cursor: wrap::Cursor,
    camera: Camera,
    viewport: workspace::Viewport,
    look: workspace::Look,
    panel: panel::Panel,
    panel_view: view::PanelView,
    levels: groups::Levels,
    held_key: held_key::HeldKey,
    history: history::History,
    cables: cable::Cables,
    canvas: view::Canvas,
    drag: Option<Drag>,
    wire_source: Option<WireSource>,
    pulled: Option<u64>,
    laid: Option<Pos>,
    pressed_paper: Option<std::time::Instant>,
    file_bar: gpui::Entity<view::FileBar>,
    gallery: Option<gpui::Entity<view::Gallery>>,
    browser: gpui::Entity<view::Browser>,
    picker: Option<Picker>,
    unnamed: Option<String>,
    unshot: Option<(view::Errand, Option<String>)>,
    showroom: view::Showroom,
    popup: Option<view::Popup>,
    near_popup: Option<controls::Target>,
    flowers: view::Flowers,
    stash: view::Stash,
    strip: view::Strip,
    authoring: view::Authoring,
    files: files::Files,
    saving: Option<gpui::Task<()>>,
    remembered: Option<std::path::PathBuf>,
    asked: view::Stakes,
    given: view::Stakes,
    lasting: Option<f64>,
    pointer: Pos,
    place: Option<Pos>,
    remark: Option<view::Remark>,
    haul: Option<view::Haul>,
    inspector: Option<String>,
    film: Option<film::Film>,
    wanted: Option<shoot::Inserted>,
    exports: Vec<shoot::Job>,
    made: Vec<shoot::Made>,
    album: project_preview::Camera,
    faces: Arc<view::Faces>,
    shows_faces: bool,
    hidden: bool,
    sheer: bool,
    alone: bool,
    hand: Option<clipboard::Handful>,
}

impl Editor {
    fn home(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut editor = Self::with_worker(Worker::rest(), window, cx);
        editor.gallery = Some(Self::new_gallery(window, cx));
        editor.hidden = true;
        editor.browse(window, cx);
        editor.recall_library(cx);
        editor
    }

    fn warm(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut editor = Self::with_worker(Worker::start_spare(), window, cx);
        editor.hidden = true;
        editor
    }

    fn cold(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::with_worker(Worker::rest(), window, cx)
    }

    fn at_home(&self) -> bool {
        self.gallery.is_some()
    }

    fn opening(&self) -> bool {
        matches!(self.files.running, Some(files::Operation::Open))
    }

    fn waiting(&self) -> bool {
        self.hidden && self.file().is_none() && !self.opening()
    }

    fn starting(&self) -> bool {
        self.worker.starting() || self.opening()
    }

    fn stopped(&self) -> bool {
        self.worker.stopped()
    }

    fn leaves_nothing(&self, path: &std::path::Path) -> bool {
        let graph = &self.worker.snapshot.graph;
        let unnamed = projects::home::unnamed(path, projects::home::known().as_deref());
        graph.nodes.is_empty() && graph.groups.is_empty() && unnamed
    }

    fn part(
        &mut self,
        path: &std::path::Path,
        goes: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Task<()> {
        let unread = (goes && self.file().is_none()).then(|| path.to_owned());
        self.part_with_picture(cx);
        self.hidden = true;
        let leave = self.worker.leave(goes);
        let leave = move || {
            leave();
            unread.iter().for_each(|path| projects::home::sweep(path));
        };
        cx.background_executor().spawn(disk::apart(leave).map(drop))
    }

    pub fn filming(scenes: Scenes, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let film = film::Film::new(scenes);
        let mut editor = Self::with_worker(Worker::start_scene(film.first()), window, cx);
        editor.film = Some(film);
        editor.focus.focus(window, cx);
        editor.roll(window, cx);
        editor
    }

    fn standing(act: Act, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let Act {
            paths, text, panel, ..
        } = act;
        let mut editor = Self::with_worker(Worker::start_show(paths, text), window, cx);
        (editor.alone, editor.panel) = (true, panel);
        editor.panel_view.put_up();
        editor.focus.focus(window, cx);
        editor
    }

    fn with_worker(
        (worker, mut events): (Worker, UnboundedReceiver<Reply>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        cx.observe_window_activation(window, |this, window, cx| {
            if !window.is_window_active() {
                this.held_key = Default::default();
                this.hands_off(cx);
                this.all_let_go(cx);
                if matches!(&this.drag, Some(Drag::Control(drag)) if drag.relative()) {
                    this.drag = None;
                }
            } else if !this.hidden {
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
        cx.on_release(|this, _| {
            this.store_workspace();
            this.worker.part();
        })
        .detach();
        cx.spawn_in(window, async move |this, cx| {
            while let Some(reply) = events.next().await {
                let ready = matches!(reply, Reply::Ready { .. });
                let held = |this: &gpui::WeakEntity<Self>, cx: &gpui::AsyncWindowContext| {
                    let held = this.read_with(cx, |editor, cx| {
                        (ready || editor.waiting()) && ways::lead(cx)
                    });
                    held.unwrap_or_default()
                };
                while held(&this, cx) {
                    cx.background_executor().timer(ways::FRAME).await;
                }
                match this
                    .update_in(cx, |editor, window, cx| {
                        let reply = match reply {
                            Reply::Opened(number, result) => {
                                cx.notify();
                                let arrived = editor.files.arrive(number, result);
                                let next = arrived.map(|arrival|(editor.turn_to(arrival,window,cx),editor.worker.forward()));
                                editor.sync_files(false,window,cx);
                                return next;
                            }
                            reply => reply,
                        };
                        let _span = gemma::profiler::span("main thread: reply");
                        let setting = matches!(&reply,
                            Reply::Edited(Edited { checked, error: None, layout: None, .. }) if !checked.is_empty()
                        );
                        let change = editor.receive(reply, cx);
                        let more = editor.worker.dispatch_controls();
                        editor.show(change, setting && more, window, cx);
                        editor.finish_edits(cx);
                        if editor.files.running.is_none() {
                            editor.worker.sleep();
                        }
                        editor.advance_files(cx);
                        editor.sync_files(false,window,cx);
                        None
                    }) {
                    Ok(None) => (),
                    Ok(Some((next, forward))) => {
                        let mut old = std::mem::replace(&mut events, next);
                        cx.background_executor().spawn(async move {
                            while let Some(reply) = old.next().await {
                                forward(reply);
                            }
                        })
                        .detach();
                    }
                    Err(_) => return,
                }
            }
            let _ = this.update(cx, |editor, cx| {
                if !editor.worker.stopped() {
                    editor.store_workspace();
                    let reason = "Gemma's engine crashed. Open it again to go on.";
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
            away: false,
            hovered_since: std::time::Instant::now(),
            controls: Default::default(),
            hands: Default::default(),
            cursor: Default::default(),
            layouts: Default::default(),
            library_layouts: HashMap::new(),
            measured: Default::default(),
            measure_layout: false,
            crowd: HashMap::new(),
            typography: layout::Typography::new(window),
            positions: Default::default(),
            afloat: Default::default(),
            order: Default::default(),
            camera: Camera::default(),
            viewport: Default::default(),
            look: Default::default(),
            panel: Default::default(),
            panel_view: Default::default(),
            levels: Default::default(),
            held_key: Default::default(),
            history: Default::default(),
            cables: Default::default(),
            canvas: view::Canvas::new(cx),
            drag: None,
            wire_source: None,
            pulled: None,
            laid: None,
            pressed_paper: None,
            file_bar: Self::new_file_bar(window, cx),
            gallery: None,
            browser: Self::new_browser(window, cx),
            picker: None,
            unnamed: None,
            unshot: None,
            showroom: view::Showroom::new(window, cx),
            popup: None,
            near_popup: None,
            flowers: view::Flowers::default(),
            stash: Default::default(),
            strip: view::Strip::default(),
            authoring: view::Authoring::default(),
            files: Default::default(),
            saving: None,
            remembered: None,
            asked: Default::default(),
            given: Default::default(),
            lasting: None,
            pointer: Pos::default(),
            place: None,
            remark: None,
            haul: None,
            inspector: None,
            film: None,
            wanted: None,
            exports: vec![],
            made: vec![],
            album: Default::default(),
            faces: Default::default(),
            shows_faces: false,
            hidden: false,
            sheer: false,
            alone: false,
            hand: None,
        }
    }

    fn effect(&self, reply: &Reply) -> Change {
        match self.touched(reply) {
            Change::Cards(mut ids) => {
                ids.extend(self.showing(&ids));
                Change::Cards(ids)
            }
            Change::Values { mut faces, cards } => {
                let groups = [self.showing(&faces), self.showing(&cards)];
                faces.extend(groups.into_iter().flatten());
                Change::Values { faces, cards }
            }
            change => change,
        }
    }

    fn touched(&self, reply: &Reply) -> Change {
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
                let changed = specs.filter(|(id, spec)| {
                    let old = &before.interfaces[*id];
                    !Arc::ptr_eq(old, spec) && old != *spec
                });
                let ids = changed.map(|(id, _)| id).chain(checked);
                return Change::Cards(ids.cloned().collect());
            }
            Reply::Ahead(face) => {
                let ids = face.displays.iter().flat_map(|displays| displays.keys());
                return Change::Cards(ids.cloned().collect());
            }
            _ => return Change::All,
        };
        let mut faces = HashSet::new();
        let mut cards = HashSet::new();
        let drawn = new.displays.keys().chain(old.errors.keys());
        for id in drawn.chain(new.errors.keys()) {
            let failed = old.errors.get(id) != new.errors.get(id);
            match old.displays.get(id).zip(new.displays.get(id)) {
                Some((a, b)) if !failed && std::sync::Arc::ptr_eq(a, b) => {}
                Some((a, b)) if !failed && a.same_case(b) => _ = faces.insert(id.clone()),
                None if !failed => {}
                _ => _ = cards.insert(id.clone()),
            }
        }
        let mut groups = self.group_cards().peekable();
        if groups.peek().is_some() && (old.flowing != new.flowing || old.errors != new.errors) {
            cards.extend(groups.map(str::to_owned));
        }
        if !faces.is_empty() && matches!(reply, Reply::Frame(_)) {
            Change::Values { faces, cards }
        } else if !faces.is_empty() || !cards.is_empty() {
            cards.extend(faces);
            Change::Cards(cards)
        } else if old.flowing != new.flowing
            || old.sample != new.sample
            || !self.worker.status.looks_like(status)
            || self.shows_clock() && self.worker.status.position != status.position
        {
            Change::Bars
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
        if let Reply::Kinds(kinds) = reply {
            return self.sketch(*kinds, cx);
        }
        if let Reply::Learned {
            target,
            value,
            asked,
        } = reply
        {
            self.learned(&target, value, asked, cx);
            return Change::Nothing;
        }
        if let Reply::Asked(loads) = reply {
            self.worker.asked = loads;
            return Change::All;
        }
        if let Reply::Sent(controls) = reply {
            return self.flash(controls, cx);
        }
        if matches!(reply, Reply::SourcesChanged(_)) {
            self.authoring.follow_files(cx);
        }
        if matches!(reply, Reply::Disk(_, workspace::Event::Saved(..))) {
            let state = |editor: &Self| (editor.unsaved(), editor.worker.save_error.clone());
            let before = state(self);
            let _ = self.worker.receive(reply);
            self.picture_later(cx);
            if state(self) == before {
                return Change::Nothing;
            }
            if self.hidden {
                cx.notify();
            }
            return Change::Bars;
        }
        if matches!(
            reply,
            Reply::Disk(..)
                | Reply::RestoreFailed(_)
                | Reply::SourcesChanged(_)
                | Reply::ReloadStatus(_)
                | Reply::ReloadAgain
                | Reply::SimulationDue
                | Reply::Nudge
                | Reply::Transport(..)
        ) {
            let change = match reply {
                Reply::SimulationDue | Reply::SourcesChanged(_) | Reply::Nudge => Change::Nothing,
                Reply::Transport(..) => Change::Bars,
                _ => Change::All,
            };
            let disk = matches!(reply, Reply::Disk(..));
            let _ = self.worker.receive(reply);
            if disk {
                self.picture_later(cx);
            }
            return change;
        }
        if let Reply::Canvas(layout) = &mut reply
            && self.meet_view(layout)
        {
            let _ = self.worker.receive(reply);
            return Change::Bars;
        }
        let mut change = self.effect(&reply);
        let sketched = self.worker.sketched();
        let first_run = matches!(
            reply,
            Reply::Ready {
                first_run: true,
                ..
            }
        );
        let restored = match &mut reply {
            Reply::Ready {
                workspace: Err(_), ..
            }
            | Reply::Failed(_)
                if sketched =>
            {
                Some(workspace::Layout::default())
            }
            Reply::Ready { .. } if sketched => None,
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
                landing = self.arrive(done, edited.rewrite.as_deref());
                change = Change::All;
            } else if done {
                self.record_edit(&edited.snapshot, edited.rewrite.as_deref());
                let shut = edited.shut.as_deref();
                let shut = shut.filter(|port| !self.controls.closed.contains(port));
                self.controls.closed.extend(shut.cloned());
                let open = |port: &Socket| !port.wired(&edited.snapshot);
                self.controls.closed.retain(open);
            }
        }
        let early = matches!(reply, Reply::Ready { .. }) && std::mem::take(&mut self.look.early);
        let save = match &reply {
            Reply::Edited(edited) => edited.layout.is_none() && edited.error.is_none(),
            _ => first_run || early,
        };
        let works = matches!(reply, Reply::Edited(_)) && !self.worker.reloading();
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
            }
        }
        let package = matches!(&reply, Reply::Edited(e) if e.package.is_some());
        let submitted = self.worker.publishing();
        if matches!(reply, Reply::Failed(_)) {
            self.store_workspace();
        }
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
                    let old = self.worker.snapshot.interfaces.get(id);
                    if old.is_some_and(|old| Arc::ptr_eq(old, spec)) {
                        continue;
                    }
                    if old.is_none_or(|old| {
                        !old.inputs.keys().eq(spec.inputs.keys())
                            || !old.outputs.keys().eq(spec.outputs.keys())
                            || old.groups != spec.groups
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
                    .is_some_and(|(old, new)| old.metadata.name == new.metadata.name)
            };
            for node in &self.worker.snapshot.graph.nodes {
                if !same_header(&node.kind) {
                    changed.insert(node.id.clone());
                }
            }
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
            Reply::Edited(e) => (
                e.pasted.take(),
                e.fitted.take(),
                e.note.take().map(|note| *note),
            ),
            Reply::Ready { note, .. } if !self.alone => (None, None, note.take()),
            Reply::Transport(_, note) => (None, None, note.take()),
            _ => (None, None, None),
        };
        if let Reply::Edited(Edited { moved, .. }) = &mut reply
            && let Some((from, to)) = moved.take().map(|moved| *moved)
        {
            self.move_drafts(&from, &to, cx);
            self.history.move_to(&from, &to, &self.worker);
        }
        if let Reply::Edited(Edited { returned: true, .. }) = &reply {
            self.history.forget_undone();
        }
        let mut dissolved = Vec::new();
        let mut fresh = false;
        let mut grouped = None;
        let mut split = None;
        let mut named = None;
        if let Reply::Edited(Edited {
            snapshot,
            added,
            placed,
            channel,
            port,
            error,
            seated,
            ..
        }) = &reply
        {
            fresh = added.is_some();
            if let Some((id, _)) = added {
                split = Some((id.clone(), self.worker.snapshot.graph.connections.clone()));
            }
            self.follow_ports(&snapshot.graph);
            if restored.is_none() && landing.is_none() {
                self.cable_edit(snapshot, error.is_none());
                self.seat_cable(seated.as_deref());
                dissolved = self.dissolved(snapshot);
            }
            grouped = (added.clone()).filter(|(id, _)| snapshot.graph.group(id).is_some());
            named = port.as_deref().cloned();
            if let Some(Picker::Swap(id)) = &self.picker
                && !snapshot.interfaces.contains_key(id)
            {
                self.leave_picker();
            }
            self.order.retain(|id| snapshot.interfaces.contains_key(id));
            self.panel.keep(|id| snapshot.interfaces.contains_key(id));
            self.positions
                .retain(|id, _| snapshot.interfaces.contains_key(id));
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
            if let Some(WireSource::Move(wire)) = &self.wire_source
                && self.laid.is_some()
                && !snapshot.graph.connections.contains(wire)
            {
                self.wire_source = Some(WireSource::Output(wire.from.clone()));
            }
            if let Some(source) = &self.wire_source
                && match source {
                    WireSource::Output(_) => !source.socket().stands(snapshot),
                    WireSource::EmptyInput(to) => {
                        !source.socket().stands(snapshot)
                            || snapshot.graph.connections.iter().any(|w| w.to == *to)
                    }
                    WireSource::Move(wire) | WireSource::Insert(wire) => {
                        !snapshot.graph.connections.contains(wire)
                    }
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
            for (id, position) in placed {
                self.positions.insert(id.clone(), *position);
                self.order.push(id.clone());
            }
            if let Some(channel) = channel {
                self.unnamed = Some(channel.clone());
            }
            if let (Some((id, _)), Some((_, cel @ None))) = (added, &mut self.unshot)
                && snapshot.node(id).is_some_and(|node| node.kind == view::CEL)
            {
                *cel = Some(id.clone());
            }
            if error.is_some() {
                self.unshot = None;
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
        let made = self.worker.step_made().filter(|_| edited);
        let held = self.worker.connecting().filter(|_| edited);
        let held = held.map(|(wire, end)| (wire.clone(), end.clone()));
        let result = self.worker.receive(reply);
        if let Some(landing) = &landing {
            self.place_trip(landing);
        }
        self.check_levels();
        self.package_result(cx);
        if stopped {
            self.resume_draft(cx);
        } else if submitted {
            self.finish_submission(result.map_err(String::from), published, cx);
        } else if let Err(mut refusal) = result {
            let step = held.as_ref();
            let step = step.and_then(|(wire, end)| self.step_between(wire, end));
            let offered = held.is_some_and(|(wire, end)| self.offer_steps(wire, end, None, cx));
            if let Some((_, words)) = step.filter(|_| !offered) {
                refusal.text = format!("{} {words}.", refusal.text);
            }
            self.refuse(refusal);
            cx.notify();
        } else if edited && self.turning() {
            self.dismiss_remark(cx);
        }
        if edited || library_changed || restored.is_some() {
            self.picture_later(cx);
        }
        if library_changed {
            self.meet_library();
        }
        let refresh_ports = edited || restored.is_some() || sketched;
        if let Some(layout) = restored {
            let kept = former.as_ref().is_some_and(|former| former.stands());
            self.restore_layout(layout, kept);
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
            changed.extend(self.regrouped(&changed));
            self.relayout_cards(Some(&changed));
        }
        for group in dissolved {
            self.place_contents(group);
        }
        if let Some((id, center)) = grouped {
            self.place_group(&id, center);
        }
        let camera = if fresh || fitted.is_some() {
            self.view_left()
        } else {
            self.destination()
        };
        if let Some(pasted) = pasted {
            self.settle_paste(*pasted);
        }
        if let Some(fitted) = fitted {
            self.settle_fit(*fitted);
        }
        if let Some((id, former)) = split {
            self.make_room(&id, &former);
        }
        if let Some((step, _)) = made {
            self.history.looked(step, camera, self.destination());
        }
        if let Some(port) = named {
            self.begin_port_name(&port);
        }
        if let Some(landing) = landing {
            self.show_trip(landing, cx);
        }
        if self.part_cards() {
            change = Change::All;
        }
        self.meet_entry();
        if save && (!package || library_changed) {
            if works {
                self.worker.worked();
            }
            self.save_as_it_is(cx);
        }
        if full_layout || !changed.is_empty() {
            self.update_hover();
        }
        if !changed.is_empty() {
            let groups: Vec<_> = self.group_cards().map(str::to_owned).collect();
            self.canvas.owe(groups.into_iter().chain(changed));
        }
        change
    }

    fn sketch(&mut self, kinds: catalog::Kinds, cx: &mut Context<Self>) -> Change {
        if !self.worker.starting() {
            return Change::Nothing;
        }
        let layout = self.worker.sketch(kinds);
        self.meet_library();
        if let Some(layout) = layout {
            self.look.early = false;
            let former = self.before_file();
            self.restore_layout(layout, false);
            self.record_file(former);
        }
        self.check_levels();
        self.relayout();
        self.update_hover();
        cx.notify();
        Change::All
    }

    fn new_faces(&mut self) -> Option<Arc<view::Faces>> {
        std::mem::take(&mut self.shows_faces).then(|| self.faces.clone())
    }

    fn recall_library(&self, cx: &mut Context<Self>) {
        let known = disk::read(cx.background_executor(), || {
            let files = sources::Paths::bare_home().read().ok()?;
            catalog::Catalog::recalled(&files)
        });
        cx.spawn(async move |this, cx| {
            let Some(kinds) = known.await.flatten() else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                this.worker.sketch(kinds);
                this.meet_library();
                cx.notify();
            });
        })
        .detach();
    }

    fn measured(&self) -> Measured {
        (self.measured.clone(), self.library_layouts.clone())
    }

    fn know(&mut self, known: Measured) {
        (self.measured, self.library_layouts) = known;
    }

    fn meet_library(&mut self) {
        self.stash.melt();
        self.showroom.restale();
        let library = &self.worker.library;
        self.library_layouts.retain(|kind, _| {
            let mut both = self.measured.get(kind).zip(library.get(kind)).into_iter();
            both.any(|(old, new)| new.listed && Arc::ptr_eq(old, new))
        });
        self.measured.clone_from(library);
        for (kind, t) in library {
            if !t.listed || self.library_layouts.contains_key(kind) {
                continue;
            }
            let layout = CardLayout::measured(
                &t.interface,
                &t.display.widgets,
                &t.metadata.name,
                &|label, role| self.typography.width(label, role),
            );
            self.measure_layout |= layout.needs_measurement();
            self.library_layouts.insert(kind.clone(), layout);
        }
        self.meet_faces();
    }

    fn relayout(&mut self) {
        self.relayout_cards(None);
    }

    fn relayout_cards(&mut self, changed: Option<&HashSet<String>>) {
        self.layouts
            .retain(|id, _| self.worker.snapshot.interfaces.contains_key(id));
        let displays = &self.worker.previews.displays;
        for (id, mut layout) in self.laid_out(&self.worker.snapshot, displays, changed) {
            self.cables.reserve_rows(&id, &mut layout);
            self.measure_layout |= layout.needs_measurement();
            self.canvas.owe([id.clone()]);
            if let Some(seat) = lay_out(&mut self.layouts, id.clone(), layout) {
                self.crowd.entry(id).or_insert(seat);
            }
        }
    }

    fn laid_out(
        &self,
        snapshot: &Snapshot,
        displays: &BTreeMap<String, Arc<display::Display>>,
        changed: Option<&HashSet<String>>,
    ) -> Vec<(String, CardLayout)> {
        let width = |label: &str, role| self.typography.width(label, role);
        let same = |id: &str| changed.is_some_and(|set| !set.contains(id));
        let mut layouts = vec![];
        for node in &snapshot.graph.nodes {
            let id = &node.id;
            let Some(spec) = snapshot.interfaces.get(id).filter(|_| !same(id)) else {
                continue;
            };
            let title = self.worker.title(snapshot, node);
            let widgets = displays.get(id).map_or(&[][..], |display| &display.widgets);
            let layout = CardLayout::measured(spec, widgets, title, &width);
            layouts.push((id.clone(), layout));
        }
        for group in &snapshot.graph.groups {
            let spare = |input, caption| Some(layout::Spare { input, caption });
            if !same(&group.id) {
                let spec = &snapshot.interfaces[&group.id];
                let (graph, specs) = (&snapshot.graph, &snapshot.interfaces);
                let doors = groups::doors(graph, specs, displays, group);
                let layout = CardLayout::group(spec, &group.name, doors, &width);
                layouts.push((group.id.clone(), layout));
            }
            for (id, title, spare) in [
                (group.inlet(), "Inputs", spare(false, view::ADD_INPUT)),
                (group.outlet(), "Outputs", spare(true, view::ADD_OUTPUT)),
            ] {
                if !same(&id) {
                    let spec = &snapshot.interfaces[&id];
                    let layout = CardLayout::terminals(spec, title, None, spare, &width);
                    layouts.push((id, layout));
                }
            }
        }
        layouts
    }

    fn card_data<'a>(&'a self, id: &'a str) -> CardData<'a> {
        CardData {
            id,
            spec: &self.worker.snapshot.interfaces[id],
            display: self.worker.previews.displays.get(id).map(|d| &**d),
            layout: &self.layouts[id],
            scale: self.camera.scale(),
            sign: None,
            pick: None,
        }
    }

    fn library_card<'a>(&'a self, kind: &'a str) -> Option<CardData<'a>> {
        let definition = self.worker.library.get(kind)?;
        Some(CardData {
            id: kind,
            spec: &definition.interface,
            display: Some(&definition.display),
            layout: self.library_layouts.get(kind)?,
            scale: self.camera.scale(),
            sign: None,
            pick: None,
        })
    }

    fn held_layout(&self, kind: &str, saved: Option<&Saved>, alone: bool) -> Option<&CardLayout> {
        match saved {
            Some(saved) => Some(self.cast(saved)?.layout(alone)),
            None => self.library_layouts.get(kind),
        }
    }

    fn socket_point(&self, endpoint: &Endpoint, input: bool) -> Pos {
        self.try_socket_point(endpoint, input)
            .expect("connected port in current graph")
    }

    fn node_at(&self, at: Pos) -> Option<(&str, Option<Socket>)> {
        let plan = self.plan();
        for placed in plan.cards.iter().rev() {
            if !self.covers(placed, at) {
                continue;
            }
            let id = &self.order[placed.card];
            let seat = self.seat(placed.extent);
            let local = (at - seat.origin) / self.camera.scale();
            let card = self.card_data(id);
            let spec = card.spec;
            let layout = &card.layout.ports;
            for (input, ports) in [(true, &spec.inputs), (false, &spec.outputs)] {
                let ghosts = spec.groups.keys().filter(|_| input);
                let spare = card.layout.has_spare(spec, input).then_some(NEW_PORT);
                let names = ports.keys().chain(ghosts).map(String::as_str);
                for (i, port) in names.chain(spare).enumerate() {
                    let Some(place) = layout.place(input, i) else {
                        continue;
                    };
                    let delta = local - place;
                    let add_port = i >= ports.len();
                    let low = if add_port {
                        layout.foot(input, i)
                    } else {
                        PORT_RADIUS
                    };
                    if delta.y < px(-PORT_RADIUS) || delta.y > px(low) {
                        continue;
                    }
                    let holding = self
                        .wire_source
                        .as_ref()
                        .is_some_and(|w| input != w.from_input());
                    let inside = if add_port {
                        let edge = px(if holding {
                            -cable::APPROACH
                        } else {
                            PORT_RADIUS
                        });
                        let along = if input { delta.x } else { -delta.x };
                        along >= -edge && along <= px(RAIL - PORT_INSET)
                    } else {
                        let attached = self.worker.snapshot.graph.connections.iter().any(|link| {
                            let end = if input { &link.to } else { &link.from };
                            end.node == *id && end.port == port
                        });
                        let (left, right) =
                            cable::Port::new(input, attached).hit_span(input, holding);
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
            if seat.contains(&at) {
                return Some((id, None));
            }
        }
        None
    }

    fn card_bounds(&self, id: &str) -> Bounds<Pixels> {
        self.card_bounds_at(self.card_data(id), self.seen_at(id).expect("a card"))
    }

    fn card_bounds_at(&self, card: CardData<'_>, position: Pos) -> Bounds<Pixels> {
        self.bounds_at(card.layout, position)
    }

    fn bounds_at(&self, layout: &CardLayout, position: Pos) -> Bounds<Pixels> {
        Bounds::new(
            self.camera.project(position),
            self.camera.project_size(layout.bounds.size),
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
        self.laid = None;
        self.pulled = None;
        self.drag = Some(Drag::Wire { again: false });
    }

    fn adds(&self, socket: &Socket) -> Option<Edit> {
        let end = &socket.endpoint;
        if end.port == NEW_PORT {
            return Some(Edit::AddPort(end.node.clone()));
        }
        let spec = self.worker.snapshot.interfaces.get(&end.node)?;
        (socket.input && spec.groups.contains_key(&end.port)).then(|| Edit::OpenInput(end.clone()))
    }

    fn cancel_wire(&mut self) {
        self.release_held();
        self.wire_source = None;
        self.laid = None;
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
        self.unused(socket) && !socket.wired(&self.worker.snapshot)
    }

    fn unused(&self, socket: &Socket) -> bool {
        let spec = self.worker.snapshot.interfaces.get(&socket.endpoint.node);
        spec.is_some_and(|spec| spec.covers(socket.input, &socket.endpoint.port))
    }

    fn port_click(&self, socket: &Socket) -> Option<(&'static str, Option<Edit>)> {
        let snapshot = &self.worker.snapshot;
        let end = &socket.endpoint;
        if end.port == NEW_PORT {
            return None;
        }
        if self.unused_port(socket) {
            return Some(("remove", Some(Edit::RemovePort(end.clone()))));
        }
        let wired = socket.wired(snapshot);
        let disconnect = wired.then(|| ("disconnect", Some(Edit::Disconnect(socket.clone()))));
        let spec = snapshot.interfaces.get(&end.node);
        let remove = || Some(("remove", Some(Edit::RemoveInput(end.clone()))));
        if self.unused(socket) {
            let left = socket.input && spec?.stray.contains(&end.port);
            return disconnect.or_else(|| left.then(remove)?);
        }
        if self.controls.closed.contains(socket) {
            return Some(("unplug", None));
        }
        if socket.closes(snapshot) {
            let mut wires = self.worker.pending_connections();
            let coming = wires.any(|(source, target)| {
                *end == *if socket.input {
                    source.input_end(target)
                } else if source.from_input() {
                    target
                } else {
                    source.anchor()
                }
            });
            return Some(if wired || coming {
                ("disconnect and plug", Some(Edit::Close(socket.clone())))
            } else {
                ("plug", None)
            });
        }
        if socket.input && spec?.removable(&end.port) {
            return remove();
        }
        disconnect
    }

    fn toggle_port(&mut self, socket: Socket, cx: &mut Context<Self>) {
        let mut ports = self.controls.closed.iter();
        if let Some(at) = ports.position(|port| *port == socket) {
            self.record_step("unplug port");
            self.controls.closed.remove(at);
        } else {
            self.record_step("plug port");
            self.controls.closed.push(socket);
        }
        self.save_workspace(cx);
    }

    fn complete_wire(&mut self, end: Socket, on_release: bool) {
        let Some(start) = self.wire_source.as_ref() else {
            return;
        };
        if self.capped(&end) {
            self.refuse("This port is not in use.");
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
        if self.panel_up() {
            return;
        }
        if self.laid.is_some() {
            self.cancel_wire();
        }
        let p = self.camera.unproject(self.pointer);
        self.inspector = None;
        if e.button == MouseButton::Left {
            self.selected_wire = None;
        }
        if e.button == MouseButton::Middle {
            self.drag = Some(Drag::Pan {
                offset: p,
                still: true,
            });
        } else if self.wire_source.is_some() {
            match self.node_at(self.pointer) {
                Some((_, Some(end))) if self.grips(&end) => {
                    self.drag = Some(Drag::Wire { again: true });
                }
                Some((_, Some(end))) => self.complete_wire(end, false),
                Some((_, None)) => self.cancel_wire(),
                None => self.drag = Some(Drag::Wire { again: true }),
            }
        } else if let Some((id, socket)) = self.node_at(self.pointer) {
            let id = id.to_owned();
            if socket.is_none() && e.click_count == 2 && !e.modifiers.modified() {
                let view = window.viewport_size();
                if self.worker.snapshot.graph.group(&id).is_some() {
                    self.enter_group(&id, view);
                    cx.notify();
                    return;
                }
                if !self.selected.contains(&id) {
                    self.select_card(&id, false);
                }
                self.look_closely(view);
                cx.notify();
                return;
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
                && let Some(at) = self.seen_at(&id)
                && let layout = &self.layouts[&id]
                && let corner = self.seat(layout.bounds + at).origin
                && let local = (self.pointer - corner) / self.camera.scale()
                && layout.header.contains(&local)
            {
                self.take_hold(id, p);
            }
        } else if let Some(wire) = self.wire_at(e.position).cloned() {
            self.selected.clear();
            self.selected_wire = Some(wire.clone());
            let misfit = self.worker.snapshot.misfit(&wire.to).map(str::to_owned);
            if let Some(why) = misfit
                && self.offer_steps(WireSource::Output(wire.from), wire.to, Some(e.position), cx)
            {
                self.refuse(why);
            }
        } else {
            let kept = if e.modifiers.shift {
                self.selected.clone()
            } else {
                HashSet::new()
            };
            let now = std::time::Instant::now();
            let before = self.pressed_paper.replace(now);
            let twice = before.is_some_and(|before| now - before < TWICE);
            if e.click_count == 2 && twice && !e.modifiers.modified() {
                self.pressed_paper = None;
                self.look_over(e.position, window.viewport_size());
                cx.notify();
                return;
            }
            self.drag = Some(Drag::Marquee { anchor: p, kept });
        }
        self.update_hover();
        cx.notify();
    }

    fn update_hover(&mut self) -> bool {
        let mut port = None;
        let mut wire = None;
        if !self.away
            && self.drag.is_none()
            && self.wire_source.is_none()
            && self.picker.is_none()
            && !self.shows_choices()
            && !self.authoring.editing()
            && !self.panel_up()
        {
            if let Some((_, socket)) = self.node_at(self.pointer) {
                port = socket;
            } else {
                wire = self.wire_at(self.pointer).cloned();
            }
        }
        let changed_port = self.hovered_port != port;
        if changed_port || self.hovered_wire != wire {
            self.hovered_since = std::time::Instant::now();
        }
        if changed_port {
            let sockets = [&self.hovered_port, &port].into_iter().flatten();
            self.canvas.owe(sockets.map(|s| s.endpoint.node.clone()));
        }
        let repaint =
            changed_port || self.hovered_wire.is_some() || wire.is_some() || self.touches_others();
        self.hovered_port = port;
        self.hovered_wire = wire;
        repaint
    }

    fn pointer_left(&mut self, cx: &mut Context<Self>) {
        self.away = true;
        if self.update_hover() {
            self.redraw(cx);
        }
    }

    fn hover(&mut self, e: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.away = false;
        if self.shows_choices() {
            return self.point_at_tile(e.position, e.pressed_button, cx);
        }
        self.pointer = e.position;
        let held = self.drag.is_some() || self.wire_source.is_some();
        if !held && self.picker.is_none() && (self.update_hover() | self.resighted(window, cx)) {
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
        match &self.drag {
            Some(Drag::Control(drag)) => {
                let mut drag = drag.clone();
                let pointer = if e.dragging() && drag.relative() {
                    drag.travel.motion(
                        e.position,
                        matches!(drag.gesture, controls::Gesture::Scrub { .. }),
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
            Some(Drag::Move(_)) => self.carry(),
            &Some(Drag::Pan { offset, still }) => {
                let pan = self.pointer - offset * self.camera.scale();
                if !still || (pan - self.camera.pan).magnitude() >= 4. {
                    self.camera.pan = pan;
                    let still = false;
                    self.drag = Some(Drag::Pan { offset, still });
                }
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
            &Some(Drag::Tow(tow)) => {
                self.drag = Some(Drag::Tow(self.tow_panel(tow, e.position)));
            }
            _ => (),
        }
        self.redraw(cx);
    }

    fn press_middle(&mut self) {
        let Some(Drag::Pan {
            offset,
            still: true,
        }) = self.drag
        else {
            return;
        };
        let card = self
            .node_at(self.camera.project(offset))
            .map(|(id, _)| id.to_owned());
        if let Some(id) = card.filter(|id| !self.selected.remove(id)) {
            self.select_card(&id, true);
        }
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
        self.press_middle();
        if self.marquee().is_some() {
            let cards = self.order.iter();
            let cards = cards.filter(|id| self.here(id) && self.marks(id, || self.card_bounds(id)));
            self.selected = cards.cloned().collect();
        }
        self.carry();
        if self.carries() && e.position.y < px(BAR) {
            self.drop_on_bar();
            self.save_workspace(cx);
            cx.notify();
            return;
        }
        let Some(drag) = self.drag.take() else {
            self.hand = None;
            return;
        };
        if let Drag::Move(carry) = &drag {
            self.land(carry);
        }
        if matches!(drag, Drag::Move(_) | Drag::Wire { .. }) {
            self.save_workspace(cx);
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
                    let position = self.drop_position(&kind, saved.as_deref(), initial, press);
                    self.let_go(position);
                    if position == initial {
                        self.reveal_new(&kind, saved.as_deref(), position, view);
                    }
                    self.add_node(kind, saved, position);
                }
                Drag::Wire { again } => {
                    let under = self.node_at(self.pointer);
                    let end = under.and_then(|(_, end)| end);
                    let back = end.as_ref().is_some_and(|end| self.grips(end));
                    let capped = end.filter(|end| self.capped(end));
                    if let Some(end) = self.target_port().or(capped) {
                        self.complete_wire(end, true);
                    } else if again && back {
                        self.cancel_wire();
                    }
                }
                Drag::Jack { socket, .. } => {
                    if let Some(edit) = self.adds(&socket) {
                        self.worker.queue(edit);
                    }
                }
                Drag::Tow(tow) => self.panel_view.let_go(&tow),
                _ => (),
            }
        } else if self.laid.is_some() {
            self.cancel_wire();
        }
        self.update_hover();
        cx.notify();
    }

    fn set_down(&mut self, e: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some(Drag::Wire { again }) = self.drag else {
            return;
        };
        let near = || {
            let wire = self.wire_source.as_ref()?;
            let root = self.anchor_point(wire.anchor(), wire.from_input())?;
            Some((self.camera.project(root) - e.position).magnitude() < SLACK)
        };
        if self.node_at(e.position).is_some() || !again && near() == Some(true) {
            return;
        }
        self.pointer = e.position;
        if let Some(WireSource::Move(wire)) = &self.wire_source {
            let from = wire.from.clone();
            self.unplug_held();
            self.wire_source = Some(WireSource::Output(from));
        }
        self.cancel_wire();
        cx.notify();
    }

    fn unplug_held(&mut self) {
        if let Some(WireSource::Move(wire)) = &self.wire_source {
            let socket = Socket {
                input: true,
                endpoint: wire.to.clone(),
            };
            self.worker.queue(Edit::Disconnect(socket));
        }
    }

    fn lay_wire(&mut self, at: Pos, window: &mut Window, cx: &mut Context<Self>) {
        self.laid = Some(self.camera.unproject(at));
        if matches!(self.wire_source, Some(WireSource::Move(_))) {
            self.pulled = Some(self.worker.begin_step());
            self.unplug_held();
        }
        self.offer_seats(at, window, cx);
    }

    fn right_click(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        if self.authoring.editing() {
            return;
        }
        if self.wire_source.is_some() && self.laid.is_none() {
            self.open_cable_menu(e.position, window, cx);
        } else if self.drag.is_some() {
            self.escape(cx);
        } else if self.alone {
            return;
        } else if self.panel_up() {
            let whose = self.spot_at(e.position);
            self.open_panel_menu(whose, e.position, window, cx);
        } else {
            let end = match self.node_at(e.position) {
                Some((_, Some(socket))) if socket.endpoint.port == NEW_PORT => return,
                Some((_, Some(socket))) => Ok(socket),
                Some((id, None)) => {
                    let id = id.to_owned();
                    return self.open_card_menu(&id, e.position, window, cx);
                }
                None => match self.wire_at(e.position) {
                    Some(wire) => Err(wire.clone()),
                    None => return self.open_canvas_menu(e.position, window, cx),
                },
            };
            self.open_plug_menu(e.position, end, window, cx);
        }
        cx.notify();
    }

    fn adding(&self, kind: String, saved: Option<Arc<Saved>>, at: Pos) -> Edit {
        let canvas = self.open_group().map(str::to_owned);
        match saved {
            Some(saved) => {
                let goal = Goal::Add { canvas, kind, at };
                Edit::Fit(Box::new(Fit { saved, goal }))
            }
            None => Edit::adding(canvas, kind, at),
        }
    }

    fn add_node(&mut self, kind: String, saved: Option<Arc<Saved>>, at: Pos) {
        let jack = self.jack_of(&kind, saved.as_deref());
        let wire = self.wire_source.clone().filter(|_| self.laid.is_some());
        let edit = self.adding(kind, saved, at);
        let Some(wire) = wire else {
            return self.worker.queue(edit);
        };
        self.swing_to(at + jack.unwrap_or_default());
        let wire = match wire {
            WireSource::Move(wire) => WireSource::Output(wire.from),
            wire => wire,
        };
        let step = self.pulled.take().unwrap_or(self.worker.step());
        let edit = Edit::Plug(Box::new(edit), vec![wire]);
        self.worker.within(step, |worker| worker.queue(edit));
    }

    fn leave_picker(&mut self) {
        self.picker = None;
        if self.laid.is_some() {
            self.cancel_wire();
        }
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
            let cards = self.selected.iter().filter(|id| !self.is_end(id));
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
            camera.scroll(pointer, scroll, held, -2.);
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
        let mut layout = PortLayout::new(FALLBACK_WIDTH, [vec![28.; 0], vec![28.; 2]]);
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
