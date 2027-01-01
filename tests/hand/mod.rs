use crate::{common::wire, shown::look};
use gemma::{Engine, Graph, LiveGraph, Values};
use serde_json::{Value, json};

pub fn controls<'a>(tree: &'a Value, way: &str) -> Vec<(&'a str, &'a Value)> {
    fn gather<'a>(tree: &'a Value, way: &str, found: &mut Vec<(&'a str, &'a Value)>) {
        let key = if way == "edit" { "action" } else { "name" };
        if let Some(hand) = tree.get(way)
            && let Some(name) = hand[key].as_str()
            && name.starts_with("$gemma.hand ")
        {
            found.push((name, hand));
        }
        match tree {
            Value::Object(map) => map.values().for_each(|value| gather(value, way, found)),
            Value::Array(list) => list.iter().for_each(|value| gather(value, way, found)),
            _ => {}
        }
    }
    let mut found = vec![];
    gather(tree, way, &mut found);
    found
}

pub struct Hand {
    pub live: LiveGraph,
    graph: Graph,
    id: String,
}

impl Hand {
    pub fn new(engine: Engine, graph: Graph) -> Self {
        let live = engine.live(&graph).unwrap();
        let id = graph.nodes[0].id.clone();
        let mut hand = Self { live, graph, id };
        hand.set(json!({}));
        hand
    }

    pub fn set(&mut self, patch: Value) {
        let patch: Values = serde_json::from_value(patch).unwrap();
        let node = &mut self.graph.nodes[0];
        let kind = self.live.metadata(&node.kind).unwrap();
        for (key, value) in patch {
            if kind.args.contains_key(&key) {
                node.args.insert(key, value);
            } else {
                node.config.insert(key, value);
            }
        }
        self.live.update(&self.graph).unwrap();
        self.live.refresh(std::slice::from_ref(&self.id)).unwrap();
        assert!(self.live.errors().is_empty(), "{:?}", self.live.errors());
    }

    pub fn wire(&mut self, cables: &[[&str; 4]]) {
        self.graph.connections = cables.iter().copied().map(wire).collect();
        self.set(json!({}));
    }

    pub fn saved(&self, key: &str) -> &Value {
        self.graph.nodes[0].saved(key).unwrap_or(&Value::Null)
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

    pub fn pull(&mut self, grip: usize, ways: &[[f64; 2]]) -> Value {
        let (name, at) = &self.grips("drag")[grip];
        self.drag(name, *at, ways)
    }

    pub fn grips(&mut self, way: &str) -> Vec<(String, [f64; 2])> {
        controls(&self.face(), way)
            .into_iter()
            .map(|(name, hand)| {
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
                (name.into(), spot)
            })
            .collect()
    }

    pub fn act(&mut self, action: &str, event: Value) -> Value {
        let deed = self.live.ui_action(&self.id, action, &event).unwrap();
        let node = &mut self.graph.nodes[0];
        for name in deed.free {
            node.args.shift_remove(&name);
            node.config.shift_remove(&name);
        }
        let patch = json!(deed.values);
        self.set(patch.clone());
        patch
    }

    pub fn drag(&mut self, action: &str, [x, y]: [f64; 2], ways: &[[f64; 2]]) -> Value {
        let mut changed = serde_json::Map::new();
        for (i, [dx, dy]) in [[0., 0.]].iter().chain(ways).enumerate() {
            let (x, y) = (x + dx, y + dy);
            let event = json!({"gesture":"drag","begin":i == 0,"x":x,"y":y,"dx":dx,"dy":dy});
            changed.append(self.act(action, event).as_object_mut().unwrap());
        }
        changed.into()
    }

    pub fn bring(&mut self, key: &str, to: &Value) {
        for _ in 0..40 {
            if self.saved(key) == to {
                return;
            }
            let mut handles = vec![];
            for way in ["drag", "press", "rightPress"] {
                let face = self.face();
                let areas = controls(&face, way);
                let areas = areas.iter().map(|(_, hand)| hand["area"].clone());
                let areas: Vec<_> = areas.collect();
                for ((name, at), area) in self.grips(way).into_iter().zip(areas) {
                    let Ok([wide, high]) = serde_json::from_value::<[f64; 2]>(area["size"].clone())
                    else {
                        continue;
                    };
                    let grid = (0..81).map(|i| {
                        [wide, high]
                            .map(|n: f64| n / 18.)
                            .into_iter()
                            .zip([i % 9, i / 9])
                            .map(|(half, n)| half * f64::from(2 * n + 1))
                            .collect()
                    });
                    let spots: Vec<Vec<f64>> = match area["d"].is_string() {
                        true => vec![at.to_vec()],
                        false => grid.collect(),
                    };
                    let handle = json!({"name": name, "spots": spots, "drags": way == "drag",
                        "low": [-36, -36], "high": [wide + 36., high + 36.], "size": [wide, high]});
                    handles.push((way, name, handle));
                }
            }
            let told: Vec<_> = handles.iter().map(|(.., handle)| handle).collect();
            let aim = json!({"to": to, "handles": told, "zoom": 1, "beyond": 36});
            let name = handles[0].1.clone();
            let aimed = self.live.aim(&self.id, key, &aim, Some(&name)).unwrap();
            let best = aimed.best.expect("a control that helps");
            assert!(best.off < aimed.was, "{} is stuck", self.saved(key));
            let (way, name, _) = &handles[best.at];
            let ([x, y], [dx, dy]) = (best.press, best.way);
            match *way {
                "drag" => drop(self.drag(name, [x, y], &[[dx, dy]])),
                way => {
                    self.act(name, json!({"gesture":way,"begin":true,"x":x,"y":y}));
                }
            }
        }
        panic!("{key} ended at {}", self.saved(key));
    }
}
