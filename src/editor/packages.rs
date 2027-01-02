use super::{
    catalog::Catalog,
    disk::{blank, rights, stage},
    sources::{Sources, split},
    stash::{self, Manifest, Trashed, nodes},
    types::PRIVATE,
};
use crate::naming::flaw;
use gemma::{
    Project,
    project::{complaints, module_file, package_name},
    trust,
    words::misread,
};
use gemma_shared::{Real as _, Stamp, publish, publish_folder};
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::Stdio,
    sync::Arc,
};

#[derive(Clone, Debug)]
pub enum Action {
    Create(String),
    Fork { package: String, name: String },
    Install { owner: String, spec: String },
    Update { owner: String, dependency: String },
    Remove { owner: String, dependency: String },
    Move { kind: String, target: String },
    Version { owner: String, version: String },
    Review(String),
    Pack(String),
    Publish(String),
    Why(String),
    Tree,
    Restore,
}

impl Action {
    pub fn changes_files(&self) -> bool {
        !matches!(
            self,
            Self::Review(_) | Self::Pack(_) | Self::Publish(_) | Self::Why(_) | Self::Tree
        )
    }
}

pub(super) fn owner_dir<'a>(project: &'a Project, owner: &str) -> Result<&'a Path, String> {
    if owner.is_empty() {
        return Ok(&project.root);
    }
    project
        .packages
        .get(owner)
        .filter(|p| p.editable)
        .map(|p| p.dir.as_path())
        .ok_or_else(|| format!("Make a copy of {owner} to edit it."))
}

fn run(root: &Path, args: &[&str]) -> Result<String, String> {
    run_in(root, root, args)
}

fn run_in(root: &Path, dir: &Path, args: &[&str]) -> Result<String, String> {
    let result = trust::bun(root)?
        .current_dir(dir)
        .args(args)
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    let text = [result.stdout, result.stderr]
        .into_iter()
        .map(|s| String::from_utf8_lossy(&s).trim().to_string())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    if !result.status.success() {
        return Err(if text.is_empty() {
            format!("Bun exited with {}", result.status)
        } else {
            complaints(&text)
        });
    }
    Ok(text)
}

fn install(root: &Path) -> Result<String, String> {
    run(
        root,
        &[
            "install",
            "--ignore-scripts",
            "--no-progress",
            "--linker",
            "isolated",
        ],
    )
}

fn read_json(file: &Path) -> Result<(String, Value), String> {
    let source = fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let data = serde_json::from_str(&source);
    let data = data.map_err(|e| format!("{}: {}", file.display(), misread(&e)))?;
    Ok((source, data))
}

fn pretty(data: &Value) -> String {
    serde_json::to_string_pretty(data).unwrap() + "\n"
}

fn changed(path: &Path) -> io::Error {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    io::Error::other(format!("{name} has just changed on disk. Try again."))
}

fn known(path: &Path, real: &Path, expected: &str) -> io::Result<Stamp> {
    let read = || io::Result::Ok((Stamp::entry(real)?, fs::read_to_string(real)?));
    match read() {
        Ok((stamp, text))
            if text == expected && path.real()? == real && Stamp::entry(real)? == stamp =>
        {
            Ok(stamp)
        }
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Err(changed(path)),
    }
}

#[derive(Debug, Default)]
pub(super) struct Written {
    pub trashed: Option<Trashed>,
    pub beside: Option<String>,
}

impl Written {
    pub(super) fn tell(&self, mut text: String) -> String {
        if let Some(beside) = &self.beside {
            text.push(' ');
            text.push_str(beside);
        }
        text
    }

    fn undo(&self, path: &Path, current: &str, previous: Option<&str>, error: String) -> String {
        let result = match previous {
            Some(old) => write(path, Some(current), Some(old)),
            None => path
                .real()
                .and_then(|real| known(path, &real, current))
                .and_then(|_| fs::remove_file(path))
                .map(|()| Self::default()),
        };
        let error = self.tell(error);
        match result {
            Ok(done) => done.tell(error),
            Err(e) => format!("{error} Could not restore {}. {e}", path.display()),
        }
    }
}

pub(super) fn write(
    path: &Path,
    expected: Option<&str>,
    source: Option<&str>,
) -> io::Result<Written> {
    let real = expected.map(|_| path.real()).transpose()?;
    let real = real.as_deref().unwrap_or(path);
    let fill = |text: &str| {
        let dir = real.parent().unwrap();
        fs::create_dir_all(dir)?;
        let mut file = blank(dir)?;
        file.write_all(text.as_bytes()).map(|()| file)
    };
    let file = source.map(fill).transpose()?;
    let there = expected.map(|text| known(path, real, text)).transpose()?;
    let Some(file) = file else {
        let trashed = stash::discard(path)?;
        return Ok(Written {
            trashed,
            beside: None,
        });
    };
    if there.is_some() {
        file.as_file().set_permissions(rights(real)?)?;
    }
    match publish(file.into_temp_path(), real, there.as_ref()) {
        Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => Err(changed(path)),
        done => Ok(Written {
            trashed: None,
            beside: done?,
        }),
    }
}

pub(super) fn copy_package(src: &Path, dst: &Path) -> io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let name = entry.file_name();
        if name == "node_modules"
            || name == ".git"
            || name == PRIVATE
            || name == ".npmrc"
            || name.to_string_lossy().starts_with(".env")
        {
            continue;
        }
        let kind = entry.file_type()?;
        if kind.is_file() {
            fs::copy(entry.path(), dst.join(&name))?;
        } else if kind.is_dir() {
            copy_package(&entry.path(), &dst.join(&name))?;
        }
    }
    Ok(())
}

fn project_manifest() -> Value {
    json!({"name":"gemma-project","type":"module","private":true,"trustedDependencies":[],"workspaces":["libraries/*"]})
}

fn create(project: &Project, name: &str, from: Option<&str>) -> Result<String, String> {
    if !package_name(name) || name.to_lowercase() != name || name.len() > 214 {
        return Err("Choose a lowercase npm name such as my-tools or @studio/math".into());
    }
    if project.dependencies.contains_key(name)
        || project.workspaces.contains_key(name)
        || project.packages.contains_key(name)
    {
        return Err(format!("{name} is already a dependency"));
    }
    let root = project.root.join("package.json");
    let (previous, mut manifest) = if root.exists() {
        let (old, manifest) = read_json(&root)?;
        (Some(old), manifest)
    } else {
        (None, project_manifest())
    };
    if manifest["workspaces"].is_null() {
        manifest["workspaces"] = json!([]);
    }
    let workspaces = if manifest["workspaces"].is_object() {
        &mut manifest["workspaces"]["packages"]
    } else {
        &mut manifest["workspaces"]
    };
    let globs = workspaces
        .as_array_mut()
        .ok_or("Expected a workspace list")?;
    if !globs.iter().any(|p| p == "libraries/*") {
        globs.push(json!("libraries/*"));
    }
    if !manifest["dependencies"].is_null() && !manifest["dependencies"].is_object() {
        return Err("Expected package dependencies to be an object".into());
    }
    manifest["dependencies"][name] = json!("workspace:*");
    let parent = project.root.join("libraries");
    fs::create_dir_all(&parent).map_err(|e| e.to_string())?;
    if !parent
        .real()
        .map_err(|e| e.to_string())?
        .starts_with(&project.root)
    {
        return Err("The folder of a package must be inside the project".into());
    }
    let library = parent.join(name.trim_start_matches('@').replace('/', "-"));
    if library.exists() {
        return Err(format!("{} already exists", library.display()));
    }
    let staging = stage(&parent).map_err(|e| e.to_string())?;
    let mut metadata = if let Some(key) = from {
        let package = project.packages.get(key).ok_or("Unknown package")?;
        copy_package(&package.dir, staging.path()).map_err(|e| e.to_string())?;
        let (_, mut data) = read_json(&staging.path().join("package.json"))?;
        data["name"] = json!(name);
        data["version"] = json!("0.1.0");
        if let Some(shown) = data["gemma"].get_mut("name") {
            *shown = json!(name);
        }
        data
    } else {
        json!({"name":name,"version":"0.1.0","type":"module","gemma":{"nodes":{}}})
    };
    if from.is_none() && !metadata["peerDependencies"].is_object() {
        metadata["peerDependencies"] = json!({});
    }
    if from.is_none() && metadata["peerDependencies"]["@gemma/core"].is_null() {
        metadata["peerDependencies"]["@gemma/core"] = json!("^0.1.0");
        metadata["peerDependenciesMeta"]["@gemma/core"] = json!({"optional":true});
    }
    fs::write(staging.path().join("package.json"), pretty(&metadata)).map_err(|e| e.to_string())?;
    let updated = pretty(&manifest);
    let written = write(&root, previous.as_deref(), Some(&updated)).map_err(|e| e.to_string())?;
    let place = library.display();
    let undo = |error| written.undo(&root, &updated, previous.as_deref(), error);
    publish_folder(staging, &library).map_err(|e| undo(e.to_string()))?;
    install(&project.root).map_err(|e| undo(format!("{e} The new folder is still in {place}.")))?;
    Ok(written.tell(format!("Made {name} in {place}.")))
}

pub(super) fn node_file(
    files: &mut Sources,
    stem: &str,
    expected: Option<&str>,
    source: Option<&str>,
) -> Result<Written, String> {
    let (owner, id) = split(stem);
    let dir = owner_dir(&files.project, owner)?;
    let manifest = dir.join("package.json");
    let (before, mut data) = read_json(&manifest)?;
    let known = files.project.manifests.get(&manifest);
    if known.map(Vec::as_slice) != Some(before.as_bytes()) {
        return Err(changed(&manifest).to_string());
    }
    let path = files.path(stem);
    if owner.is_empty() && data["gemma"]["nodes"].get(id).is_none() {
        return write(&path, expected, source).map_err(|e| e.to_string());
    }
    if !data["gemma"].is_null() && !data["gemma"].is_object() {
        return Err("Expected gemma to be an object in package.json".into());
    }
    let entry = &mut data["gemma"]["nodes"][id];
    if source.is_some() {
        if !entry.is_null() {
            return Err(format!("Node {stem} already exists"));
        }
        let rel = path.strip_prefix(dir).map_err(|e| e.to_string())?;
        *entry = json!(format!("./{}", rel.to_string_lossy().replace('\\', "/")));
    } else {
        if !entry.as_str().is_some_and(|v| dir.join(v) == path) {
            return Err(changed(&manifest).to_string());
        }
        data["gemma"]["nodes"].as_object_mut().unwrap().remove(id);
    }
    let change_file = source.is_some()
        || !files
            .project
            .nodes
            .iter()
            .any(|(other, file)| other != stem && file == &path);
    let mut done = Written::default();
    if change_file {
        done = write(&path, expected, source).map_err(|e| e.to_string())?;
    }
    let updated = pretty(&data);
    match write(&manifest, Some(&before), Some(&updated)) {
        Ok(written) => {
            if let Some(said) = written.beside {
                done.beside = Some(done.tell(said));
            }
        }
        Err(error) => {
            let error = done.tell(error.to_string());
            return Err(if change_file {
                match write(&path, source, expected) {
                    Ok(undone) => undone.tell(error),
                    Err(e) => format!("{error} Could not restore {}. {e}", path.display()),
                }
            } else {
                error
            });
        }
    }
    let manifests = &mut Arc::make_mut(&mut files.project).manifests;
    manifests.insert(manifest.clone(), updated.clone().into_bytes());
    if let Some(trashed) = &mut done.trashed {
        trashed.manifest = Some(Manifest {
            path: manifest,
            before,
            after: updated,
        });
    }
    Ok(done)
}

pub(super) fn module_path(project: &Project, owner: &str, name: &str) -> Result<PathBuf, String> {
    let dir = owner_dir(project, owner)?;
    let name = if Path::new(name).extension().is_none() {
        format!("{name}.ts")
    } else {
        name.to_owned()
    };
    let part = Path::new(&name);
    if !module_file(part) || name.contains('#') {
        return Err("Choose a JavaScript or TypeScript filename".into());
    }
    if let Some(flaw) = flaw(&name) {
        return Err(flaw);
    }
    Ok(if owner.is_empty() {
        dir.join("modules")
    } else {
        dir.to_owned()
    }
    .join(name))
}

pub(super) fn module_stands(project: &Project, path: &Path) -> bool {
    let mut packages = project.packages.values();
    let mut nodes = project.nodes.values();
    project.modules.contains(path)
        || project.problems.contains_key(path)
        || nodes.any(|node| node == path)
        || packages.any(|package| package.modules.contains(path))
}

impl Catalog {
    fn node_imports(&self) -> Result<Vec<Import>, String> {
        let project = &self.sources.project;
        let mut entries = Vec::new();
        for entry in self
            .entries
            .values()
            .filter(|e| e.listed && e.rejected.is_none() && nodes::id(&e.stem).is_none())
        {
            let Some(path) = project.nodes.get(&entry.stem) else {
                continue;
            };
            let package = project.packages.get(split(&entry.stem).0);
            let dir = package.map_or(&project.root, |p| &p.dir);
            entries.push((path.as_path(), entry.source.as_ref(), dir.as_path()));
        }
        imports(&project.root, &entries, true, project.libraries.as_deref())
    }

    fn usage(&self, name: &str) -> Result<String, String> {
        let project = &self.sources.project;
        let mut users = std::collections::BTreeSet::new();
        for import in self.node_imports()? {
            if import.name.as_deref() != Some(name) {
                continue;
            }
            for (kind, path) in &project.nodes {
                if *path == import.entry {
                    let via = if import.file == import.entry {
                        String::new()
                    } else {
                        format!(
                            " via {}",
                            import
                                .file
                                .strip_prefix(&project.root)
                                .unwrap_or(&import.file)
                                .display()
                        )
                    };
                    users.insert(format!("{kind}{via}"));
                }
            }
        }
        Ok(if users.is_empty() {
            "No node imports found".into()
        } else {
            format!(
                "Imported by {}\n{}",
                users.len(),
                users.into_iter().collect::<Vec<_>>().join("\n")
            )
        })
    }

    fn move_node(&mut self, kind: &str, target: &str) -> Result<String, String> {
        let entry = self.entries.get(kind).ok_or("Unknown node")?;
        let project = &self.sources.project;
        let (owner, id) = split(&entry.stem);
        if !entry.listed
            || !self.sources.writable(&entry.stem)
            || nodes::id(&entry.stem).is_some()
            || entry.rejected.is_some()
        {
            return Err("Only valid local nodes can be moved".into());
        }
        if target.is_empty() || owner == target {
            return Err("Choose a different package".into());
        }
        let stem = format!("{target}#{id}");
        if self.sources.nodes.contains_key(&stem) {
            return Err(format!("{stem} already exists"));
        }
        let source_dir = owner_dir(project, owner)?;
        let target_dir = owner_dir(project, target)?;
        let from = &project.nodes[&entry.stem];
        let dest = target_dir.join(from.strip_prefix(source_dir).map_err(|e| e.to_string())?);
        if dest.exists() {
            return Err(format!("{} already exists", dest.display()));
        }
        let mut files = std::collections::BTreeMap::new();
        for import in self.node_imports()? {
            if import.path.as_ref() == Some(from) && import.entry != *from {
                return Err(format!(
                    "{} is also imported by {}",
                    from.display(),
                    import.file.display()
                ));
            }
            if import.entry != *from || import.builtin {
                continue;
            }
            if let Some(dependency) = &import.name {
                if !project.packages[target]
                    .dependencies
                    .contains_key(dependency)
                {
                    return Err(format!(
                        "Add {dependency} to {target} before moving this node"
                    ));
                }
                continue;
            }
            let file = import
                .path
                .ok_or_else(|| format!("Unresolved import {}", import.specifier))?;
            if file == *from {
                continue;
            }
            let rel = file
                .strip_prefix(source_dir)
                .map_err(|_| format!("{} is outside the source package", file.display()))?;
            if !import.specifier.starts_with('.')
                || (!module_file(&file) && file.extension().is_none_or(|e| e != "json"))
                || rel.components().any(|c| c.as_os_str() == "node_modules")
                || rel == Path::new("package.json")
            {
                return Err(format!(
                    "Move {} into the target package first",
                    file.display()
                ));
            }
            let path = target_dir.join(rel);
            let source = fs::read_to_string(&file).map_err(|e| e.to_string())?;
            if path.exists() {
                if fs::read_to_string(&path).ok().as_deref() != Some(source.as_str()) {
                    return Err(format!("{} already has different contents", path.display()));
                }
            } else {
                files.insert(path, source);
            }
        }
        let mut created = Vec::new();
        let mut modified = self.sources.clone();
        Arc::make_mut(&mut modified.project)
            .nodes
            .insert(stem.clone(), dest.clone());
        let result = (|| -> Result<String, String> {
            for (path, source) in &files {
                write(path, None, Some(source)).map_err(|e| e.to_string())?;
                created.push((path, source));
            }
            let mut test = self.sources.engine()?;
            let types = self.sources.check(Some((&dest, &entry.source)), None);
            test.register_signed_at(
                &stem,
                &entry.source,
                Some(&dest),
                types.signature(&dest)?.as_deref(),
            )
            .map_err(|e| format!("Resolve imports in {target} before moving. {e}"))?;
            test.template(&stem, &[]).map_err(|e| e.to_string())?;
            let source = Some(&*entry.source);
            let added = modified
                .save(&stem, None, source)
                .map_err(|e| e.to_string())?;
            match modified.save(&entry.stem, source, None) {
                Ok(done) => Ok(added.tell(done.tell(format!("Moved to {target}.")))),
                Err(e) => {
                    let error = added.tell(e.to_string());
                    Err(match modified.save(&stem, source, None) {
                        Ok(done) => done.tell(error),
                        Err(e) => format!("{error} Could not undo the move. {e}"),
                    })
                }
            }
        })();
        if let Err(e) = result {
            for (path, source) in created {
                let _ = write(path, Some(source), None);
            }
            return Err(e);
        }
        Arc::make_mut(self.entries.get_mut(kind).unwrap()).stem = stem.clone();
        result
    }

    pub fn manage(&mut self, action: &Action) -> Result<String, String> {
        let project = &self.sources.project;
        let root = &project.root;
        let first = matches!(
            action,
            Action::Create(_) | Action::Fork { .. } | Action::Install { .. }
        );
        if !first && !root.join("package.json").is_file() {
            return Err("Create or add a package first".into());
        }
        match action {
            Action::Create(name) => create(project, name, None),
            Action::Fork { package, name } => create(project, name, Some(package)),
            Action::Install { owner, spec } => {
                let spec = spec.trim();
                if spec.starts_with('-') || spec.is_empty() || spec.contains(['\r', '\n']) {
                    return Err("Enter a package name, version, local directory, or archive".into());
                }
                let dir = owner_dir(project, owner)?;
                if !root.join("package.json").is_file() {
                    write(
                        &root.join("package.json"),
                        None,
                        Some(&pretty(&project_manifest())),
                    )
                    .map_err(|e| e.to_string())?;
                }
                let local;
                let spec = if project.workspaces.contains_key(spec) {
                    if owner == spec {
                        return Err("A package cannot depend on itself".into());
                    }
                    local = format!("{spec}@workspace:*");
                    &local
                } else {
                    spec
                };
                run_in(
                    root,
                    dir,
                    &[
                        "add",
                        "--ignore-scripts",
                        "--no-progress",
                        "--linker",
                        "isolated",
                        spec,
                    ],
                )?;
                Ok(format!("Added {}.", spec.trim_end_matches("@workspace:*")))
            }
            Action::Update { owner, dependency } | Action::Remove { owner, dependency } => {
                if !package_name(dependency) {
                    return Err("Invalid package name".into());
                }
                let (command, done) = match action {
                    Action::Remove { .. } => ("remove", "Removed"),
                    _ => ("update", "Updated"),
                };
                run_in(
                    root,
                    owner_dir(project, owner)?,
                    &[command, "--ignore-scripts", "--no-progress", dependency],
                )?;
                Ok(format!("{done} {dependency}."))
            }
            Action::Why(name) => {
                if !package_name(name) {
                    return Err("Invalid package name".into());
                }
                let why = run(root, &["why", name])?;
                let usage = self
                    .usage(name)
                    .unwrap_or_else(|e| format!("Cannot inspect node imports. {e}"));
                Ok(format!("{why}\n{usage}"))
            }
            Action::Tree => run(root, &["pm", "ls", "--all"]),
            Action::Restore => {
                let locked = root.join("bun.lock").is_file() && Project::reinstall(root).is_ok();
                if !locked {
                    install(root)?;
                }
                Ok("All packages are installed.".into())
            }
            Action::Review(name) => {
                let args = ["pm", "pack", "--ignore-scripts", "--dry-run"];
                let text = run_in(root, owner_dir(project, name)?, &args)?;
                let files = text.lines().filter_map(|line| line.strip_prefix("packed "));
                Ok(files.collect::<Vec<_>>().join("\n"))
            }
            Action::Version { owner, version } => {
                let next = semver::Version::parse(version)
                    .map_err(|e| format!("Invalid package version. {e}"))?;
                let manifest = owner_dir(project, owner)?.join("package.json");
                let (previous, mut data) = read_json(&manifest)?;
                data["version"] = json!(next.to_string());
                let current = pretty(&data);
                let written =
                    write(&manifest, Some(&previous), Some(&current)).map_err(|e| e.to_string())?;
                if let Err(error) = install(root) {
                    return Err(written.undo(&manifest, &current, Some(&previous), error));
                }
                Ok(written.tell(format!("{owner} is at version {next} now.")))
            }
            Action::Pack(name) => {
                let dir = owner_dir(project, name)?;
                let temp = stage(root).map_err(|e| e.to_string())?;
                let archive = temp.path().join("package.tgz");
                run_in(
                    root,
                    dir,
                    &[
                        "pm",
                        "pack",
                        "--ignore-scripts",
                        "--filename",
                        archive.to_str().ok_or("Invalid path")?,
                    ],
                )?;
                let folder = root.join("exports");
                fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
                let file = format!(
                    "{}-{}",
                    name.trim_start_matches('@').replace('/', "-"),
                    semver::Version::parse(
                        &project.packages.get(name).ok_or("Unknown package")?.version
                    )
                    .map_err(|e| e.to_string())?
                );
                for n in 0.. {
                    let target = folder.join(if n == 0 {
                        format!("{file}.tgz")
                    } else {
                        format!("{file}-{n}.tgz")
                    });
                    match fs::hard_link(&archive, &target) {
                        Ok(()) => return Ok(format!("Exported to {}.", target.display())),
                        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                        Err(e) => return Err(e.to_string()),
                    }
                }
                unreachable!()
            }
            Action::Publish(name) => {
                run_in(
                    root,
                    owner_dir(project, name)?,
                    &["publish", "--ignore-scripts"],
                )?;
                Ok(format!("Published {name}."))
            }
            Action::Move { kind, target } => self.move_node(kind, target),
        }
    }
}

#[derive(serde::Deserialize, Debug, Clone)]
pub(super) struct Import {
    pub entry: PathBuf,
    pub file: PathBuf,
    pub specifier: String,
    pub path: Option<PathBuf>,
    pub builtin: bool,
    pub name: Option<String>,
}

pub(super) fn imports(
    root: &Path,
    entries: &[(&Path, &str, &Path)],
    recursive: bool,
    libraries: Option<&Path>,
) -> Result<Vec<Import>, String> {
    let mut process = trust::bun(root)?
        .arg("--no-install")
        .arg(gemma::script("imports.js")?)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let payload = serde_json::to_writer(
        process.stdin.take().unwrap(),
        &json!({"entries":entries,"recursive":recursive,"libraries":libraries,"linked":gemma::project::linked(root)}),
    );
    let output = process.wait_with_output().map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().into());
    }
    payload.map_err(|e| e.to_string())?;
    serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::{
        Worker,
        catalog::{Destination, node_at},
        sources::Paths,
        workspace::{Layout, Workspace},
    };
    use crate::patience::soon;
    use futures::StreamExt as _;

    fn project() -> (tempfile::TempDir, Paths) {
        let folder = tempfile::tempdir_in("target").unwrap();
        let root = folder.path().real().unwrap();
        fs::write(root.join("package.json"),pretty(&json!({"name":"project","workspaces":["libraries/*"],"private":true,"trustedDependencies":[]}))).unwrap();
        (folder, Paths { root })
    }

    fn catalog(paths: &Paths) -> Catalog {
        Catalog::open(paths.read().unwrap()).unwrap().1
    }

    #[test]
    fn a_new_library_takes_a_node_and_its_modules_and_gets_more_of_them() {
        let (_dir, paths) = project();
        let root = &paths.root;
        fs::create_dir(root.join("modules")).unwrap();
        fs::create_dir(root.join("nodes")).unwrap();
        fs::write(
            root.join("modules/double.ts"),
            "export const twice = (value:number) => value * 2;",
        )
        .unwrap();
        fs::write(
            root.join("nodes/scale.ts"),
            r#"
          import { twice } from "../modules/double.ts";
          import { gp } from "@gemma/core";
          export default class {
            static meta = { name: "Scale" };
            n = 2;
            static test = 'fields n:number; in n; out scaled:number';
            execute({ n }) { return { scaled: twice(n) }; }
            display() { return gp.text(this.n); }
          }
        "#,
        )
        .unwrap();
        let package = "@me/filters";
        let empty = Project::open(root).unwrap();
        assert!(create(&empty, "../oops", None).is_err());
        create(&empty, package, None).unwrap();
        let (mut doc, mut library) = Catalog::open(paths.read().unwrap()).unwrap();
        library.ensure(&mut doc, "scale").unwrap();
        doc.add("scale").unwrap();
        library
            .manage(&Action::Move {
                kind: "scale".into(),
                target: package.into(),
            })
            .unwrap();
        let saved = Workspace::capture(
            &doc.graph,
            &library.entries,
            doc.live.interfaces(),
            &Default::default(),
            Layout::default(),
        );
        assert_eq!(saved.graph.nodes[0].kind, "@me/filters#scale");
        let (mut doc, mut library) = Catalog::open(paths.read().unwrap()).unwrap();
        saved.apply(&mut doc, &mut library).unwrap();
        doc.live.refresh(&[doc.graph.nodes[0].id.clone()]).unwrap();
        assert_eq!(
            doc.live.results()[&doc.graph.nodes[0].id]["scaled"],
            json!(4)
        );
        assert!(
            library
                .usage("@gemma/core")
                .unwrap()
                .contains("@me/filters#scale")
        );
        assert!(
            library
                .manage(&Action::Tree)
                .unwrap()
                .contains("@me/filters")
        );
        assert!(run(root, &["why", package]).unwrap().contains("filters"));
        let path = module_path(&library.sources.project, package, "triple.ts").unwrap();
        library
            .apply(
                &mut doc,
                Destination::File {
                    path: path.clone(),
                    expected: None,
                },
                "export const triple = (v:number) => v*3;".into(),
            )
            .unwrap();
        assert!(path.is_file());
        library
            .apply(
                &mut doc,
                Destination::NewIn(package.into()),
                r#"
            import { triple } from "./triple.ts";
            export default class {
              static meta = { name: "Triple" };
              static test = 'out n:number';
              execute() { return { n: triple(10) }; }
            }
        "#
                .into(),
            )
            .unwrap();
        let library = catalog(&paths);
        assert!(library.entries["@me/filters#triple-2"].rejected.is_none());
    }

    #[test]
    fn a_packed_library_works_elsewhere_and_a_copy_of_it_stays_when_it_goes() {
        let (_dir, paths) = project();
        let (root, package) = (&paths.root, "@me/filters");
        catalog(&paths)
            .manage(&Action::Create(package.into()))
            .unwrap();
        let (mut doc, mut library) = Catalog::open(paths.read().unwrap()).unwrap();
        let twice = "export const twice = (value:number) => value * 2;";
        let path = module_path(&library.sources.project, package, "double.ts").unwrap();
        fs::write(path, twice).unwrap();
        let scale = r#"
            import { twice } from "./double.ts";
            export default class {
              static meta = { name: "Scale" };
              static test = 'out n:number';
              execute() { return { n: twice(2) }; }
            }
        "#;
        library
            .apply(&mut doc, Destination::NewIn(package.into()), scale.into())
            .unwrap();
        library.manage(&Action::Pack(package.into())).unwrap();
        let archive = root.join("exports/me-filters-0.1.0.tgz");
        assert!(archive.is_file());
        let (_other, other) = project();
        catalog(&other)
            .manage(&Action::Install {
                owner: String::new(),
                spec: archive.display().to_string(),
            })
            .unwrap();
        let mut installed = catalog(&other);
        assert!(!installed.sources.writable("@me/filters#scale"));
        assert!(installed.entries["@me/filters#scale"].rejected.is_none());
        installed
            .manage(&Action::Fork {
                package: package.into(),
                name: "local-copy".into(),
            })
            .unwrap();
        let mut fork = catalog(&other);
        assert!(fork.sources.writable("local-copy#scale"));
        assert!(fork.entries["local-copy#scale"].rejected.is_none());
        fork.manage(&Action::Remove {
            owner: String::new(),
            dependency: package.into(),
        })
        .unwrap();
        let locked = fs::read(other.root.join("bun.lock")).unwrap();
        Project::restore(&other.root).unwrap();
        assert_eq!(fs::read(other.root.join("bun.lock")).unwrap(), locked);
        let reopened = Project::open(&other.root).unwrap();
        assert!(!reopened.packages.contains_key(package));
        assert!(reopened.nodes.contains_key("local-copy#scale"));
    }

    #[tokio::test]
    async fn a_project_opens_before_its_packages_are_there() {
        let (_dir, paths) = project();
        let (root, package) = (&paths.root, "@me/filters");
        let create = Action::Create(package.into());
        catalog(&paths).manage(&create).unwrap();
        let (mut doc, mut library) = Catalog::open(paths.read().unwrap()).unwrap();
        let four = "export default class { static meta = { name: 'Four' } }";
        let dest = Destination::NewIn(package.into());
        library.apply(&mut doc, dest, four.into()).unwrap();
        library.manage(&Action::Pack(package.into())).unwrap();
        let archive = root.join("exports/me-filters-0.1.0.tgz");
        let (_other, other) = project();
        let install = Action::Install {
            owner: String::new(),
            spec: archive.display().to_string(),
        };
        catalog(&other).manage(&install).unwrap();
        let folder = other.root.join("node_modules");
        fs::remove_dir_all(&folder).unwrap();
        fs::create_dir(&folder).unwrap();
        let mark = fs::File::create_new(folder.join(".gemma")).unwrap();
        mark.lock().unwrap();
        let kind = "@me/filters#four";
        let graph = json!({"nodes":{"late":{"kind":kind}}});
        fs::write(other.root.join("workspace.json"), graph.to_string()).unwrap();
        let (mut worker, mut events) = Worker::start_at(other);
        let found = |worker: &Worker| {
            let node = worker.snapshot.graph.nodes.first();
            node.is_some_and(|node| worker.library[&node.kind].rejected.is_none())
        };
        while !worker.can_save() {
            worker.receive(soon(events.next()).await.unwrap()).unwrap();
        }
        assert!(!found(&worker));
        drop(mark);
        while !found(&worker) {
            worker.request_view(vec![], None, None);
            worker.receive(soon(events.next()).await.unwrap()).unwrap();
        }
    }

    #[test]
    fn the_first_package_of_a_project_may_be_a_copy() {
        let (_dir, paths) = project();
        fs::remove_file(paths.root.join("package.json")).unwrap();
        let copy = Action::Fork {
            package: "@gemma/signals".into(),
            name: "my-signals".into(),
        };
        catalog(&paths).manage(&copy).unwrap();
        let library = catalog(&paths);
        assert!(library.sources.writable("my-signals#counter"));
        assert!(library.entries["my-signals#counter"].rejected.is_none());
    }

    #[test]
    fn package_install_is_scoped_to_its_owner_and_skips_scripts() {
        let (_folder, paths) = project();
        let code = paths.root.join("plain");
        fs::create_dir_all(&code).unwrap();
        fs::write(code.join("package.json"),pretty(&json!({"name":"plain-helper","version":"1.0.0","type":"module","main":"index.js","scripts":{"postinstall":"exit 99"}}))).unwrap();
        fs::write(code.join("index.js"), "export const answer=42;").unwrap();
        catalog(&paths)
            .manage(&Action::Create("lib".into()))
            .unwrap();
        catalog(&paths)
            .manage(&Action::Install {
                owner: "lib".into(),
                spec: code.display().to_string(),
            })
            .unwrap();
        let (mut doc, mut lib) = Catalog::open(paths.read().unwrap()).unwrap();
        assert!(
            lib.sources.project.packages["lib"]
                .dependencies
                .contains_key("plain-helper")
        );
        assert!(
            !lib.sources
                .project
                .dependencies
                .contains_key("plain-helper")
        );
        lib.apply(
            &mut doc,
            Destination::NewIn("lib".into()),
            r#"
            import {answer} from "plain-helper";
            export default class {
              static meta = { name: "Answer" };
              static test = 'out value:number';
              execute() { return { value: answer }; }
            }
        "#
            .into(),
        )
        .unwrap();
        assert!(
            lib.manage(&Action::Why("plain-helper".into()))
                .unwrap()
                .contains("lib#answer")
        );
        lib.manage(&Action::Update {
            owner: "lib".into(),
            dependency: "plain-helper".into(),
        })
        .unwrap();
        assert!(
            lib.manage(&Action::Install {
                owner: String::new(),
                spec: "--help".into()
            })
            .is_err()
        );
    }

    #[test]
    fn scene_installs_before_the_libraries_that_two_of_its_nodes_import() {
        let (_folder, paths) = project();
        let shipped = Path::new(env!("CARGO_MANIFEST_DIR")).join("libraries");
        let mut open = catalog(&paths);
        for name in ["scene", "graphics", "motion"] {
            open.manage(&Action::Install {
                owner: String::new(),
                spec: shipped.join(name).display().to_string(),
            })
            .unwrap();
        }
        let entries = catalog(&paths).entries;
        assert!(entries.contains_key("@gemma/scene#instance"));
        assert!(entries.values().all(|entry| entry.rejected.is_none()));
    }

    #[test]
    fn the_imports_name_the_files_that_run() {
        let (_folder, paths) = project();
        let own = paths.root.join("node_modules/@gemma/core");
        fs::create_dir_all(&own).unwrap();
        fs::write(own.join("package.json"), r#"{"name":"@gemma/core"}"#).unwrap();
        fs::write(own.join("internal.ts"), "").unwrap();
        fs::write(own.join("index.ts"), "").unwrap();
        let (node, libraries) = (
            paths.root.join("a.ts"),
            gemma::project::libraries().unwrap(),
        );
        let source = r#"import "@gemma/core"; import "@gemma/core/internal.ts"; import "@gemma/graphics";
            import "../libraries/graphics/pass.ts"; import "./lost.ts";"#;
        let entry = (&*node, source, &*paths.root);
        let found = imports(&paths.root, &[entry], false, Some(libraries)).unwrap();
        let files = found
            .iter()
            .map(|import| (import.builtin, import.path.clone()));
        let file = |name| (false, Some(libraries.join(name)));
        assert_eq!(
            files.collect::<Vec<_>>(),
            [
                (true, None),
                file("core/internal.ts"),
                file("graphics/index.ts"),
                file("graphics/pass.ts"),
                (false, None)
            ]
        );
    }

    #[test]
    fn missing_library_preserves_config_and_wires_until_it_returns() {
        let (_folder, paths) = project();
        let (mut doc, mut library) = Catalog::open(paths.read().unwrap()).unwrap();
        let saved = json!({"nodes":{
            "a":{"kind":"missing#source","values":{"n":42}},
            "b":{"kind":"missing#sink","inputs":{"n":"a.value"},"values":{"caption":"kept"}}
        }});
        let workspace = Workspace::parse(saved.to_string().as_bytes()).unwrap();
        workspace.apply(&mut doc, &mut library).unwrap();
        let mut gone = library.entries.values();
        assert!(gone.any(|e| e.stem.starts_with("missing#")));
        let mut gone = library.entries.values();
        assert!(gone.all(|e| e.stem.starts_with("@gemma/") || !e.listed && e.rejected.is_some()));
        let captured = Workspace::capture(
            &doc.graph,
            &library.entries,
            doc.live.interfaces(),
            &Default::default(),
            Layout::default(),
        );
        assert_eq!(serde_json::to_value(&captured.graph).unwrap(), saved);
        library.manage(&Action::Create("missing".into())).unwrap();
        let (mut doc, mut library) = Catalog::open(paths.read().unwrap()).unwrap();
        for source in [
            r#"export default class {
                static meta = { name: "Source" };
                n = 0;
                static test = 'fields n:number; in n; out value:number';
                execute({ n }) { return { value: n }; }
              }"#,
            r#"export default class {
                static meta = { name: "Sink" };
                caption = "";
                static test = 'fields caption:string; in caption n:number; out result:number';
                execute({ n }) { return { result: n }; }
              }"#,
        ] {
            library
                .apply(
                    &mut doc,
                    Destination::NewIn("missing".into()),
                    source.into(),
                )
                .unwrap();
        }
        captured.apply(&mut doc, &mut library).unwrap();
        doc.live.refresh(&["b".into()]).unwrap();
        assert_eq!(doc.live.results()["b"]["result"], json!(42));
    }

    #[test]
    fn broken_imports_keep_the_graph_editable_and_recover_the_placed_node() {
        let (_dir, paths) = project();
        catalog(&paths)
            .manage(&Action::Create("broken".into()))
            .unwrap();
        let library = paths.root.join("libraries/broken");
        let source = r#"import {work} from "./lost.ts";
            export default class {
                n = 0;
                static test = 'fields n:number; in n; out value:number';
                execute({ n }) { return { value: work(n) }; }
              }"#;
        fs::write(library.join("source.ts"), source).unwrap();
        fs::write(
            library.join("package.json"),
            pretty(&json!({
                "name":"broken","version":"0.1.0","gemma":{"nodes":{"source":"./source.ts"}}
            })),
        )
        .unwrap();
        fs::create_dir(paths.root.join("nodes")).unwrap();
        fs::write(
            paths.root.join("nodes/sink.js"),
            r#"
            export default class {
                static test = 'in n?:number; out result:number';
                execute({ n }) { return { result: n ?? 7 }; }
              }"#,
        )
        .unwrap();
        let saved = json!({"nodes":{
            "a":{"kind":"broken#source","values":{"n":21}},
            "b":{"kind":"sink","inputs":{"n":"a.value"}}
        }});
        let (mut doc, mut lib) = Catalog::open(paths.read().unwrap()).unwrap();
        let workspace = Workspace::parse(saved.to_string().as_bytes()).unwrap();
        workspace.apply(&mut doc, &mut lib).unwrap();
        let entry = &lib.entries["broken#source"];
        assert!(entry.listed);
        assert!(entry.rejected.as_ref().unwrap().trace.contains("lost.ts"));
        assert_eq!(entry.source.as_ref(), source);
        doc.live.refresh(&["b".into()]).unwrap();
        assert_eq!(doc.live.results()["b"]["result"], json!(7));
        let captured = Workspace::capture(
            &doc.graph,
            &lib.entries,
            doc.live.interfaces(),
            &Default::default(),
            Layout::default(),
        );
        assert_eq!(serde_json::to_value(&captured.graph).unwrap(), saved);
        fs::write(
            library.join("lost.ts"),
            "export const work = (v:number) => 2*v;",
        )
        .unwrap();
        let (mut doc, mut lib) = Catalog::open(paths.read().unwrap()).unwrap();
        captured.apply(&mut doc, &mut lib).unwrap();
        doc.live.refresh(&["b".into()]).unwrap();
        assert_eq!(doc.live.results()["b"]["result"], json!(42));
    }

    #[test]
    fn local_node_changes_match_the_watch_snapshot_and_protect_concurrent_edits() {
        let (_dir, paths) = project();
        catalog(&paths)
            .manage(&Action::Create("local".into()))
            .unwrap();
        let mut files = paths.read().unwrap();
        let source = Some("export default class {}");
        files.save("local#one", None, source).unwrap();
        assert!(paths.read().unwrap() == files);
        let whole = files.clone();
        let trashed = files.save("local#one", source, None).unwrap().trashed;
        assert!(paths.read().unwrap() == files);
        trashed.unwrap().restore().unwrap();
        assert!(paths.read().unwrap() == whole);
        whole.clone().save("local#one", source, None).unwrap();
        let manifest = paths.root.join("libraries/local/package.json");
        let mut changed = read_json(&manifest).unwrap().1;
        changed["description"] = json!("external");
        fs::write(&manifest, pretty(&changed)).unwrap();
        assert!(files.save("local#two", None, source).is_err());
        assert!(!files.path("local#two").exists());
        assert_eq!(read_json(&manifest).unwrap().1, changed);
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_file_changes_behind_its_link_and_stays_when_the_link_goes() {
        let folder = tempfile::tempdir_in("target").unwrap();
        fs::create_dir(folder.path().join("nodes")).unwrap();
        let [real, link] = ["real.js", "nodes/link.js"].map(|name| folder.path().join(name));
        fs::write(&real, "one").unwrap();
        std::os::unix::fs::symlink("../real.js", &link).unwrap();
        write(&link, Some("one"), Some("two")).unwrap();
        assert!(link.is_symlink());
        assert_eq!(fs::read_to_string(&real).unwrap(), "two");
        let error = write(&link, Some("one"), Some("three")).unwrap_err();
        assert!(error.to_string().contains("link.js has just changed"));
        write(&link, Some("two"), None).unwrap();
        assert!(!link.is_symlink() && real.is_file());
        assert!(write(&link, Some("two"), Some("three")).is_err());
    }

    #[test]
    fn a_missing_declared_file_can_be_recreated_and_removed_from_the_project_module() {
        let (_dir, paths) = project();
        let manifest = paths.root.join("package.json");
        let mut data = read_json(&manifest).unwrap().1;
        data["gemma"] = json!({"nodes":{"show":"./tools/demo.ts"}});
        fs::write(&manifest, pretty(&data)).unwrap();
        let (mut doc, mut catalog) = Catalog::open(paths.read().unwrap()).unwrap();
        let error = &catalog.entries["show"].rejected.as_ref().unwrap().trace;
        assert!(error.contains("tools/demo.ts"), "{error}");
        let path = paths.root.join("tools/demo.ts");
        let dest = Destination::File {
            path: path.clone(),
            expected: None,
        };
        catalog
            .apply(
                &mut doc,
                dest,
                "export default class { static meta = { name: 'Fixed' } }".into(),
            )
            .unwrap();
        assert!(path.exists());
        assert!(paths.read().unwrap() == catalog.sources);
        let show = node_at(&catalog.entries, &catalog.sources.project, &path);
        let show = show.unwrap().0.clone();
        catalog.trash(&mut doc, &show).unwrap();
        assert!(!path.exists());
        assert!(!paths.read().unwrap().nodes.contains_key("show"));
        assert_eq!(read_json(&manifest).unwrap().1["gemma"]["nodes"], json!({}));
    }

    #[test]
    fn saving_a_shared_file_stages_all_importers_before_writing() {
        let (_dir, paths) = Paths::bare();
        let module = paths.root.join("modules/shared.ts");
        let original = "export const value:number=2;";
        fs::create_dir(paths.root.join("modules")).unwrap();
        fs::write(&module, original).unwrap();
        for name in ["one", "two"] {
            fs::write(
                paths.root.join("nodes").join(format!("{name}.js")),
                r#"
              import {value} from "../modules/shared.ts";
              export default class {
                static meta = { name: "Test " + value };
                static test = 'out n:number';
                execute() { return { n: value }; }
              }
            "#,
            )
            .unwrap();
        }
        let (mut doc, mut catalog) = Catalog::open(paths.read().unwrap()).unwrap();
        catalog.ensure(&mut doc, "one").unwrap();
        let id = doc.add("one").unwrap();
        let dest = Destination::File {
            path: module.clone(),
            expected: Some(original.into()),
        };
        let error = catalog
            .apply(&mut doc, dest.clone(), "export const renamed = 5;".into())
            .unwrap_err();
        assert!(error.contains("value"), "{error}");
        assert_eq!(fs::read_to_string(&module).unwrap(), original);
        doc.live.refresh(std::slice::from_ref(&id)).unwrap();
        assert_eq!(doc.live.results()[&id]["n"], json!(2));
        catalog
            .apply(
                &mut doc,
                dest.clone(),
                "export const value:number=42;".into(),
            )
            .unwrap();
        let latest = paths.read().unwrap();
        assert!(latest.invalidated(&catalog.sources).contains(&module));
        let (_, next) = Catalog::open(latest).unwrap();
        for name in ["one", "two"] {
            assert_eq!(next.entries[name].metadata.name, "Test 42");
        }
        assert!(
            catalog
                .apply(&mut doc, dest, "export const value=0;".into())
                .unwrap_err()
                .contains("just changed on disk")
        );
    }

    #[test]
    fn removing_and_readding_a_direct_library_keeps_the_working_half_of_the_graph() {
        let (_folder, paths) = project();
        fs::create_dir(paths.root.join("nodes")).unwrap();
        fs::write(
            paths.root.join("nodes/sink.ts"),
            r#"
          export default class {
            static test = 'in n?:number; out value:number';
            execute({ n }) { return { value: n === undefined ? 0 : n + 1 }; }
          }
        "#,
        )
        .unwrap();
        catalog(&paths)
            .manage(&Action::Create("numbers".into()))
            .unwrap();
        let (mut doc, mut lib) = Catalog::open(paths.read().unwrap()).unwrap();
        lib.apply(
            &mut doc,
            Destination::NewIn("numbers".into()),
            r#"
            export default class {
              static meta = { name: "Start" };
              n = 1;
              static test = 'fields n:number; in n; out n:number';
              execute({ n }) { return { n }; }
            }
        "#
            .into(),
        )
        .unwrap();
        lib.manage(&Action::Version {
            owner: "numbers".into(),
            version: "1.2.3".into(),
        })
        .unwrap();
        let mut lib = catalog(&paths);
        assert_eq!(lib.sources.project.packages["numbers"].version, "1.2.3");
        let review = lib.manage(&Action::Review("numbers".into())).unwrap();
        assert!(review.contains("start.ts"));
        assert!(!paths.root.join("exports").exists());
        lib.manage(&Action::Remove {
            owner: String::new(),
            dependency: "numbers".into(),
        })
        .unwrap();
        let workspace = json!({"nodes":{
            "value":{"kind":"numbers#start","values":{"n":41}},
            "sink":{"kind":"sink","inputs":{"n":"value.n"}}
        }});
        let workspace = Workspace::parse(workspace.to_string().as_bytes()).unwrap();
        let (mut doc, mut lib) = Catalog::open(paths.read().unwrap()).unwrap();
        assert!(lib.sources.project.workspaces.contains_key("numbers"));
        assert!(!lib.entries.contains_key("numbers#start"));
        workspace.apply(&mut doc, &mut lib).unwrap();
        doc.live.refresh(&["sink".into()]).unwrap();
        assert_eq!(doc.live.results()["sink"]["value"], json!(0));
        let saved = Workspace::capture(
            &doc.graph,
            &lib.entries,
            doc.live.interfaces(),
            &Default::default(),
            Layout::default(),
        );
        assert_eq!(saved.graph.connections.len(), 1);
        assert_eq!(saved.graph.nodes[0].config["n"], 41);
        lib.manage(&Action::Install {
            owner: String::new(),
            spec: "numbers".into(),
        })
        .unwrap();
        let (mut doc, mut lib) = Catalog::open(paths.read().unwrap()).unwrap();
        saved.apply(&mut doc, &mut lib).unwrap();
        doc.live.refresh(&["sink".into()]).unwrap();
        assert_eq!(doc.live.results()["sink"]["value"], json!(42));
    }
}
