use crate::{Endpoint, Engine, Error, Graph, Values, bun_command, graph::current_kind};
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, Read, Seek, Write},
    path::{Component, Path, PathBuf},
    sync::LazyLock,
};

pub fn libraries() -> Option<&'static Path> {
    static FOLDER: LazyLock<Option<PathBuf>> = LazyLock::new(|| {
        let program = std::env::current_exe().ok();
        let beside = program.as_deref().and_then(Path::parent);
        let checkout = Path::new(env!("CARGO_MANIFEST_DIR"));
        let folders = [Some(checkout), beside].into_iter().flatten();
        let mut folders = folders.map(|dir| dir.join("libraries"));
        let folder = folders.find(|dir| dir.join("core/package.json").is_file())?;
        folder.canonicalize().ok()
    });
    FOLDER.as_deref()
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Project {
    pub root: PathBuf,
    pub packages: BTreeMap<String, Package>,
    pub labels: BTreeMap<String, Label>,
    pub workspaces: BTreeMap<String, PathBuf>,
    pub nodes: BTreeMap<String, PathBuf>,
    pub dependencies: BTreeMap<String, String>,
    pub missing: BTreeSet<String>,
    pub modules: BTreeSet<PathBuf>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    pub name: String,
    pub version: String,
    pub dir: PathBuf,
    pub editable: bool,
    pub dependencies: BTreeMap<String, String>,
    pub nodes: BTreeMap<String, PathBuf>,
    renames: BTreeMap<String, Rename>,
    retired: BTreeMap<String, Retired>,
    pub modules: BTreeSet<PathBuf>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Label {
    pub name: String,
    pub description: String,
}

impl Label {
    fn read(key: &str, manifest: &Value) -> Self {
        let line = |text: &Value| {
            let words: Vec<_> = text.as_str()?.split_whitespace().collect();
            (!words.is_empty()).then(|| words.join(" "))
        };
        let gemma = &manifest["gemma"];
        Self {
            name: line(&gemma["displayName"]).unwrap_or_else(|| key.into()),
            description: line(&gemma["description"])
                .or_else(|| line(&manifest["description"]))
                .unwrap_or_default(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Rename {
    to: Option<String>,
    #[serde(default)]
    inputs: BTreeMap<String, String>,
    #[serde(default)]
    outputs: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Retired {
    #[serde(default)]
    inputs: BTreeSet<String>,
    #[serde(default)]
    outputs: BTreeSet<String>,
    #[serde(default)]
    evidence: BTreeSet<String>,
    set: Values,
}

impl Retired {
    fn mark(&self, kind: &str, graph: &mut Graph) {
        let nodes = || graph.nodes.iter().filter(|n| n.kind == kind);
        if nodes().any(|n| self.set.keys().any(|key| n.config.contains_key(key))) {
            return;
        }
        let ids: BTreeSet<_> = nodes().map(|n| n.id.as_str()).collect();
        let on = |end: &Endpoint, ports: &BTreeSet<String>| {
            ports.contains(&end.port) && ids.contains(end.node.as_str())
        };
        let mut wires = graph.connections.iter();
        let old = wires.any(|c| on(&c.to, &self.inputs) || on(&c.from, &self.outputs));
        let mut wires = graph.connections.iter();
        let known = self.evidence.is_empty()
            || wires.any(|c| on(&c.to, &self.evidence))
            || nodes().any(|n| self.evidence.iter().any(|key| n.config.contains_key(key)));
        if !old || !known {
            return;
        }
        for node in graph.nodes.iter_mut().filter(|n| n.kind == kind) {
            node.config.extend(self.set.clone());
        }
    }
}

impl Rename {
    fn validate(&self) -> Result<(), String> {
        for ports in [&self.inputs, &self.outputs] {
            let mut targets = BTreeSet::new();
            for (old, new) in ports {
                if old.is_empty()
                    || new.is_empty()
                    || ports.contains_key(new)
                    || !targets.insert(new)
                {
                    return Err(format!(
                        "expected distinct old and current names for {old:?} -> {new:?}"
                    ));
                }
            }
        }
        Ok(())
    }
}

pub fn package_name(name: &str) -> bool {
    let part = |s: &str| {
        !s.is_empty()
            && !s.starts_with(['.', '-', '_'])
            && s.bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
    };
    if let Some(scope) = name.strip_prefix('@') {
        scope
            .split_once('/')
            .is_some_and(|(scope, name)| part(scope) && part(name))
    } else {
        part(name)
    }
}

fn read_manifest(path: &Path, used: &mut BTreeSet<PathBuf>) -> Result<Value, String> {
    used.insert(path.into());
    let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let manifest: Value =
        serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    if !manifest.is_object() {
        return Err(format!("{} must contain an object", path.display()));
    }
    Ok(manifest)
}

fn dependencies(manifest: &Value, keys: &[&str]) -> BTreeMap<String, String> {
    let mut deps = BTreeMap::new();
    for key in keys {
        if let Some(entries) = manifest[key].as_object() {
            for (name, value) in entries {
                if let Some(version) = value.as_str() {
                    deps.insert(name.clone(), version.into());
                }
            }
        }
    }
    deps
}

pub fn module_file(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|e| e.to_str()),
        Some("js" | "ts" | "mjs" | "mts" | "jsx" | "tsx" | "cjs" | "cts")
    ) && path
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|name| !name.starts_with('.') && !name.ends_with(".d.ts"))
}

fn modules(
    dir: &Path,
    files: &mut BTreeSet<PathBuf>,
    used: &mut BTreeSet<PathBuf>,
) -> io::Result<()> {
    used.insert(dir.into());
    if !dir.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let path = entry.path();
        if kind.is_dir()
            && !entry.file_name().to_string_lossy().starts_with('.')
            && entry.file_name() != "node_modules"
            && entry.file_name() != "target"
        {
            modules(&path, files, used)?;
        } else if kind.is_file() && module_file(&path) {
            files.insert(path);
        }
    }
    Ok(())
}

fn declarations(dir: &Path, manifest: &Value) -> Result<BTreeMap<String, PathBuf>, String> {
    let mut nodes = BTreeMap::new();
    let Some(declared) = manifest["gemma"].get("nodes") else {
        return Ok(nodes);
    };
    let Some(entries) = declared.as_object() else {
        return Err(format!("{}: gemma.nodes must be an object", dir.display()));
    };
    for (key, path) in entries {
        let path = Path::new(path.as_str().unwrap_or_default());
        if key.trim().is_empty()
            || key.contains(['#', '/', '\\'])
            || !module_file(path)
            || path
                .components()
                .any(|part| !matches!(part, Component::Normal(_) | Component::CurDir))
        {
            return Err(format!(
                "{}: invalid gemma.nodes entry {key:?}",
                dir.display()
            ));
        }
        let file = dir.join(path.strip_prefix(".").unwrap_or(path));
        if let Ok(actual) = fs::canonicalize(&file)
            && !actual.starts_with(dir)
        {
            return Err(format!("{} points outside its package", file.display()));
        }
        nodes.insert(key.clone(), file);
    }
    Ok(nodes)
}

fn listed(root: &Path, pattern: &Path, used: &mut BTreeSet<PathBuf>) {
    let parts: Vec<_> = pattern
        .components()
        .filter(|part| matches!(part, Component::Normal(_)))
        .map(|part| part.as_os_str().to_string_lossy())
        .collect();
    let fixed = parts
        .iter()
        .take_while(|part| !part.contains(['*', '?', '[']))
        .count();
    let dir = parts[..fixed]
        .iter()
        .fold(root.to_owned(), |dir, part| dir.join(&**part));
    let mut glob = glob::Pattern::escape(&dir.to_string_lossy());
    used.insert(dir);
    for part in &parts[fixed..] {
        glob = format!("{glob}/{part}");
        used.extend(glob::glob(&glob).into_iter().flatten().flatten());
    }
}

fn workspaces(
    root: &Path,
    manifest: &Value,
    used: &mut BTreeSet<PathBuf>,
) -> Result<BTreeMap<String, PathBuf>, String> {
    let mut dirs = BTreeMap::new();
    let workspace = &manifest["workspaces"];
    let Some(patterns) = workspace
        .as_array()
        .or_else(|| workspace["packages"].as_array())
    else {
        return Ok(dirs);
    };
    let mut paths = BTreeSet::new();
    for pattern in patterns {
        let pattern = pattern.as_str().ok_or("Workspace paths must be strings")?;
        let excluded = pattern.starts_with('!');
        let pattern = pattern.trim_start_matches('!');
        if Path::new(pattern)
            .components()
            .any(|c| !matches!(c, Component::Normal(_) | Component::CurDir))
        {
            continue;
        }
        listed(root, Path::new(pattern), used);
        let glob = format!(
            "{}/{pattern}/package.json",
            glob::Pattern::escape(&root.to_string_lossy())
        );
        for path in glob::glob(&glob).map_err(|e| e.to_string())? {
            let path = path.map_err(|e| e.to_string())?;
            if excluded {
                paths.remove(&path);
            } else {
                paths.insert(path);
            }
        }
    }
    for path in paths {
        let data = read_manifest(&path, used)?;
        if let Some(name) = data["name"].as_str() {
            let dir = path
                .parent()
                .unwrap()
                .canonicalize()
                .map_err(|e| e.to_string())?;
            if dir.starts_with(root) && dirs.insert(name.into(), dir).is_some() {
                return Err(format!("Duplicate workspace package {name}"));
            }
        }
    }
    Ok(dirs)
}

impl Project {
    pub fn open(dir: impl AsRef<Path>) -> Result<Self, String> {
        Self::open_tracked(dir, &mut BTreeSet::new())
    }

    pub fn open_tracked(
        dir: impl AsRef<Path>,
        used: &mut BTreeSet<PathBuf>,
    ) -> Result<Self, String> {
        let root = dir
            .as_ref()
            .canonicalize()
            .map_err(|e| format!("{}: {e}", dir.as_ref().display()))?;
        let manifest = root.join("package.json");
        used.insert(manifest.clone());
        let data = if manifest.exists() {
            read_manifest(&manifest, used)?
        } else {
            Value::Null
        };
        let local = workspaces(&root, &data, used)?;
        let mut project = Self {
            dependencies: dependencies(&data, &["dependencies"]),
            workspaces: local.clone(),
            nodes: declarations(&root, &data)?,
            root,
            ..Self::default()
        };
        for folder in ["nodes", "library"] {
            let dir = project.root.join(folder);
            used.insert(dir.clone());
            if !dir.is_dir() {
                continue;
            }
            let entries = fs::read_dir(&dir).map_err(|e| e.to_string())?;
            for entry in entries {
                let path = entry.map_err(|e| e.to_string())?.path();
                if !module_file(&path) {
                    continue;
                }
                used.insert(path.clone());
                if !path.is_file() || project.nodes.values().any(|file| *file == path) {
                    continue;
                }
                let stem = path.file_stem().unwrap().to_string_lossy().to_string();
                if stem.contains('#')
                    || stem.trim().is_empty()
                    || project.nodes.insert(stem.clone(), path).is_some()
                {
                    return Err(format!("Invalid or duplicate project node {stem:?}"));
                }
            }
        }
        modules(&project.root.join("modules"), &mut project.modules, used)
            .map_err(|e| e.to_string())?;
        for (name, dir) in &local {
            if !project.dependencies.contains_key(name) {
                modules(dir, &mut project.modules, used).map_err(|e| e.to_string())?;
            }
        }
        for (key, range) in project.dependencies.clone() {
            let key = &key;
            if !package_name(key) {
                return Err(format!("Invalid dependency name {key:?}"));
            }
            let link = project.root.join("node_modules").join(key);
            used.insert(link.join("package.json"));
            let installed = link.canonicalize().ok();
            let dir = if range.starts_with("workspace:") {
                local.get(key).cloned().or(installed)
            } else {
                installed
            };
            let Some(dir) = dir.filter(|path| path.join("package.json").is_file()) else {
                project.missing.insert(key.clone());
                continue;
            };
            let manifest = read_manifest(&dir.join("package.json"), used)?;
            let name = manifest["name"].as_str().unwrap_or(key);
            let editable = local.get(name) == Some(&dir);
            project.add(key, dir, &manifest, editable, used)?;
        }
        project.add_built_in(used)?;
        Ok(project)
    }

    fn add_built_in(&mut self, used: &mut BTreeSet<PathBuf>) -> Result<(), String> {
        let Some(folder) = libraries().filter(|_| !self.root.join("library").is_dir()) else {
            return Ok(());
        };
        let mut found = vec![];
        for entry in fs::read_dir(folder).map_err(|e| e.to_string())? {
            let dir = entry.map_err(|e| e.to_string())?.path();
            if !dir.join("package.json").is_file() {
                continue;
            }
            let manifest: Value = read_manifest(&dir.join("package.json"), &mut BTreeSet::new())?;
            let name = manifest["name"].as_str().unwrap_or_default().to_owned();
            if self.packages.contains_key(&name) || self.workspaces.contains_key(&name) {
                return Ok(());
            }
            if name.starts_with("@gemma/") {
                found.push((name, dir, manifest));
            }
        }
        used.insert(folder.into());
        for (key, dir, manifest) in found {
            used.insert(dir.join("package.json"));
            self.missing.remove(&key);
            self.add(&key, dir, &manifest, false, used)?;
            let package = self.packages.get_mut(&key).unwrap();
            modules(&package.dir, &mut package.modules, used).map_err(|e| e.to_string())?;
            for path in package.nodes.values() {
                package.modules.remove(path);
            }
        }
        Ok(())
    }

    fn add(
        &mut self,
        key: &str,
        dir: PathBuf,
        manifest: &Value,
        editable: bool,
        used: &mut BTreeSet<PathBuf>,
    ) -> Result<(), String> {
        let project = self;
        let name = manifest["name"].as_str().unwrap_or(key).to_owned();
        let nodes = declarations(&dir, manifest)?;
        let renames: BTreeMap<String, Rename> = manifest["gemma"]
            .get("renames")
            .cloned()
            .map(serde_json::from_value)
            .transpose()
            .map_err(|e| format!("{}: gemma.renames: {e}", dir.display()))?
            .unwrap_or_default();
        for (id, rule) in &renames {
            rule.validate().map_err(|e| format!("{key}#{id}: {e}"))?;
            if rule.to.is_some() && nodes.contains_key(id) {
                return Err(format!("{key}#{id} is still declared in gemma.nodes"));
            }
        }
        let retired: BTreeMap<String, Retired> = manifest["gemma"]
            .get("retired")
            .cloned()
            .map(serde_json::from_value)
            .transpose()
            .map_err(|e| format!("{}: gemma.retired: {e}", dir.display()))?
            .unwrap_or_default();
        for (id, path) in &nodes {
            project.nodes.insert(format!("{key}#{id}"), path.clone());
        }
        let mut shared = BTreeSet::new();
        if editable {
            modules(&dir, &mut shared, used).map_err(|e| e.to_string())?;
            for path in nodes.values() {
                shared.remove(path);
            }
        }
        let label = Label::read(key, manifest);
        project.labels.insert(key.into(), label);
        project.packages.insert(
            key.into(),
            Package {
                name,
                dir,
                editable,
                nodes,
                renames,
                retired,
                modules: shared,
                version: manifest["version"].as_str().unwrap_or("").into(),
                dependencies: dependencies(
                    manifest,
                    &["optionalDependencies", "peerDependencies", "dependencies"],
                ),
            },
        );
        Ok(())
    }

    pub fn restore(root: &Path) -> Result<(), String> {
        Self::install(root, false)
    }

    pub fn reinstall(root: &Path) -> Result<(), String> {
        Self::install(root, true)
    }

    fn install(root: &Path, again: bool) -> Result<(), String> {
        let Ok(wanted) = fs::read(root.join("bun.lock")) else {
            return Ok(());
        };
        let folder = root.join("node_modules");
        let mut mark = fs::create_dir_all(&folder).and_then(|()| {
            let mut options = fs::File::options();
            let options = options.read(true).write(true).create(true).truncate(false);
            let file = options.open(folder.join(".gemma"))?;
            file.lock()?;
            Ok(file)
        });
        let mut present = vec![];
        if let Ok(file) = &mut mark {
            let _ = file.read_to_end(&mut present);
        }
        let manifest = fs::read(root.join("package.json")).unwrap_or_default();
        let wanted = Sha256::digest([wanted, manifest].concat());
        if !again && present == wanted[..] {
            return Ok(());
        }
        let output = bun_command()?
            .current_dir(root)
            .args([
                "install",
                "--frozen-lockfile",
                "--ignore-scripts",
                "--no-progress",
            ])
            .output()
            .map_err(|e| format!("Cannot restore Bun packages: {e}"))?;
        if !output.status.success() {
            return Err(format!(
                "Bun could not restore packages: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        if let Ok(file) = &mut mark {
            let _ = file.set_len(0).and_then(|()| {
                file.rewind()?;
                file.write_all(&wanted)
            });
        }
        Ok(())
    }

    pub fn resolve(&self, key: &str) -> Result<&str, String> {
        if let Some((key, _)) = self.nodes.get_key_value(key) {
            return Ok(key);
        }
        let current = current_kind(key);
        let mut matches = self.nodes.keys().filter(|id| {
            current_kind(id) == current || id.split_once('#').is_some_and(|(_, node)| node == key)
        });
        let found = matches
            .next()
            .ok_or_else(|| format!("Missing node {key}"))?;
        if matches.next().is_some() {
            return Err(format!(
                "Ambiguous node {key}. Use a package-qualified name."
            ));
        }
        Ok(found)
    }

    pub fn is_retired_kind(&self, key: &str) -> bool {
        current_kind(key) != key
            || key.split_once('#').is_some_and(|(package, id)| {
                self.packages
                    .get(package)
                    .and_then(|p| p.renames.get(id))
                    .is_some_and(|rule| rule.to.is_some())
            })
    }

    pub fn apply_renames(&self, graph: &mut Graph) -> Result<(), String> {
        self.rename(graph)?;
        for (name, package) in &self.packages {
            for (id, rule) in &package.retired {
                if package.nodes.contains_key(id) {
                    rule.mark(&format!("{name}#{id}"), graph);
                }
            }
        }
        Ok(())
    }

    fn rename(&self, graph: &mut Graph) -> Result<(), String> {
        let rule = |kind: &str| {
            let (name, id) = kind.split_once('#')?;
            let (name, package) = self.packages.get_key_value(name)?;
            let (id, rule) = package.renames.get_key_value(id)?;
            Some((name, package, id, rule))
        };
        let mut rules = BTreeMap::new();
        for node in &graph.nodes {
            let found = rule(&node.kind).or_else(|| rule(&current_kind(&node.kind)));
            let Some((name, package, id, rule)) = found else {
                continue;
            };
            let target = rule.to.as_deref().unwrap_or(id);
            if !package.nodes.contains_key(target) {
                return Err(format!(
                    "{}: missing rename target {name}#{target}",
                    node.kind
                ));
            }
            for (old, new) in &rule.inputs {
                if node.config.contains_key(old) && node.config.contains_key(new) {
                    return Err(format!("{} has settings for both {old} and {new}", node.id));
                }
            }
            rules.insert(node.id.clone(), (format!("{name}#{target}"), rule));
        }
        if rules.is_empty() {
            return Ok(());
        }
        for wire in &mut graph.connections {
            if let Some((_, rule)) = rules.get(&wire.to.node)
                && let Some(port) = rule.inputs.get(&wire.to.port)
            {
                wire.to.port.clone_from(port);
            }
            if let Some((_, rule)) = rules.get(&wire.from.node)
                && let Some(port) = rule.outputs.get(&wire.from.port)
            {
                wire.from.port.clone_from(port);
            }
        }
        for node in &mut graph.nodes {
            let Some((kind, rule)) = rules.remove(&node.id) else {
                continue;
            };
            node.kind = kind;
            for (old, new) in &rule.inputs {
                if let Some(value) = node.config.shift_remove(old) {
                    node.config.insert(new.clone(), value);
                }
                if node.pinned_inputs.remove(old) {
                    node.pinned_inputs.insert(new.clone());
                }
            }
        }
        Ok(())
    }

    pub fn engine(&self, graph: &Graph) -> Result<Engine, Error> {
        let mut engine = Engine::in_project(&self.root, crate::embedded_prelude(), None)?;
        for node in &graph.nodes {
            if engine.metadata(&node.kind).is_none() {
                self.register(&mut engine, &node.kind)?;
            }
        }
        Ok(engine)
    }

    pub fn register(&self, engine: &mut Engine, kind: &str) -> Result<(), Error> {
        let key = self.resolve(kind).map_err(Error::Runtime)?;
        let path = &self.nodes[key];
        let source = fs::read_to_string(path)
            .map_err(|e| Error::Runtime(format!("{}: {e}", path.display())))?;
        engine.register_at(kind, &source, Some(path))
    }
}
