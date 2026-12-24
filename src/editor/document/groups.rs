use std::collections::{BTreeMap, HashMap, HashSet};

use gemma::{Connection, Endpoint, Graph, Interface, NodeGroup, Role, Routes};
use indexmap::IndexMap;

use super::Document;
use crate::editor::Socket;

pub const NEW_PORT: &str = "";

pub(super) const GONE: &str = "That group is gone.";
pub const LONGEST_NAME: usize = 60;
pub const TOO_FEW: &str = "Select at least two nodes to group.";

pub(super) fn free_name(wish: &str, taken: &[&String]) -> String {
    let free = |name: &String| !taken.contains(&name);
    let end = wish.rsplit_once(' ');
    let base = end.filter(|(_, end)| end.parse::<u32>().is_ok());
    let base = base.map_or(wish, |(base, _)| base);
    let numbered = (2..).map(|n| format!("{base} {n}"));
    let mut names = std::iter::once(wish.to_owned()).chain(numbered);
    names.find(free).expect("endless names")
}

fn tidy(name: &str) -> String {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    name.chars().take(LONGEST_NAME).collect()
}

#[derive(Default)]
struct Names(Vec<String>);

impl Names {
    fn add(&mut self, wish: &str) -> String {
        let wish = match tidy(&wish.replace('.', " ")) {
            wish if wish.is_empty() => "value".into(),
            wish => wish,
        };
        let name = free_name(&wish, &Vec::from_iter(&self.0));
        self.0.push(name.clone());
        name
    }
}

fn port(node: &str, name: &str) -> Endpoint {
    Endpoint {
        node: node.to_owned(),
        port: name.to_owned(),
    }
}

fn numbered(spec: &Interface, input: &str) -> Option<String> {
    spec.variadic.iter().find_map(|(prefix, group)| {
        let number = input.strip_prefix(prefix.as_str())?;
        number.parse::<u32>().ok()?;
        let index = group.members.iter().position(|name| name == input);
        let index = index.unwrap_or(group.members.len());
        Some(format!("{prefix} {}", index + 1))
    })
}

fn is_component(components: &gemma::Components, port: &str) -> bool {
    let owner = port.rsplit_once('.');
    owner.is_some_and(|(key, _)| components.contains_key(key))
}

fn new_port(graph: &mut Graph, panel: &str, wish: Option<&str>) -> Result<Endpoint, String> {
    let (group, inlet) = panel_of(graph, panel).ok_or(GONE)?;
    let (names, usual) = if inlet {
        (&mut group.inputs, "input")
    } else {
        (&mut group.outputs, "output")
    };
    let mut taken = Names(std::mem::take(names));
    let name = taken.add(wish.unwrap_or(usual));
    *names = taken.0;
    Ok(port(panel, &name))
}

fn panel_of<'a>(graph: &'a mut Graph, panel: &str) -> Option<(&'a mut NodeGroup, bool)> {
    graph.groups.iter_mut().find_map(|group| {
        let inlet = group.inlet() == panel;
        (inlet || group.outlet() == panel).then_some((group, inlet))
    })
}

pub fn dissolve(graph: &mut Graph, id: &str) -> Result<(), String> {
    let index = graph.groups.iter().position(|group| group.id == id);
    let group = graph.groups.remove(index.ok_or(GONE)?);
    let (inlet, outlet) = (group.inlet(), group.outlet());
    for other in &mut graph.groups {
        if let Some(at) = other.members.iter().position(|member| member == id) {
            other.members.splice(at..=at, group.members.iter().cloned());
        }
    }

    let wires = graph.connections.iter();
    let feeds: HashMap<_, _> = wires
        .filter(|wire| wire.to.node == id || wire.to.node == outlet)
        .map(|wire| (wire.to.clone(), wire.from.clone()))
        .collect();
    graph.connections.retain_mut(|wire| {
        if feeds.contains_key(&wire.to) {
            return false;
        }
        loop {
            let end = match &wire.from.node {
                node if *node == inlet => id,
                node if *node == id => &outlet,
                _ => return true,
            };
            match feeds.get(&port(end, &wire.from.port)) {
                Some(from) => wire.from = from.clone(),
                None => return false,
            }
        }
    });
    Ok(())
}

impl Document {
    pub fn routes(&self) -> Routes {
        self.graph.routes().expect("the graph runs")
    }

    pub fn interfaces(&self, routes: &Routes) -> BTreeMap<String, Interface> {
        let nodes = self.live.interfaces();
        let mut all = self.graph.group_interfaces(routes, nodes);
        all.extend(nodes.iter().map(|(id, spec)| (id.clone(), spec.clone())));
        all
    }

    pub fn group(&mut self, ids: &[String], closed: &[Socket]) -> Result<String, String> {
        let routes = self.routes();
        let specs = self.interfaces(&routes);
        let inside: HashSet<_> = ids.iter().map(String::as_str).collect();
        if inside.len() < 2 {
            return Err(TOO_FEW.into());
        }
        let home = routes.home(&ids[0]);
        for id in ids {
            if self.graph.group(id).is_none() && !self.live.interfaces().contains_key(id) {
                return Err(format!("{id} cannot go into a group."));
            }
            if routes.home(id) != home {
                return Err("Only nodes on the same canvas can form a group.".into());
            }
        }

        let names: Vec<_> = self.graph.groups.iter().map(|group| &group.name).collect();
        let mut group = NodeGroup {
            id: format!("group-{}", self.next_id),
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
                        && !closed.iter().any(|s| s.matches(id, input, true))
                        && !is_component(&spec.input_components, input)
                    {
                        let wish = numbered(spec, input);
                        let name = inputs.add(wish.as_ref().unwrap_or(input));
                        open.push((name, to));
                    }
                    continue;
                };
                if !inside.contains(from.node.as_str()) && !sources.contains_key(from) {
                    let numbered = numbered(spec, input).is_some();
                    let name = inputs.add(if numbered { &from.port } else { input });
                    sources.insert(from.clone(), name);
                }
            }
            let ends = |output: &String| leaving.get(&port(id, output));
            let last = spec.outputs.keys().all(|output| ends(output).is_none());
            for output in spec.outputs.keys() {
                let leaves = match ends(output) {
                    Some(ends) => ends.iter().any(|to| !inside.contains(to.node.as_str())),
                    None => {
                        last && !is_component(&spec.output_components, output)
                            && !closed.iter().any(|s| s.matches(id, output, false))
                    }
                };
                if leaves {
                    results.insert(port(id, output), outputs.add(output));
                }
            }
        }

        let mut graph = self.graph.clone();
        for Connection { from, to } in &mut graph.connections {
            match [&*from, &*to].map(|end| inside.contains(end.node.as_str())) {
                [false, true] => *from = port(&inlet, &sources[&*from]),
                [true, false] => *from = port(&group.id, &results[&*from]),
                _ => {}
            }
        }
        let mut connect = |from, to| graph.connections.push(Connection { from, to });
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
        self.commit(graph, false)?;
        self.next_id += 1;
        Ok(id)
    }

    pub fn ungroup(&mut self, id: &str) -> Result<(), String> {
        let mut graph = self.graph.clone();
        dissolve(&mut graph, id)?;
        self.commit(graph, true)
    }

    pub fn rename_group(&mut self, id: &str, name: &str) -> Result<(), String> {
        let mut graph = self.graph.clone();
        let group = graph.groups.iter_mut().find(|group| group.id == id);
        let name = tidy(name);
        if name.is_empty() {
            return Err("A group needs a name.".into());
        }
        group.ok_or(GONE)?.name = name;
        self.commit(graph, false)
    }

    pub fn add_port(&mut self, panel: &str) -> Result<Endpoint, String> {
        let mut graph = self.graph.clone();
        let port = new_port(&mut graph, panel, None)?;
        self.commit(graph, false)?;
        Ok(port)
    }

    pub(super) fn make_ports(
        &self,
        graph: &mut Graph,
        from: &mut Endpoint,
        to: &mut Endpoint,
    ) -> Result<(), String> {
        if from.port == NEW_PORT {
            let spec = self.live.interfaces().get(&to.node);
            let wish = spec.and_then(|spec| numbered(spec, &to.port));
            let wish = wish.unwrap_or_else(|| to.port.clone());
            let wish = (wish != NEW_PORT).then_some(wish.as_str());
            *from = new_port(graph, &from.node, wish)?;
        }
        if to.port == NEW_PORT {
            *to = new_port(graph, &to.node, Some(&from.port))?;
        }
        Ok(())
    }

    pub fn rename_port(&mut self, old: &Endpoint, name: &str) -> Result<(), String> {
        let mut graph = self.graph.clone();
        let (group, inlet) = panel_of(&mut graph, &old.node).ok_or(GONE)?;
        let id = group.id.clone();
        let names = if inlet {
            &mut group.inputs
        } else {
            &mut group.outputs
        };
        let at = names.iter().position(|name| *name == old.port);
        let at = at.ok_or("That port is gone.")?;
        let name = tidy(name);
        if name.is_empty() {
            return Err("A port needs a name.".into());
        }
        if name == old.port {
            return Ok(());
        }
        if names.contains(&name) {
            return Err(format!("There is a port {name} already."));
        }
        names[at].clone_from(&name);
        for Connection { from, to } in &mut graph.connections {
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
        self.commit(graph, false)
    }

    pub fn remove_port(&mut self, port: &Endpoint) -> Result<(), String> {
        let mut graph = self.graph.clone();
        let (group, inlet) = panel_of(&mut graph, &port.node).ok_or(GONE)?;
        let id = group.id.clone();
        let names = if inlet {
            &mut group.inputs
        } else {
            &mut group.outputs
        };
        names.retain(|name| *name != port.port);
        let (start, end) = if inlet {
            (&port.node, &id)
        } else {
            (&id, &port.node)
        };
        let at = |side: &Endpoint, node: &String| side.node == *node && side.port == port.port;
        graph
            .connections
            .retain(|wire| !at(&wire.from, start) && !at(&wire.to, end));
        self.commit(graph, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gemma::Shape;
    use serde_json::{Value, json};

    fn wires(doc: &Document) -> Vec<String> {
        let wires = doc.graph.connections.iter();
        let mut wires: Vec<_> = wires
            .map(|wire| format!("{} > {}", wire.from, wire.to))
            .collect();
        wires.sort_unstable();
        wires
    }

    fn group_of<const N: usize>(doc: &mut Document, ids: [&str; N]) -> String {
        doc.group(&ids.map(str::to_owned), &[]).unwrap()
    }

    fn group_left_with(doc: &mut Document, id: &str) -> String {
        let other = doc.add("number").unwrap();
        let group = group_of(doc, [id, &other]);
        doc.delete(&[other].into()).unwrap();
        doc.remove_port(&port(&format!("{group}/out"), "value"))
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
    async fn a_new_group_takes_two_different_cards() {
        let mut doc = Document::demo().await.unwrap();
        let group = group_of(&mut doc, ["color-1", "color-2"]);
        let before = doc.graph.clone();
        for few in [vec![], vec!["mix-3"], vec!["mix-3"; 2], vec![&group]] {
            let ids: Vec<_> = few.iter().map(|id| (*id).to_owned()).collect();
            assert_eq!(doc.group(&ids, &[]), Err(TOO_FEW.into()), "{few:?}");
            assert_eq!(doc.graph, before);
        }
        let outer = group_of(&mut doc, [&group, "mix-3"]);
        assert_eq!(members(&doc, &outer), [group.as_str(), "mix-3"]);
    }

    #[tokio::test]
    async fn a_group_gets_a_port_for_each_source_and_result() {
        let mut doc = Document::demo().await.unwrap();
        let reader = doc.add("mix").unwrap();
        doc.connect(port("mix-3", "mean"), port(&reader, "in"))
            .unwrap();
        doc.connect(port("color-1", "color"), port("mix-3", "in"))
            .unwrap();
        let hold = doc.add("hold").unwrap();
        doc.connect(port("color-1", "color"), port(&hold, "value"))
            .unwrap();
        let before = (doc.graph.clone(), result(&mut doc, &reader, "mean"));

        assert_ne!(before.1, Value::Null);

        let id = group_of(&mut doc, ["mix-3", &hold]);
        let group = doc.graph.group(&id).unwrap();
        assert_eq!(group.name, "Group");
        assert_eq!(group.inputs, ["color", "color 2"]);
        assert_eq!(group.outputs, ["mean", "value"]);
        assert_eq!(
            wires(&doc),
            [
                "color-1.color > group-6.color",
                "color-2.color > group-6.color 2",
                "group-6.mean > mix-4.in0",
                "group-6/in.color 2 > mix-3.in1",
                "group-6/in.color > hold-5.value",
                "group-6/in.color > mix-3.in0",
                "group-6/in.color > mix-3.in2",
                "hold-5.value > group-6/out.value",
                "mix-3.mean > group-6/out.mean",
            ]
        );
        assert_eq!(result(&mut doc, &reader, "mean"), before.1);

        doc.ungroup(&id).unwrap();
        let mut expected = Document::demo().await.unwrap();
        expected.graph = before.0;
        assert_eq!(wires(&doc), wires(&expected));
        assert_eq!(doc.graph.nodes, expected.graph.nodes);
        assert!(doc.graph.groups.is_empty());
        assert_eq!(result(&mut doc, &reader, "mean"), before.1);
    }

    #[tokio::test]
    async fn what_nobody_uses_yet_is_a_port_too() {
        let mut doc = Document::demo().await.unwrap();
        let color = result(&mut doc, "mix-3", "mean");
        let whole = group_of(&mut doc, ["color-1", "color-2", "mix-3"]);
        assert_eq!(wires(&doc).last().unwrap(), "mix-3.mean > group-4/out.mean");
        let group = doc.graph.group(&whole).unwrap();
        assert!(group.inputs.is_empty() && group.outputs == ["mean"]);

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
        assert_eq!(group.inputs, ["a", "b", "case 1", "value"]);
        assert_eq!(group.outputs, ["value", "value 2"]);
        doc.connect(port(&two, "value"), port(&id, "a")).unwrap();
        set(&mut doc, &two, "value", json!(3));
        assert_eq!(result(&mut doc, &compare, "value"), json!(true));
        doc.connect(port(&whole, "mean"), port(&id, "case 1"))
            .unwrap();
        assert_eq!(result(&mut doc, &switch, "value"), color);
    }

    #[tokio::test]
    async fn closing_fixed_ports_excludes_them_only_while_plugged() {
        let mut doc = Document::demo().await.unwrap();
        let id = doc.add("compare").unwrap();
        let other = doc.add("color").unwrap();
        let ids = [id.clone(), other];
        let closed = [
            Socket {
                endpoint: port(&id, "a"),
                input: true,
            },
            Socket {
                endpoint: port(&id, "value"),
                input: false,
            },
        ];
        let first = doc.group(&ids, &closed).unwrap();
        let group = doc.graph.group(&first).unwrap();
        assert_eq!(group.inputs, ["b"]);
        assert_eq!(group.outputs, ["color"]);
        doc.ungroup(&first).unwrap();
        let next = doc.group(&ids, &[]).unwrap();
        let group = doc.graph.group(&next).unwrap();
        assert_eq!(group.inputs, ["a", "b"]);
        assert_eq!(group.outputs, ["value", "color"]);
    }

    #[tokio::test]
    async fn the_inside_can_change_like_any_other_canvas() {
        let mut doc = Document::demo().await.unwrap();
        let reader = doc.add("mix").unwrap();
        doc.connect(port("mix-3", "mean"), port(&reader, "in"))
            .unwrap();
        let id = group_of(&mut doc, ["color-2", "mix-3"]);
        let (inlet, outlet) = (format!("{id}/in"), format!("{id}/out"));
        let blue = doc.add_to(Some(&id), "color").unwrap();
        assert_eq!(members(&doc, &id), ["color-2", "mix-3", blue.as_str()]);
        assert!(doc.add_to(Some("lost"), "color").is_err());

        set(&mut doc, &blue, "color", json!([0, 0, 1]));
        doc.connect(port(&blue, "color"), port("mix-3", "in1"))
            .unwrap();
        doc.delete(&["color-2".to_owned()].into()).unwrap();
        let mix = doc.swap("mix-3", "mix").unwrap();
        assert_eq!(members(&doc, &id), [mix.as_str(), &blue]);
        let kept = [
            format!("color-1.color > {id}.color"),
            format!("{blue}.color > {mix}.in1"),
            format!("{id}.mean > {reader}.in0"),
            format!("{inlet}.color > {mix}.in0"),
            format!("{mix}.mean > {outlet}.mean"),
        ];
        assert_eq!(wires(&doc), kept);
        set(&mut doc, "color-1", "color", json!([1, 0, 0]));
        assert_eq!(result(&mut doc, &reader, "mean"), json!([0.5, 0, 0.5]));

        let list = doc.swap("color-1", "color").unwrap();
        doc.delete(&[list].into()).unwrap();
        assert_eq!(result(&mut doc, &reader, "mean"), json!([0, 0, 1]));
        let green = doc.add("color").unwrap();
        set(&mut doc, &green, "color", json!([0, 1, 0]));
        doc.connect(port(&green, "color"), port(&id, "color"))
            .unwrap();
        assert_eq!(result(&mut doc, &reader, "mean"), json!([0, 0.5, 0.5]));

        let before = wires(&doc);
        assert!(
            doc.connect(port(&green, "color"), port(&mix, "in"))
                .is_err()
        );
        assert!(doc.group(&[green.clone(), mix.clone()], &[]).is_err());
        assert!(doc.group(&[mix.clone(), outlet.clone()], &[]).is_err());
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
        assert_eq!(doc.add_port(&inlet).unwrap(), port(&inlet, "input"));
        doc.add_port(&outlet).unwrap();
        assert_eq!(names(&doc), ["color, color 2, input", "mean, output"]);

        let free = |panel: &str| port(panel, NEW_PORT);
        doc.connect(free(&inlet), port("mix-3", "in")).unwrap();
        doc.connect(port("mix-3", "mean"), free(&outlet)).unwrap();
        doc.connect(free(&inlet), free(&outlet)).unwrap();
        assert_eq!(
            names(&doc),
            [
                "color, color 2, input, in 3, input 2",
                "mean, output, mean 2, input 2"
            ]
        );
        assert!(wires(&doc).contains(&format!("{inlet}.input 2 > {outlet}.input 2")));
        let wire = doc.graph.connections.last().unwrap().clone();
        doc.rewire(wire, free(&outlet)).unwrap();
        doc.remove_port(&port(&outlet, "input 2")).unwrap();
        doc.remove_port(&port(&outlet, "input 3")).unwrap();
        doc.remove_port(&port(&inlet, "input")).unwrap();
        doc.remove_port(&port(&outlet, "output")).unwrap();

        doc.rename_port(&port(&inlet, "color"), "  Warm \n color ")
            .unwrap();
        doc.rename_port(&port(&outlet, "mean 2"), "Warm color")
            .unwrap();
        for taken in ["color 2", " "] {
            let error = doc.rename_port(&port(&inlet, "Warm color"), taken);
            assert!(error.is_err(), "{taken:?}");
        }
        assert_eq!(
            names(&doc),
            ["Warm color, color 2, in 3, input 2", "mean, Warm color"]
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
                format!("color-2.color > {id}.color 2"),
                format!("{id}.Out > {sink}.value"),
                format!("{inlet}.Warm color > mix-3.in0"),
                format!("{inlet}.color 2 > mix-3.in1"),
                format!("{inlet}.in 3 > mix-3.in2"),
                format!("mix-3.mean > {outlet}.Out"),
                format!("mix-3.mean > {outlet}.mean"),
            ]
        );
        doc.rename_group(&id, " Warm  mix ").unwrap();
        assert!(doc.rename_group(&id, "").is_err());
        assert_eq!(doc.graph.group(&id).unwrap().name, "Warm mix");

        doc.remove_port(&port(&inlet, "Warm color")).unwrap();
        doc.remove_port(&port(&inlet, "in 3")).unwrap();
        assert_eq!(
            doc.live.interfaces()["mix-3"].variadic["in"].members,
            ["in1"]
        );
        doc.remove_port(&port(&outlet, "Out")).unwrap();
        assert_eq!(
            wires(&doc),
            [
                format!("color-2.color > {id}.color 2"),
                format!("{inlet}.color 2 > mix-3.in1"),
                format!("mix-3.mean > {outlet}.mean"),
            ]
        );
    }

    #[tokio::test]
    async fn groups_nest_and_come_apart_in_any_order() {
        let mut doc = Document::demo().await.unwrap();
        let (hold, list) = (doc.add("hold").unwrap(), doc.add("vector").unwrap());
        doc.connect(port("mix-3", "mean"), port(&hold, "value"))
            .unwrap();
        doc.connect(port(&hold, "value"), port(&list, "in"))
            .unwrap();
        let flat = (wires(&doc), result(&mut doc, &list, "value"));
        for order in [[0, 1, 2], [2, 1, 0], [1, 0, 2]] {
            let inner = group_left_with(&mut doc, "mix-3");
            let middle = group_of(&mut doc, [&inner, &hold]);
            let outer = group_of(&mut doc, ["color-2", &middle]);
            assert_eq!(members(&doc, &middle), [inner.as_str(), &hold]);
            assert_eq!(members(&doc, &outer), ["color-2", middle.as_str()]);
            assert_eq!(doc.graph.contents(&outer).len(), 5);
            let group = doc.graph.group(&outer).unwrap();
            assert_eq!(group.inputs, ["color"]);
            assert_eq!(group.outputs, ["value"]);
            let specs = doc.interfaces(&doc.routes());
            let color = Shape::Array {
                length: gemma::ArrayLength::Fixed(3),
                items: Shape::Number.into(),
            };
            assert_eq!(specs[&outer].outputs["value"], color);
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
    async fn an_input_that_goes_straight_out_survives_ungrouping() {
        let mut doc = Document::demo().await.unwrap();
        let id = group_left_with(&mut doc, "color-2");
        let (inlet, outlet) = (format!("{id}/in"), format!("{id}/out"));
        doc.connect(port(&inlet, NEW_PORT), port(&outlet, NEW_PORT))
            .unwrap();
        let hold = doc.add("hold").unwrap();
        let through = format!("color-1.color > {hold}.value");
        doc.connect(port("color-1", "color"), port(&id, "input"))
            .unwrap();
        doc.connect(port(&id, "input"), port(&hold, "value"))
            .unwrap();
        let open = doc.add_port(&outlet).unwrap();
        doc.connect(port(&id, &open.port), port("mix-3", "in"))
            .unwrap();
        doc.ungroup(&id).unwrap();
        assert!(wires(&doc).contains(&through));
        assert_eq!(doc.graph.connections.len(), 3);
        assert_eq!(
            doc.live.interfaces()["mix-3"].variadic["in"].members,
            ["in0", "in1"]
        );
    }

    #[tokio::test]
    async fn a_cable_that_moves_away_takes_what_depended_on_it_through_a_group() {
        let mut doc = Document::demo().await.unwrap();
        let (mix, hold) = (doc.add("mix").unwrap(), doc.add("hold").unwrap());
        doc.connect(port("color-1", "color"), port(&mix, "in"))
            .unwrap();
        doc.connect(port(&mix, "mean"), port(&hold, "value"))
            .unwrap();
        let id = group_left_with(&mut doc, &mix);
        let (inlet, outlet) = (format!("{id}/in"), format!("{id}/out"));
        doc.add_port(&outlet).unwrap();
        let inner = doc.graph.connections.iter();
        let inner = inner.clone().find(|wire| wire.from.node == inlet);
        let inner = inner.unwrap().clone();
        doc.rewire(inner, port(&outlet, "output")).unwrap();
        assert!(doc.live.interfaces()[&mix].outputs.is_empty());
        let mut left = wires(&doc);
        left.retain(|wire| wire.contains(&id));
        assert_eq!(
            left,
            [
                format!("color-1.color > {id}.color"),
                format!("{id}.mean > {hold}.value"),
                format!("{inlet}.color > {outlet}.output"),
            ]
        );
    }
}
