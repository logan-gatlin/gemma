mod pack;
mod say;
mod show;

pub use pack::{Cargo, Piece, pack};
pub use say::{agreed, say, shows};
pub use show::{Show, running, runs};

const CHUNK: usize = 8 << 20;
const PAGE: u64 = 4096;
const SEAL: [u8; 8] = *b"GEMMA\0GO";

pub const PROGRAM: &str = if cfg!(windows) { "gemma.exe" } else { "gemma" };
pub const PROJECT: &str = "project";
pub const LIBRARY: &str = "library";
pub const CACHE: &str = "cache";
pub const SHOWS: &str = "shows";
