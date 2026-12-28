mod pack;
mod show;
pub mod watch;

pub use pack::{Cargo, Contents, Piece, pack};
pub use show::{Show, running, runs};

pub fn fault(text: &str) {
    record(text, None);
}

fn repeat(name: &str, reason: &str, pause: u64) {
    record(&format!("{name}: {reason}"), Some(pause));
}

fn record(text: &str, retry: Option<u64>) {
    use std::io::{Read as _, Seek as _, Write as _};

    const LIMIT: u64 = 256 * 1024;
    let text = &text[..text.floor_char_boundary(4096)];
    eprintln!("{text}");
    let Some(folder) = dirs::state_dir()
        .or_else(dirs::data_local_dir)
        .map(|d| d.join("gemma"))
    else {
        return;
    };
    let _ = std::fs::create_dir_all(&folder);
    let Ok(mut file) = std::fs::File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(folder.join("faults.log"))
    else {
        return;
    };
    if file.try_lock().is_err() {
        return;
    }
    let Ok(mut at) = file.seek(std::io::SeekFrom::End(0)) else {
        return;
    };
    let line = if let Some(pause) = retry {
        let mut tail = Vec::new();
        let mut count = 1;
        if file
            .seek(std::io::SeekFrom::Start(at.saturating_sub(8192)))
            .is_ok()
            && file.read_to_end(&mut tail).is_ok()
            && let Some(body) = tail.strip_suffix(b"\n")
            && let Some(last) = body.rsplit(|&byte| byte == b'\n').next()
            && let Ok(last) = std::str::from_utf8(last)
            && let Some((_, rest)) = last.split_once(' ')
            && let Some(rest) = rest.strip_prefix(text)
            && let Some(rest) = rest.strip_prefix(" [")
            && let Some((n, _)) = rest.split_once("] Restarting in ")
            && let Ok(n) = n.parse::<u64>()
        {
            count = n.saturating_add(1);
            at -= last.len() as u64 + 1;
        }
        let now = jiff::Timestamp::now();
        format!("{now:.0} {text} [{count}] Restarting in {pause} s.\n")
    } else {
        format!("{text}\n")
    };
    if at + line.len() as u64 > LIMIT {
        at = 0;
    }
    if file.seek(std::io::SeekFrom::Start(at)).is_ok() && file.write_all(line.as_bytes()).is_ok() {
        let _ = file.set_len(at + line.len() as u64);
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
