use super::{disk::Seen, packages, projects};
use gemma::{Project, Scripts};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
    time::Duration,
};

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Sources {
    pub project: Arc<Project>,
    pub prelude: String,
    pub scripts: Arc<Scripts>,
    pub ui: String,
    pub shared: BTreeMap<PathBuf, Vec<u8>>,
    pub nodes: BTreeMap<String, String>,
    pub read_errors: BTreeMap<String, String>,
    pub library: PathBuf,
}

impl Sources {
    pub fn engine(&self) -> Result<gemma::LiveGraph, String> {
        gemma::Engine::in_project_with_scripts(
            &self.project.root,
            &self.prelude,
            Some(super::catalog::BUDGET),
            &self.ui,
            self.scripts.clone(),
        )
        .and_then(|engine| engine.live(&Default::default()))
        .map_err(|e| e.to_string())
    }

    pub fn needs_restart(&self, previous: &Self) -> bool {
        self.prelude != previous.prelude
            || self.scripts != previous.scripts
            || !same_code(&self.shared, &previous.shared)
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

    pub fn path(&self, stem: &str) -> PathBuf {
        if let Some(path) = self.project.nodes.get(stem) {
            return path.clone();
        }
        if let Some((name, id)) = stem.split_once('#')
            && let Some(package) = self.project.packages.get(name)
        {
            return package.dir.join(format!("{id}.js"));
        }
        self.library.join(format!("{stem}.js"))
    }

    pub fn writable(&self, stem: &str) -> bool {
        match stem.split_once('#') {
            Some((name, _)) => self.project.packages.get(name).is_some_and(|p| p.editable),
            None => true,
        }
    }

    pub fn save(&mut self, stem: &str, source: Option<&str>) -> io::Result<()> {
        if !self.writable(stem) {
            return Err(io::Error::other(
                "Fork the installed library before editing it.",
            ));
        }
        let path = self.path(stem);
        let previous = self.nodes.get(stem).map(String::as_str);
        if let Some(error) = self.read_errors.get(stem) {
            if source.is_none() || path.try_exists()? {
                return Err(io::Error::other(error.clone()));
            }
            packages::write(&path, None, source)?;
            self.read_errors.remove(stem);
        } else if let Some((package, id)) = stem.split_once('#')
            && (previous.is_none() || source.is_none())
        {
            packages::node_file(self, stem, source).map_err(io::Error::other)?;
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
            packages::node_file(self, stem, source).map_err(io::Error::other)?;
        } else {
            packages::write(&path, previous, source)?;
        }
        if let Some(source) = source {
            self.nodes.insert(stem.to_owned(), source.to_owned());
            Arc::make_mut(&mut self.project)
                .nodes
                .insert(stem.to_owned(), path);
        } else {
            self.nodes.remove(stem);
            Arc::make_mut(&mut self.project).nodes.remove(stem);
        }
        Ok(())
    }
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
                std::env::current_dir().ok().filter(|dir| {
                    dir.join("package.json").is_file()
                        || dir.join("workspace.json").is_file()
                        || dir.join("nodes").is_dir()
                        || dir.join("library").is_dir()
                })
            })?;
        Some(Self { root })
    }

    pub fn local() -> Self {
        let checkout = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        Self::chosen().unwrap_or_else(|| {
            let root = std::env::current_exe()
                .ok()
                .and_then(|exe| exe.parent().map(Path::to_owned))
                .filter(|dir| {
                    dir.join("package.json").is_file()
                        || dir.join("library").is_dir()
                        || !checkout.join("src/prelude.js").is_file()
                })
                .unwrap_or(checkout);
            Self { root }
        })
    }

    pub fn first() -> (Self, Option<PathBuf>) {
        let local = Self::local();
        let own = local.root.join("workspace.json");
        let gemma = gemma::project::libraries().and_then(Path::parent);
        let chosen =
            Self::chosen().is_some() && (own.is_file() || gemma != Some(local.root.as_path()));
        if !chosen && let Some(file) = projects::last() {
            return (Self::of(&file, None), Some(file));
        }
        (local, (chosen || own.is_file()).then_some(own))
    }

    pub fn of(file: &Path, named: Option<&Path>) -> Self {
        named
            .and_then(|project| Self::named(file, project))
            .or_else(|| Self::around(file))
            .map_or_else(Self::local, |root| Self { root })
    }

    pub fn named(file: &Path, project: &Path) -> Option<PathBuf> {
        let folder = file.parent().unwrap_or(file);
        let root = folder.join(project).canonicalize().ok()?;
        root.is_dir().then_some(root)
    }

    pub fn around(file: &Path) -> Option<PathBuf> {
        if let Some(root) = projects::home::root(file) {
            return Some(root);
        }
        let home = dirs::home_dir().and_then(|dir| dir.canonicalize().ok());
        Self::below(home.as_deref(), file)
    }

    fn below(home: Option<&Path>, file: &Path) -> Option<PathBuf> {
        file.ancestors()
            .skip(1)
            .take_while(|dir| dir.parent().is_some() && home != Some(dir))
            .find(|dir| {
                dir.join("package.json").is_file()
                    || dir.join("nodes").is_dir()
                    || dir.join("library").is_dir()
            })
            .map(Path::to_owned)
    }

    #[cfg(test)]
    pub fn fixture() -> (tempfile::TempDir, Self) {
        let folder = tempfile::tempdir_in("target").unwrap();
        let root = folder.path().canonicalize().unwrap();
        let library = root.join("library");
        fs::create_dir_all(&library).unwrap();
        let project = Project::open(env!("CARGO_MANIFEST_DIR")).unwrap();
        for pkg in project.packages.values() {
            let shared = format!("shared/{}", pkg.name);
            for module in &pkg.modules {
                let path = library
                    .join(&shared)
                    .join(module.strip_prefix(&pkg.dir).unwrap());
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::copy(module, path).unwrap();
            }
            let fonts = pkg.dir.join("fonts");
            if fonts.is_dir() {
                packages::copy_package(&fonts, &library.join(&shared).join("fonts")).unwrap();
            }
            for (key, path) in &pkg.nodes {
                let source = fs::read_to_string(path)
                    .unwrap()
                    .replace("from \"./", &format!("from \"./{shared}/"));
                fs::write(library.join(format!("{key}.js")), source).unwrap();
            }
        }
        let libraries = concat!(env!("CARGO_MANIFEST_DIR"), "/libraries/*");
        let names = serde_json::json!({"compilerOptions":{"paths":{"@gemma/*":[libraries]}}});
        fs::write(library.join("tsconfig.json"), names.to_string()).unwrap();
        (folder, Self { root })
    }

    pub fn watch(
        &self,
        mut sent: Result<Sources, String>,
        stop: mpsc::Receiver<()>,
        notify: impl Fn(Option<&Sources>, Option<&Sources>) -> bool,
    ) {
        let mut previous = sent.clone();
        let mut seen = Seen::default();
        let mut changed = false;
        while matches!(
            stop.recv_timeout(Duration::from_millis(175)),
            Err(mpsc::RecvTimeoutError::Timeout)
        ) {
            if let Some(current) = seen.refresh(|used| self.read_tracked(used))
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
        self.read_tracked(&mut BTreeSet::new())
    }

    fn read_tracked(&self, used: &mut BTreeSet<PathBuf>) -> Result<Sources, String> {
        let project = Project::open_tracked(&self.root, used)?;
        let root = &project.root;
        let prelude = root.join("src/prelude.js");
        used.insert(prelude.clone());
        used.extend(project.nodes.values().cloned());
        let mut shared = BTreeMap::new();
        for path in project
            .modules
            .iter()
            .chain(project.packages.values().flat_map(|p| &p.modules))
        {
            used.insert(path.clone());
            shared.insert(
                path.clone(),
                fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?,
            );
        }
        let configs = ["bun.lock", "bunfig.toml", "tsconfig.json", "package.json"]
            .map(|name| root.join(name));
        for path in configs.into_iter().chain(
            project
                .workspaces
                .values()
                .flat_map(|dir| [dir.join("package.json"), dir.join("tsconfig.json")]),
        ) {
            used.insert(path.clone());
            if path.is_file() {
                shared.insert(
                    path.clone(),
                    fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?,
                );
            }
        }
        let dir = root.join("ui");
        used.insert(dir.clone());
        let mut scripts = BTreeMap::new();
        if dir.is_dir() {
            for entry in fs::read_dir(&dir).map_err(|e| e.to_string())? {
                let path = entry.map_err(|e| e.to_string())?.path();
                if let Some(name) = path.file_name().and_then(|s| s.to_str())
                    && !name.starts_with('.')
                    && name.ends_with(".js")
                {
                    used.insert(path.clone());
                    if path.is_file() {
                        scripts.insert(name.to_owned(), read(&path)?);
                    }
                }
            }
        }
        let mut files = Sources {
            scripts: Arc::new(engine_scripts(root, used)?),
            ui: gemma::ui_source(scripts),
            prelude: if prelude.is_file() {
                read(&prelude)?
            } else {
                gemma::embedded_prelude().into()
            },
            library: if root.join("library").is_dir() && !root.join("package.json").exists() {
                root.join("library")
            } else {
                root.join("nodes")
            },
            project: Arc::new(project),
            nodes: BTreeMap::new(),
            read_errors: BTreeMap::new(),
            shared,
        };
        for (stem, path) in &files.project.nodes {
            let source = read(path).unwrap_or_else(|error| {
                files.read_errors.insert(stem.clone(), error);
                String::new()
            });
            files.nodes.insert(stem.clone(), source);
        }
        Ok(files)
    }
}

fn same_code(files: &BTreeMap<PathBuf, Vec<u8>>, previous: &BTreeMap<PathBuf, Vec<u8>>) -> bool {
    let same = |(path, new): (&PathBuf, &Vec<u8>)| {
        previous.get(path).is_some_and(|old| {
            new == old
                || path.ends_with("package.json")
                    && unlabeled(new).is_some_and(|new| unlabeled(old) == Some(new))
        })
    };
    files.len() == previous.len() && files.iter().all(same)
}

fn unlabeled(manifest: &[u8]) -> Option<String> {
    let mut manifest: serde_json::Map<_, _> = serde_json::from_slice(manifest).ok()?;
    manifest.shift_remove("description");
    if let Some(gemma) = manifest.get_mut("gemma").and_then(|g| g.as_object_mut()) {
        gemma.shift_remove("displayName");
        gemma.shift_remove("description");
    }
    serde_json::to_string(&manifest).ok()
}

fn engine_scripts(root: &Path, used: &mut BTreeSet<PathBuf>) -> Result<Scripts, String> {
    let paths = ["bun", "clock", "nodes", "simulation", "io", "background"]
        .map(|name| root.join("src").join(name).with_extension("js"));
    used.extend(paths.iter().cloned());
    if !paths.iter().all(|path| path.is_file()) {
        return Ok(Scripts::embedded());
    }
    let [bun, clock, nodes, simulation, io, background] = &paths;
    Ok(Scripts {
        bun: read(bun)?,
        clock: read(clock)?,
        nodes: read(nodes)?,
        simulation: read(simulation)?,
        io: read(io)?,
        background: read(background)?,
    })
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::disk::Stamp;

    #[test]
    fn a_file_belongs_to_the_project_that_it_names_or_the_nearest_one_around_it() {
        let folder = tempfile::tempdir_in("target").unwrap();
        let top = folder.path().canonicalize().unwrap();
        let make = |path: &str| {
            let dir = top.join(path);
            fs::create_dir_all(&dir).unwrap();
            dir
        };
        make("outer/nodes");
        make("outer/sets/live");
        make("inner/deep/library");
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
        assert_eq!(Paths::of(alone, None).root, Paths::local().root);
    }

    #[test]
    fn the_watched_paths_cover_every_edit_that_changes_the_sources() {
        let (_folder, Paths { root }) = Paths::fixture();
        fs::remove_dir_all(root.join("library")).unwrap();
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
        for name in ["bun", "clock", "nodes", "simulation", "io"] {
            write(&format!("src/{name}.js"), name);
        }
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
            let sources = paths.read_tracked(&mut used);
            (sources, look(used))
        };
        let pause = || std::thread::sleep(Duration::from_millis(30));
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
            ("the toolkit", &|| write("ui/extra.js", "1;")),
            ("the prelude", &|| write("src/prelude.js", "1;")),
            ("the last engine script", &|| {
                write("src/background.js", "1;")
            }),
            ("an engine script", &|| write("src/simulation.js", "1;")),
            ("a config", &|| write("tsconfig.json", "{}")),
        ];
        for (name, edit) in edits {
            pause();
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
                pause();
                let (_, seen) = read();
                step();
                assert!(look(seen.keys().cloned().collect()) != seen, "{folder}");
            }
            assert!(read().0.unwrap().project.workspaces.contains_key(name));
        }
    }

    #[test]
    fn an_edit_is_passed_on_once_after_it_settles() {
        let (_folder, paths) = Paths::fixture();
        let file = paths.root.join("library/own.js");
        fs::write(&file, "one").unwrap();
        let first = paths.read().unwrap();
        let (stop, stopped) = mpsc::channel();
        let (send, changes) = mpsc::channel();
        let watch = std::thread::spawn(move || {
            paths.watch(Ok(first), stopped, |old, new| {
                let source = |files: Option<&Sources>| files.unwrap().nodes["own"].clone();
                send.send((source(old), source(new))).is_ok()
            })
        });
        let next = || changes.recv_timeout(Duration::from_secs(60)).unwrap();
        fs::write(&file, "two").unwrap();
        assert_eq!(next(), ("one".into(), "two".into()));
        fs::write(&file, "six").unwrap();
        assert_eq!(next(), ("two".into(), "six".into()));
        assert!(changes.recv_timeout(Duration::from_millis(600)).is_err());
        drop(stop);
        watch.join().unwrap();
    }
}
