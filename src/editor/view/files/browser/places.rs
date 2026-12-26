use super::{Errand, Start, names, takes::free};
use crate::editor::{
    disk::{PATIENCE, each},
    projects::{self, home},
};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub name: String,
    pub path: PathBuf,
}

impl Place {
    fn named(name: &str, path: PathBuf) -> Self {
        Self {
            name: name.into(),
            path,
        }
    }
    fn new(path: PathBuf) -> Self {
        let name = path.file_name().unwrap_or(path.as_os_str());
        let name = name.to_string_lossy().into_owned();
        Self { name, path }
    }
}

impl Start {
    pub(in crate::editor::view::files) fn find(
        errand: Errand,
        root: &Path,
        current: &str,
        known: Vec<PathBuf>,
    ) -> Self {
        let home = dirs::home_dir().unwrap_or("/".into());
        let root = if errand == Errand::Package {
            &home
        } else {
            root
        };
        let projects = home::folder();
        let path = match errand {
            Errand::Save => home::suggest(root).unwrap_or_else(|| root.to_owned()),
            _ => root.join(current),
        };
        let field = matches!(errand, Errand::File | Errand::Package);
        let basename = field && !current.is_empty() && path.parent() == Some(root);
        let near = match errand {
            Errand::Open => projects::around(root, projects.as_deref()),
            Errand::Save => path.parent(),
            _ if current.is_empty() => None,
            Errand::Folder => Some(path.as_path()),
            _ if basename => Some(path.as_path()),
            _ if field || errand == Errand::Target => path.parent(),
            _ => None,
        };
        let extra = match errand {
            Errand::Page => home::beside("Web pages"),
            Errand::Show => dirs::desktop_dir(),
            _ => None,
        };
        let fallback = if field || matches!(errand, Errand::Target | Errand::Folder) {
            root
        } else {
            &home
        };
        let mut usual = vec![Place::named("Home", home.clone())];
        usual.extend(projects.map(|p| Place::named("Projects", p)));
        let system = [
            dirs::document_dir(),
            dirs::picture_dir(),
            dirs::audio_dir(),
            dirs::video_dir(),
            dirs::download_dir(),
        ];
        let dirs = system.into_iter().flatten().filter(|p| p != &home);
        usual.extend(dirs.map(Place::new));
        let known = known.iter().map(PathBuf::as_path);
        let mut candidates = near
            .into_iter()
            .chain(known.clone())
            .chain(extra.as_deref());
        let mut seen = HashSet::new();
        let all = candidates
            .clone()
            .chain(usual.iter().map(|p| p.path.as_path()));
        let paths: Vec<_> = all
            .filter(|p| seen.insert(*p))
            .map(Path::to_owned)
            .collect();
        let specific = basename.then(|| path.clone());
        let check = move |p: &Path| {
            let ok = if Some(p) == specific.as_deref() {
                p.is_file()
            } else {
                p.is_dir()
            };
            ok.then(|| p.to_owned())
        };
        let checked = each(paths, PATIENCE, check, || true);
        let valid: HashSet<_> = checked.into_iter().flatten().flatten().collect();
        let picked = candidates.find(|p| valid.contains(*p)).unwrap_or(fallback);
        let folder = if basename && picked == path {
            root
        } else {
            picked
        };
        usual.retain(|p| valid.contains(&p.path));
        let fresh = |p: &&Path| valid.contains(*p) && !usual.iter().any(|place| place.path == **p);
        let recent = known
            .filter(fresh)
            .map(|p| Place::new(p.to_owned()))
            .collect();
        if cfg!(unix) {
            usual.push(Place::named("Computer", "/".into()));
        }
        let name = match errand {
            Errand::Open | Errand::Folder => String::new(),
            Errand::Save => names::name(&path),
            Errand::Page => current.to_lowercase().replace([' ', '/'], "-"),
            Errand::Show => free(folder, &projects::title(root), ""),
            Errand::Picture | Errand::Film => free(folder, current, &errand.suffix()),
            _ => names::name(Path::new(current)),
        };
        Self {
            folder: folder.to_owned(),
            name,
            places: vec![usual, recent],
            ..Self::default()
        }
    }
}

pub fn twins(places: &[Vec<Place>], place: &Place) -> bool {
    let same = places.iter().flatten().filter(|own| own.name == place.name);
    same.count() > 1
}

pub fn around<'a>(places: &'a [Vec<Place>], folder: &Path) -> Option<&'a Place> {
    let around = places.iter().flatten();
    let around = around.filter(|place| folder.starts_with(&place.path));
    around.max_by_key(|place| place.path.components().count())
}

#[cfg(target_os = "linux")]
pub(super) fn drives() -> Vec<Place> {
    let table = std::fs::read_to_string("/proc/self/mounts").unwrap_or_default();
    mounted(&table)
}

#[cfg(target_os = "linux")]
fn mounted(table: &str) -> Vec<Place> {
    use std::os::unix::ffi::OsStringExt as _;
    let whole = |text: &str| {
        let mut parts = text.split('\\');
        let mut bytes = parts.next().unwrap_or_default().as_bytes().to_vec();
        for part in parts {
            let code = part.get(..3).and_then(|n| u8::from_str_radix(n, 8).ok());
            bytes.extend(code);
            bytes.extend_from_slice(&part.as_bytes()[if code.is_some() { 3 } else { 0 }..]);
        }
        PathBuf::from(std::ffi::OsString::from_vec(bytes))
    };
    let folders = table.lines().filter_map(|line| line.split(' ').nth(1));
    let drives = folders.map(whole).filter(|path| {
        let shelves = ["/run/media", "/media", "/mnt"];
        shelves.iter().any(|shelf| path.starts_with(shelf))
    });
    let mut drives: Vec<_> = drives.map(Place::new).collect();
    drives.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.path.cmp(&b.path)));
    drives.dedup();
    drives
}

#[cfg(target_os = "macos")]
pub(super) fn drives() -> Vec<Place> {
    let drives = std::fs::read_dir("/Volumes")
        .into_iter()
        .flatten()
        .flatten();
    drives.map(|drive| Place::new(drive.path())).collect()
}

#[cfg(windows)]
pub(super) fn drives() -> Vec<Place> {
    let drives = ('A'..='Z').map(|letter| PathBuf::from(format!("{letter}:\\")));
    drives
        .filter(|drive| drive.exists())
        .map(Place::new)
        .collect()
}

#[cfg(all(test, target_os = "linux"))]
#[test]
fn drives_are_what_is_mounted_for_people() {
    let table = "/dev/sda1 / ext4 rw 0 0\n\
        /dev/sdb1 /run/media/ada/My\\040Stick vfat rw 0 0\n\
        server:/films /mnt/films nfs4 rw 0 0\n\
        proc /proc proc rw 0 0\n\
        server:/films /mnt/films nfs4 rw 0 0\n";
    let found = mounted(table);
    let found: Vec<_> = found
        .iter()
        .map(|place| (&*place.name, &*place.path))
        .collect();
    let films = ("films", Path::new("/mnt/films"));
    let stick = ("My Stick", Path::new("/run/media/ada/My Stick"));
    assert_eq!(found, [stick, films]);
}
