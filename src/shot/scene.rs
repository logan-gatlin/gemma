use super::{Options, file};
use crate::{
    editor::{OWN_NODES, own_kind},
    windows::Monitor,
};
use gemma::{Form, Item, Node, Project, Sheet, States, Values, node_id};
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

const STAGE: &str = include_str!("stage.json");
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

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Staged {
    lit: bool,
    busy: bool,
    module: Option<PathBuf>,
    monitors: Vec<Monitor>,
    open: Option<String>,
    #[serde(skip)]
    card: Option<(String, String)>,
}

type Stage = IndexMap<String, IndexMap<String, Staged>>;

struct Entry {
    own: bool,
    kind: String,
    demo: Film,
    label: String,
    title: Option<String>,
    states: States,
    staged: IndexMap<String, Staged>,
}

#[derive(Clone, Default)]
pub struct Film {
    pub file: PathBuf,
    pub package: Option<String>,
}

impl Film {
    fn is_group(&self) -> bool {
        self.file.iter().any(|part| part == "groups")
    }
}

pub struct Showcase {
    root: PathBuf,
    pub variants: BTreeMap<String, Film>,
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
            let states: Vec<_> = entry.states.all.keys().map(String::as_str).collect();
            let title = entry.title.as_deref().unwrap_or("?");
            writeln!(f, "{} ({title}): {}", entry.label, states.join(", "))?;
        }
        Ok(())
    }
}

const DEFAULT: &str = "default";

fn variants(project: &Project) -> BTreeMap<String, Film> {
    let own = project.packages.values().filter(|package| package.editable);
    let places = own.flat_map(|package| {
        ["variants/*/*", "groups/*"].map(|path| (package, package.dir.join(path)))
    });
    let all = places.flat_map(|(package, place)| {
        let folders = glob::glob(&place.to_string_lossy()).into_iter().flatten();
        folders.flatten().map(|folder| {
            let name = folder.file_name().unwrap_or_default().to_string_lossy();
            let film = Film {
                file: folder.join("demo.json"),
                package: Some(package.name.clone()),
            };
            (name.into_owned(), film)
        })
    });
    all.collect()
}

fn shipped(name: &str, film: &Film) -> Result<Entry, String> {
    let (mut states, mut staged) = (States::default(), IndexMap::new());
    let mut ports = None;
    for (state, file, form) in [
        (DEFAULT, "setup.json", Form::Setup),
        ("demo", "demo.json", Form::Demo),
    ] {
        let file = film.file.with_file_name(file);
        let wrong = |why: String| format!("{}: {why}", file.display());
        let text = fs::read_to_string(&file).map_err(|error| wrong(error.to_string()))?;
        let mut sheet = Sheet::read(&text, form).map_err(wrong)?;
        if let Some(package) = &film.package {
            sheet.graph.belong(package);
        }
        let folder = file.parent().unwrap();
        if folder.join("files").is_dir() {
            for value in sheet
                .graph
                .nodes
                .iter_mut()
                .flat_map(|node| node.config.values_mut())
            {
                if let Value::String(name) = value
                    && name.starts_with("files/")
                    && let path = folder.join(gemma::address::unescape(name).as_ref())
                    && path.is_file()
                    && let Some(path) = path.to_str()
                {
                    *name = gemma::address::file(path, false);
                }
            }
        }
        let groups = sheet.graph.groups.iter();
        let mut sides =
            groups.map(|group| (&group.id, [group.inputs.clone(), group.outputs.clone()]));
        let group = sides.find(|(id, sides)| match &ports {
            Some(ports) => sides == ports,
            None => sheet.main.as_ref() == Some(id),
        });
        let Some((id, sides)) = group else {
            continue;
        };
        let id = id.clone();
        ports = Some(sides);
        let Sheet { graph, places, .. } = sheet;
        let mut sheet = Sheet {
            graph,
            places,
            ..Sheet::default()
        };
        sheet.places.entry(id.clone()).or_insert([0., 0.]);
        seat(&mut sheet, &id);
        let card = Staged {
            card: Some((id, sheet.text())),
            ..Staged::default()
        };
        states.all.insert(state.into(), Item::default());
        staged.insert(state.into(), card);
    }
    Ok(Entry {
        own: false,
        kind: name.into(),
        demo: film.clone(),
        label: name.into(),
        title: None,
        states,
        staged,
    })
}

fn read_states(path: &Path) -> Result<IndexMap<String, States>, String> {
    match fs::read_to_string(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(IndexMap::new()),
        text => States::read(&text.map_err(|error| error.to_string())?),
    }
}

fn title(path: &Path) -> Option<String> {
    let source = fs::read_to_string(path).ok()?;
    let pattern = regex::Regex::new(r#"\bname:\s*"([^"]+)""#).unwrap();
    Some(pattern.captures(&source)?[1].to_owned())
}

impl Showcase {
    pub fn open(root: &Path) -> Result<Self, String> {
        let project = Project::open(root)?;
        let mut stage: Stage = serde_json::from_str(STAGE).map_err(|e| e.to_string())?;
        let mut entries: Vec<Entry> = vec![];
        let mut add = |nodes: &BTreeMap<String, PathBuf>,
                       package: Option<&String>,
                       file: PathBuf,
                       own: bool| {
            let mut states = if own {
                read_states(&file).map_err(|error| format!("{}: {error}", file.display()))?
            } else {
                IndexMap::new()
            };
            for (stem, path) in nodes {
                let mut states = states.shift_remove(stem).unwrap_or_default();
                if let Some(bad) = states.all.keys().find(|name| {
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
                if !states.all.contains_key(DEFAULT) {
                    let plain = Item::default();
                    states.all.shift_insert(0, DEFAULT.into(), plain);
                }
                let kind = match package {
                    Some(package) => format!("{package}#{stem}"),
                    None => stem.clone(),
                };
                entries.push(Entry {
                    own,
                    demo: Film {
                        file: file.with_file_name("demos").join(format!("{stem}.json")),
                        package: package.cloned(),
                    },
                    label: stem.clone(),
                    title: title(path),
                    states,
                    staged: stage.shift_remove(&kind).unwrap_or_default(),
                    kind,
                });
            }
            match states.keys().next() {
                Some(unknown) => Err(format!("{}: there is no node {unknown:?}", file.display())),
                None => Ok(()),
            }
        };
        for package in project.packages.values() {
            let file = package.dir.join("shots.json");
            add(&package.nodes, Some(&package.name), file, package.editable)?;
        }
        let own = project.nodes.iter().filter(|(kind, _)| !kind.contains('#'));
        let own = own.map(|(k, v)| (k.clone(), v.clone())).collect();
        add(&own, None, project.root.join("nodes/shots.json"), true)?;

        let samples = Sheet::read(GROUPS, Form::Project)?.graph;
        let known = |node: &Node| {
            let mut own = entries.iter().filter(|entry| entry.own);
            own.any(|entry| entry.kind == node.kind)
        };
        if samples.nodes.iter().all(known) {
            let mut states = States::default();
            let staged = GROUP_CARDS.map(|(name, card)| {
                states.all.insert(name.to_owned(), Item::default());
                let card = Staged {
                    card: Some((card.into(), GROUPS.into())),
                    ..Staged::default()
                };
                (name.to_owned(), card)
            });
            entries.push(Entry {
                own: true,
                kind: GROUP.into(),
                demo: Film::default(),
                label: GROUP.into(),
                title: Some("Group".into()),
                states,
                staged: staged.into(),
            });
        }

        let variants = variants(&project);
        for (name, film) in variants.iter().filter(|(_, film)| film.is_group()) {
            entries.push(shipped(name, film)?);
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
            variants,
            root: project.root,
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

    pub fn demo(&self, name: &str) -> Result<Film, String> {
        Ok(self.find(name)?.demo.clone())
    }

    pub fn demos(&self) -> Vec<Film> {
        let nodes = self.own().map(|entry| &entry.demo);
        let all = nodes.chain(self.variants.values());
        all.filter(|film| film.file.is_file()).cloned().collect()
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
            let mut add = |name: &str, state: &Item| {
                let staged = entry.staged.get(name).cloned().unwrap_or_default();
                let name = if name == DEFAULT {
                    entry.label.clone()
                } else {
                    format!("{}.{name}", entry.label)
                };
                let after = options.at.or(state.after).unwrap_or(0.);
                if !(0. ..=3600.).contains(&after) {
                    return Err(format!("{name}: after must be from 0 to 3600 seconds"));
                }
                let module = staged.module.as_ref().map(|path| self.root.join(path));
                if let Some(path) = module.as_ref().filter(|path| !path.is_file()) {
                    return Err(format!("{name}: there is no module {}", path.display()));
                }
                let kind = match module {
                    Some(_) => &own_kind(&name),
                    None => &entry.kind,
                };
                let (subject, workspace) = match staged.card {
                    Some(card) => card,
                    None => entry
                        .workspace(kind, state)
                        .map_err(|e| format!("{name}: {e}"))?,
                };
                scenes.push(Scene {
                    file: file(out, &name),
                    subject,
                    workspace,
                    config: state.settings.as_deref().cloned().unwrap_or_default(),
                    lit: staged.lit,
                    busy: staged.busy,
                    at: after,
                    item: state.item.unwrap_or(0),
                    monitors: staged.monitors,
                    open: staged.open,
                    zoom: options.zoom.unwrap_or(2.),
                    module,
                    error: state.error.clone(),
                    name,
                });
                Ok(())
            };
            if let Some(custom) = &options.custom {
                if entry.staged.values().any(|staged| staged.card.is_some()) {
                    return Err("--set and --input need a node of a library".into());
                }
                add("custom", custom)?;
                continue;
            }
            for (name, state) in &entry.states.all {
                if options.states.is_empty() || options.states.contains(name) {
                    add(name, state)?;
                }
            }
        }
        for state in &options.states {
            if !entries
                .iter()
                .any(|entry| entry.states.all.contains_key(state))
            {
                let known: Vec<_> = entries
                    .iter()
                    .flat_map(|entry| entry.states.all.keys().map(String::as_str))
                    .collect();
                return Err(format!(
                    "There is no state {state:?}. Use one of: {}",
                    known.join(", ")
                ));
            }
        }
        Ok(scenes)
    }
}

impl Entry {
    fn workspace(&self, kind: &str, state: &Item) -> Result<(String, String), String> {
        let id = node_id(&self.kind);
        let opened = self.states.sheet(&id, kind, state);
        let mut sheet = opened.map_err(|flaw| flaw.why)?;
        if let Some(package) = &self.demo.package {
            sheet.graph.belong(package);
        }
        sheet.places.insert(id.clone(), [0., 0.]);
        seat(&mut sheet, &id);
        Ok((id, sheet.text()))
    }
}

fn seat(sheet: &mut Sheet, id: &str) {
    const COLUMN: f64 = 900.;
    const ROW: f64 = 60.;
    let [x, y] = sheet.places[id];
    let wires = sheet.graph.connections.iter();
    let wires = wires.filter(|wire| wire.to.node == id);
    let feeds: Vec<_> = wires.map(|wire| wire.from.node.clone()).collect();
    for (row, feed) in feeds.iter().enumerate() {
        if !sheet.places.contains_key(feed) {
            let at = [x - COLUMN, y + row as f64 * ROW];
            sheet.places.insert(feed.clone(), at);
            seat(sheet, feed);
        }
    }
}

pub fn given(state: &mut Item, port: String, value: Value) -> Result<(), String> {
    let (kind, output, settings) = match &value {
        Value::Bool(_) => ("@gemma/basics#toggle", "on", None),
        Value::Number(_) => ("@gemma/basics#number", "value", None),
        Value::String(_) => ("@gemma/basics#text", "text", None),
        _ => {
            let color = serde_json::from_value::<[f64; 4]>(value.clone())
                .or_else(|_| {
                    serde_json::from_value::<[f64; 3]>(value.clone()).map(|[r, g, b]| [r, g, b, 1.])
                })
                .map_err(|_| "--input takes true, a number, a text, [r,g,b] or [r,g,b,a]")?;
            let color = paint(color);
            ("@gemma/graphics#color", "color", Some(color))
        }
    };
    let settings = settings.unwrap_or_else(|| [(output.to_owned(), value)].into());
    let nodes = &mut state.nodes.get_or_insert_default().0;
    let id = format!("source{}", nodes.len() + 1);
    state.inputs.insert(port, Some(format!("{id}.{output}")));
    let source = Item {
        kind: Some(kind.to_owned()),
        settings: Some(settings.into()),
        ..Item::default()
    };
    nodes.insert(id, source);
    Ok(())
}

fn paint([r, g, b, a]: [f64; 4]) -> Values {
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
        ("opacity", a),
    ]
    .map(|(key, n)| (key.into(), json!(n)))
    .into_iter()
    .chain([("alpha".into(), json!(a < 1.))])
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shot::demos;
    use gemma::Graph;

    fn showcase() -> Showcase {
        Showcase::open(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap()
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

    fn part<T>(
        all: impl IntoIterator<Item = T>,
        first: usize,
        parts: usize,
    ) -> impl Iterator<Item = T> {
        all.into_iter().skip(first).step_by(parts)
    }

    #[test]
    fn the_first_quarter_of_saved_states_are_valid_graphs() {
        check_states(0);
    }

    #[test]
    fn the_second_quarter_of_saved_states_are_valid_graphs() {
        check_states(1);
    }

    #[test]
    fn the_third_quarter_of_saved_states_are_valid_graphs() {
        check_states(2);
    }

    #[test]
    fn the_last_quarter_of_saved_states_are_valid_graphs() {
        check_states(3);
    }

    fn check_states(first: usize) {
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
            let graph = Sheet::read(&scene.workspace, Form::Project).unwrap().graph;
            assert!(graph.place(&scene.subject).is_some(), "{}", scene.name);
            (scene.name.clone(), graph)
        };
        check(
            &project,
            &part(&scenes, first, 4).map(read).collect::<Vec<_>>(),
        );
    }

    fn check_files(project: &Project, saved: impl Iterator<Item = (PathBuf, Graph)>) {
        let saved = saved.map(|(path, graph)| (path.display().to_string(), graph));
        check(project, &saved.collect::<Vec<_>>());
    }

    #[test]
    fn every_shipped_variant_is_a_valid_graph() {
        let showcase = showcase();
        let setups = showcase.variants.values().map(|film| {
            let path = film.file.with_file_name("setup.json");
            let mut setup = Sheet::read(&fs::read_to_string(&path).unwrap(), Form::Setup).unwrap();
            setup.graph.belong(film.package.as_ref().unwrap());
            (path, setup.graph)
        });
        check_files(&Project::open(&showcase.root).unwrap(), setups);
    }

    #[test]
    fn the_first_fifth_of_shipped_demos_are_valid_graphs() {
        check_demos(0);
    }

    #[test]
    fn the_second_fifth_of_shipped_demos_are_valid_graphs() {
        check_demos(1);
    }

    #[test]
    fn the_third_fifth_of_shipped_demos_are_valid_graphs() {
        check_demos(2);
    }

    #[test]
    fn the_fourth_fifth_of_shipped_demos_are_valid_graphs() {
        check_demos(3);
    }

    #[test]
    fn the_last_fifth_of_shipped_demos_are_valid_graphs() {
        check_demos(4);
    }

    fn check_demos(first: usize) {
        let showcase = showcase();
        let demos = part(showcase.demos(), first, 5).map(|film| {
            let demo = demos::read(&film);
            let (graph, ..) = demo.unwrap_or_else(|e| panic!("{}: {e}", film.file.display()));
            (film.file, graph)
        });
        check_files(&Project::open(&showcase.root).unwrap(), demos);
    }

    #[test]
    fn nodes_are_found_by_file_id_and_unique_title() {
        let showcase = showcase();
        for name in ["trim-path", "@gemma/graphics#trim-path", "Trim Path"] {
            assert_eq!(showcase.find(name).unwrap().label, "trim-path");
        }
        assert!(showcase.find("dial").err().unwrap().contains("no node"));
        for name in ["group", "Group"] {
            assert_eq!(
                showcase.find(name).unwrap().states.all.len(),
                GROUP_CARDS.len()
            );
        }
    }

    #[test]
    fn a_state_takes_the_shared_nodes_it_uses() {
        let text = r#"{"counter": {
            "nodes": {
                "compare": {"kind": "compare", "inputs": {"a": "clock.time"}},
                "clock": {"kind": "@gemma/motion#clock"},
                "spare": {"kind": "relay"}
            },
            "own": {"inputs": {"trigger": "compare.result"}},
            "bare": {}
        }}"#;
        let states = &States::read(text).unwrap()["counter"];
        for (name, ids) in [
            ("own", &["counter", "compare", "clock"][..]),
            ("bare", &["counter"]),
        ] {
            let sheet = states
                .sheet("counter", "counter", &states.all[name])
                .unwrap();
            let nodes = sheet.graph.nodes.iter();
            assert!(
                nodes.map(|node| &*node.id).eq(ids.iter().copied()),
                "{name}"
            );
        }
    }
}
