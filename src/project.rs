#[cfg(not(target_family = "wasm"))]
use crate::trust;
use crate::words::misread;
#[cfg(not(target_family = "wasm"))]
use crate::{Engine, Error, Graph};
use gemma_shared::Real as _;
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{ErrorKind, Read, Seek, Write},
    path::{Component, Path, PathBuf},
    sync::LazyLock,
};

pub const SHIPPED: bool = cfg!(feature = "shipped");
const SHARED: &str = "node_modules/@gemma";

pub fn libraries() -> Option<&'static Path> {
    static FOLDER: LazyLock<Option<PathBuf>> = LazyLock::new(|| {
        let program = std::env::current_exe().ok();
        let beside = program.as_deref().and_then(Path::parent);
        let checkout = (!SHIPPED).then_some(Path::new(env!("CARGO_MANIFEST_DIR")));
        let folders = [checkout, beside].into_iter().flatten();
        let mut folders = folders.map(|dir| dir.join("libraries"));
        let folder = folders.find(|dir| dir.join("core/package.json").is_file())?;
        folder.real().ok()
    });
    FOLDER.as_deref()
}

pub fn linked(root: &Path) -> Option<PathBuf> {
    let around = root.ancestors().skip(1);
    let mut links = around.map(|dir| dir.join(SHARED));
    let link = links.find(|link| link.is_symlink())?;
    link.real().ok()
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Project {
    pub root: PathBuf,
    pub libraries: Option<PathBuf>,
    pub packages: BTreeMap<String, Package>,
    pub labels: BTreeMap<String, Label>,
    pub workspaces: BTreeMap<String, PathBuf>,
    pub nodes: BTreeMap<String, PathBuf>,
    pub gone: BTreeMap<String, PathBuf>,
    pub dependencies: BTreeMap<String, String>,
    pub missing: BTreeSet<String>,
    pub modules: BTreeSet<PathBuf>,
    pub manifests: BTreeMap<PathBuf, Vec<u8>>,
    pub problems: BTreeMap<PathBuf, String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    pub name: String,
    pub version: String,
    pub dir: PathBuf,
    pub editable: bool,
    pub dependencies: BTreeMap<String, String>,
    pub nodes: BTreeMap<String, PathBuf>,
    pub modules: BTreeSet<PathBuf>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Label {
    pub name: String,
    pub description: String,
    pub groups: Vec<(String, Vec<String>)>,
}

impl Label {
    fn read(key: &str, manifest: &Value) -> Self {
        let line = |text: &Value| {
            let words: Vec<_> = text.as_str()?.split_whitespace().collect();
            (!words.is_empty()).then(|| words.join(" "))
        };
        let gemma = &manifest["gemma"];
        let nodes = |list: &Value| {
            let nodes = list.as_array().into_iter().flatten();
            nodes.filter_map(|id| id.as_str().map(Into::into)).collect()
        };
        let groups = gemma["groups"].as_object().into_iter().flatten();
        Self {
            groups: groups
                .map(|(name, list)| (name.clone(), nodes(list)))
                .collect(),
            name: line(&gemma["name"]).unwrap_or_else(|| key.into()),
            description: line(&manifest["description"]).unwrap_or_default(),
        }
    }
}

pub fn moved(path: &Path, from: &Path, to: &Path) -> PathBuf {
    match path.strip_prefix(from) {
        Ok(rest) => to.iter().chain(rest).collect(),
        Err(_) => path.to_owned(),
    }
}

impl Project {
    pub fn moved(&self, from: &Path, to: &Path) -> Self {
        let place = |path: &PathBuf| moved(path, from, to);
        let named = |paths: &BTreeMap<String, PathBuf>| {
            let paths = paths.iter();
            paths
                .map(|(key, path)| (key.clone(), place(path)))
                .collect()
        };
        let packages = self.packages.iter().map(|(key, package)| {
            let package = Package {
                dir: place(&package.dir),
                nodes: named(&package.nodes),
                modules: package.modules.iter().map(place).collect(),
                ..package.clone()
            };
            (key.clone(), package)
        });
        let (manifests, problems) = (self.manifests.iter(), self.problems.iter());
        Self {
            root: place(&self.root),
            libraries: self.libraries.as_ref().map(place),
            packages: packages.collect(),
            workspaces: named(&self.workspaces),
            nodes: named(&self.nodes),
            gone: named(&self.gone),
            modules: self.modules.iter().map(place).collect(),
            manifests: manifests
                .map(|(path, text)| (place(path), text.clone()))
                .collect(),
            problems: problems
                .map(|(path, text)| (place(path), text.clone()))
                .collect(),
            ..self.clone()
        }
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

pub fn complaints(said: &str) -> String {
    let errors = said.lines().filter_map(|line| line.strip_prefix("error: "));
    let errors: Vec<_> = errors.collect();
    let (mut away, mut told) = (BTreeSet::new(), vec![]);
    for error in &errors {
        if let Some((_, what)) = error.split_once(" downloading ") {
            away.extend(what.split(' ').next_back());
        } else if let Some(name) = unknown_package(error) {
            told.push(format!("There is no package {name}."));
        } else if let Some((version, name)) = unknown_version(error) {
            told.push(format!("There is no version {version} of {name}."));
        } else if !error.ends_with(" failed to resolve") {
            told.push((*error).into());
        }
    }
    if !away.is_empty() {
        let mut names: Vec<_> = away.iter().take(3).copied().collect();
        let more = format!("{} more", away.len() - names.len());
        if away.len() > names.len() {
            names.push(&more);
        }
        let last = names.pop().unwrap_or_default();
        let names = match names.is_empty() {
            true => last.to_owned(),
            false => format!("{} and {last}", names.join(", ")),
        };
        told.push(format!(
            "The download of {names} failed. Check the internet connection."
        ));
    }
    match (errors.is_empty(), told.is_empty()) {
        (true, _) => said.trim().into(),
        (_, true) => errors.join("\n"),
        _ => told.join("\n"),
    }
}

fn unknown_package(error: &str) -> Option<String> {
    let address = error.strip_prefix("GET ")?.strip_suffix(" - 404")?;
    let name = address.splitn(4, '/').nth(3)?;
    Some(name.replace("%2f", "/"))
}

fn unknown_version(error: &str) -> Option<(&str, &str)> {
    let rest = error.strip_prefix("No version matching \"")?;
    let (version, rest) = rest.split_once("\" found for specifier \"")?;
    Some((version, rest.split_once('"')?.0))
}

#[test]
fn package_errors_are_told_in_plain_sentences() {
    let said = |errors: &str| complaints(&format!("bun install v1\n{errors}"));
    assert_eq!(
        said(
            "error: ConnectionRefused downloading package manifest a\n\n\
            error: DNSResolveFailed downloading tarball b@1.0.0\nerror: a@^1 failed to resolve"
        ),
        "The download of a and b@1.0.0 failed. Check the internet connection."
    );
    assert_eq!(
        said("error: GET https://registry.npmjs.org/@a%2fb - 404"),
        "There is no package @a/b."
    );
    assert_eq!(
        said("error: No version matching \"99\" found for specifier \"a\" (but package exists)"),
        "There is no version 99 of a."
    );
    assert_eq!(
        said("error: a@99 failed to resolve"),
        "a@99 failed to resolve"
    );
}

pub fn no_folder(dir: &Path) -> String {
    format!("The folder {} does not exist.", dir.display())
}

fn parse(manifest: &[u8]) -> Result<Value, String> {
    let entries: Map<String, Value> = serde_json::from_slice(manifest).map_err(|e| misread(&e))?;
    Ok(entries.into())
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

pub const SCRIPTS: [&str; 8] = ["tsx", "jsx", "mts", "ts", "mjs", "js", "cts", "cjs"];

fn script(path: &Path) -> Option<usize> {
    let kind = path.extension()?;
    SCRIPTS.iter().position(|script| kind == *script)
}

pub fn module_file(path: &Path) -> bool {
    script(path).is_some()
        && path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|name| !name.starts_with('.') && !name.ends_with(".d.ts"))
}

fn modules(dir: &Path, files: &mut BTreeSet<PathBuf>, used: &mut BTreeSet<PathBuf>) {
    used.insert(dir.into());
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if kind.is_dir()
            && !entry.file_name().to_string_lossy().starts_with('.')
            && entry.file_name() != "node_modules"
            && entry.file_name() != "target"
        {
            modules(&path, files, used);
        } else if kind.is_file() && module_file(&path) {
            files.insert(path);
        }
    }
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

fn members(root: &Path, manifest: &Value, used: &mut BTreeSet<PathBuf>) -> BTreeSet<PathBuf> {
    let mut paths = BTreeSet::new();
    let workspace = &manifest["workspaces"];
    let patterns = workspace
        .as_array()
        .or_else(|| workspace["packages"].as_array());
    for pattern in patterns.into_iter().flatten().filter_map(Value::as_str) {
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
        for path in glob::glob(&glob).into_iter().flatten().flatten() {
            if excluded {
                paths.remove(&path);
            } else {
                paths.insert(path);
            }
        }
    }
    paths
}

impl Project {
    pub fn open(dir: impl AsRef<Path>) -> Result<Self, String> {
        Self::open_tracked(dir, libraries(), false, None, &mut BTreeSet::new())
    }

    pub fn open_tracked(
        dir: impl AsRef<Path>,
        libraries: Option<&Path>,
        apart: bool,
        last: Option<&Self>,
        used: &mut BTreeSet<PathBuf>,
    ) -> Result<Self, String> {
        let dir = dir.as_ref();
        let root = dir.real().map_err(|e| match e.kind() {
            ErrorKind::NotFound => no_folder(dir),
            _ => format!("{}: {e}", dir.display()),
        })?;
        let mut project = Self {
            root: root.clone(),
            libraries: libraries.map(Path::to_owned),
            manifests: last.map(|last| last.manifests.clone()).unwrap_or_default(),
            ..Self::default()
        };
        let file = root.join("package.json");
        used.insert(file.clone());
        let read = (!apart && file.exists()).then(|| project.manifest(&file, used));
        let data = read.flatten().unwrap_or_default();
        project.dependencies = dependencies(&data, &["dependencies"]);
        for path in members(&root, &data, used) {
            let Some(manifest) = project.manifest(&path, used) else {
                continue;
            };
            if let Some(name) = manifest["name"].as_str()
                && let Ok(dir) = path.parent().unwrap().real()
                && dir.starts_with(&root)
            {
                if let Some(other) = project.workspaces.get(name) {
                    let other = other.strip_prefix(&root).unwrap_or(other);
                    let reason = format!("{} has the same name", other.display());
                    project.problem(&path, reason);
                } else {
                    project.workspaces.insert(name.into(), dir);
                }
            }
        }
        let local = project.workspaces.clone();
        project.nodes = project.declarations(&root, &data);
        let dir = root.join("nodes");
        used.insert(dir.clone());
        let entries = fs::read_dir(&dir).into_iter().flatten().flatten();
        let mut files: Vec<_> = entries.map(|entry| entry.path()).collect();
        files.retain(|path| module_file(path));
        files.sort_by_key(|path| script(path));
        for path in files {
            used.insert(path.clone());
            if !path.is_file() || project.nodes.values().any(|file| *file == path) {
                continue;
            }
            let stem = path.file_stem().unwrap().to_string_lossy().to_string();
            if stem.contains('#') || stem.trim().is_empty() {
                project.problem(&path, "a node cannot have this name");
            } else {
                project.nodes.entry(stem).or_insert(path);
            }
        }
        modules(&root.join("modules"), &mut project.modules, used);
        for (name, dir) in &local {
            if !project.dependencies.contains_key(name) {
                modules(dir, &mut project.modules, used);
            }
        }
        for (key, range) in project.dependencies.clone() {
            let key = &key;
            if !package_name(key) {
                project.problem(&file, format!("{key:?} is not the name of a package"));
                continue;
            }
            let link = project.root.join("node_modules").join(key);
            used.insert(link.join("package.json"));
            let installed = link.real().ok();
            let dir = if range.starts_with("workspace:") {
                local.get(key).cloned().or(installed)
            } else {
                installed
            };
            let found = dir.map(|dir| (dir.join("package.json"), dir));
            let found = found.filter(|(file, _)| file.is_file());
            let Some((dir, manifest)) =
                found.and_then(|(file, dir)| Some((dir, project.manifest(&file, used)?)))
            else {
                project.missing.insert(key.clone());
                continue;
            };
            let name = manifest["name"].as_str().unwrap_or(key);
            let editable = local.get(name) == Some(&dir);
            project.add(key, dir, &manifest, editable, used);
        }
        project.add_built_in(used);
        project.manifests.retain(|file, _| used.contains(file));
        project.problems.retain(|file, _| used.contains(file));
        Ok(project)
    }

    fn problem(&mut self, file: &Path, reason: impl ToString) {
        let reason = || reason.to_string();
        self.problems.entry(file.into()).or_insert_with(reason);
    }

    pub fn trouble(&self) -> Option<String> {
        let (file, reason) = self.problems.first_key_value()?;
        let file = file.strip_prefix(&self.root).unwrap_or(file);
        Some(format!("{}: {reason}", file.display()))
    }

    fn manifest(&mut self, file: &Path, used: &mut BTreeSet<PathBuf>) -> Option<Value> {
        used.insert(file.into());
        let text = fs::read(file).map_err(|e| e.to_string());
        match text.and_then(|text| Ok((parse(&text)?, text))) {
            Ok((manifest, text)) => {
                self.manifests.insert(file.into(), text);
                Some(manifest)
            }
            Err(error) => {
                self.problem(file, error);
                parse(self.manifests.get(file)?).ok()
            }
        }
    }

    fn declarations(&mut self, dir: &Path, manifest: &Value) -> BTreeMap<String, PathBuf> {
        let mut nodes = BTreeMap::new();
        let place = dir.join("package.json");
        let Some(declared) = manifest["gemma"].get("nodes") else {
            return nodes;
        };
        let Some(entries) = declared.as_object() else {
            self.problem(&place, "gemma.nodes must be an object");
            return nodes;
        };
        for (key, path) in entries {
            let path = Path::new(path.as_str().unwrap_or_default());
            let file = dir.join(path.strip_prefix(".").unwrap_or(path));
            let mut parts = path.components();
            let inside = parts.all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
                && file.real().map_or(true, |actual| actual.starts_with(dir));
            if key.trim().is_empty() || key.contains(['#', '/', '\\']) {
                self.problem(
                    &place,
                    format!("gemma.nodes: a node cannot be called {key:?}"),
                );
            } else if !module_file(path) || !inside {
                let reason = format!("gemma.nodes: {key:?} must name a script in this package");
                self.problem(&place, reason);
            } else {
                nodes.insert(key.clone(), file);
            }
        }
        nodes
    }

    fn add_built_in(&mut self, used: &mut BTreeSet<PathBuf>) {
        let Some(folder) = self.libraries.clone() else {
            return;
        };
        let mut found = vec![];
        let mut files = BTreeSet::from([folder.clone()]);
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let dir = entry.path();
            let file = dir.join("package.json");
            let read = file.is_file().then(|| self.manifest(&file, &mut files));
            let Some(manifest) = read.flatten() else {
                continue;
            };
            let name = manifest["name"].as_str().unwrap_or_default().to_owned();
            if self.packages.contains_key(&name) || self.workspaces.contains_key(&name) {
                return;
            }
            if name.starts_with("@gemma/") {
                found.push((name, dir, manifest));
            }
        }
        used.extend(files);
        for (key, dir, manifest) in found {
            self.missing.remove(&key);
            self.add(&key, dir, &manifest, false, used);
            let package = self.packages.get_mut(&key).unwrap();
            modules(&package.dir, &mut package.modules, used);
            for path in package.nodes.values() {
                package.modules.remove(path);
            }
        }
    }

    fn add(
        &mut self,
        key: &str,
        dir: PathBuf,
        manifest: &Value,
        editable: bool,
        used: &mut BTreeSet<PathBuf>,
    ) {
        let project = self;
        let name = manifest["name"].as_str().unwrap_or(key).to_owned();
        let nodes = project.declarations(&dir, manifest);
        for (id, path) in &nodes {
            project.nodes.insert(format!("{key}#{id}"), path.clone());
        }
        let mut shared = BTreeSet::new();
        if editable {
            modules(&dir, &mut shared, used);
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
                modules: shared,
                version: manifest["version"].as_str().unwrap_or("").into(),
                dependencies: dependencies(
                    manifest,
                    &["optionalDependencies", "peerDependencies", "dependencies"],
                ),
            },
        );
    }

    #[cfg(not(target_family = "wasm"))]
    pub fn restore(root: &Path) -> Result<bool, String> {
        Self::install(root, false)
    }

    #[cfg(not(target_family = "wasm"))]
    pub fn reinstall(root: &Path) -> Result<bool, String> {
        Self::install(root, true)
    }

    #[cfg(not(target_family = "wasm"))]
    fn packages(root: &Path) -> Option<[u8; 32]> {
        let lock = fs::read(root.join("bun.lock")).ok()?;
        let manifest = fs::read(root.join("package.json")).unwrap_or_default();
        Some(Sha256::digest([lock, manifest].concat()).into())
    }

    #[cfg(not(target_family = "wasm"))]
    pub fn needs_packages(root: &Path) -> bool {
        Self::packages(root).is_some_and(|wanted| {
            fs::read(root.join("node_modules/.gemma")).ok().as_deref() != Some(&wanted)
        })
    }

    #[cfg(not(target_family = "wasm"))]
    fn install(root: &Path, again: bool) -> Result<bool, String> {
        let Some(wanted) = Self::packages(root) else {
            return Ok(false);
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
        if !again && present == wanted[..] {
            return Ok(false);
        }
        let output = trust::bun(root)?
            .args([
                "install",
                "--frozen-lockfile",
                "--ignore-scripts",
                "--no-progress",
            ])
            .output()
            .map_err(|e| format!("Could not install packages. {e}"))?;
        if !output.status.success() {
            let said = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Could not install packages. {}", complaints(&said)));
        }
        if let Ok(file) = &mut mark {
            let _ = file.set_len(0).and_then(|()| {
                file.rewind()?;
                file.write_all(&wanted)
            });
        }
        Ok(true)
    }

    fn absent(&self, kind: &str) -> String {
        let trouble = self.trouble().map(|trouble| format!(". {trouble}"));
        format!("Missing node {kind}{}", trouble.unwrap_or_default())
    }
}

#[cfg(not(target_family = "wasm"))]
impl Project {
    pub fn engine(&self, graph: &Graph) -> Result<Engine, Error> {
        let mut engine = Engine::in_project(&self.root, crate::embedded_prelude(), None)?;
        for node in &graph.nodes {
            self.equip(&mut engine, &node.kind)?;
        }
        Ok(engine)
    }

    pub fn equip(&self, engine: &mut Engine, kind: &str) -> Result<(), Error> {
        if engine.metadata(kind).is_some() {
            return Ok(());
        }
        self.register(engine, kind)
    }

    pub fn register(&self, engine: &mut Engine, kind: &str) -> Result<(), Error> {
        let path = (self.nodes.get(kind)).ok_or_else(|| Error::Runtime(self.absent(kind)))?;
        let source = fs::read_to_string(path)
            .map_err(|e| Error::Runtime(format!("{}: {e}", path.display())))?;
        let shipped = self
            .libraries
            .as_ref()
            .is_some_and(|dir| path.starts_with(dir));
        let signature = if shipped {
            None
        } else {
            let checker = crate::checker::Checker::for_project(&self.root);
            let analysis = checker.check(
                &self.root,
                std::iter::once((path.as_path(), source.as_str())),
                None,
            );
            analysis.verify().map_err(Error::Runtime)?;
            analysis.signature(path).map_err(Error::Runtime)?
        };
        engine.register_signed_at(kind, &source, Some(path), signature.as_deref())
    }
}
