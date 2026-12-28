#[cfg(test)]
use super::workspace::Workspace;
use super::{
    disk::{Seen, pace},
    packages::{self, Written},
    projects,
    stash::{self, nodes},
    types,
};
use gemma::{
    Kit, Project, Scripts,
    project::{SCRIPTS, module_file, moved},
};
use gemma_shared::Real as _;
use regex::Regex;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io, iter,
    path::{Component, Path, PathBuf},
    sync::{Arc, LazyLock, mpsc},
    time::Duration,
};

mod held;
use held::Gemma;
pub(super) use held::{program, release, remember_program};

pub(super) use gemma::Code;

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Sources {
    pub project: Arc<Project>,
    pub prelude: String,
    pub scripts: Arc<Scripts>,
    pub ui: String,
    pub shared: Arc<Code>,
    imports: BTreeMap<PathBuf, Option<Vec<u8>>>,
    pub nodes: BTreeMap<String, String>,
    pub read_errors: BTreeMap<String, String>,
    gemma: Option<Gemma>,
}

impl Sources {
    pub fn kept(&self) -> bool {
        self.gemma
            .as_ref()
            .is_some_and(|gemma| gemma.kept.is_some())
    }

    pub fn fits(&self) {
        self.gemma.iter().for_each(Gemma::fits);
    }

    pub fn misfits(&self) -> bool {
        self.gemma.as_ref().is_some_and(Gemma::misfits)
    }

    pub fn doubtful(&self) -> bool {
        self.gemma.as_ref().is_some_and(Gemma::doubtful)
    }

    pub fn ships(&self, stem: &str) -> bool {
        shipped(&self.project, stem)
    }

    pub fn has_shipped(&self, path: &Path) -> bool {
        let libraries = self.project.libraries.as_ref();
        libraries.is_some_and(|dir| path.starts_with(dir))
    }

    pub fn doubts(&self, stem: &str) -> bool {
        self.ships(stem) && self.doubtful()
    }

    pub fn shelf(&self, program: &str) -> [u8; 32] {
        let mut hash = Sha256::new();
        let mut add = |bytes: &[u8]| {
            hash.update(bytes.len().to_le_bytes());
            hash.update(bytes);
        };
        add(program.as_bytes());
        add(&[self.scripts.apart.into()]);
        add(self.prelude.as_bytes());
        add(self.ui.as_bytes());
        for (name, source) in &self.scripts.engine {
            add(name.as_bytes());
            add(source.as_bytes());
        }
        let libraries = self.project.libraries.as_deref();
        let ships = |path: &Path| libraries.is_some_and(|dir| path.starts_with(dir));
        for (path, bytes) in self.shared.iter().chain(&self.project.manifests) {
            if ships(path) {
                add(path.as_os_str().as_encoded_bytes());
                add(bytes);
            }
        }
        for (path, digest) in &self.imports {
            if ships(path) {
                add(path.as_os_str().as_encoded_bytes());
                add(digest.as_deref().unwrap_or_default());
            }
        }
        for (stem, source) in &self.nodes {
            if ships(&self.path(stem)) {
                add(stem.as_bytes());
                add(self.path(stem).as_os_str().as_encoded_bytes());
                add(source.as_bytes());
            }
        }
        hash.finalize().into()
    }

    pub fn runs_like(&self, other: &Self) -> bool {
        let gemma = other.gemma.clone();
        *other
            == Self {
                gemma,
                ..self.clone()
            }
    }

    pub fn engine(&self) -> Result<gemma::LiveGraph, String> {
        gemma::Engine::in_project_with_scripts(
            &self.project.root,
            &self.prelude,
            Some(super::catalog::BUDGET),
            &self.ui,
            self.scripts.clone(),
            None,
        )
        .and_then(|engine| engine.live(&Default::default()))
        .map_err(|e| e.to_string())
    }

    pub fn needs_restart(&self, previous: &Self) -> bool {
        self.prelude != previous.prelude
            || self.scripts != previous.scripts
            || self.shared != previous.shared
            || !same_manifests(&self.project.manifests, &previous.project.manifests)
            || self.imports.iter().any(|(path, new)| {
                let old = previous.imports.get(path);
                old.is_some_and(|old| old != new)
            })
            || self.project.packages != previous.project.packages
            || self.project.dependencies != previous.project.dependencies
            || self.project.workspaces != previous.project.workspaces
            || self.project.nodes.iter().any(|(key, path)| {
                previous
                    .project
                    .nodes
                    .get(key)
                    .is_some_and(|old| old != path)
            })
    }

    pub fn move_to(&mut self, from: &Path, to: &Path) {
        let place = |path: &PathBuf| moved(path, from, to);
        let shared = self.shared.iter();
        let shared = shared.map(|(path, text)| (place(path), text.clone()));
        let imports = std::mem::take(&mut self.imports).into_iter();
        self.shared = Arc::new(shared.collect());
        self.imports = imports.map(|(path, text)| (place(&path), text)).collect();
        self.project = Arc::new(self.project.moved(from, to));
        if let Some(gemma) = &mut self.gemma {
            gemma.base = place(&gemma.base);
        }
        let scripts = Arc::make_mut(&mut self.scripts);
        scripts.libraries = scripts.libraries.as_ref().map(place);
    }

    pub fn company(&self, stem: &str) -> BTreeSet<PathBuf> {
        let root = &self.project.root;
        let reached = self.reached(stem, |path| path.starts_with(root));
        reached.into_keys().collect()
    }

    pub fn whole(&self, stem: &str) -> Vec<String> {
        let source = self.nodes.get(stem).cloned();
        let reached = self.reached(stem, |_| true).into_values().flatten();
        source.into_iter().chain(reached).collect()
    }

    fn reached(
        &self,
        stem: &str,
        near: impl Fn(&Path) -> bool,
    ) -> BTreeMap<PathBuf, Option<String>> {
        let main = self.path(stem);
        let source = self.nodes.get(stem).cloned().unwrap_or_default();
        let mut pending = vec![(main.clone(), source)];
        let mut found = BTreeMap::new();
        while let Some((file, source)) = pending.pop() {
            for name in relative_paths(&file, &source) {
                let path = candidates(&name).find(|path| path.is_file());
                let path = path.filter(|path| near(path) && *path != main);
                let Some(path) = path.filter(|path| !found.contains_key(path)) else {
                    continue;
                };
                let read = module_file(&path).then(|| fs::read(&path).ok()).flatten();
                let source = read.map(|bytes| text(&bytes));
                pending.extend(source.clone().map(|source| (path.clone(), source)));
                found.insert(path, source);
            }
        }
        found
    }

    pub fn path(&self, stem: &str) -> PathBuf {
        path_of(&self.project, stem)
    }

    pub fn way_back(&self, stem: &str) -> String {
        if stem.contains('#') {
            return format!("Restore {stem} in Packages");
        }
        let known = self.project.gone.get(stem).cloned();
        let path = known.unwrap_or_else(|| self.path(stem).with_extension(""));
        let file = path.strip_prefix(&self.project.root).unwrap_or(&path);
        format!("Put {} back", file.display())
    }

    pub fn writable(&self, stem: &str) -> bool {
        editable(&self.project, split(stem).0)
    }

    pub fn save(
        &mut self,
        stem: &str,
        expected: Option<&str>,
        source: Option<&str>,
    ) -> io::Result<Written> {
        if !self.writable(stem) {
            return Err(io::Error::other("Make a copy of this package to edit it."));
        }
        let path = self.path(stem);
        let done;
        if nodes::id(stem).is_some() {
            done = packages::write(&path, expected, source)?;
        } else if let Some((package, id)) = stem.split_once('#')
            && (source.is_none() || !self.nodes.contains_key(stem))
        {
            done = packages::node_file(self, stem, expected, source).map_err(io::Error::other)?;
            let pkg = Arc::make_mut(&mut self.project)
                .packages
                .get_mut(package)
                .unwrap();
            if source.is_some() {
                pkg.nodes.insert(id.into(), path.clone());
            } else {
                pkg.nodes.remove(id);
            }
        } else if source.is_none() && self.project.root.join("package.json").is_file() {
            done = packages::node_file(self, stem, expected, source).map_err(io::Error::other)?;
        } else {
            done = packages::write(&path, expected, source)?;
        }
        self.read_errors.remove(stem);
        if let Some(source) = source {
            self.nodes.insert(stem.to_owned(), source.to_owned());
            Arc::make_mut(&mut self.project)
                .nodes
                .insert(stem.to_owned(), path);
        } else {
            self.nodes.remove(stem);
            Arc::make_mut(&mut self.project).nodes.remove(stem);
        }
        Ok(done)
    }
}

pub(super) fn split(stem: &str) -> (&str, &str) {
    stem.split_once('#').unwrap_or(("", stem))
}

pub(super) fn editable(project: &Project, owner: &str) -> bool {
    let packages = &project.packages;
    ["", nodes::SHELF].contains(&owner) || packages.get(owner).is_some_and(|p| p.editable)
}

pub(super) fn shipped(project: &Project, stem: &str) -> bool {
    project
        .libraries
        .as_ref()
        .is_some_and(|dir| path_of(project, stem).starts_with(dir))
}

pub(super) fn path_of(project: &Project, stem: &str) -> PathBuf {
    let known = project.nodes.get(stem).or_else(|| project.gone.get(stem));
    if let Some(path) = known {
        return path.clone();
    }
    if let Some((name, id)) = stem.split_once('#')
        && let Some(package) = project.packages.get(name)
    {
        return package.dir.join(format!("{id}.ts"));
    }
    project.root.join(format!("nodes/{stem}.ts"))
}

pub(super) fn home_of(project: &Project, stem: &str) -> PathBuf {
    let owner = split(stem).0;
    if let Some(package) = project.packages.get(owner) {
        return package.dir.clone();
    }
    match path_of(project, stem).parent() {
        Some(folder) if !owner.is_empty() => folder.into(),
        _ => project.root.clone(),
    }
}

const ASKED: &str = "GEMMA_ASKED";

fn holds_project(dir: &Path) -> bool {
    dir.join("package.json").is_file()
        || dir.join(projects::USUAL).is_file()
        || dir.join("nodes").is_dir()
}

pub fn ask_for(path: &str) -> bool {
    let Ok(mut path) = Path::new(path).real() else {
        return false;
    };
    if holds_project(&path) {
        path.push(projects::USUAL);
    } else if !path.is_file() || path.extension().is_none_or(|kind| kind != "json") {
        return false;
    }
    unsafe { std::env::set_var(ASKED, path) };
    true
}

#[derive(Clone)]
pub(super) struct Paths {
    pub root: PathBuf,
}

impl Paths {
    pub fn chosen() -> Option<Self> {
        let root = std::env::var_os("GEMMA_PROJECT")
            .map(PathBuf::from)
            .or_else(|| {
                let dir = std::env::current_dir().ok();
                dir.filter(|dir| holds_project(dir))
            })?;
        Some(Self { root })
    }

    pub fn local() -> Self {
        Self::chosen().unwrap_or_else(|| {
            let checkout = Path::new(env!("CARGO_MANIFEST_DIR"));
            let here = || std::env::current_dir().unwrap_or_default();
            let root = if gemma::SHIPPED {
                here()
            } else {
                checkout.into()
            };
            Self { root }
        })
    }

    pub fn bare_home() -> Self {
        let root = dirs::cache_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join("gemma/start");
        Self { root }
    }

    pub fn asked_for() -> Option<(Self, PathBuf)> {
        if let Some(own) = std::env::var_os(ASKED).map(PathBuf::from) {
            return Some((Self::of(&own, None), own));
        }
        let chosen = Self::chosen()?;
        let own = chosen.root.join(projects::USUAL);
        let gemma = gemma::project::libraries().and_then(Path::parent);
        let asked = own.is_file() || gemma != Some(chosen.root.as_path());
        asked.then_some((chosen, own))
    }

    pub fn of(file: &Path, named: Option<&Path>) -> Self {
        let root = named
            .and_then(|project| Self::named(file, project))
            .or_else(|| Self::around(file))
            .unwrap_or_else(|| file.parent().unwrap_or(file).into());
        Self { root }
    }

    pub fn named(file: &Path, project: &Path) -> Option<PathBuf> {
        let folder = file.parent().unwrap_or(file);
        let root = folder.join(project).real().ok()?;
        root.is_dir().then_some(root)
    }

    pub fn around(file: &Path) -> Option<PathBuf> {
        if let Some(root) = projects::home::root(file) {
            return Some(root);
        }
        let home = dirs::home_dir().and_then(|dir| dir.real().ok());
        Self::below(home.as_deref(), file)
    }

    fn below(home: Option<&Path>, file: &Path) -> Option<PathBuf> {
        file.ancestors()
            .skip(1)
            .take_while(|dir| dir.parent().is_some() && home != Some(dir))
            .find(|dir| dir.join("package.json").is_file() || dir.join("nodes").is_dir())
            .map(Path::to_owned)
    }

    #[cfg(test)]
    pub fn bare() -> (tempfile::TempDir, Self) {
        let folder = tempfile::tempdir_in("target").unwrap();
        let root = folder.path().real().unwrap();
        fs::create_dir_all(root.join("libraries/core")).unwrap();
        fs::create_dir(root.join("nodes")).unwrap();
        let core = root.join("libraries/core/package.json");
        fs::write(core, r#"{"name":"@gemma/core"}"#).unwrap();
        let project = r#"{"workspaces":["libraries/*"]}"#;
        fs::write(root.join("package.json"), project).unwrap();
        (folder, Self { root })
    }

    #[cfg(test)]
    pub fn fixture() -> (tempfile::TempDir, Self) {
        let (folder, Self { root }) = Self::bare();
        let nodes = root.join("nodes");
        fs::write(root.join("workspace.json"), Workspace::bare().text()).unwrap();
        for (kind, source) in super::samples::NODES {
            fs::write(nodes.join(format!("{kind}.js")), source).unwrap();
        }
        (folder, Self { root })
    }

    pub fn watch(
        &self,
        mut sent: Result<Sources, String>,
        stop: mpsc::Receiver<()>,
        away: impl Fn() -> bool,
        notify: impl Fn(Option<&Sources>, Option<&Sources>) -> bool,
    ) {
        let mut previous = sent.clone();
        let mut seen = Seen::default();
        let mut changed = false;
        while matches!(
            stop.recv_timeout(pace(Duration::from_millis(175))),
            Err(mpsc::RecvTimeoutError::Timeout)
        ) {
            if away() {
                continue;
            }
            let last = previous.as_ref().ok();
            if let Some(current) = seen.refresh(|used| self.read_tracked(last, used))
                && current != previous
            {
                previous = current;
                changed = previous != sent;
            } else if changed {
                if !notify(sent.as_ref().ok(), previous.as_ref().ok()) {
                    break;
                }
                sent = previous.clone();
                changed = false;
            }
            if !previous
                .as_ref()
                .is_ok_and(|files| files.read_errors.is_empty())
            {
                seen.forget();
            }
        }
    }

    pub fn read(&self) -> Result<Sources, String> {
        self.read_tracked(None, &mut BTreeSet::new())
    }

    pub fn read_again(&self, last: &Sources) -> Result<Sources, String> {
        self.read_tracked(Some(last), &mut BTreeSet::new())
    }

    fn read_tracked(
        &self,
        last: Option<&Sources>,
        used: &mut BTreeSet<PathBuf>,
    ) -> Result<Sources, String> {
        if self.root == Self::bare_home().root {
            fs::create_dir_all(&self.root).map_err(|error| error.to_string())?;
        }
        let last = last.map(|last| &*last.project);
        let root = self.root.real().unwrap_or(self.root.clone());
        let mut gemma = Gemma::around(&root, used);
        let mut kit = gemma.as_ref().map(|gemma| Kit::of(&gemma.code)).transpose();
        if kit.is_err() && gemma.as_ref().is_some_and(Gemma::misfits) {
            gemma = Gemma::around(&root, used);
            kit = gemma.as_ref().map(|gemma| Kit::of(&gemma.code)).transpose();
        }
        let kit = kit?;
        let kit = kit.as_ref().unwrap_or_else(|| Kit::shipped());
        let libraries = gemma.as_ref().and_then(Gemma::libraries);
        let held = (gemma.as_ref()).is_some_and(|gemma| gemma.kept.is_some() && gemma.base == root);
        let apart = held && libraries.is_some();
        let libraries = libraries.or_else(|| gemma::project::libraries().map(Path::to_owned));
        let mut project =
            Project::open_tracked(&self.root, libraries.as_deref(), apart, last, used)?;
        if let Some(folder) = stash::folder(&project.root) {
            used.insert(folder.join(stash::NODES));
            project.nodes.extend(nodes::files(&folder));
        }
        let before = last.map(|last| last.gone.iter().chain(&last.nodes));
        let gone = before.into_iter().flatten();
        let gone = gone.filter(|(stem, _)| !project.nodes.contains_key(*stem));
        project.gone = gone
            .map(|(stem, path)| (stem.clone(), path.clone()))
            .collect();
        let root = &project.root;
        used.extend(project.nodes.values().cloned());
        let own = [root].into_iter().chain(project.workspaces.values());
        let locks = ["bun.lock", "bunfig.toml"].map(|name| root.join(name));
        let modules = project.packages.values().flat_map(|p| &p.modules);
        let files = (project.modules.iter().chain(modules).cloned())
            .chain(locks)
            .chain(own.map(|dir| dir.join("tsconfig.json")));
        let mut shared = Code::new();
        for path in files {
            if let Ok(text) = fs::read(&path)
                && !types::made(&path)
            {
                shared.insert(path.clone(), text);
            }
            used.insert(path);
        }
        let mut files = Sources {
            scripts: Arc::new(Scripts {
                engine: kit.engine.clone(),
                libraries,
                apart,
            }),
            ui: kit.ui(),
            prelude: kit.prelude.clone(),
            project: Arc::new(project),
            nodes: BTreeMap::new(),
            read_errors: BTreeMap::new(),
            imports: BTreeMap::new(),
            shared: Arc::new(shared),
            gemma,
        };
        for (stem, path) in &files.project.nodes {
            let source = read(path).unwrap_or_else(|error| {
                files.read_errors.insert(stem.clone(), error);
                String::new()
            });
            files.nodes.insert(stem.clone(), source);
        }
        imported(&mut files, used);
        Ok(files)
    }
}

fn same_manifests(files: &Code, previous: &Code) -> bool {
    let same = |(path, new): (&PathBuf, &Vec<u8>)| {
        previous.get(path).is_some_and(|old| {
            new == old || unlabeled(new).is_some_and(|new| unlabeled(old) == Some(new))
        })
    };
    files.len() == previous.len() && files.iter().all(same)
}

fn unlabeled(manifest: &[u8]) -> Option<String> {
    let mut manifest: serde_json::Map<_, _> = serde_json::from_slice(manifest).ok()?;
    manifest.shift_remove("description");
    if let Some(gemma) = manifest.get_mut("gemma").and_then(|g| g.as_object_mut()) {
        gemma.shift_remove("name");
    }
    serde_json::to_string(&manifest).ok()
}

fn imported(files: &mut Sources, used: &mut BTreeSet<PathBuf>) {
    let nodes = files.nodes.iter().map(|(stem, source)| {
        let path = files.path(stem);
        (path, source.clone())
    });
    let modules = files.shared.iter().filter(|(path, _)| module_file(path));
    let modules = modules.map(|(path, bytes)| (path.clone(), text(bytes)));
    let mut pending: Vec<_> = nodes.chain(modules).collect();
    while let Some((file, source)) = pending.pop() {
        for name in relative_paths(&file, &source) {
            if files.imports.contains_key(&name) {
                continue;
            }
            let found = candidates(&name).find(|path| path.is_file());
            let path = found.as_ref().unwrap_or(&name);
            if *path == file {
                continue;
            }
            used.insert(path.clone());
            if found.is_none() {
                used.extend(name.parent().map(Path::to_owned));
            }
            let bytes = fs::read(path).ok();
            let digest = bytes.as_ref().map(|bytes| Sha256::digest(bytes).to_vec());
            if let Some(bytes) = bytes
                && module_file(path)
            {
                pending.push((path.clone(), text(&bytes)));
            }
            files.imports.insert(name, digest);
        }
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

pub(super) fn relative_paths(file: &Path, source: &str) -> BTreeSet<PathBuf> {
    static PATHS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"["'`]((?:\.\.?/)+[^"'`\n?#$]*[^"'`\n?#$/])["'`?#]"#).unwrap()
    });
    let names = PATHS.captures_iter(source).map(|m| m[1].to_owned());
    names
        .filter_map(|name| {
            let mut path = file.parent()?.to_owned();
            for part in Path::new(&name).components() {
                match part {
                    Component::ParentDir => drop(path.pop()),
                    Component::Normal(part) => path.push(part),
                    _ => {}
                }
            }
            Some(path)
        })
        .collect()
}

pub(super) fn candidates(name: &Path) -> impl Iterator<Item = PathBuf> {
    let extensions = SCRIPTS.into_iter().chain(["json"]);
    let extended = extensions.flat_map(move |extension| {
        [
            PathBuf::from(format!("{}.{extension}", name.display())),
            name.with_extension(extension),
            name.join(format!("index.{extension}")),
        ]
    });
    iter::once(name.to_owned()).chain(extended)
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::disk::{Stamp, rounds::Rounds};

    #[test]
    fn a_file_belongs_to_the_project_that_it_names_or_the_nearest_one_around_it() {
        let folder = tempfile::tempdir_in("target").unwrap();
        let top = folder.path().real().unwrap();
        let make = |path: &str| {
            let dir = top.join(path);
            fs::create_dir_all(&dir).unwrap();
            dir
        };
        make("outer/nodes");
        make("outer/sets/live");
        make("inner/deep/nodes");
        make("inner/deep/songs");
        make("plain");
        fs::write(top.join("inner/package.json"), "{}").unwrap();
        let file = |path: &str| top.join(path).join("beat.json");
        let root = |path: &str| Some(top.join(path));
        for (dir, project) in [
            ("outer", "outer"),
            ("outer/sets/live", "outer"),
            ("outer/not/there", "outer"),
            ("inner", "inner"),
            ("inner/deep/songs", "inner/deep"),
        ] {
            assert_eq!(Paths::around(&file(dir)), root(project), "{dir}");
        }
        let home = root("inner");
        assert_eq!(Paths::below(home.as_deref(), &file("inner")), None);
        assert_eq!(
            Paths::below(home.as_deref(), &file("inner/deep/songs")),
            root("inner/deep")
        );
        assert_eq!(Paths::around(Path::new("/no such folder/beat.json")), None);

        let of = |dir: &str, named: &str| Paths::of(&file(dir), Some(Path::new(named))).root;
        assert_eq!(of("plain", "../outer"), top.join("outer"));
        let absolute = top.join("inner/deep");
        assert_eq!(of("outer/sets", absolute.to_str().unwrap()), absolute);
        for gone in ["../moved", "/no such folder", "../inner/package.json"] {
            assert_eq!(of("outer/sets", gone), top.join("outer"), "{gone}");
        }
        let alone = Path::new("/no such folder/beat.json");
        assert_eq!(Paths::of(alone, None).root, Path::new("/no such folder"));
    }

    #[test]
    fn the_watched_paths_cover_every_edit_that_changes_the_sources() {
        let (_folder, Paths { root }) = Paths::fixture();
        fs::remove_dir_all(root.join("nodes")).unwrap();
        let write = |path: &str, text: &str| {
            let path = root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        write(
            "package.json",
            r#"{"workspaces":["packages/*","more/*/lib"],"dependencies":{"one":"workspace:*"}}"#,
        );
        write(
            "packages/one/package.json",
            r#"{"name":"one","gemma":{"nodes":{"a":"./a.js"}}}"#,
        );
        write("packages/one/a.js", "a");
        write("packages/one/deep/helper.js", "helper");
        write("nodes/own.js", "own");
        write("src/bun.ts", "bun");
        write("ui/order.json", r#"["first.ts"]"#);
        write("modules/deep/shared.js", "shared");
        fs::create_dir_all(root.join("more/two")).unwrap();

        let paths = Paths { root: root.clone() };
        type Look = BTreeMap<PathBuf, Option<Stamp>>;
        let look = |used: BTreeSet<PathBuf>| -> Look {
            used.into_iter()
                .map(|path| {
                    let stamp = Stamp::of(&path);
                    (path, stamp)
                })
                .collect()
        };
        let read = || {
            let mut used = BTreeSet::new();
            let sources = paths.read_tracked(None, &mut used);
            (sources, look(used))
        };
        let edits: &[(&str, &dyn Fn())] = &[
            ("a node", &|| write("nodes/own.js", "new")),
            ("a new node", &|| write("nodes/other.js", "other")),
            ("a removed node", &|| {
                fs::remove_file(root.join("nodes/other.js")).unwrap()
            }),
            ("a package's node", &|| write("packages/one/a.js", "b")),
            ("a package's module", &|| {
                write("packages/one/deep/helper.js", "HELPER")
            }),
            ("a new module", &|| write("packages/one/deep/next.js", "")),
            ("a shared module", &|| {
                write("modules/deep/shared.js", "SHARED")
            }),
            ("a manifest", &|| {
                write(
                    "packages/one/package.json",
                    r#"{"name":"one","gemma":{"nodes":{"a":"./a.js","b":"./b.js"}}}"#,
                )
            }),
            ("a declared node that was missing", &|| {
                write("packages/one/b.js", "b")
            }),
            ("the toolkit", &|| write("ui/extra.ts", "1;")),
            ("the prelude", &|| write("src/prelude.ts", "1;")),
            ("an engine script", &|| write("src/bun.ts", "1;")),
            ("a new engine script", &|| write("src/next.ts", "1;")),
            ("the order of the toolkit", &|| write("ui/order.json", "[]")),
            ("a config", &|| write("tsconfig.json", "{}")),
        ];
        for (name, edit) in edits {
            let (before, seen) = read();
            edit();
            let (after, _) = read();
            assert!(before != after, "{name} changes nothing");
            assert!(look(seen.keys().cloned().collect()) != seen, "{name}");
        }

        for (folder, name) in [("packages/new", "new"), ("more/two/lib", "deep")] {
            let steps: [&dyn Fn(); 2] =
                [&|| fs::create_dir_all(root.join(folder)).unwrap(), &|| {
                    write(
                        &format!("{folder}/package.json"),
                        &format!(r#"{{"name":"{name}"}}"#),
                    )
                }];
            for step in steps {
                let (_, seen) = read();
                step();
                assert!(look(seen.keys().cloned().collect()) != seen, "{folder}");
            }
            assert!(read().0.unwrap().project.workspaces.contains_key(name));
        }
    }

    #[test]
    fn a_change_to_anything_that_a_node_imports_restarts_the_engine() {
        let folder = tempfile::tempdir_in("target").unwrap();
        let root = folder.path().real().unwrap();
        let write = |path: &str, text: &str| {
            let path = root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        write(
            "nodes/a.js",
            "import { b } from './b';\nimport code from \"./look.wgsl\" with { type: 'text' };
            import '../parts/deep.js'; import './late.js';",
        );
        write("nodes/b.js", "export const b = 1;");
        write("nodes/alone.js", "");
        write("nodes/look.wgsl", "1");
        write("parts/deep.ts", "export { default } from \"./size.json\";");
        write("parts/size.json", "1");
        let paths = Paths { root: root.clone() };
        for (path, restarts) in [
            ("nodes/a.js", false),
            ("nodes/alone.js", false),
            ("nodes/b.js", true),
            ("nodes/look.wgsl", true),
            ("parts/deep.ts", true),
            ("parts/size.json", true),
            ("nodes/late.js", true),
        ] {
            let mut used = BTreeSet::new();
            let before = paths.read_tracked(None, &mut used).unwrap();
            let look = || used.iter().map(|path| Stamp::of(path)).collect::<Vec<_>>();
            let seen = look();
            let text = fs::read_to_string(root.join(path)).unwrap_or_default();
            write(path, &format!("{text} "));
            assert!(look() != seen, "{path}");
            assert_eq!(
                paths.read().unwrap().needs_restart(&before),
                restarts,
                "{path}"
            );
        }
    }

    #[test]
    fn an_edit_is_passed_on_once_after_it_settles() {
        let (_folder, paths) = Paths::fixture();
        let file = paths.root.join("nodes/own.js");
        fs::write(&file, "one").unwrap();
        let first = paths.read().unwrap();
        let (stop, stopped) = mpsc::channel();
        let (send, changes) = mpsc::channel();
        let watch = std::thread::spawn(move || {
            let here = || false;
            paths.watch(Ok(first), stopped, here, |old, new| {
                let source = |files: Option<&Sources>| files.unwrap().nodes["own"].clone();
                send.send((source(old), source(new))).is_ok()
            })
        });
        let next = || crate::patience::arrives(&changes);
        fs::write(&file, "two").unwrap();
        assert_eq!(next(), ("one".into(), "two".into()));
        fs::write(&file, "six").unwrap();
        assert_eq!(next(), ("two".into(), "six".into()));
        Rounds::of(&file).wait(3);
        assert!(changes.try_recv().is_err());
        drop(stop);
        watch.join().unwrap();
    }
}
