use super::*;
use gemma::{LiveGraph, Share};
use serde_json::Value;
use std::{collections::BTreeSet, sync::Arc};

const BORDER: &str = "#border";

#[derive(Clone)]
struct Settings {
    project: Arc<Project>,
    steps: Vec<Value>,
    rate: u32,
}

pub struct Draft {
    settings: Settings,
    scene: Scene,
    files: IndexSet<PathBuf>,
}

#[derive(Clone)]
pub struct Bundle {
    settings: Settings,
    pub files: BTreeMap<String, Arc<Vec<u8>>>,
    pub plan: Value,
    pub release: Option<Arc<Vec<u8>>>,
    pub faults: BTreeMap<String, String>,
}

fn picture_for(group: &str, graph: &Graph, live: &LiveGraph) -> Option<Endpoint> {
    let routes = live.routes();
    let own = |id: &str| routes.owner(id) == group;
    let screen = graph
        .nodes
        .iter()
        .find(|node| own(&node.id) && node.kind == SCREEN);
    let outlet = graph.group(group)?.outlet();
    let target = screen.map(|node| &node.id).unwrap_or(&outlet);
    graph
        .connections
        .iter()
        .filter(|wire| &wire.to.node == target)
        .find_map(|wire| {
            let from = routes.source(&wire.from)?;
            live.interfaces()
                .get(&from.node)?
                .outputs
                .get(&from.port)?
                .may_be_picture()
                .then(|| from.clone())
        })
}

impl Draft {
    pub fn capture(
        group: &str,
        graph: &Graph,
        live: &LiveGraph,
        project: &Arc<Project>,
        path: impl Fn(&str) -> PathBuf,
    ) -> Result<Self, String> {
        gemma::trust::check(&project.root)?;
        let own = |id: &str| live.routes().owner(id) == group;
        let away = Share::Only(BTreeSet::from([group.to_owned()])).away(graph);
        let from = picture_for(group, graph, live);
        let shown = from.map(|end| (end.node, end.port)).unwrap_or_default();
        let mut files = IndexSet::new();
        let mut kinds = IndexMap::new();
        let mut signatures = IndexMap::new();
        let mut names = BTreeMap::new();
        let mut entries = Vec::new();
        let mut needed = BTreeSet::new();
        for step in live.live_steps() {
            let mut step: Value = serde_json::from_slice(step).map_err(|e| e.to_string())?;
            let id = step["id"].as_str().ok_or("Missing node")?.to_owned();
            if own(&id) {
                let kind = step["kind"].as_str().ok_or("Missing kind")?.to_owned();
                let file = path(&kind).real().map_err(|error| error.to_string())?;
                kinds.insert(kind.clone(), files.insert_full(file).0);
                signatures
                    .entry(kind.clone())
                    .or_insert_with(|| (*live.interfaces()[&id].signature).clone());
                let name = step["title"]
                    .as_str()
                    .or_else(|| live.name(&kind))
                    .unwrap_or(&id);
                names.insert(id.clone(), name.to_owned());
                needed.insert(id.clone());
            }
            if let Some(sources) = step["sources"].as_object_mut() {
                sources.retain(|_, source| {
                    let Some(node) = source["node"].as_str() else {
                        return false;
                    };
                    let through = source["via"]
                        .as_array()
                        .is_some_and(|via| via.iter().any(|hop| hop[0] == group));
                    if own(&id) || own(node) || through {
                        needed.insert(node.to_owned());
                        needed.insert(id.clone());
                        return true;
                    }
                    false
                });
            }
            entries.push((id, step));
        }
        entries.retain(|(id, _)| needed.contains(id));
        for (id, step) in &mut entries {
            if own(id) {
                continue;
            }
            kinds.insert(BORDER.into(), files.insert_full(PathBuf::new()).0);
            signatures.insert(BORDER.into(), NodeSignature::default());
            let inputs = step["sources"]
                .as_object()
                .into_iter()
                .flat_map(|map| map.keys())
                .map(|key| (key, &step["interface"]["inputs"][key]))
                .collect::<BTreeMap<_, _>>();
            *step = json!({
                "id": id, "owner": step["owner"], "kind": BORDER, "sources": step["sources"],
                "actual": {}, "typed": {}, "portError": "",
                "interface": {"inputs":inputs, "outputs":step["interface"]["outputs"], "groups":{}, "config":{}, "labels":{"inputs":{}}}
            });
        }
        let (ids, entries): (Vec<_>, Vec<_>) = entries.into_iter().unzip();
        let raw = |value: Value| RawValue::from_string(value.to_string()).expect("scene data");
        let settings = Settings {
            project: project.clone(),
            steps: entries.clone(),
            rate: graph.ticks,
        };
        let scene = Scene {
            name: WHOLE.into(),
            root: project.root.clone(),
            kinds,
            signatures,
            names,
            shown,
            live: vec![
                raw(json!(ids)),
                raw(Value::Array(entries)),
                raw(json!(graph.ticks)),
            ],
            away: Some(away),
            recorded: BTreeMap::new(),
            kept: vec![],
            still: None,
            notes: vec![],
        };
        Ok(Self {
            scene,
            files,
            settings,
        })
    }

    pub fn refresh(&self, bundle: &mut Arc<Bundle>) -> Option<bool> {
        let old = &bundle.settings;
        if !Arc::ptr_eq(&old.project, &self.settings.project)
            || old.rate != self.settings.rate
            || old.steps.len() != self.settings.steps.len()
            || bundle.plan["shown"] != json!(self.scene.shown)
            || bundle.plan["away"] != json!(self.scene.away)
        {
            return None;
        }
        let mut changes = Vec::new();
        for (index, (before, after)) in old.steps.iter().zip(&self.settings.steps).enumerate() {
            if before == after {
                continue;
            }
            let spec = &after["interface"];
            let mut copy = before.clone();
            for field in ["config", "args", "values", "locals"] {
                if let Some(values) = spec[field].as_object() {
                    for (name, value) in values {
                        let old = &copy["interface"][field][name];
                        if old == value {
                            continue;
                        }
                        if !control(old, value) {
                            return None;
                        }
                        copy["interface"][field][name] = value.clone();
                        changes.push((index, field, name, value));
                    }
                }
            }
            if &copy != after {
                return None;
            }
        }
        if changes.is_empty() {
            return Some(false);
        }
        let bundle = Arc::make_mut(bundle);
        for (index, field, name, value) in changes {
            let spec = &mut bundle.plan["live"][1][index]["interface"];
            spec[field][name] = value.clone();
            if field == "config" {
                for key in ["args", "values", "locals"] {
                    if spec[key].get(name).is_some() {
                        spec[key][name] = value.clone();
                    }
                }
            }
        }
        bundle.settings = self.settings.clone();
        Some(true)
    }

    pub fn build(self) -> Result<Bundle, String> {
        self.pack().map_err(|error| error.to_string())
    }

    fn pack(self) -> Result<Bundle, Failure> {
        let root = dirs::cache_dir().ok_or("No cache folder")?.join("gemma");
        fs::create_dir_all(&root)?;
        let folder = tempfile::tempdir_in(root)?;
        let here = folder.path().real()?;
        let out = here.join(READY);
        let scene = self.scene;
        let order = Order {
            program: std::env::current_exe()?,
            sources: here.join("src"),
            libraries: libraries().ok_or("The libraries of Gemma are missing.")?,
            linked: linked(&scene.root),
            out: out.clone(),
            prelude: embedded_prelude(),
            files: self
                .files
                .into_iter()
                .map(|file| {
                    if file.as_os_str().is_empty() {
                        here.join("page/border.ts")
                    } else {
                        file
                    }
                })
                .collect(),
            scenes: std::slice::from_ref(&scene),
        };
        let made = pack(&order, Kit::shipped(), &here)?;
        let mut files = BTreeMap::new();
        for (name, _) in made.sizes {
            let bytes = fs::read(out.join(&name))?;
            files.insert(name, Arc::new(bytes));
        }
        let mut plan: Value = serde_json::from_slice(&files["scene.json"])?;
        plan["names"] = json!(scene.names);
        plan["gl"]["words"] = match words(&made.plains[WHOLE]) {
            Ok((words, _)) => {
                let data = serde_json::to_vec(&words)?;
                let name = format!("words-{}.json", mark(&data));
                files.insert(name.clone(), Arc::new(data));
                json!(name)
            }
            Err(_) => Value::Null,
        };
        files.insert("scene.json".into(), Arc::new(serde_json::to_vec(&plan)?));
        let mut faults = BTreeMap::new();
        if let Some(reasons) = plan["unavailable"].as_object() {
            for (id, reason) in reasons {
                if let (Some(name), Some(why)) = (scene.names.get(id), reason.as_str()) {
                    faults.insert(id.clone(), format!("{name} can't run in a browser. {why}."));
                }
            }
        }
        Ok(Bundle {
            settings: self.settings,
            release: files.remove("release.bin"),
            files,
            plan,
            faults,
        })
    }
}

fn control(old: &Value, next: &Value) -> bool {
    match (old, next) {
        (Value::Bool(_), Value::Bool(_)) | (Value::Number(_), Value::Number(_)) => true,
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a == b || control(a, b))
        }
        _ => false,
    }
}
