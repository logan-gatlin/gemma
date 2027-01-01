use super::{Graph, GraphError, Node, Place};
use crate::{
    InputGroups, Interface, Interfaces, Ports, Role, Shape, Values, signatures::Side, words,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

pub type Slots = indexmap::IndexMap<String, Slot>;
pub type Clips = indexmap::IndexMap<String, String>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Slot {
    Single(Binding),
    Rack(Vec<Binding>),
}

impl Slot {
    pub fn items(&self) -> &[Binding] {
        match self {
            Self::Single(item) => std::slice::from_ref(item),
            Self::Rack(items) => items,
        }
    }

    pub fn items_mut(&mut self) -> &mut [Binding] {
        match self {
            Self::Single(item) => std::slice::from_mut(item),
            Self::Rack(items) => items,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub node: String,
    #[serde(default, skip_serializing_if = "Clips::is_empty")]
    pub inputs: Clips,
    #[serde(default, skip_serializing_if = "Clips::is_empty")]
    pub outputs: Clips,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Rack {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inputs: Option<Row>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outputs: Option<Row>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Row {
    pub ports: Ports,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub labels: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub words: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub roles: BTreeMap<String, Role>,
    #[serde(skip_serializing_if = "Values::is_empty")]
    pub locals: Values,
    #[serde(skip_serializing_if = "Values::is_empty")]
    pub written: Values,
    #[serde(skip_serializing_if = "InputGroups::is_empty")]
    pub groups: InputGroups,
}

impl Row {
    pub(super) fn from_child(child: &Interface, input: bool, map: &Clips) -> Self {
        let mut row = Self::default();
        let source = if input { &child.inputs } else { &child.outputs };
        for (key, name) in map {
            row.ports.insert(
                key.clone(),
                source.get(name).cloned().unwrap_or(Shape::Undefined),
            );
            row.labels
                .insert(key.clone(), child.label(input, name).to_owned());
            if let Some(help) = child.words(input, name) {
                row.words.insert(key.clone(), help.into());
            }
            if input {
                let role = child.role(name);
                if role != Role::Required {
                    row.roles.insert(key.clone(), role);
                }
                if let Some(local) = child.locals.get(name) {
                    row.locals.insert(key.clone(), local.clone());
                }
            } else if let Some(written) = child.written.get(name) {
                row.written.insert(key.clone(), written.clone());
            }
        }
        for (key, group) in if input {
            &child.groups
        } else {
            &child.output_groups
        } {
            let mut group = group.clone();
            group.members = map
                .iter()
                .filter(|(_, name)| group.members.contains(name))
                .map(|(key, _)| key.clone())
                .collect();
            if !group.members.is_empty() {
                group.min = group.min.min(group.members.len());
                row.groups.insert(key.clone(), group);
            }
        }
        row
    }
}

pub fn match_inputs(options: &[Vec<usize>], count: usize) -> Vec<Option<usize>> {
    match_ranked(options.len(), count, |source| {
        options[source].iter().copied().map(|port| (port, 0))
    })
}

fn match_ranked<I: Iterator<Item = (usize, i64)>>(
    sources: usize,
    count: usize,
    options: impl Fn(usize) -> I,
) -> Vec<Option<usize>> {
    let mut slots: Vec<Option<(usize, i64)>> = vec![None; count];
    for start in 0..sources {
        let mut cost = vec![i64::MAX; sources];
        cost[start] = 0;
        let mut previous = vec![None; sources];
        let mut queue = VecDeque::from([start]);
        let mut best = i64::MAX;
        let mut path = None;
        while let Some(source) = queue.pop_front() {
            for (port, price) in options(source) {
                let total = cost[source] + price;
                let link = Some((source, port, price));
                if let Some((other, paid)) = slots[port] {
                    if total - paid < cost[other] {
                        cost[other] = total - paid;
                        previous[other] = link;
                        queue.push_back(other);
                    }
                } else if total < best {
                    best = total;
                    path = link;
                }
            }
        }
        while let Some((source, port, price)) = path {
            slots[port] = Some((source, price));
            path = previous[source];
        }
    }
    slots
        .into_iter()
        .map(|item| item.map(|(source, _)| source))
        .collect()
}

impl Node {
    pub fn children(&self) -> impl Iterator<Item = &str> {
        self.slots
            .values()
            .flat_map(Slot::items)
            .map(|item| item.node.as_str())
    }
}

impl Graph {
    pub(super) fn check_slots(
        &self,
        places: &HashMap<String, Place<'_>>,
        homes: &HashMap<String, String>,
    ) -> Result<(), GraphError> {
        let mut owners = HashMap::new();
        for host in &self.nodes {
            for (field, slot) in &host.slots {
                let error = |why| GraphError::Slot {
                    host: host.id.clone(),
                    field: field.clone(),
                    why,
                };
                if field.trim().is_empty() {
                    return Err(error("needs a name".into()));
                }
                for binding in slot.items() {
                    let child = &binding.node;
                    if !matches!(places.get(child), Some(Place::Group(_) | Place::Node(_))) {
                        return Err(error(format!("refers to missing card {child:?}")));
                    }
                    if homes.get(&host.id) != homes.get(child) {
                        return Err(error(format!("cannot hold {child:?} on another canvas")));
                    }
                    if let Some(other) = owners.insert(child, &host.id) {
                        return Err(error(format!(
                            "cannot hold {child:?}, already in {other:?}"
                        )));
                    }
                    let mut next = &host.id;
                    while let Some(parent) = owners.get(next) {
                        if *parent == child {
                            return Err(error(format!("would put {child:?} inside itself")));
                        }
                        next = parent;
                    }
                }
            }
        }
        Ok(())
    }

    pub fn mounted(&self, child: &str) -> Option<(&str, &str, &Binding)> {
        self.nodes.iter().find_map(|node| {
            node.slots.iter().find_map(|(field, slot)| {
                let binding = slot.items().iter().find(|item| item.node == child)?;
                Some((node.id.as_str(), field.as_str(), binding))
            })
        })
    }

    pub fn clipped(&self, interfaces: &Interfaces, child: &str, port: &str, input: bool) -> bool {
        let Some((host, field, binding)) = self.mounted(child) else {
            return false;
        };
        interfaces.get(host).is_some_and(|spec| {
            spec.slot_clips(field, binding, input)
                .values()
                .any(|name| name == port)
        })
    }

    pub fn unmount(&mut self, child: &str) -> Option<Binding> {
        let (host, field, _) = self.mounted(child)?;
        let index = self.nodes.iter().position(|node| node.id == host)?;
        let field = field.to_owned();
        let slots = &mut self.nodes[index].slots;
        if let Slot::Rack(items) = slots.get_mut(&field)? {
            let binding = items.remove(items.iter().position(|item| item.node == child)?);
            if items.is_empty() {
                slots.shift_remove(&field);
                let host = &mut self.nodes[index];
                if let Some(row) = host.racks.remove(&field).and_then(|rack| rack.inputs) {
                    host.config.retain(|key, _| !row.ports.contains_key(key));
                }
            }
            return Some(binding);
        }
        let Slot::Single(binding) = slots.shift_remove(&field)? else {
            unreachable!()
        };
        Some(binding)
    }

    pub fn fit_slot(
        &self,
        interfaces: &Interfaces,
        host: &str,
        field: &str,
        binding: &Binding,
    ) -> Result<Binding, String> {
        let child = &binding.node;
        let Some(Place::Node(node)) = self.place(host) else {
            return Err(format!("Missing host {host}."));
        };
        if !matches!(self.place(child), Some(Place::Node(_) | Place::Group(_))) {
            return Err(format!("Missing card {child}."));
        }
        if self
            .groups
            .iter()
            .any(|group| group.members.iter().any(|id| id == host) != group.members.contains(child))
        {
            return Err(format!("{host} and {child} are on different canvases."));
        }
        if host == child || self.contents(child).contains(&host) {
            return Err(format!("{child} cannot contain itself."));
        }
        let spec = interfaces
            .get(host)
            .ok_or_else(|| format!("Missing ports for {host}."))?;
        let view = spec
            .slots
            .get(field)
            .ok_or_else(|| format!("Missing slot {field}."))?;
        if let Some(slot) = node.slots.get(field)
            && (matches!(slot, Slot::Rack(_)) != view.rack
                || !view.rack && slot.items().iter().any(|item| &item.node != child))
        {
            return Err(format!("The {field} slot is occupied."));
        }
        let inner = interfaces
            .get(child)
            .ok_or_else(|| format!("Missing ports for {child}."))?;
        let mut fitted = binding.clone();
        let dropping = !node
            .slots
            .get(field)
            .is_some_and(|slot| slot.items().iter().any(|item| item.node == binding.node));
        let decl = spec.signature.slots.get(field);
        for input in [true, false] {
            let (clips, side, map) = if input {
                (&view.offers, decl.map(|d| &d.inputs), &mut fitted.inputs)
            } else {
                (&view.wants, decl.map(|d| &d.outputs), &mut fitted.outputs)
            };
            let row = node.racks.get(field).and_then(|rack| {
                if input {
                    rack.inputs.as_ref()
                } else {
                    rack.outputs.as_ref()
                }
            });
            let clips = row.map_or(clips, |row| &row.ports);
            let ports = self.available(child, inner, input);
            if let Some(row @ Side::Row { .. }) = side
                && !spec.signature.slots.iter().any(|(name, slot)| {
                    (slot.inputs == *row || slot.outputs == *row)
                        && node
                            .slots
                            .get(name)
                            .is_some_and(|slot| !slot.items().is_empty())
                })
            {
                if map.is_empty() {
                    *map = ports.keys().map(|key| (key.clone(), key.clone())).collect();
                    continue;
                }
                let given = map
                    .iter()
                    .filter_map(|(key, port)| Some((key.clone(), ports.get(port)?.clone())))
                    .collect();
                *map = pair(input, &given, side, &ports, map, true)?;
            } else {
                *map = pair(input, clips, side, &ports, map, dropping)?;
            }
        }
        Ok(fitted)
    }

    pub fn mount(
        &mut self,
        interfaces: &Interfaces,
        host: &str,
        field: &str,
        index: usize,
        binding: Binding,
    ) -> Result<(), String> {
        let binding = self.fit_slot(interfaces, host, field, &binding)?;
        let i = self.nodes.iter().position(|node| node.id == host).unwrap();
        let rack = interfaces[host].slots[field].rack;
        let len = self.nodes[i].slots.get(field).map_or(0, |slot| {
            slot.items()
                .iter()
                .filter(|item| item.node != binding.node)
                .count()
        });
        if index > len {
            return Err(format!("No position {index} in {field}."));
        }
        let saved = (!self.nodes[i].racks.contains_key(field)).then(|| {
            let decl = interfaces[host].signature.slots.get(field)?;
            if !decl.rack {
                return None;
            }
            let first = self.nodes[i]
                .slots
                .get(field)
                .and_then(|slot| slot.items().first())
                .unwrap_or(&binding);
            let inner = interfaces.get(&first.node)?;
            let inputs = matches!(decl.inputs, Side::Row { .. })
                .then(|| Row::from_child(inner, true, &first.inputs));
            let outputs = matches!(decl.outputs, Side::Row { .. })
                .then(|| Row::from_child(inner, false, &first.outputs));
            (inputs.is_some() || outputs.is_some()).then_some(Rack { inputs, outputs })
        });
        if let Some(Slot::Rack(items)) = self.nodes[i].slots.get_mut(field)
            && let Some(at) = items.iter().position(|item| item.node == binding.node)
        {
            items.remove(at);
        } else {
            self.unmount(&binding.node);
        }
        if let Some(saved) = saved.flatten() {
            self.nodes[i].racks.insert(field.into(), saved);
        }
        let slots = &mut self.nodes[i].slots;
        if rack {
            let slot = slots
                .entry(field.to_owned())
                .or_insert_with(|| Slot::Rack(Vec::new()));
            let Slot::Rack(items) = slot else {
                unreachable!()
            };
            items.insert(index, binding);
        } else {
            slots.insert(field.to_owned(), Slot::Single(binding));
        }
        Ok(())
    }

    pub(super) fn available(&self, child: &str, inner: &Interface, input: bool) -> Ports {
        let ports = if input { &inner.inputs } else { &inner.outputs };
        ports
            .iter()
            .filter(|(name, _)| {
                !inner.covers(input, name)
                    && !(input
                        && self
                            .connections
                            .iter()
                            .any(|wire| wire.to.node == child && wire.to.port == **name))
            })
            .map(|(key, shape)| (key.clone(), shape.clone()))
            .collect()
    }
}

impl Interface {
    pub fn slot_clips(&self, field: &str, binding: &Binding, input: bool) -> Clips {
        let mut clips = if input {
            binding.inputs.clone()
        } else {
            binding.outputs.clone()
        };
        let decl = self
            .signature
            .slots
            .get(field)
            .map(|slot| if input { &slot.inputs } else { &slot.outputs });
        let Some(view) = self.slots.get(field) else {
            return clips;
        };
        let keys = if input { &view.offers } else { &view.wants };
        for key in keys
            .keys()
            .filter(|key| decl.is_none_or(|side| implicit(side, key)))
        {
            clips.entry(key.clone()).or_insert_with(|| key.clone());
        }
        clips
    }
}

fn optional(side: Option<&Side>, key: &str) -> bool {
    matches!(side, Some(Side::Ports { ports }) if ports.get(key).is_some_and(|decl| decl.optional))
}

fn implicit(side: &Side, key: &str) -> bool {
    matches!(side, Side::Ports { .. }) && !optional(Some(side), key)
}

pub(super) fn pair(
    input: bool,
    clips: &Ports,
    side: Option<&Side>,
    ports: &Ports,
    fixed: &Clips,
    dropping: bool,
) -> Result<Clips, String> {
    let label = if input { "input" } else { "output" };
    if let Some(key) = fixed.keys().find(|key| !clips.contains_key(*key)) {
        return Err(format!("The {label} clip “{key}” no longer exists."));
    }
    let mut options = Vec::new();
    let mut required = Vec::new();
    let mut reserved = HashSet::new();
    let mut chosen = Clips::new();
    let directions = |clip: &Shape, port: &Shape| {
        if input {
            port.takes(clip)
        } else {
            clip.takes(port)
        }
    };
    for (key, clip) in clips {
        let explicit = fixed
            .get(key)
            .or_else(|| (!dropping && side.is_none_or(|side| implicit(side, key))).then_some(key));
        if !dropping && explicit.is_none() && !optional(side, key) {
            return Err(format!("Missing {label} clip “{key}”."));
        }
        if let Some(name) = explicit {
            let Some(port) = ports.get(name) else {
                return Err(format!(
                    "Clip “{key}” needs the {label} “{name}” ({}), which is missing or occupied.",
                    words::kind(clip)
                ));
            };
            if !directions(clip, port) {
                return Err(format!(
                    "Clip “{key}” ({}) cannot connect to {label} “{name}” ({}).",
                    words::kind(clip),
                    words::kind(port)
                ));
            }
            if !reserved.insert(name) {
                return Err(format!("Two clips cannot use the same {label} “{name}”."));
            }
            chosen.insert(key.clone(), name.clone());
        } else if !optional(side, key) {
            required.push((key, clip));
        }
    }
    let unit = required.len() as i64 + 1;
    for &(key, clip) in &required {
        let order: Vec<_> = ports
            .iter()
            .enumerate()
            .filter_map(|(i, (name, port))| {
                if reserved.contains(name) || !directions(clip, port) {
                    return None;
                }
                let conversion = if input {
                    !port.accepts(clip)
                } else {
                    !clip.accepts(port)
                };
                let price = (i64::from(name != key) * unit + i64::from(conversion)) * unit
                    + i64::from(port != clip);
                Some((i, price))
            })
            .collect();
        options.push(order);
    }
    let assignment = match_ranked(required.len(), ports.len(), |source| {
        options[source].iter().copied()
    });
    for (i, source) in assignment.into_iter().enumerate() {
        if let Some(source) = source {
            let name = ports.get_index(i).unwrap().0;
            reserved.insert(name);
            chosen.insert(required[source].0.clone(), name.clone());
        }
    }
    let mut result = Clips::new();
    for (key, clip) in clips {
        if let Some(name) = chosen.get(key) {
            if name != key || side.is_some_and(|side| !implicit(side, key)) {
                result.insert(key.clone(), name.clone());
            }
        } else if !optional(side, key) {
            return Err(format!(
                "No free {label} for clip “{key}” ({}).",
                words::kind(clip)
            ));
        } else if dropping
            && !reserved.contains(key)
            && ports.get(key).is_some_and(|port| directions(clip, port))
        {
            result.insert(key.clone(), key.clone());
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Form, Sheet};
    use serde_json::{Value, json};

    #[test]
    fn matching_preserves_names_and_exact_types_across_the_row() {
        let clips = Ports::from([("a".into(), Shape::Number), ("b".into(), Shape::Number)]);
        let ports = Ports::from([("b".into(), Shape::Number), ("c".into(), Shape::Number)]);
        let fit = pair(true, &clips, None, &ports, &Clips::new(), true).unwrap();
        assert_eq!(fit, Clips::from([("a".into(), "c".into())]));
        let clips = Ports::from([("a".into(), Shape::String), ("b".into(), Shape::Number)]);
        let ports = Ports::from([("c".into(), Shape::Number), ("d".into(), Shape::Any)]);
        let fit = pair(true, &clips, None, &ports, &Clips::new(), true).unwrap();
        assert_eq!(fit["b"], "c");
    }

    #[test]
    fn saved_bindings_stay_on_one_canvas_and_have_one_owner() {
        let fixture: Value =
            serde_json::from_str(include_str!("../../tests/fixtures/slots.json")).unwrap();
        let mut page = fixture["sheet"].clone();
        let read = |page: &Value| Sheet::read(&page.to_string(), Form::Project);
        let mut sheet = read(&page).unwrap();
        assert_eq!(
            read(&serde_json::from_str(&sheet.text()).unwrap()).unwrap(),
            sheet
        );
        let mut views: Interfaces = serde_json::from_value(fixture["interfaces"].clone()).unwrap();
        views.insert("soft".into(), views["effects"].clone());
        let item = sheet.graph.mounted("soft").unwrap().2.clone();
        let old = sheet.graph.clone();
        assert!(
            sheet
                .graph
                .mount(&views, "effects", "steps", 2, item.clone())
                .is_err()
        );
        assert_eq!(sheet.graph, old);
        sheet
            .graph
            .mount(&views, "effects", "steps", 1, item)
            .unwrap();
        assert_eq!(sheet.graph.contents("effects"), ["softer", "soft"]);
        page["nodes"]["empty"]["slots"]["step"] = json!({"node": "blur"});
        assert!(read(&page).unwrap_err().contains("already"));
        page["nodes"]["empty"]["slots"]["step"]["node"] = json!("empty");
        assert!(read(&page).unwrap_err().contains("itself"));
        page["nodes"]["empty"]["slots"]["step"]["node"] = json!("other");
        assert!(read(&page).unwrap_err().contains("missing"));
        page["nodes"]["group"] = json!({"nodes":{"other":{"kind":"test"}}});
        assert!(read(&page).unwrap_err().contains("another canvas"));
    }
}
