use crate::saving::Failure;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs, mem,
    path::{Path, PathBuf},
};

pub const SIZE: (u32, u32) = (1020, 680);
const SHARED: &str = "libraries/core/demos";
const WORLD: &str = "world.wgsl";

pub struct Parts<'a> {
    own: BTreeMap<String, Value>,
    variants: &'a BTreeMap<String, PathBuf>,
    folders: [PathBuf; 2],
}

pub fn variants(root: &Path) -> BTreeMap<String, PathBuf> {
    let place = root.join("libraries/*/variants/*/*");
    let folders = glob::glob(&place.to_string_lossy()).into_iter().flatten();
    let named = |folder: PathBuf| {
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        (name.into_owned(), folder)
    };
    folders.flatten().map(named).collect()
}

impl<'a> Parts<'a> {
    pub fn new(
        root: &Path,
        folder: &Path,
        own: BTreeMap<String, Value>,
        variants: &'a BTreeMap<String, PathBuf>,
    ) -> Self {
        Self {
            own,
            variants,
            folders: [folder.into(), root.join(SHARED)],
        }
    }

    fn read(&self, name: &str) -> Result<String, Failure> {
        let file = self.folders.iter().map(|folder| folder.join(name));
        let file = file.into_iter().find(|file| file.exists());
        Ok(fs::read_to_string(
            file.ok_or_else(|| format!("There is no {name}."))?,
        )?)
    }

    fn setup(&self, name: &str) -> Result<Option<Value>, Failure> {
        let file = self.variants.get(name).map(|at| at.join("setup.json"));
        let text = file.map(fs::read).transpose()?;
        Ok(text.map(|text| serde_json::from_slice(&text)).transpose()?)
    }

    pub fn fill(&self, value: &mut Value) -> Result<(), Failure> {
        let named = |value: Option<&Value>| {
            Some(value?.as_str()?.strip_prefix('@')?.to_owned()).filter(|name| !name.contains('#'))
        };
        if let Some(name) = named(value.get("node")) {
            if let Some(part) = self.own.get(&name) {
                let given = mem::replace(value, part.clone());
                if let Some(port) = given.get("port") {
                    value["port"] = port.clone();
                }
                adjust(value, &given);
                return self.fill(value);
            }
            if let Some(setup) = self.setup(&name)? {
                unfold(value, &setup);
            } else {
                let source = self.read(&format!("{name}.wgsl"))? + &self.read(WORLD)?;
                value["node"] = "shader".into();
                value["port"] = "image".into();
                value["config"] = json!({ "source": source, "size": SIZE, "resize": true });
            }
        } else if let Some(name) = named(value.get("source")) {
            value["source"] = match self.setup(&name)? {
                Some(setup) => {
                    node(&setup["workspace"]["graph"], &setup["main"])["config"]["source"].clone()
                }
                None => self.read(&format!("{name}.wgsl"))?.into(),
            };
        }
        match value {
            Value::Object(fields) => fields.values_mut().try_for_each(|value| self.fill(value)),
            Value::Array(items) => items.iter_mut().try_for_each(|item| self.fill(item)),
            _ => Ok(()),
        }
    }
}

fn adjust(value: &mut Value, given: &Value) {
    for (key, own) in given["config"].as_object().into_iter().flatten() {
        value["config"][key] = own.clone();
    }
}

fn unfold(value: &mut Value, setup: &Value) {
    let graph = &setup["workspace"]["graph"];
    let given = value["inputs"].take();
    let given = given.as_object().into_iter().flatten();
    let given: BTreeMap<&str, &Value> = given.map(|(key, value)| (&**key, value)).collect();
    let main = setup["main"].as_str().unwrap_or_default();
    let port = value["port"].as_str().unwrap_or("value");
    let (node, port) = port.split_once('.').unwrap_or((main, port));
    let mut made = part(graph, node, main, &given);
    made["port"] = port.into();
    adjust(&mut made, value);
    *value = made;
}

fn list<'a>(graph: &'a Value, name: &str) -> impl Iterator<Item = &'a Value> {
    graph[name].as_array().into_iter().flatten()
}

fn node<'a>(graph: &'a Value, id: &Value) -> &'a Value {
    let node = list(graph, "nodes").find(|node| node["id"] == *id);
    node.unwrap_or(&Value::Null)
}

fn part(graph: &Value, id: &str, main: &str, given: &BTreeMap<&str, &Value>) -> Value {
    let node = node(graph, &id.into());
    let mut inputs = json!({});
    for cable in list(graph, "connections").filter(|cable| cable["to"]["node"] == id) {
        let from = &cable["from"];
        let mut feed = part(
            graph,
            from["node"].as_str().unwrap_or_default(),
            main,
            given,
        );
        feed["port"] = from["port"].clone();
        inputs[cable["to"]["port"].as_str().unwrap_or_default()] = feed;
    }
    for (key, value) in given {
        let (node, port) = key.split_once('.').unwrap_or((main, key));
        if node == id {
            inputs[port] = (*value).clone();
        }
    }
    json!({ "node": node["kind"], "config": node["config"], "inputs": inputs })
}
