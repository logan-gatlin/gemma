use std::collections::BTreeSet;

use gemma::{Error, Graph, words};

use super::{Document, Refusal};
use crate::editor::stash::Note;

pub(super) fn misfits(count: usize, noun: &str) -> Option<Note> {
    let fit = if count == 1 { "fits" } else { "fit" };
    let said = || format!("{} no longer {fit}.", words::count(count, noun)).into();
    (count > 0).then(said)
}

impl Document {
    fn refused(&self) -> BTreeSet<(String, String)> {
        let nodes = self.live.interfaces().iter();
        let refused = nodes.flat_map(|(id, spec)| spec.refused.keys().map(move |key| (id, key)));
        refused.map(|(id, key)| (id.clone(), key.clone())).collect()
    }

    pub fn fit(&mut self, graph: &Graph) -> Result<(), Refusal> {
        self.recode(graph)
            .map_err(|error| self.refuse(error, graph))
    }

    pub fn admit(&mut self, graph: Graph) -> Result<(), Refusal> {
        let before = self.refused();
        self.fit(&graph)?;
        self.note = misfits(self.refused().difference(&before).count(), "setting");
        Ok(())
    }

    pub fn recode(&mut self, graph: &Graph) -> Result<(), Error> {
        let brought = self.untouched();
        self.apply_graph(&mut graph.clone(), &[], None)?;
        self.recall(brought);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::Fixture;
    use gemma::{Endpoint, Values};
    use serde_json::json;

    const WHOLE: &str = r#"export default class {
        size = 1;
        weights = {};
        static test = 'fields size:number weights:unknown; in size weights in*?:number; out sum:number';
        execute() { return { sum: 1 }; }
    }"#;
    const HALF: &str = r#"export default class {
        size = "big";
        static test = 'fields size:string; in size; out total:number';
        execute() { return { total: 1 }; }
    }"#;

    fn port(node: &str, port: &str) -> Endpoint {
        Endpoint {
            node: node.into(),
            port: port.into(),
        }
    }

    fn write(doc: &mut Document, kind: &str, code: &str) -> Graph {
        doc.live.fixture(kind, code).unwrap();
        let mut graph = doc.graph.clone();
        let mut nodes = graph.nodes.iter_mut();
        nodes.find(|node| node.id == "sum").unwrap().kind = kind.into();
        doc.recode(&graph).unwrap();
        doc.graph.clone()
    }

    async fn wired() -> Document {
        let mut doc = Document::demo().await.unwrap();
        doc.live.fixture("whole", WHOLE).unwrap();
        let graph = json!({"nodes":{
            "a":{"kind":"number"},
            "b":{"kind":"number"},
            "sum":{
                "kind":"whole",
                "inputs":{"in2":null,"in0":"a.value","in1":"b.value"},
                "values":{"size":5,"weights":{"in0":3,"in1":2}}
            },
            "end":{"kind":"math","inputs":{"a":"sum.sum"}}
        }});
        doc.admit(serde_json::from_value(graph).unwrap()).unwrap();
        assert_eq!(doc.note, None);
        doc
    }

    #[tokio::test]
    async fn half_typed_code_costs_nobody_their_work() {
        let mut doc = wired().await;
        let before = doc.graph.clone();
        let half = write(&mut doc, "half", HALF);
        let ends = |graph: &Graph| {
            let wires = graph.connections.iter();
            wires
                .map(|wire| [wire.from.clone(), wire.to.clone()])
                .collect::<Vec<_>>()
        };
        assert_eq!(ends(&half), ends(&before));
        let issues = &doc.misfits(&doc.routes())["sum"];
        assert_eq!(issues.len(), 2);
        assert_eq!(issues["in0"], "half has no input “in0”.");
        assert_eq!(issues["in1"], "half has no input “in1”.");
        let spec = &doc.live.interfaces()["sum"];
        let covered: Vec<_> = spec.unused.iter().map(String::as_str).collect();
        assert_eq!(covered, ["in0", "in1", "in2"]);
        assert_eq!(
            half.nodes[2].config["weights"],
            before.nodes[2].config["weights"]
        );
        assert!(spec.gone.contains("sum"));
        assert_eq!(spec.config["size"], "big");
        doc.set("a", Values::from([("value".into(), json!(7))]))
            .unwrap();
        write(&mut doc, "still", HALF);
        let mut after = write(&mut doc, "again", WHOLE);
        assert_eq!(after.nodes[0].config["value"], 7);
        after.nodes[0] = before.nodes[0].clone();
        after.nodes[2].kind = "whole".into();
        assert_eq!(after, before);
        assert!(doc.misfits(&doc.routes()).is_empty());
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
        assert_eq!(doc.live.interfaces()["sum"].config["size"], 1);
    }
}
