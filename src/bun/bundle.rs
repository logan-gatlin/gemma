use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{self, Cursor, Read, Write},
    path::{Path, PathBuf},
    process::Command,
    sync::{Mutex, OnceLock},
};
use tempfile::NamedTempFile;

static ARCHIVE: OnceLock<&[u8]> = OnceLock::new();
const LICENSE: &[u8] = include_bytes!("../../bundle/BUN-LICENSE.txt");
const NAME: &str = if cfg!(windows) {
    "gemma-engine.exe"
} else {
    "gemma-engine"
};

pub(super) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

struct Packed<'a> {
    archive: &'a [u8],
    entry: &'a str,
    size: u64,
    hash: &'a str,
}

fn valid(path: &Path, size: u64) -> bool {
    let whole = |info: fs::Metadata| {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if info.permissions().mode() & 0o777 != 0o700 {
                return false;
            }
        }
        info.is_file() && info.len() == size
    };
    path.symlink_metadata().is_ok_and(whole)
}

fn install(packed: &Packed, dir: &Path) -> io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let license_path = dir.join("LICENSE.txt");
    if fs::read(&license_path).as_deref().ok() != Some(LICENSE) {
        let mut license = NamedTempFile::new_in(dir)?;
        license.write_all(LICENSE)?;
        license.persist(license_path)?;
    }
    let path = dir.join(NAME);
    if valid(&path, packed.size) {
        return Ok(path);
    }
    let mut archive = zip::ZipArchive::new(Cursor::new(packed.archive))?;
    let mut entry = archive.by_name(packed.entry)?;
    let mut file = NamedTempFile::new_in(dir)?;
    let mut hash = Sha256::new();
    let mut bytes = vec![0; 1 << 16];
    loop {
        let read = entry.read(&mut bytes)?;
        if read == 0 {
            break;
        }
        hash.update(&bytes[..read]);
        file.write_all(&bytes[..read])?;
    }
    let hash = hex(&hash.finalize());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.as_file()
            .set_permissions(fs::Permissions::from_mode(0o700))?;
    }
    let candidate = file.into_temp_path();
    if hash != packed.hash {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Bundled Bun failed verification",
        ));
    }
    if let Err(e) = candidate.persist(&path)
        && !valid(&path, packed.size)
    {
        return Err(e.error);
    }
    Ok(path)
}

pub fn carry_bun(archive: &'static [u8]) {
    let _ = ARCHIVE.set(archive);
}

pub fn bun_command() -> Result<Command, String> {
    if let Some(path) = env::var_os("GEMMA_BUN").filter(|v| !v.is_empty()) {
        return Ok(Command::new(path));
    }
    static RUNTIME: Mutex<Option<PathBuf>> = Mutex::new(None);
    let mut runtime = RUNTIME.lock().unwrap();
    if let Some(path) = runtime.as_ref().filter(|p| p.is_file()) {
        return Ok(Command::new(path));
    }
    let Some(archive) = ARCHIVE.get() else {
        return Ok(Command::new(concat!(env!("OUT_DIR"), "/bun")));
    };
    let dir = dirs::cache_dir()
        .ok_or("Cannot locate the user cache for bundled Bun. Set GEMMA_BUN to an executable.")?
        .join("gemma")
        .join("bun")
        .join(concat!(env!("BUN_VERSION"), "-", env!("BUN_SHA256")));
    let packed = Packed {
        archive,
        entry: env!("BUN_ENTRY"),
        size: env!("BUN_SIZE").parse().unwrap(),
        hash: env!("BUN_SHA256"),
    };
    let path = install(&packed, &dir).map_err(|e| {
        format!(
            "Cannot unpack bundled Bun in {}: {e}. Check the cache directory or set GEMMA_BUN.",
            dir.display()
        )
    })?;
    Ok(Command::new(runtime.insert(path)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_damaged_engine_is_unpacked_again_and_a_wrong_one_never_starts() {
        let dir = tempfile::tempdir_in("target").unwrap();
        let mut archive = zip::ZipWriter::new(Cursor::new(vec![]));
        let options = zip::write::SimpleFileOptions::default();
        archive.start_file("bun/bun", options).unwrap();
        archive.write_all(b"a program").unwrap();
        let archive = archive.finish().unwrap().into_inner();
        let hash = hex(&Sha256::digest(b"a program"));
        let packed = |hash| Packed {
            archive: &archive,
            entry: "bun/bun",
            size: 9,
            hash,
        };
        let path = dir.path().join(NAME);
        fs::write(&path, b"incomplete").unwrap();
        assert!(install(&packed("another"), dir.path()).is_err());
        let installed = || install(&packed(&hash), dir.path()).unwrap();
        assert_eq!(installed(), path);
        assert_eq!(fs::read(&path).unwrap(), b"a program");
        assert!(valid(&path, 9));
        let license = dir.path().join("LICENSE.txt");
        assert_eq!(fs::read(&license).unwrap(), LICENSE);
        fs::remove_file(&license).unwrap();
        let modified = path.metadata().unwrap().modified().unwrap();
        assert_eq!(
            installed().metadata().unwrap().modified().unwrap(),
            modified
        );
        assert_eq!(fs::read(&license).unwrap(), LICENSE);

        let mut bun = bun_command().unwrap();
        let output = bun.env("PATH", "").arg("--version").output().unwrap();
        let version = String::from_utf8(output.stdout).unwrap();
        assert_eq!(version.trim(), env!("BUN_VERSION"));
    }
}
