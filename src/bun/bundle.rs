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

fn valid(path: &Path) -> bool {
    let whole = |info: fs::Metadata| {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if info.permissions().mode() & 0o777 != 0o700 {
                return false;
            }
        }
        info.is_file() && Ok(info.len()) == env!("BUN_SIZE").parse()
    };
    path.symlink_metadata().is_ok_and(whole)
}

fn install(archive: &[u8], dir: &Path) -> io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let license_path = dir.join("LICENSE.txt");
    if fs::read(&license_path).as_deref().ok() != Some(LICENSE) {
        let mut license = NamedTempFile::new_in(dir)?;
        license.write_all(LICENSE)?;
        license.persist(license_path)?;
    }
    let path = dir.join(NAME);
    if valid(&path) {
        return Ok(path);
    }
    let mut archive = zip::ZipArchive::new(Cursor::new(archive))?;
    let mut entry = archive.by_name(env!("BUN_ENTRY"))?;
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
    let hash = hash.finalize();
    let hash: String = hash.iter().map(|b| format!("{b:02x}")).collect();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.as_file()
            .set_permissions(fs::Permissions::from_mode(0o700))?;
    }
    let candidate = file.into_temp_path();
    if hash != env!("BUN_SHA256") {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Bundled Bun failed verification",
        ));
    }
    if let Err(e) = candidate.persist(&path)
        && !valid(&path)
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
    let path = install(archive, &dir).map_err(|e| {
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
    fn bundled_runtime_starts_without_path_and_repairs_corrupt_cache() {
        let dir = tempfile::tempdir_in("target").unwrap();
        let archive = fs::read(concat!(env!("OUT_DIR"), "/bun.zip")).unwrap();
        let install = || install(&archive, dir.path()).unwrap();
        let executable = install();
        let version = || {
            let output = Command::new(&executable)
                .env("PATH", "")
                .arg("--version")
                .output()
                .unwrap();
            assert!(output.status.success());
            assert_eq!(
                String::from_utf8(output.stdout).unwrap().trim(),
                env!("BUN_VERSION")
            );
        };
        assert_eq!(executable.file_stem().unwrap(), "gemma-engine");
        version();
        assert_eq!(fs::read(dir.path().join("LICENSE.txt")).unwrap(), LICENSE);
        fs::remove_file(dir.path().join("LICENSE.txt")).unwrap();
        let modified = executable.metadata().unwrap().modified().unwrap();
        assert_eq!(install().metadata().unwrap().modified().unwrap(), modified);
        assert_eq!(fs::read(dir.path().join("LICENSE.txt")).unwrap(), LICENSE);
        fs::write(&executable, b"incomplete").unwrap();
        install();
        version();
    }
}
