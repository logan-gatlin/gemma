use std::collections::{HashMap, HashSet};

use gemma::{Connection, Endpoint, Graph, Interface, Interfaces, LEAVING, NodeGroup, Role, Routes};
use indexmap::IndexMap;

use super::{Document, GROUP_GONE, NODE_GONE, Refusal, fresh_id};
use crate::editor::{Socket, ports::NEW_PORT};

pub const LONGEST_NAME: usize = 60;
pub const TOO_FEW: &str = "Select at least two nodes to group.";

pub(in crate::editor) fn free_name(wish: &str, taken: &[impl AsRef<str>]) -> String {
    let free = |name: &String| taken.iter().all(|taken| taken.as_ref() != name);
    let end = wish.rsplit_once(' ');
    let base = end.filter(|(_, end)| end.parse::<u32>().is_ok());
    let base = base.map_or(wish, |(base, _)| base);
    let numbered = (2..).map(|n| {
        let end = format!(" {n}");
        let base: String = base.chars().take(LONGEST_NAME - end.len()).collect();
        base.trim_end().to_owned() + &end
    });
    let mut names = std::iter::once(wish.to_owned()).chain(numbered);
    names.find(free).expect("endless names")
}

pub fn tidy(name: &str) -> String {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    name.chars().take(LONGEST_NAME).collect()
}

fn port_name(name: &str) -> String {
    tidy(name.trim_start_matches(|c: char| c == LEAVING || c.is_whitespace()))
}

#[derive(Default)]
struct Names(Vec<String>);

impl Names {
    fn add(&mut self, wish: &str) -> String {
        let name = port_name(wish);
        let name = if name.is_empty() { "Port" } else { &name };
        let name = free_name(name, &self.0);
        self.0.push(name.clone());
        name
    }
}

pub(super) fn port(node: &str, name: &str) -> Endpoint {
    Endpoint {
        node: node.to_owned(),
        port: name.to_owned(),
    }
}

fn is_row(spec: &Interface, input: &str) -> bool {
    let owner = spec.owner(true, input);
    owner.is_some_and(|key| spec.groups.contains_key(key))
}

pub(super) fn new_port(
    graph: &mut Graph,
    end: &str,
    wish: Option<&str>,
) -> Result<Endpoint, String> {
    let (group, inlet) = end_of(graph, end).ok_or(GROUP_GONE)?;
    let (names, usual) = if inlet {
        (&mut group.inputs, "Input")
    } else {
        (&mut group.outputs, "Output")
    };
    let mut taken = Names(std::mem::take(names));
    let name = taken.add(wish.unwrap_or(usual));
    *names = taken.0;
    Ok(port(end, &name))
}

fn end_of<'a>(graph: &'a mut Graph, end: &str) -> Option<(&'a mut NodeGroup, bool)> {
    graph.groups.iter_mut().find_map(|group| {
        let inlet = group.inlet() == end;
        (inlet || group.outlet() == end).then_some((group, inlet))
    })
}

pub const SHARED: &str = "Keep just one variant before ungrouping.";

pub fn dissolve(graph: &mut Graph, id: &str) -> Result<(), String> {
    let index = graph.groups.iter().position(|group| group.id == id);
    let index = index.ok_or(GROUP_GONE)?;
    if graph.groups[index].variants.is_some() {
        return Err(SHARED.into());
    }
    let group = graph.groups.remove(index);
    let (inlet, outlet) = (group.inlet(), group.outlet());
    for other in &mut graph.groups {
        if let Some(at) = other.members.iter().position(|member| member == id) {
            other.members.splice(at..=at, group.members.iter().cloned());
        }
    }

    let wires = graph.connections.iter();
    let feeds: HashMap<_, _> = wires
        .filter(|wire| wire.to.node == id || wire.to.node == outlet)
        .map(|wire| (wire.to.clone(), (wire.from.clone(), wire.late)))
        .collect();
    graph.connections.retain_mut(|wire| {
        if feeds.contains_key(&wire.to) {
            return false;
        }
        for _ in 0..=feeds.len() {
            let end = match &wire.from.node {
                node if *node == inlet => id,
                node if *node == id => &outlet,
                _ => return true,
            };
            match feeds.get(&port(end, &wire.from.port)) {
                Some((from, late)) => {
                    wire.from = from.clone();
                    wire.late |= late;
                }
                None => return false,
            }
        }
        false
    });
    Ok(())
}

impl Document {
    pub fn routes(&self) -> Routes {
        self.graph.routes().expect("the graph runs")
    }

    pub fn interfaces(&self, routes: &Routes) -> Interfaces {
        self.graph.interfaces(routes, self.live.interfaces())
    }

    pub(in crate::editor) fn offer_ports(&mut self, specs: &mut Interfaces, id: &str) {
        if let Some(spec) = specs.get_mut(id)
            && let Some(ports) = self.live.face_ports::<crate::editor::widget::FacePorts>(id)
        {
            ports.offer(std::sync::Arc::make_mut(spec));
        }
    }

    pub fn group(
        &mut self,
        ids: &[String],
        plugs: &[Socket],
        paper: u8,
    ) -> Result<String, Refusal> {
        let routes = self.routes();
        let mut specs = self.interfaces(&routes);
        let mut together = ids.to_vec();
        for id in ids {
            for child in self.graph.contents(id) {
                if routes.home(child) == routes.home(id) && !together.iter().any(|id| id == child) {
                    together.push(child.to_owned());
                }
            }
        }
        let ids = together.as_slice();
        let inside: HashSet<_> = ids.iter().map(String::as_str).collect();
        if inside.len() < 2 {
            return Err(TOO_FEW.into());
        }
        let home = routes.home(&ids[0]);
        for id in ids {
            if self.graph.group(id).is_none() && !self.live.interfaces().contains_key(id) {
                return Err(NODE_GONE.into());
            }
            self.offer_ports(&mut specs, id);
            if routes.home(id) != home {
                return Err("Only nodes on the same canvas can form a group.".into());
            }
        }

        let names: Vec<_> = self.graph.groups.iter().map(|group| &group.name).collect();
        let mut next = self.next_id;
        let mut group = NodeGroup {
            paper,
            independent: false,
            identity: None,
            origin: None,
            variants: None,
            id: fresh_id(&self.graph, "group", &mut next),
            name: free_name("Group", &names),
            members: ids.to_vec(),
            inputs: vec![],
            outputs: vec![],
        };
        let (inlet, outlet) = (group.inlet(), group.outlet());
        let mut arriving = HashMap::new();
        let mut leaving = HashMap::<_, Vec<_>>::new();
        for wire in &self.graph.connections {
            arriving.insert(&wire.to, &wire.from);
            leaving.entry(&wire.from).or_default().push(&wire.to);
        }

        let (mut inputs, mut outputs) = (Names::default(), Names::default());
        let mut sources = IndexMap::<Endpoint, String>::new();
        let mut results = IndexMap::<Endpoint, String>::new();
        let mut open = Vec::new();
        for id in ids {
            let spec = &specs[id];
            for input in spec.inputs.keys() {
                let to = port(id, input);
                let Some(&from) = arriving.get(&to) else {
                    if spec.role(input) == Role::Required
                        && !spec.covers(true, input)
                        && !self.graph.clipped(&specs, id, input, true)
                        && !Socket::closed(plugs, id, input, true)
                        && (spec.owner(true, input).is_none() || is_row(spec, input))
                    {
                        open.push((inputs.add(&spec.name(true, input)), to));
                    }
                    continue;
                };
                if !inside.contains(from.node.as_str()) && !sources.contains_key(from) {
                    let name = if is_row(spec, input) {
                        specs[&from.node].name(false, &from.port)
                    } else {
                        spec.name(true, input)
                    };
                    sources.insert(from.clone(), inputs.add(&name));
                }
            }
            let ends = |output: &String| leaving.get(&port(id, output));
            let last = spec.outputs.keys().all(|output| {
                ends(output).is_none() && !self.graph.clipped(&specs, id, output, false)
            });
            for output in spec.outputs.keys() {
                let leaves = match ends(output) {
                    Some(ends) => ends.iter().any(|to| !inside.contains(to.node.as_str())),
                    None => {
                        last && spec.owner(false, output).is_none()
                            && !spec.covers(false, output)
                            && !Socket::closed(plugs, id, output, false)
                    }
                };
                if leaves {
                    let name = outputs.add(&spec.name(false, output));
                    results.insert(port(id, output), name);
                }
            }
        }

        let mut graph = self.graph.clone();
        for Connection { from, to, .. } in &mut graph.connections {
            match [&*from, &*to].map(|end| inside.contains(end.node.as_str())) {
                [false, true] => *from = port(&inlet, &sources[&*from]),
                [true, false] => *from = port(&group.id, &results[&*from]),
                _ => {}
            }
        }
        let mut connect = |from, to| graph.connections.push(Connection::new(from, to));
        for (from, name) in sources {
            connect(from, port(&group.id, &name));
        }
        for (from, name) in results {
            connect(from, port(&outlet, &name));
        }
        for (name, to) in open {
            connect(port(&inlet, &name), to);
        }
        if let Some(home) = home {
            let home = graph.groups.iter_mut().find(|group| group.id == home);
            let members = &mut home.expect("a known canvas").members;
            members.retain(|id| !inside.contains(id.as_str()));
            members.push(group.id.clone());
        }
        let id = group.id.clone();
        (group.inputs, group.outputs) = (inputs.0, outputs.0);
        graph.groups.push(group);
        self.commit(graph)?;
        self.next_id = next;
        Ok(id)
    }

    pub fn move_card(&mut self, card: &str, group: &str, into: bool) -> Result<(), Refusal> {
        let mut graph = self.graph.clone();
        let routes = self.routes();
        let boundary = graph.group(group).ok_or(GROUP_GONE)?;
        let (inlet, outlet) = (boundary.inlet(), boundary.outlet());
        let shared = boundary.variants.is_some();
        let outside = routes.home(group);
        let (before, after) = if into {
            (outside, Some(group))
        } else {
            (Some(group), outside)
        };
        if card == group || routes.home(card) != before || graph.place(card).is_none() {
            return Err("The card and the group are no longer beside each other.".into());
        }
        graph.unmount(card);
        let mut together = vec![card];
        together.extend(
            self.graph
                .contents(card)
                .into_iter()
                .filter(|child| routes.home(child) == before),
        );
        for canvas in &mut graph.groups {
            if Some(canvas.id.as_str()) == before {
                canvas.members.retain(|id| !together.contains(&id.as_str()));
            }
            if Some(canvas.id.as_str()) == after {
                canvas
                    .members
                    .extend(together.iter().map(|id| (*id).to_owned()));
            }
        }
        let (near_in, near_out, far_in, far_out) = if into {
            (group, group, &*inlet, &*outlet)
        } else {
            (&*outlet, &*inlet, group, group)
        };
        let mut incoming = HashMap::new();
        let mut outgoing = HashMap::new();
        let mut bypassed = HashSet::new();
        let mut linked = HashMap::new();
        let wires = std::mem::take(&mut graph.connections);
        for wire in &wires {
            if wire.to.node == far_out {
                incoming.insert(port(near_out, &wire.to.port), wire);
                if !wire.late {
                    linked.insert(wire.from.clone(), port(near_out, &wire.to.port));
                }
            }
            if wire.to.node == near_in {
                if together.contains(&wire.from.node.as_str()) {
                    if shared {
                        return Err(
                            "This move would disconnect a port shared by all variants.".into()
                        );
                    }
                    outgoing.insert(port(far_in, &wire.to.port), wire);
                } else if !wire.late {
                    linked.insert(wire.from.clone(), port(far_in, &wire.to.port));
                }
            }
        }
        let specs = self.interfaces(&routes);
        let mut next = vec![];
        for mut wire in wires.iter().cloned() {
            let takes = together.contains(&wire.to.node.as_str());
            let gives = together.contains(&wire.from.node.as_str());
            if let Some(feed) = outgoing.get(&wire.from) {
                wire.from = feed.from.clone();
                wire.late |= feed.late;
            } else if gives && wire.to.node == near_in {
                continue;
            } else if takes && wire.from.node == near_out {
                bypassed.insert(wire.from.clone());
                let Some(feed) = incoming.get(&wire.from) else {
                    continue;
                };
                wire.from = feed.from.clone();
                wire.late |= feed.late;
            } else if takes != gives {
                let from = wire.from.clone();
                let input = into == takes;
                let (end, source, sink) = if input {
                    (&*inlet, &*inlet, group)
                } else {
                    (&*outlet, group, &*outlet)
                };
                if let Some(existing) = linked.get(&from) {
                    wire.from = existing.clone();
                } else {
                    let name = specs
                        .get(&from.node)
                        .map(|spec| spec.name(false, &from.port));
                    let new = new_port(&mut graph, end, name.as_deref())?;
                    next.push(Connection::new(from.clone(), port(sink, &new.port)));
                    wire.from = port(source, &new.port);
                    linked.insert(from, wire.from.clone());
                }
            }
            next.push(wire);
        }
        for wire in &next {
            bypassed.remove(&wire.from);
        }
        if !shared {
            next.retain(|wire| {
                wire.to.node != far_out || !bypassed.contains(&port(near_out, &wire.to.port))
            });
        }
        let (group, _) = end_of(&mut graph, &inlet).ok_or(GROUP_GONE)?;
        let (to, from) = if into {
            (&mut group.inputs, &mut group.outputs)
        } else {
            (&mut group.outputs, &mut group.inputs)
        };
        if group.variants.is_none() {
            to.retain(|key| !outgoing.contains_key(&port(far_in, key)));
            from.retain(|key| !bypassed.contains(&port(near_out, key)));
        }
        graph.connections = next.into();
        self.commit(graph)
    }

    pub fn repaper(&mut self, id: &str, paper: u8) -> Result<(), Refusal> {
        let mut graph = self.graph.clone();
        let group = graph
            .groups
            .iter_mut()
            .find(|g| g.id == id)
            .ok_or(GROUP_GONE)?;
        group.paper = paper;
        self.commit(graph)
    }

    pub fn independent(&mut self, id: &str) -> Result<(), Refusal> {
        let mut graph = self.graph.clone();
        let group = graph
            .groups
            .iter_mut()
            .find(|group| group.id == id)
            .ok_or(GROUP_GONE)?;
        group.independent = !group.independent;
        group.identity = group.independent.then(crate::peers::group_identity);
        self.commit(graph)
    }

    pub fn ungroup(&mut self, id: &str) -> Result<(), Refusal> {
        let mut graph = self.graph.clone();
        dissolve(&mut graph, id)?;
        self.commit(graph)
    }

    pub fn rename(&mut self, id: &str, name: &str) -> Result<(), Refusal> {
        let mut graph = self.graph.clone();
        let name = tidy(name);
        if let Some(node) = graph.nodes.iter_mut().find(|node| node.id == id) {
            node.name = Some(name).filter(|name| !name.is_empty());
            return self.commit(graph);
        }
        let group = graph.groups.iter_mut().find(|group| group.id == id);
        if name.is_empty() {
            return Err("A group needs a name.".into());
        }
        group.ok_or(GROUP_GONE)?.name = name;
        self.commit(graph)
    }

    pub fn add_port(&mut self, end: &str) -> Result<Endpoint, Refusal> {
        let mut graph = self.graph.clone();
        let port = new_port(&mut graph, end, None)?;
        self.commit(graph)?;
        Ok(port)
    }

    pub(super) fn input_name(&mut self, graph: &Graph, to: &Endpoint) -> Option<String> {
        let mut nodes = graph.nodes.iter();
        let node = nodes.find(|node| node.id == to.node)?;
        let wires = graph.connections.iter().filter(|c| c.to.node == to.node);
        let ends = wires.map(|c| &c.to).chain([to]);
        let cables = ends.map(|end| (&*end.port, None)).collect();
        let spec = self.live.preview_node(node, cables).ok()?;
        Some(spec.name(true, &to.port))
    }

    pub(super) fn make_ports(
        &mut self,
        graph: &mut Graph,
        from: &mut Endpoint,
        to: &mut Endpoint,
    ) -> Result<(), String> {
        if from.port == NEW_PORT {
            let wish = match &*to.port {
                NEW_PORT => None,
                port => self.input_name(graph, to).or_else(|| Some(port.to_owned())),
            };
            *from = new_port(graph, &from.node, wish.as_deref())?;
        }
        if to.port == NEW_PORT {
            let spec = self.live.interfaces().get(&from.node);
            let wish = spec.map_or(from.port.clone(), |spec| spec.name(false, &from.port));
            *to = new_port(graph, &to.node, Some(&wish))?;
        }
        Ok(())
    }

    pub fn rename_port(&mut self, old: &Endpoint, name: &str) -> Result<(), Refusal> {
        let mut graph = self.graph.clone();
        Self::rename_in(&mut graph, old, name)?;
        self.commit(graph)
    }

    pub(in crate::editor) fn rename_in(
        graph: &mut Graph,
        old: &Endpoint,
        name: &str,
    ) -> Result<(), Refusal> {
        let (group, inlet) = end_of(graph, &old.node).ok_or(GROUP_GONE)?;
        let id = group.id.clone();
        let names = if inlet {
            &mut group.inputs
        } else {
            &mut group.outputs
        };
        let at = names.iter().position(|name| *name == old.port);
        let at = at.ok_or("That port is gone.")?;
        let name = port_name(name);
        if name.is_empty() {
            return Err("A port needs a name.".into());
        }
        if name == old.port {
            return Ok(());
        }
        if names.contains(&name) {
            return Err(format!("There is a port {name} already.").into());
        }
        names[at].clone_from(&name);
        if let Some(variants) = &mut group.variants {
            std::sync::Arc::make_mut(variants).port(inlet, &old.port, Some(&name));
        }
        for Connection { from, to, .. } in &mut graph.connections {
            let (start, end) = if inlet {
                (&old.node, &id)
            } else {
                (&id, &old.node)
            };
            for (side, node) in [(from, start), (to, end)] {
                if side.node == *node && side.port == old.port {
                    side.port.clone_from(&name);
                }
            }
        }
        Ok(())
    }

    pub fn remove_port(&mut self, port: &Endpoint) -> Result<(), Refusal> {
        let mut graph = self.graph.clone();
        let (group, inlet) = end_of(&mut graph, &port.node).ok_or(GROUP_GONE)?;
        let id = group.id.clone();
        let names = if inlet {
            &mut group.inputs
        } else {
            &mut group.outputs
        };
        names.retain(|name| *name != port.port);
        if let Some(variants) = &mut group.variants {
            std::sync::Arc::make_mut(variants).port(inlet, &port.port, None);
        }
        let (start, end) = if inlet {
            (&port.node, &id)
        } else {
            (&id, &port.node)
        };
        let at = |side: &Endpoint, node: &String| side.node == *node && side.port == port.port;
        graph
            .connections
            .retain(|wire| !at(&wire.from, start) && !at(&wire.to, end));
        self.commit(graph)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::{
        WireSource,
        document::{Insertion, excerpt},
    };
    use crate::fixture::Fixture;
    use serde_json::{Value, json};

    fn wires(doc: &Document) -> Vec<String> {
        let wires = doc.graph.connections.iter();
        let mut wires: Vec<_> = wires
            .map(|wire| format!("{} > {}", wire.from, wire.to))
            .collect();
        wires.sort_unstable();
        wires
    }

    #[test]
    fn a_numbered_name_is_never_too_long() {
        let long = "a".repeat(LONGEST_NAME);
        let next = free_name(&long, &[&long]);
        assert_eq!(next, format!("{} 2", "a".repeat(LONGEST_NAME - 2)));
        assert_eq!(tidy(&next), next);
        assert_eq!(free_name(&next, &[&long, &next]), next.replace('2', "3"));
    }

    fn group_of<const N: usize>(doc: &mut Document, ids: [&str; N]) -> String {
        doc.group(&ids.map(str::to_owned), &[], 0).unwrap()
    }

    fn group_left_with(doc: &mut Document, id: &str) -> String {
        let other = doc.add("number").unwrap();
        let group = group_of(doc, [id, &other]);
        doc.delete(&[other].into()).unwrap();
        doc.remove_port(&port(&format!("{group}/out"), "Value"))
            .unwrap();
        assert_eq!(members(doc, &group), [id]);
        group
    }

    fn members<'a>(doc: &'a Document, id: &str) -> Vec<&'a str> {
        let members = &doc.graph.group(id).unwrap().members;
        members.iter().map(String::as_str).collect()
    }

    fn result(doc: &mut Document, id: &str, port: &str) -> Value {
        doc.live.refresh(&[id.to_owned()]).unwrap();
        doc.live.results()[id][port].clone()
    }

    fn set(doc: &mut Document, id: &str, key: &str, value: Value) {
        doc.set(id, gemma::Values::from([(key.to_owned(), value)]))
            .unwrap();
    }

    #[tokio::test]
    async fn moving_a_card_keeps_an_immediate_feed_beside_a_delayed_one() {
        let mut doc = Document::demo().await.unwrap();
        let hold = doc.add("hold").unwrap();
        let group = group_of(&mut doc, ["mix-3", "color-2"]);
        let source = port("color-1", "color");
        let sink = port(&hold, "value");
        doc.connect(source.clone(), sink.clone()).unwrap();
        doc.graph
            .connections
            .iter_mut()
            .find(|wire| wire.to.node == group && wire.from == source)
            .unwrap()
            .late = true;
        let check = |doc: &Document| {
            let routes = doc.routes();
            let wire = doc
                .graph
                .connections
                .iter()
                .find(|wire| wire.to == sink)
                .unwrap();
            assert_eq!(routes.source(&wire.from), Some(&source));
            assert!(!routes.late(&wire.from, &sink));
            assert!(
                doc.graph
                    .connections
                    .iter()
                    .any(|wire| wire.to.node == "mix-3" && routes.late(&wire.from, &wire.to))
            );
        };
        check(&doc);
        doc.move_card(&hold, &group, true).unwrap();
        check(&doc);
        doc.move_card(&hold, &group, false).unwrap();
        check(&doc);
    }

    #[tokio::test]
    async fn a_new_group_takes_two_different_cards() {
        let mut doc = Document::demo().await.unwrap();
        let group = group_of(&mut doc, ["color-1", "color-2"]);
        let before = doc.graph.clone();
        for few in [vec![], vec!["mix-3"], vec!["mix-3"; 2], vec![&group]] {
            let ids: Vec<_> = few.iter().map(|id| (*id).to_owned()).collect();
            assert_eq!(doc.group(&ids, &[], 0), Err(TOO_FEW.into()), "{few:?}");
            assert_eq!(doc.graph, before);
        }
        let outer = group_of(&mut doc, [&group, "mix-3"]);
        assert_eq!(members(&doc, &outer), [group.as_str(), "mix-3"]);
    }

    #[tokio::test]
    async fn a_group_gets_a_port_for_each_source_and_result() {
        let mut doc = Document::demo().await.unwrap();
        let reader = doc.add("mix").unwrap();
        doc.connect(port("mix-3", "mixed"), port(&reader, "color"))
            .unwrap();
        doc.connect(port("color-1", "color"), port("mix-3", "color"))
            .unwrap();
        let hold = doc.add("hold").unwrap();
        doc.connect(port("color-1", "color"), port(&hold, "value"))
            .unwrap();
        let before = (doc.graph.clone(), result(&mut doc, &reader, "mixed"));

        assert_ne!(before.1, Value::Null);

        let id = group_of(&mut doc, ["mix-3", &hold]);
        let group = doc.graph.group(&id).unwrap();
        assert_eq!(group.name, "Group");
        assert_eq!(group.inputs, ["Color", "Color 2"]);
        assert_eq!(group.outputs, ["Mixed", "Value"]);
        assert_eq!(
            wires(&doc),
            [
                "color-1.color > group-6.Color",
                "color-2.color > group-6.Color 2",
                "group-6.Mixed > mix-4.color0",
                "group-6/in.Color 2 > mix-3.color1",
                "group-6/in.Color > hold-5.value",
                "group-6/in.Color > mix-3.color0",
                "group-6/in.Color > mix-3.color2",
                "hold-5.value > group-6/out.Value",
                "mix-3.mixed > group-6/out.Mixed",
            ]
        );
        assert_eq!(result(&mut doc, &reader, "mixed"), before.1);

        doc.ungroup(&id).unwrap();
        let mut expected = Document::demo().await.unwrap();
        expected.graph = before.0;
        assert_eq!(wires(&doc), wires(&expected));
        assert_eq!(doc.graph.nodes, expected.graph.nodes);
        assert!(doc.graph.groups.is_empty());
        assert_eq!(result(&mut doc, &reader, "mixed"), before.1);
    }

    #[tokio::test]
    async fn what_nobody_uses_yet_is_a_port_too() {
        let mut doc = Document::demo().await.unwrap();
        let color = result(&mut doc, "mix-3", "mixed");
        let whole = group_of(&mut doc, ["color-1", "color-2", "mix-3"]);
        assert_eq!(
            wires(&doc).last().unwrap(),
            "mix-3.mixed > group-4/out.Mixed"
        );
        let group = doc.graph.group(&whole).unwrap();
        assert!(group.inputs.is_empty() && group.outputs == ["Mixed"]);

        let compare = doc.add("compare").unwrap();
        let switch = doc.add("switch").unwrap();
        let (one, two) = (doc.add("number").unwrap(), doc.add("number").unwrap());
        doc.connect(port(&one, "value"), port(&compare, "b"))
            .unwrap();
        doc.connect(port(&two, "value"), port(&switch, "case1"))
            .unwrap();
        let id = group_of(&mut doc, [&compare, &switch]);
        let group = doc.graph.group(&id).unwrap();
        assert_eq!(group.name, "Group 2");
        assert_eq!(group.inputs, ["A", "B", "Value"]);
        assert_eq!(group.outputs, ["Result", "Selected"]);
        doc.connect(port(&two, "value"), port(&id, "A")).unwrap();
        set(&mut doc, &two, "value", json!(3));
        assert_eq!(result(&mut doc, &compare, "result"), json!(true));
        doc.connect(port(&whole, "Mixed"), port(&id, "Value"))
            .unwrap();
        assert_eq!(result(&mut doc, &switch, "selected"), color);

        let (open, sink) = (doc.add("math").unwrap(), doc.add("alarm").unwrap());
        let open = group_of(&mut doc, [&open, &one]);
        let wire = WireSource::Output(port(&open, "Result"));
        assert_eq!(doc.plug(&wire, &sink, &[]).unwrap().to.port, "duration");
    }

    #[tokio::test]
    async fn what_a_slot_uses_is_no_port_of_the_group() {
        let mut doc = Document::demo().await.unwrap();
        let source = "export default class {
            static test = 'in x:number; out y:number';
            execute({ x }) { return { y: x }; }
        }";
        let mut signature = crate::fixture::signature(source).unwrap();
        signature.slots = serde_json::from_value(json!({ "step": {
            "rack": false,
            "inputs": { "ports": signature.inputs },
            "outputs": { "ports": signature.outputs },
        } }))
        .unwrap();
        doc.live
            .register_signed_at("pair", source, None, Some(&signature))
            .unwrap();
        let (host, held) = (doc.add("pair").unwrap(), doc.add("pair").unwrap());
        doc.mount(Insertion {
            host: host.clone(),
            field: "step".into(),
            index: 0,
            bindings: vec![gemma::Binding {
                node: held.clone(),
                inputs: [("x".into(), "x".into())].into(),
                outputs: [("y".into(), "y".into())].into(),
            }],
        })
        .unwrap();
        let other = doc.add("number").unwrap();
        let id = group_of(&mut doc, [&host, &other]);
        let group = doc.graph.group(&id).unwrap();
        assert_eq!(group.inputs, ["X"]);
        assert_eq!(group.outputs, ["Y", "Value"]);
        assert!(wires(&doc).iter().all(|wire| !wire.contains(&held)));
    }

    #[tokio::test]
    async fn closing_fixed_ports_excludes_them_only_while_plugged() {
        let mut doc = Document::demo().await.unwrap();
        let id = doc.add("equals").unwrap();
        let other = doc.add("color").unwrap();
        let ids = [id.clone(), other];
        use crate::editor::Socket;
        let closed = [
            Socket {
                endpoint: port(&id, "a"),
                input: true,
            },
            Socket {
                endpoint: port(&id, "result"),
                input: false,
            },
        ];
        let first = doc.group(&ids, &closed, 0).unwrap();
        let group = doc.graph.group(&first).unwrap();
        assert_eq!(group.inputs, ["B"]);
        assert_eq!(group.outputs, ["Color"]);
        doc.ungroup(&first).unwrap();
        let next = doc.group(&ids, &[], 0).unwrap();
        let group = doc.graph.group(&next).unwrap();
        assert_eq!(group.inputs, ["A", "B"]);
        assert_eq!(group.outputs, ["Result", "Color"]);
    }

    #[tokio::test]
    async fn the_inside_can_change_like_any_other_canvas() {
        let mut doc = Document::demo().await.unwrap();
        let reader = doc.add("mix").unwrap();
        doc.connect(port("mix-3", "mixed"), port(&reader, "color"))
            .unwrap();
        let id = group_of(&mut doc, ["color-2", "mix-3"]);
        let (inlet, outlet) = (format!("{id}/in"), format!("{id}/out"));
        let blue = doc.add_to(Some(&id), "color").unwrap();
        assert_eq!(members(&doc, &id), ["color-2", "mix-3", blue.as_str()]);
        assert!(doc.add_to(Some("lost"), "color").is_err());

        set(&mut doc, &blue, "hue", json!(240));
        doc.connect(port(&blue, "color"), port("mix-3", "color1"))
            .unwrap();
        doc.delete(&["color-2".to_owned()].into()).unwrap();
        let mix = doc.swap("mix-3", "mix").unwrap();
        assert_eq!(members(&doc, &id), [mix.as_str(), &blue]);
        let kept = [
            format!("color-1.color > {id}.Color"),
            format!("{blue}.color > {mix}.color1"),
            format!("{id}.Mixed > {reader}.color0"),
            format!("{inlet}.Color > {mix}.color0"),
            format!("{mix}.mixed > {outlet}.Mixed"),
        ];
        assert_eq!(wires(&doc), kept);
        set(&mut doc, "color-1", "hue", json!(0));
        set(&mut doc, "color-1", "saturation", json!(1));
        assert_eq!(result(&mut doc, &reader, "mixed"), json!([0.5, 0, 0.5, 1]));

        let list = doc.swap("color-1", "color").unwrap();
        doc.delete(&[list].into()).unwrap();
        assert_eq!(result(&mut doc, &reader, "mixed"), json!([0, 0, 1, 1]));
        let green = doc.add("color").unwrap();
        set(&mut doc, &green, "hue", json!(120));
        doc.connect(port(&green, "color"), port(&id, "Color"))
            .unwrap();
        assert_eq!(result(&mut doc, &reader, "mixed"), json!([0, 0.5, 0.5, 1]));

        let before = wires(&doc);
        assert!(
            doc.connect(port(&green, "color"), port(&mix, "color"))
                .is_err()
        );
        assert!(doc.group(&[green.clone(), mix.clone()], &[], 0).is_err());
        assert!(doc.group(&[mix.clone(), outlet.clone()], &[], 0).is_err());
        doc.delete(&[outlet, inlet].into()).unwrap();
        assert_eq!(wires(&doc), before);

        doc.delete(&[id].into()).unwrap();
        assert!(doc.graph.groups.is_empty() && doc.graph.connections.is_empty());
        let left: Vec<_> = doc.graph.nodes.iter().map(|node| &node.id).collect();
        assert_eq!(left, [&reader, &green]);
    }

    #[tokio::test]
    async fn ports_can_be_made_named_and_removed() {
        let mut doc = Document::demo().await.unwrap();
        let id = group_left_with(&mut doc, "mix-3");
        let (inlet, outlet) = (format!("{id}/in"), format!("{id}/out"));
        let names = |doc: &Document| {
            let group = doc.graph.group(&id).unwrap();
            [group.inputs.join(", "), group.outputs.join(", ")]
        };
        assert_eq!(doc.add_port(&inlet).unwrap(), port(&inlet, "Input"));
        doc.add_port(&outlet).unwrap();
        assert_eq!(names(&doc), ["Color, Color 2, Input", "Mixed, Output"]);

        let free = |end: &str| port(end, NEW_PORT);
        doc.connect(free(&inlet), port("mix-3", "color")).unwrap();
        doc.connect(port("mix-3", "mixed"), free(&outlet)).unwrap();
        doc.connect(free(&inlet), free(&outlet)).unwrap();
        assert_eq!(
            names(&doc),
            [
                "Color, Color 2, Input, Color 3, Input 2",
                "Mixed, Output, Mixed 2, Input 2"
            ]
        );
        assert!(wires(&doc).contains(&format!("{inlet}.Input 2 > {outlet}.Input 2")));
        let wire = doc.graph.connections.last().unwrap().clone();
        doc.rewire(wire, free(&outlet)).unwrap();
        doc.remove_port(&port(&outlet, "Input 2")).unwrap();
        doc.remove_port(&port(&outlet, "Input 3")).unwrap();
        doc.remove_port(&port(&inlet, "Input")).unwrap();
        doc.remove_port(&port(&outlet, "Output")).unwrap();

        doc.rename_port(&port(&inlet, "Color"), " > Warm \n color ")
            .unwrap();
        doc.rename_port(&port(&outlet, "Mixed 2"), "Warm color")
            .unwrap();
        for taken in ["Color 2", " "] {
            let error = doc.rename_port(&port(&inlet, "Warm color"), taken);
            assert!(error.is_err(), "{taken:?}");
        }
        assert_eq!(
            names(&doc),
            ["Warm color, Color 2, Color 3, Input 2", "Mixed, Warm color"]
        );
        let sink = doc.add("hold").unwrap();
        doc.connect(port(&id, "Warm color"), port(&sink, "value"))
            .unwrap();
        doc.rename_port(&port(&outlet, "Warm color"), "Out")
            .unwrap();
        assert_eq!(
            wires(&doc),
            [
                format!("color-1.color > {id}.Warm color"),
                format!("color-2.color > {id}.Color 2"),
                format!("{id}.Out > {sink}.value"),
                format!("{inlet}.Color 2 > mix-3.color1"),
                format!("{inlet}.Color 3 > mix-3.color2"),
                format!("{inlet}.Warm color > mix-3.color0"),
                format!("mix-3.mixed > {outlet}.Mixed"),
                format!("mix-3.mixed > {outlet}.Out"),
            ]
        );
        doc.rename(&id, " Warm  mix ").unwrap();
        assert!(doc.rename(&id, "").is_err());
        assert_eq!(doc.graph.group(&id).unwrap().name, "Warm mix");

        doc.remove_port(&port(&inlet, "Warm color")).unwrap();
        doc.remove_port(&port(&inlet, "Color 3")).unwrap();
        assert_eq!(
            doc.live.interfaces()["mix-3"].groups["color"].members,
            ["color1"]
        );
        doc.remove_port(&port(&outlet, "Out")).unwrap();
        assert_eq!(
            wires(&doc),
            [
                format!("color-2.color > {id}.Color 2"),
                format!("{inlet}.Color 2 > mix-3.color1"),
                format!("mix-3.mixed > {outlet}.Mixed"),
            ]
        );
    }

    #[tokio::test]
    async fn groups_nest_and_come_apart_in_any_order() {
        let mut doc = Document::demo().await.unwrap();
        let (hold, list) = (doc.add("hold").unwrap(), doc.add("list").unwrap());
        doc.connect(port("mix-3", "mixed"), port(&hold, "value"))
            .unwrap();
        doc.connect(port(&hold, "value"), port(&list, "in"))
            .unwrap();
        set(&mut doc, &hold, "open", json!(true));
        let flat = (wires(&doc), result(&mut doc, &list, "value"));
        for order in [[0, 1, 2], [2, 1, 0], [1, 0, 2]] {
            let inner = group_left_with(&mut doc, "mix-3");
            let middle = group_of(&mut doc, [&inner, &hold]);
            let outer = group_of(&mut doc, ["color-2", &middle]);
            assert_eq!(members(&doc, &middle), [inner.as_str(), &hold]);
            assert_eq!(members(&doc, &outer), ["color-2", middle.as_str()]);
            assert_eq!(doc.graph.contents(&outer).len(), 5);
            let group = doc.graph.group(&outer).unwrap();
            assert_eq!(group.inputs, ["Color"]);
            assert_eq!(group.outputs, ["Value"]);
            let specs = doc.interfaces(&doc.routes());
            let color = &specs["color-1"].outputs["color"];
            assert_eq!(&specs[&outer].outputs["Value"], color);
            assert_eq!(result(&mut doc, &list, "value"), flat.1);
            let groups = [inner, middle, outer];
            for i in order {
                doc.ungroup(&groups[i]).unwrap();
                assert_eq!(result(&mut doc, &list, "value"), flat.1);
            }
            assert!(doc.graph.groups.is_empty());
            assert_eq!(wires(&doc), flat.0);
        }
        let inner = group_left_with(&mut doc, "mix-3");
        let outer = group_of(&mut doc, [&inner, "color-2"]);
        doc.delete(&[outer].into()).unwrap();
        assert!(doc.graph.groups.is_empty());
        assert_eq!(doc.graph.nodes.len(), 3);
        assert_eq!(wires(&doc), [format!("{hold}.value > {list}.in0")]);
    }

    #[tokio::test]
    async fn a_value_typed_at_an_open_input_goes_to_all_that_it_feeds() {
        let mut doc = Document::demo().await.unwrap();
        let group = group_of(&mut doc, ["color-1", "color-2"]);
        let inlet = format!("{group}/in");
        let hues = |doc: &Document| {
            let specs = doc.live.interfaces();
            ["color-1", "color-2"].map(|id| specs[id].config["hue"].clone())
        };
        set(&mut doc, "color-1", "hue", json!(77));
        doc.connect(port(&inlet, NEW_PORT), port("color-1", "hue"))
            .unwrap();
        doc.connect(port(&inlet, "Hue"), port("color-2", "hue"))
            .unwrap();
        assert_eq!(hues(&doc), [77, 210]);
        let (clip, _) = excerpt(
            &doc.graph,
            doc.live.interfaces(),
            std::slice::from_ref(&group),
            false,
        );
        let ids = doc.paste(clip, None, vec![]).unwrap();
        let specs = doc.live.interfaces();
        let copied = ["color-1", "color-2"].map(|id| &specs[&ids[id]].config["hue"]);
        assert_eq!(copied, [77, 210]);
        set(&mut doc, "color-2", "hue", json!(88));
        assert_eq!(hues(&doc), [88, 88]);
        let number = doc.add("number").unwrap();
        let door = port(&group, "Hue");
        doc.connect(port(&number, "value"), door.clone()).unwrap();
        set(&mut doc, "color-2", "hue", json!(12));
        assert_eq!(hues(&doc)[1], 12);
        doc.disconnect(&door, true).unwrap();
        assert_eq!(hues(&doc), [88, 12]);
    }

    #[tokio::test]
    async fn an_input_that_goes_straight_out_survives_ungrouping() {
        let mut doc = Document::demo().await.unwrap();
        let id = group_left_with(&mut doc, "color-2");
        let (inlet, outlet) = (format!("{id}/in"), format!("{id}/out"));
        doc.connect(port(&inlet, NEW_PORT), port(&outlet, NEW_PORT))
            .unwrap();
        let hold = doc.add("hold").unwrap();
        let through = format!("color-1.color > {hold}.value");
        doc.connect(port("color-1", "color"), port(&id, "Input"))
            .unwrap();
        doc.connect(port(&id, "Input"), port(&hold, "value"))
            .unwrap();
        let open = doc.add_port(&outlet).unwrap();
        doc.connect(port(&id, &open.port), port("mix-3", "color"))
            .unwrap();
        doc.ungroup(&id).unwrap();
        assert!(wires(&doc).contains(&through));
        assert_eq!(doc.graph.connections.len(), 3);
        assert_eq!(
            doc.live.interfaces()["mix-3"].groups["color"].members,
            ["color0", "color1"]
        );
    }

    #[test]
    fn ungrouping_keeps_the_dashed_cable_and_drops_a_loop_without_a_card() {
        let end = |text: &str| {
            text.rsplit_once('.')
                .map(|(node, name)| port(node, name))
                .unwrap()
        };
        for (cables, expected) in [
            (
                [
                    "a.y > g.in ~",
                    "g/in.in > b.x",
                    "b.y > g/out.out",
                    "g.out > a.x",
                ],
                vec!["a.y > b.x ~", "b.y > a.x"],
            ),
            (
                [
                    "a.y > g.in",
                    "g/in.in > b.x",
                    "b.y > g/out.out ~",
                    "g.out > a.x",
                ],
                vec!["a.y > b.x", "b.y > a.x ~"],
            ),
            (
                [
                    "g.out > g.in",
                    "g/in.in > g/out.out",
                    "g.out > a.x",
                    "a.y > b.x",
                ],
                vec!["a.y > b.x"],
            ),
        ] {
            let wires = cables.map(|cable| {
                let (from, to) = cable.trim_end_matches(" ~").split_once(" > ").unwrap();
                Connection {
                    late: cable.ends_with('~'),
                    ..Connection::new(end(from), end(to))
                }
            });
            let mut graph = Graph {
                connections: Vec::from(wires).into(),
                groups: vec![NodeGroup {
                    paper: 0,
                    independent: false,
                    identity: None,
                    origin: None,
                    variants: None,
                    id: "g".into(),
                    name: "G".into(),
                    members: vec!["b".into()],
                    inputs: vec![],
                    outputs: vec![],
                }]
                .into(),
                ..Graph::default()
            };
            dissolve(&mut graph, "g").unwrap();
            let left = graph.connections.iter();
            let left = left.map(|wire| {
                format!(
                    "{} > {}{}",
                    wire.from,
                    wire.to,
                    if wire.late { " ~" } else { "" }
                )
            });
            assert_eq!(left.collect::<Vec<_>>(), expected);
        }
    }

    #[tokio::test]
    async fn rewiring_a_group_input_keeps_the_other_end_connected() {
        let mut doc = Document::demo().await.unwrap();
        let fed = r#"export default class {
            static meta = { name: "Mix" };
            static test = 'in color?:color; out mixed:color';
            execute({ color }) { return { mixed: color }; }
        }"#;
        doc.live.fixture("fed", fed).unwrap();
        let (mix, hold) = (doc.add("fed").unwrap(), doc.add("hold").unwrap());
        doc.connect(port("color-1", "color"), port(&mix, "color"))
            .unwrap();
        doc.connect(port(&mix, "mixed"), port(&hold, "value"))
            .unwrap();
        let id = group_left_with(&mut doc, &mix);
        let (inlet, outlet) = (format!("{id}/in"), format!("{id}/out"));
        doc.add_port(&outlet).unwrap();
        let inner = doc.graph.connections.iter();
        let inner = inner.clone().find(|wire| wire.from.node == inlet);
        let inner = inner.unwrap().clone();
        doc.rewire(inner, port(&outlet, "Output")).unwrap();
        assert!(doc.misfits(&doc.routes()).is_empty());
        assert!(!doc.live.interfaces()[&mix].covers(false, "mixed"));
        let mut left = wires(&doc);
        left.retain(|wire| wire.contains(&id));
        assert_eq!(
            left,
            [
                format!("color-1.color > {id}.Color"),
                format!("{mix}.mixed > {outlet}.Mixed"),
                format!("{id}.Mixed > {hold}.value"),
                format!("{inlet}.Color > {outlet}.Output"),
            ]
        );
    }
}
