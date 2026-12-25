use super::{
    Options, file,
    parts::{Parts, variants},
};
use crate::{
    editor::{OWN_NODES, own_kind},
    saving::Failure,
    windows::Monitor,
};
use gemma::{Channel, Connection, Endpoint, Graph, Node, Project, Values};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fmt, fs, io,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Scene {
    pub name: String,
    pub file: PathBuf,
    pub workspace: String,
    pub subject: String,
    pub config: Values,
    pub lit: bool,
    pub busy: bool,
    pub at: f64,
    pub item: usize,
    pub monitors: Vec<Monitor>,
    pub open: Option<String>,
    pub zoom: f32,
    #[serde(skip)]
    pub module: Option<PathBuf>,
    #[serde(skip)]
    pub error: Option<String>,
}

const SUBJECT: &str = "subject";

const GROUPS: &str = include_str!("groups.json");
const GROUP: &str = "group";
const GROUP_CARDS: [(&str, &str); 6] = [
    (DEFAULT, "group-1"),
    ("wired", "group-6"),
    ("long", "group-22"),
    ("empty", "group-24"),
    ("inputs", "group-22/in"),
    ("outputs", "group-22/out"),
];

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct State {
    pub config: Values,
    pub inputs: IndexMap<String, Source>,
    pub lit: bool,
    pub busy: bool,
    pub at: Option<f64>,
    pub module: Option<PathBuf>,
    pub error: Option<String>,
    pub item: usize,
    pub monitors: Vec<Monitor>,
    pub open: Option<String>,
    #[serde(skip)]
    card: Option<&'static str>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Source {
    Boolean(bool),
    Number(f64),
    Text(String),
    Color([f64; 3]),
    Node(Feed),
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Feed {
    node: String,
    #[serde(default)]
    port: Option<String>,
    #[serde(default)]
    config: Values,
    #[serde(default)]
    inputs: IndexMap<String, Source>,
}

type States = IndexMap<String, State>;

struct Entry {
    own: bool,
    kind: String,
    demo: PathBuf,
    label: String,
    title: Option<String>,
    states: States,
}

pub struct Showcase {
    root: PathBuf,
    pub variants: BTreeMap<String, PathBuf>,
    entries: Vec<Entry>,
}

pub fn library(scenes: &[Scene]) -> io::Result<TempDir> {
    let library = tempfile::tempdir()?;
    let folder = library.path().join(OWN_NODES);
    fs::create_dir(&folder)?;
    for scene in scenes {
        if let Some(module) = &scene.module {
            let source = format!("export {{ default }} from {};\n", json!(module));
            fs::write(folder.join(format!("{}.js", scene.name)), source)?;
        }
    }
    Ok(library)
}

impl fmt::Display for Showcase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for entry in self.own() {
            let states: Vec<_> = entry.states.keys().map(String::as_str).collect();
            let title = entry.title.as_deref().unwrap_or("?");
            writeln!(f, "{} ({title}): {}", entry.label, states.join(", "))?;
        }
        Ok(())
    }
}

const DEFAULT: &str = "default";

fn read_states(
    root: &Path,
    path: &Path,
    variants: &BTreeMap<String, PathBuf>,
) -> Result<IndexMap<String, States>, Failure> {
    let text = match fs::read(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(IndexMap::new()),
        text => text?,
    };
    let mut states: Value = serde_json::from_slice(&text)?;
    let own = states
        .as_object_mut()
        .and_then(|all| all.shift_remove("parts"));
    let own = own.map(serde_json::from_value).transpose()?;
    let folder = path.with_file_name("demos");
    Parts::new(root, &folder, own.unwrap_or_default(), variants).fill(&mut states)?;
    Ok(serde_json::from_value(states)?)
}

fn title(path: &Path) -> Option<String> {
    let source = fs::read_to_string(path).ok()?;
    let pattern = regex::Regex::new(r#"\bname:\s*"([^"]+)""#).unwrap();
    Some(pattern.captures(&source)?[1].to_owned())
}

impl Showcase {
    pub fn open(root: &Path) -> Result<Self, String> {
        let project = Project::open(root)?;
        let variants = variants(&project.root);
        let mut entries: Vec<Entry> = vec![];
        let mut add = |nodes: &BTreeMap<String, PathBuf>,
                       prefix: &str,
                       file: PathBuf,
                       own: bool| {
            let mut states = if own {
                read_states(&project.root, &file, &variants)
                    .map_err(|error| format!("{}: {error}", file.display()))?
            } else {
                IndexMap::new()
            };
            for (stem, path) in nodes {
                let saved = states.shift_remove(stem).unwrap_or_default();
                if let Some(bad) = saved.keys().find(|name| {
                    name.is_empty()
                        || !name
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || "-_".contains(c))
                }) {
                    return Err(format!(
                        "{}: {stem} has a state {bad:?}. Use letters, digits, - and _.",
                        file.display()
                    ));
                }
                let mut states = States::new();
                states.insert(DEFAULT.into(), State::default());
                states.extend(saved);
                entries.push(Entry {
                    own,
                    kind: format!("{prefix}{stem}"),
                    demo: file.with_file_name("demos").join(format!("{stem}.json")),
                    label: stem.clone(),
                    title: title(path),
                    states,
                });
            }
            match states.keys().next() {
                Some(unknown) => Err(format!("{}: there is no node {unknown:?}", file.display())),
                None => Ok(()),
            }
        };
        for package in project.packages.values() {
            let prefix = format!("{}#", package.name);
            let file = package.dir.join("shots.json");
            add(&package.nodes, &prefix, file, package.editable)?;
        }
        let own = project.nodes.iter().filter(|(kind, _)| !kind.contains('#'));
        let own = own.map(|(k, v)| (k.clone(), v.clone())).collect();
        add(&own, "", project.root.join("nodes/shots.json"), true)?;

        let mut samples: Value = serde_json::from_str(GROUPS).map_err(|e| e.to_string())?;
        let samples = serde_json::from_value(samples["graph"].take());
        let samples: Graph = samples.map_err(|e| e.to_string())?;
        let known = |node: &Node| {
            let mut own = entries.iter().filter(|entry| entry.own);
            own.any(|entry| entry.kind == node.kind)
        };
        if samples.nodes.iter().all(known) {
            let card = |(name, card): (&str, _)| {
                let state = State {
                    card: Some(card),
                    ..State::default()
                };
                (name.to_owned(), state)
            };
            entries.push(Entry {
                own: true,
                kind: GROUP.into(),
                demo: PathBuf::new(),
                label: GROUP.into(),
                title: Some("Group".into()),
                states: GROUP_CARDS.map(card).into(),
            });
        }

        entries.sort_by_key(|entry| !entry.own);
        let labels: Vec<_> = entries.iter().map(|e| (e.own, e.label.clone())).collect();
        for entry in &mut entries {
            let same = |(own, label): &&(bool, String)| *label == entry.label && *own >= entry.own;
            if labels.iter().filter(same).count() > 1 {
                entry.label = entry.kind.trim_start_matches('@').replace(['/', '#'], "-");
            }
        }
        Ok(Self {
            root: project.root.clone(),
            variants,
            entries,
        })
    }

    fn own(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(|entry| entry.own)
    }

    fn find(&self, name: &str) -> Result<&Entry, String> {
        let exact = |entry: &&Entry| entry.kind == name || entry.label == name;
        if let Some(entry) = self.entries.iter().find(exact) {
            return Ok(entry);
        }
        let lower = name.to_lowercase();
        let titled = |entry: &&Entry| {
            let title = entry.title.as_deref().unwrap_or_default();
            title.to_lowercase() == lower
        };
        let found: Vec<_> = self.entries.iter().filter(titled).collect();
        match found[..] {
            [entry] => return Ok(entry),
            [entry, next, ..] if entry.own && !next.own => return Ok(entry),
            _ => {}
        }
        let near: Vec<_> = if found.is_empty() {
            self.entries
                .iter()
                .map(|entry| entry.label.as_str())
                .collect()
        } else {
            found.iter().map(|entry| entry.label.as_str()).collect()
        };
        Err(format!(
            "There is {} node {name:?}. Use one of: {}",
            if found.is_empty() {
                "no"
            } else {
                "more than one"
            },
            near.join(", ")
        ))
    }

    pub fn demo(&self, name: &str) -> Result<PathBuf, String> {
        Ok(self.find(name)?.demo.clone())
    }

    pub fn demos(&self) -> Vec<PathBuf> {
        let nodes = self.own().map(|entry| entry.demo.clone());
        let variants = self
            .variants
            .values()
            .map(|folder| folder.join("demo.json"));
        nodes
            .chain(variants)
            .filter(|file| file.is_file())
            .collect()
    }

    pub fn graph(&self, feed: &Feed) -> Result<(Graph, Endpoint), String> {
        let mut plan = Plan::new(self);
        plan.known = Some(vec![]);
        let from = plan.source(feed, [0., 0.])?;
        Ok((plan.graph, from))
    }

    pub(super) fn scenes(&self, options: &Options, out: &Path) -> Result<Vec<Scene>, String> {
        let entries = if options.nodes.is_empty() {
            if options.custom.is_some() {
                return Err("--set and --input need the name of a node".into());
            }
            self.own().collect()
        } else {
            let mut entries: Vec<&Entry> = vec![];
            for name in &options.nodes {
                let entry = self.find(name)?;
                if !entries.iter().any(|other| other.kind == entry.kind) {
                    entries.push(entry);
                }
            }
            entries
        };
        let mut scenes = vec![];
        for entry in &entries {
            let mut add = |name: &str, state: &State| {
                let name = if name == DEFAULT {
                    entry.label.clone()
                } else {
                    format!("{}.{name}", entry.label)
                };
                let at = options.at.or(state.at).unwrap_or(0.);
                if !(0. ..=3600.).contains(&at) {
                    return Err(format!("{name}: at must be from 0 to 3600 seconds"));
                }
                let module = state.module.as_ref().map(|path| self.root.join(path));
                if let Some(path) = module.as_ref().filter(|path| !path.is_file()) {
                    return Err(format!("{name}: there is no module {}", path.display()));
                }
                let kind = match module {
                    Some(_) => &own_kind(&name),
                    None => &entry.kind,
                };
                scenes.push(Scene {
                    file: file(out, &name),
                    subject: state.card.unwrap_or(SUBJECT).to_owned(),
                    workspace: self
                        .workspace(kind, state)
                        .map_err(|e| format!("{name}: {e}"))?,
                    config: state.config.clone(),
                    lit: state.lit,
                    busy: state.busy,
                    at,
                    item: state.item,
                    monitors: state.monitors.clone(),
                    open: state.open.clone(),
                    zoom: options.zoom.unwrap_or(2.),
                    module,
                    error: state.error.clone(),
                    name,
                });
                Ok(())
            };
            if let Some(custom) = &options.custom {
                if entry.kind == GROUP {
                    return Err("--set and --input need a node of a library".into());
                }
                add("custom", custom)?;
                continue;
            }
            for (name, state) in &entry.states {
                if options.states.is_empty() || options.states.contains(name) {
                    add(name, state)?;
                }
            }
        }
        for state in &options.states {
            if !entries.iter().any(|entry| entry.states.contains_key(state)) {
                let known: Vec<_> = entries
                    .iter()
                    .flat_map(|entry| entry.states.keys().map(String::as_str))
                    .collect();
                return Err(format!(
                    "There is no state {state:?}. Use one of: {}",
                    known.join(", ")
                ));
            }
        }
        Ok(scenes)
    }

    fn workspace(&self, kind: &str, state: &State) -> Result<String, String> {
        if state.card.is_some() {
            return Ok(GROUPS.into());
        }
        let mut plan = Plan::new(self);
        plan.positions.insert(SUBJECT.into(), [0., 0.]);
        plan.graph.nodes.push(Node {
            id: SUBJECT.into(),
            kind: kind.into(),
            name: None,
            config: state.config.clone().into(),
            pinned_inputs: Default::default(),
            input_groups: Default::default(),
        });
        plan.feed(SUBJECT, &state.inputs, [0., 0.])?;
        let order: Vec<_> = plan.graph.nodes.iter().map(|node| &node.id).collect();
        let workspace = json!({
            "graph": plan.graph,
            "layout": { "positions": plan.positions, "order": order },
        });
        Ok(workspace.to_string())
    }
}

fn color([r, g, b]: [f64; 3]) -> Values {
    let value = r.max(g).max(b);
    let range = value - r.min(g).min(b);
    let sector = match value {
        _ if range == 0. => 0.,
        _ if value == r => (g - b) / range,
        _ if value == g => 2. + (b - r) / range,
        _ => 4. + (r - g) / range,
    };
    let saturation = if range == 0. { 0. } else { range / value };
    [
        ("hue", 60. * sector),
        ("saturation", saturation),
        ("brightness", value),
    ]
    .map(|(key, n)| (key.into(), json!(n)))
    .into()
}

struct Plan<'a> {
    showcase: &'a Showcase,
    graph: Graph,
    positions: BTreeMap<String, [f64; 2]>,
    known: Option<Vec<(Feed, String)>>,
}

impl<'a> Plan<'a> {
    const COLUMN: f64 = 900.;
    const ROW: f64 = 60.;

    fn new(showcase: &'a Showcase) -> Self {
        Self {
            showcase,
            graph: Graph::default(),
            positions: BTreeMap::new(),
            known: None,
        }
    }

    fn source(&mut self, feed: &Feed, at: [f64; 2]) -> Result<Endpoint, String> {
        let port = feed.port.clone().unwrap_or_else(|| "value".into());
        let same = |(known, _): &&(Feed, String)| {
            (&known.node, &known.config, &known.inputs) == (&feed.node, &feed.config, &feed.inputs)
        };
        if let Some((_, node)) = self.known.iter().flatten().find(same) {
            let node = node.clone();
            return Ok(Endpoint { node, port });
        }
        let node = format!("source{}", self.graph.nodes.len());
        self.graph.nodes.push(Node {
            id: node.clone(),
            kind: self.showcase.find(&feed.node)?.kind.clone(),
            name: None,
            config: feed.config.clone().into(),
            pinned_inputs: Default::default(),
            input_groups: Default::default(),
        });
        self.positions.insert(node.clone(), at);
        if let Some(known) = &mut self.known {
            known.push((feed.clone(), node.clone()));
        }
        self.feed(&node, &feed.inputs, at)?;
        Ok(Endpoint { node, port })
    }

    fn feed(
        &mut self,
        node: &str,
        inputs: &IndexMap<String, Source>,
        [x, y]: [f64; 2],
    ) -> Result<(), String> {
        for (i, (port, source)) in inputs.iter().enumerate() {
            let at = [x - Self::COLUMN, y + i as f64 * Self::ROW];
            let basic = |name: &str, key: &str, value: Value| Feed {
                node: name.into(),
                port: Some(key.into()),
                config: Values::from([(key.into(), value)]),
                inputs: IndexMap::new(),
            };
            let feed = match source {
                Source::Boolean(on) => basic("@gemma/basics#toggle", "on", json!(on)),
                Source::Number(n) => basic("@gemma/basics#number", "value", json!(n)),
                Source::Text(text) => basic("@gemma/basics#text", "text", json!(text)),
                Source::Color(rgb) => Feed {
                    node: "@gemma/graphics#color".into(),
                    port: Some("color".into()),
                    config: color(*rgb),
                    inputs: IndexMap::new(),
                },
                Source::Node(feed) => feed.clone(),
            };
            let from = self.source(&feed, at)?;
            let source = self
                .graph
                .nodes
                .iter()
                .find(|source| source.id == from.node);
            if let Some(id) = source.and_then(Node::transmits).map(str::to_owned) {
                if self.graph.channel(&id).is_none() {
                    self.graph.channels.push(Channel {
                        name: id.clone(),
                        id,
                        sender: Some(from.node),
                        ..Channel::default()
                    });
                }
                continue;
            }
            let (node, port) = (node.into(), port.clone());
            let to = Endpoint { node, port };
            self.graph.connections.push(Connection::new(from, to));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shot::demos;

    fn showcase() -> Showcase {
        Showcase::open(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    fn graph(mut workspace: Value) -> Graph {
        serde_json::from_value(workspace["graph"].take()).unwrap()
    }

    fn check(project: &Project, saved: &[(String, Graph)]) {
        assert!(!saved.is_empty());
        let nodes = saved.iter().flat_map(|(_, graph)| graph.nodes.clone());
        let every = Graph {
            nodes: nodes.collect(),
            ..Graph::default()
        };
        let mut engine = project.engine(&every).unwrap();
        for (name, graph) in saved {
            let interfaces = engine.check(graph);
            let interfaces = interfaces.unwrap_or_else(|e| panic!("{name}: {e}"));
            for node in &graph.nodes {
                let Some(interface) = interfaces.get(&node.id) else {
                    continue;
                };
                for key in node.config.keys() {
                    assert!(interface.config.contains_key(key), "{name}: {key}");
                }
            }
        }
    }

    #[test]
    fn every_saved_state_is_a_valid_graph() {
        let showcase = showcase();
        let scenes = showcase
            .scenes(&Options::default(), Path::new("out"))
            .unwrap();
        assert!(scenes.len() > showcase.entries.len());
        let mut project = Project::open(&showcase.root).unwrap();
        let library = library(&scenes).unwrap();
        for scene in scenes.iter().filter(|scene| scene.module.is_some()) {
            let file = library
                .path()
                .join(OWN_NODES)
                .join(format!("{}.js", scene.name));
            project.nodes.insert(own_kind(&scene.name), file);
        }
        let read = |scene: &Scene| {
            let graph = graph(serde_json::from_str(&scene.workspace).unwrap());
            assert!(graph.place(&scene.subject).is_some(), "{}", scene.name);
            (scene.name.clone(), graph)
        };
        check(&project, &scenes.iter().map(read).collect::<Vec<_>>());
    }

    #[test]
    fn every_shipped_variant_and_demo_is_a_valid_graph() {
        let showcase = showcase();
        let setups = showcase.variants.values().map(|folder| {
            let path = folder.join("setup.json");
            let mut setup: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            (path, graph(setup["workspace"].take()))
        });
        let demos = showcase.demos().into_iter().map(|path| {
            let demo = demos::read(&showcase.root, &showcase, &path);
            let (_, graph, _) = demo.unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            (path, graph)
        });
        let saved = setups.chain(demos);
        let saved = saved.map(|(path, graph)| (path.display().to_string(), graph));
        let project = Project::open(&showcase.root).unwrap();
        check(&project, &saved.collect::<Vec<_>>());
    }

    #[test]
    fn nodes_are_found_by_file_id_and_unique_title() {
        let showcase = showcase();
        for name in ["trim-path", "@gemma/graphics#trim-path", "Trim Path"] {
            assert_eq!(showcase.find(name).unwrap().label, "trim-path");
        }
        assert!(showcase.find("dial").err().unwrap().contains("no node"));
        for name in ["group", "Group"] {
            assert_eq!(showcase.find(name).unwrap().states.len(), GROUP_CARDS.len());
        }
    }

    #[test]
    fn sources_can_have_sources() {
        let state: State = serde_json::from_value(json!({"inputs": {
            "trigger": {"node": "compare", "inputs": {"a": {"node": "trig", "inputs": {
                "angle": {"node": "clock"}}}, "b": 0}},
            "reset": false,
        }}))
        .unwrap();
        let text = showcase()
            .workspace("@gemma/signals#counter", &state)
            .unwrap();
        let graph: Value = serde_json::from_str::<Value>(&text).unwrap()["graph"].clone();
        assert_eq!(graph["nodes"].as_array().unwrap().len(), 6);
        assert_eq!(graph["connections"].as_array().unwrap().len(), 5);
        assert_eq!(graph["nodes"][3]["kind"], "@gemma/motion#clock");
    }
}
