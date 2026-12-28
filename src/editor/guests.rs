use super::{
    catalog::{Catalog, Checks},
    document::Document,
    packages, projects,
    sources::{Paths, Sources},
    stash::{alike, bring, equal},
    workspace::{Workspace, neighbors},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
    sync::Arc,
};

#[derive(Default)]
pub struct Luggage {
    files: Vec<(PathBuf, PathBuf)>,
    folders: Vec<PathBuf>,
}

impl Luggage {
    fn make_room(&mut self, folder: &Path) -> io::Result<()> {
        let new = folder.ancestors().take_while(|dir| !dir.exists());
        let new: Vec<_> = new.map(Path::to_owned).collect();
        fs::create_dir_all(folder)?;
        self.folders.extend(new.into_iter().rev());
        Ok(())
    }

    fn copy(&mut self, from: &Path, to: &Path) -> io::Result<()> {
        self.make_room(to.parent().unwrap_or(to))?;
        let mut new = fs::File::create_new(to)?;
        self.files.push((from.to_owned(), to.to_owned()));
        io::copy(&mut fs::File::open(from)?, &mut new).map(drop)
    }
}

impl Catalog {
    pub fn give_back(&mut self, doc: &mut Document, brought: Luggage) -> Result<(), String> {
        let mut sources = self.sources.clone();
        for (from, to) in brought.files {
            if !equal(&from, &to).unwrap_or(false) || fs::remove_file(&to).is_err() {
                continue;
            }
            Arc::make_mut(&mut sources.shared).remove(&to);
            let project = Arc::make_mut(&mut sources.project);
            let stems = project.nodes.iter().filter(|(_, path)| **path == to);
            for stem in stems.map(|(stem, _)| stem.clone()).collect::<Vec<_>>() {
                project.nodes.remove(&stem);
                sources.nodes.remove(&stem);
            }
        }
        for folder in brought.folders.iter().rev() {
            let _ = fs::remove_dir(folder);
        }
        if sources == self.sources {
            return Ok(());
        }
        self.sources.shared = sources.shared.clone();
        self.reload_checked(doc, sources, &Checks::new())
    }
}

impl Workspace {
    pub fn bring_nodes(
        &mut self,
        from: &Path,
        doc: &mut Document,
        catalog: &mut Catalog,
        brought: &mut Luggage,
    ) -> Vec<String> {
        let kinds: BTreeSet<_> = self
            .graph
            .project()
            .filter_map(|entry| entry.kind.map(str::to_owned))
            .collect();
        let lacking = |kind: &str| !catalog.entries.values().any(|entry| entry.stem == kind);
        let (packed, own): (Vec<_>, Vec<_>) =
            kinds.into_iter().partition(|kind| kind.contains('#'));
        let packages = packed.iter().filter(|kind| lacking(kind));
        let packages: BTreeSet<_> = packages.filter_map(|kind| kind.split('#').next()).collect();
        let mut notes: Vec<_> = packages
            .into_iter()
            .map(|package| {
                format!("Some nodes need the package {package}, which this project does not have.")
            })
            .collect();
        if own.is_empty() {
            return notes;
        }
        let root = from.to_owned();
        let theirs = match (Paths { root }).read() {
            Ok(theirs) => theirs,
            Err(error) => {
                notes.push(format!(
                    "The nodes of the other project stay there. {error}"
                ));
                return notes;
            }
        };
        let mut sources = catalog.sources.clone();
        let mut names = BTreeMap::new();
        for stem in own {
            if !theirs.nodes.contains_key(&stem) {
                continue;
            }
            let name = sources.room_for(&stem, &theirs);
            if !sources.nodes.contains_key(&name)
                && let Err(error) = sources.host(&stem, &name, &theirs, brought)
            {
                notes.push(error);
            }
            names.insert(stem, name);
        }
        self.graph.update_project(|node| {
            if let Some(name) = names.get(node.kind) {
                node.kind.clone_from(name);
            }
        });
        if sources == catalog.sources {
            return notes;
        }
        catalog.sources.shared = sources.shared.clone();
        if let Err(error) = catalog.reload_checked(doc, sources, &Checks::new()) {
            notes.push(error);
        }
        for name in names.values() {
            let entry = catalog.entries.values().find(|entry| entry.stem == *name);
            if let Some(failed) = entry.and_then(|entry| entry.rejected.as_ref()) {
                let reason = failed.trace.lines().next().unwrap_or_default();
                let lacks = reason.split_once("Cannot find package '");
                notes.push(match lacks.and_then(|(_, rest)| rest.split_once('\'')) {
                    Some((package, _)) => {
                        format!(
                            "{name} needs the package {package}, which this project does not have."
                        )
                    }
                    None => format!("{name} does not work here. {reason}"),
                });
            }
        }
        notes
    }

    pub fn bring_files(
        &mut self,
        from: Option<&Path>,
        catalog: &Catalog,
        brought: &mut Luggage,
    ) -> Vec<String> {
        let root = &catalog.sources.project.root;
        let mut stay = BTreeSet::new();
        let mut take = |path: &str, slot: &gemma::FileSlot| {
            let whole = Path::new(path);
            let theirs = from.is_some_and(|from| whole.starts_with(from) && whole.exists());
            if !theirs {
                return projects::home::within(root, whole).unwrap_or_else(|_| path.to_owned());
            }
            let copy = slot.accepts(whole).then(|| {
                let assets = root.join("assets");
                brought.make_room(&assets)?;
                let near = neighbors(whole, slot.role)?;
                if !near.is_empty() {
                    let from = whole.parent().unwrap_or(whole);
                    let folder = tempfile::Builder::new()
                        .prefix("model-")
                        .tempdir_in(&assets)?;
                    let mut copies = Luggage::default();
                    for path in near.iter().map(PathBuf::as_path).chain([whole]) {
                        let relative = path.strip_prefix(from).map_err(io::Error::other)?;
                        copies.copy(path, &folder.path().join(relative))?;
                    }
                    let folder = folder.keep();
                    brought.folders.push(folder.clone());
                    brought.folders.extend(copies.folders);
                    brought.files.extend(copies.files);
                    let to = folder.join(whole.file_name().unwrap_or_default());
                    return projects::home::within(root, &to);
                }
                let (path, new) = bring(whole, root)?;
                if new {
                    let file = (whole.to_owned(), root.join(&path));
                    brought.files.push(file);
                }
                io::Result::Ok(path)
            });
            let why = match copy {
                Some(Ok(place)) => return place,
                Some(Err(error)) => format!(" Could not copy it. {error}"),
                None => String::new(),
            };
            let name = whole.file_name().unwrap_or_default().to_string_lossy();
            stay.insert((name.into_owned(), why));
            path.to_owned()
        };
        let Ok(()) = self.each_file(|config, pick| {
            if pick.slot.role != gemma::FileRole::Target
                && let Some((text, path)) = pick.setting(config)
                && path.is_absolute()
                && let Some(name) = path.to_str()
            {
                *text = pick.address(&take(name, &pick.slot));
            }
            Ok::<_, std::convert::Infallible>(())
        });
        let other = from.and_then(Path::file_name).unwrap_or_default();
        let other = other.to_string_lossy();
        let stay = stay.into_iter();
        stay.map(|(name, why)| format!("{name} stays in {other} and is used from there.{why}"))
            .collect()
    }
}

impl Sources {
    fn room_for(&self, stem: &str, theirs: &Self) -> String {
        let taken = |name: &str| {
            let mut stems = self.nodes.keys();
            stems.any(|other| alike(other, name)) || self.path(name).exists()
        };
        let mut names = (1..).map(|n| match n {
            1 => stem.to_owned(),
            n => format!("{stem}-{n}"),
        });
        let source = theirs.nodes.get(stem);
        let company = theirs.company(stem);
        let mut company = company.iter().map(|file| self.seat(file, theirs));
        let known = company.all(|(from, to)| equal(from, &to).unwrap_or(false));
        let fits = |name: &String| known && self.nodes.get(name) == source || !taken(name);
        names.find(fits).expect("endless names")
    }

    fn seat<'a>(&self, file: &'a Path, theirs: &Self) -> (&'a Path, PathBuf) {
        let inner = file.strip_prefix(&theirs.project.root);
        let inner = inner.expect("a file of the project");
        (file, self.project.root.join(inner))
    }

    fn host(
        &mut self,
        stem: &str,
        name: &str,
        theirs: &Self,
        brought: &mut Luggage,
    ) -> Result<(), String> {
        let source = &theirs.nodes[stem];
        let (home, root) = (&theirs.project.root, self.project.root.clone());
        let from = theirs.path(stem);
        let company = theirs.company(stem);
        if !company.is_empty() && from.parent() != Some(&*home.join("nodes")) {
            return Err(format!(
                "{stem} stays there, because its files lie elsewhere."
            ));
        }
        let mut copies = vec![];
        for file in company {
            let (_, to) = self.seat(&file, theirs);
            if !to.exists() {
                copies.push((file, to));
            } else if !equal(&file, &to).unwrap_or(false) {
                let inner = to.strip_prefix(&root).unwrap_or(&to).display();
                return Err(format!(
                    "{stem} needs {inner}, and this project has another file with this name."
                ));
            }
        }
        let failed = |error: io::Error| format!("Could not copy {stem} into the project. {error}");
        for (file, to) in copies {
            brought.copy(&file, &to).map_err(failed)?;
            if let Some(text) = theirs.shared.get(&file) {
                Arc::make_mut(&mut self.shared).insert(to, text.clone());
            }
        }
        let ending = from.extension().unwrap_or_default().to_string_lossy();
        let to = root.join("nodes").join(format!("{name}.{ending}"));
        brought.make_room(&root.join("nodes")).map_err(failed)?;
        packages::write(&to, None, Some(source)).map_err(failed)?;
        brought.files.push((from, to.clone()));
        let project = Arc::make_mut(&mut self.project);
        project.nodes.insert(name.to_owned(), to);
        self.nodes.insert(name.to_owned(), source.clone());
        Ok(())
    }
}
