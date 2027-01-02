use std::{
    collections::{BTreeSet, HashMap, HashSet},
    sync::Arc,
};

use super::{Connection, Endpoint, Graph, GraphError, Node};
use crate::{Interface, Interfaces, Role, Shape};

const INLET: &str = "in";
const OUTLET: &str = "out";

#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct GroupOrigin {
    pub source: String,
    pub saved: String,
    pub placed: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NodeGroup {
    pub id: String,
    pub name: String,
    pub paper: u8,
    pub independent: bool,
    pub identity: Option<String>,
    pub origin: Option<Arc<GroupOrigin>>,
    pub variants: Option<Arc<super::Variants>>,
    pub members: Vec<String>,
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
}

impl NodeGroup {
    pub fn inlet(&self) -> String {
        format!("{}/{INLET}", self.id)
    }

    pub fn outlet(&self) -> String {
        format!("{}/{OUTLET}", self.id)
    }

    pub(super) fn sides(&self) -> [(&[String], String, String); 2] {
        [
            (&self.inputs, self.id.clone(), self.inlet()),
            (&self.outputs, self.outlet(), self.id.clone()),
        ]
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Share {
    #[default]
    Whole,
    Without(BTreeSet<String>),
    Only(BTreeSet<String>),
}

impl Share {
    fn divide(&self) -> Option<(&BTreeSet<String>, bool)> {
        match self {
            Self::Whole => None,
            Self::Without(groups) => Some((groups, false)),
            Self::Only(groups) => Some((groups, true)),
        }
    }

    pub fn away(&self, graph: &Graph) -> Vec<String> {
        let Some((named, own)) = self.divide() else {
            return vec![];
        };
        if !own {
            return named.iter().cloned().collect();
        }
        let owners = graph
            .groups
            .iter()
            .filter(|group| group.independent && !named.contains(&group.id));
        let main = (!named.contains("")).then(String::new);
        main.into_iter()
            .chain(owners.map(|group| group.id.clone()))
            .collect()
    }

    pub fn runs(&self, owner: &str) -> bool {
        self.divide()
            .is_none_or(|(named, own)| named.contains(owner) == own)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Routes {
    owners: HashMap<String, String>,
    slips: HashMap<String, Vec<Endpoint>>,
    homes: HashMap<String, String>,
    feeds: HashMap<Endpoint, Feed>,
    late: HashSet<Endpoint>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Feed {
    pub from: Option<Endpoint>,
    pub late: bool,
}

impl Routes {
    pub fn slips(&self, id: &str) -> &[Endpoint] {
        self.slips.get(id).map_or(&[], Vec::as_slice)
    }

    pub fn owner(&self, id: &str) -> &str {
        self.owners.get(id).map_or("", String::as_str)
    }

    pub fn home(&self, id: &str) -> Option<&str> {
        self.homes.get(id).map(String::as_str)
    }

    pub fn source<'a>(&'a self, from: &'a Endpoint) -> Option<&'a Endpoint> {
        let mut from = from;
        while let Some(feed) = self.feeds.get(from) {
            from = feed.from.as_ref()?;
        }
        Some(from)
    }

    pub fn made<'a>(&'a self, group: &'a NodeGroup) -> impl Iterator<Item = &'a Endpoint> {
        group.outputs.iter().filter_map(|output| {
            let (node, port) = (group.id.clone(), output.clone());
            let feed = self.feeds.get(&Endpoint { node, port })?;
            self.source(feed.from.as_ref()?)
        })
    }

    pub fn late(&self, from: &Endpoint, to: &Endpoint) -> bool {
        self.waits(to) || self.passed(from).any(|port| self.feeds[port].late)
    }

    pub fn waits(&self, to: &Endpoint) -> bool {
        self.late.contains(to)
    }

    pub(super) fn way(&self, from: &Endpoint, to: &Endpoint) -> Vec<(String, bool)> {
        let mut route = Vec::new();
        for port in self.passed(from) {
            let feed = &self.feeds[port];
            route.push((self.owner(&port.node).to_owned(), feed.late));
        }
        route.reverse();
        route.push((self.owner(&to.node).to_owned(), self.late.contains(to)));
        let start = self
            .source(from)
            .map_or_else(String::new, |source| self.owner(&source.node).to_owned());
        let mut path = Vec::<(String, bool)>::new();
        for (id, late) in route {
            if let Some((_, delay)) = path.last_mut().filter(|(last, _)| *last == id) {
                *delay |= late;
            } else if id != start || late || !path.is_empty() {
                path.push((id, late));
            }
        }
        if path.len() == 1 && path[0].0 == start {
            path.clear();
        }
        path
    }

    pub fn passed<'a>(&'a self, from: &'a Endpoint) -> impl Iterator<Item = &'a Endpoint> {
        let port = |from| self.feeds.get_key_value(from);
        std::iter::successors(port(from), move |(_, feed)| port(feed.from.as_ref()?))
            .map(|(port, _)| port)
    }

    fn open_circles(&mut self) {
        let late = self.feeds.iter().filter(|(_, feed)| feed.late);
        let late: Vec<_> = late.map(|(port, _)| port.clone()).collect();
        for port in late {
            let way = self.passed(&port).skip(1).take(self.feeds.len());
            if way.into_iter().any(|next| *next == port) {
                self.feeds.insert(port, Feed::default());
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place<'a> {
    Node(&'a Node),
    Group(&'a NodeGroup),
    Inlet(&'a NodeGroup),
    Outlet(&'a NodeGroup),
}

impl Graph {
    pub fn group(&self, id: &str) -> Option<&NodeGroup> {
        self.groups.iter().find(|group| group.id == id)
    }

    pub fn place(&self, id: &str) -> Option<Place<'_>> {
        if let Some(node) = self.nodes.iter().find(|node| node.id == id) {
            return Some(Place::Node(node));
        }
        if let Some(group) = self.group(id) {
            return Some(Place::Group(group));
        }
        let (group, side) = id.rsplit_once('/')?;
        let group = self.group(group)?;
        match side {
            INLET => Some(Place::Inlet(group)),
            OUTLET => Some(Place::Outlet(group)),
            _ => None,
        }
    }

    pub fn contents<'a>(&'a self, id: &str) -> Vec<&'a str> {
        let mut found = Vec::new();
        let mut next = vec![id];
        let mut seen = HashSet::from([id]);
        while let Some(id) = next.pop() {
            let mut visit = |child: &'a str| {
                if seen.insert(child) {
                    found.push(child);
                    next.push(child);
                }
            };
            match self.place(id) {
                Some(Place::Node(node)) => node.children().for_each(&mut visit),
                Some(Place::Group(group)) => group
                    .members
                    .iter()
                    .map(String::as_str)
                    .for_each(&mut visit),
                _ => {}
            }
        }
        found
    }

    pub fn reached<'a>(&'a self, to: &'a Endpoint) -> Vec<&'a Endpoint> {
        let mut ends = vec![];
        let mut seen = HashSet::new();
        let mut next = vec![to];
        while let Some(to) = next.pop() {
            let start = self.groups.iter().find_map(|group| {
                let inside = to.node == group.outlet();
                (inside || to.node == group.id).then(|| Endpoint {
                    node: if inside {
                        group.id.clone()
                    } else {
                        group.inlet()
                    },
                    port: to.port.clone(),
                })
            });
            match start {
                Some(start) if seen.insert(start.clone()) => {
                    let leaving = self.connections.iter().filter(|wire| wire.from == start);
                    next.extend(leaving.map(|wire| &wire.to));
                }
                Some(_) => {}
                None => ends.push(to),
            }
        }
        ends
    }

    pub fn fed<'a>(&'a self, group: &NodeGroup, port: &str) -> Vec<&'a Endpoint> {
        let start = Endpoint {
            node: group.inlet(),
            port: port.to_owned(),
        };
        let leaving = self.connections.iter().filter(|wire| wire.from == start);
        let fed = leaving.flat_map(|wire| match self.place(&wire.to.node) {
            Some(Place::Group(inner)) => self.fed(inner, &wire.to.port),
            Some(Place::Node(_)) => vec![&wire.to],
            _ => vec![],
        });
        fed.collect()
    }

    pub fn end<'a>(&'a self, to: &'a Endpoint) -> Option<&'a Endpoint> {
        match self.group(&to.node) {
            Some(group) => self.fed(group, &to.port).into_iter().next(),
            None => Some(to),
        }
    }

    pub fn open_inputs(&self) -> Vec<Vec<&Endpoint>> {
        let mut open = vec![];
        for group in &self.groups {
            let wires = self.connections.iter();
            let arriving = wires.filter(|wire| wire.to.node == group.id);
            let taken: HashSet<_> = arriving.map(|wire| &wire.to.port).collect();
            let inputs = group.inputs.iter().filter(|port| !taken.contains(port));
            open.extend(inputs.map(|port| self.fed(group, port)));
        }
        open
    }

    pub fn slot_links(&self) -> HashMap<&str, Vec<&str>> {
        let mut links = HashMap::<&str, Vec<&str>>::new();
        for host in &self.nodes {
            for child in host.children() {
                links.entry(&host.id).or_default().push(child);
                links.entry(child).or_default().push(&host.id);
                if self.group(child).is_some() {
                    for id in self.contents(child) {
                        links.entry(child).or_default().push(id);
                        links.entry(id).or_default().push(child);
                    }
                }
            }
        }
        links
    }

    pub fn with_slots(&self, mut nodes: HashSet<String>) -> HashSet<String> {
        let links = self.slot_links();
        let mut next: Vec<_> = links
            .keys()
            .copied()
            .filter(|id| nodes.contains(*id))
            .collect();
        while let Some(id) = next.pop() {
            for &child in &links[id] {
                if nodes.insert(child.to_owned()) {
                    next.push(child);
                }
            }
        }
        nodes
    }

    pub fn behind<'a>(&'a self, specs: &'a Interfaces, nodes: &'a [String]) -> BTreeSet<&'a str> {
        let links = self.slot_links();
        let mut found = BTreeSet::new();
        let mut next: Vec<_> = nodes.iter().map(String::as_str).collect();
        while let Some(id) = next.pop() {
            if found.insert(id) {
                next.extend(links.get(id).into_iter().flatten().copied());
                let leaving = self.connections.iter().filter(|wire| wire.from.node == id);
                let ends = leaving.flat_map(|wire| self.reached(&wire.to));
                next.extend(ends.map(|end| &*end.node));
                next.extend(self.listeners(specs, id).map(|node| &*node.id));
            }
        }
        found
    }

    pub fn feeding<'a>(
        &'a self,
        specs: &'a Interfaces,
        nodes: impl IntoIterator<Item = &'a str>,
    ) -> Result<HashSet<String>, GraphError> {
        let routes = self.routes()?;
        let links = self.slot_links();
        let mut found = HashSet::new();
        let mut next: Vec<_> = nodes.into_iter().collect();
        while let Some(id) = next.pop() {
            if !found.insert(id.to_owned()) {
                continue;
            }
            next.extend(links.get(id).into_iter().flatten().copied());
            let arriving = self.connections.iter().filter(|wire| wire.to.node == id);
            let sources = arriving.filter_map(|wire| routes.source(&wire.from));
            next.extend(self.sources(specs, id).map(|sender| sender.id.as_str()));
            next.extend(sources.map(|from| from.node.as_str()));
        }
        Ok(found)
    }

    pub fn only(mut self, nodes: &HashSet<String>) -> Self {
        let groups = self.groups.iter();
        let groups = groups.flat_map(|group| [group.id.clone(), group.inlet(), group.outlet()]);
        let mut kept = self.with_slots(nodes.clone());
        kept.extend(groups);
        self.nodes.retain(|node| kept.contains(&node.id));
        for group in &mut self.groups {
            group.members.retain(|id| kept.contains(id));
        }
        self.connections.retain(|Connection { from, to, .. }| {
            kept.contains(&from.node) && kept.contains(&to.node)
        });
        self
    }

    pub fn routes(&self) -> Result<Routes, GraphError> {
        let places = self.places()?;
        let homes = self.homes(&places)?;
        self.check_slots(&places, &homes)?;

        let mut arriving = HashMap::new();
        for wire @ Connection { from, to, .. } in &self.connections {
            let find = |id: &String| {
                let unknown = || GraphError::UnknownNode(id.clone());
                places.get(id).ok_or_else(unknown)
            };
            let known = match find(&to.node)? {
                Place::Node(_) => true,
                Place::Group(group) => group.inputs.contains(&to.port),
                Place::Inlet(_) => false,
                Place::Outlet(group) => group.outputs.contains(&to.port),
            };
            if !known {
                return Err(GraphError::UnknownInput(to.clone()));
            }
            if arriving.insert(to, wire).is_some() {
                return Err(GraphError::DuplicateInput(to.clone()));
            }
            let known = match find(&from.node)? {
                Place::Node(_) => true,
                Place::Group(group) => group.outputs.contains(&from.port),
                Place::Inlet(group) => group.inputs.contains(&from.port),
                Place::Outlet(_) => false,
            };
            if !known {
                return Err(GraphError::UnknownOutput(from.clone()));
            }
            if homes.get(&from.node) != homes.get(&to.node) {
                return Err(GraphError::Crossing {
                    from: from.clone(),
                    to: to.clone(),
                });
            }
        }

        let late = self.late();
        let mut feeds = HashMap::new();
        for group in &self.groups {
            for (names, end, start) in group.sides() {
                for name in names {
                    let port = |node: &str| Endpoint {
                        node: node.into(),
                        port: name.clone(),
                    };
                    let end = port(&end);
                    let wire = arriving.get(&end);
                    let from = wire.map(|wire| wire.from.clone());
                    let late = late.contains(&end);
                    feeds.insert(port(&start), Feed { from, late });
                }
            }
        }
        let mut owners = HashMap::new();
        let mounted = self.slot_links();
        let independent =
            |group: &NodeGroup| group.independent && !mounted.contains_key(group.id.as_str());
        for group in self.groups.iter().filter(|group| independent(group)) {
            let mut inside = vec![group];
            while let Some(parent) = inside.pop() {
                for id in parent
                    .members
                    .iter()
                    .cloned()
                    .chain([parent.inlet(), parent.outlet()])
                {
                    if let Place::Group(child) = places[&id]
                        && !independent(child)
                    {
                        inside.push(child);
                    }
                    owners.insert(id, group.id.clone());
                }
            }
        }
        let mut slips = HashMap::new();
        if !self.groups.is_empty() {
            let mut before: HashMap<&str, Vec<&Endpoint>> = HashMap::new();
            for wire in &self.connections {
                if !matches!(places[&wire.from.node], Place::Inlet(_)) {
                    before.entry(&wire.to.node).or_default().push(&wire.from);
                }
            }
            for group in &self.groups {
                let mut front: Vec<Endpoint> = Vec::new();
                let directed = group.outputs.iter().filter_map(|port| {
                    let to = Endpoint {
                        node: group.outlet(),
                        port: port.clone(),
                    };
                    arriving.get(&to).map(|wire| &wire.from)
                });
                for end in directed {
                    if group.members.contains(&end.node)
                        && !front.iter().any(|e| e.node == end.node)
                    {
                        front.push(end.clone());
                        if front.len() == 2 {
                            break;
                        }
                    }
                }
                if let [last] = &front[..]
                    && let Some(others) = before.get(last.node.as_str())
                    && let Some(end) = others.iter().find(|e| e.node != last.node)
                {
                    front.push((*end).clone());
                }
                for id in group.members.iter().rev() {
                    if front.len() == 2 {
                        break;
                    }
                    if !front.iter().any(|e| &e.node == id) {
                        front.push(Endpoint {
                            node: id.clone(),
                            port: String::new(),
                        });
                    }
                }
                slips.insert(group.id.clone(), front);
            }
        }
        let mut routes = Routes {
            slips,
            homes,
            owners,
            feeds,
            late,
        };
        routes.open_circles();
        Ok(routes)
    }

    fn places(&self) -> Result<HashMap<String, Place<'_>>, GraphError> {
        let nodes = self.nodes.iter();
        let nodes = nodes.map(|node| (node.id.clone(), Place::Node(node)));
        let groups = self.groups.iter().flat_map(|group| {
            [
                (group.id.clone(), Place::Group(group)),
                (group.inlet(), Place::Inlet(group)),
                (group.outlet(), Place::Outlet(group)),
            ]
        });
        let mut places = HashMap::with_capacity(self.nodes.len() + 3 * self.groups.len());
        for (id, place) in nodes.chain(groups) {
            if id.trim().is_empty() {
                return Err(GraphError::EmptyId);
            }
            if places.insert(id.clone(), place).is_some() {
                return Err(GraphError::DuplicateId(id));
            }
        }
        Ok(places)
    }

    fn homes(
        &self,
        places: &HashMap<String, Place<'_>>,
    ) -> Result<HashMap<String, String>, GraphError> {
        let mut homes = HashMap::new();
        for group in &self.groups {
            let broken = |why: String| Err(GraphError::Group(group.id.clone(), why));
            for names in [&group.inputs, &group.outputs] {
                let mut seen = HashSet::new();
                for name in names {
                    if name.trim().is_empty() {
                        return broken("has a port without a name".into());
                    }
                    if !seen.insert(name) {
                        return broken(format!("has two ports with the name {name:?} on one side"));
                    }
                }
            }
            for id in &group.members {
                match places.get(id) {
                    Some(Place::Node(_) | Place::Group(_)) => {}
                    Some(_) => return broken(format!("cannot hold {id:?}, an end of a group")),
                    None => return Err(GraphError::UnknownNode(id.clone())),
                }
                if homes.insert(id.clone(), group.id.clone()).is_some() {
                    return broken(format!("holds {id:?}, which is in a group already"));
                }
            }
            for end in [group.inlet(), group.outlet()] {
                homes.insert(end, group.id.clone());
            }
        }
        for group in &self.groups {
            let mut around = homes.get(&group.id);
            for _ in 0..self.groups.len() {
                around = around.and_then(|id| homes.get(id));
            }
            if around.is_some() {
                return Err(GraphError::Group(group.id.clone(), "holds itself".into()));
            }
        }
        Ok(homes)
    }

    pub fn interfaces(&self, routes: &Routes, nodes: &Interfaces) -> Interfaces {
        self.group_interfaces(routes, nodes, true)
    }

    pub fn renewed_interfaces(
        &self,
        nodes: &Interfaces,
        before: &Interfaces,
        made: &Interfaces,
    ) -> Option<Interfaces> {
        let mut next = made.clone();
        if before.len() != nodes.len() {
            return None;
        }
        for ((id, old), (key, new)) in before.iter().zip(nodes) {
            if id != key {
                return None;
            }
            if Arc::ptr_eq(old, new) {
                continue;
            }
            if old.inputs != new.inputs
                || old.outputs != new.outputs
                || old.roles != new.roles
                || old.groups != new.groups
            {
                return None;
            }
            next.insert(id.clone(), new.clone());
        }
        for node in &self.nodes {
            let (Some(own), Some(spec)) = (nodes.get(&node.id), next.get_mut(&node.id)) else {
                continue;
            };
            match &node.name {
                None if !Arc::ptr_eq(own, spec) => *spec = own.clone(),
                Some(name) if spec.labels.title.as_ref() != Some(name) => {
                    Arc::make_mut(spec).labels.title = Some(name.clone());
                }
                _ => {}
            }
        }
        Some(next)
    }

    pub(super) fn group_interfaces(
        &self,
        routes: &Routes,
        nodes: &Interfaces,
        locked: bool,
    ) -> Interfaces {
        let mut wanted: HashMap<&Endpoint, (Shape, Role)> = HashMap::new();
        for Connection { from, to, .. } in &self.connections {
            let Some(spec) = nodes.get(&to.node) else {
                continue;
            };
            let Some(shape) = spec.inputs.get(&to.port) else {
                continue;
            };
            let role = spec.role(&to.port);
            for port in routes.passed(from) {
                let new = || (shape.clone(), role);
                let (strictest, strongest) = wanted.entry(port).or_insert_with(new);
                if let Some(shape) = strictest.narrowed(shape) {
                    *strictest = shape;
                }
                if role == Role::Required || *strongest == Role::Optional {
                    *strongest = role;
                }
            }
        }
        let wanted = |port: &Endpoint| match wanted.get(port) {
            Some(wanted) => wanted.clone(),
            None => (Shape::Any, Role::Optional),
        };
        let give = |spec: &mut Interface, port: Endpoint| {
            let shape = routes
                .source(&port)
                .and_then(|from| nodes.get(&from.node)?.outputs.get(&from.port));
            spec.outputs
                .insert(port.port, shape.cloned().unwrap_or(Shape::Undefined));
        };

        let mut interfaces = nodes.clone();
        for node in &self.nodes {
            if let (Some(name), Some(spec)) = (&node.name, interfaces.get_mut(&node.id)) {
                Arc::make_mut(spec).labels.title = Some(name.clone());
            }
        }
        for group in &self.groups {
            let [mut outside, mut inlet, mut outlet] = [(); 3].map(|()| Interface::default());
            for name in &group.inputs {
                let port = Endpoint {
                    node: group.inlet(),
                    port: name.clone(),
                };
                let (shape, role) = wanted(&port);
                outside.inputs.insert(name.clone(), shape);
                if role != Role::Required {
                    outside.roles.insert(name.clone(), role);
                }
                give(&mut inlet, port);
            }
            for name in &group.outputs {
                let port = Endpoint {
                    node: group.id.clone(),
                    port: name.clone(),
                };
                outlet.inputs.insert(name.clone(), wanted(&port).0);
                outlet.roles.insert(name.clone(), Role::Optional);
                give(&mut outside, port);
            }
            if locked && let Some(variants) = &group.variants {
                variants.apply(&mut outside, &mut inlet, &mut outlet);
            }
            interfaces.insert(group.id.clone(), outside.into());
            interfaces.insert(group.inlet(), inlet.into());
            interfaces.insert(group.outlet(), outlet.into());
        }
        interfaces
    }
}
