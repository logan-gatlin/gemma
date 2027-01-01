mod project;
pub use project::{Entry, ProjectNode, Resources};
mod setups;
pub use setups::Setup;
mod variants;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    fmt,
    path::PathBuf,
};
pub use variants::{Change, Variants};

use indexmap::IndexMap;
use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{Error as _, MapAccess, SeqAccess, Visitor},
    forward_to_deserialize_any,
    ser::Error as _,
};
use serde_json::{Value, value::RawValue};

use super::{
    Channel, Connection, DEFAULT_TICKS, Endpoint, Graph, GraphError, MOST_TICKS, Node, NodeGroup,
    Place, Settings, SharedList,
};
use crate::words::misread;

const INSIDE: &str = "in";
const LATE: char = '~';
pub const LEAVING: char = '>';
const WIDE: usize = 100;
const NAMELESS: &str = "an empty name";
const FAR: &str = "the place is too far away";
const ZOOMS: std::ops::RangeInclusive<f64> = 0.25..=4.;

pub type Spot = [f64; 2];
type Inputs = IndexMap<String, Option<String>>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Form {
    Project,
    Setup,
    Demo,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sheet {
    pub source: Option<String>,
    pub files: Vec<String>,
    pub main: Option<String>,
    pub description: Option<String>,
    pub tags: Vec<String>,
    pub film: Option<Film>,
    pub fps: Option<crate::FrameRate>,
    pub shutter: Option<u16>,
    pub project: Option<PathBuf>,
    pub view: Option<View>,
    pub graph: Graph,
    pub places: BTreeMap<String, Spot>,
    pub order: Vec<String>,
    pub closed: BTreeMap<String, Vec<String>>,
    pub brought: BTreeMap<String, String>,
    pub resources: BTreeMap<String, Resources>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, remote = "Self", expecting = "an object")]
pub struct Film {
    #[serde(default, skip_serializing_if = "is_nothing", serialize_with = "whole")]
    pub from: f64,
    #[serde(default, skip_serializing_if = "is_nothing", serialize_with = "whole")]
    pub seconds: f64,
    #[serde(default, skip_serializing_if = "is_nothing", serialize_with = "whole")]
    pub opens: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, remote = "Self", expecting = "an object")]
pub struct View {
    #[serde(serialize_with = "whole")]
    pub zoom: f64,
    #[serde(serialize_with = "whole")]
    pub center: Spot,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, remote = "Self", expecting = "an object")]
struct Page {
    #[serde(
        default,
        deserialize_with = "there",
        skip_serializing_if = "Option::is_none"
    )]
    source: Option<String>,
    #[serde(
        default,
        deserialize_with = "there",
        skip_serializing_if = "Option::is_none"
    )]
    files: Option<Vec<String>>,
    #[serde(
        default,
        deserialize_with = "there",
        skip_serializing_if = "Option::is_none"
    )]
    main: Option<String>,
    #[serde(
        default,
        deserialize_with = "there",
        skip_serializing_if = "Option::is_none"
    )]
    description: Option<String>,
    #[serde(
        default,
        deserialize_with = "there",
        skip_serializing_if = "Option::is_none"
    )]
    tags: Option<Vec<String>>,
    #[serde(
        default,
        deserialize_with = "there",
        skip_serializing_if = "Option::is_none"
    )]
    film: Option<Film>,
    #[serde(
        default,
        deserialize_with = "there",
        skip_serializing_if = "Option::is_none"
    )]
    fps: Option<crate::FrameRate>,
    #[serde(
        default,
        deserialize_with = "there",
        skip_serializing_if = "Option::is_none"
    )]
    shutter: Option<u16>,
    #[serde(
        default,
        deserialize_with = "there",
        skip_serializing_if = "Option::is_none"
    )]
    project: Option<PathBuf>,
    #[serde(
        default,
        deserialize_with = "there",
        skip_serializing_if = "Option::is_none"
    )]
    ticks: Option<u32>,
    #[serde(
        default,
        deserialize_with = "there",
        skip_serializing_if = "Option::is_none"
    )]
    view: Option<View>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    channels: IndexMap<String, Channel>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    setups: SharedList<Setup>,
    nodes: Items,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, remote = "Self", expecting = "an object")]
pub struct Item {
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub slots: super::Slots,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub racks: BTreeMap<String, super::slots::Rack>,
    #[serde(deserialize_with = "there", skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(deserialize_with = "there", skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(
        deserialize_with = "there",
        skip_serializing_if = "Option::is_none",
        serialize_with = "whole"
    )]
    pub at: Option<Spot>,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub inputs: Inputs,
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub pinned: BTreeSet<String>,
    #[serde(deserialize_with = "there", skip_serializing_if = "Option::is_none")]
    pub outputs: Option<Inputs>,
    #[serde(deserialize_with = "there", skip_serializing_if = "Option::is_none")]
    pub args: Option<Settings>,
    #[serde(deserialize_with = "there", skip_serializing_if = "Option::is_none")]
    pub values: Option<Settings>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resources: Option<Resources>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub closed: Vec<String>,
    #[serde(deserialize_with = "there", skip_serializing_if = "Option::is_none")]
    pub brought: Option<String>,
    #[serde(
        deserialize_with = "there",
        skip_serializing_if = "Option::is_none",
        serialize_with = "whole"
    )]
    pub after: Option<f64>,
    #[serde(deserialize_with = "there", skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(
        deserialize_with = "there",
        skip_serializing_if = "Option::is_none",
        serialize_with = "whole"
    )]
    pub ends: Option<[Spot; 2]>,
    #[serde(deserialize_with = "there", skip_serializing_if = "Option::is_none")]
    pub nodes: Option<Items>,
    #[serde(deserialize_with = "there", skip_serializing_if = "Option::is_none")]
    pub paper: Option<u8>,
    #[serde(deserialize_with = "there", skip_serializing_if = "Option::is_none")]
    pub independent: Option<bool>,
    #[serde(deserialize_with = "there", skip_serializing_if = "Option::is_none")]
    pub identity: Option<String>,
    #[serde(deserialize_with = "there", skip_serializing_if = "Option::is_none")]
    pub origin: Option<std::sync::Arc<super::GroupOrigin>>,
    #[serde(deserialize_with = "there", skip_serializing_if = "Option::is_none")]
    pub variants: Option<std::sync::Arc<Variants>>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Items(pub IndexMap<String, Item>);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct States {
    nodes: Items,
    pub all: IndexMap<String, Item>,
}

#[derive(Debug)]
pub struct Flaw {
    path: Vec<String>,
    pub why: String,
}

struct Once;

struct Object<D>(D);

impl<'de, D: Deserializer<'de>> Deserializer<'de> for Object<D> {
    type Error = D::Error;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, D::Error> {
        self.0.deserialize_map(visitor)
    }

    forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf option
        unit unit_struct newtype_struct seq tuple tuple_struct map struct enum identifier ignored_any
    }
}

macro_rules! objects {
    ($($kind:ident)*) => { $(
        impl<'de> Deserialize<'de> for $kind {
            fn deserialize<D: Deserializer<'de>>(given: D) -> Result<Self, D::Error> {
                Self::deserialize(Object(given))
            }
        }

        impl Serialize for $kind {
            fn serialize<S: Serializer>(&self, out: S) -> Result<S::Ok, S::Error> {
                Self::serialize(self, out)
            }
        }
    )* };
}

objects! { Film View Page Item }

fn is_nothing(seconds: &f64) -> bool {
    *seconds == 0.
}

fn there<'de, D: Deserializer<'de>, T: Deserialize<'de>>(given: D) -> Result<Option<T>, D::Error> {
    T::deserialize(given).map(Some)
}

fn whole<T: Serialize, S: Serializer>(value: &T, out: S) -> Result<S::Ok, S::Error> {
    fn cut(value: &mut Value) {
        match value {
            Value::Array(items) => items.iter_mut().for_each(cut),
            Value::Number(number) => {
                let known = number
                    .as_f64()
                    .filter(|n| n.fract() == 0. && n.abs() < 1e15);
                if let Some(n) = known {
                    *number = (n as i64).into();
                }
            }
            _ => {}
        }
    }
    let mut value = serde_json::to_value(value).map_err(S::Error::custom)?;
    cut(&mut value);
    value.serialize(out)
}

impl<'de> Deserialize<'de> for Once {
    fn deserialize<D: Deserializer<'de>>(given: D) -> Result<Self, D::Error> {
        given.deserialize_any(Self)
    }
}

impl<'de> Visitor<'de> for Once {
    type Value = Self;

    fn expecting(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("JSON")
    }

    fn visit_unit<E>(self) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_bool<E>(self, _: bool) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_i64<E>(self, _: i64) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_u64<E>(self, _: u64) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_f64<E>(self, _: f64) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_str<E>(self, _: &str) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Self, A::Error> {
        while items.next_element::<Self>()?.is_some() {}
        Ok(self)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self, A::Error> {
        let mut seen = HashSet::new();
        while let Some(name) = map.next_key::<String>()? {
            if seen.contains(&name) {
                return Err(A::Error::custom(format!("a second {name:?}")));
            }
            seen.insert(name);
            map.next_value::<Self>()?;
        }
        Ok(self)
    }
}

fn read<'a, T: Deserialize<'a>>(text: &'a str) -> Result<T, String> {
    let once = serde_json::from_str::<Once>(text);
    let read = once.and_then(|_| serde_json::from_str(text));
    read.map_err(|error| misread(&error))
}

pub fn node_id(kind: &str) -> String {
    let stem = kind.rsplit(['/', '#']).next().unwrap_or(kind);
    let stem = stem.replace('.', "-");
    let stem = stem.trim_start_matches(|c: char| c == LATE || c.is_whitespace());
    match stem.trim_end() {
        "" | INSIDE => "node".into(),
        stem => stem.into(),
    }
}
impl<'de> Deserialize<'de> for States {
    fn deserialize<D: Deserializer<'de>>(given: D) -> Result<Self, D::Error> {
        struct Named;
        impl<'de> Visitor<'de> for Named {
            type Value = States;

            fn expecting(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
                out.write_str("states by their names")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<States, A::Error> {
                let mut states = States::default();
                while let Some(name) = map.next_key::<String>()? {
                    if name == "nodes" {
                        states.nodes = map.next_value()?;
                    } else if is_blank(&name) {
                        return Err(A::Error::custom(NAMELESS));
                    } else {
                        states.all.insert(name, map.next_value()?);
                    }
                }
                Ok(states)
            }
        }
        given.deserialize_map(Named)
    }
}

impl States {
    pub fn read(text: &str) -> Result<IndexMap<String, Self>, String> {
        let all: IndexMap<String, Self> = read(text)?;
        for (kind, own) in &all {
            let check = |own: &Self, place: &[&str], state: &Item| {
                own.sheet(&node_id(kind), kind, state).map_err(|flaw| {
                    let path: Vec<_> = flaw.path.iter().map(String::as_str).collect();
                    let nodes = state.nodes.as_ref().zip(path.get(1));
                    let inner = match nodes.is_some_and(|(nodes, id)| nodes.0.contains_key(*id)) {
                        true => &path[..],
                        false => path.get(2..).unwrap_or_default(),
                    };
                    Flaw::new(&[place, inner].concat(), flaw.why).said(text)
                })
            };
            let shared = Item {
                nodes: Some(own.nodes.clone()),
                ..Item::default()
            };
            check(&Self::default(), &[kind], &shared)?;
            for (name, state) in &own.all {
                check(own, &[kind, name], state)?;
            }
        }
        Ok(all)
    }

    pub fn sheet(&self, id: &str, kind: &str, state: &Item) -> Result<Sheet, Flaw> {
        let mut nodes = state.nodes.clone().unwrap_or_default();
        let subject = Item {
            kind: Some(state.kind.clone().unwrap_or_else(|| kind.to_owned())),
            nodes: None,
            after: None,
            error: None,
            ..state.clone()
        };
        let mut own = nodes.0.keys().map(String::as_str);
        if let Some(id) = own.find(|own| *own == id || self.nodes.0.contains_key(*own)) {
            return Err(Flaw::new(&["nodes", id], format!("a second node {id:?}")));
        }
        nodes.0.shift_insert(0, id.to_owned(), subject);
        let mut at = 0;
        while let Some((_, item)) = nodes.0.get_index(at) {
            for id in item.sources() {
                if let Some(shared) = self.nodes.0.get(&id) {
                    nodes.0.entry(id).or_insert_with(|| shared.clone());
                }
            }
            at += 1;
        }
        let page = Page {
            nodes,
            ..Page::default()
        };
        page.open(Form::Project)
    }
}

impl Item {
    fn sources(&self) -> Vec<String> {
        let leaving = self.outputs.iter().flat_map(IndexMap::values);
        let cables = self.inputs.values().chain(leaving).flatten();
        let named = cables.filter_map(|cable| cable.trim_start_matches(LATE).split_once('.'));
        let inside = self.nodes.iter().flat_map(|nodes| nodes.0.values());
        let inside = inside.flat_map(Self::sources);
        let children = self.slots.values().flat_map(super::Slot::items);
        named
            .map(|(id, _)| id.to_owned())
            .chain(children.map(|item| item.node.clone()))
            .chain(inside)
            .collect()
    }
}

impl Flaw {
    pub fn new(path: &[&str], why: impl Into<String>) -> Self {
        Self {
            path: path.iter().map(|&part| part.to_owned()).collect(),
            why: why.into(),
        }
    }

    pub fn said(&self, text: &str) -> String {
        let mut place = text;
        for part in &self.path {
            let named = serde_json::from_str::<HashMap<String, &RawValue>>(place);
            let mut named = named.unwrap_or_default();
            let list = serde_json::from_str::<Vec<&RawValue>>(place).unwrap_or_default();
            let listed = || list.get(part.parse::<usize>().ok()?).copied();
            let Some(inner) = named.remove(part).or_else(listed) else {
                break;
            };
            place = inner.get();
        }
        let start = place.as_ptr() as usize - text.as_ptr() as usize;
        let line = text[..start].matches('\n').count() + 1;
        format!("{} in line {line}", self.why)
    }
}

type Homes = HashMap<String, Option<String>>;

#[derive(Default)]
struct Opening {
    sheet: Sheet,
    homes: Homes,
    cables: Vec<(String, Endpoint)>,
}

fn trail(homes: &Homes, home: Option<&str>, rest: &[&str], why: impl Into<String>) -> Flaw {
    let mut path = rest.to_vec();
    let mut around = home;
    while let Some(id) = around {
        path.splice(0..0, [id, "nodes"]);
        around = homes[id].as_deref();
    }
    path.insert(0, "nodes");
    Flaw::new(&path, why)
}

impl Opening {
    fn take(&mut self, items: Items, home: Option<&str>) -> Result<Vec<String>, Flaw> {
        let ids = items.0.keys().cloned().collect();
        for (id, item) in items.0 {
            let grouped = item.nodes.is_some();
            let flaw = |rest: &[&str], why: String| {
                Err(trail(&self.homes, home, &[&[&*id], rest].concat(), why))
            };
            if is_blank(&id) || id == INSIDE || id.starts_with(LATE) {
                return flaw(&[], format!("{id:?} is no id for a node"));
            }
            if id.contains(['.', '/']) {
                let why = format!("the id {id:?} may not have a point or a slash");
                return flaw(&[], why);
            }
            if self.homes.contains_key(&id) {
                return flaw(&[], format!("a second node {id:?}"));
            }
            for (word, stray) in [
                ("after", item.after.is_some()),
                ("error", item.error.is_some()),
                ("kind", grouped && item.kind.is_some()),
                ("slots", grouped && !item.slots.is_empty()),
                ("racks", grouped && !item.racks.is_empty()),
                ("pinned", grouped && !item.pinned.is_empty()),
                ("args", grouped && item.args.is_some()),
                ("values", grouped && item.values.is_some()),
                ("outputs", !grouped && item.outputs.is_some()),
                ("ends", !grouped && item.ends.is_some()),
                ("paper", !grouped && item.paper.is_some()),
                ("independent", !grouped && item.independent.is_some()),
                ("identity", !grouped && item.identity.is_some()),
                ("origin", !grouped && item.origin.is_some()),
                ("variants", !grouped && item.variants.is_some()),
            ] {
                if stray {
                    return flaw(&[word], format!("unknown field `{word}`"));
                }
            }
            if !grouped && item.kind.is_none() {
                return flaw(&[], format!("{id:?} has neither a kind nor nodes"));
            }
            if let Some(variants) = &item.variants {
                if variants.others.is_empty()
                    || variants.others.contains_key(&variants.active)
                    || variants.names().any(|name| is_blank(name))
                {
                    return flaw(&["variants"], "Give each variant a different name.".into());
                }
                if let Some(name) = variants
                    .choices
                    .values()
                    .find(|name| **name != variants.active && !variants.others.contains_key(*name))
                {
                    return flaw(
                        &["variants", "choices"],
                        format!("There is no variant named “{name}”."),
                    );
                }
            }
            for (word, name) in [("kind", &item.kind), ("name", &item.name)] {
                if name.as_deref().is_some_and(is_blank) {
                    return flaw(&[word], NAMELESS.into());
                }
            }
            let unnamed = |port: &str| format!("{port:?} does not name a port");
            for (word, ports) in [
                ("inputs", Some(&item.inputs)),
                ("outputs", item.outputs.as_ref()),
            ] {
                let mut ports = ports.into_iter().flat_map(IndexMap::keys);
                if let Some(port) = ports.find(|port| !names_port(port)) {
                    return flaw(&[word, port], unnamed(port));
                }
            }
            if let Some((at, port)) = item
                .pinned
                .iter()
                .enumerate()
                .find(|(_, port)| !names_port(port))
            {
                return flaw(&["pinned", &at.to_string()], unnamed(port));
            }
            let bare = |port: &String| names_port(port.strip_prefix(LEAVING).unwrap_or(port));
            if let Some(at) = item.closed.iter().position(|port| !bare(port)) {
                return flaw(&["closed", &at.to_string()], unnamed(&item.closed[at]));
            }
            for (word, spots) in [
                ("at", item.at.as_slice()),
                ("ends", item.ends.as_ref().map_or(&[], |ends| &ends[..])),
            ] {
                if !spots.iter().all(reachable) {
                    return flaw(&[word], FAR.into());
                }
            }
            self.homes.insert(id.clone(), home.map(str::to_owned));
            let sheet = &mut self.sheet;
            sheet.order.push(id.clone());
            sheet.places.extend(item.at.map(|at| (id.clone(), at)));
            let brought = item.brought.map(|main| (id.clone(), main));
            sheet.brought.extend(brought);
            if !item.closed.is_empty() {
                sheet.closed.insert(id.clone(), item.closed);
            }
            let ports = |ports: &Inputs| ports.keys().cloned().collect();
            let inputs = ports(&item.inputs);
            let mut open = item.pinned;
            for (port, cable) in item.inputs {
                match cable {
                    Some(cable) => self.plug(cable, &id, port),
                    None => _ = open.insert(port),
                }
            }
            if let Some(nodes) = item.nodes {
                let leaving = item.outputs.unwrap_or_default();
                let group = NodeGroup {
                    paper: item.paper.unwrap_or_default(),
                    independent: item.independent.unwrap_or_default(),
                    identity: item.identity,
                    origin: item.origin,
                    variants: item.variants,
                    name: item.name.unwrap_or_else(|| id.clone()),
                    members: vec![],
                    inputs,
                    outputs: ports(&leaving),
                    id: id.clone(),
                };
                for (port, cable) in leaving {
                    if let Some(cable) = cable {
                        self.plug(cable, &group.outlet(), port);
                    }
                }
                let ends = [group.inlet(), group.outlet()].into_iter();
                let spots = item.ends.into_iter().flatten();
                self.sheet.places.extend(ends.zip(spots));
                let at = self.sheet.graph.groups.len();
                self.sheet.graph.groups.push(group);
                self.sheet.graph.groups[at].members = self.take(nodes, Some(&id))?;
            } else {
                if let Some(resources) = item.resources {
                    self.sheet.resources.insert(id.clone(), resources);
                }
                self.sheet.graph.nodes.push(Node {
                    args: item.args.unwrap_or_default(),
                    config: item.values.unwrap_or_default(),
                    member: super::Member {
                        slots: item.slots,
                        racks: item.racks,
                        id,
                        kind: item.kind.unwrap_or_default(),
                        name: item.name,
                        open,
                    }
                    .into(),
                });
            }
        }
        Ok(ids)
    }

    fn plug(&mut self, cable: String, node: &str, port: String) {
        let node = node.to_owned();
        self.cables.push((cable, Endpoint { node, port }));
    }

    fn wires(&self, form: Form) -> Result<Vec<Connection>, Flaw> {
        let (sheet, homes) = (&self.sheet, &self.homes);
        let groups = sheet.graph.groups.iter();
        let groups: HashMap<_, _> = groups.map(|group| (&*group.id, group)).collect();
        let gives = |id: &str, port: &str| {
            let group = groups.get(id);
            group.is_none_or(|group| group.outputs.iter().any(|output| output == port))
        };
        for (id, main) in &sheet.brought {
            if !homes.contains_key(main) {
                let why = format!("there is no node {main:?}");
                return Err(trail(homes, homes[id].as_deref(), &[id, "brought"], why));
            }
        }
        if let Some(main) = &sheet.main {
            let known = match main.split_once('.') {
                Some((id, port)) if form == Form::Demo => {
                    homes.contains_key(id) && names_port(port) && gives(id, port)
                }
                _ => homes.contains_key(main),
            };
            if !known {
                return Err(Flaw::new(&["main"], format!("there is no node {main:?}")));
            }
        }
        let wires = self.cables.iter().map(|(cable, to)| {
            let (near, home, side) = match to.node.split_once('/') {
                Some((group, _)) => (group, Some(group), "outputs"),
                None => (&*to.node, homes[&to.node].as_deref(), "inputs"),
            };
            let around = homes[near].as_deref();
            let flaw = |why| trail(homes, around, &[near, side, &to.port], why);
            let (late, name) = match cable.strip_prefix(LATE) {
                Some(name) => (true, name),
                None => (false, &**cable),
            };
            let parts = name.split_once('.');
            let Some((from, port)) = parts.filter(|(_, port)| names_port(port)) else {
                let why = format!("{cable:?} does not name a node and its output");
                return Err(flaw(why));
            };
            let inlet = home.filter(|_| from == INSIDE).map(|home| groups[home]);
            let known = match inlet {
                Some(group) => group.inputs.iter().any(|input| input == port),
                None => {
                    let beside = homes.get(from).map(Option::as_deref) == Some(home);
                    beside && gives(from, port)
                }
            };
            if !known {
                return Err(flaw(format!("there is no {cable:?} beside {near:?}")));
            }
            let from = Endpoint {
                node: inlet.map_or_else(|| from.to_owned(), NodeGroup::inlet),
                port: port.to_owned(),
            };
            let to = to.clone();
            Ok(Connection { from, to, late })
        });
        wires.collect()
    }

    fn close(mut self, form: Form) -> Result<Sheet, Flaw> {
        self.sheet.graph.connections = self.wires(form)?.into();
        if let Err(error) = self.sheet.graph.routes() {
            let why = error.to_string();
            return Err(match &error {
                GraphError::Slot { host, field, .. } => trail(
                    &self.homes,
                    self.homes[host].as_deref(),
                    &[host, "slots", field],
                    why,
                ),
                GraphError::UnknownInput(Endpoint { node, port }) => {
                    let home = self.homes[node].as_deref();
                    trail(&self.homes, home, &[node, "inputs", port], why)
                }
                _ => Flaw::new(&["nodes"], why),
            });
        }
        Ok(self.sheet)
    }
}

fn is_blank(name: &str) -> bool {
    name.trim().is_empty()
}

fn names_port(name: &str) -> bool {
    !is_blank(name) && !name.starts_with(LEAVING)
}

fn reachable(spot: &Spot) -> bool {
    spot.iter().all(|v| v.abs() <= Sheet::REACH)
}

impl Page {
    fn open(self, form: Form) -> Result<Sheet, Flaw> {
        let ticks = self.ticks.unwrap_or(DEFAULT_TICKS);
        for (word, foreign) in [
            ("source", self.source.is_some() && form != Form::Setup),
            ("files", self.files.is_some() && form != Form::Setup),
            ("main", self.main.is_some() && form == Form::Project),
            (
                "description",
                self.description.is_some() && form != Form::Setup,
            ),
            ("tags", self.tags.is_some() && form != Form::Setup),
            ("film", self.film.is_some() && form != Form::Demo),
            ("fps", self.fps.is_some() && form != Form::Project),
            ("shutter", self.shutter.is_some() && form != Form::Project),
        ] {
            if foreign {
                return Err(Flaw::new(&[word], format!("unknown field `{word}`")));
            }
        }
        if self
            .fps
            .is_some_and(|fps| !crate::FrameRate::CHOICES.contains(&fps))
        {
            return Err(Flaw::new(&["fps"], "unknown film rate"));
        }
        if self
            .shutter
            .is_some_and(|angle| !crate::Exposure::ANGLES.contains(&angle))
        {
            return Err(Flaw::new(&["shutter"], "unknown shutter angle"));
        }
        if !(1..=MOST_TICKS).contains(&ticks) {
            let why = format!("ticks must be from 1 to {MOST_TICKS}");
            return Err(Flaw::new(&["ticks"], why));
        }
        if let Some(view) = &self.view {
            if !ZOOMS.contains(&view.zoom) {
                let why = format!("the zoom must be from {} to {}", ZOOMS.start(), ZOOMS.end());
                return Err(Flaw::new(&["view", "zoom"], why));
            }
            if !reachable(&view.center) {
                return Err(Flaw::new(&["view", "center"], FAR));
            }
        }
        if let Some(name) = self.channels.keys().find(|name| is_blank(name)) {
            return Err(Flaw::new(&["channels", name], NAMELESS));
        }
        let mut ids = HashSet::new();
        let mut names = HashSet::new();
        for setup in &self.setups {
            if is_blank(&setup.name) || !ids.insert(&setup.id) || !names.insert(&setup.name) {
                return Err(Flaw::new(
                    &["setups"],
                    "Each setup needs its own name and id.",
                ));
            }
        }
        let channels = self.channels.into_iter();
        let channels = channels.map(|(name, channel)| Channel { name, ..channel });
        let mut opening = Opening {
            sheet: Sheet {
                source: self.source,
                files: self.files.unwrap_or_default(),
                main: self.main,
                description: self.description,
                tags: self.tags.unwrap_or_default(),
                film: self.film,
                fps: self.fps,
                shutter: self.shutter,
                project: self.project,
                view: self.view,
                graph: Graph {
                    ticks,
                    channels: channels.collect(),
                    setups: self.setups,
                    ..Graph::default()
                },
                ..Sheet::default()
            },
            ..Opening::default()
        };
        opening.take(self.nodes, None)?;
        let mut identities = HashSet::new();
        let mut cards = HashSet::new();
        for entry in opening.sheet.graph.project() {
            if !cards.insert(entry.id) {
                return Err(Flaw::new(
                    &["nodes", entry.id],
                    format!("a second node {:?}", entry.id),
                ));
            }
            if let Some(identity) = entry.identity
                && (is_blank(identity) || !identities.insert(identity))
            {
                return Err(Flaw::new(
                    &["nodes", entry.id],
                    "Each independent group needs its own identity.",
                ));
            }
        }
        opening.close(form)
    }
}

fn numbered(port: &str) -> (&str, Option<u64>) {
    let stem = port.trim_end_matches(|c: char| c.is_ascii_digit());
    (stem, port[stem.len()..].parse().ok())
}

impl Sheet {
    pub const REACH: f64 = 1e7;

    pub fn read(text: &str, form: Form) -> Result<Self, String> {
        let page: Page = read(text)?;
        page.open(form).map_err(|flaw| flaw.said(text))
    }

    pub fn text(&self) -> String {
        let value = serde_json::to_value(self.page()).expect("a sheet is JSON");
        let mut text = String::new();
        lay(&value, 0, &mut text);
        text.push('\n');
        text
    }

    fn page(&self) -> Page {
        Page {
            source: self.source.clone(),
            files: Some(self.files.clone()).filter(|files| !files.is_empty()),
            main: self.main.clone(),
            description: self.description.clone(),
            tags: Some(self.tags.clone()).filter(|tags| !tags.is_empty()),
            film: self.film.clone(),
            fps: self.fps,
            shutter: self.shutter,
            project: self.project.clone(),
            ticks: Some(self.graph.ticks).filter(|ticks| *ticks != DEFAULT_TICKS),
            view: self.view.clone(),
            channels: self.channels(),
            setups: self.graph.setups.clone(),
            nodes: self.nodes(),
        }
    }

    fn channels(&self) -> IndexMap<String, Channel> {
        let graph = &self.graph;
        let told = graph.channels.iter().filter(|channel| {
            **channel != Channel::called(&channel.name)
                || graph.transmitter(&channel.name).is_none()
        });
        told.map(|channel| (channel.name.clone(), channel.clone()))
            .collect()
    }

    fn nodes(&self) -> Items {
        let graph = &self.graph;
        let rank: HashMap<_, _> = self.order.iter().zip(0..).collect();
        let nodes = graph.nodes.iter().map(|node| &node.id);
        let mut ids: Vec<_> = nodes
            .chain(graph.groups.iter().map(|group| &group.id))
            .collect();
        ids.sort_by_key(|id| rank.get(id).copied().unwrap_or(u32::MAX));
        let inlets: HashSet<_> = graph.groups.iter().map(NodeGroup::inlet).collect();
        let mut cables = HashMap::<&str, Inputs>::new();
        for Connection { from, to, late } in &graph.connections {
            let node = if inlets.contains(&from.node) {
                INSIDE
            } else {
                &from.node
            };
            let late = if *late { "~" } else { "" };
            let cable = format!("{late}{node}.{}", from.port);
            let inputs = cables.entry(&to.node).or_default();
            inputs.insert(to.port.clone(), Some(cable));
        }
        let members = graph.groups.iter();
        let members = members.flat_map(|group| group.members.iter().map(|id| (id, &group.id)));
        let homes: HashMap<_, _> = members.collect();
        let mut levels = HashMap::<Option<&String>, Vec<&String>>::new();
        for id in ids {
            levels.entry(homes.get(id).copied()).or_default().push(id);
        }
        self.level(None, &levels, &mut cables)
    }

    fn level(
        &self,
        home: Option<&String>,
        levels: &HashMap<Option<&String>, Vec<&String>>,
        cables: &mut HashMap<&str, Inputs>,
    ) -> Items {
        let ids = levels.get(&home).into_iter().flatten();
        let items = ids.filter_map(|id| {
            let id = *id;
            let mut inputs = cables.remove(id.as_str()).unwrap_or_default();
            let mut item = Item {
                at: self.places.get(id).copied(),
                closed: self.closed.get(id).cloned().unwrap_or_default(),
                brought: self.brought.get(id).cloned(),
                ..Item::default()
            };
            match self.graph.place(id)? {
                Place::Node(node) => {
                    for port in &node.open {
                        if inputs.entry(port.clone()).or_default().is_some() {
                            item.pinned.insert(port.clone());
                        }
                    }
                    inputs.sort_by(|a, _, b, _| numbered(a).cmp(&numbered(b)));
                    item.kind = Some(node.kind.clone());
                    item.slots.clone_from(&node.slots);
                    item.racks.clone_from(&node.racks);
                    item.slots.retain(|_, slot| !slot.items().is_empty());
                    item.resources = self.resources.get(id).cloned();
                    item.name.clone_from(&node.name);
                    item.args = Some(node.args.clone()).filter(|own| !own.is_empty());
                    item.values = Some(node.config.clone()).filter(|own| !own.is_empty());
                    item.inputs = inputs;
                }
                Place::Group(group) => {
                    let mut leaving = cables.remove(&*group.outlet()).unwrap_or_default();
                    let ports = |names: &[String], cables: &mut Inputs| -> Inputs {
                        let names = names.iter();
                        let ports =
                            names.map(|name| (name.clone(), cables.shift_remove(name).flatten()));
                        ports.collect()
                    };
                    let spot = |id: String| self.places.get(&id).copied();
                    item.name = Some(group.name.clone());
                    item.paper = (group.paper != 0).then_some(group.paper);
                    item.independent = group.independent.then_some(true);
                    item.identity.clone_from(&group.identity);
                    item.origin.clone_from(&group.origin);
                    item.variants.clone_from(&group.variants);
                    item.inputs = ports(&group.inputs, &mut inputs);
                    let leaving = ports(&group.outputs, &mut leaving);
                    item.outputs = Some(leaving).filter(|leaving| !leaving.is_empty());
                    item.ends = spot(group.inlet())
                        .zip(spot(group.outlet()))
                        .map(<[Spot; 2]>::from);
                    item.nodes = Some(self.level(Some(&group.id), levels, cables));
                }
                _ => return None,
            }
            Some((id.clone(), item))
        });
        Items(items.collect())
    }
}

fn fits(value: &Value, end: usize, out: &mut String) -> bool {
    let mut parts =
        |open: &str, close: &str, parts: &mut dyn Iterator<Item = (Option<&String>, &Value)>| {
            out.push_str(open);
            for (at, (key, value)) in parts.enumerate() {
                if at > 0 {
                    out.push_str(", ");
                }
                if let Some(key) = key {
                    out.push_str(&Value::from(&**key).to_string());
                    out.push_str(": ");
                }
                if !fits(value, end, out) {
                    return false;
                }
            }
            out.push_str(close);
            out.len() <= end
        };
    match value {
        Value::Object(fields) if !fields.is_empty() => parts(
            "{ ",
            " }",
            &mut fields.iter().map(|(key, value)| (Some(key), value)),
        ),
        Value::Array(items) => parts("[", "]", &mut items.iter().map(|value| (None, value))),
        value => {
            out.push_str(&value.to_string());
            out.len() <= end
        }
    }
}

fn lay(value: &Value, deep: usize, out: &mut String) {
    let start = out.len();
    let line = out.rfind('\n').map_or(0, |at| at + 1);
    if fits(value, line + WIDE, out) || !(value.is_object() || value.is_array()) {
        return;
    }
    out.truncate(start);
    let mut parts =
        |ends: [char; 2], parts: &mut dyn Iterator<Item = (Option<&String>, &Value)>| {
            out.push(ends[0]);
            for (at, (key, value)) in parts.enumerate() {
                out.push_str(if at > 0 { ",\n" } else { "\n" });
                out.push_str(&"  ".repeat(deep + 1));
                if let Some(key) = key {
                    out.push_str(&Value::from(&**key).to_string());
                    out.push_str(": ");
                }
                lay(value, deep + 1, out);
            }
            out.push('\n');
            out.push_str(&"  ".repeat(deep));
            out.push(ends[1]);
        };
    match value {
        Value::Object(fields) => parts(
            ['{', '}'],
            &mut fields.iter().map(|(key, value)| (Some(key), value)),
        ),
        Value::Array(items) => parts(['[', ']'], &mut items.iter().map(|value| (None, value))),
        _ => {}
    }
}

impl Serialize for Sheet {
    fn serialize<S: Serializer>(&self, out: S) -> Result<S::Ok, S::Error> {
        self.page().serialize(out)
    }
}

impl<'de> Deserialize<'de> for Sheet {
    fn deserialize<D: Deserializer<'de>>(given: D) -> Result<Self, D::Error> {
        let sheet = Page::deserialize(given)?.open(Form::Project);
        sheet.map_err(|flaw| D::Error::custom(flaw.why))
    }
}

impl From<Graph> for Sheet {
    fn from(graph: Graph) -> Self {
        Self {
            graph,
            ..Self::default()
        }
    }
}

impl Serialize for Graph {
    fn serialize<S: Serializer>(&self, out: S) -> Result<S::Ok, S::Error> {
        Sheet::from(self.clone()).serialize(out)
    }
}

impl<'de> Deserialize<'de> for Graph {
    fn deserialize<D: Deserializer<'de>>(given: D) -> Result<Self, D::Error> {
        Ok(Sheet::deserialize(given)?.graph)
    }
}

impl Graph {
    pub fn belong(&mut self, package: &str) {
        self.update_project(|node| {
            if !node.kind.contains('#') {
                *node.kind = format!("{package}#{}", node.kind);
            }
        });
    }

    pub fn same(&self, other: &Self) -> bool {
        let told = |graph: &Self| {
            let mut sheet = Sheet::from(graph.clone());
            let nodes = graph.nodes.iter().map(|node| &node.id);
            let ids = nodes.chain(graph.groups.iter().map(|group| &group.id));
            sheet.order = ids.cloned().collect();
            sheet.order.sort_unstable();
            sheet.text()
        };
        told(self) == told(other)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_read_is_written_the_same() {
        let text = r##"{
  "main": "lantern",
  "description": "Calm",
  "tags": ["night"],
  "project": "../Evening",
  "ticks": 240,
  "view": { "zoom": 0.45, "center": [1350, 250.5] },
  "channels": { "Beat": {}, "Warm": { "description": "Evening", "carries": "color" } },
  "nodes": {
    "warm": {
      "kind": "@gemma/basics#color",
      "name": "Warm",
      "at": [0, -80],
      "args": { "transmits": "channel:Warm" },
      "values": { "hue": 20, "description": 42 },
      "closed": ["hue", ">color"],
      "brought": "lantern"
    },
    "lantern": {
      "name": "Lantern",
      "at": [900, 0],
      "inputs": { "Color": "warm.color", "Size": null },
      "outputs": { "Drawing": "circle.drawing", "Glow": null },
      "ends": [[0, 0], [900, 0]],
      "nodes": {
        "circle": {
          "kind": "circle",
          "inputs": { "point2": null, "point10": "~circle.edge", "stroke": "in.Color" }
        }
      },
      "paper": 3
    }
  }
}
"##;
        let sheet = Sheet::read(text, Form::Setup).unwrap();
        assert_eq!(sheet.text(), text);
        let graph = &sheet.graph;
        assert_eq!(graph.nodes[0].args["transmits"], "channel:Warm");
        assert_eq!(graph.nodes[0].config.len(), 2);
        assert_eq!(graph.groups[0].inputs, ["Color", "Size"]);
        assert!(graph.connections.iter().any(|wire| wire.late));
        assert!(graph.nodes[1].open.contains("point2"));
    }

    #[test]
    fn a_demo_shows_one_output_for_a_while() {
        let text = r#"{
  "main": "g.out",
  "film": { "from": 2.5, "seconds": 6, "opens": 3 },
  "nodes": { "g": { "name": "G", "outputs": { "out": null }, "nodes": {} } }
}
"#;
        assert_eq!(Sheet::read(text, Form::Demo).unwrap().text(), text);
        let said = Sheet::read(&text.replace("g.out", "g.in"), Form::Demo);
        assert_eq!(said.unwrap_err(), r#"there is no node "g.in" in line 2"#);
    }

    #[test]
    fn a_mistake_is_named_with_its_line() {
        for (nodes, why) in [
            (
                "\"a\": {\"kind\": \"k\"},\n>\"a\": {\"kind\": \"k\"}",
                r#"a second "a""#,
            ),
            (
                "\"a\": {\"kind\": \"k\"},\n>\"\\u0061\": {\"kind\": \"k\"}",
                r#"a second "a""#,
            ),
            (
                "\"a\": {\"kind\": \"k\", \"values\": {\"x\": {\n\"y\": 1,\n>\"y\": 2}}}",
                r#"a second "y""#,
            ),
            (
                "\"a\": {\"kind\": \"k\"},\n>\"in\": {\"kind\": \"k\"}",
                r#""in" is no id for a node"#,
            ),
            (
                ">\"b.c\": {\"kind\": \"k\"}",
                r#"the id "b.c" may not have a point or a slash"#,
            ),
            (
                ">\"b\": {\"kind\": \"k\", \"config\": {}}",
                "unknown field `config`",
            ),
            (
                "\"b\": {\"kind\": \"k\",\n>\"after\": null}",
                "invalid type: null, expected f64",
            ),
            (
                "\"b\": {\"kind\": \"k\",\n>\"outputs\": {}}",
                "unknown field `outputs`",
            ),
            (
                "\"g\": {\"nodes\": {},\n>\"values\": {}}",
                "unknown field `values`",
            ),
            (
                ">\"b\": {\"at\": [0, 0]}",
                r#""b" has neither a kind nor nodes"#,
            ),
            (
                "\"b\": {\"kind\": \"k\",\n\"name\": \"c.y\",\n>\"inputs\": {\"x\": \"c.y\"}}",
                r#"there is no "c.y" beside "b""#,
            ),
            (
                "\"b\": {\"kind\": \"k\", \"inputs\": {\n>\"x\": \"b\"}}",
                r#""b" does not name a node and its output"#,
            ),
            (
                "\"a\": {\"kind\": \"k\"},\n\"g\": {\"nodes\": {\n>\"b\": {\"kind\": \"k\", \"inputs\": {\"x\": \"a.y\"}}}}",
                r#"there is no "a.y" beside "b""#,
            ),
            (
                "\"a\": {\"kind\": \"k\"},\n\"g\": {\"nodes\": {\n>\"a\": {\"kind\": \"k\"}}}",
                r#"a second node "a""#,
            ),
            (
                "\"b\": {\"kind\": \"k\",\n>\"brought\": \"c\"}",
                r#"there is no node "c""#,
            ),
            (
                "\"b\": {\"kind\": \"k\", \"at\": [0,\n>1e999]}",
                "number out of range",
            ),
            (
                "\"b\": {\"kind\": \"k\",\n>\"at\": [0, 1e99]}",
                "the place is too far away",
            ),
            (
                ">\"b\": [\"k\"]",
                "invalid type: sequence, expected an object",
            ),
            ("\"b\": {\n>\"kind\": \" \"}", "an empty name"),
            (
                "\"g\": {\"nodes\": {}, \"inputs\": {\n>\"\": null}}",
                r#""" does not name a port"#,
            ),
            (
                "\"b\": {\"kind\": \"k\"}, \"a\": {\"kind\": \"k\",\n\"inputs\": {\n>\"x\": \"b.\"}}",
                r#""b." does not name a node and its output"#,
            ),
        ] {
            let marked = format!("{{\n\"nodes\": {{\n{nodes}\n}} }}");
            let line = marked[..marked.find('>').unwrap()].lines().count() + 1;
            let said = Sheet::read(&marked.replace('>', ""), Form::Project).unwrap_err();
            assert_eq!(said, format!("{why} in line {line}"));
        }
        for (text, form, said) in [
            (
                "{\"nodes\": {},\n\"view\": [1, [2, 3]]}",
                Form::Project,
                "invalid type: sequence, expected an object in line 2",
            ),
            (
                "{\"nodes\": {\"a\": {\"kind\": \"k\",\n\"closed\": [\"x\",\n\">\"]}}}",
                Form::Project,
                "\">\" does not name a port in line 3",
            ),
            (
                "{\"nodes\": {\"g\": {\"nodes\": {},\n\"outputs\": {\">x\": null}}}}",
                Form::Project,
                "\">x\" does not name a port in line 2",
            ),
            (
                "{\"main\": \"a\", \"nodes\": {}}",
                Form::Project,
                "unknown field `main` in line 1",
            ),
            (
                "{\"nodes\": {\"a\": {\"kind\": \"k\"}},\n\"main\": \"a.x\"}",
                Form::Setup,
                "there is no node \"a.x\" in line 2",
            ),
            (
                "{\"nodes\": {},\n\"ticks\": 0}",
                Form::Project,
                "ticks must be from 1 to 1000000 in line 2",
            ),
            (
                "{\"nodes\": {}, \"view\": {\"center\": [0, 0],\n\"zoom\": 9}}",
                Form::Project,
                "the zoom must be from 0.25 to 4 in line 2",
            ),
            (
                "{\n\"nodes\": {",
                Form::Project,
                "the end is missing in line 2",
            ),
        ] {
            assert_eq!(Sheet::read(text, form).unwrap_err(), said);
        }
    }

    #[test]
    fn a_mistake_in_a_state_is_named_with_its_line() {
        for (nodes, state, line) in [
            ("{}", "{\"at\": [0, 0],\n\"inputs\": {\"x\": \"b.y\"}}", 4),
            ("{}", "{\"nodes\": {\n\"b\": {}}}", 4),
            ("{\"b\": {}}", "{\n\"inputs\": {\"x\": \"b.y\"}}", 2),
            ("{}", "{\"nodes\": {\n\"a\": {\"kind\": \"k\"}}}", 4),
            (
                "{\"a\": {\"kind\": \"k\"}}",
                "{\"inputs\": {\"x\": \"a.y\"}}",
                2,
            ),
            (
                "{\"b\": {\"kind\": \"k\"}}",
                "{\"nodes\": {\n\"b\": {\"kind\": \"k\"}}}",
                4,
            ),
            ("{\"~b\": {\"kind\": \"k\"}}", "{}", 2),
            (
                "{\"b\": {\"kind\": \"k\", \"inputs\": {\"x\": \"c.y\"}}}",
                "{}",
                2,
            ),
        ] {
            let text = format!("{{\"a\": {{\n\"nodes\": {nodes},\n\"own\": {state} }} }}");
            let said = States::read(&text).unwrap_err();
            assert!(said.ends_with(&format!("in line {line}")), "{said}");
        }
    }

    #[test]
    fn an_id_is_one_that_can_be_read_again() {
        for (kind, id) in [
            ("@gemma/motion#breath", "breath"),
            ("in", "node"),
            ("a.b", "a-b"),
            ("~lamp", "lamp"),
            ("~", "node"),
            (" ~ in ", "node"),
            (" . ", "-"),
        ] {
            assert_eq!(node_id(kind), id);
            let text = format!("{{\"nodes\": {{{id:?}: {{\"kind\": \"k\"}}}}}}");
            Sheet::read(&text, Form::Project).unwrap();
        }
    }

    #[test]
    fn order_matters_but_zero_has_no_sign() {
        let graph = |inputs: &str, zero: &str| -> Graph {
            let text = format!(
                r#"{{"nodes": {{"a": {{"kind": "k", "values": {{"x": {zero}}}}},
                "g": {{"inputs": {inputs}, "nodes": {{}}}}}}}}"#
            );
            Sheet::read(&text, Form::Project).unwrap().graph
        };
        let one = graph(r#"{"x": null, "y": null}"#, "0");
        assert!(one.same(&graph(r#"{"x": null, "y": null}"#, "0.0")));
        let negative = graph(r#"{"x": null, "y": null}"#, "-0.0");
        assert!(one.same(&negative));
        assert_eq!(
            serde_json::to_string(&negative.nodes[0].config).unwrap(),
            r#"{"x":0}"#
        );
        assert!(!one.same(&graph(r#"{"y": null, "x": null}"#, "0.0")));
    }
}
