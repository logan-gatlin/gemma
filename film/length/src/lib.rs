mod edits;
mod matroska;

pub use edits::{Edits, edits};
pub use matroska::sound_timing;

use std::{
    fs::{File, Metadata},
    io::ErrorKind,
    path::Path,
};

pub fn reason(error: &std::io::Error) -> String {
    match error.kind() {
        ErrorKind::NotFound => "There is no such file".into(),
        ErrorKind::PermissionDenied => "Gemma may not read this file".into(),
        _ => error.to_string(),
    }
}

pub fn readable(path: &Path) -> Result<Metadata, String> {
    let about = path.metadata().map_err(|e| reason(&e))?;
    if !about.is_file() {
        return Err("This is not a file".into());
    }
    File::open(path).map_err(|e| reason(&e))?;
    Ok(about)
}

pub fn picture_seconds(path: &Path) -> Option<f64> {
    picture(&mut File::open(path).ok()?)
}

pub fn picture(file: &mut File) -> Option<f64> {
    edits::picture(file).or_else(|| matroska::picture(file))
}
