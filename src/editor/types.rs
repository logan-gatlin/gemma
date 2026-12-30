use super::{
    disk::{blank, stage},
    sources::Sources,
    stash::{self, NODES},
};
use gemma::project::libraries;
use gemma_shared::{Real as _, publish, publish_folder, system};
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, Write as _},
    path::{Path, PathBuf},
};

const CONFIGS: [(&str, [&str; 4]); 2] = [
    ("tsconfig.json", ["ts", "tsx", "mts", "cts"]),
    ("jsconfig.json", ["js", "jsx", "mjs", "cjs"]),
];
pub const PRIVATE: &str = ".gemma";
const UNSEEN: (&str, &str) = (".gitignore", "*\n");

fn shipped() -> Option<PathBuf> {
    let types = gemma::checker::declarations().ok()?;
    if !gemma::SHIPPED {
        return Some(types.to_owned());
    }
    let gemma = libraries()?.parent()?;
    let door = gemma.with_file_name("current");
    let newest = door.real().is_ok_and(|leads| leads == gemma);
    let gemma = if newest { &door } else { gemma };
    Some(gemma.join("types")).filter(|path| usable(path))
}

fn usable(types: &Path) -> bool {
    CONFIGS.iter().all(|(name, _)| types.join(name).is_file())
}

fn text(name: &str) -> String {
    format!("{{ \"extends\": \"./{PRIVATE}/{name}\" }}\n")
}

pub fn made(path: &Path) -> bool {
    let known = CONFIGS.iter().find(|(name, _)| path.ends_with(name));
    known.is_some_and(|(name, _)| {
        path.symlink_metadata().is_ok_and(|data| data.is_file())
            && fs::read_to_string(path).is_ok_and(|there| there.trim() == text(name).trim())
    })
}

fn leads(config: &Path) -> Option<PathBuf> {
    let config: Value = serde_json::from_slice(&fs::read(config).ok()?).ok()?;
    config["extends"].as_str().map(PathBuf::from)
}

fn point(folder: &Path, types: &Path, opened: bool) -> io::Result<()> {
    let place = folder.join(PRIVATE);
    let texts = CONFIGS.map(|(name, _)| {
        let goal = types.join(name);
        let path = goal.to_string_lossy().replace('\\', "/");
        (name, goal, json!({ "extends": path }).to_string())
    });
    match place.symlink_metadata() {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let made = stage(folder)?;
            fs::write(made.path().join(UNSEEN.0), UNSEEN.1)?;
            for (name, _, text) in texts {
                fs::write(made.path().join(name), text)?;
            }
            publish_folder(made, &place)
        }
        Ok(data)
            if data.is_dir()
                && fs::read_to_string(place.join(UNSEEN.0)).is_ok_and(|text| text == UNSEEN.1) =>
        {
            for (name, goal, text) in texts {
                let old = leads(&place.join(name));
                if old.is_some_and(|old| old == goal || !opened && old.is_file()) {
                    continue;
                }
                let mut file = blank(&place)?;
                file.write_all(text.as_bytes())?;
                system::persist(file, &place.join(name))?;
            }
            Ok(())
        }
        Ok(_) => Err(io::ErrorKind::AlreadyExists.into()),
        Err(error) => Err(error),
    }
}

fn offer_in(folder: &Path, code: &[&Path], types: &Path, opened: bool) -> io::Result<()> {
    let wanted = CONFIGS.map(|(name, kinds)| {
        let kind = |file: &&Path| {
            let ending = file.extension();
            ending.is_some_and(|ending| kinds.iter().any(|kind| ending == *kind))
        };
        code.iter().any(kind).then_some(name)
    });
    if wanted == [None; 2] {
        return Ok(());
    }
    point(folder, types, opened)?;
    let others = |dir: &Path| {
        CONFIGS.iter().any(|(name, _)| {
            let path = dir.join(name);
            path.symlink_metadata().is_ok() && !made(&path)
        })
    };
    if folder.ancestors().any(others) {
        return Ok(());
    }
    for name in wanted.into_iter().flatten() {
        let path = folder.join(name);
        if path.symlink_metadata().is_err() {
            let mut file = blank(folder)?;
            file.write_all(text(name).as_bytes())?;
            publish(file.into_temp_path(), &path, None)?;
        }
    }
    Ok(())
}

pub fn offer(sources: &Sources, opened: bool) {
    if !cfg!(test)
        && (!sources.project.modules.is_empty()
            || sources.nodes.keys().any(|key| !sources.ships(key))
            || sources
                .project
                .packages
                .values()
                .any(|package| package.editable && !package.modules.is_empty()))
        && let Some(types) = shipped()
    {
        let shelf = stash::folder(&sources.project.root);
        give(sources, shelf.as_deref(), &types, opened);
    }
}

fn give(sources: &Sources, shelf: Option<&Path>, types: &Path, opened: bool) {
    let project = &*sources.project;
    let gemma = libraries().and_then(Path::parent);
    let editable = project.packages.values().filter(|package| package.editable);
    let modules = editable.flat_map(|package| &package.modules);
    let files = project.nodes.values().chain(&project.modules);
    let files: Vec<_> = files.chain(modules).map(PathBuf::as_path).collect();
    let shelf = shelf.map(|shelf| shelf.join(NODES));
    for folder in [Some(&project.root), shelf.as_ref()].into_iter().flatten() {
        let own = |file: &&&Path| {
            let inner = file.strip_prefix(folder);
            inner.is_ok_and(|inner| inner.iter().all(|part| part != "node_modules"))
        };
        let own: Vec<_> = files.iter().filter(own).copied().collect();
        if gemma != Some(folder) && folder.is_dir() {
            let _ = offer_in(folder, &own, types, opened);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::sources::Paths;

    struct Desk {
        _folder: tempfile::TempDir,
        top: PathBuf,
        paths: Paths,
    }

    impl Desk {
        fn new() -> Self {
            let folder = tempfile::tempdir_in("target").unwrap();
            let top = folder.path().real().unwrap();
            let root = top.join("repo/own");
            let desk = Self {
                _folder: folder,
                top,
                paths: Paths { root },
            };
            for types in ["old", "new"] {
                for (name, _) in CONFIGS {
                    desk.put(&format!("{types}/{name}"), "{}");
                }
            }
            fs::create_dir_all(desk.top.join("repo/own")).unwrap();
            desk
        }

        fn put(&self, file: &str, text: &str) {
            let path = self.top.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }

        fn settle(&self, types: &str, opened: bool) -> Vec<String> {
            let before = self.paths.read().unwrap();
            give(&before, None, &self.top.join(types), opened);
            assert!(before == self.paths.read().unwrap());
            let entries = fs::read_dir(&self.paths.root).unwrap();
            let names = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap());
            let mut names: Vec<_> = names.filter(|name| name != "nodes").collect();
            names.sort();
            names
        }

        fn leads(&self) -> PathBuf {
            leads(&self.paths.root.join(PRIVATE).join("tsconfig.json")).unwrap()
        }
    }

    #[test]
    fn a_project_gets_only_the_configs_that_its_code_needs() {
        let desk = Desk::new();
        desk.put("repo/own/node_modules/wave/node.ts", "");
        desk.put(
            "repo/own/node_modules/wave/package.json",
            r#"{"name":"wave","gemma":{"nodes":{"wave":"./node.ts"}}}"#,
        );
        desk.put(
            "repo/own/package.json",
            r#"{"dependencies":{"wave":"1"},"gemma":{"nodes":{}}}"#,
        );
        assert_eq!(desk.settle("old", true), ["node_modules", "package.json"]);
        fs::remove_dir_all(desk.top.join("repo/own/node_modules")).unwrap();
        fs::remove_file(desk.top.join("repo/own/package.json")).unwrap();
        desk.put("repo/own/nodes/a.js", "");
        assert_eq!(desk.settle("old", true), [PRIVATE, "jsconfig.json"]);
        desk.put("repo/own/nodes/b.ts", "");
        let both = [PRIVATE, "jsconfig.json", "tsconfig.json"];
        assert_eq!(desk.settle("old", false), both);
        let old = desk.top.join("old/tsconfig.json");
        assert_eq!(desk.settle("new", false), both);
        assert_eq!(desk.leads(), old);
        desk.settle("new", true);
        assert_eq!(desk.leads(), desk.top.join("new/tsconfig.json"));
        desk.settle("old", true);
        fs::remove_file(old).unwrap();
        desk.settle("new", false);
        assert_eq!(desk.leads(), desk.top.join("new/tsconfig.json"));
    }

    #[test]
    fn what_a_person_made_stays_as_it_is() {
        let desk = Desk::new();
        desk.put("repo/own/nodes/a.ts", "");
        desk.put("repo/jsconfig.json", "{}");
        assert_eq!(desk.settle("new", true), [PRIVATE]);
        fs::remove_file(desk.top.join("repo/jsconfig.json")).unwrap();
        let own = desk.paths.root.join("tsconfig.json");
        #[cfg(unix)]
        {
            desk.put("repo/one", &text("tsconfig.json"));
            system::link("../one", &own).unwrap();
            assert!(!made(&own));
            assert_eq!(desk.settle("new", true), [PRIVATE, "tsconfig.json"]);
            assert!(own.is_symlink());
            fs::remove_file(&own).unwrap();
        }
        fs::remove_dir_all(desk.paths.root.join(PRIVATE)).unwrap();
        desk.put("repo/own/.gemma/tsconfig.json", "mine");
        assert_eq!(desk.settle("new", true), [PRIVATE]);
        let private = desk.paths.root.join(PRIVATE);
        assert_eq!(fs::read_dir(&private).unwrap().count(), 1);
        assert_eq!(
            fs::read_to_string(private.join("tsconfig.json")).unwrap(),
            "mine"
        );
    }
}
