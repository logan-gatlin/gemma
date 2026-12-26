use crate::{common::wire, shown::look};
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
        self.graph.connections = cables.iter().copied().map(wire).collect();
        self.set(json!({}));
    }

    pub fn setting(&self, key: &str) -> &Value {
        self.graph.nodes[0].config.get(key).unwrap_or(&Value::Null)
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

    pub fn grips(&mut self, way: &str) -> Vec<(String, [f64; 2])> {
        fn gather(tree: &Value, way: &str, found: &mut Vec<(String, [f64; 2])>) {
            let hand = tree.get(way);
            let name =
                hand.and_then(|hand| hand[["name", "action"][usize::from(way == "edit")]].as_str());
            let name = name.filter(|name| name.starts_with("$gemma.hand "));
            if let (Some(hand), Some(name)) = (hand, name) {
                let area = &hand["area"];
                let read = |list: &Value| serde_json::from_value(list.clone()).ok();
                let mut spot: [f64; 2] = read(&area["at"]).unwrap_or_default();
                if let Some(line) = area["d"].as_str() {
                    let number = |c: char| c != '-' && c != '.' && !c.is_ascii_digit();
                    let numbers = line.split(number).filter_map(|n| n.parse().ok());
                    let numbers: Vec<f64> = numbers.collect();
                    spot = if line.contains('a') {
                        [numbers[0] + numbers[2], numbers[1]]
                    } else {
                        [0, 1].map(|i| {
                            let along = numbers.iter().skip(i).step_by(2);
                            along.sum::<f64>() / (numbers.len() / 2) as f64
                        })
                    };
                }
                found.push((name.into(), spot));
            }
            match tree {
                Value::Object(map) => map.values().for_each(|value| gather(value, way, found)),
                Value::Array(list) => list.iter().for_each(|value| gather(value, way, found)),
                _ => {}
            }
        }
        let mut found = vec![];
        gather(&self.face(), way, &mut found);
        found
    }

    pub fn act(&mut self, action: &str, event: Value) -> Value {
        let deed = self.live.ui_action(&self.id, action, &event).unwrap();
        self.graph.nodes[0]
            .config
            .retain(|name, _| !deed.free.contains(name));
        let patch = json!(deed.values);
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
