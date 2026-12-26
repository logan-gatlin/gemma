mod files;
mod parts;

use super::{
    catalog::Library,
    disk::{blank, plain},
    panel::Panel,
    projects::title,
    sources::{Sources, split},
    stash::nodes,
    workspace::{Pick, Workspace, readable},
};
use crate::keeping::{Taken, around, put};
use files::Files;
use gemma::{Download, Graph, LiveGraph, Load, Metadata, Node};
use gemma_shared::Real as _;
use gemma_start::{CACHE, Cargo, LIBRARY, PROJECT, Piece, pack};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    path::{Path, PathBuf},
    time::SystemTime,
};

#[derive(Default)]
struct Hold {
    project: String,
    pieces: BTreeMap<String, Piece>,
}

impl Hold {
    fn own(&self, inner: &str) -> String {
        format!("{}/{inner}", self.project)
    }

    fn text(&mut self, to: String, text: impl Into<Vec<u8>>) -> io::Result<u64> {
        self.add(to, Cargo::Text(text.into()), false)
    }

    fn file(&mut self, to: String, from: PathBuf) -> io::Result<u64> {
        let runs = gemma_shared::system::runs(&from.metadata()?);
        self.add(to, Cargo::File(from), runs)
    }

    fn link(&mut self, to: String, target: String) -> io::Result<u64> {
        self.add(to, Cargo::Link(target), false)
    }

    fn add(&mut self, to: String, cargo: Cargo, runs: bool) -> io::Result<u64> {
        let piece = Piece::new(to.clone(), cargo, runs)?;
        let size = piece.guess;
        self.pieces.insert(to, piece);
        Ok(size)
    }
}

pub struct Lacking {
    pub file: String,
    pub node: String,
}

pub struct Own {
    pub name: String,
    pub size: u64,
}

pub struct Kept {
    pub name: String,
    pub size: u64,
    pub inner: String,
}

pub struct Goods {
    pub own: Vec<Own>,
    pub kept: Vec<Kept>,
    pub lacking: Vec<Lacking>,
    pub later: Vec<(String, Option<u64>)>,
}

pub const NOTHING: &str = "There is no panel, no Screen and no Virtual Webcam in this project.";

pub fn shows(panel: &Panel, graph: &Graph, library: &Library) -> bool {
    let sees = |node: &Node| {
        let kind = library.get(&node.kind);
        kind.is_some_and(|kind| kind.metadata.window.is_some() || kind.metadata.camera)
            || ["screen:", "camera:"].into_iter().any(|scheme| {
                names(node, scheme) || kind.is_some_and(|kind| quotes(&kind.source, scheme))
            })
    };
    panel.controls().next().is_some() || graph.nodes.iter().any(sees)
}

fn quotes(text: &str, scheme: &str) -> bool {
    let mut found = text.match_indices(scheme);
    found.any(|(at, _)| text[..at].ends_with(['"', '\'', '`']))
}

fn names(node: &Node, scheme: &str) -> bool {
    quotes(&serde_json::json!(node.config).to_string(), scheme)
}

pub type Stored = (Vec<gemma::Kept>, Vec<Load>);

pub fn stored(live: &mut LiveGraph) -> Result<Stored, String> {
    let kept = live.kept().map_err(|error| error.to_string())?;
    Ok((kept, live.asked().to_vec()))
}

pub fn amount(size: u64) -> String {
    let size = size as f64;
    match size {
        1e9.. => format!("{:.1} GB", size / 1e9),
        1e7.. => format!("{:.0} MB", size / 1e6),
        1e5.. => format!("{:.1} MB", size / 1e6),
        _ => format!("{:.0} KB", (size / 1e3).ceil()),
    }
}

impl Goods {
    fn sort(&mut self) {
        self.own
            .sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.name.cmp(&b.name)));
        self.kept
            .sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.name.cmp(&b.name)));
        self.later.sort();
    }
}

pub struct Parcel {
    pub name: String,
    pub goods: Goods,
    size: u64,
    place: String,
    pieces: Vec<Piece>,
    cached: Vec<String>,
}

fn place(name: &str, file: &Path) -> String {
    let file = file.real().unwrap_or(file.into());
    let hash = Sha256::digest(file.as_os_str().as_encoded_bytes());
    let signs = name.chars().filter(|c| !c.is_control());
    let plain: String = signs
        .map(|c| if "/\\:*?\"<>|".contains(c) { '-' } else { c })
        .collect();
    let short: String = plain.trim_start_matches('.').chars().take(60).collect();
    let mark: String = hash[..4].iter().map(|byte| format!("{byte:02x}")).collect();
    format!("{short}-{mark}")
}

#[derive(Default)]
struct Lent {
    seen: BTreeSet<PathBuf>,
    names: Vec<String>,
}

fn cached(path: &Path) -> Option<String> {
    let cache = dirs::cache_dir()?.join("gemma");
    path.strip_prefix(cache).ok()?.to_str().map(str::to_owned)
}

fn lend(hold: &mut Hold, node: &Metadata, lent: &mut Lent) -> io::Result<[u64; 2]> {
    let [mut size, mut later] = [0; 2];
    for Download { file, size: whole } in &node.downloads {
        if !lent.seen.insert(file.clone()) {
            continue;
        }
        let inner = cached(file).filter(|_| file.exists());
        let Some(inner) = inner else {
            later += whole;
            continue;
        };
        let to = format!("{CACHE}/{inner}");
        let mut put = |to, path| {
            size += hold.file(to, path)?;
            Ok(())
        };
        if file.is_dir() {
            files::walk(file, &to, &|_| true, &mut put)?;
        } else {
            put(to, file.clone())?;
        }
        lent.names.push(inner);
    }
    Ok([size, later])
}

impl Parcel {
    pub fn plan(
        file: &Path,
        sources: &Sources,
        library: &Library,
        mut workspace: Workspace,
        picks: &[Pick],
        (kept, loads): Stored,
    ) -> Result<Self, String> {
        let name = title(file);
        let mut hold = Hold {
            project: format!("{PROJECT}/{name}"),
            ..Hold::default()
        };
        let mut files = Files::new(file, &sources.project);
        for pick in picks {
            files.look(&mut workspace.graph.nodes, pick);
        }
        files.settle(&mut workspace.graph.nodes);
        let fault = |error: io::Error| plain(error).to_string();
        let whole = files.whole;
        let mut goods = files.load(&mut hold).map_err(fault)?;
        workspace.project = None;
        workspace.brought.clear();
        let kinds = workspace.graph.nodes.iter().map(|node| &*node.kind);
        let kinds: BTreeSet<_> = kinds.collect();
        if let Some(gone) = kinds
            .iter()
            .find(|kind| !sources.nodes.contains_key(**kind))
        {
            let (id, back) = (split(gone).1, sources.way_back(gone));
            return Err(format!(
                "The file of {id} is missing. {back} to export this project."
            ));
        }
        for kind in &kinds {
            if split(kind).0 == nodes::SHELF {
                let path = sources.path(kind);
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                let to = format!("{LIBRARY}/{}/{name}", super::stash::NODES);
                hold.file(to, path.clone()).map_err(fault)?;
            }
        }
        if !whole {
            parts::own(&mut hold, sources, &kinds).map_err(fault)?;
        }
        parts::load(&mut hold, sources, library, &workspace.graph, &kinds, whole).map_err(fault)?;
        let mut lent = Lent::default();
        for kind in kinds.iter().filter_map(|kind| library.get(*kind)) {
            let [size, later] = lend(&mut hold, &kind.metadata, &mut lent).map_err(fault)?;
            let name = kind.metadata.name.clone();
            if later > 0 {
                goods.later.push((name.clone(), Some(later)));
            }
            if size > 0 {
                goods.own.push(Own { name, size });
            }
        }
        for (name, file, _) in kept {
            let Some(inner) = cached(&file) else { continue };
            let size = hold.file(format!("{CACHE}/{inner}"), file).map_err(fault)?;
            lent.names.push(inner.clone());
            goods.kept.push(Kept { name, size, inner });
        }
        let loads = loads.into_iter().map(|load| (load.label, load.size));
        goods.later.extend(loads);
        goods.sort();
        let text = workspace.text();
        readable(Workspace::parse(text.as_bytes()).map(drop)).map_err(fault)?;
        hold.text(hold.own("workspace.json"), text).map_err(fault)?;
        let pieces: Vec<_> = hold.pieces.into_values().collect();
        Ok(Self {
            place: place(&name, file),
            name,
            goods,
            size: pieces.iter().map(|piece| piece.guess).sum(),
            pieces,
            cached: lent.names,
        })
    }

    pub fn weight(&self, left: &BTreeSet<String>) -> u64 {
        let kept = self.goods.kept.iter();
        let left = kept.filter(|kept| left.contains(&kept.inner));
        self.size.saturating_sub(left.map(|kept| kept.size).sum())
    }

    pub fn rest(&self) -> u64 {
        let own: u64 = self.goods.own.iter().map(|own| own.size).sum();
        let kept: u64 = self.goods.kept.iter().map(|kept| kept.size).sum();
        self.size.saturating_sub(own + kept)
    }

    pub fn write(
        &self,
        to: &Path,
        taken: &Taken,
        left: &BTreeSet<String>,
        tell: impl Fn(f32) -> bool,
    ) -> io::Result<(u64, Option<String>)> {
        let mut fresh = blank(around(to))?;
        let made = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
        let made = made.map_or(0, |time| time.as_millis() as u64);
        let starter = gemma::program("gemma-start");
        let names = [&*self.name, &*self.place];
        let goes = |inner: &str| !left.contains(inner);
        let pieces = self.pieces.iter().filter(|piece| {
            let inner = piece.to.strip_prefix(CACHE);
            inner.is_none_or(|inner| goes(inner.trim_start_matches('/')))
        });
        let pieces: Vec<_> = pieces.cloned().collect();
        let cached = self.cached.iter().filter(|inner| goes(inner));
        let cached: Vec<_> = cached.cloned().collect();
        pack(
            &starter,
            names,
            made,
            &pieces,
            &cached,
            fresh.as_file_mut(),
            tell,
        )
        .map_err(plain)?;
        let size = fresh.as_file().metadata()?.len();
        let made = put(fresh.into_temp_path(), to, taken);
        let (_, said) = made.map_err(|failure| plain(failure.error))?;
        Ok((size, said))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::sources::Paths;

    #[test]
    fn a_project_without_a_node_file_is_not_exported() {
        let folder = tempfile::tempdir_in("target").unwrap();
        let root = folder.path().real().unwrap();
        let file = root.join("workspace.json");
        std::fs::write(&file, r#"{"nodes":{"a":{"kind":"lamp"}}}"#).unwrap();
        let sources = Paths { root }.read().unwrap();
        let workspace = Workspace::read(&file).unwrap();
        let plan = Parcel::plan(
            &file,
            &sources,
            &Library::new(),
            workspace,
            &[],
            Default::default(),
        );
        let said = "The file of lamp is missing. Put nodes/lamp back to export this project.";
        assert_eq!(plan.err().as_deref(), Some(said));
    }

    #[test]
    fn a_project_saved_elsewhere_takes_its_own_nodes_and_packages_along() {
        let folder = tempfile::tempdir_in("target").unwrap();
        let top = folder.path().real().unwrap();
        for (path, text) in [
            (
                "own/package.json",
                r#"{"workspaces":["packages/*"],"dependencies":{"glow":"workspace:*","wave":"1"},
                "gemma":{"nodes":{"beam":"./code/beam.js","idle":"./code/idle.js"}}}"#,
            ),
            ("own/nodes/lamp.js", "import './parts/bulb.js';"),
            ("own/nodes/parts/bulb.js", ""),
            ("own/nodes/spare.js", ""),
            ("own/code/beam.js", "import 'wave';"),
            ("own/code/idle.js", ""),
            (
                "own/packages/glow/package.json",
                r#"{"name":"glow","gemma":{"nodes":{"halo":"./halo.js"}}}"#,
            ),
            ("own/packages/glow/halo.js", ""),
            ("own/node_modules/wave/package.json", r#"{"name":"wave"}"#),
            ("own/node_modules/wave/index.js", ""),
            (
                "desk/show.json",
                r#"{
                    "project":"../own",
                    "nodes":{"a":{"kind":"lamp"},"b":{"kind":"beam"},"c":{"kind":"glow#halo"}}
                }"#,
            ),
        ] {
            let path = top.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let file = top.join("desk/show.json");
        let workspace = Workspace::read(&file).unwrap();
        let sources = Paths::of(&file, workspace.project.as_deref()).read();
        let plan = Parcel::plan(
            &file,
            &sources.unwrap(),
            &Library::new(),
            workspace,
            &[],
            Default::default(),
        );
        let pieces = plan.ok().unwrap().pieces;
        let own = |piece: &Piece| Some(piece.to.strip_prefix("project/Show/")?.to_owned());
        let expected = [
            "code/beam.js",
            "node_modules/wave/index.js",
            "node_modules/wave/package.json",
            "nodes/.keep",
            "nodes/lamp.js",
            "nodes/parts/bulb.js",
            "package.json",
            "packages/glow/halo.js",
            "packages/glow/package.json",
            "workspace.json",
        ];
        assert_eq!(pieces.iter().filter_map(own).collect::<Vec<_>>(), expected);
    }
}
