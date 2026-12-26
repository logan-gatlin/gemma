use crate::editor::{
    disk::is_folder,
    projects::{self, home},
};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub name: String,
    pub path: PathBuf,
}

impl Place {
    fn new(path: PathBuf) -> Self {
        let name = path.file_name().unwrap_or(path.as_os_str());
        let name = name.to_string_lossy().into_owned();
        Self { name, path }
    }
}

pub fn find(kind: &str) -> Vec<Vec<Place>> {
    let home = dirs::home_dir();
    let named = |name: &str, path| Place {
        name: name.into(),
        path,
    };
    let mut usual = vec![];
    usual.extend(home.clone().map(|dir| named("Home", dir)));
    usual.extend(home::folder().map(|dir| named("Projects", dir)));
    let system = [
        dirs::document_dir(),
        dirs::picture_dir(),
        dirs::audio_dir(),
        dirs::video_dir(),
        dirs::download_dir(),
    ];
    let system = system.into_iter().flatten();
    usual.extend(
        system
            .filter(|dir| home.as_ref() != Some(dir))
            .map(Place::new),
    );
    usual.retain(|place| is_folder(&place.path));
    let mut seen: Vec<_> = usual.iter().map(|place| place.path.clone()).collect();
    let mut fresh = |place: &Place| {
        let new = !seen.contains(&place.path);
        seen.push(place.path.clone());
        new
    };
    let mut drives = drives();
    drives.retain(&mut fresh);
    let mounted = |dir: &Path| drives.iter().any(|drive| dir.starts_with(&drive.path));
    let recent = projects::folders(kind).into_iter();
    let recent = recent.filter(|dir| mounted(dir) || is_folder(dir));
    let recent = recent.map(Place::new).filter(&mut fresh).collect();
    if cfg!(unix) {
        drives.push(named("Computer", "/".into()));
    }
    vec![usual, recent, drives]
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
fn drives() -> Vec<Place> {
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
fn drives() -> Vec<Place> {
    let drives = std::fs::read_dir("/Volumes")
        .into_iter()
        .flatten()
        .flatten();
    drives.map(|drive| Place::new(drive.path())).collect()
}

#[cfg(windows)]
fn drives() -> Vec<Place> {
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
