mod files;
mod parts;

use super::{
    disk::{blank, plain},
    projects::title,
    sources::{Sources, split},
    stash::nodes,
    workspace::{Pick, Workspace},
};
use files::Files;
use gemma_start::{Cargo, LIBRARY, PROJECT, Piece, pack};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    os::unix::ffi::OsStrExt as _,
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
        use std::os::unix::fs::PermissionsExt as _;
        let data = from.metadata()?;
        let runs = data.permissions().mode() & 0o100 != 0;
        self.add(to, Cargo::File(from), runs)
    }

    fn link(&mut self, to: String, target: String) -> io::Result<u64> {
        self.add(to, Cargo::Link(target), false)
    }

    fn add(&mut self, to: String, cargo: Cargo, runs: bool) -> io::Result<u64> {
        let piece = Piece::new(to.clone(), cargo, runs)?;
        let size = piece.size;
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

pub struct Goods {
    pub own: Vec<Own>,
    pub lacking: Vec<Lacking>,
}

pub struct Parcel {
    pub name: String,
    pub goods: Goods,
    pub size: u64,
    place: String,
    pieces: Vec<Piece>,
}

fn place(name: &str, file: &Path) -> String {
    let file = file.canonicalize().unwrap_or(file.into());
    let hash = Sha256::digest(file.as_os_str().as_bytes());
    let signs = name.chars().filter(|c| !c.is_control());
    let plain: String = signs.map(|c| if c == '/' { '-' } else { c }).collect();
    let short: String = plain.trim_start_matches('.').chars().take(60).collect();
    let mark: String = hash[..4].iter().map(|byte| format!("{byte:02x}")).collect();
    format!("{short}-{mark}")
}

impl Parcel {
    pub fn plan(
        file: &Path,
        sources: &Sources,
        mut workspace: Workspace,
        picks: &[Pick],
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
        let goods = files.load(&mut hold).map_err(fault)?;
        workspace.project = None;
        workspace.brought.clear();
        let kinds = workspace.graph.nodes.iter().map(|node| &*node.kind);
        let kinds: BTreeSet<_> = kinds.collect();
        for kind in &kinds {
            if split(kind).0 == nodes::SHELF {
                let path = sources.path(kind);
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                let to = format!("{LIBRARY}/{}/{name}", super::stash::NODES);
                hold.file(to, path.clone()).map_err(fault)?;
            }
        }
        parts::load(&mut hold, sources, &kinds).map_err(fault)?;
        let text = workspace.text()?;
        hold.text(hold.own("workspace.json"), text).map_err(fault)?;
        let pieces: Vec<_> = hold.pieces.into_values().collect();
        let size = pieces.iter().map(Piece::guess).sum::<io::Result<u64>>();
        Ok(Self {
            place: place(&name, file),
            name,
            goods,
            size: size.map_err(fault)?,
            pieces,
        })
    }

    pub fn write(&self, to: &Path, tell: impl Fn(f32) -> bool) -> io::Result<u64> {
        let folder = to.parent().unwrap_or(to);
        let folder = if folder.as_os_str().is_empty() {
            Path::new(".")
        } else {
            folder
        };
        let mut fresh = blank(folder)?;
        let made = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
        let made = made.map_or(0, |time| time.as_millis() as u64);
        let starter = gemma::program("gemma-start");
        let names = [&*self.name, &*self.place];
        pack(
            &starter,
            names,
            made,
            &self.pieces,
            fresh.as_file_mut(),
            tell,
        )
        .map_err(plain)?;
        let size = fresh.as_file().metadata()?.len();
        fresh.persist(to).map_err(|failure| plain(failure.error))?;
        Ok(size)
    }
}
