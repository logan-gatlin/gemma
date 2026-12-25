use std::{borrow::Cow, collections::HashMap};

use gemma::{Connection, Endpoint, Error, Graph, LiveGraph, Node, Rehearsal, words};
use serde_json::Value;

use super::{Document, Refusal, cut};
use crate::editor::stash::Note;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Loose {
    settings: Vec<Setting>,
    pins: Vec<Endpoint>,
    cables: Vec<Connection>,
}

#[derive(Clone, Debug, PartialEq)]
struct Setting {
    node: String,
    key: String,
    value: Value,
    left: Option<Value>,
}

fn by_id(nodes: &[Node]) -> HashMap<&str, &Node> {
    nodes.iter().map(|node| (&*node.id, node)).collect()
}

pub(super) fn left_out(settings: usize, cables: usize) -> Option<String> {
    let parts = [(settings, "setting"), (cables, "cable")];
    let parts = parts.into_iter().filter(|(count, _)| *count > 0);
    let parts: Vec<_> = parts
        .map(|(count, name)| words::count(count, name))
        .collect();
    let fit = if settings + cables == 1 {
        "fits"
    } else {
        "fit"
    };
    (!parts.is_empty()).then(|| format!("Left out {} that no longer {fit}.", parts.join(" and ")))
}

impl Loose {
    fn between(whole: &Graph, fitted: &Graph) -> Self {
        let mut loose = Self::default();
        let nodes = by_id(&fitted.nodes);
        for node in &whole.nodes {
            let left = nodes[&*node.id];
            for (key, value) in node.config.iter() {
                let now = left.config.get(key);
                if now != Some(value) {
                    loose.settings.push(Setting {
                        node: node.id.clone(),
                        key: key.clone(),
                        value: value.clone(),
                        left: now.cloned(),
                    });
                }
            }
            let pins = node.pinned_inputs.difference(&left.pinned_inputs);
            loose.pins.extend(pins.map(|port| Endpoint {
                node: node.id.clone(),
                port: port.clone(),
            }));
        }
        let feeds: HashMap<_, _> = fitted
            .connections
            .iter()
            .map(|c| (&c.to, &c.from))
            .collect();
        let lost = whole.connections.iter();
        let lost = lost.filter(|wire| feeds.get(&wire.to) != Some(&&wire.from));
        loose.cables = lost.cloned().collect();
        loose
    }

    pub(super) fn keep(&mut self, graph: &Graph) {
        if *self == Self::default() {
            return;
        }
        let nodes = by_id(&graph.nodes);
        self.settings.retain(|setting| {
            let node = nodes.get(&*setting.node);
            node.is_some_and(|node| node.config.get(&setting.key) == setting.left.as_ref())
        });
        self.pins.retain(|pin| nodes.contains_key(&*pin.node));
        let routes = graph.routes().unwrap_or_default();
        self.cables.retain(|wire| {
            let [from, to] = [&wire.from, &wire.to].map(|end| &*end.node);
            graph.place(from).is_some()
                && graph.place(to).is_some()
                && routes.home(from) == routes.home(to)
                && !graph.connections.iter().any(|other| other.to == wire.to)
        });
    }

    pub fn whole<'a>(&self, graph: &'a Graph) -> Cow<'a, Graph> {
        if *self == Self::default() {
            return Cow::Borrowed(graph);
        }
        let mut graph = graph.clone();
        for node in &mut graph.nodes {
            for setting in self
                .settings
                .iter()
                .filter(|setting| setting.node == node.id)
            {
                node.config
                    .insert(setting.key.clone(), setting.value.clone());
            }
            let pins = self.pins.iter().filter(|pin| pin.node == node.id);
            node.pinned_inputs.extend(pins.map(|pin| pin.port.clone()));
        }
        graph.connections.extend(self.cables.iter().cloned());
        Cow::Owned(graph)
    }
}

pub(super) fn trim(live: &mut LiveGraph, node: &mut Node) -> Result<(), Error> {
    for key in live.misfits(&node.kind, &node.config)? {
        node.config.shift_remove(&key);
    }
    Ok(())
}

impl Document {
    pub fn rehearse(&mut self, graph: &mut Graph) -> Result<Rehearsal, Error> {
        for node in &mut graph.nodes {
            trim(&mut self.live, node)?;
        }
        loop {
            match self.live.rehearse(graph) {
                Err(error) => cut(graph, error)?,
                found => return found,
            }
        }
    }

    pub fn fit(&mut self, graph: &Graph) -> Result<Loose, Refusal> {
        self.try_fit(graph)
            .map_err(|error| self.refuse(error, graph))
    }

    fn try_fit(&mut self, graph: &Graph) -> Result<Loose, Error> {
        let known = by_id(&self.graph.nodes);
        let mut fitted = graph.clone();
        for node in &mut fitted.nodes {
            let old = known.get(&*node.id);
            if old.is_none_or(|old| old.kind != node.kind || old.config != node.config) {
                trim(&mut self.live, node)?;
            }
        }
        if self.apply_graph(&mut fitted, false, &[]).is_err() {
            self.apply_graph(&mut fitted, true, &[])?;
        }
        Ok(Loose::between(graph, &self.graph))
    }

    pub fn admit(&mut self, graph: Graph) -> Result<(), Refusal> {
        let loose = self.fit(&graph)?;
        let settings = loose.settings.iter();
        let settings = settings.filter(|setting| setting.left.is_none());
        self.note = left_out(settings.count(), loose.cables.len()).map(Note::from);
        Ok(())
    }

    pub fn recode(&mut self, graph: &Graph) -> Result<(), Error> {
        let whole = self.loose.whole(graph).into_owned();
        self.loose = match self.try_fit(&whole) {
            Err(Error::Graph(_)) => self.try_fit(graph)?,
            fitted => fitted?,
        };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gemma::Values;
    use serde_json::json;

    const WHOLE: &str = r#"export default {
        config: { size: 1, weights: {} },
        inputs: { in: { variadic: "number" } },
        outputs: { sum: number() }, execute: () => ({ sum: 1 }) }"#;
    const HALF: &str = r#"export default {
        config: { size: "big" },
        outputs: { total: number() }, execute: () => ({ total: 1 }) }"#;

    fn port(node: &str, port: &str) -> Endpoint {
        Endpoint {
            node: node.into(),
            port: port.into(),
        }
    }

    fn write(doc: &mut Document, kind: &str, code: &str) -> Graph {
        doc.live.register_at(kind, code, None).unwrap();
        let mut graph = doc.graph.clone();
        let mut nodes = graph.nodes.iter_mut();
        nodes.find(|node| node.id == "sum").unwrap().kind = kind.into();
        doc.recode(&graph).unwrap();
        doc.graph.clone()
    }

    async fn wired() -> Document {
        let mut doc = Document::demo().await.unwrap();
        doc.live.register_at("whole", WHOLE, None).unwrap();
        let graph = json!({
            "nodes": [
                {"id":"a", "kind":"number"}, {"id":"b", "kind":"number"},
                {"id":"sum", "kind":"whole", "pinned_inputs":["in2"],
                 "config":{"size":5, "weights":{"in0":3, "in1":2}}},
                {"id":"end", "kind":"math"}],
            "connections": [
                {"from":{"node":"a", "port":"value"}, "to":{"node":"sum", "port":"in0"}},
                {"from":{"node":"b", "port":"value"}, "to":{"node":"sum", "port":"in1"}},
                {"from":{"node":"sum", "port":"sum"}, "to":{"node":"end", "port":"a"}}]});
        doc.admit(serde_json::from_value(graph).unwrap()).unwrap();
        assert_eq!(doc.note, None);
        doc
    }

    #[tokio::test]
    async fn half_typed_code_costs_nobody_their_work() {
        let mut doc = wired().await;
        let before = doc.graph.clone();
        let half = write(&mut doc, "half", HALF);
        assert!(half.connections.is_empty());
        assert_eq!(half.nodes[2].config.get("size"), None);
        doc.set("a", Values::from([("value".into(), json!(7))]))
            .unwrap();
        write(&mut doc, "still", HALF);
        let mut after = write(&mut doc, "again", WHOLE);
        assert_eq!(after.nodes[0].config["value"], 7);
        after.nodes[0] = before.nodes[0].clone();
        after.nodes[2].kind = "whole".into();
        let by_input = |graph: &mut Graph| {
            let key = |wire: &Connection| (wire.to.node.clone(), wire.to.port.clone());
            graph.connections.sort_by_key(key);
            graph.clone()
        };
        assert_eq!(by_input(&mut after), by_input(&mut before.clone()));
        assert_eq!(doc.loose, Loose::default());
    }

    #[tokio::test]
    async fn what_someone_does_in_the_meantime_stands() {
        let mut doc = wired().await;
        write(&mut doc, "half", HALF);
        doc.connect(port("b", "value"), port("end", "a")).unwrap();
        doc.set("sum", Values::from([("size".into(), json!("small"))]))
            .unwrap();
        doc.disconnect(&port("end", "a"), true).unwrap();
        doc.delete(&["a".to_owned()].into()).unwrap();
        let after = write(&mut doc, "again", WHOLE);
        let wires: Vec<_> = after
            .connections
            .iter()
            .map(|wire| wire.to.to_string())
            .collect();
        assert_eq!(wires, ["sum.in1"]);
        assert_eq!(after.nodes[1].config.get("size"), None);
    }
}
