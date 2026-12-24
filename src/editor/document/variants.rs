use std::collections::{BTreeSet, HashMap, HashSet};

use gemma::{Connection, Endpoint, Graph, InputGroup, Node, NodeGroup, Values};
use serde::{Deserialize, Serialize};

use super::{Document, describe, fit::trim};

pub(super) const MISSING: &str = "That node is gone.";
const BATCHES: usize = 100;

#[derive(Clone)]
pub struct Brought {
    main: String,
    units: Vec<Unit>,
    displaced: Vec<Connection>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Batch {
    main: String,
    cards: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    displaced: Vec<Connection>,
}

#[derive(Clone)]
struct Unit {
    card: String,
    nodes: Vec<Node>,
    groups: Vec<NodeGroup>,
    ends: HashSet<String>,
    fed: Vec<Connection>,
}

impl Unit {
    fn of(graph: &Graph, card: &str) -> Self {
        let contents = graph.contents(card);
        let ids: HashSet<_> = contents.into_iter().chain([card]).collect();
        let nodes = graph.nodes.iter();
        let nodes = nodes.filter(|node| ids.contains(&*node.id)).cloned();
        let groups = graph.groups.iter();
        let groups = groups.filter(|group| ids.contains(&*group.id)).cloned();
        let groups: Vec<_> = groups.collect();
        let panels = groups.iter().flat_map(|g| [g.inlet(), g.outlet()]);
        let ends = ids.iter().map(|id| (*id).to_owned()).chain(panels);
        let ends: HashSet<_> = ends.collect();
        let wires = graph.connections.iter();
        let mut fed: Vec<_> = wires
            .filter(|wire| ends.contains(&wire.to.node))
            .cloned()
            .collect();
        fed.sort_by(|a, b| (&a.to.node, &a.to.port).cmp(&(&b.to.node, &b.to.port)));
        Self {
            card: card.to_owned(),
            nodes: nodes.collect(),
            groups,
            ends,
            fed,
        }
    }

    fn untouched(&self, graph: &Graph) -> bool {
        let now = Self::of(graph, &self.card);
        now.nodes == self.nodes && now.groups == self.groups && now.fed == self.fed
    }
}

fn setup(id: &str, kind: &str) -> Node {
    Node {
        id: id.to_owned(),
        kind: kind.to_owned(),
        config: Values::new(),
        pinned_inputs: Default::default(),
        input_groups: Default::default(),
    }
}

impl Document {
    fn keep_wired(
        &mut self,
        node: &mut Node,
        id: &str,
        wires: &[Connection],
    ) -> Result<(), String> {
        let mut fitted = node.clone();
        trim(&mut self.live, &mut fitted).map_err(describe)?;
        let spec = self.live.preview_node(&fitted, Default::default());
        let spec = spec.map_err(describe)?;
        let old = self.graph.nodes.iter().find(|old| old.id == id);
        let old = old.ok_or(MISSING)?;
        for (prefix, group) in &spec.variadic {
            if group.items.is_none() {
                continue;
            }
            let ends = wires.iter().filter(|wire| wire.to.node == id);
            let numbers = ends.filter_map(|wire| {
                let known = group.members.contains(&wire.to.port);
                let number = wire.to.port.strip_prefix(prefix.as_str())?;
                number.parse::<u32>().ok().filter(|_| !known)
            });
            let mut extra: Vec<_> = numbers.collect::<BTreeSet<_>>().into_iter().collect();
            let Some(&last) = extra.last() else { continue };
            let known: Option<&InputGroup> = old.input_groups.get(prefix);
            let order = known.map_or(&[][..], |known| &known.members);
            extra.sort_by_key(|id| order.iter().position(|other| other == id));
            let sockets = node.input_group(prefix, group.members.len());
            sockets.members.extend(extra);
            let next = known.map_or(0, |known| known.next);
            sockets.next = sockets.next.max(next).max(u64::from(last) + 1);
        }
        Ok(())
    }

    pub fn reset(&mut self, ids: &[String]) -> Result<(), String> {
        let mut graph = self.graph.clone();
        for id in ids {
            let mut nodes = graph.nodes.iter_mut();
            let node = nodes.find(|node| node.id == *id).ok_or(MISSING)?;
            let mut fresh = setup(id, &node.kind);
            self.keep_wired(&mut fresh, id, &graph.connections)?;
            *node = fresh;
        }
        self.commit(graph, true)
    }

    pub fn refit(
        &mut self,
        mut clip: Graph,
        main: &str,
        id: &str,
    ) -> Result<HashMap<String, String>, String> {
        let kind = |graph: &Graph, id: &str| {
            let mut nodes = graph.nodes.iter();
            let node = nodes.find(|node| node.id == id);
            node.map(|node| node.kind.clone()).ok_or(MISSING)
        };
        if kind(&self.graph, id)? != kind(&clip, main)? {
            return Err("This variant belongs to another node.".into());
        }
        let mut graph = self.without_unused(id);
        let brings = |port: &String| {
            let mut wires = clip.connections.iter();
            wires.any(|wire| wire.to.node == main && wire.to.port == *port)
        };
        let here = graph.connections.iter();
        let displaced = here.filter(|wire| wire.to.node == id && brings(&wire.to.port));
        let displaced: Vec<_> = displaced.cloned().collect();
        let mut nodes = clip.nodes.iter_mut();
        let node = nodes.find(|node| node.id == main).ok_or(MISSING)?;
        self.keep_wired(node, id, &graph.connections)?;
        let canvas = self.routes().home(id).map(str::to_owned);
        if !clip.retained_types.contains_key(main)
            && let Some(shape) = graph.retained_types.remove(id)
        {
            clip.retained_types.insert(main.to_owned(), shape);
        }
        let seat = Some((main, id));
        let (graph, ids, next_id) = self.merge(graph, clip, seat, canvas.as_deref(), vec![])?;
        self.admit(graph)?;
        self.next_id = next_id;
        self.record_brought(id, &ids, displaced);
        Ok(ids)
    }

    pub fn record_brought(
        &mut self,
        main: &str,
        ids: &HashMap<String, String>,
        displaced: Vec<Connection>,
    ) {
        let routes = self.routes();
        let home = routes.home(main);
        let cards = ids.values().filter(|id| *id != main);
        let cards = cards.filter(|id| {
            let node = self.graph.nodes.iter().any(|node| node.id == **id);
            (node || self.graph.group(id).is_some()) && routes.home(id) == home
        });
        let units: Vec<_> = cards.map(|id| Unit::of(&self.graph, id)).collect();
        if units.is_empty() {
            return;
        }
        self.brought.push(Brought {
            main: main.to_owned(),
            units,
            displaced,
        });
        let excess = self.brought.len().saturating_sub(BATCHES);
        self.brought.drain(..excess);
    }

    pub fn batches(&self) -> Vec<Batch> {
        let batches = self.brought.iter().filter_map(|batch| {
            let units = batch.units.iter();
            let units = units.filter(|unit| unit.untouched(&self.graph));
            let cards: Vec<_> = units.map(|unit| unit.card.clone()).collect();
            let used = !cards.is_empty() && self.graph.place(&batch.main).is_some();
            used.then(|| Batch {
                main: batch.main.clone(),
                cards,
                displaced: batch.displaced.clone(),
            })
        });
        batches.collect()
    }

    pub fn recall(&mut self, batches: Vec<Batch>) {
        let graph = &self.graph;
        let batches = batches.into_iter().map(|batch| Brought {
            main: batch.main,
            units: (batch.cards.iter())
                .filter(|card| graph.place(card).is_some())
                .map(|card| Unit::of(graph, card))
                .collect(),
            displaced: batch.displaced,
        });
        self.brought = batches.collect();
    }

    fn without_unused(&self, id: &str) -> Graph {
        let routes = self.routes();
        let home = routes.home(id);
        let batches: Vec<_> = self.brought.iter().filter(|b| b.main == id).collect();
        let units = batches.iter().flat_map(|batch| &batch.units);
        let mut units: Vec<_> = units
            .filter(|unit| routes.home(&unit.card) == home && unit.untouched(&self.graph))
            .collect();
        loop {
            let ends: HashSet<_> = units.iter().flat_map(|unit| &unit.ends).collect();
            let wires = self.graph.connections.iter();
            let used = wires.filter(|wire| wire.to.node != id && !ends.contains(&wire.to.node));
            let used: HashSet<_> = used.map(|wire| &wire.from.node).collect();
            let count = units.len();
            units.retain(|unit| !unit.ends.iter().any(|end| used.contains(end)));
            if units.len() == count {
                break;
            }
        }
        let gone: HashSet<_> = units.iter().flat_map(|unit| &unit.ends).collect();
        let mut graph = self.graph.clone();
        graph.nodes.retain(|node| !gone.contains(&node.id));
        graph.groups.retain_mut(|group| {
            group.members.retain(|id| !gone.contains(id));
            !gone.contains(&group.id)
        });
        let ends = |wire: &Connection| [&wire.from, &wire.to].map(|end| gone.contains(&end.node));
        graph.connections.retain(|wire| ends(wire) == [false; 2]);
        let there =
            |end: &Endpoint| graph.place(&end.node).is_some() && routes.home(&end.node) == home;
        let fed_by = |batch: &Brought, to: &Endpoint| {
            let mut wires = self.graph.connections.iter();
            let source = wires
                .find(|wire| wire.to == *to)
                .map(|wire| &wire.from.node);
            source.is_some_and(|source| {
                gone.contains(source) && batch.units.iter().any(|unit| unit.ends.contains(source))
            })
        };
        let back = batches.iter().flat_map(|batch| {
            let wires = batch.displaced.iter();
            wires.filter(|wire| there(&wire.from) && fed_by(batch, &wire.to))
        });
        let back: Vec<_> = back.cloned().collect();
        graph.connections.extend(back);
        graph
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::document::excerpt;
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

    fn cut(doc: &Document, cards: &[&str]) -> Graph {
        let cards: Vec<_> = cards.iter().map(|id| (*id).to_owned()).collect();
        let specs = doc.interfaces(&doc.routes());
        excerpt(
            &doc.graph,
            &specs,
            |kind| doc.live.metadata(kind),
            &cards,
            false,
        )
        .0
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

    async fn mixes() -> (Document, Graph, Graph) {
        let mut doc = Document::demo().await.unwrap();
        set(&mut doc, "color-2", "color", json!([1, 0, 0]));
        set(&mut doc, "mix-3", "weights", json!({"in0": 1, "in1": 3}));
        doc.disconnect(&port("mix-3", "in0"), true).unwrap();
        let red = cut(&doc, &["color-2", "mix-3"]);
        set(&mut doc, "color-2", "color", json!([0, 0, 1]));
        let blue = cut(&doc, &["color-2", "mix-3"]);
        (Document::demo().await.unwrap(), red, blue)
    }

    #[tokio::test]
    async fn factory_settings_leave_a_card_its_name_cables_and_group() {
        let mut doc = Document::demo().await.unwrap();
        let next = doc.add("mix").unwrap();
        link(&mut doc, ("mix-3", "mean"), (&next, "in"));
        set(&mut doc, "mix-3", "weights", json!({"in0": 3, "in1": 1}));
        doc.open_input(port("mix-3", "in")).unwrap();
        let group = doc.group(&["mix-3".into(), next.clone()], &[]).unwrap();
        let before = (wires(&doc), doc.graph.groups.clone());
        assert!(!node(&doc, "mix-3").pinned_inputs.is_empty());
        doc.reset(&["mix-3".into(), next]).unwrap();
        assert_eq!(*node(&doc, "mix-3"), setup("mix-3", "mix"));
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
        doc.set(&id, Values::from([("index".into(), json!("case4"))]))
            .unwrap();
        link(&mut doc, ("color-1", "color"), (&id, "case3"));
        link(&mut doc, ("color-2", "color"), (&id, "case1"));
        let wired = wires(&doc);
        let fresh = doc.add("switch").unwrap();
        let clip = cut(&doc, &[&fresh]);
        doc.reset(std::slice::from_ref(&id)).unwrap();
        let members = |doc: &Document| doc.live.interfaces()[&id].variadic["case"].members.clone();
        assert_eq!(members(&doc), ["case0", "case1", "case3"]);
        assert_eq!(wires(&doc), wired);
        doc.open_input(port(&id, "case")).unwrap();
        assert_eq!(members(&doc).last().unwrap(), "case5");
        doc.refit(clip, &fresh, &id).unwrap();
        assert_eq!(members(&doc), ["case0", "case1", "case3"]);
        assert_eq!(wires(&doc), wired);
    }

    #[tokio::test]
    async fn a_variant_changes_a_card_in_its_place_and_brings_its_own_sources() {
        let (mut doc, red, _) = mixes().await;
        let next = doc.add("mix").unwrap();
        link(&mut doc, ("mix-3", "mean"), (&next, "in"));
        let group = doc.group(&["mix-3".into(), next.clone()], &[]).unwrap();
        let ids = doc.refit(red, "mix-3", "mix-3").unwrap();
        assert_eq!(ids["mix-3"], "mix-3");
        let new = ids["color-2"].clone();
        assert_eq!(new, "color-6");
        assert_eq!(doc.routes().home(&new), Some(&*group));
        assert_eq!(node(&doc, &new).config["color"], json!([1, 0, 0]));
        let mine: Vec<_> = wires(&doc)
            .into_iter()
            .filter(|wire| wire.contains("mix-3"))
            .collect();
        assert_eq!(
            mine,
            [
                format!("{new}.color > mix-3.in1"),
                format!("{group}/in.color > mix-3.in0"),
                format!("mix-3.mean > {next}.in0"),
            ]
        );
        assert_eq!(node(&doc, "mix-3").config["weights"]["in1"], json!(3));
        let known = doc.graph.clone();
        let other = cut(&doc, &["color-1"]);
        assert!(doc.refit(other, "color-1", "mix-3").is_err());
        assert_eq!(doc.graph, known);
    }

    #[tokio::test]
    async fn the_next_variant_takes_the_place_of_the_last_one() {
        let (mut doc, red, blue) = mixes().await;
        let before = (wires(&doc), ids(&doc).len());
        let plain = cut(&doc, &["mix-3"]);
        let first = doc.refit(red.clone(), "mix-3", "mix-3").unwrap();
        assert!(!wires(&doc).contains(&"color-2.color > mix-3.in1".into()));
        let old = doc.graph.clone();
        let second = doc.refit(blue.clone(), "mix-3", "mix-3").unwrap();
        assert_eq!(
            ids(&doc),
            ["color-1", "color-2", "mix-3", &second["color-2"]]
        );
        assert_ne!(first["color-2"], second["color-2"]);
        doc.refit(plain.clone(), "mix-3", "mix-3").unwrap();
        assert_eq!((wires(&doc), ids(&doc).len()), before);

        doc.commit(old, false).unwrap();
        doc.refit(blue.clone(), "mix-3", "mix-3").unwrap();
        assert_eq!(ids(&doc).len(), 4);

        let kept = ids(&doc)[3].to_owned();
        set(&mut doc, &kept, "color", json!([1, 1, 1]));
        let third = doc.refit(red.clone(), "mix-3", "mix-3").unwrap();
        assert_eq!(ids(&doc).len(), 5);
        let user = doc.add("mix").unwrap();
        link(&mut doc, (&third["color-2"], "color"), (&user, "in"));
        doc.refit(plain, "mix-3", "mix-3").unwrap();
        assert!(ids(&doc).contains(&&*third["color-2"]));
        assert!(ids(&doc).contains(&&*kept));
    }

    #[tokio::test]
    async fn a_group_from_a_variant_goes_with_it_until_someone_changes_it() {
        let (mut doc, red, _) = mixes().await;
        let mut other = Document::demo().await.unwrap();
        let shade = other.add("mix").unwrap();
        link(&mut other, ("color-1", "color"), (&shade, "in"));
        link(&mut other, ("color-2", "color"), (&shade, "in"));
        let group = other
            .group(&["color-1".into(), "color-2".into(), shade], &[])
            .unwrap();
        let mean = other.graph.group(&group).unwrap().outputs[0].clone();
        other
            .connect(port(&group, &mean), port("mix-3", "in0"))
            .unwrap();
        other.disconnect(&port("mix-3", "in1"), true).unwrap();
        let clip = cut(&other, &[&group, "mix-3"]);
        let new = doc.refit(clip.clone(), "mix-3", "mix-3").unwrap();
        assert_eq!(doc.graph.nodes.len(), 6);
        assert!(doc.graph.group(&new[&group]).is_some());
        doc.refit(red.clone(), "mix-3", "mix-3").unwrap();
        assert_eq!((doc.graph.nodes.len(), doc.graph.groups.len()), (4, 0));
        let new = doc.refit(clip, "mix-3", "mix-3").unwrap();
        doc.rename_group(&new[&group], "Mine").unwrap();
        doc.refit(red, "mix-3", "mix-3").unwrap();
        assert_eq!((doc.graph.nodes.len(), doc.graph.groups.len()), (7, 1));
    }

    #[tokio::test]
    async fn a_reopened_document_still_knows_what_a_variant_brought() {
        let (mut doc, red, blue) = mixes().await;
        let plain = cut(&doc, &["mix-3"]);
        let before = wires(&doc);
        doc.refit(red, "mix-3", "mix-3").unwrap();
        let known = doc.batches();
        let mut next = Document::demo().await.unwrap();
        next.commit(doc.graph.clone(), false).unwrap();
        next.next_id = doc.next_id;
        next.recall(known);
        next.refit(plain, "mix-3", "mix-3").unwrap();
        assert_eq!(wires(&next), before);

        let new = doc.refit(blue, "mix-3", "mix-3").unwrap();
        set(&mut doc, &new["color-2"], "color", json!([1, 1, 1]));
        assert!(doc.batches().is_empty());
    }

    #[tokio::test]
    async fn companions_of_an_added_variant_give_way_too() {
        let (mut doc, red, blue) = mixes().await;
        let ids = doc.paste(red, None, vec![]).unwrap();
        doc.record_brought(&ids["mix-3"], &ids, vec![]);
        assert_eq!(doc.graph.nodes.len(), 5);
        doc.refit(blue, "mix-3", &ids["mix-3"]).unwrap();
        assert_eq!(doc.graph.nodes.len(), 5);
        assert!(!doc.graph.nodes.iter().any(|n| n.id == ids["color-2"]));
    }
}
