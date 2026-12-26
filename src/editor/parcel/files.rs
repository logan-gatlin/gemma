use super::{Goods, Hold, Lacking, Own};
use crate::editor::{
    projects::{self, USUAL, another, apart, home},
    sources::Paths,
    workspace::{Pick, Picked},
};
use gemma::{Node, Project, project::SCRIPTS};
use gemma_shared::Real as _;
use gemma_start::Show;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io,
    path::{
        Component::{self, ParentDir},
        Path, PathBuf,
    },
};
use url::Url;

const PLACE: &str = "files";

pub struct Files {
    root: PathBuf,
    pub whole: bool,
    needed: BTreeSet<PathBuf>,
    made: Vec<PathBuf>,
    folders: BTreeMap<PathBuf, String>,
    carried: BTreeMap<String, PathBuf>,
    lacking: Vec<Lacking>,
}

fn told(text: &str) -> PathBuf {
    let url = Url::parse(text).ok().filter(|url| url.scheme() == "file");
    let path = url.and_then(|url| url.to_file_path().ok());
    path.unwrap_or_else(|| text.into())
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

fn each_text(value: &mut Value, change: &mut dyn FnMut(&str) -> Option<String>) {
    match value {
        Value::String(text) => {
            if let Some(new) = change(text) {
                *text = new;
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|item| each_text(item, change)),
        Value::Object(fields) => fields.values_mut().for_each(|item| each_text(item, change)),
        _ => {}
    }
}

fn companions(file: &Path) -> Vec<PathBuf> {
    let mut found = vec![file.to_owned()];
    let mut at = 0;
    while let Some(file) = found.get(at) {
        for near in mentioned(file) {
            if !found.contains(&near) {
                found.push(near);
            }
        }
        at += 1;
    }
    found.split_off(1)
}

fn mentioned(file: &Path) -> Vec<PathBuf> {
    let ending = file.extension().unwrap_or_default().to_string_lossy();
    let marks: &[&str] = match &*ending.to_ascii_lowercase() {
        "gltf" => &["\"uri\""],
        "obj" => &["mtllib "],
        "mtl" => &["map_", "bump ", "disp ", "decal ", "refl ", "norm "],
        _ => return vec![],
    };
    let text = fs::read(file).unwrap_or_default();
    let text = String::from_utf8_lossy(&text);
    let folder = file.parent().unwrap_or(file);
    let mut found = vec![];
    for mark in marks {
        for rest in text.split(mark).skip(1) {
            let names: Vec<_> = if ending.eq_ignore_ascii_case("gltf") {
                rest.split('"').nth(1).into_iter().collect()
            } else {
                let line = rest.lines().next().unwrap_or_default().trim();
                let ends = line.char_indices().filter(|(_, sign)| *sign == ' ');
                let last = ends.map(|(at, _)| line[at..].trim_start());
                [line].into_iter().chain(last).collect()
            };
            let near = Url::from_file_path(file).ok();
            let paths = names.into_iter().flat_map(|name| {
                let read = near.as_ref().and_then(|near| near.join(name).ok());
                let read = read.and_then(|url| url.to_file_path().ok());
                [Some(folder.join(name)), read]
            });
            let straight = |path: &PathBuf| !path.components().any(|part| part == ParentDir);
            let mut paths = paths.flatten().filter(straight);
            found.extend(paths.find(|path| path.is_file() && path.starts_with(folder)));
        }
    }
    found
}

pub fn walk(
    from: &Path,
    to: &str,
    take: &dyn Fn(&Path) -> bool,
    put: &mut dyn FnMut(String, PathBuf) -> io::Result<()>,
) -> io::Result<()> {
    let around = from.real()?;
    for entry in fs::read_dir(from)? {
        let path = entry?.path();
        if !take(&path) {
            continue;
        }
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let to = format!("{to}/{name}");
        let Ok(data) = path.metadata() else { continue };
        if data.is_file() {
            put(to, path)?;
        } else if data.is_dir() && !path.real().is_ok_and(|real| around.starts_with(real)) {
            walk(&path, &to, take, put)?;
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
            carried: BTreeMap::new(),
            lacking: vec![],
        }
    }

    fn find(&self, text: &str) -> (PathBuf, bool) {
        let plain = text.replace("%3F", "?").replace("%3f", "?");
        let tries = [(text, false), (text.trim(), false), (&*plain, true)];
        let mut tries = tries.into_iter().map(|(text, marked)| (told(text), marked));
        let found = tries.find(|(path, _)| self.root.join(path).exists());
        found.unwrap_or_else(|| (told(text.trim()), false))
    }

    fn carry(&mut self, text: &str, real: &Path, marked: bool) -> String {
        let mut to = self.bring(real);
        if marked {
            to = to.replace('?', "%3F");
        }
        if text.ends_with('/') && !to.ends_with('/') {
            to.push('/');
        }
        to
    }

    pub fn look(&mut self, nodes: &mut [Node], pick: &Pick) {
        let node = &mut nodes[pick.node];
        let Some(Value::String(text)) = node.config.get_mut(&pick.key) else {
            return;
        };
        if text.trim().is_empty() || text.contains("://") && !text.starts_with("file:") {
            return;
        }
        let (path, marked) = self.find(text);
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if let Picked::Target = pick.kind {
            let place = self.root.join(&path);
            let inner = place.strip_prefix(&self.root).ok().map(words);
            *text = inner.unwrap_or_else(|| name.into_owned());
            self.made.push(place);
        } else if let Ok(real) = self.root.join(&path).real() {
            *text = self.carry(text, &real, marked);
        } else {
            *text = name.into_owned();
            if !pick.fed {
                self.lacking.push(Lacking {
                    file: path.display().to_string(),
                    node: pick.title.clone(),
                });
            }
        }
    }

    pub fn settle(&mut self, nodes: &mut [Node]) {
        for node in nodes {
            let settings = node.config.clone();
            for (key, value) in settings.iter() {
                let mut new = value.clone();
                each_text(&mut new, &mut |text| {
                    let (path, marked) = self.find(text);
                    let named = path.is_absolute() || !self.whole && path.extension().is_some();
                    let real = named.then(|| self.root.join(&path).real().ok())??;
                    let known = self.carried.contains_key(&*words(&path));
                    (real.is_file() && !known).then(|| self.carry(text, &real, marked))
                });
                if new != *value {
                    node.config.insert(key.clone(), new);
                }
            }
        }
    }

    fn bring(&mut self, real: &Path) -> String {
        if let Ok(inner) = real.strip_prefix(&self.root)
            && self.whole
            && shown(inner)
        {
            self.needed.insert(real.into());
            return words(inner);
        }
        let folder = if real.is_dir() {
            real
        } else {
            real.parent().unwrap_or(real)
        };
        let mut found = vec![];
        if real.is_dir() {
            let take = |path: &Path| shown(Path::new(path.file_name().unwrap_or_default()));
            let _ = walk(real, "", &take, &mut |_, path| {
                found.push(path);
                Ok(())
            });
        } else {
            found.push(real.into());
            found.extend(companions(real));
        }
        let inner = |path: &Path| words(path.strip_prefix(folder).unwrap_or(path));
        let to = match self.folders.get(folder) {
            Some(to) => to.clone(),
            None => self.fresh(folder, real.is_dir(), &found),
        };
        for path in found {
            self.carried.insert(format!("{to}/{}", inner(&path)), path);
        }
        if real.is_dir() {
            to
        } else {
            format!("{to}/{}", inner(real))
        }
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
                !apart(&name) && !lock && !other && !self.is_made(path)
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
            later: vec![],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gemma::Graph;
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
            "two/a.png",
            "scan/a.obj",
            "scan/a.mtl",
            "scan/skins/b c.png",
            "slides/deep/a.png",
            "why?.txt",
        ] {
            let path = top.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "").unwrap();
        }
        fs::write(top.join("scan/a.obj"), "mtllib a.mtl\n").unwrap();
        fs::write(
            top.join("scan/a.mtl"),
            "map_Kd -s 1 1 skins/b c.png\nmap_Ka a.mtl\nmap_Bump skins/../a.obj\n",
        )
        .unwrap();
        let mut shown = File::create(top.join("own/show")).unwrap();
        let starter = top.join("own/nodes/a.js");
        gemma_start::pack(&starter, ["show"; 2], 1, &[], &[], &mut shown, |_| true).unwrap();
        let far = |path: &str| top.join(path).to_str().unwrap().to_owned();
        let nodes = [
            ("own", json!(far("own/in.png")), Some(Picked::File)),
            ("one", json!(far("one/a.png")), Some(Picked::File)),
            ("two", json!([far("two/a.png")]), None),
            ("scan", json!(far("scan/a.obj")), Some(Picked::File)),
            ("slides", json!(far("slides/")), Some(Picked::Folder)),
            ("why", json!(far("why%3F.txt")), Some(Picked::File)),
            ("gone", json!(far("gone.png")), Some(Picked::File)),
            ("web", json!("https://a.b/c.png"), Some(Picked::File)),
            ("save", json!("take.png"), Some(Picked::Target)),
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
                files.look(
                    &mut graph.nodes,
                    &Pick {
                        node,
                        key,
                        title,
                        kind,
                        fed: false,
                    },
                );
            }
        }
        files.settle(&mut graph.nodes);
        let names: Vec<_> = graph
            .nodes
            .iter()
            .map(|node| node.config["file"].clone())
            .collect();
        let expected = json!([
            "in.png",
            "files/a.png",
            ["files/2/a.png"],
            "files/a.obj",
            "files/slides/",
            "files/why%3F.txt",
            "gone.png",
            "https://a.b/c.png",
            "take.png",
        ]);
        assert_eq!(json!(names), expected);
        let mut hold = Hold::default();
        let goods = files.load(&mut hold).unwrap();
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
            "files/a.mtl",
            "files/a.obj",
            "files/a.png",
            "files/skins/b c.png",
            "files/slides/deep/a.png",
            "files/why?.txt",
            "in.png",
            "nodes/.keep",
            "nodes/a.js",
            "takes.png",
        ];
        assert_eq!(packed, expected);
    }
}
