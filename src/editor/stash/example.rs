use super::*;
use crate::editor::sources::{shipped, split};
use gemma::{FileRole, Form, NodeGroup, Project, Routes, Settings, Shape};
use gemma_shared::Real as _;
use serde_json::Value;
use std::{fs, io, path::Path};

#[derive(Default, Debug, PartialEq)]
pub(super) struct Files(BTreeMap<String, PathBuf>);

fn strings<E>(
    value: &mut Value,
    visit: &mut impl FnMut(&mut String) -> Result<(), E>,
) -> Result<(), E> {
    match value {
        Value::String(text) => visit(text),
        Value::Object(map) => map.values_mut().try_for_each(|v| strings(v, visit)),
        Value::Array(list) => list.iter_mut().try_for_each(|v| strings(v, visit)),
        _ => Ok(()),
    }
}

impl Files {
    fn collect(&mut self, text: &str, libraries: &Path, slot: Option<FileRole>) -> Option<()> {
        if text.is_empty() || (slot.is_none() && !text.starts_with("libraries/")) {
            return Some(());
        }
        let path = text.strip_prefix("libraries/")?;
        let source = libraries.join(path).real().ok()?;
        if !source.starts_with(libraries) || source == libraries {
            return None;
        }
        let folder = source.is_dir();
        if slot.is_some_and(|role| (role == FileRole::Folder) != folder) {
            return None;
        }
        if folder {
            for item in fs::read_dir(&source).ok()? {
                if !item.ok()?.file_type().ok()?.is_file() {
                    return None;
                }
            }
        } else if !source.is_file() {
            return None;
        }
        self.0.insert(text.to_owned(), source);
        Some(())
    }

    pub(super) fn copy(
        &self,
        graph: &mut Graph,
        root: &Path,
    ) -> io::Result<Option<tempfile::TempDir>> {
        if self.0.is_empty() {
            return Ok(None);
        }
        let assets = root.join("assets");
        fs::create_dir_all(&assets)?;
        let folder = tempfile::Builder::new()
            .prefix("example-")
            .tempdir_in(&assets)?;
        let mut names = HashMap::new();
        for (name, source) in &self.0 {
            let (to, _) = store::free(folder.path(), source, |_| false);
            if source.is_dir() {
                fs::create_dir(&to)?;
                for file in fs::read_dir(source)? {
                    let file = file?;
                    if !file.file_type()?.is_file() {
                        return Err(io::ErrorKind::InvalidInput.into());
                    }
                    fs::copy(file.path(), to.join(file.file_name()))?;
                }
            } else {
                fs::copy(source, &to)?;
            }
            names.insert(name, projects::home::within(root, &to)?);
        }
        graph.edit_project(|node| {
            node.args
                .values_mut()
                .chain(node.config.values_mut())
                .try_for_each(|value| {
                    strings(value, &mut |text| {
                        if let Some(to) = names.get(text) {
                            text.clone_from(to);
                        }
                        io::Result::Ok(())
                    })
                })
        })?;
        Ok(Some(folder))
    }
}

fn local(kind: &NodeKind, args: &Settings, values: &Settings) -> bool {
    if kind.metadata.downloads || !kind.interface.speakers.is_empty() {
        return false;
    }
    let saved = |key: &str| args.get(key).or_else(|| values.get(key));
    let blank = |key: &str| saved(key).and_then(Value::as_str).is_none_or(str::is_empty);
    match split(&kind.stem) {
        ("@gemma/devices", "timecode-in") => blank("device"),
        ("@gemma/devices", "measure-page" | "page-in" | "scroll") => true,
        ("@gemma/devices", "control") => blank("control"),
        ("@gemma/data", "request")
        | ("@gemma/devices", _)
        | ("@gemma/graphics", "screen" | "virtual-webcam" | "video-input")
        | ("@gemma/sound", "sound-input" | "speaker") => false,
        ("@gemma/motion", "tempo") => saved("source").is_none_or(|v| v == "Local"),
        ("@gemma/motion", "value-recorder") => true,
        _ => !kind.metadata.saves,
    }
}

fn file_input(kind: &NodeKind, key: &str) -> Option<FileRole> {
    match key {
        "file" => Some(FileRole::File),
        "folder" => Some(FileRole::Folder),
        _ => kind
            .interface
            .files
            .iter()
            .find(|file| file.key == key)
            .map(|file| file.role),
    }
}

struct Paths<'a> {
    graph: &'a Graph,
    routes: &'a Routes,
    files: &'a Files,
    checked: HashMap<(&'a Endpoint, bool), bool>,
}

impl<'a> Paths<'a> {
    fn literal(&self, value: &Value, folder: bool) -> bool {
        value.as_str().is_some_and(|text| {
            text.is_empty() && !folder
                || self
                    .files
                    .0
                    .get(text)
                    .is_some_and(|path| path.is_dir() == folder)
        })
    }

    fn wire(&self, node: &Node, key: &str) -> Option<&'a Connection> {
        self.graph
            .connections
            .iter()
            .find(|wire| wire.to.node == node.id && wire.to.port == key)
    }

    fn source(&self, wire: &'a Connection) -> Option<(&'a Node, &'a Endpoint)> {
        let from = self.routes.source(&wire.from)?;
        let gemma::Place::Node(source) = self.graph.place(&from.node)? else {
            return None;
        };
        Some((source, from))
    }

    fn input(&mut self, node: &Node, key: &str, folder: bool) -> bool {
        match self.wire(node, key) {
            Some(wire) => self.known(wire, folder),
            None => node.saved(key).is_some_and(|v| self.literal(v, folder)),
        }
    }

    fn known(&mut self, wire: &'a Connection, folder: bool) -> bool {
        let Some((source, from)) = self.source(wire) else {
            return false;
        };
        if let Some(valid) = self.checked.get(&(from, folder)) {
            return *valid;
        }
        self.checked.insert((from, folder), false);
        let valid = match (source.kind.as_str(), from.port.as_str()) {
            ("@gemma/basics#text", "text") => source.config.get("text").is_some_and(|value| {
                self.literal(value, folder) && value.as_str().is_some_and(|s| !s.contains('{'))
            }),
            ("@gemma/signals#hold", "value") => self.input(source, "value", folder),
            ("@gemma/signals#switch", "selected") => {
                let wires = self
                    .graph
                    .connections
                    .iter()
                    .filter(|w| w.to.node == source.id);
                let mut cases = wires
                    .map(|w| &w.to.port)
                    .chain(source.config.keys())
                    .filter(|key| key.starts_with("case"))
                    .peekable();
                cases.peek().is_some() && cases.all(|key| self.input(source, key, folder))
            }
            ("@gemma/basics#item", "item") => self.input(source, "list", folder),
            ("@gemma/data#folder", "files") => !folder && self.input(source, "folder", true),
            ("@gemma/data#get-from-record", port) => self.column(source, port, folder).is_some(),
            _ => false,
        };
        self.checked.insert((from, folder), valid);
        valid
    }

    fn column(&self, pick: &Node, port: &str, folder: bool) -> Option<()> {
        let (table, from) = self.source(self.wire(pick, "data")?)?;
        if table.kind != "@gemma/data#table" || from.port != "data" {
            return None;
        }
        let picks = pick.saved("picks")?.as_array()?;
        let path = picks.iter().find(|p| p["port"] == port)?["path"].as_array()?;
        let [Value::Bool(true), Value::String(name)] = path.as_slice() else {
            return None;
        };
        let data = table.saved("table")?;
        let index = data["names"].as_array()?.iter().position(|v| v == name)?;
        let rows = data["rows"].as_array()?;
        (!rows.is_empty() && rows.iter().all(|row| self.literal(&row[index], folder))).then_some(())
    }
}

pub(in crate::editor) struct Examples<'a> {
    libraries: Option<&'a Path>,
    nodes: HashMap<&'a str, &'a NodeKind>,
}

impl<'a> Examples<'a> {
    pub fn new(project: &'a Project, library: &'a Library) -> Self {
        let shipped = library
            .values()
            .filter(|kind| kind.listed && kind.rejected.is_none() && shipped(project, &kind.stem));
        Self {
            libraries: project.libraries.as_deref(),
            nodes: shipped.map(|node| (node.stem.as_str(), &**node)).collect(),
        }
    }

    pub fn node(&self, path: &Path, package: &str, id: &str) -> Option<Arc<Saved>> {
        let kind = self.nodes.get(format!("{package}#{id}").as_str())?;
        self.read(path, package, &kind.metadata.name)
    }

    pub fn read(&self, path: &Path, package: &str, name: &str) -> Option<Arc<Saved>> {
        let libraries = self.libraries.filter(|dir| path.starts_with(dir))?;
        let path = path.with_extension("json");
        let mut sheet = Sheet::read(&fs::read_to_string(&path).ok()?, Form::Demo).ok()?;
        let graph = &mut sheet.graph;
        graph.belong(package);
        let mut files = Files::default();
        graph
            .edit_project(|node| {
                let kind = self.nodes.get(node.kind.as_str()).ok_or(())?;
                if !local(kind, node.args, node.config) {
                    return Err(());
                }
                for (key, value) in node.args.iter_mut().chain(node.config.iter_mut()) {
                    let slot = file_input(kind, key);
                    strings(value, &mut |text| {
                        files.collect(text, libraries, slot).ok_or(())
                    })?;
                }
                Ok(())
            })
            .ok()?;
        if graph.wired("@gemma/motion#value-recorder", "record") {
            return None;
        }
        let routes = graph.routes().ok()?;
        let mut paths = Paths {
            graph,
            routes: &routes,
            files: &files,
            checked: HashMap::new(),
        };
        for entry in graph.project() {
            if let (Some(stem), Some(item)) = (entry.kind, entry.parked)
                && item.inputs.iter().any(|(key, input)| {
                    input.is_some() && file_input(self.nodes[stem], key).is_some()
                })
            {
                return None;
            }
        }
        for wire in &graph.connections {
            if let Some(gemma::Place::Node(node)) = graph.place(&wire.to.node)
                && let Some(role) = file_input(self.nodes[node.kind.as_str()], &wire.to.port)
                && !paths.known(wire, role == FileRole::Folder)
            {
                return None;
            }
        }
        self.wrap(&mut sheet, name, &routes)?;
        arrange(&mut sheet);
        Some(Arc::new(Saved {
            name: name.into(),
            shipped: true,
            kinds: sheet
                .graph
                .project()
                .filter_map(|entry| entry.kind.map(str::to_owned))
                .collect(),
            cards: vec![Card {
                kind: None,
                offset: Pos::default(),
                main: true,
            }],
            setup: sheet.text().into_bytes(),
            stamps: [None, Stamp::of(&path)],
            path,
            example: Some(files),
            ..Default::default()
        }))
    }

    fn wrap(&self, sheet: &mut Sheet, name: &str, routes: &Routes) -> Option<()> {
        let graph = &mut sheet.graph;
        let main = sheet.main.as_deref()?;
        let (id, port) = main
            .split_once('.')
            .map_or((main, None), |(id, p)| (id, Some(p)));
        let node = graph.nodes.iter().find(|node| node.id == id)?;
        let outputs = &self.nodes[node.kind.as_str()].interface.outputs;
        let port = port.or_else(|| {
            outputs
                .iter()
                .find(|(_, shape)| **shape == Shape::Texture)
                .or_else(|| outputs.first())
                .map(|(key, _)| key.as_str())
        })?;
        let mut picture = Endpoint {
            node: id.into(),
            port: port.into(),
        };
        while let Some(parent) = routes.home(&picture.node) {
            let end = graph.group(parent)?.outlet();
            let wire = graph
                .connections
                .iter()
                .find(|wire| wire.from == picture && wire.to.node == end)?;
            picture = Endpoint {
                node: parent.into(),
                port: wire.to.port.clone(),
            };
        }
        let members = graph
            .project()
            .filter(|entry| entry.parked.is_none() && routes.home(entry.id).is_none());
        let group = NodeGroup {
            id: document::fresh_id(graph, "group", &mut 1),
            name: name.into(),
            paper: 0,
            independent: false,
            identity: None,
            origin: None,
            variants: None,
            members: members.map(|entry| entry.id.to_owned()).collect(),
            inputs: vec![],
            outputs: vec!["Image".into()],
        };
        graph.connections.push(Connection::new(
            picture,
            Endpoint {
                node: group.outlet(),
                port: "Image".into(),
            },
        ));
        sheet.main = Some(group.id.clone());
        sheet.film = None;
        graph.groups.push(group);
        Some(())
    }
}

fn arrange(sheet: &mut Sheet) {
    let graph = &sheet.graph;
    for group in &graph.groups {
        if group.members.iter().any(|id| sheet.places.contains_key(id)) {
            continue;
        }
        let mut columns: HashMap<&str, usize> =
            group.members.iter().map(|id| (id.as_str(), 0)).collect();
        for _ in 0..group.members.len() {
            let mut moved = false;
            for wire in graph.connections.iter().filter(|wire| !wire.late) {
                let Some(&left) = columns.get(wire.from.node.as_str()) else {
                    continue;
                };
                if let Some(right) = columns.get_mut(wire.to.node.as_str())
                    && *right <= left
                {
                    *right = left + 1;
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
        let mut rows = HashMap::new();
        for id in &group.members {
            let x = columns[id.as_str()];
            let y = rows.entry(x).or_insert(0);
            sheet.places.insert(
                id.clone(),
                [x as f64 * 22., f64::from(*y) * 18.].map(|v| v * f64::from(GRID)),
            );
            *y += 1;
        }
    }
}
