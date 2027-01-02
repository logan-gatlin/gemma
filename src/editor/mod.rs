mod buffer;
mod cable;
mod carry;
mod catalog;
mod clipboard;
mod compare;
mod controls;
mod digits;
mod disk;
mod display;
mod document;
mod files;
mod film;
mod finger;
mod gather;
mod glide;
pub mod glove;
mod groups;
mod guests;
mod hand;
mod held_key;
mod helper;
mod history;
mod layout;
mod lists;
pub mod motion;
mod packages;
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
mod slots;
mod sources;
mod speaker;
mod stash;
mod surface;
mod tabs;
mod trace;
mod types;
mod typing;
mod untangle;
mod view;
mod watch;
mod ways;
mod web;
mod widget;
mod windows;
mod wires;
mod worker;
mod workspace;
mod wrap;
use carry::{Carry, Flight};
pub use disk::{FULL, blank, plain};
pub(crate) use hand::chat::{FROM_USER, picture as chat_picture};
pub use helper::{serve, tell};
use layout::{CardLayout, FALLBACK_WIDTH};
pub use parcel::{Parcel, amount};
use placement::Placement;
use plan::{Plan, Tracked};
use ports::*;
pub use projects::home::{folder as projects, usual as usual_projects};
pub(crate) use projects::{memory, remembered, revise, stem as project_name};
pub(crate) use stash::nodes::declared_name;
pub use stash::usual as usual_library;
use view::Change;
pub(crate) use view::files::inspect;
use wires::{Lane, WirePath};

use crate::{
    settings::{self, CanvasDrag, Scroll, keys},
    shot::Scenes,
};
use document::TOO_FEW;
use futures::{FutureExt as _, StreamExt, channel::mpsc::UnboundedReceiver};
use gemma::{Connection, Endpoint, ui_metrics::PORT_RADIUS, words};
use gpui::{
    Bounds, Context, FocusHandle, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Pixels, Point, ScrollDelta, Window, point, px, size,
};
pub use sources::ask_for;
use stash::{Fit, Goal, Saved};
pub use stash::{NODES as OWN_NODES, nodes::stem as own_kind};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::Arc,
};
pub use tabs::Tabs;
pub use view::Told;
pub(crate) use worker::Reader;
use worker::{Edit, Edited, Reply, Snapshot, Worker};
pub use worker::{Ended, lend, pack, play};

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

const PAN_DISTANCE: f64 = 4.;
const WHEEL_NOTCH: f32 = 3.;
const LEAST_ZOOM: f32 = -2.;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Camera {
    pan: Pos,
    log_zoom: f32,
}

fn wheel_speed() -> f32 {
    let speed = settings::zoom_speed() as f32;
    if settings::reverse_zoom() {
        -speed
    } else {
        speed
    }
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
        let turn = if scroll.precise() {
            settings::trackpad_scroll()
        } else {
            settings::scroll_wheel()
        };
        if zoom || turn == Scroll::Zoom && !sideways {
            return self.zoom_at(pointer, scroll, least);
        }
        self.pan += match (scroll, shift) {
            (_, true) => point(way.x + way.y, px(0.)),
            _ => way,
        };
    }

    fn zoom_at(&mut self, pointer: Pos, scroll: ScrollDelta, least: f32) {
        let log_delta = match scroll {
            ScrollDelta::Lines(delta) => delta.y / 18.,
            ScrollDelta::Pixels(delta) => f32::from(delta.y) / 324.,
        };
        let next = (self.log_zoom + log_delta * wheel_speed())
            .clamp(least.min(self.log_zoom), -LEAST_ZOOM);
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

impl Berth {
    fn project(self, camera: Camera) -> Self {
        Self {
            at: camera.project(self.at),
            ..self
        }
    }
}

fn lay_out(
    layouts: &mut HashMap<String, CardLayout>,
    id: String,
    layout: CardLayout,
) -> Option<Placement> {
    let size = layout.bounds.size;
    let Some(old) = layouts.insert(id, layout) else {
        return Some(Placement::New);
    };
    let old = old.bounds;
    let grown = size.width > old.size.width || size.height > old.size.height;
    grown.then_some(Placement::Grown(old))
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
const DISCONNECT_AND_CLOSE: &str = "disconnect and close";
const OPEN_PORT: &str = "open port";
const CLOSE_PORT: &str = "close port";

enum Picker {
    Add { aim: Option<Pos> },
    Swap(String),
}

#[derive(Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
struct Socket {
    endpoint: Endpoint,
    input: bool,
}

impl Socket {
    fn closed(plugs: &[Self], id: &str, name: &str, input: bool) -> bool {
        plugs.iter().any(|p| p.matches(id, name, input))
    }

    fn set(plugs: &mut Vec<Self>, socket: Socket, closed: bool) {
        plugs.retain(|p| *p != socket);
        if closed {
            plugs.push(socket);
        }
    }

    fn shut(&self, plugs: &[Socket], snapshot: &worker::Snapshot) -> bool {
        let Endpoint { node, port } = &self.endpoint;
        snapshot.interfaces.get(node).is_some_and(|spec| {
            (spec.covers(self.input, port) || Socket::closed(plugs, node, port, self.input))
                && !self.wired(snapshot)
        })
    }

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
        missing || self.closes(snapshot)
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
    Swap(Box<Swap>, Pos),
    Move(Carry),
    Clip(Box<slots::Slide>),
    Marquee {
        anchor: Pos,
        kept: HashSet<String>,
    },
    Pan {
        by: MouseButton,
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
}

struct Swap {
    id: String,
    kind: String,
    saved: Option<Arc<Saved>>,
    same: bool,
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
    marked: Option<&'a Marked>,
    kind: Option<&'a str>,
    still: bool,
}

#[derive(Default)]
struct Marked {
    settings: Vec<String>,
    hands: Option<HashSet<String>>,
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

fn problem(message: &str) -> String {
    let line = message.lines().next().unwrap_or(message);
    let line = line.trim().trim_start_matches("Error: ");
    if line.chars().count() > 110 {
        format!("{}…", line.chars().take(109).collect::<String>())
    } else {
        line.to_owned()
    }
}

pub fn project_root() -> std::path::PathBuf {
    sources::Paths::local().root
}

pub fn load_project(
    file: std::path::PathBuf,
    setup: Option<&str>,
) -> Result<(std::path::PathBuf, std::path::PathBuf, gemma::Graph), String> {
    let (file, paths, workspace) = workspace::Workspace::project(file, setup)?;
    if let Err(error) = gemma::Project::restore(&paths.root) {
        eprintln!("{error}");
    }
    Ok((file, paths.root, workspace.graph))
}

pub struct Editor {
    worker: Worker,
    focus: FocusHandle,
    layouts: Tracked<HashMap<String, CardLayout>>,
    library_layouts: Layouts,
    measured: catalog::Library,
    measure_layout: bool,
    crowd: HashMap<String, Placement>,
    glides: glide::Glides,
    dock: Option<slots::Dock>,
    clamps: slots::Clamps,
    pace: motion::Clock,
    typography: layout::Typography,
    positions: Tracked<HashMap<String, Pos>>,
    afloat: Tracked<HashMap<String, Flight>>,
    untangling: Option<gpui::Task<()>>,
    shifts: gather::Shifts,
    order: Tracked<Vec<String>>,
    selected: HashSet<String>,
    selected_wire: Option<Connection>,
    hovered_wire: Option<Connection>,
    hovered_port: Option<Socket>,
    plugged: Option<Socket>,
    away: bool,
    hovered_since: std::time::Instant,
    controls: controls::Controls,
    hands: view::Hands,
    cursor: wrap::Cursor,
    camera: Camera,
    viewport: workspace::Viewport,
    look: workspace::Look,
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
    player: view::Player,
    inspection: Option<Box<view::Inspection>>,
    unnamed: Option<String>,
    unshot: Option<(view::Laid, Option<String>)>,
    showroom: view::Showroom,
    popup: Option<view::Popup>,
    offered: Option<std::time::Instant>,
    passages: view::Passages,
    near_popup: Option<controls::Target>,
    flowers: view::Flowers,
    aimed: view::Aimed,
    stash: view::Stash,
    strip: view::Strip,
    authoring: view::Authoring,
    files: files::Files,
    saving: Option<gpui::Task<()>>,
    remembered: Option<std::path::PathBuf>,
    asked: view::Stakes,
    given: view::Stakes,
    lasting: Option<(f64, gemma::Exposure)>,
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
    visit: Option<watch::Visit>,
    host: Option<crate::peers::watch::Host>,
    drawing_due: bool,
    hand: Option<clipboard::Handful>,
}

fn same_rows(old: &gemma::Interface, new: &gemma::Interface) -> bool {
    old.labels == new.labels
        && old.vacant == new.vacant
        && old.inputs.keys().eq(new.inputs.keys())
        && old.outputs.keys().eq(new.outputs.keys())
        && old.groups == new.groups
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
        self.visit.is_none() && self.hidden && self.file().is_none() && !self.opening()
    }

    fn starting(&self) -> bool {
        self.worker.starting() || self.opening()
    }

    fn stopped(&self) -> bool {
        self.worker.stopped()
    }

    fn leaves_nothing(&self, path: &std::path::Path) -> bool {
        let unnamed = projects::home::unnamed(path, projects::home::known().as_deref());
        unnamed && self.worker.snapshot.graph.is_empty()
    }

    fn part(
        &mut self,
        path: &std::path::Path,
        goes: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Task<()> {
        self.host.take();
        if self.visit.take().is_some() {
            return gpui::Task::ready(());
        }
        self.close_inspection();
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
        motion::reduce();
        let film = film::Film::new(scenes);
        let mut editor = Self::with_worker(Worker::start_scene(film.first()), window, cx);
        editor.film = Some(film);
        editor.focus.focus(window, cx);
        editor.roll(window, cx);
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
                this.drop_held(cx);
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
            gemma::devices::end();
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
                        (ready && !editor.worker.placeholders() || editor.waiting()) && ways::lead(cx)
                    });
                    held.unwrap_or_default()
                };
                while held(&this, cx) {
                    cx.background_executor().timer(ways::FRAME).await;
                }
                let takes = this.update(cx, |editor, _| editor.takes_live(&reply));
                if takes.unwrap_or_default() {
                    let _ = cx.update(|window, cx| window.draw(cx).clear(cx));
                    let _ = this.update(cx, |editor, _| editor.canvas.still = false);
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
                        let _reply = crate::touch::reply(reply.name());
                        let setting = matches!(&reply,
                            Reply::Edited(Edited { checked, error: None, layout: None, .. }) if !checked.is_empty()
                        );
                        let drawing = matches!(&reply, Reply::Edited(Edited { drawing: true, .. }));
                        editor.drawing_due = editor.host.is_some() && matches!(
                            reply,
                            Reply::Ready { .. } | Reply::Edited(_) | Reply::Canvas(_) | Reply::Ui { .. }
                        );
                        let change = editor.receive(reply, cx);
                        if std::mem::take(&mut editor.drawing_due) {
                            editor.publish();
                        }
                        let more = editor.worker.dispatch_controls();
                        editor.show(change, drawing || setting && more, window, cx);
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
            plugged: None,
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
            glides: Default::default(),
            dock: None,
            clamps: slots::Clamps::default(),
            pace: Default::default(),
            typography: layout::Typography::new(window),
            positions: Default::default(),
            afloat: Default::default(),
            untangling: None,
            shifts: Default::default(),
            order: Default::default(),
            camera: Camera::default(),
            viewport: Default::default(),
            look: Default::default(),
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
            player: view::Player::default(),
            inspection: None,
            unnamed: None,
            unshot: None,
            showroom: view::Showroom::new(window, cx),
            popup: None,
            offered: None,
            passages: Default::default(),
            near_popup: None,
            flowers: view::Flowers::default(),
            aimed: view::Aimed::default(),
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
            visit: None,
            host: None,
            drawing_due: false,
            hand: None,
        }
    }

    fn with_groups(&self, change: Change) -> Change {
        match change {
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

    fn effect(&self, reply: &Reply, cx: &gpui::App, measure: &mut HashSet<String>) -> Change {
        let before = &self.worker.snapshot;
        let (new, status) = match reply {
            Reply::Frame(Ok((frame, status))) => (frame, status),
            Reply::Layout {
                result: Ok(frame), ..
            }
            | Reply::Landed(Ok(frame)) => (frame, &self.worker.status),
            Reply::Landed(Err(_)) => return Change::Nothing,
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
                let specs = snapshot.interfaces.iter().zip(before.interfaces.values());
                let changed = specs.filter_map(|((id, spec), old)| {
                    (!Arc::ptr_eq(old, spec) && old != spec).then_some(id)
                });
                let ids = changed.chain(checked);
                return self.with_groups(Change::Cards(ids.cloned().collect()));
            }
            _ => return Change::All,
        };
        let change = self.preview_change(new, matches!(reply, Reply::Frame(_)), measure);
        if matches!(change, Change::Nothing)
            && (!self.worker.status.looks_like(status)
                || self.shows_clock(cx) && self.worker.status.second() != status.second())
        {
            Change::Bars
        } else {
            change
        }
    }

    fn preview_change(
        &self,
        new: &worker::Previews,
        live: bool,
        measure: &mut HashSet<String>,
    ) -> Change {
        let old = &self.worker.previews;
        let mut faces = HashSet::new();
        let mut cards = HashSet::new();
        let state = if live { new } else { old };
        let (errors, flowing) = (&state.errors, &state.flowing);
        for (id, next) in &new.displays {
            if !self.worker.snapshot.interfaces.contains_key(id) {
                continue;
            }
            let previous = old.displays.get(id);
            if previous.is_some_and(|prev| Arc::ptr_eq(prev, next)) {
                continue;
            }
            if previous.is_none_or(|prev| !prev.same_layout(next)) {
                measure.insert(id.clone());
            }
            if previous.is_some_and(|prev| prev.same_case(next))
                && old.errors.get(id) == errors.get(id)
            {
                faces.insert(id.clone());
            } else {
                cards.insert(id.clone());
            }
        }
        if old.errors != *errors {
            for id in old.errors.keys().chain(errors.keys()) {
                if old.errors.get(id) != errors.get(id) {
                    cards.insert(id.clone());
                }
            }
        }
        if old.flowing != *flowing || old.errors != *errors {
            cards.extend(self.group_cards().map(str::to_owned));
        }
        if !faces.is_empty() && live {
            self.with_groups(Change::Values { faces, cards })
        } else if !faces.is_empty() || !cards.is_empty() {
            cards.extend(faces);
            self.with_groups(Change::Cards(cards))
        } else if old.flowing != *flowing
            || old.channels != new.channels
            || old.sample != new.sample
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
        if self.inspection.is_some() {
            match &reply {
                Reply::Edited(_)
                | Reply::Canvas(_)
                | Reply::Ready { .. }
                | Reply::Ui { .. }
                | Reply::Failed(_) => self.end_inspection(),
                Reply::Frame(Ok((frame, _)))
                    if self.compared_controls().is_some_and(|controls| {
                        frame.displays.iter().any(|(id, display)| {
                            display.limits.is_some()
                                && controls.get(id).is_some_and(|c| c.hands.is_none())
                        })
                    }) =>
                {
                    cx.notify()
                }
                _ => {}
            }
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
        if matches!(reply, Reply::Lent) {
            if self.host.is_none()
                && let Some(offer) = self.worker.fleet.invitation()
                && let Err(error) = self.share(Some(offer))
            {
                self.refuse(error);
            }
            if self.host.is_some() {
                cx.notify();
            }
            let _ = self.worker.receive(reply);
            return Change::Cards(self.group_cards().map(str::to_owned).collect());
        }
        if matches!(
            reply,
            Reply::Disk(..)
                | Reply::RestoreFailed(_)
                | Reply::SourcesChanged(_)
                | Reply::ReloadStatus(_)
                | Reply::ReloadAgain(_)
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
                if let Some(path) = self.worker.redrawn() {
                    self.open_file(path, cx);
                }
            }
            return change;
        }
        if let Reply::Canvas(layout) = &mut reply
            && self.meet_view(layout)
        {
            let _ = self.worker.receive(reply);
            return Change::Bars;
        }
        let mut changed = HashSet::new();
        let mut change = self.effect(&reply, cx, &mut changed);
        let same_cards = matches!(&reply, Reply::Edited(edit) if
            edit.snapshot.interfaces.keys().eq(self.worker.snapshot.interfaces.keys()));
        let stood = self.before(&reply);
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
                self.follow_entry(&edited.snapshot);
                self.record_edit(edited);
                if let Some(socket) = edited.shut.as_deref() {
                    Socket::set(&mut self.controls.plugs, socket.clone(), true);
                }
            }
        }
        let early = matches!(reply, Reply::Ready { .. }) && std::mem::take(&mut self.look.early);
        let save = match &reply {
            Reply::Edited(edited) => {
                edited.layout.is_none() && edited.error.is_none() && !self.worker.dragged_edit()
            }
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
        if submitted
            && let Reply::Edited(Edited {
                added: Some((id, at)),
                library: Some(library),
                snapshot,
                ..
            }) = &mut reply
        {
            self.authoring.created = Some(id.clone());
            if let Some(view) = self.viewport.size()
                && let Some(node) = snapshot.node(id)
                && let Some(definition) = library.get(&node.kind)
            {
                let layout = self.library_layout(definition);
                let aim = self.camera.unproject(placement::window(view).center());
                *at = self.block_near(layout.footprint(), aim, view);
                self.library_layouts.insert(node.kind.clone(), layout);
                self.reveal_new(&node.kind, None, *at, view);
            }
        }
        if matches!(reply, Reply::Failed(_)) {
            self.store_workspace();
        }
        let stopped = self.worker.submission_stopped(&reply);
        let updates = match &reply {
            Reply::Edited(Edited { faces, .. }) => Some(faces),
            Reply::Ui { displays, .. } => Some(displays),
            _ => None,
        };
        let mut retitled = matches!(reply, Reply::Edited(_) | Reply::Ready { .. });
        let full_layout = match &reply {
            Reply::Edited(Edited {
                snapshot,
                checked,
                library: None,
                layout: None,
                ..
            }) if !checked.is_empty() => {
                retitled = false;
                let before = &self.worker.snapshot.interfaces;
                let mut known = before.values();
                for (id, spec) in &snapshot.interfaces {
                    let old = if same_cards {
                        known.next()
                    } else {
                        before.get(id)
                    };
                    if old.is_some_and(|old| Arc::ptr_eq(old, spec)) {
                        continue;
                    }
                    if old.is_none_or(|old| !same_rows(old, spec)) {
                        changed.insert(id.clone());
                    }
                }
                false
            }
            Reply::Edited(Edited {
                snapshot,
                layout: None,
                ..
            }) => {
                changed.extend(self.worker.snapshot.reshaped(snapshot));
                false
            }
            Reply::Ready {
                snapshot,
                controls: Some(controls),
                ..
            } if self.worker.foresaw(snapshot) => {
                let before = &self.worker.snapshot.interfaces;
                let same = |id: &String, spec: &gemma::Interface| {
                    let old = before.get(id);
                    old.is_some_and(|old| same_rows(old, spec) && old.slots == spec.slots)
                };
                let specs = snapshot.interfaces.iter();
                let other = specs.filter(|(id, spec)| !same(id, spec));
                changed.extend(other.map(|(id, _)| id.clone()));
                let known = &self.worker.previews.displays;
                let displays = controls.displays.iter();
                let other = displays.filter(|(id, next)| {
                    let last = known.get(*id);
                    last.is_none_or(|last| !last.same_layout(next))
                });
                changed.extend(other.map(|(id, _)| id.clone()));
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
            Reply::Ready { note, .. } => (None, None, note.take()),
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
        let mut brought = None;
        let mut grouped = None;
        let mut split = None;
        let mut named = None;
        if let Reply::Edited(Edited {
            snapshot,
            added,
            placed,
            switched,
            channel,
            port,
            error,
            seated,
            library,
            ..
        }) = &reply
        {
            fresh = added.is_some();
            brought = added.as_ref().map(|(id, _)| id.clone());
            if let Some((id, _)) = added {
                split = Some((id.clone(), self.worker.snapshot.graph.connections.clone()));
            }
            self.follow_ports(snapshot, library.as_ref());
            if restored.is_none() && landing.is_none() && switched.is_none() {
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
            if !same_cards {
                let stays = |id: &String| snapshot.interfaces.contains_key(id);
                self.order.keep(stays);
                self.positions.keep(stays);
            }
            let open = self.open_group().map(str::to_owned);
            self.selected.retain(|id| {
                snapshot.interfaces.contains_key(id) && snapshot.routes.home(id) == open.as_deref()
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
            if let Some(layout) = switched {
                *self.positions = layout.places();
                self.controls.plugs = layout.plugs.clone();
                *self.order = layout.stack().to_vec();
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
                if self.positions.insert(id.clone(), *position).is_none() {
                    self.order.push(id.clone());
                }
            }
            if let Some(channel) = channel {
                self.unnamed = Some(channel.clone());
            }
            if let (Some((id, _)), Some((laid, card @ None))) = (added, &mut self.unshot)
                && snapshot
                    .node(id)
                    .is_some_and(|node| node.kind == laid.kind())
            {
                *card = Some(id.clone());
            }
            if error.is_some() {
                self.unshot = None;
            }
            if let Some((id, position)) = added {
                self.arrived(id, *position);
                self.positions.insert(id.clone(), *position);
                self.order.push(id.clone());
                if snapshot.routes.home(id) == self.open_group() {
                    self.select_card(id, false);
                }
            }
        }
        let edited = matches!(reply, Reply::Edited(_));
        let made = self.worker.step_made().filter(|_| edited);
        let held = self.worker.connecting().filter(|_| edited);
        let held = held.map(|(wire, end)| (wire.clone(), end.clone()));
        let replaced = matches!(&reply, Reply::Edited(edit) if edit.replacement.is_some());
        let result = self.worker.receive(reply);
        if replaced {
            self.restart_previews(cx);
        }
        if !self.worker.worn.is_empty() {
            let worn = std::mem::take(&mut self.worker.worn);
            cx.background_executor()
                .spawn(async move { drop(worn) })
                .detach();
        }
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
        let reloaded = restored.is_some();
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
            let snapshot = &self.worker.snapshot;
            self.controls.plugs.retain(|plug| plug.can_close(snapshot));
        }
        if full_layout {
            self.relayout();
        } else if edited || !changed.is_empty() {
            if retitled {
                changed.extend(self.retitled());
            }
            self.remeasure(&mut changed, same_cards);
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
        if let Some(stood) = stood {
            self.shift(stood, brought.as_deref());
        }
        if edited && !reloaded && matches!(change, Change::All) {
            change = Change::Graph;
        }
        self.meet_entry();
        let released = works && self.settle_drags();
        if released || save && (!package || library_changed) {
            if works && !released {
                self.worker.worked();
            }
            self.save_as_it_is(cx);
        }
        if !changed.is_empty() {
            let groups: Vec<_> = self.group_cards().map(str::to_owned).collect();
            self.canvas.owe(groups.into_iter().chain(changed));
        }
        change
    }

    fn sketch(&mut self, kinds: catalog::Kinds, cx: &mut Context<Self>) -> Change {
        if !self.worker.starting() && !self.worker.waiting() {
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

    fn library_layout(&self, t: &catalog::NodeKind) -> CardLayout {
        CardLayout::measured(
            &t.interface,
            t.display.card.as_ref(),
            &t.metadata.name,
            &|label, role| self.typography.width(label, role),
        )
    }

    fn meet_library(&mut self) {
        self.stash.melt();
        self.showroom.restale();
        let library = &self.worker.library;
        self.showroom.follow(&self.measured, library);
        let changed = self.library_layouts.extract_if(|kind, _| {
            let mut both = self.measured.get(kind).zip(library.get(kind)).into_iter();
            !both.any(|(old, new)| new.listed && Arc::ptr_eq(old, new))
        });
        let changed: HashMap<_, _> = changed.collect();
        self.measured.clone_from(library);
        for (kind, t) in library {
            if !t.listed || self.library_layouts.contains_key(kind) {
                continue;
            }
            let mut layout = self.library_layout(t);
            let known = changed.get(kind).and_then(|old| old.survey.as_ref());
            layout.recall(known);
            self.measure_layout |= layout.needs_measurement();
            self.library_layouts.insert(kind.clone(), layout);
        }
        self.meet_faces();
    }

    fn retitled(&self) -> Vec<String> {
        let snapshot = &self.worker.snapshot;
        let nodes = snapshot.graph.nodes.iter();
        let renamed = nodes.filter(|node| {
            let card = self.layouts.get(&node.id);
            card.is_some_and(|card| card.title != self.worker.title(node))
        });
        renamed.map(|node| node.id.clone()).collect()
    }

    fn remeasure(&mut self, changed: &mut HashSet<String>, same_cards: bool) {
        changed.extend(self.regrouped(changed));
        let parents: HashSet<_> = changed
            .iter()
            .flat_map(|id| self.worker.snapshot.ancestors(id))
            .map(str::to_owned)
            .collect();
        changed.extend(parents);
        if !same_cards || !changed.is_empty() {
            self.relayout_cards(Some(changed));
        }
    }

    fn relayout(&mut self) {
        self.relayout_cards(None);
    }

    fn relayout_cards(&mut self, changed: Option<&HashSet<String>>) {
        let specs = &self.worker.snapshot.interfaces;
        self.layouts.keep(|id| specs.contains_key(id));
        let displays = &self.worker.previews.displays;
        for (id, mut layout) in self.laid_out(&self.worker.snapshot, displays, changed) {
            self.cables.reserve_rows(&id, &mut layout);
            let old = self.shown(&id).cloned();
            self.glides.leave(&id, old.as_ref(), &layout);
            layout.keep_size(self.layouts.get(&id));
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
            if same(id) {
                continue;
            }
            let Some(spec) = snapshot.interfaces.get(id) else {
                continue;
            };
            let title = self.worker.title(node);
            let card = displays.get(id).and_then(|display| display.card.as_ref());
            let mut layout = CardLayout::measured(spec, card, title, &width);
            let listed = self.library_layouts.get(&node.kind);
            let known = [self.layouts.get(id), listed].into_iter().flatten();
            let known = known.filter_map(|layout| layout.survey.as_ref());
            layout.recall(known.chain(self.worker.surveyed(id)));
            layouts.push((id.clone(), layout));
        }
        for group in &snapshot.graph.groups {
            let spare = |input, caption| {
                self.visit
                    .is_none()
                    .then_some(layout::Spare { input, caption })
            };
            if !same(&group.id) {
                let spec = &snapshot.interfaces[&group.id];
                let doors = groups::doors(snapshot, displays, group);
                let layout = CardLayout::group(spec, doors, &width);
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
            layout: self.shown(id).expect("a card"),
            scale: self.camera.scale(),
            sign: None,
            pick: None,
            marked: None,
            kind: None,
            still: false,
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
            marked: None,
            kind: Some(kind),
            still: true,
        })
    }

    fn held_layout(&self, kind: &str, saved: Option<&Saved>, alone: bool) -> Option<&CardLayout> {
        match saved {
            Some(saved) => Some(self.cast(saved)?.layout(alone)),
            None => self.library_layouts.get(kind),
        }
    }

    fn card_bounds(&self, id: &str) -> Bounds<Pixels> {
        self.card_bounds_at(self.card_data(id), self.seen_at(id).expect("a card"))
    }

    fn card_bounds_at(&self, card: CardData<'_>, position: Pos) -> Bounds<Pixels> {
        let mut bounds = self.bounds_at(card.layout, position);
        bounds.size = bounds.size.map(|v| v * self.card_scale(card.id));
        bounds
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
            self.selected_wire = None;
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
        socket.shut(&self.controls.plugs, &self.worker.snapshot)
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
        if self.shut(socket) {
            return Some((OPEN_PORT, None));
        }
        if socket.input && spec?.removable(&end.port) {
            return remove();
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
                (DISCONNECT_AND_CLOSE, Some(Edit::Close(socket.clone())))
            } else {
                (CLOSE_PORT, None)
            });
        }
        disconnect
    }

    fn toggle_port(&mut self, socket: Socket, cx: &mut Context<Self>) {
        let closed = !self.shut(&socket);
        self.set_port(socket, closed, cx);
    }

    fn set_port(&mut self, socket: Socket, closed: bool, cx: &mut Context<Self>) {
        self.record_step(if closed { CLOSE_PORT } else { OPEN_PORT });
        Socket::set(&mut self.controls.plugs, socket, closed);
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
        self.drop_head(&end);
        let from = self.wire_source.take().unwrap();
        self.plugged = Some(end.clone());
        self.worker.queue(Edit::Connect(from, end.endpoint));
    }

    fn start(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.press_slot(e, cx)
            || self.drag.is_some()
            || self.authoring.editing()
            || self.shifts.missed
        {
            return;
        }
        self.settle_view();
        self.pointer = e.position;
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
                by: e.button,
                offset: p,
                still: true,
            });
        } else if self.wire_source.is_some() {
            match self.target_at(self.pointer, Some(e.button)) {
                Some((_, Some(end))) if self.grips(&end) => {
                    self.drag = Some(Drag::Wire { again: true });
                }
                Some((_, Some(end))) => self.complete_wire(end, false),
                Some((_, None)) => self.cancel_wire(),
                None => self.drag = Some(Drag::Wire { again: true }),
            }
        } else if let Some((id, socket)) = self.target_at(self.pointer, Some(e.button)) {
            let id = id.to_owned();
            if socket.is_none() && e.click_count == 2 && !e.modifiers.modified() {
                let view = self.canvas_size(window);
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
            } else if self.selected.contains(&id) && !self.worker.snapshot.parents.contains_key(&id)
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
                self.look_over(e.position, self.canvas_size(window));
                cx.notify();
                return;
            }
            let moves = settings::canvas_drag() == CanvasDrag::Pan && !e.modifiers.shift;
            self.drag = Some(if moves {
                Drag::Pan {
                    by: e.button,
                    offset: p,
                    still: true,
                }
            } else {
                Drag::Marquee { anchor: p, kept }
            });
        }
        cx.notify();
    }

    fn update_hover(&mut self, cx: &gpui::App) -> bool {
        let mut port = None;
        let mut wire = None;
        if !self.away
            && self.drag.is_none()
            && self.wire_source.is_none()
            && self.canvas_focused(cx)
            && !self.on_player(self.pointer, cx)
        {
            if let Some((_, socket)) = self.node_at(self.pointer) {
                port = socket;
            } else {
                wire = self.wire_at(self.pointer).cloned();
            }
            self.plugged = self.plugged.take().filter(|end| port.as_ref() == Some(end));
        }
        let clip = self.hot_clip();
        let changed_clip = self.clamps.hot != clip;
        self.clamps.hot = clip;
        let changed_port = self.hovered_port != port;
        if changed_clip || changed_port || self.hovered_wire != wire {
            self.hovered_since = std::time::Instant::now();
        }
        if changed_port {
            let sockets = [&self.hovered_port, &port].into_iter().flatten();
            self.canvas.owe(sockets.map(|s| s.endpoint.node.clone()));
        }
        let repaint = changed_clip || changed_port || self.hovered_wire.is_some() || wire.is_some();
        self.hovered_port = port;
        self.hovered_wire = wire;
        repaint
    }

    fn pointer_back(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.pointer = window.mouse_position();
        self.update_hover(cx);
        self.redraw(cx);
        cx.notify();
    }

    fn pointer_left(&mut self, cx: &mut Context<Self>) {
        self.away = true;
        if self.update_hover(cx) {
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
        if !held
            && self.picker.is_none()
            && (self.update_hover(cx) || self.touches_others() || self.resighted(window, cx))
        {
            self.redraw(cx);
        }
    }

    fn motion(&mut self, e: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        let held = self.drag.is_some() || self.wire_source.is_some();
        if !held || self.picker.is_some() || self.authoring.editing() {
            return;
        }
        if let Some(Drag::Control(drag)) = &self.drag
            && drag.travel.steers
            && !e.dragging()
        {
            self.drop_held(cx);
            return;
        }
        if matches!(self.drag, Some(Drag::Pan { .. })) && e.pressed_button.is_none() {
            self.drag = None;
            self.redraw(cx);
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
                if drag.last.0 == pointer {
                    self.drag = Some(Drag::Control(drag));
                    return;
                }
                let typing = self.controls.entry.is_some();
                let before = self.worker.deeds();
                self.update_control(&mut drag, pointer, e.modifiers.shift);
                let changed = typing != self.controls.entry.is_some();
                let node = &drag.gesture.target().node;
                if changed {
                    self.canvas.owe([node.clone()]);
                }
                if !changed && before == self.worker.deeds() {
                    self.drag = Some(Drag::Control(drag));
                    return;
                }
                let display = self.worker.previews.displays.get(node);
                let same = display.is_some_and(|face| drag.shown.as_ptr() == Arc::as_ptr(face));
                if !same && let Some(face) = display {
                    drag.shown = Arc::downgrade(face);
                }
                self.drag = Some(Drag::Control(drag));
                if self.canvas.due {
                    return;
                }
                if same && !changed {
                    self.ask(window, cx);
                    return;
                }
            }
            Some(Drag::Move(_)) => self.carry(),
            Some(Drag::Clip(_)) => self.pull_clip(),
            Some(Drag::Create { .. }) => self.seek_slot(),
            &Some(Drag::Pan { by, offset, still }) => {
                let pan = self.pointer - offset * self.camera.scale();
                if !still || (pan - self.camera.pan).magnitude() >= PAN_DISTANCE {
                    self.camera.pan = pan;
                    let still = false;
                    self.drag = Some(Drag::Pan { by, offset, still });
                }
            }
            _ => (),
        }
        self.redraw(cx);
    }

    fn press_still(&mut self) {
        let Some(Drag::Pan {
            by,
            offset,
            still: true,
        }) = self.drag
        else {
            return;
        };
        if by == MouseButton::Left {
            self.selected.clear();
            return;
        }
        let card = self
            .node_at(self.camera.project(offset))
            .map(|(id, _)| id.to_owned());
        if let Some(id) = card.filter(|id| !self.selected.remove(id)) {
            self.select_card(&id, true);
        }
    }

    fn finish(&mut self, e: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.act_at(e.position);
        if e.button == MouseButton::Left && self.controls.sliding.take().is_some() {
            if self.settle_drags() {
                self.save_as_it_is(cx);
            }
            cx.notify();
        }
        if self.authoring.editing() {
            return;
        }
        let button = match self.drag {
            Some(Drag::Pan { by, .. }) => by,
            _ => MouseButton::Left,
        };
        if e.button != button {
            return;
        }
        self.pointer = e.position;
        if matches!(self.drag, Some(Drag::Clip(_))) {
            self.release_clip();
            cx.notify();
            return;
        }
        if matches!(self.drag, Some(Drag::Create { .. })) {
            self.seek_slot();
        }
        self.press_still();
        if self.marquee().is_some() {
            let cards = self.order.iter();
            let cards = cards.filter(|id| {
                self.here(id)
                    && !self.worker.snapshot.parents.contains_key(*id)
                    && self.marks(id, || self.card_bounds(id))
            });
            self.selected = cards.cloned().collect();
        }
        self.carry();
        if self.hand.is_some() && self.dock.as_ref().is_some_and(|dock| dock.error.is_some()) {
            self.empty_hand(cx);
            cx.notify();
            return;
        }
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
        let drag = match drag {
            Drag::Control(mut control) => {
                let (steers, shift) = (control.travel.steers, e.modifiers.shift);
                let at = match steers {
                    true => self.last_turn(&mut control, Some(e.position), shift),
                    false => e.position,
                };
                self.finish_control(*control, at, shift);
                if self.settle_drags() {
                    self.save_as_it_is(cx);
                }
                cx.notify();
                return;
            }
            drag => drag,
        };
        let view = window.viewport_size();
        if e.position.x >= px(0.)
            && e.position.x < view.width
            && e.position.y >= px(BAR)
            && e.position.y < view.height
        {
            match drag {
                Drag::Create {
                    kind,
                    saved,
                    initial,
                    press,
                } => {
                    if self.add_in_slot(&kind, saved.as_ref()) {
                        cx.notify();
                        return;
                    }
                    let position = self.drop_position(&kind, saved.as_deref(), initial, press);
                    self.let_go(position);
                    self.reveal_new(&kind, saved.as_deref(), position, view);
                    self.add_node(kind, saved, position);
                }
                Drag::Swap(swap, _) => {
                    if let Some(position) = self.positions.get(&swap.id).copied() {
                        self.settle_on(position);
                        self.replace(*swap, view);
                    }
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
                _ => (),
            }
        } else if self.laid.is_some() {
            self.cancel_wire();
        }
        self.dock(None);
        cx.notify();
    }

    fn set_down(&mut self, e: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Drag::Wire { again }) = self.drag else {
            return;
        };
        let near = || {
            let wire = self.wire_source.as_ref()?;
            let root = self.anchor(wire.anchor(), wire.from_input())?;
            Some((self.camera.project(root.at) - e.position).magnitude() < SLACK)
        };
        let near = near() == Some(true);
        if self.node_at(e.position).is_some() || !again && near {
            return;
        }
        self.pointer = e.position;
        self.drag = None;
        match &self.wire_source {
            Some(WireSource::Move(wire)) => {
                let from = wire.from.clone();
                self.unplug_held();
                self.wire_source = Some(WireSource::Output(from));
                self.cancel_wire();
            }
            Some(_) if !near => self.lay_wire(e.position, window, cx),
            _ => self.cancel_wire(),
        }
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
        if self.authoring.editing() || self.shifts.missed {
            return;
        }
        if self.wire_source.is_some() && self.laid.is_none() {
            self.open_cable_menu(e.position, window, cx);
        } else if self.drag.is_some() {
            self.escape(cx);
        } else {
            let end = match self.target_at(e.position, Some(e.button)) {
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
        self.stash.stop_seeing();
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
