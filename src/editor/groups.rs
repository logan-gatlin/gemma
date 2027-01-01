use super::{
    controls::{Entry, Input, Target},
    display::{Display, Surface},
    layout::Door,
    motion::Glide,
    placement::{Spot, free_position},
    workspace::Viewport,
    *,
};
use gemma::{Endpoint, Graph, NodeGroup, Place, Routes};

const SMALLEST: f32 = 0.001;
const FARTHEST: f32 = 2.;
const LARGEST_GLIMPSE: f32 = 0.3;
const GLIMPSE_MARGIN: f32 = 9.;
const AISLE: f32 = 4. * GRID;

#[derive(Clone)]
struct Level {
    group: String,
    camera: Camera,
    viewport: Viewport,
}

#[derive(Clone)]
struct Dive {
    from: Camera,
    to: Camera,
    share: Glide,
}

#[derive(Clone)]
struct Flight {
    depth: usize,
    share: Glide,
    left: Option<Left>,
    area: Bounds<Pixels>,
}

#[derive(Clone)]
struct Left {
    levels: Vec<Level>,
    camera: Camera,
    viewport: Viewport,
}

pub(super) struct Stepped {
    camera: Camera,
    left: Option<usize>,
}

#[derive(Clone, Default)]
pub(super) struct Levels {
    open: Vec<Level>,
    flight: Option<Flight>,
    dive: Option<Dive>,
    glide: Option<Glide>,
    left: Option<Camera>,
}

impl Levels {
    pub fn groups(&self) -> impl DoubleEndedIterator<Item = &str> + ExactSizeIterator {
        self.open.iter().map(|level| level.group.as_str())
    }

    pub fn views<'a>(
        &'a mut self,
        camera: &'a mut Camera,
        viewport: &'a mut Viewport,
    ) -> impl Iterator<Item = (&'a mut Camera, &'a mut Viewport)> {
        let around = self.open.iter_mut();
        let around = around.map(|level| (&mut level.camera, &mut level.viewport));
        around.chain([(camera, viewport)])
    }

    pub fn outermost<'a>(
        &'a mut self,
        camera: Camera,
        viewport: &'a mut Viewport,
    ) -> (Camera, &'a mut Viewport) {
        match self.open.first_mut() {
            Some(level) => (level.camera, &mut level.viewport),
            None => (camera, viewport),
        }
    }

    fn leave(
        &mut self,
        depth: usize,
        camera: &mut Camera,
        viewport: &mut Viewport,
    ) -> Option<Left> {
        if depth >= self.open.len() {
            return None;
        }
        let levels = self.open.split_off(depth);
        let view = viewport.size();
        let left = Left {
            camera: std::mem::replace(camera, levels[0].camera),
            viewport: std::mem::replace(viewport, levels[0].viewport.clone()),
            levels,
        };
        if let Some(view) = view.filter(|_| viewport.size().is_some()) {
            viewport.update(camera, view, &[]);
        }
        Some(left)
    }

    fn return_to(&mut self, mut left: Left, camera: &mut Camera, viewport: &mut Viewport) {
        left.levels[0].camera = std::mem::replace(camera, left.camera);
        left.levels[0].viewport = std::mem::replace(viewport, left.viewport);
        self.open.extend(left.levels);
    }

    fn step_in(&mut self, camera: &mut Camera) -> Stepped {
        let flight = self.flight.as_ref();
        let left = flight.and_then(|flight| Some((flight.depth, flight.left.clone()?)));
        let stepped = Stepped {
            camera: *camera,
            left: left.as_ref().map(|(depth, _)| *depth),
        };
        if let Some((_, mut left)) = left {
            left.levels[0].camera = std::mem::replace(camera, left.camera);
            self.open.extend(left.levels);
        }
        stepped
    }

    fn step_home(&mut self, stepped: &Stepped, camera: &mut Camera) {
        *camera = stepped.camera;
        if let Some(depth) = stepped.left {
            self.open.truncate(depth);
        }
    }

    fn standing(&self, routes: &Routes, graph: &Graph) -> usize {
        let mut around = None;
        let standing = self.groups().take_while(|group| {
            let there = graph.group(group).is_some() && routes.home(group) == around;
            around = Some(*group);
            there
        });
        standing.count()
    }
}

impl Camera {
    pub(super) fn framing(bounds: Bounds<Pixels>, area: Bounds<Pixels>, most: f32) -> Self {
        let scale = (area.size.width / bounds.size.width)
            .min(area.size.height / bounds.size.height)
            .clamp(SMALLEST, most);
        Self {
            pan: area.center() - bounds.center() * scale,
            log_zoom: scale.log2(),
        }
    }

    pub(super) fn over(
        cards: &[Bounds<Pixels>],
        view: gpui::Size<Pixels>,
        most: f32,
    ) -> Option<Self> {
        let all = cards.iter().copied().reduce(|a, b| a.union(&b))?;
        let mut camera = Self::framing(all, view::clear_area(view), most);
        camera.keep_visible(cards, view);
        Some(camera)
    }

    fn near(&self, other: &Self) -> bool {
        let still = (self.pan - other.pan).magnitude() < 2.;
        still && (self.log_zoom - other.log_zoom).abs() < 0.01
    }

    pub(super) fn least_zoom(cards: &[Bounds<Pixels>], view: gpui::Size<Pixels>) -> f32 {
        let all = cards.iter().copied().reduce(|a, b| a.union(&b));
        all.map_or(LEAST_ZOOM, |all| {
            Self::framing(all, view::clear_area(view), LEAST_ZOOM.exp2()).log_zoom
        })
    }

    pub(super) fn keep_visible(&mut self, cards: &[Bounds<Pixels>], view: gpui::Size<Pixels>) {
        let area = view::clear_area(view);
        let seen = |card: &Bounds<Pixels>| {
            Bounds::new(self.project(card.origin), self.project_size(card.size)).intersects(&area)
        };
        if !cards.iter().any(seen) {
            let center = self.unproject(view.center());
            let distance = |card: &Bounds<Pixels>| (card.center() - center).magnitude();
            if let Some(near) = cards
                .iter()
                .min_by(|a, b| distance(a).total_cmp(&distance(b)))
            {
                self.pan = view.center() - near.center() * self.scale();
            }
        }
    }

    fn pull_in(&mut self, all: Bounds<Pixels>, area: Bounds<Pixels>, view: gpui::Size<Pixels>) {
        let shift = |start: Pixels, end: Pixels, low: Pixels, high: Pixels, span: Pixels| {
            let (min, max) = (low - start, high - end);
            if end - start > span {
                px(0.)
            } else if min > max {
                (span - start - end) * 0.5
            } else {
                px(0.).clamp(min, max)
            }
        };
        let start = self.project(all.origin);
        let end = self.project(all.bottom_right());
        self.pan.x += shift(start.x, end.x, area.left(), area.right(), view.width);
        self.pan.y += shift(start.y, end.y, area.top(), area.bottom(), view.height);
    }

    pub(super) fn sees_enough(self, cards: &[Bounds<Pixels>], view: gpui::Size<Pixels>) -> bool {
        let area = |bounds: Bounds<Pixels>| {
            let [width, height] = [bounds.size.width, bounds.size.height].map(f32::from);
            width.max(0.) * height.max(0.)
        };
        let window = Bounds::new(Pos::default(), view);
        let cards = cards.iter().map(|card| {
            let card = Bounds::new(self.project(card.origin), self.project_size(card.size));
            (area(card), area(card.intersect(&window)))
        });
        let (all, seen) = cards.fold((0., 0.), |(all, seen), card| (all + card.0, seen + card.1));
        3. * seen >= area(window).min(all)
    }

    fn showing(self, cards: Bounds<Pixels>, view: gpui::Size<Pixels>) -> Option<Self> {
        let seen = Bounds::new(self.project(cards.origin), self.project_size(cards.size));
        if seen.is_contained_within(&placement::window(view)) {
            return None;
        }
        Some(self.bring_into(cards, view::clear_area(view), view))
    }

    pub(super) fn bring_into(
        mut self,
        cards: Bounds<Pixels>,
        area: Bounds<Pixels>,
        view: gpui::Size<Pixels>,
    ) -> Self {
        let size = self.project_size(cards.size);
        if size.width > area.size.width || size.height > area.size.height {
            return Self::framing(cards, area, self.scale());
        }
        self.pull_in(cards, area, view);
        self
    }

    fn through(self, outer: Self) -> Self {
        Self {
            pan: outer.project(self.pan),
            log_zoom: self.log_zoom + outer.log_zoom,
        }
    }

    fn towards(self, end: Self, t: f32) -> Self {
        if t >= 1. {
            return end;
        }
        let log_zoom = self.log_zoom + (end.log_zoom - self.log_zoom) * t;
        let (a, b) = (self.scale(), end.scale());
        let share = if (b - a).abs() > 1e-4 * b {
            (log_zoom.exp2() - a) / (b - a)
        } else {
            t
        };
        Self {
            pan: self.pan + (end.pan - self.pan) * share,
            log_zoom,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Inside {
    pub nodes: Vec<usize>,
    pub ends: Vec<String>,
    pub wires: Vec<usize>,
}

impl Inside {
    pub fn of_all(graph: &Graph, routes: &Routes) -> HashMap<String, Self> {
        let groups = graph.groups.iter().map(|group| group.id.as_str());
        let mut all: HashMap<_, _> = groups.map(|id| (id, Self::default())).collect();
        if all.is_empty() {
            return HashMap::new();
        }
        let around = |id| std::iter::successors(routes.home(id), |group| routes.home(group));
        let nodes: HashSet<_> = graph.nodes.iter().map(|node| node.id.as_str()).collect();
        let (mut feeding, mut leaving) = (HashSet::new(), HashSet::new());
        for (i, wire) in graph.connections.iter().enumerate() {
            let to = wire.to.node.as_str();
            let home = routes.home(to);
            if let Some(inside) = home.and_then(|home| all.get_mut(home)) {
                inside.wires.push(i);
            }
            let Some(source) = routes.source(&wire.from) else {
                continue;
            };
            let from = source.node.as_str();
            if nodes.contains(to) {
                let both = around(to).filter(|group| around(from).any(|other| other == *group));
                feeding.extend(both.map(|group| (group, from)));
            } else if let Some(home) = home.filter(|_| !all.contains_key(to)) {
                leaving.insert((home, from));
            }
        }
        for (i, node) in graph.nodes.iter().enumerate() {
            for group in around(&node.id) {
                let end = (group, node.id.as_str());
                let inside = all.get_mut(group).expect("a group around a node");
                inside.nodes.push(i);
                if leaving.contains(&end) || !feeding.contains(&end) {
                    inside.ends.push(node.id.clone());
                }
            }
        }
        all.into_iter()
            .map(|(id, inside)| (id.to_owned(), inside))
            .collect()
    }
}

#[derive(Clone, Copy)]
struct Stand {
    middle: Pos,
    footprint: Bounds<Pixels>,
}

impl Stand {
    fn of(card: &CardLayout) -> Self {
        Self {
            middle: card.window().center(),
            footprint: card.footprint(),
        }
    }

    fn place(self, middle: Pos, fixed: &[Bounds<Pixels>]) -> Pos {
        let corner = snap_to_grid(middle - self.middle);
        free_position(&[self.footprint], fixed, corner)
    }
}

pub(super) struct Dissolved {
    members: Vec<String>,
    corner: Pos,
}

struct Table<'a> {
    graph: &'a Graph,
    routes: &'a Routes,
    layouts: &'a HashMap<String, CardLayout>,
    positions: &'a mut HashMap<String, Pos>,
    arriving: Vec<Spot>,
}

impl Table<'_> {
    fn spot(&self, id: &str) -> Option<Spot> {
        Some(Spot::of(self.layouts.get(id)?, *self.positions.get(id)?))
    }

    fn others(&self, canvas: Option<&str>, moving: impl Fn(&str) -> bool) -> Vec<Spot> {
        let cards = self.positions.keys().map(String::as_str);
        let cards = cards.filter(|id| self.routes.home(id) == canvas && !moving(id));
        let cards = cards.filter_map(|id| self.spot(id));
        cards.chain(self.arriving.iter().copied()).collect()
    }

    fn rooms(&self, id: &str) -> Vec<Bounds<Pixels>> {
        let others = self.others(self.routes.home(id), |other| other == id);
        others.iter().map(Spot::room).collect()
    }

    fn extent(&self, group: &NodeGroup) -> Option<Bounds<Pixels>> {
        let cards = group.members.iter().filter_map(|id| self.spot(id));
        cards.map(|card| card.face).reduce(|a, b| a.union(&b))
    }

    fn dissolved(&mut self, next: &Graph) -> Vec<Dissolved> {
        let ids = |graph: &Graph| -> Vec<_> {
            let groups = graph.groups.iter();
            groups.map(|group| group.id.clone()).collect()
        };
        if ids(self.graph) == ids(next) {
            return vec![];
        }
        let groups = self.graph.groups.iter();
        let gone = groups.filter(|group| next.group(&group.id).is_none());
        gone.filter_map(|group| {
            let members = group.members.iter();
            let left = members.filter(|id| next.place(id).is_some());
            Some(Dissolved {
                members: left.cloned().collect(),
                corner: *self.positions.get(&group.id)?,
            })
        })
        .collect()
    }

    fn ends(&self, group: &NodeGroup) -> Option<[(String, Pos); 2]> {
        let inside = self.extent(group)?;
        let (inlet, outlet) = (group.inlet(), group.outlet());
        let level = |id: &str| inside.center().y - self.layouts[id].bounds.center().y;
        let left = inside.left() - px(AISLE) - self.layouts[&inlet].bounds.size.width;
        let right = inside.right() + px(AISLE);
        let [left, right] = [point(left, level(&inlet)), point(right, level(&outlet))];
        Some([(inlet, snap_to_grid(left)), (outlet, snap_to_grid(right))])
    }

    fn place_group(&mut self, group: &NodeGroup, center: Pos) {
        let card = Stand::of(&self.layouts[&group.id]);
        let at = card.place(center, &self.rooms(&group.id));
        self.positions.insert(group.id.clone(), at);
        for id in &group.members {
            if let Some(member) = self.positions.get_mut(id) {
                *member -= at;
            }
        }
        let ends = self.ends(group).into_iter().flatten();
        self.positions.extend(ends);
    }

    fn loose(&self, canvas: Option<&str>) -> Vec<String> {
        let groups = self.graph.groups.iter().map(|group| group.id.clone());
        let groups = groups.filter(|id| self.routes.home(id) == canvas);
        let ends = canvas.and_then(|id| self.graph.group(id));
        let ends = ends.map(|group| [group.inlet(), group.outlet()]);
        groups.chain(ends.into_iter().flatten()).collect()
    }

    fn place_contents(&mut self, group: &Dissolved) {
        let Some(first) = group.members.first() else {
            return;
        };
        let canvas = self.routes.home(first);
        let mut loose = self.loose(canvas);
        let cards = group.members.iter().filter(|id| !loose.contains(id));
        let corner = snap_to_grid(group.corner);
        let cards = cards.filter_map(|id| Some(self.spot(id)? + corner));
        let cards: Vec<_> = cards.collect();
        let others = self.others(canvas, |id| {
            let is = |other: &String| other == id;
            group.members.iter().any(is) || loose.iter().any(is)
        });
        let beside: Vec<_> = others.iter().map(|card| card.room_beside(&cards)).collect();
        let cards: Vec<_> = cards.iter().map(|card| card.footprint).collect();
        let shift = corner + free_position(&cards, &beside, Pos::default());
        for id in &group.members {
            if let Some(at) = self.positions.get_mut(id) {
                *at += shift;
            }
        }
        loose.sort_by_key(|id| !group.members.contains(id));
        for id in loose {
            self.make_way(&id);
        }
    }

    fn make_way(&mut self, id: &str) {
        let Some(card) = self.spot(id) else {
            return;
        };
        let canvas = self.routes.home(id);
        let others = self.others(canvas, |other| other == id);
        let beside: Vec<_> = others
            .iter()
            .map(|other| other.room_beside(&[card]))
            .collect();
        let mut way = free_position(&[card.footprint], &beside, Pos::default());
        if way == Pos::default() {
            return;
        }
        let ends = canvas.and_then(|canvas| self.ends(self.graph.group(canvas)?));
        let mut ends = ends.into_iter().flatten();
        if let Some((_, at)) = ends.find(|(end, _)| end == id) {
            way = free_position(&[card.footprint], &beside, at - self.positions[id]);
        }
        if let Some(at) = self.positions.get_mut(id) {
            *at += way;
        }
        let Some(group) = self.graph.group(id) else {
            return;
        };
        for id in group.members.iter().chain(&[group.inlet(), group.outlet()]) {
            if let Some(at) = self.positions.get_mut(id) {
                *at -= way;
            }
        }
    }
}

fn fed<'a>(snapshot: &'a Snapshot, group: &NodeGroup, port: &str, ends: &mut Vec<&'a Endpoint>) {
    let inlet = group.inlet();
    let inside = &snapshot.insides[&group.id];
    for &i in &inside.wires {
        let wire = &snapshot.graph.connections[i];
        if wire.from.node != inlet || wire.from.port != port {
            continue;
        }
        if snapshot.node(&wire.to.node).is_some() {
            ends.push(&wire.to);
        } else if let Some(inner) = snapshot.graph.group(&wire.to.node) {
            fed(snapshot, inner, &wire.to.port, ends);
        }
    }
}

pub(super) fn doors<'a>(
    snapshot: &Snapshot,
    displays: &'a BTreeMap<String, Arc<Display>>,
    group: &'a NodeGroup,
) -> Vec<Door<'a>> {
    let holds = |end: &Endpoint| {
        let spec = snapshot.interfaces.get(&end.node);
        spec.is_some_and(|spec| spec.config.contains_key(&end.port))
    };
    let mut ends = Vec::new();
    let doors = group.inputs.iter().filter_map(|input| {
        ends.clear();
        fed(snapshot, group, input, &mut ends);
        let needy = ends.iter().find(|end| !holds(end));
        let end = (*needy.or(ends.first())?).clone();
        let surface = displays.get(&end.node)?.line(&end.port)?;
        Some(Door {
            input,
            end,
            surface,
        })
    });
    doors.collect()
}

pub(super) struct Sight<'a> {
    pub output: bool,
    pub picture: Option<(&'a str, &'a Surface)>,
    pub values: Vec<Option<(&'a str, &'a Surface)>>,
}

impl Worker {
    pub fn thing(&self, id: &str) -> Option<String> {
        let snapshot = &self.snapshot;
        let node = snapshot.node(id).map(|node| self.title(node));
        let group = || snapshot.graph.group(id).map(|group| &*group.name);
        node.or_else(group).map(str::to_owned)
    }
}

impl Editor {
    pub(super) fn open_group(&self) -> Option<&str> {
        self.levels.groups().next_back()
    }

    pub(super) fn here(&self, id: &str) -> bool {
        self.worker.snapshot.routes.home(id) == self.open_group()
    }

    pub(super) fn holder<'a>(&'a self, id: &'a str) -> &'a str {
        let routes = &self.worker.snapshot.routes;
        let mut around = std::iter::successors(Some(id), |id| routes.home(id));
        around.find(|id| self.here(id)).unwrap_or(id)
    }

    pub(super) fn door_to(&self, id: &str, port: &str) -> Option<&str> {
        let graph = &self.worker.snapshot.graph;
        let group = graph.group(self.holder(id))?;
        let door = group.inputs.iter().find(|input| {
            let mut fed = graph.fed(group, input).into_iter();
            fed.any(|end| end.node == id && end.port == port)
        })?;
        Some(door)
    }

    fn wishing<'a>(&'a self, group: &NodeGroup) -> impl Iterator<Item = &'a str> + use<'a> {
        let Worker {
            snapshot, library, ..
        } = &self.worker;
        let nodes = snapshot.insides[&group.id].nodes.iter();
        let nodes = nodes.map(|&number| &snapshot.graph.nodes[number]);
        let nodes = nodes.filter(|node| {
            let kind = library.get(&node.kind);
            kind.is_some_and(|kind| kind.metadata.downloads)
        });
        nodes.map(|node| &*node.id)
    }

    pub(super) fn sources<'a>(&'a self, group: &'a NodeGroup) -> impl Iterator<Item = &'a str> {
        let made = self.worker.snapshot.routes.made(group);
        let slips = self.worker.snapshot.routes.slips(&group.id);
        let slips = slips.iter().flat_map(|end| {
            let inner = self.worker.snapshot.routes.slips(&end.node);
            std::iter::once(end).chain(inner)
        });
        made.chain(slips)
            .filter(|end| self.worker.snapshot.node(&end.node).is_some())
            .map(|end| &*end.node)
            .chain(self.wishing(group))
    }

    pub(super) fn window_shows<'a>(&'a self, group: &NodeGroup) -> Sight<'a> {
        let displays = &self.worker.previews.displays;
        let shown = |id: &str, port: &str| {
            let (id, display) = displays.get_key_value(id)?;
            Some((&**id, display.line(port)?))
        };
        let wish = |port| self.wishing(group).find_map(|id| shown(id, port));
        let snapshot = &self.worker.snapshot;
        let made = |sign: &'static str| {
            group.outputs.iter().map(move |output| {
                let (node, port) = (group.id.clone(), output.clone());
                let end = Endpoint { node, port };
                let end = snapshot.routes.source(&end)?;
                shown(&end.node, &format!("{sign}{}", end.port))
            })
        };
        let mut picture = None;
        let values = made("=")
            .zip(made(">"))
            .map(|(plain, image)| {
                if picture.is_none() && image.is_some() {
                    picture = image;
                    None
                } else {
                    plain.or(image)
                }
            })
            .collect();
        let output = picture.is_some();
        let picture = picture.or_else(|| wish("?")).or_else(|| wish("~"));
        Sight {
            picture,
            values,
            output,
        }
    }

    pub(super) fn showing(&self, ids: &HashSet<String>) -> Vec<String> {
        let shows = |id: &&str| {
            let doors = self.layouts.get(*id).map(|card| card.doors.iter());
            let mut doors = doors.into_iter().flatten();
            let group = self.worker.snapshot.graph.group(id);
            let mut sources = group.into_iter().flat_map(|group| self.sources(group));
            doors.any(|end| ids.contains(&end.node)) || sources.any(|id| ids.contains(id))
        };
        let groups = self.group_cards().filter(shows);
        groups.map(str::to_owned).collect()
    }

    pub(super) fn regrouped(&self, changed: &HashSet<String>) -> Vec<String> {
        let (snapshot, displays) = (&self.worker.snapshot, &self.worker.previews.displays);
        let groups = snapshot.graph.groups.iter().filter(|group| {
            let Some(card) = self.layouts.get(&group.id) else {
                return false;
            };
            let doors = doors(snapshot, displays, group);
            let ends = doors.iter().map(|door| &door.end);
            !ends.eq(&card.doors)
                || doors.iter().any(|door| changed.contains(&door.end.node))
                || self.sources(group).any(|id| changed.contains(id))
        });
        groups.map(|group| group.id.clone()).collect()
    }

    pub(super) fn place_of(&self, id: &str) -> Option<Place<'_>> {
        let snapshot = &self.worker.snapshot;
        let node = snapshot.node(id).map(Place::Node);
        node.or_else(|| snapshot.graph.place(id))
    }

    pub(super) fn is_end(&self, id: &str) -> bool {
        matches!(self.place_of(id), Some(Place::Inlet(_) | Place::Outlet(_)))
    }

    pub(super) fn unused_port(&self, socket: &Socket) -> bool {
        let mut wires = self.worker.snapshot.graph.connections.iter();
        let used = |wire: &Connection| {
            let end = if socket.input { &wire.to } else { &wire.from };
            *end == socket.endpoint
        };
        self.is_end(&socket.endpoint.node) && !wires.any(used)
    }

    pub(super) fn canvas_cards(&self) -> impl Iterator<Item = &str> {
        self.order
            .iter()
            .map(String::as_str)
            .filter(|id| self.here(id) && !self.worker.snapshot.parents.contains_key(*id))
    }

    pub(super) fn canvas_bounds(&self) -> Vec<Bounds<Pixels>> {
        let plan = self.plan();
        plan.cards.iter().map(|card| card.extent).collect()
    }

    pub(super) fn card_extent(&self, id: &str) -> Option<Bounds<Pixels>> {
        Some(self.pose(id)?.bounds(self.layouts.get(id)?.bounds))
    }

    pub(super) fn extent<'a>(
        &self,
        ids: impl IntoIterator<Item = &'a str>,
    ) -> Option<Bounds<Pixels>> {
        let cards = ids.into_iter().filter_map(|id| self.card_extent(id));
        cards.reduce(|a, b| a.union(&b))
    }

    pub(super) fn inside(&self, group: &NodeGroup) -> Option<Bounds<Pixels>> {
        let ends = [group.inlet(), group.outlet()];
        let ends = ends.iter().map(String::as_str);
        self.extent(group.members.iter().map(String::as_str).chain(ends))
    }

    pub(super) fn window_of(&self, group: &NodeGroup) -> Option<Camera> {
        self.window_onto(group, group)
    }

    fn window_onto(&self, holder: &NodeGroup, shown: &NodeGroup) -> Option<Camera> {
        let window = self.layouts.get(&holder.id)?.window();
        let area = window.inset(px(GLIMPSE_MARGIN));
        let mut inside = Camera::framing(self.inside(shown)?, area, LARGEST_GLIMPSE);
        inside.pan += *self.positions.get(&holder.id)?;
        Some(inside)
    }

    pub(super) fn stop_navigation(&mut self) {
        self.levels.glide = None;
        self.levels.dive = None;
    }

    pub(super) fn settle_view(&mut self) {
        self.levels.flight = None;
        self.settle_camera();
    }

    fn settle_camera(&mut self) {
        if let Some(dive) = self.levels.dive.take() {
            self.camera = dive.to;
        }
        if let Some(glide) = self.levels.glide.take() {
            self.camera.zoom_to(self.pointer, glide.end());
        }
    }

    pub(super) fn destination(&self) -> Camera {
        let dive = self.levels.dive.as_ref();
        let mut camera = dive.map_or(self.camera, |dive| dive.to);
        if let Some(glide) = &self.levels.glide {
            camera.zoom_to(self.pointer, glide.end());
        }
        camera
    }

    pub(super) fn view_rests(&self) -> bool {
        self.levels.flight.is_none() && self.camera == self.destination()
    }

    pub(super) fn scroll(&mut self, scroll: ScrollDelta, held: [bool; 2], least: f32) {
        let was = self.destination();
        let mut goal = was;
        goal.scroll(self.pointer, scroll, held, least);
        if goal == was {
            return;
        }
        let notch = matches!(scroll, ScrollDelta::Lines(_)) && goal.log_zoom != was.log_zoom;
        if !notch {
            self.settle_view();
            self.camera = goal;
            return;
        }
        if self.levels.dive.is_some() || self.levels.flight.is_some() {
            self.settle_view();
        }
        let now = self.pace.now();
        let glide = self
            .levels
            .glide
            .get_or_insert_with(|| Glide::rest(self.camera.log_zoom));
        glide.go(goal.log_zoom, motion::NOTCH, now);
        if !glide.moving(now) {
            self.settle_view();
        }
    }

    pub(super) fn dive(&mut self, from: Option<Camera>, to: Camera) {
        let now = self.pace.now();
        let share = Glide::travel(now);
        self.camera = to;
        let Some(mut from) = from.filter(|_| share.moving(now)) else {
            return;
        };
        let zoom = (to.log_zoom - from.log_zoom).abs();
        if zoom > FARTHEST {
            from = from.towards(to, 1. - FARTHEST / zoom);
        }
        self.camera = from;
        self.levels.dive = Some(Dive { from, to, share });
    }

    pub(super) fn advance_view(&mut self, view: gpui::Size<Pixels>) -> bool {
        let now = self.pace.time;
        let here = self.viewport.has(view);
        let crowds = !self.shifts.gathers.is_empty();
        let lasts = |flight: &mut Flight| {
            here && flight.share.moving(now) && !(crowds && flight.left.is_some())
        };
        self.levels.flight.take_if(|flight| !lasts(flight));
        let flies = self.levels.flight.is_some();
        let Levels { dive, glide, .. } = &self.levels;
        if dive.is_none() && glide.is_none() {
            return flies;
        }
        if here {
            if let Some(glide) = glide.as_ref().filter(|glide| glide.moving(now)) {
                self.camera.zoom_to(self.pointer, glide.at(now));
                return true;
            }
            if let Some(dive) = dive.as_ref().filter(|dive| dive.share.moving(now)) {
                self.camera = dive.from.towards(dive.to, dive.share.at(now));
                return true;
            }
        }
        self.settle_camera();
        flies
    }

    fn put_down(&mut self) {
        self.give_way();
        self.commit_entry();
        self.cancel_wire();
        self.end_drag();
        self.selected.clear();
        self.selected_wire = None;
        self.hovered_wire = None;
        self.hovered_port = None;
        self.inspector = None;
    }

    pub(super) fn enter_group(&mut self, id: &str, view: gpui::Size<Pixels>) {
        self.enter_groups(&[id.to_owned()], view);
    }

    fn enter_groups(&mut self, path: &[String], view: gpui::Size<Pixels>) {
        let graph = &self.worker.snapshot.graph;
        if path.is_empty() || path.iter().any(|id| graph.group(id).is_none()) {
            return;
        }
        let flight = self.levels.flight.as_ref();
        let left = flight.and_then(|flight| flight.left.as_ref());
        if left.is_some_and(|left| left.levels.iter().map(|level| &level.group).eq(path)) {
            self.turn_flight();
            return;
        }
        self.settle_view();
        self.put_down();
        let view = self.viewport.size().unwrap_or(view);
        let depth = self.levels.open.len();
        for group in path {
            self.levels.open.push(Level {
                group: group.clone(),
                camera: self.camera,
                viewport: std::mem::replace(&mut self.viewport, Viewport::of(view)),
            });
            if let Some(whole) = Camera::over(&self.canvas_bounds(), view, 1.) {
                self.camera = whole;
            }
        }
        self.fly_from(depth, None, 0.);
    }

    fn fly_from(&mut self, depth: usize, left: Option<Left>, at: f32) {
        let now = self.pace.now();
        let end = if left.is_some() { 0. } else { 1. };
        let share = Glide::coast(at, end, motion::TRAVEL.mul_f32((at - end).abs()), now);
        self.levels.flight = share.moving(now).then(|| Flight {
            depth,
            share,
            left,
            area: Bounds::default(),
        });
    }

    fn flight_at(&self, whole: f32) -> f32 {
        let flight = self.levels.flight.as_ref();
        flight.map_or(whole, |flight| flight.share.at(self.pace.now()))
    }

    pub(super) fn turn_flight(&mut self) {
        let Some(flight) = &mut self.levels.flight else {
            return;
        };
        let depth = flight.depth;
        let Some(left) = flight.left.take() else {
            self.leave_to(depth);
            return;
        };
        let at = self.flight_at(0.);
        self.settle_camera();
        self.put_down();
        self.levels
            .return_to(left, &mut self.camera, &mut self.viewport);
        self.canvas.step_over();
        self.fly_from(depth, None, at);
    }

    pub(super) fn turning_envelope(&self) -> Option<(usize, f32)> {
        let flight = self.levels.flight.as_ref()?;
        Some((flight.depth, flight.share.at(self.pace.time)))
    }

    pub(super) fn turn_over(&mut self, area: Bounds<Pixels>) {
        if let Some(flight) = &mut self.levels.flight {
            flight.area = area;
        }
    }

    pub(super) fn turns_at(&self, at: Pos) -> bool {
        let flight = self.levels.flight.as_ref();
        flight.is_some_and(|flight| flight.area.contains(&at))
    }

    pub(super) fn step_in(&mut self) -> Stepped {
        let stepped = self.levels.step_in(&mut self.camera);
        if stepped.left.is_some() {
            self.canvas.step_over();
        }
        let Some((depth, at)) = self.turning_envelope() else {
            return stepped;
        };
        let graph = &self.worker.snapshot.graph;
        let level = &self.levels.open[depth];
        let shown = self.open_group().and_then(|id| graph.group(id));
        let holder = graph.group(&level.group);
        let from = holder.zip(shown).and_then(|(holder, shown)| {
            let inside = self.window_onto(holder, shown)?;
            Some(inside.through(level.camera))
        });
        if let Some(from) = from {
            self.camera = from.towards(self.camera, at);
        }
        stepped
    }

    pub(super) fn step_home(&mut self, stepped: &Stepped) {
        self.levels.step_home(stepped, &mut self.camera);
        if stepped.left.is_some() {
            self.canvas.step_over();
        }
    }

    pub(super) fn outer(&self, depth: usize) -> (&str, Camera) {
        let level = &self.levels.open[depth];
        (&level.group, level.camera)
    }

    pub(super) fn outside<T>(&mut self, depth: usize, draw: impl FnOnce(&mut Self) -> T) -> T {
        let inside = self.levels.open.split_off(depth);
        let camera = std::mem::replace(&mut self.camera, inside[0].camera);
        self.canvas.step_over();
        let drawn = draw(self);
        self.canvas.step_over();
        self.camera = camera;
        self.levels.open.extend(inside);
        drawn
    }

    pub(super) fn leave_to(&mut self, depth: usize) {
        let flight = self.levels.flight.as_ref();
        let turns = flight.is_some_and(|flight| flight.depth == depth && flight.left.is_none());
        let at = if turns { self.flight_at(1.) } else { 1. };
        if let Some(left) = self.step_out(depth) {
            self.canvas.step_over();
            self.fly_from(depth, Some(left), at);
        }
    }

    pub(super) fn leave_group(&mut self) {
        if let Some(depth) = self.levels.open.len().checked_sub(1) {
            self.leave_to(depth);
        }
    }

    fn step_out(&mut self, depth: usize) -> Option<Left> {
        if depth >= self.levels.open.len() {
            return None;
        }
        self.settle_view();
        self.put_down();
        let Self {
            levels,
            camera,
            viewport,
            ..
        } = self;
        let left = levels.leave(depth, camera, viewport)?;
        let group = &left.levels[0].group;
        let stands = self.worker.snapshot.graph.group(group).is_some();
        self.selected.extend(stands.then(|| group.clone()));
        Some(left)
    }

    pub(super) fn check_levels(&mut self) {
        let snapshot = &self.worker.snapshot;
        let standing = self.levels.standing(&snapshot.routes, &snapshot.graph);
        self.step_out(standing);
        let graph = &self.worker.snapshot.graph;
        self.levels.flight.take_if(|flight| {
            let left = flight.left.iter().flat_map(|left| &left.levels);
            let mut groups = left.map(|level| &level.group);
            groups.any(|group| graph.group(group).is_none())
        });
    }

    pub(super) fn go_to(&mut self, id: &str, view: gpui::Size<Pixels>) {
        let home = self.worker.snapshot.routes.home(id).map(str::to_owned);
        self.open_canvas(home.as_deref(), view);
        if self.here(id) {
            self.selected = HashSet::from([id.to_owned()]);
        }
    }

    pub(super) fn open_canvas(&mut self, group: Option<&str>, view: gpui::Size<Pixels>) {
        let routes = &self.worker.snapshot.routes;
        let around = std::iter::successors(group, |group| routes.home(group));
        let mut path: Vec<_> = around.map(str::to_owned).collect();
        path.reverse();
        let open = self.levels.groups().zip(&path);
        let open = open.take_while(|(open, group)| open == group).count();
        if open == path.len() {
            self.leave_to(open);
        } else {
            self.step_out(open);
            self.enter_groups(&path[open..], view);
        }
    }

    pub(super) fn selectable_cards(&self) -> impl Iterator<Item = &str> {
        self.canvas_cards().filter(|id| !self.is_end(id))
    }

    pub(super) fn select_all_cards(&mut self) {
        self.selected_wire = None;
        self.selected = self.selectable_cards().map(str::to_owned).collect();
    }

    pub(super) fn camera_over(
        &self,
        selection: Option<&HashSet<String>>,
        view: gpui::Size<Pixels>,
    ) -> Option<Camera> {
        let cards = self.canvas_cards();
        let cards = cards.filter(|id| selection.is_none_or(|ids| ids.contains(*id)));
        let cards: Vec<_> = cards.filter_map(|id| self.card_extent(id)).collect();
        Camera::over(&cards, view, self.destination().scale().max(1.))
    }

    pub(super) fn frame_cards(&mut self, selection: bool, view: gpui::Size<Pixels>) {
        let Some(whole) = self.camera_over(selection.then_some(&self.selected), view) else {
            return;
        };
        self.move_view(whole);
    }

    pub(super) fn look_over(&mut self, at: Pos, view: gpui::Size<Pixels>) {
        let cards = self.canvas_cards().filter_map(|id| self.card_extent(id));
        let cards: Vec<_> = cards.collect();
        let Some(whole) = Camera::over(&cards, view, 1.) else {
            return;
        };
        let now = self.destination();
        self.move_view(match now.near(&whole) && whole.scale() < 0.99 {
            true => Camera {
                pan: at - now.unproject(at),
                log_zoom: 0.,
            },
            false => whole,
        });
    }

    pub(super) fn look_closely(&mut self, view: gpui::Size<Pixels>) {
        let Some(close) = self.camera_over(Some(&self.selected), view) else {
            return;
        };
        let whole = || self.camera_over(None, view);
        let next = match self.destination().near(&close) {
            true => whole().unwrap_or(close),
            false => close,
        };
        self.move_view(next);
    }

    pub(super) fn look_at(&mut self, ids: &HashSet<String>) {
        let camera = self.destination();
        let (Some(view), Some(all)) = (
            self.viewport.size(),
            self.extent(ids.iter().map(String::as_str)),
        ) else {
            return;
        };
        let cards = ids.iter().filter_map(|id| self.extent([id.as_str()]));
        let cards: Vec<_> = cards.collect();
        if !camera.sees_enough(&cards, view) {
            self.reveal(all, view);
        }
    }

    pub(super) fn cards_seen(&self) -> Vec<String> {
        let Some(view) = self.viewport.size() else {
            return vec![];
        };
        let (camera, window) = (self.destination(), placement::window(view));
        let seen = |id: &&str| {
            self.card_extent(id).is_some_and(|card| {
                Bounds::new(camera.project(card.origin), camera.project_size(card.size))
                    .is_contained_within(&window)
            })
        };
        self.canvas_cards()
            .filter(seen)
            .map(str::to_owned)
            .collect()
    }

    pub(super) fn keep_seeing<'a>(&mut self, ids: impl IntoIterator<Item = &'a str>) {
        if let (Some(view), Some(all)) = (self.viewport.size(), self.extent(ids)) {
            self.reveal(all, view);
        }
    }

    pub(super) fn reveal(&mut self, cards: Bounds<Pixels>, view: gpui::Size<Pixels>) {
        if let Some(goal) = self.destination().showing(cards, view) {
            self.move_view(goal);
        }
    }

    pub(super) fn move_view(&mut self, goal: Camera) {
        let camera = self.destination();
        self.settle_camera();
        self.dive(Some(camera), goal);
    }

    pub(super) fn reveal_new(
        &mut self,
        kind: &str,
        saved: Option<&Saved>,
        at: Pos,
        view: gpui::Size<Pixels>,
    ) {
        let (_, footprint) = self.shape_of(kind, saved);
        self.levels.left = Some(self.destination());
        self.reveal(footprint + at, view);
    }

    pub(super) fn view_left(&mut self) -> Camera {
        let left = self.levels.left.take();
        left.unwrap_or_else(|| self.destination())
    }

    pub(super) fn group_cards(&self) -> impl Iterator<Item = &str> {
        let groups = self.worker.snapshot.graph.groups.iter();
        let ids = groups.map(|group| group.id.as_str());
        ids.filter(|id| self.here(id))
    }

    pub(super) fn escape(&mut self, cx: &mut Context<Self>) {
        let told = self.drop_remark();
        if self.fold_strip() || self.inspector.take().is_some() {
        } else if matches!(self.drag, Some(Drag::Create { .. } | Drag::Swap(..))) {
            self.end_drag();
            self.cancel_wire();
        } else if self.wire_source.is_some() {
            self.cancel_wire();
        } else if self.empty_hand(cx).is_some() {
        } else if self.drag.is_some() {
            if self.carries() {
                self.dock(None);
                self.drag = None;
            }
            self.end_drag();
            self.save_workspace(cx);
        } else if self.selected_wire.take().is_some() || !self.selected.is_empty() {
            self.selected.clear();
        } else if !told && !self.held_key.repeats && !self.player.shut() {
            self.leave_group();
        }
    }

    pub(super) fn group_key(&mut self, key: &gpui::Keystroke, view: gpui::Size<Pixels>) -> bool {
        let command = key.modifiers.control || key.modifiers.platform;
        let group = self.selected_group().map(|group| group.id.clone());
        let first = !self.held_key.repeats;
        match (key.key.as_str(), group) {
            ("g", _) if command && !first => {}
            ("g", _) if command && key.modifiers.shift => self.ungroup_selection(),
            ("g", _) if command => self.group_selection(),
            ("enter" | "return", Some(id)) if first && !command => self.enter_group(&id, view),
            ("f2", _) if !command => {
                let mut cards = self.selected.iter();
                let (Some(id), None) = (cards.next().cloned(), cards.next()) else {
                    return false;
                };
                self.begin_rename(&id);
            }
            _ => return false,
        }
        true
    }

    pub(super) fn groupable(&self) -> Vec<String> {
        let cards = self.selected.iter().filter(|id| !self.is_end(id));
        let mut cards: Vec<_> = cards.cloned().collect();
        cards.sort_by_key(|id| self.positions.get(id).map(|at| (at.y, at.x)));
        cards
    }

    fn free_hands(&mut self) -> bool {
        if matches!(self.drag, Some(Drag::Marquee { .. })) {
            return false;
        }
        self.commit_entry();
        self.cancel_wire();
        self.end_drag();
        true
    }

    pub(super) fn group_selection(&mut self) {
        if !self.free_hands() {
            return;
        }
        let cards = self.groupable();
        let extent = self.extent(cards.iter().map(String::as_str));
        if let Some(extent) = extent.filter(|_| cards.len() > 1) {
            let mut nearest = [f64::INFINITY; view::colors::PAPERS.len()];
            let snapshot = &self.worker.snapshot;
            for group in &snapshot.graph.groups {
                if snapshot.routes.home(&group.id) == self.open_group()
                    && !cards.contains(&group.id)
                    && let Some(bounds) = self.card_extent(&group.id)
                {
                    let index = group.paper as usize % nearest.len();
                    nearest[index] =
                        nearest[index].min((bounds.center() - extent.center()).magnitude());
                }
            }
            let paper = (0..nearest.len())
                .min_by(|&a, &b| nearest[b].total_cmp(&nearest[a]))
                .unwrap();
            self.worker.queue(Edit::Group(
                cards,
                extent.center(),
                self.controls.plugs.clone(),
                paper as u8,
            ));
        } else {
            self.refuse(TOO_FEW);
        }
    }

    pub(super) fn selected_group(&self) -> Option<&NodeGroup> {
        let mut ids = self.selected.iter();
        let (id, None) = (ids.next()?, ids.next()) else {
            return None;
        };
        self.worker.snapshot.graph.group(id)
    }

    pub(super) fn ungroup_selection(&mut self) {
        if !self.free_hands() {
            return;
        }
        let graph = &self.worker.snapshot.graph;
        let groups = self.selected.iter().filter(|id| graph.group(id).is_some());
        let mut groups: Vec<_> = groups.cloned().collect();
        if groups
            .iter()
            .any(|id| graph.group(id).is_some_and(|g| g.variants.is_some()))
        {
            return self.refuse(super::document::SHARED);
        }
        groups.sort_unstable();
        for id in groups {
            self.worker.queue(Edit::Ungroup(id));
        }
    }

    pub(super) fn begin_rename(&mut self, id: &str) {
        self.enter_name(id, "", self.worker.thing(id));
    }

    pub(super) fn begin_port_name(&mut self, port: &Endpoint) {
        if self.here(&port.node) {
            self.enter_name(&port.node, &port.port, Some(port.port.clone()));
        }
    }

    fn enter_name(&mut self, card: &str, port: &str, name: Option<String>) {
        self.commit_entry();
        let target = Input::Name(Target::new(card, port));
        self.controls.entry = name.map(|text| Entry::new(target, text));
    }

    fn table(&mut self, canvas: Option<&str>) -> Table<'_> {
        let arriving = self.arriving(canvas);
        Table {
            graph: &self.worker.snapshot.graph,
            routes: &self.worker.snapshot.routes,
            layouts: &self.layouts,
            positions: &mut self.positions,
            arriving,
        }
    }

    pub(super) fn follow_ports(
        &mut self,
        next: &worker::Snapshot,
        library: Option<&catalog::Library>,
    ) {
        let before = &self.worker.snapshot;
        let kinds = &self.worker.library;
        for socket in &mut self.controls.plugs {
            let present = socket.stands(next);
            let end = &mut socket.endpoint;
            let id = &end.node;
            if let Some((was, now)) = before.node(id).zip(next.node(id)) {
                let Some((old, new)) = before.interfaces.get(id).zip(next.interfaces.get(id))
                else {
                    continue;
                };
                if present && !new.covers(socket.input, &end.port) {
                    continue;
                }
                let Some(kind) = kinds.get(&was.kind) else {
                    continue;
                };
                let mut texts = document::changed_texts(old, new, Some(&kind.metadata));
                if let Some(other) = library.and_then(|all| all.get(&now.kind))
                    && kind.stem == other.stem
                    && kind.source != other.source
                {
                    texts.push((&kind.source, &other.source));
                }
                if let Some([gone, come]) = document::renamed(old, new, socket.input, &texts)
                    && end.port == *gone
                {
                    end.port.clone_from(come);
                }
                continue;
            }
            let (Some(old), Some(new)) = (before.graph.group(id), next.graph.group(id)) else {
                continue;
            };
            let (old, new) = if socket.input {
                (&old.inputs, &new.inputs)
            } else {
                (&old.outputs, &new.outputs)
            };
            if old.len() == new.len()
                && let Some(i) = old.iter().position(|name| *name == end.port)
            {
                end.port.clone_from(&new[i]);
            }
        }
    }

    pub(super) fn dissolved(&mut self, next: &worker::Snapshot) -> Vec<Dissolved> {
        self.table(None).dissolved(&next.graph)
    }

    pub(super) fn place_group(&mut self, id: &str, center: Pos) {
        let Some(group) = self.worker.snapshot.graph.group(id).cloned() else {
            return;
        };
        let home = self.worker.snapshot.routes.home(id).map(str::to_owned);
        self.table(home.as_deref()).place_group(&group, center);
        for id in [group.inlet(), group.outlet(), group.id] {
            if !self.order.contains(&id) {
                self.order.push(id);
            }
        }
    }

    pub(super) fn place_contents(&mut self, group: Dissolved) {
        let Some(first) = group.members.first() else {
            return;
        };
        let home = self.worker.snapshot.routes.home(first).map(str::to_owned);
        self.table(home.as_deref()).place_contents(&group);
        if home.as_deref() == self.open_group() {
            self.selected.extend(group.members);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::{document::Document, workspace::Layout};
    use gemma::{Connection, Node};
    use serde_json::json;

    fn view(x: f32, y: f32, log_zoom: f32) -> Camera {
        Camera {
            pan: pos(x, y),
            log_zoom,
        }
    }

    fn close(a: Pos, b: Pos) {
        let d = a - b;
        assert!(d.x.abs().max(d.y.abs()) < px(0.01), "{a:?} != {b:?}");
    }

    fn nested(connections: &[[&str; 2]]) -> (Graph, Routes) {
        let end = |end: &str| {
            let (node, port) = end.split_once('.').unwrap();
            Endpoint {
                node: node.into(),
                port: port.into(),
            }
        };
        let group = |id: &str, members: &[&str]| NodeGroup {
            paper: 0,
            independent: false,
            identity: None,
            origin: None,
            variants: None,
            id: id.into(),
            name: id.into(),
            members: members.iter().map(ToString::to_string).collect(),
            inputs: vec!["x".into()],
            outputs: vec!["y".into()],
        };
        let wires = connections.iter();
        let graph = Graph {
            nodes: ["a", "b", "c"].map(|id| Node::new(id, "hold")).into(),
            connections: wires
                .map(|[from, to]| Connection::new(end(from), end(to)))
                .collect(),
            groups: vec![group("h", &["c"]), group("g", &["b", "h"])].into(),
            ..Graph::default()
        };
        let routes = graph.routes().unwrap();
        (graph, routes)
    }

    #[test]
    fn a_port_of_a_group_shows_the_input_behind_it_that_needs_a_cable() {
        let wires = [
            ["g/in.x", "b.value"],
            ["g/in.x", "h.x"],
            ["h/in.x", "c.value"],
        ];
        let (graph, _) = nested(&wires);
        let line = json!({"port": "value", "surface": {"width":212,"height":28,"root":{}}});
        let display: Display = serde_json::from_value(json!({"lines": [line]})).unwrap();
        let display = Arc::new(display);
        let displays = ["b", "c"].map(|id| (id.to_owned(), display.clone()));
        for (holding, shown) in [(&["b", "c"][..], "b"), (&["b"], "c"), (&["c"], "b")] {
            let specs = ["b", "c"].map(|id| {
                let mut spec = gemma::Interface::default();
                if holding.contains(&id) {
                    spec.config.insert("value".into(), json!(5));
                }
                (id.to_owned(), Arc::new(spec))
            });
            let snapshot = Snapshot::of(
                graph.clone(),
                specs.into(),
                Default::default(),
                Default::default(),
            )
            .unwrap();
            let group = snapshot.graph.group("g").unwrap();
            let displays = displays.clone().into();
            let doors = doors(&snapshot, &displays, group);
            let ends: Vec<_> = doors.iter().map(|door| &*door.end.node).collect();
            assert_eq!(ends, [shown]);
        }
    }

    #[test]
    fn a_new_card_comes_whole_into_the_window_with_the_least_movement() {
        let window = size(px(1180.), px(760.));
        let camera = view(100., 40., 0.);
        let card = |x: f32, y: f32| Bounds::new(pos(x, y), size(px(300.), px(280.)));
        for (x, y) in [(400., 200.), (-80., 34.), (760., 420.)] {
            assert!(camera.showing(card(x, y), window).is_none(), "{x} {y}");
        }
        for ((x, y), way) in [
            ((640., 520.), pos(0., -128.)),
            ((-300., 100.), pos(256., 0.)),
            ((900., -200.), pos(-176., 296.)),
            ((9000., 100.), pos(-8276., 0.)),
        ] {
            let goal = camera.showing(card(x, y), window).unwrap();
            assert_eq!(goal.scale(), camera.scale());
            close(goal.pan - camera.pan, way);
            assert!(goal.showing(card(x, y), window).is_none());
        }
        let near = view(0., 0., 2.);
        let goal = near.showing(card(0., 0.), window).unwrap();
        assert!(goal.scale() < near.scale());
        close(goal.project(card(0., 0.).center()), pos(590., 424.));
        assert!(goal.showing(card(0., 0.), window).is_none());
    }

    #[test]
    fn a_step_back_moves_the_view_only_if_there_is_little_of_it_to_see() {
        let window = size(px(1180.), px(760.));
        let card = |x: f32, y: f32| Bounds::new(pos(x, y), size(px(300.), px(280.)));
        let row = [card(0., 0.), card(440., 0.), card(880., 0.)];
        for (pan, zoom, enough) in [
            (pos(0., 0.), 0., true),
            (pos(-400., 0.), 0., true),
            (pos(-880., 0.), 0., true),
            (pos(-1130., 0.), 0., false),
            (pos(1130., 700.), 0., false),
            (pos(5000., 0.), 0., false),
            (pos(-300., -300.), 2., true),
        ] {
            let camera = view(f32::from(pan.x), f32::from(pan.y), zoom);
            assert_eq!(camera.sees_enough(&row, window), enough, "{pan:?} {zoom}");
        }
        assert!(view(0., 0., 0.).sees_enough(&[], window));
    }

    #[test]
    fn a_canvas_fits_into_its_area_within_the_limits_of_the_zoom() {
        let area = Bounds::new(pos(56., 88.), size(px(1068.), px(624.)));
        for (width, height, scale) in [
            (2136., 100., 0.5),
            (300., 832., 0.75),
            (30., 20., 1.),
            (10680., 20., 0.1),
            (9999999., 20., SMALLEST),
        ] {
            let cards = Bounds::new(pos(-500., 40.), size(px(width), px(height)));
            let view = Camera::framing(cards, area, 1.);
            assert!((view.scale() - scale).abs() < 1e-6);
            close(view.project(cards.center()), area.center());
        }
    }

    #[test]
    fn the_way_in_starts_in_the_window_of_the_card() {
        let window = view(418., 66., -2.);
        for outer in [view(0., 0., 0.), view(-310., 95., -0.8), view(12., 7., 1.6)] {
            let inside = window.through(outer);
            for point in [pos(0., 0.), pos(880., -44.)] {
                close(inside.project(point), outer.project(window.project(point)));
            }
        }
    }

    #[test]
    fn everything_moves_straight_from_one_view_to_the_other() {
        let points = [pos(0., 0.), pos(640., -90.), pos(-77., 1200.)];
        for (from, to) in [
            (view(40., -20., -1.5), view(-300., 75., 0.25)),
            (view(-300., 75., 0.25), view(40., -20., -1.5)),
            (view(-300., 75., 0.25), view(40., -20., 0.25)),
        ] {
            assert_eq!(from.towards(to, 0.), from);
            assert_eq!(from.towards(to, 1.), to);
            for point in points {
                let (start, end) = (from.project(point), to.project(point));
                let mut before = 0.;
                for i in 1..=20 {
                    let at = from.towards(to, i as f32 / 20.).project(point) - start;
                    let way = end - start;
                    let along = |a: Pos| f32::from(a.x * f32::from(way.x) + a.y * f32::from(way.y));
                    let share = along(at) / along(way);
                    assert!(share > before && share < 1.001, "{share} after {before}");
                    close(way * share, at);
                    before = share;
                }
            }
        }
    }

    struct Desk {
        doc: Document,
        layouts: HashMap<String, CardLayout>,
        positions: HashMap<String, Pos>,
    }

    impl Desk {
        async fn new() -> Self {
            Self {
                doc: Document::demo().await.unwrap(),
                layouts: HashMap::new(),
                positions: HashMap::new(),
            }
        }

        fn deal(&mut self, cards: &[[f32; 4]]) -> Vec<String> {
            let nodes = self.doc.graph.nodes.iter();
            let old = nodes.map(|node| node.id.clone()).collect();
            self.doc.delete(&old).unwrap();
            self.layouts.clear();
            self.positions.clear();
            let deal = |&[x, y, width, height]: &[f32; 4]| {
                let id = self.doc.add("number").unwrap();
                let spec = &self.doc.live.interfaces()[&id];
                let mut layout = CardLayout::new(spec, None);
                layout.bounds.size = size(px(width), px(height));
                self.layouts.insert(id.clone(), layout);
                self.positions.insert(id.clone(), pos(x, y));
                id
            };
            cards.iter().map(deal).collect()
        }

        fn edit<T>(&mut self, act: impl FnOnce(&mut Table) -> T) -> T {
            act(&mut Table {
                graph: &self.doc.graph,
                routes: &self.doc.routes(),
                layouts: &self.layouts,
                positions: &mut self.positions,
                arriving: vec![],
            })
        }

        fn group(&mut self, ids: &[&String]) -> String {
            let ids: Vec<_> = ids.iter().map(|id| (*id).clone()).collect();
            let id = self.doc.group(&ids, &[], 0).unwrap();
            let specs = self.doc.interfaces(&self.doc.routes());
            let group = self.doc.graph.group(&id).unwrap().clone();
            for card in [&id, &group.inlet(), &group.outlet()] {
                let (spec, width) = (&specs[card], &|_: &str, _| px(60.));
                let layout = if *card == id {
                    CardLayout::group(spec, vec![], width)
                } else {
                    CardLayout::terminals(spec, "", None, None, width)
                };
                self.layouts.insert(card.clone(), layout);
            }
            self.edit(|table| {
                let center = table.extent(&group).unwrap().center();
                table.place_group(&group, center);
            });
            self.check();
            id
        }

        fn ungroup(&mut self, id: &str) {
            let mut next = self.doc.graph.clone();
            next.groups.retain(|group| group.id != id);
            let gone = self.edit(|table| table.dissolved(&next));
            self.doc.ungroup(id).unwrap();
            let specs = self.doc.interfaces(&self.doc.routes());
            self.positions.retain(|id, _| specs.contains_key(id));
            self.edit(|table| gone.iter().for_each(|group| table.place_contents(group)));
            self.check();
        }

        fn check(&mut self) {
            let ids: Vec<_> = self.positions.keys().cloned().collect();
            self.edit(|table| {
                for id in &ids {
                    let card = table.spot(id).unwrap().face;
                    for other in table.others(table.routes.home(id), |other| other == id) {
                        assert!(!other.face.intersects(&card), "{id} is covered");
                    }
                }
            });
        }

        fn reopen(&mut self) {
            let places = &self.positions;
            let mut layout = Layout::new(places, &[], &[], None);
            layout.complete(&self.doc.graph);
            self.positions = layout.places();
        }

        fn arrangement(&self, ids: &[String]) -> Vec<Pos> {
            let places = ids.iter().map(|id| self.positions[id]);
            places.map(|at| at - self.positions[&ids[0]]).collect()
        }
    }

    const FIXTURE: [[f32; 4]; 9] = [
        [-380., -500., 302., 200.],
        [-380., -100., 302., 214.],
        [-380., 300., 260., 250.],
        [-40., -100., 344., 132.],
        [-40., 300., 302., 180.],
        [340., -100., 322., 328.],
        [340., 300., 302., 146.],
        [340., 480., 322., 328.],
        [690., -100., 322., 328.],
    ];
    const TIGHT: [[f32; 4]; 4] = [
        [0., 0., 300., 200.],
        [330., 0., 320., 200.],
        [330., 220., 320., 200.],
        [660., 0., 300., 200.],
    ];
    const ROW: [[f32; 4]; 4] = [
        [0., 0., 302., 180.],
        [330., 0., 302., 180.],
        [660., 0., 302., 180.],
        [990., 0., 302., 180.],
    ];

    #[tokio::test]
    async fn groups_that_come_and_go_in_any_order_leave_the_nodes_where_they_were() {
        type Case = (&'static [[f32; 4]], &'static [&'static [usize]]);
        let cases: [Case; 6] = [
            (&TIGHT, &[&[1, 2]]),
            (&FIXTURE, &[&[1, 2, 3, 4, 5, 6, 7], &[5, 6, 7]]),
            (&FIXTURE, &[&[1, 2, 3, 4, 5, 6, 7], &[1, 2], &[5, 7]]),
            (&ROW, &[&[0, 3], &[4, 1]]),
            (&ROW, &[&[0, 2, 3], &[0, 2]]),
            (&ROW, &[&[0, 2], &[1, 3]]),
        ];
        let mut desk = Desk::new().await;
        for (cards, groups) in cases {
            let count = groups.len();
            for order in 0..count {
                for reopened in [false, true] {
                    let mut ids = desk.deal(cards);
                    let nodes = ids.clone();
                    let before = desk.arrangement(&nodes);
                    for group in groups {
                        let members: Vec<_> = group.iter().map(|&i| &ids[i]).collect();
                        let id = desk.group(&members);
                        ids.push(id);
                    }
                    for i in 0..count {
                        if reopened {
                            desk.reopen();
                        }
                        desk.ungroup(&ids[cards.len() + (order + i) % count]);
                    }
                    assert_eq!(desk.arrangement(&nodes), before, "{groups:?} from {order}");
                    desk.reopen();
                }
            }
        }
    }

    #[tokio::test]
    async fn contents_go_along_with_every_move_and_make_room_together() {
        let inside = 1..8;
        let column = 5..8;
        let (far, aside) = (pos(2200., -440.), pos(66., 220.));
        let mut desk = Desk::new().await;
        for outer_first in [false, true] {
            for covered in [false, true] {
                let ids = desk.deal(&FIXTURE);
                let before = desk.positions.clone();
                let outer = desk.group(&ids[inside.clone()].iter().collect::<Vec<_>>());
                *desk.positions.get_mut(&ids[4]).unwrap() += pos(0., 44.);
                let inner = desk.group(&ids[column.clone()].iter().collect::<Vec<_>>());
                *desk.positions.get_mut(&inner).unwrap() += aside;
                *desk.positions.get_mut(&outer).unwrap() += far;
                if covered {
                    let at = before[&ids[1]] + far + pos(-44., 22.);
                    desk.positions.insert(ids[8].clone(), at);
                }
                desk.reopen();
                let groups = if outer_first {
                    [outer, inner]
                } else {
                    [inner, outer]
                };
                groups.iter().for_each(|id| desk.ungroup(id));
                let way = |i: usize| {
                    let origin = desk.positions[&ids[0]] - before[&ids[0]];
                    desk.positions[&ids[i]] - before[&ids[i]] - origin
                };
                let shift = way(1);
                assert_eq!(shift != far, covered);
                assert_eq!([way(2), way(3)], [shift; 2]);
                assert_eq!(way(4), shift + pos(0., 44.));
                for i in column.clone() {
                    assert_eq!(way(i), shift + aside);
                }
            }
        }
    }

    #[test]
    fn a_group_that_is_gone_closes_with_all_that_were_open_in_it() {
        let level = |group: &str| Level {
            group: group.into(),
            camera: Camera::default(),
            viewport: Viewport::default(),
        };
        let levels = Levels {
            open: ["g", "h"].map(level).into(),
            ..Levels::default()
        };
        assert_eq!(levels.groups().collect::<Vec<_>>(), ["g", "h"]);
        let standing = |change: &dyn Fn(&mut Graph)| {
            let (mut graph, _) = nested(&[]);
            change(&mut graph);
            levels.standing(&graph.routes().unwrap(), &graph)
        };
        assert_eq!(standing(&|_| {}), 2);
        assert_eq!(
            standing(&|graph| {
                graph.groups[1].members = vec!["b".into(), "c".into()];
                graph.groups.remove(0);
            }),
            1
        );
        assert_eq!(
            standing(&|graph| graph.groups[1].members = vec!["b".into()]),
            1
        );
        assert_eq!(standing(&|graph| _ = graph.groups.remove(1)), 0);
    }

    #[test]
    fn a_file_keeps_the_view_of_the_outermost_canvas() {
        let (outer, inner) = (view(7., 3., -1.), view(90., 60., 0.));
        let window = size(px(800.), px(600.));
        let mut shown = Viewport::of(window);
        let mut levels = Levels::default();
        assert_eq!(levels.outermost(outer, &mut shown).0, outer);
        levels.open.push(Level {
            group: "g".into(),
            camera: outer,
            viewport: Viewport::default(),
        });
        let (camera, viewport) = levels.outermost(inner, &mut shown);
        assert!(camera == outer && !viewport.has(window));
        let mut camera = inner;
        let views = levels.views(&mut camera, &mut shown);
        let views: Vec<_> = views.map(|(camera, _)| *camera).collect();
        assert_eq!(views, [outer, inner]);
    }

    #[test]
    fn while_a_group_closes_every_command_means_the_canvas_one_goes_to() {
        let window = size(px(800.), px(600.));
        let views = [view(7., 3., -1.), view(90., 60., 0.), view(-40., 5., 0.5)];
        let level = |group: &str, camera| Level {
            group: group.into(),
            camera,
            viewport: Viewport::of(window),
        };
        let whole = || Levels {
            open: vec![level("g", views[0]), level("h", views[1])],
            ..Levels::default()
        };
        let place = |levels: &Levels, camera: Camera| {
            let groups = levels.groups().map(str::to_owned);
            (groups.collect::<Vec<_>>(), camera)
        };
        for depth in [0, 1] {
            let (mut levels, mut camera) = (whole(), views[2]);
            let mut viewport = Viewport::of(window);
            let inside = place(&levels, camera);
            let left = levels.leave(depth, &mut camera, &mut viewport);
            let goal = (inside.0[..depth].to_vec(), views[depth]);
            assert!(place(&levels, camera) == goal);
            levels.flight = Some(Flight {
                depth,
                share: Glide::rest(0.5),
                left,
                area: Bounds::default(),
            });
            camera.pan.x += px(12.);
            let moved = place(&levels, camera);
            let stepped = levels.step_in(&mut camera);
            assert!(place(&levels, camera) == inside);
            assert_eq!(levels.open[depth].camera, moved.1);
            levels.step_home(&stepped, &mut camera);
            assert!(place(&levels, camera) == moved);
            let left = levels.flight.take().and_then(|flight| flight.left);
            levels.return_to(left.unwrap(), &mut camera, &mut viewport);
            assert!(place(&levels, camera) == inside);
            let again = levels.leave(depth, &mut camera, &mut viewport);
            assert!(again.is_some() && place(&levels, camera) == moved);
        }
    }

    #[test]
    fn a_group_knows_its_last_nodes_and_its_own_cables() {
        let inside = |wires: &[[&str; 2]], group: &str| {
            let (graph, routes) = nested(wires);
            let inside = Inside::of_all(&graph, &routes).remove(group).unwrap();
            let nodes = inside.nodes.iter().map(|&i| graph.nodes[i].id.as_str());
            (
                nodes.collect::<String>(),
                inside.ends.concat(),
                inside.wires,
            )
        };
        let found = |nodes: &str, ends: &str, wires: &[usize]| {
            (nodes.to_owned(), ends.to_owned(), wires.to_vec())
        };
        assert_eq!(inside(&[], "g"), found("bc", "bc", &[]));
        let mut wires = vec![
            ["a.v", "g.x"],
            ["g/in.x", "b.v"],
            ["b.v", "h.x"],
            ["h/in.x", "c.v"],
            ["c.v", "h/out.y"],
            ["h.y", "g/out.y"],
        ];
        assert_eq!(inside(&wires, "g"), found("bc", "c", &[1, 2, 5]));
        assert_eq!(inside(&wires, "h"), found("c", "c", &[3, 4]));
        wires[5] = ["b.v", "g/out.y"];
        assert_eq!(inside(&wires, "g").1, "bc");
        wires[1] = ["h.y", "b.v"];
        assert_eq!(inside(&wires, "g").1, "b");
        wires[1] = ["g/in.x", "b.v"];
        wires[2] = ["g/in.x", "h.x"];
        wires.push(["g.y", "a.v"]);
        wires.remove(0);
        assert_eq!(inside(&wires, "g").1, "bc");
        let flat = serde_json::from_value(json!({"nodes":{"n":{"kind":"hold"}}}));
        assert!(Inside::of_all(&flat.unwrap(), &Routes::default()).is_empty());
    }
}
