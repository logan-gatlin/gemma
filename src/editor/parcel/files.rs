use super::{Goods, Hold, Lacking, Own};
use crate::editor::{
    projects::{self, USUAL, another, apart, home},
    sources::Paths,
    types,
    workspace::{Pick, neighbors},
};
use gemma::{FileRole, Project, project::SCRIPTS};
use gemma_shared::{Real as _, Stamp};
use gemma_start::Show;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io,
    path::{Component, Path, PathBuf},
};

const PLACE: &str = "files";

pub struct Files {
    root: PathBuf,
    pub whole: bool,
    needed: BTreeSet<PathBuf>,
    made: Vec<PathBuf>,
    folders: BTreeMap<PathBuf, String>,
    watched: BTreeMap<PathBuf, Stamp>,
    carried: BTreeMap<String, PathBuf>,
    lacking: Vec<Lacking>,
}

pub fn shown(path: &Path) -> bool {
    path.components().all(|part| match part {
        Component::Normal(name) => !apart(&name.to_string_lossy()),
        _ => false,
    })
}

pub fn words(path: &Path) -> String {
    let parts: Vec<_> = path.iter().map(|part| part.to_string_lossy()).collect();
    parts.join("/")
}

pub fn walk(
    from: &Path,
    to: &str,
    take: &dyn Fn(&Path) -> bool,
    put: &mut dyn FnMut(String, PathBuf) -> io::Result<()>,
) -> io::Result<()> {
    visit(from, to, take, &mut |_| Ok(()), put)
}

fn visit(
    from: &Path,
    to: &str,
    take: &dyn Fn(&Path) -> bool,
    enter: &mut dyn FnMut(&Path) -> io::Result<()>,
    put: &mut dyn FnMut(String, PathBuf) -> io::Result<()>,
) -> io::Result<()> {
    let around = from.real()?;
    enter(from)?;
    for entry in fs::read_dir(from)? {
        let path = entry?.path();
        if !take(&path) {
            continue;
        }
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let to = format!("{to}/{name}");
        let data = path.metadata()?;
        if data.is_file() {
            put(to, path)?;
        } else if data.is_dir() && !around.starts_with(path.real()?) {
            visit(&path, &to, take, enter, put)?;
        }
    }
    Ok(())
}

impl Files {
    pub fn new(file: &Path, project: &Project) -> Self {
        let root = project.root.clone();
        let gemma = project.libraries.as_deref().and_then(Path::parent);
        let around = Paths::around(file).and_then(|root| root.real().ok());
        Self {
            whole: around.as_ref() == Some(&root) && home::portable(&root) && gemma != Some(&*root),
            root,
            needed: BTreeSet::new(),
            made: vec![],
            folders: BTreeMap::new(),
            watched: BTreeMap::new(),
            carried: BTreeMap::new(),
            lacking: vec![],
        }
    }

    fn carry(&mut self, real: &Path, pick: &Pick) -> io::Result<String> {
        let mut near = neighbors(real, pick.slot.role)?;
        near.retain(|file| {
            if file.is_file() {
                return true;
            }
            self.lacking.push(Lacking {
                path: file.clone(),
                owner: pick.node.clone(),
                node: pick.title.clone(),
                file: file.display().to_string(),
            });
            false
        });
        self.bring(real, near)
    }

    pub fn look(&mut self, config: &mut gemma::Settings, pick: &Pick) -> io::Result<()> {
        let Some((text, path)) = pick.setting(config) else {
            return Ok(());
        };
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let place = if pick.slot.role == FileRole::Target {
            let place = self.root.join(&path);
            let inner = place.strip_prefix(&self.root).ok().map(words);
            self.made.push(place);
            inner.unwrap_or_else(|| name.into_owned())
        } else if let Ok(real) = self.root.join(&path).real()
            && (pick.slot.role == FileRole::Folder && real.is_dir()
                || pick.slot.accepts(&path) && real.is_file())
        {
            self.carry(&real, pick)?
        } else {
            if !pick.slot.fed {
                self.lacking.push(Lacking {
                    path: self.root.join(&path),
                    owner: pick.node.clone(),
                    file: path.display().to_string(),
                    node: pick.title.clone(),
                });
            }
            name.into_owned()
        };
        *text = pick.address(&place);
        Ok(())
    }

    pub fn read(&mut self, path: PathBuf, node: String) -> io::Result<Option<String>> {
        if let Ok(real) = path.real()
            && (real.is_file() || real.is_dir())
        {
            return self.bring(&real, vec![]).map(Some);
        }
        self.lacking.push(Lacking {
            path: path.clone(),
            owner: node.clone(),
            node,
            file: path.display().to_string(),
        });
        Ok(None)
    }

    fn bring(&mut self, real: &Path, mut found: Vec<PathBuf>) -> io::Result<String> {
        if let Ok(inner) = real.strip_prefix(&self.root)
            && self.whole
            && shown(inner)
        {
            self.needed.extend(found);
            self.needed.insert(real.into());
            return Ok(words(inner));
        }
        let folder = if real.is_dir() {
            real
        } else {
            real.parent().unwrap_or(real)
        };
        if real.is_dir() {
            let take = |path: &Path| {
                !path.is_symlink() && shown(Path::new(path.file_name().unwrap_or_default()))
            };
            let mut enter = |path: &Path| {
                self.watched.insert(path.to_owned(), Stamp::read(path)?);
                Ok(())
            };
            visit(real, "", &take, &mut enter, &mut |_, path| {
                found.push(path);
                Ok(())
            })?;
        } else {
            found.push(real.into());
        }
        let inner = |path: &Path| words(path.strip_prefix(folder).unwrap_or(path));
        let to = match self.folders.get(folder) {
            Some(to) => to.clone(),
            None => self.fresh(folder, real.is_dir(), &found),
        };
        for path in found {
            self.carried.insert(format!("{to}/{}", inner(&path)), path);
        }
        Ok(if real.is_dir() {
            to
        } else {
            format!("{to}/{}", inner(real))
        })
    }

    fn fresh(&mut self, folder: &Path, own: bool, found: &[PathBuf]) -> String {
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        let start = if own {
            format!("{PLACE}/{name}")
        } else {
            PLACE.into()
        };
        let tries = (1..).map(|n| match n {
            1 => start.clone(),
            n => format!("{start}/{n}"),
        });
        let free = |to: &String| {
            let mut found = found
                .iter()
                .filter_map(|path| path.strip_prefix(folder).ok());
            let taken = |path: &Path| self.carried.contains_key(&format!("{to}/{}", words(path)));
            let there = self.whole && own && self.root.join(to).exists();
            !there && !found.any(|path| taken(path) || self.root.join(to).join(path).exists())
        };
        let to = { tries }.find(free).expect("endless names");
        self.folders.insert(folder.into(), to.clone());
        to
    }

    fn is_made(&self, path: &Path) -> bool {
        let stem = |path: &Path| {
            path.file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        };
        let own = stem(path);
        !self.needed.contains(path)
            && self.made.iter().any(|made| {
                let rest = own.strip_prefix(&stem(made));
                let number = |rest: &str| {
                    let number = rest.strip_prefix(' ');
                    rest.is_empty() || number.is_some_and(|n| n.parse::<u32>().is_ok())
                };
                made.parent() == path.parent()
                    && made.extension() == path.extension()
                    && rest.is_some_and(number)
            })
    }

    pub fn load(self, hold: &mut Hold) -> io::Result<Goods> {
        let mut own = vec![];
        if self.whole {
            let take = |path: &Path| {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                let near = path.parent() == Some(&*self.root);
                let lock = near && matches!(&*name, "bun.lock" | "bunfig.toml");
                let other = name == USUAL || near && name.ends_with(".json") && another(path);
                !apart(&name) && !lock && !other && !self.is_made(path) && !types::made(path)
            };
            walk(&self.root, "", &take, &mut |to, path| {
                if File::open(&path).is_ok_and(|file| Show::read(&file).is_ok()) {
                    return Ok(());
                }
                let to = to.trim_start_matches('/').to_owned();
                let size = hold.file(hold.own(&to), path.clone())?;
                let ending = path.extension().unwrap_or_default();
                let code = SCRIPTS.iter().any(|script| ending == *script)
                    || matches!(&*to, "package.json" | "tsconfig.json");
                if !code {
                    own.push(Own { name: to, size });
                }
                Ok(())
            })?;
        }
        for (to, path) in self.carried {
            let name = projects::home::within(&self.root, &path)?;
            let size = hold.file(hold.own(&to), path)?;
            own.push(Own { name, size });
        }
        hold.text(hold.own("nodes/.keep"), "")?;
        Ok(Goods {
            own,
            kept: vec![],
            lacking: self.lacking,
            watched: self.watched,
            later: vec![],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gemma::{FileSlot, Graph};
    use serde_json::json;

    #[test]
    fn a_show_takes_what_the_project_uses_and_leaves_what_it_made() {
        let folder = tempfile::tempdir_in("target").unwrap();
        let top = folder.path().real().unwrap();
        for file in [
            "own/nodes/a.js",
            "own/in.png",
            "own/take.png",
            "own/take 2.png",
            "own/takes.png",
            "own/.secret",
            "own/bun.lock",
            "one/a.png",
            "one/private.txt",
            "two/a.png",
            "scan/a.obj",
            "scan/mats/a.mtl",
            "scan/skins/b c.png",
            "slides/deep/a.png",
            "why%.txt",
            "why%3F.txt",
        ] {
            let path = top.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "").unwrap();
        }
        fs::write(top.join("scan/a.obj"), "mtllib\tmats/a.mtl\n").unwrap();
        fs::write(
            top.join("scan/mats/a.mtl"),
            "newmtl green\nmap_Kd -s 1 1 skins/b c.png\nnorm ../one/private.txt\nmap_Bump skins/../a.obj\n",
        )
        .unwrap();
        let config = "{ \"extends\": \"./.gemma/jsconfig.json\" }";
        fs::write(top.join("own/jsconfig.json"), config).unwrap();
        let mut shown = File::create(top.join("own/show")).unwrap();
        let starter = top.join("own/nodes/a.js");
        gemma_start::pack(
            &starter,
            ["show"; 2],
            1,
            &[],
            Default::default(),
            &mut shown,
            |_| true,
        )
        .unwrap();
        let far = |path: &str| top.join(path).to_str().unwrap().to_owned();
        let nodes = [
            ("own", json!(far("own/in.png")), Some(FileRole::File)),
            ("one", json!(far("one/a.png")), Some(FileRole::File)),
            ("two", json!([far("two/a.png")]), Some(FileRole::File)),
            ("caption", json!(far("one/private.txt")), None),
            ("scan", json!(far("scan/a.obj")), Some(FileRole::Model)),
            ("slides", json!(far("slides/")), Some(FileRole::Folder)),
            ("why", json!(far("why%25.txt")), Some(FileRole::File)),
            ("percent", json!(far("why%253F.txt")), Some(FileRole::File)),
            (
                "target",
                json!(gemma::address::file(&far("report?append"), false)),
                Some(FileRole::Target),
            ),
            ("gone", json!(far("gone.png")), Some(FileRole::File)),
            ("web", json!("https://a.b/c.png"), Some(FileRole::File)),
            ("save", json!("take.png"), Some(FileRole::Target)),
        ];
        let list = nodes.iter().map(|(id, file, _)| {
            (
                id.to_string(),
                json!({"kind": id, "settings": {"file": file}}),
            )
        });
        let graph = json!({"nodes": list.collect::<serde_json::Map<_, _>>()});
        let mut graph: Graph = serde_json::from_value(graph).unwrap();
        let project = Project {
            root: top.join("own"),
            ..Project::default()
        };
        let mut files = Files::new(&top.join("own/workspace.json"), &project);
        for (node, (id, _, kind)) in nodes.into_iter().enumerate() {
            if let Some(kind) = kind {
                let (key, title) = ("file".into(), id.into());
                files
                    .look(
                        &mut graph.nodes[node].config,
                        &Pick {
                            node: id.to_owned(),
                            title,
                            slot: FileSlot {
                                key,
                                at: if id == "two" {
                                    "/0".into()
                                } else {
                                    String::new()
                                },
                                role: kind,
                                fed: false,
                                endings: vec![],
                            },
                        },
                    )
                    .unwrap();
            }
        }
        let names: Vec<_> = graph
            .nodes
            .iter()
            .map(|node| node.config["file"].clone())
            .collect();
        let expected = json!([
            "in.png",
            "files/a.png",
            ["files/2/a.png"],
            far("one/private.txt"),
            "files/a.obj",
            "files/slides/",
            "files/why%25.txt",
            "files/why%253F.txt",
            "report%3Fappend",
            "gone.png",
            "https://a.b/c.png",
            "take.png",
        ]);
        assert_eq!(json!(names), expected);
        let mut hold = Hold::default();
        let goods = files.load(&mut hold).unwrap();
        let deep = top.join("slides/deep");
        fs::write(deep.join("new.css"), "").unwrap();
        assert_ne!(goods.watched[&deep], Stamp::read(&deep).unwrap());
        let lacking: Vec<_> = goods
            .lacking
            .iter()
            .map(|gone| (&*gone.file, &*gone.node))
            .collect();
        assert_eq!(lacking, [(&*far("gone.png"), "gone")]);
        let packed: Vec<_> = hold
            .pieces
            .keys()
            .map(|to| to.trim_start_matches('/'))
            .collect();
        let expected = [
            "files/2/a.png",
            "files/a.obj",
            "files/a.png",
            "files/mats/a.mtl",
            "files/skins/b c.png",
            "files/slides/deep/a.png",
            "files/why%.txt",
            "files/why%3F.txt",
            "in.png",
            "nodes/.keep",
            "nodes/a.js",
            "takes.png",
        ];
        assert_eq!(packed, expected);
    }
}
