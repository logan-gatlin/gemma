use std::collections::{BTreeMap, HashMap, HashSet};

use gemma::{Connection, Graph, Interfaces, Node, NodeGroup};

use super::{Document, NODE_GONE, Refusal};

pub(super) struct Brought {
    main: String,
    unit: Unit,
}

impl Brought {
    pub fn holds(&self, id: &str) -> bool {
        self.unit.ends.contains(id)
    }
}

struct Unit {
    id: String,
    nodes: Vec<Node>,
    groups: Vec<NodeGroup>,
    ends: HashSet<String>,
    wires: Vec<Connection>,
}

impl Unit {
    fn of(graph: &Graph, id: &str) -> Self {
        let contents = graph.contents(id);
        let ids: HashSet<_> = contents.into_iter().chain([id]).collect();
        let nodes = graph.nodes.iter();
        let nodes = nodes.filter(|node| ids.contains(&*node.id)).cloned();
        let groups = graph.groups.iter();
        let groups = groups.filter(|group| ids.contains(&*group.id)).cloned();
        let groups: Vec<_> = groups.collect();
        let edges = groups.iter().flat_map(|g| [g.inlet(), g.outlet()]);
        let ends = ids.iter().map(|id| (*id).to_owned()).chain(edges);
        let ends: HashSet<_> = ends.collect();
        let wires = graph.connections.iter();
        let own = |wire: &&Connection| {
            [&wire.from, &wire.to]
                .iter()
                .any(|end| ends.contains(&end.node))
        };
        let mut wires: Vec<_> = wires.filter(own).cloned().collect();
        wires.sort_by(|a, b| (&a.to.node, &a.to.port).cmp(&(&b.to.node, &b.to.port)));
        Self {
            id: id.to_owned(),
            nodes: nodes.collect(),
            groups,
            ends,
            wires,
        }
    }

    fn untouched(&self, graph: &Graph) -> bool {
        let now = Self::of(graph, &self.id);
        now.nodes == self.nodes && now.groups == self.groups && now.wires == self.wires
    }
}

impl Document {
    fn keep_wired(
        &mut self,
        node: &mut Node,
        id: &str,
        wires: &[Connection],
    ) -> Result<(), Refusal> {
        let spec = self.live.preview_node(node, Default::default());
        let spec = spec.map_err(|error| self.failure(error))?;
        for (prefix, group) in &spec.groups {
            if !group.stays {
                continue;
            }
            let ends = wires.iter().filter(|wire| wire.to.node == id);
            let more = ends.map(|wire| wire.to.port.clone()).filter(|port| {
                let number = port.strip_prefix(prefix.as_str());
                let row = number.is_some_and(|number| number.parse::<u32>().is_ok());
                row && !group.members.contains(port)
            });
            let more: Vec<_> = more.collect();
            if !more.is_empty() {
                node.open.extend(group.members.iter().cloned().chain(more));
            }
        }
        Ok(())
    }

    pub fn reset(&mut self, ids: &[String]) -> Result<(), Refusal> {
        let mut graph = self.graph.clone();
        for id in ids {
            let mut nodes = graph.nodes.iter_mut();
            let node = nodes.find(|node| node.id == *id).ok_or(NODE_GONE)?;
            let mut fresh = Node::new(id, &node.kind);
            self.keep_wired(&mut fresh, id, &graph.connections)?;
            *node = fresh;
        }
        self.commit(graph)
    }

    pub fn refit(
        &mut self,
        mut clip: Graph,
        main: &str,
        id: &str,
    ) -> Result<HashMap<String, String>, Refusal> {
        let kind = |graph: &Graph, id: &str| {
            let mut nodes = graph.nodes.iter();
            let node = nodes.find(|node| node.id == id);
            node.map(|node| node.kind.clone()).ok_or(NODE_GONE)
        };
        if kind(&self.graph, id)? != kind(&clip, main)? {
            return Err("This variant belongs to another node.".into());
        }
        let graph = self.without_unused(id);
        let taken = |wire: &Connection| {
            let mut here = graph.connections.iter();
            wire.to.node == main && here.any(|own| own.to.node == id && own.to.port == wire.to.port)
        };
        let wires = std::mem::take(&mut clip.connections).into_iter();
        let (taken, wires): (Vec<_>, Vec<_>) = wires.partition(taken);
        clip.connections = wires;
        let (specs, _) = match taken.is_empty() {
            true => Default::default(),
            false => self.live.rehearse(&clip, false).unwrap_or_default(),
        };
        let mut next: Vec<_> = taken.into_iter().map(|wire| wire.from.node).collect();
        let mut units: Vec<Unit> = vec![];
        while let Some(card) = next.pop() {
            if card != main && !units.iter().any(|unit| unit.id == card) {
                let unit = Unit::of(&clip, &card);
                let wires = unit.wires.iter().map(|wire| &wire.from.node);
                let wireless = unit
                    .nodes
                    .iter()
                    .flat_map(|node| senders(&clip, &specs, node));
                let feeds = wires.chain(wireless).cloned();
                next.extend(feeds.filter(|feed| !unit.ends.contains(feed)));
                units.push(unit);
            }
        }
        drop_unused(&mut clip, &specs, None, units.iter().collect());
        let mut nodes = clip.nodes.iter_mut();
        let node = nodes.find(|node| node.id == main).ok_or(NODE_GONE)?;
        self.keep_wired(node, id, &graph.connections)?;
        let canvas = self.routes().home(id).map(str::to_owned);
        let seat = Some((main, id));
        let (graph, ids, next_id) = self.merge(
            graph,
            clip,
            seat,
            canvas.as_deref(),
            vec![],
            super::clipboard::Transfer::Bring,
        )?;
        self.admit(graph)?;
        self.next_id = next_id;
        Ok(ids)
    }

    pub fn record_brought(&mut self, main: &str, ids: &HashMap<String, String>) {
        let routes = self.routes();
        let home = routes.home(main);
        let companions = ids.values().filter(|id| *id != main);
        let companions = companions.filter(|id| {
            let node = self.graph.nodes.iter().any(|node| node.id == **id);
            let there = node || self.graph.group(id).is_some();
            there && routes.home(id) == home && !self.brought.contains_key(*id)
        });
        let known = |id: &String| (id.clone(), main.to_owned());
        let brought = companions.map(known).collect();
        self.adopt(brought);
    }

    pub fn copy_brought(
        &mut self,
        brought: &BTreeMap<String, String>,
        ids: &HashMap<String, String>,
    ) {
        let copied = |(id, main)| Some((ids.get(id)?.clone(), ids.get(main)?.clone()));
        self.adopt(brought.iter().filter_map(copied).collect());
    }

    fn adopt(&mut self, brought: BTreeMap<String, String>) {
        let graph = &self.graph;
        self.brought.retain(|_, own| own.unit.untouched(graph));
        let there = brought
            .into_iter()
            .filter(|(id, _)| graph.place(id).is_some());
        let brought = there.map(|(id, main)| {
            let unit = Unit::of(graph, &id);
            (id, Brought { main, unit })
        });
        self.brought.extend(brought);
    }

    pub fn untouched(&self) -> BTreeMap<String, String> {
        let own = self.brought.iter().filter(|(_, own)| {
            self.graph.place(&own.main).is_some() && own.unit.untouched(&self.graph)
        });
        own.map(|(id, own)| (id.clone(), own.main.clone()))
            .collect()
    }

    pub fn keep_untouched(&self, graph: &Graph, brought: &mut BTreeMap<String, String>) {
        brought.retain(|id, _| {
            self.brought
                .get(id)
                .is_none_or(|own| own.unit.untouched(graph))
        });
    }

    pub fn recall(&mut self, brought: BTreeMap<String, String>) {
        self.brought.clear();
        self.adopt(brought);
    }

    fn without_unused(&self, id: &str) -> Graph {
        let routes = self.routes();
        let home = routes.home(id);
        let mut units: Vec<&Unit> = vec![];
        let mut mains = vec![id];
        while let Some(main) = mains.pop() {
            let own = self.brought.values().filter(|own| own.main == main);
            for unit in own.map(|own| &own.unit) {
                let known = unit.id == id || units.iter().any(|known| known.id == unit.id);
                let beside = routes.home(&unit.id) == home;
                if !known && beside && unit.untouched(&self.graph) {
                    mains.push(&unit.id);
                    units.push(unit);
                }
            }
        }
        let mut graph = self.graph.clone();
        let feeds = |wire: &Connection| {
            wire.to.node == id && units.iter().any(|unit| unit.ends.contains(&wire.from.node))
        };
        let wires = std::mem::take(&mut graph.connections).into_iter();
        let (feeds, wires): (Vec<_>, Vec<_>) = wires.partition(feeds);
        graph.connections = wires;
        drop_unused(&mut graph, self.live.interfaces(), Some(id), units);
        let there = |wire: &Connection| graph.place(&wire.from.node).is_some();
        let feeds: Vec<_> = feeds.into_iter().filter(there).collect();
        graph.connections.extend(feeds);
        graph
    }
}

fn senders<'a>(
    graph: &'a Graph,
    specs: &'a Interfaces,
    node: &Node,
) -> impl Iterator<Item = &'a String> + use<'a> {
    let slots = specs.get(&node.id).into_iter();
    let slots = slots.flat_map(|spec| spec.tuned());
    let heard = slots.filter(|(_, send, _)| !send);
    let heard = heard.filter_map(|(.., name)| graph.sender(specs, &name));
    heard.map(|node| &node.id)
}

fn drop_unused(graph: &mut Graph, specs: &Interfaces, seat: Option<&str>, mut units: Vec<&Unit>) {
    loop {
        let ends: HashSet<_> = units.iter().flat_map(|unit| &unit.ends).collect();
        let wires = graph.connections.iter();
        let used = wires.filter(|wire| !ends.contains(&wire.to.node));
        let listeners = graph.nodes.iter();
        let listeners =
            listeners.filter(|node| !ends.contains(&node.id) && Some(&*node.id) != seat);
        let heard = listeners.flat_map(|node| senders(graph, specs, node));
        let used: HashSet<_> = used.map(|wire| &wire.from.node).chain(heard).collect();
        let count = units.len();
        units.retain(|unit| !unit.ends.iter().any(|end| used.contains(end)));
        if units.len() == count {
            break;
        }
    }
    let gone: HashSet<_> = units.iter().flat_map(|unit| &unit.ends).collect();
    graph.nodes.retain(|node| !gone.contains(&node.id));
    graph.groups.retain_mut(|group| {
        group.members.retain(|id| !gone.contains(id));
        !gone.contains(&group.id)
    });
    let ends = |wire: &Connection| [&wire.from, &wire.to].map(|end| gone.contains(&end.node));
    graph.connections.retain(|wire| ends(wire) == [false; 2]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::document::excerpt;
    use gemma::{Endpoint, Values};
    use serde_json::{Value, json};

    fn port(node: &str, port: &str) -> Endpoint {
        Endpoint {
            node: node.into(),
            port: port.into(),
        }
    }

    fn wires(doc: &Document) -> Vec<String> {
        let wires = doc.graph.connections.iter();
        let mut wires: Vec<_> = wires
            .map(|wire| format!("{} > {}", wire.from, wire.to))
            .collect();
        wires.sort_unstable();
        wires
    }

    fn set(doc: &mut Document, id: &str, key: &str, value: Value) {
        doc.set(id, Values::from([(key.to_owned(), value)]))
            .unwrap();
    }

    fn cut(doc: &Document, ids: &[&str]) -> Graph {
        let ids: Vec<_> = ids.iter().map(|id| (*id).to_owned()).collect();
        excerpt(&doc.graph, doc.live.interfaces(), &ids, false).0
    }

    fn node<'a>(doc: &'a Document, id: &str) -> &'a Node {
        doc.graph.nodes.iter().find(|node| node.id == id).unwrap()
    }

    fn ids(doc: &Document) -> Vec<&str> {
        doc.graph.nodes.iter().map(|node| &*node.id).collect()
    }

    fn link(doc: &mut Document, from: (&str, &str), to: (&str, &str)) {
        doc.connect(port(from.0, from.1), port(to.0, to.1)).unwrap();
    }

    fn wear(doc: &mut Document, clip: &Graph) -> HashMap<String, String> {
        let ids = doc.refit(clip.clone(), "mix-3", "mix-3").unwrap();
        doc.record_brought("mix-3", &ids);
        ids
    }

    async fn mixes() -> (Document, Graph, Graph) {
        let mut doc = Document::demo().await.unwrap();
        set(&mut doc, "color-2", "hue", json!(0));
        set(
            &mut doc,
            "mix-3",
            "weights",
            json!({"color0": 1, "color1": 3}),
        );
        doc.disconnect(&port("mix-3", "color0"), true).unwrap();
        let red = cut(&doc, &["color-2", "mix-3"]);
        set(&mut doc, "color-2", "hue", json!(240));
        let blue = cut(&doc, &["color-2", "mix-3"]);
        let mut doc = Document::demo().await.unwrap();
        doc.disconnect(&port("mix-3", "color1"), true).unwrap();
        (doc, red, blue)
    }

    #[tokio::test]
    async fn factory_settings_leave_a_node_its_name_cables_and_group() {
        let mut doc = Document::demo().await.unwrap();
        let next = doc.add("mix").unwrap();
        link(&mut doc, ("mix-3", "mixed"), (&next, "color"));
        set(
            &mut doc,
            "mix-3",
            "weights",
            json!({"color0": 3, "color1": 1}),
        );
        doc.open_input(port("mix-3", "color")).unwrap();
        let group = doc.group(&["mix-3".into(), next.clone()], &[], 0).unwrap();
        let before = (wires(&doc), doc.graph.groups.clone());
        assert!(!node(&doc, "mix-3").open.is_empty());
        doc.reset(&["mix-3".into(), next]).unwrap();
        assert_eq!(*node(&doc, "mix-3"), Node::new("mix-3", "mix"));
        assert_eq!((wires(&doc), doc.graph.groups.clone()), before);
        assert_eq!(doc.routes().home("mix-3"), Some(&*group));

        let known = doc.graph.clone();
        assert!(doc.reset(&["mix-3".into(), "gone-9".into()]).is_err());
        assert_eq!(doc.graph, known);
    }

    #[tokio::test]
    async fn numbered_inputs_stay_as_long_as_they_have_a_cable() {
        let mut doc = Document::demo().await.unwrap();
        let id = doc.add("switch").unwrap();
        for _ in 0..3 {
            doc.open_input(port(&id, "case")).unwrap();
        }
        doc.set(&id, Values::from([("chosen".into(), json!("case4"))]))
            .unwrap();
        link(&mut doc, ("color-1", "color"), (&id, "case3"));
        link(&mut doc, ("color-2", "color"), (&id, "case1"));
        let wired = wires(&doc);
        let fresh = doc.add("switch").unwrap();
        let clip = cut(&doc, &[&fresh]);
        doc.reset(std::slice::from_ref(&id)).unwrap();
        let members = |doc: &Document| doc.live.interfaces()[&id].groups["case"].members.clone();
        assert_eq!(members(&doc), ["case0", "case1", "case3"]);
        assert_eq!(wires(&doc), wired);
        doc.open_input(port(&id, "case")).unwrap();
        assert_eq!(members(&doc).last().unwrap(), "case4");
        doc.refit(clip, &fresh, &id).unwrap();
        assert_eq!(members(&doc), ["case0", "case1", "case3"]);
        assert_eq!(wires(&doc), wired);
    }

    #[tokio::test]
    async fn a_variant_changes_a_node_in_its_place_and_brings_its_own_sources() {
        let (mut doc, red, _) = mixes().await;
        let next = doc.add("mix").unwrap();
        link(&mut doc, ("mix-3", "mixed"), (&next, "color"));
        let group = doc.group(&["mix-3".into(), next.clone()], &[], 0).unwrap();
        let ids = wear(&mut doc, &red);
        assert_eq!(ids["mix-3"], "mix-3");
        let new = ids["color-2"].clone();
        assert_eq!(new, "color-6");
        assert_eq!(doc.routes().home(&new), Some(&*group));
        assert_eq!(node(&doc, &new).config["hue"], json!(0));
        let mine: Vec<_> = wires(&doc)
            .into_iter()
            .filter(|wire| wire.contains("mix-3"))
            .collect();
        assert_eq!(
            mine,
            [
                format!("{new}.color > mix-3.color1"),
                format!("{group}/in.Color > mix-3.color0"),
                format!("mix-3.mixed > {next}.color0"),
            ]
        );
        assert_eq!(node(&doc, "mix-3").config["weights"]["color1"], json!(3));
        let known = doc.graph.clone();
        let other = cut(&doc, &["color-1"]);
        assert!(doc.refit(other, "color-1", "mix-3").is_err());
        assert_eq!(doc.graph, known);
    }

    #[tokio::test]
    async fn a_variant_leaves_every_cable_that_is_there() {
        let (_, red, _) = mixes().await;
        let mut doc = Document::demo().await.unwrap();
        let before = (wires(&doc), ids(&doc).len());
        wear(&mut doc, &red);
        assert_eq!((wires(&doc), ids(&doc).len()), before);
        assert_eq!(node(&doc, "mix-3").config["weights"]["color1"], json!(3));
        assert!(doc.untouched().is_empty());
    }

    #[tokio::test]
    async fn the_next_variant_takes_the_place_of_the_last_one() {
        let (mut doc, red, blue) = mixes().await;
        let before = (wires(&doc), ids(&doc).len());
        let plain = cut(&doc, &["mix-3"]);
        let first = wear(&mut doc, &red);
        let old = (doc.graph.clone(), doc.untouched());
        let second = wear(&mut doc, &blue);
        assert_eq!(
            ids(&doc),
            ["color-1", "color-2", "mix-3", &second["color-2"]]
        );
        assert_ne!(first["color-2"], second["color-2"]);
        wear(&mut doc, &plain);
        assert_eq!((wires(&doc), ids(&doc).len()), before);

        doc.commit(old.0).unwrap();
        doc.recall(old.1);
        wear(&mut doc, &blue);
        assert_eq!(ids(&doc).len(), 4);

        let kept = ids(&doc)[3].to_owned();
        set(&mut doc, &kept, "saturation", json!(0));
        wear(&mut doc, &red);
        assert_eq!(ids(&doc).len(), 4);
        doc.disconnect(&port("mix-3", "color1"), true).unwrap();
        let third = wear(&mut doc, &red);
        assert_eq!(ids(&doc).len(), 5);
        let user = doc.add("mix").unwrap();
        link(&mut doc, (&third["color-2"], "color"), (&user, "color"));
        wear(&mut doc, &plain);
        assert!(ids(&doc).contains(&&*third["color-2"]));
        assert!(ids(&doc).contains(&&*kept));
    }

    #[tokio::test]
    async fn a_cable_that_someone_draws_from_a_companion_stays_with_it() {
        let (mut doc, red, _) = mixes().await;
        let plain = cut(&doc, &["mix-3"]);
        let new = wear(&mut doc, &red)["color-2"].clone();
        link(&mut doc, (&new, "color"), ("mix-3", "color"));
        let before = wires(&doc);
        assert!(before.contains(&format!("{new}.color > mix-3.color2")));
        wear(&mut doc, &plain);
        assert_eq!(wires(&doc), before);
    }

    #[tokio::test]
    async fn a_companion_belongs_to_the_node_that_it_came_with() {
        let mut doc = Document::demo().await.unwrap();
        let outer = doc.add("mix").unwrap();
        link(&mut doc, ("mix-3", "mixed"), (&outer, "color"));
        let plain = cut(&doc, &[&outer]);
        let clip = doc.graph.clone();
        let new = doc.paste(clip, None, vec![]).unwrap();
        let brought = BTreeMap::from([("color-1".to_owned(), "mix-3".to_owned())]);
        doc.copy_brought(&brought, &new);
        doc.record_brought(&new[&outer], &new);
        let brought = doc.untouched();
        assert_eq!(brought[&new["color-1"]], new["mix-3"]);
        assert_eq!(brought[&new["mix-3"]], new[&outer]);
        doc.refit(plain, &outer, &new[&outer]).unwrap();
        assert_eq!(doc.graph.nodes.len(), 5);
    }

    #[tokio::test]
    async fn a_companion_stays_while_someone_listens_to_it() {
        let (mut doc, red, _) = mixes().await;
        for (kind, save) in [("sender", true), ("listener", false)] {
            let node = format!(
                "export default {{ settings: {{ on: setting(address('channel:', {{save: {save}}}), 'channel:Beat') }} }}"
            );
            doc.live.register(kind, &node).await.unwrap();
        }
        let mut clip = cut(&doc, &["mix-3"]);
        clip.nodes.push(Node::new("sender-1", "sender"));
        let sender = wear(&mut doc, &clip)["sender-1"].clone();
        let listener = doc.add("listener").unwrap();
        wear(&mut doc, &red);
        assert!(ids(&doc).contains(&&*sender));
        doc.delete(&HashSet::from([listener])).unwrap();
        wear(&mut doc, &red);
        assert!(!ids(&doc).contains(&&*sender));
    }

    #[tokio::test]
    async fn a_group_from_a_variant_goes_with_it_until_someone_changes_it() {
        let (mut doc, red, _) = mixes().await;
        doc.disconnect(&port("mix-3", "color0"), true).unwrap();
        let mut other = Document::demo().await.unwrap();
        let shade = other.add("mix").unwrap();
        link(&mut other, ("color-1", "color"), (&shade, "color"));
        link(&mut other, ("color-2", "color"), (&shade, "color"));
        let group = other
            .group(&["color-1".into(), "color-2".into(), shade], &[], 0)
            .unwrap();
        let mean = other.graph.group(&group).unwrap().outputs[0].clone();
        other
            .connect(port(&group, &mean), port("mix-3", "color0"))
            .unwrap();
        other.disconnect(&port("mix-3", "color1"), true).unwrap();
        let clip = cut(&other, &[&group, "mix-3"]);
        let new = wear(&mut doc, &clip);
        assert_eq!(doc.graph.nodes.len(), 6);
        assert!(doc.graph.group(&new[&group]).is_some());
        wear(&mut doc, &red);
        assert_eq!((doc.graph.nodes.len(), doc.graph.groups.len()), (4, 0));
        let new = wear(&mut doc, &clip);
        doc.rename(&new[&group], "Mine").unwrap();
        wear(&mut doc, &red);
        assert_eq!((doc.graph.nodes.len(), doc.graph.groups.len()), (7, 1));
    }

    #[tokio::test]
    async fn a_reopened_document_still_knows_what_a_variant_brought() {
        let (mut doc, red, blue) = mixes().await;
        let plain = cut(&doc, &["mix-3"]);
        let before = wires(&doc);
        wear(&mut doc, &red);
        let known = doc.untouched();
        let mut next = Document::demo().await.unwrap();
        next.commit(doc.graph.clone()).unwrap();
        next.next_id = doc.next_id;
        next.recall(known);
        wear(&mut next, &plain);
        assert!(wires(&next).iter().all(|wire| before.contains(wire)));
        assert_eq!(ids(&next), ["color-1", "color-2", "mix-3"]);

        let new = wear(&mut doc, &blue);
        set(&mut doc, &new["color-2"], "saturation", json!(0));
        assert!(doc.untouched().is_empty());
    }

    #[tokio::test]
    async fn companions_of_an_added_variant_give_way_too() {
        let (mut doc, red, blue) = mixes().await;
        let ids = doc.paste(red, None, vec![]).unwrap();
        doc.record_brought(&ids["mix-3"], &ids);
        assert_eq!(doc.graph.nodes.len(), 5);
        doc.refit(blue, "mix-3", &ids["mix-3"]).unwrap();
        assert_eq!(doc.graph.nodes.len(), 5);
        assert!(!doc.graph.nodes.iter().any(|n| n.id == ids["color-2"]));
    }
}
