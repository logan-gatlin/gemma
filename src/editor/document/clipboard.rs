use std::collections::{HashMap, HashSet};

use gemma::{Channel, Connection, Endpoint, Graph, RECEIVES, TRANSMITS};
use serde_json::Value;

use super::{Document, GROUP_GONE, NODE_GONE, channels::bring_channels, groups::free_name};

pub fn excerpt(graph: &Graph, cards: &[String], fed: bool) -> (Graph, Vec<Connection>) {
    let inside = cards.iter().flat_map(|id| graph.contents(id));
    let ids: HashSet<_> = cards.iter().map(String::as_str).chain(inside).collect();
    let nodes = graph.nodes.iter();
    let nodes: Vec<_> = nodes.filter(|node| ids.contains(&*node.id)).collect();
    let groups = graph.groups.iter();
    let groups: Vec<_> = groups.filter(|group| ids.contains(&*group.id)).collect();
    let panels = groups.iter().flat_map(|g| [g.inlet(), g.outlet()]);
    let panels: HashSet<_> = panels.collect();
    let copied = |end: &Endpoint| ids.contains(&*end.node) || panels.contains(&end.node);
    let wires = graph.connections.iter();
    let wires = wires.filter(|wire| copied(&wire.to) && (fed || copied(&wire.from)));
    let used: HashSet<_> = nodes.iter().filter_map(|node| node.channel()).collect();
    let channels = graph.channels.iter();
    let channels = channels.filter(|channel| used.contains(&*channel.id));
    let channels = channels.map(|channel| Channel {
        sender: (channel.sender.clone()).filter(|sender| ids.contains(&**sender)),
        ..channel.clone()
    });
    let mut part = Graph {
        channels: channels.collect(),
        connections: wires.cloned().collect(),
        nodes: nodes.iter().copied().cloned().collect(),
        groups: groups.iter().copied().cloned().collect(),
        ..Graph::default()
    };
    let wires = std::mem::take(&mut part.connections).into_iter();
    let (inner, feeds) = wires.partition(|wire| copied(&wire.from));
    part.connections = inner;
    (part, feeds)
}

impl Document {
    pub fn paste(
        &mut self,
        clip: Graph,
        canvas: Option<&str>,
        feeds: Vec<Connection>,
    ) -> Result<HashMap<String, String>, String> {
        let (graph, ids, next_id) = self.merge(self.graph.clone(), clip, None, canvas, feeds)?;
        self.admit(graph)?;
        self.next_id = next_id;
        Ok(ids)
    }

    pub(super) fn merge(
        &self,
        mut graph: Graph,
        clip: Graph,
        seat: Option<(&str, &str)>,
        canvas: Option<&str>,
        feeds: Vec<Connection>,
    ) -> Result<(Graph, HashMap<String, String>, usize), String> {
        let within = clip.routes().map_err(|e| e.to_string())?;
        let mut ids = HashMap::new();
        let mut next_id = self.next_id;
        let known = graph.groups.len();
        let mut fresh = |kind: &str| {
            let id = format!("{kind}-{next_id}");
            next_id += 1;
            id
        };
        let mut top = Vec::new();
        for mut node in clip.nodes {
            if let Some((_, id)) = seat.filter(|(main, _)| *main == node.id) {
                let old = std::mem::replace(&mut node.id, id.to_owned());
                ids.insert(old, id.to_owned());
                let mut nodes = graph.nodes.iter_mut();
                *nodes.find(|node| node.id == id).ok_or(NODE_GONE)? = node;
                continue;
            }
            let id = fresh(&node.kind);
            let old = std::mem::replace(&mut node.id, id.clone());
            if within.home(&old).is_none() {
                top.push(id.clone());
            }
            ids.insert(old, id);
            graph.nodes.push(node);
        }
        for mut group in clip.groups {
            let panels = [group.inlet(), group.outlet()];
            let id = fresh("group");
            let old = std::mem::replace(&mut group.id, id.clone());
            if within.home(&old).is_none() {
                let taken: Vec<_> = graph.groups.iter().map(|group| &group.name).collect();
                group.name = free_name(&group.name, &taken);
                top.push(id.clone());
            }
            ids.extend(panels.into_iter().zip([group.inlet(), group.outlet()]));
            ids.insert(old, id);
            graph.groups.push(group);
        }
        let channels = bring_channels(&mut graph, clip.channels, &ids, || fresh("channel"));
        let new: HashSet<_> = ids.values().collect();
        let nodes = graph.nodes.iter_mut();
        for node in nodes.filter(|node| new.contains(&node.id)) {
            for key in [TRANSMITS, RECEIVES] {
                if let Some(channel) = node.config.get_mut(key) {
                    let new = channel.as_str().and_then(|old| channels.get(old));
                    *channel = new.map_or(Value::Null, |new| new.as_str().into());
                }
            }
        }
        for group in &mut graph.groups[known..] {
            for member in &mut group.members {
                member.clone_from(&ids[member]);
            }
        }
        if let Some(canvas) = canvas {
            let mut around = graph.groups.iter_mut();
            let around = around.find(|group| group.id == canvas);
            around.ok_or(GROUP_GONE)?.members.extend(top);
        }

        let routes = self.routes();
        let there = |end: &Endpoint| {
            self.graph.place(&end.node).is_some() && routes.home(&end.node) == canvas
        };
        let feeds = feeds.into_iter().filter(|wire| there(&wire.from));
        for mut wire in clip.connections.into_iter().chain(feeds) {
            for end in [&mut wire.from, &mut wire.to] {
                if let Some(id) = ids.get(&end.node) {
                    end.node.clone_from(id);
                }
            }
            if seat.is_some_and(|(_, id)| wire.to.node == id) {
                graph.connections.retain(|old| old.to != wire.to);
            }
            graph.connections.push(wire);
        }
        Ok((graph, ids, next_id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gemma::{Shape, Values};
    use serde_json::json;

    fn port(node: &str, port: &str) -> Endpoint {
        Endpoint {
            node: node.into(),
            port: port.into(),
        }
    }

    fn wires(graph: &Graph) -> Vec<String> {
        let wires = graph.connections.iter();
        let mut wires: Vec<_> = wires
            .map(|wire| format!("{} > {}", wire.from, wire.to))
            .collect();
        wires.sort_unstable();
        wires
    }

    fn cut(doc: &Document, cards: &[&str], fed: bool) -> (Graph, Vec<Connection>) {
        let cards: Vec<_> = cards.iter().map(|id| (*id).to_owned()).collect();
        excerpt(&doc.graph, &cards, fed)
    }

    fn sampled(doc: &mut Document, id: &str, output: &str) -> serde_json::Value {
        doc.live.refresh(&[id.to_owned()]).unwrap();
        doc.live.results()[id][output].clone()
    }

    #[tokio::test]
    async fn copies_keep_what_they_share_and_a_duplicate_also_what_feeds_them() {
        let mut doc = Document::demo().await.unwrap();
        doc.set(
            "mix-3",
            Values::from([("weights".into(), json!({"color0":3, "color1":1}))]),
        )
        .unwrap();
        let mean = sampled(&mut doc, "mix-3", "mixed");
        let before = doc.graph.clone();
        let (clip, feeds) = cut(&doc, &["mix-3", "color-1"], false);
        assert_eq!(wires(&clip), ["color-1.color > mix-3.color0"]);
        assert_eq!(
            clip.nodes[1].config["weights"],
            json!({"color0":3, "color1":1})
        );
        assert!(feeds.is_empty());
        let ids = doc.paste(clip, None, feeds).unwrap();
        assert_eq!(ids["color-1"], "color-4");
        assert_eq!(ids["mix-3"], "mix-5");
        assert_eq!(doc.graph.nodes[..3], before.nodes);
        assert_eq!(doc.graph.connections[..2], before.connections);
        assert_eq!(sampled(&mut doc, "mix-5", "mixed"), json!([1, 0.35, 0.25]));

        let (clip, feeds) = cut(&doc, &["mix-3"], true);
        assert!(clip.connections.is_empty());
        assert_eq!(clip.nodes[0].config, before.nodes[2].config);
        assert_eq!(feeds.len(), 2);
        let ids = doc.paste(clip.clone(), None, feeds.clone()).unwrap();
        assert_eq!(ids["mix-3"], "mix-6");
        assert_eq!(sampled(&mut doc, "mix-6", "mixed"), mean);

        doc.delete(&HashSet::from(["color-2".into()])).unwrap();
        doc.paste(clip, None, feeds).unwrap();
        let fed: Vec<_> = wires(&doc.graph)
            .into_iter()
            .filter(|wire| wire.contains("mix-7"))
            .collect();
        assert_eq!(fed, ["color-1.color > mix-7.color0"]);
    }

    #[tokio::test]
    async fn a_group_brings_its_contents_and_can_go_into_another_group() {
        let mut doc = Document::demo().await.unwrap();
        let inner = ["mix-3", "color-2"].map(str::to_owned);
        let inner = doc.group(&inner, &[]).unwrap();
        doc.rename_group(&inner, "Blend").unwrap();
        let outer = doc.group(&["color-1".into(), inner.clone()], &[]).unwrap();
        assert_eq!([&*inner, &*outer], ["group-4", "group-5"]);
        let ends = doc.graph.group(&outer).unwrap().clone();

        let (clip, feeds) = cut(&doc, &[&outer], true);
        assert!(feeds.is_empty());
        let ids = doc.paste(clip.clone(), None, feeds).unwrap();
        let copy = doc.graph.group(&ids[&outer]).unwrap();
        assert_eq!(copy.name, "Group 2");
        assert_eq!((&copy.inputs, &copy.outputs), (&ends.inputs, &ends.outputs));
        assert_eq!(
            copy.members,
            [&ids["color-1"], &ids[&inner]].map(String::as_str)
        );
        assert_eq!(doc.graph.group(&ids[&inner]).unwrap().name, "Blend");
        let new = ids["mix-3"].clone();
        assert_eq!(
            sampled(&mut doc, &new, "mixed"),
            sampled(&mut doc, "mix-3", "mixed")
        );

        let (clip, feeds) = cut(&doc, &[&inner], true);
        assert_eq!(feeds.len(), 1);
        assert_eq!(feeds[0].from, port("color-1", "color"));
        let canvas = ids[&outer].clone();
        let apart = doc
            .paste(clip.clone(), Some(&canvas), feeds.clone())
            .unwrap();
        assert_eq!(doc.routes().home(&apart[&inner]), Some(&*canvas));
        assert_eq!(doc.graph.group(&apart[&inner]).unwrap().name, "Blend 2");
        let into = format!("> {}.", apart[&inner]);
        assert!(!wires(&doc.graph).iter().any(|wire| wire.contains(&into)));
        let beside = doc.paste(clip.clone(), Some(&outer), feeds).unwrap();
        let fed = Connection::new(port("color-1", "color"), port(&beside[&inner], "Color"));
        assert!(
            doc.graph.connections.contains(&fed),
            "{:?}",
            wires(&doc.graph)
        );

        let known = doc.graph.clone();
        assert!(doc.paste(clip.clone(), Some("group-99"), vec![]).is_err());
        let mut broken = clip;
        broken.connections.push(Connection::new(
            port("color-1", "color"),
            port("mix-3", "color5"),
        ));
        assert!(doc.paste(broken, None, vec![]).is_err());
        assert_eq!(doc.graph, known);
        assert_eq!(
            doc.add("number").unwrap(),
            format!("number-{}", doc.next_id - 1)
        );
    }

    #[tokio::test]
    async fn a_card_without_its_source_keeps_the_cable_behind_it() {
        let mut doc = Document::demo().await.unwrap();
        let source = doc.add("toggle").unwrap();
        let hold = doc.add("hold").unwrap();
        let counter = doc.add("counter").unwrap();
        let output = port(&hold, "value");
        doc.connect(port(&source, "on"), output.clone()).unwrap();
        doc.connect(output.clone(), port(&counter, "signal"))
            .unwrap();
        doc.disconnect(&output, true).unwrap();
        assert_eq!(
            doc.live.interfaces()[&hold].outputs["value"],
            Shape::Boolean
        );
        let (clip, _) = cut(&doc, &[&hold, &counter], false);
        let ids = doc.paste(clip.clone(), None, vec![]).unwrap();
        let wire = format!("{}.value > {}.signal", ids[&hold], ids[&counter]);
        assert!(wires(&doc.graph).contains(&wire));
        let mut elsewhere = Document::demo().await.unwrap();
        elsewhere.paste(clip, None, vec![]).unwrap();
        assert_eq!(elsewhere.graph.connections.len(), 3);
    }
}
