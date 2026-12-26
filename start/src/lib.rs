mod pack;
mod show;

pub use pack::{Cargo, Piece, pack};
pub use show::{Show, running, runs};

pub fn fault(text: &str) {
    use std::io::Write as _;
    eprintln!("{text}");
    if let Some(folder) = dirs::state_dir()
        .or_else(dirs::data_local_dir)
        .map(|d| d.join("gemma"))
        && std::fs::create_dir_all(&folder).is_ok()
        && let Ok(mut file) = std::fs::File::options()
            .create(true)
            .append(true)
            .open(folder.join("faults.log"))
    {
        let _ = writeln!(file, "{text}");
    }
}

const CHUNK: usize = 8 << 20;
const PAGE: u64 = 4096;
const SEAL: [u8; 8] = *b"GEMMA\0GO";

pub const PROGRAM: &str = if cfg!(windows) { "gemma.exe" } else { "gemma" };
pub const PROJECT: &str = "project";
pub const LIBRARY: &str = "library";
pub const CACHE: &str = "cache";
pub const SHOWS: &str = "shows";
