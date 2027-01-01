use std::{
    fs::File,
    io::{BufRead, Read as _, Result, Seek as _, SeekFrom, Write as _, stdout},
    path::Path,
};
use tempfile::{Builder, NamedTempFile};

pub mod profiler;
#[cfg(any(unix, windows))]
mod publish;
mod real;
mod risk;
mod stage;
mod stamp;
#[cfg(any(unix, windows))]
pub mod system;
#[cfg(not(target_family = "wasm"))]
pub mod touch;
pub mod video;
#[cfg(any(unix, windows))]
pub use publish::{Sequence, Taken, numbered, publish, publish_beside, publish_folder, put};
pub use real::Real;
pub use risk::{Wary, calm, stir, watch, work};
pub use stage::{perform, performing};
pub use stamp::{Stamp, Watched};

pub fn record<T: serde::de::DeserializeOwned + Default>(path: &Path) -> Result<T> {
    match std::fs::read(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(T::default()),
        bytes => Ok(serde_json::from_slice(&bytes?)?),
    }
}

pub fn json(value: &serde_json::Value) -> Vec<u8> {
    serde_json::to_vec(value).expect("JSON has a text")
}

pub fn make() -> Result<NamedTempFile> {
    let memory = Path::new("/dev/shm");
    let mut name = Builder::new();
    name.prefix("gemma-");
    if memory.is_dir() {
        name.tempfile_in(memory)
    } else {
        name.tempfile()
    }
}

pub fn open(path: &Path) -> Result<File> {
    let file = File::options().read(true).write(true).open(path)?;
    std::fs::remove_file(path)?;
    Ok(file)
}

pub fn order(orders: &mut impl BufRead) -> Option<String> {
    loop {
        let mut line = String::new();
        if orders.read_line(&mut line).ok()? == 0 {
            return None;
        }
        if line != "\n" {
            return Some(line);
        }
        if risk::moves_on() {
            let _ = writeln!(stdout());
        }
    }
}

pub fn read(mut file: &File, at: u64, size: usize) -> Result<Vec<u8>> {
    let mut bytes = vec![0; size];
    file.seek(SeekFrom::Start(at))?;
    file.read_exact(&mut bytes)?;
    Ok(bytes)
}
