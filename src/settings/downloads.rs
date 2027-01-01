use std::{
    fs, io,
    path::{Path, PathBuf},
};

const OWN: &str = "Gemma downloads";
const PARTS: [&str; 2] = ["onnx", "downloads"];

pub fn usual() -> Option<PathBuf> {
    dirs::cache_dir().map(|dir| dir.join("gemma"))
}

pub fn chosen() -> Option<PathBuf> {
    super::folder(&super::downloads_folder()).map(|folder| folder.join(OWN))
}

fn folder() -> Option<PathBuf> {
    chosen().or_else(usual)
}

pub fn size() -> u64 {
    let parts = folder()
        .into_iter()
        .flat_map(|folder| PARTS.map(|part| folder.join(part)));
    parts.map(|part| measure(&part)).sum()
}

fn measure(path: &Path) -> u64 {
    let Ok(about) = path.symlink_metadata() else {
        return 0;
    };
    if !about.is_dir() {
        return about.len();
    }
    let parts = fs::read_dir(path).into_iter().flatten().flatten();
    parts.map(|part| measure(&part.path())).sum()
}

pub fn clear() -> io::Result<()> {
    for part in folder()
        .into_iter()
        .flat_map(|folder| PARTS.map(|part| folder.join(part)))
    {
        match fs::remove_dir_all(part) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    Ok(())
}
