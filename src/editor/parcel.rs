mod files;
mod lent;
pub(super) use lent::Portion;
mod parts;

use super::{
    catalog::Library,
    disk::{blank, plain},
    projects::title,
    sources::{Sources, shipped, split},
    stash::nodes,
    workspace::Workspace,
};
use crate::keeping::{Taken, around, put};
use files::Files;
use gemma::{Graph, LiveGraph, Load, Project};
use gemma_shared::Real as _;
use gemma_start::{CACHE, Cargo, Contents, LIBRARY, PROJECT, Piece, pack};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    path::{Component, Path, PathBuf},
    time::SystemTime,
};

pub const NOTHING: &str =
    "Needs a Screen, Speaker, Virtual Webcam or Web Server, or a picture for a web page.";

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
    pub path: PathBuf,
    pub owner: String,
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
    pieces: Vec<Piece>,
}

pub struct Goods {
    pub watched: BTreeMap<PathBuf, gemma_shared::Stamp>,
    pub own: Vec<Own>,
    pub kept: Vec<Kept>,
    pub lacking: Vec<Lacking>,
    pub later: Vec<(String, Option<u64>)>,
}

pub const UNSEEN: &str = "No sound, screen, camera or web server output seen yet";

pub enum Presentation {
    Ready,
    Unseen,
    None,
}

impl Presentation {
    pub fn check(self, command: &str) -> Result<(), &'static str> {
        match self {
            Self::Ready => (),
            Self::Unseen => eprintln!("gemma {command}: {UNSEEN}."),
            Self::None => return Err(NOTHING),
        }
        Ok(())
    }
}

pub fn presentation(project: &Project, graph: &Graph, presents: bool) -> Presentation {
    if presents
        || graph.nodes.iter().any(|node| {
            matches!(
                node.kind.as_str(),
                "@gemma/sound#speaker" | "@gemma/devices#web-server"
            )
        })
    {
        return Presentation::Ready;
    }
    visuals(project, graph.nodes.iter().map(|node| node.kind.as_str()))
}

fn visuals<'a>(project: &Project, kinds: impl Iterator<Item = &'a str>) -> Presentation {
    let mut show = Presentation::None;
    for kind in kinds {
        if kind == crate::page::SCREEN {
            return Presentation::Ready;
        }
        if !shipped(project, kind) {
            show = Presentation::Unseen;
        }
    }
    show
}

pub type Stored = (gemma::Inventory, Vec<Load>);

pub fn stored(live: &mut LiveGraph) -> Result<Stored, String> {
    let kept = live.inventory().map_err(|error| error.to_string())?;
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
    fn include(&mut self, (name, file, whole): gemma::Kept) -> io::Result<()> {
        let cache = dirs::cache_dir().map(|dir| dir.join("gemma"));
        let inner = cache.as_ref().and_then(|base| file.strip_prefix(base).ok());
        let normal = |c| matches!(c, Component::Normal(_));
        let valid = file
            .metadata()
            .is_ok_and(|m| m.is_dir() || m.is_file() && m.len() == whole);
        let Some(inner) =
            inner.filter(|p| valid && p.file_name().is_some() && p.components().all(normal))
        else {
            self.later.push((name, Some(whole)));
            return Ok(());
        };
        let inner = files::words(inner);
        let to = format!("{CACHE}/{inner}");
        let mut hold = Hold::default();
        if file.is_dir() {
            files::walk(&file, &to, &|_| true, &mut |to, path| {
                hold.file(to, path).map(drop)
            })?;
        } else {
            hold.file(to, file)?;
        }
        let pieces: Vec<_> = hold.pieces.into_values().collect();
        let size = pieces.iter().map(|piece| piece.guess).sum();
        self.kept.push(Kept {
            name,
            size,
            inner,
            pieces,
        });
        Ok(())
    }

    fn sort(&mut self) {
        self.own
            .sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.name.cmp(&b.name)));
        self.kept
            .sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.name.cmp(&b.name)));
        self.later.sort();
    }
}

#[derive(Clone, Default, PartialEq)]
pub struct Packing {
    pub left: BTreeSet<String>,
    pub watch: bool,
}

pub struct Parcel {
    pub name: String,
    pub goods: Goods,
    pub warning: Option<&'static str>,
    size: u64,
    place: String,
    pieces: Vec<Piece>,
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

impl Parcel {
    pub(super) fn plan(
        file: &Path,
        sources: &Sources,
        library: &Library,
        workspace: Workspace,
        stored: Stored,
    ) -> Result<Self, String> {
        Self::pack(file, sources, library, workspace, stored, None)
    }

    pub(super) fn pack(
        file: &Path,
        sources: &Sources,
        library: &Library,
        mut workspace: Workspace,
        (mut inventory, loads): Stored,
        portion: Option<&Portion>,
    ) -> Result<Self, String> {
        let name = title(file);
        let mut hold = Hold {
            project: format!("{PROJECT}/{name}"),
            ..Hold::default()
        };
        let mut files = Files::new(file, &sources.project);
        let fault = |error: io::Error| plain(error).to_string();
        if let Some(portion) = portion {
            files.whole = false;
            portion.keep(&mut workspace, &mut hold).map_err(fault)?;
        }
        files.whole &= !inventory.serves;
        workspace.graph.update_project(|node| {
            if node.kind == "@gemma/devices#web-server" {
                let serve = node.args.get("serve").or_else(|| node.config.get("serve"));
                let folder = serve.and_then(|value| value.as_str()) == Some("Folder");
                for map in [node.args, node.config] {
                    map.shift_remove(if folder { "page" } else { "folder" });
                }
            }
        });
        workspace
            .each_file(|config, pick| files.look(config, pick))
            .map_err(fault)?;
        let whole = files.whole;
        let mut reads = BTreeMap::new();
        for (id, path, key) in inventory.read.drain(..) {
            if let Some(to) = files.read(path, id).map_err(fault)? {
                reads.insert(key, to);
            }
        }
        if !reads.is_empty() {
            hold.text(
                "reads".into(),
                serde_json::to_string(&reads).map_err(|e| e.to_string())?,
            )
            .map_err(fault)?;
        }
        let mut goods = files.load(&mut hold).map_err(fault)?;
        if portion.is_some() && !goods.lacking.is_empty() {
            let routes = workspace.graph.routes().map_err(|e| e.to_string())?;
            for missing in &mut goods.lacking {
                missing.owner = routes.owner(&missing.owner).to_owned();
            }
        }
        workspace.project = None;
        workspace.brought.clear();
        let mut kinds: BTreeSet<_> = workspace
            .graph
            .project()
            .filter_map(|entry| {
                let kind = entry.kind?;
                if let Some(part) = portion {
                    return part.nodes.contains(entry.id).then_some(kind);
                }
                (entry.parked.is_none() || sources.nodes.contains_key(kind)).then_some(kind)
            })
            .collect();
        if portion.is_some() {
            kinds.retain(|kind| sources.nodes.contains_key(*kind));
            for entry in library.values() {
                if entry.rejected.as_ref().is_some_and(|bad| bad.placeholder) {
                    kinds.remove(entry.stem.as_str());
                }
            }
        }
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
        if portion.is_some() {
            parts::lend(&mut hold, sources, &kinds).map_err(fault)?;
        } else {
            if !whole {
                parts::own(&mut hold, sources, &kinds).map_err(fault)?;
            }
            parts::load(&mut hold, sources, library, &kinds, whole, &inventory).map_err(fault)?;
        }
        for part in inventory.kept {
            goods.include(part).map_err(fault)?;
        }
        let loads = loads.into_iter().map(|load| (load.label, load.size));
        goods.later.extend(loads);
        goods.sort();
        let text = workspace.checked().map_err(fault)?;
        hold.text(hold.own("workspace.json"), text).map_err(fault)?;
        let pieces: Vec<_> = hold.pieces.into_values().collect();
        Ok(Self {
            place: place(&name, file),
            name,
            goods,
            warning: crate::page::program_warning(&workspace.graph),
            size: pieces.iter().map(|piece| piece.guess).sum(),
            pieces,
        })
    }

    pub fn pieces(self) -> impl Iterator<Item = Piece> {
        self.pieces
            .into_iter()
            .chain(self.goods.kept.into_iter().flat_map(|kept| kept.pieces))
    }

    pub fn weight(&self, left: &BTreeSet<String>) -> u64 {
        let kept = self.goods.kept.iter().filter(|k| !left.contains(&k.inner));
        self.size + kept.map(|k| k.size).sum::<u64>()
    }

    pub fn rest(&self) -> u64 {
        let own: u64 = self.goods.own.iter().map(|own| own.size).sum();
        self.size.saturating_sub(own)
    }

    pub fn write(
        &self,
        to: &Path,
        taken: &Taken,
        packing: &Packing,
        tell: impl Fn(f32) -> bool,
    ) -> io::Result<(u64, Option<String>)> {
        let mut fresh = blank(around(to))?;
        let made = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
        let made = made.map_or(0, |time| time.as_millis() as u64);
        let starter = gemma::program("gemma-start");
        let names = [&*self.name, &*self.place];
        let mut pieces = self.pieces.clone();
        let mut cached = Vec::new();
        for kept in &self.goods.kept {
            if !packing.left.contains(&kept.inner) {
                pieces.extend_from_slice(&kept.pieces);
                cached.push(kept.inner.clone());
            }
        }
        pack(
            &starter,
            names,
            made,
            &pieces,
            Contents {
                watch: packing.watch,
                cached,
            },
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
            (
                "own/tsconfig.json",
                r#"{ "extends": "./.gemma/tsconfig.json" }"#,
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
