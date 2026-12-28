use super::{Errand, Start, names};
use crate::editor::{
    disk::{PATIENCE, available},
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

pub struct Ground {
    pub file: PathBuf,
    pub project: PathBuf,
    pub known: Vec<PathBuf>,
}

fn usual(errand: Errand, kind: &str, home: &Path) -> Option<PathBuf> {
    let (own, name) = match (errand, kind) {
        (Errand::Page, _) => return home::beside("Web pages"),
        (Errand::Show, _) => (dirs::desktop_dir(), "Desktop"),
        (_, "Images") => (dirs::picture_dir(), "Pictures"),
        (_, "Films") => (dirs::video_dir(), "Videos"),
        (_, "Sounds") => (dirs::audio_dir(), "Music"),
        (_, "Texts") => (dirs::document_dir(), "Documents"),
        _ => return None,
    };
    Some(own.unwrap_or_else(|| home.join(name)))
}

impl Start {
    pub(in crate::editor::view::files) fn find(
        errand: Errand,
        kind: &str,
        current: &str,
        ground: &Ground,
    ) -> Self {
        let home = dirs::home_dir().unwrap_or("/".into());
        let root = match errand {
            Errand::Package => &home,
            Errand::Open | Errand::Compare | Errand::Save | Errand::Show => &ground.file,
            _ => &ground.project,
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
            Errand::Compare => projects::around(root, None),
            Errand::Save => path.parent(),
            _ if current.is_empty() => None,
            Errand::Folder => Some(path.as_path()),
            _ if basename => Some(path.as_path()),
            _ if field || errand == Errand::Target => path.parent(),
            _ => None,
        };
        let usual = usual(errand, kind, &home).filter(|p| p != &home);
        let downloads = dirs::download_dir().unwrap_or_else(|| home.join("Downloads"));
        let begin = match errand {
            Errand::Picture | Errand::Film | Errand::Target => Some(&ground.project),
            _ => usual.as_ref(),
        };
        let gets = (errand == Errand::File).then_some(&downloads);
        let known: Vec<_> = ground
            .known
            .iter()
            .map(|p| ground.project.join(p))
            .collect();
        let known = known.iter().map(PathBuf::as_path);
        let mut candidates = near
            .into_iter()
            .chain(known.clone())
            .chain(begin.into_iter().chain(gets).map(PathBuf::as_path));
        let own = match errand {
            Errand::Open | Errand::Compare | Errand::Save => {
                projects.map(|p| Place::named("Projects", p))
            }
            _ => Some(Place::named("Project", ground.project.clone())),
        };
        let mut shelf: Vec<_> = own.into_iter().collect();
        shelf.push(Place::named("Home", home.clone()));
        let others = [
            dirs::picture_dir().unwrap_or_else(|| home.join("Pictures")),
            dirs::video_dir().unwrap_or_else(|| home.join("Videos")),
            dirs::audio_dir().unwrap_or_else(|| home.join("Music")),
            downloads.clone(),
            dirs::document_dir().unwrap_or_else(|| home.join("Documents")),
        ];
        shelf.extend(others.into_iter().map(Place::new));
        shelf.extend(usual.iter().cloned().map(Place::new));
        let mut seen = HashSet::new();
        let all = candidates
            .clone()
            .chain(shelf.iter().map(|p| p.path.as_path()));
        let paths: Vec<_> = all
            .filter(|p| seen.insert(*p))
            .map(Path::to_owned)
            .collect();
        let specific = basename.then(|| path.clone());
        let check = move |p: &Path| {
            if Some(p) == specific.as_deref() {
                p.is_file()
            } else {
                p.is_dir()
            }
        };
        let patience = if near.is_some() {
            PATIENCE
        } else {
            PATIENCE / 5
        };
        let mut valid = available(paths, patience, check);
        let picked = candidates.find(|p| valid.contains(*p)).unwrap_or(&home);
        let folder = if basename && picked == path {
            root
        } else {
            picked
        };
        shelf.retain(|p| valid.remove(&p.path));
        let recent = known
            .filter(|p| valid.remove(*p))
            .map(|p| Place::new(p.to_owned()))
            .collect();
        let name = match errand {
            Errand::Open | Errand::Compare | Errand::Folder => String::new(),
            Errand::Save => names::name(&path),
            Errand::Page => current.to_lowercase().replace([' ', '/'], "-"),
            Errand::Show => errand.free(folder, &projects::title(root)),
            Errand::Picture | Errand::Film => errand.free(folder, current),
            _ => names::name(Path::new(current)),
        };
        Self {
            folder: folder.components().collect(),
            name,
            places: vec![shelf, recent],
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
