use crate::shown::look;
use gemma::{Engine, Graph, LiveGraph, Values};
use serde_json::{Value, json};

pub struct Hand {
    pub live: LiveGraph,
    pub data: Value,
    graph: Graph,
    id: String,
}

impl Hand {
    pub fn new(engine: Engine, graph: Graph) -> Self {
        let live = engine.live(&graph).unwrap();
        let id = graph.nodes[0].id.clone();
        let data = Value::Null;
        let mut hand = Self {
            live,
            data,
            graph,
            id,
        };
        hand.set(json!({}));
        hand
    }

    pub fn set(&mut self, patch: Value) {
        let patch: Values = serde_json::from_value(patch).unwrap();
        self.graph.nodes[0].config.extend(patch);
        self.live.update(&self.graph).unwrap();
        self.live.refresh(std::slice::from_ref(&self.id)).unwrap();
        assert!(self.live.errors().is_empty(), "{:?}", self.live.errors());
    }

    pub fn wire(&mut self, cables: &[[&str; 4]]) {
        let cable = |&[from, output, to, input]: &[&str; 4]| json!({"from":{"node":from,"port":output},"to":{"node":to,"port":input}});
        let cables: Vec<_> = cables.iter().map(cable).collect();
        self.graph.connections = serde_json::from_value(cables.into()).unwrap();
        self.set(json!({}));
    }

    pub fn setting(&self, key: &str) -> &Value {
        &self.graph.nodes[0].config[key]
    }

    pub fn output(&self, port: &str) -> &Value {
        &self.live.results()[&self.id][port]
    }

    pub fn face(&mut self) -> Value {
        let ids = std::slice::from_ref(&self.id);
        let face = look(&mut self.live, ids, None).displays[&self.id].clone();
        assert!(face["error"].is_null(), "{face}");
        json!(face)
    }

    pub fn grip(&mut self, action: &str) -> Option<[f64; 2]> {
        fn part<'a>(tree: &'a Value, action: &str) -> Option<&'a Value> {
            match tree {
                Value::Object(map) => {
                    if map.get("drag").is_some_and(|drag| drag["name"] == action) {
                        return Some(tree);
                    }
                    map.values().find_map(|value| part(value, action))
                }
                Value::Array(list) => list.iter().find_map(|value| part(value, action)),
                _ => None,
            }
        }
        let face = self.face();
        let inset = &part(&face, action)?["style"]["inset"];
        Some(["left", "top"].map(|side| {
            let text = inset[side].as_str().unwrap();
            text.trim_end_matches("px").parse().unwrap()
        }))
    }

    pub fn act(&mut self, action: &str, event: Value) -> Value {
        let patch = json!(self.live.ui_action(&self.id, action, &event).unwrap());
        self.set(patch.clone());
        patch
    }

    pub fn drag(&mut self, action: &str, [x, y]: [f64; 2], ways: &[[f64; 2]]) -> Value {
        let mut changed = serde_json::Map::new();
        for (i, [dx, dy]) in [[0., 0.]].iter().chain(ways).enumerate() {
            let (x, y, data) = (x + dx, y + dy, &self.data);
            let event =
                json!({"gesture":"drag","begin":i == 0,"data":data,"x":x,"y":y,"dx":dx,"dy":dy});
            changed.append(self.act(action, event).as_object_mut().unwrap());
        }
        changed.into()
    }
}
