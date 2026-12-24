use sha2::{Digest, Sha256};
use std::{
    ffi::OsStr,
    fs,
    io::{self, Read, Write},
    os::unix::ffi::OsStrExt as _,
    path::{Path, PathBuf},
    time::SystemTime,
};

pub const MOST_FILES: usize = 240;
const MOST_BYTES: u64 = 96 << 20;
const LARGEST: u64 = 12 << 20;

#[derive(Clone, Copy, PartialEq)]
pub enum Origin {
    Output,
    Cards,
    Drawn,
}

impl Origin {
    fn mark(self) -> char {
        match self {
            Self::Output => 'o',
            Self::Cards => 'c',
            Self::Drawn => 'd',
        }
    }
}

pub fn print(parts: &[&[u8]]) -> String {
    let mut hash = Sha256::new();
    for part in parts {
        hash.update((part.len() as u64).to_le_bytes());
        hash.update(part);
    }
    let bytes = hash.finalize();
    bytes[..16].iter().map(|b| format!("{b:02x}")).collect()
}

pub fn bounded(path: &Path, most: u64) -> Option<Vec<u8>> {
    if !fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let mut bytes = vec![];
    let file = fs::File::open(path).ok()?;
    file.take(most + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= most).then_some(bytes)
}

pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn at(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn open() -> Option<Self> {
        if cfg!(test) {
            return None;
        }
        Some(Self::at(
            dirs::cache_dir()?.join("gemma").join("project-previews"),
        ))
    }

    fn family(project: &Path, origin: Origin) -> String {
        let name = print(&[project.as_os_str().as_bytes()]);
        format!("{name}-{}-", origin.mark())
    }

    fn file(&self, project: &Path, origin: Origin, state: &str) -> PathBuf {
        let family = Self::family(project, origin);
        self.dir.join(format!("{family}{state}.png"))
    }

    pub fn load(&self, project: &Path, origin: Origin, state: &str) -> Option<Vec<u8>> {
        let file = self.file(project, origin, state);
        let bytes = bounded(&file, LARGEST)?;
        if !sound(&bytes) {
            let _ = fs::remove_file(&file);
            return None;
        }
        if let Ok(file) = fs::File::options().append(true).open(&file) {
            let _ = file.set_modified(SystemTime::now());
        }
        Some(bytes)
    }

    pub fn save(&self, project: &Path, origin: Origin, state: &str, png: &[u8]) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        let file = self.file(project, origin, state);
        let mut draft = tempfile::Builder::new()
            .prefix(".draft-")
            .tempfile_in(&self.dir)?;
        draft.write_all(png)?;
        draft.persist(&file).map_err(|e| e.error)?;
        let family = Self::family(project, origin);
        self.prune(|name| name.starts_with(&family) && file.file_name() != Some(OsStr::new(name)))
    }

    fn prune(&self, stale: impl Fn(&str) -> bool) -> io::Result<()> {
        let mut kept = vec![];
        for entry in fs::read_dir(&self.dir)? {
            let entry = entry?;
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            let Ok(data) = entry.metadata() else { continue };
            let time = data.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            let old = || time.elapsed().is_ok_and(|age| age.as_secs() > 3600);
            if name.starts_with(".draft-") {
                if old() {
                    let _ = fs::remove_file(entry.path());
                }
            } else if name.ends_with(".png") {
                if stale(name) {
                    let _ = fs::remove_file(entry.path());
                } else {
                    kept.push((time, data.len(), entry.path()));
                }
            }
        }
        kept.sort();
        let mut bytes: u64 = kept.iter().map(|(_, size, _)| size).sum();
        let mut files = kept.len();
        for (_, size, path) in kept {
            if files <= MOST_FILES && bytes <= MOST_BYTES {
                break;
            }
            let _ = fs::remove_file(path);
            files -= 1;
            bytes -= size;
        }
        Ok(())
    }
}

fn sound(png: &[u8]) -> bool {
    let mut reader = image::ImageReader::with_format(io::Cursor::new(png), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    reader.limits(limits);
    reader.decode().is_ok()
}
