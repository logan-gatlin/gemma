use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{self, BufRead, BufReader, Cursor, Write},
    path::{Path, PathBuf},
    process::Command,
    sync::Mutex,
};
use tempfile::NamedTempFile;

static ARCHIVE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/bun.zip"));
const LICENSE: &[u8] = include_bytes!("../../bundle/BUN-LICENSE.txt");
const NAME: &str = if cfg!(windows) {
    "gemma-engine.exe"
} else {
    "gemma-engine"
};

fn valid(path: &Path) -> io::Result<bool> {
    let info = match path.symlink_metadata() {
        Ok(info) => info,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e),
    };
    if !info.is_file() {
        return Ok(false);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if info.permissions().mode() & 0o777 != 0o700 {
            return Ok(false);
        }
    }
    let mut file = BufReader::with_capacity(1 << 16, fs::File::open(path)?);
    let mut hash = Sha256::new();
    loop {
        let bytes = file.fill_buf()?;
        if bytes.is_empty() {
            let hash = hash.finalize();
            let hash: String = hash.iter().map(|b| format!("{b:02x}")).collect();
            return Ok(hash == env!("BUN_SHA256"));
        }
        hash.update(bytes);
        let read = bytes.len();
        file.consume(read);
    }
}

fn install(dir: &Path) -> io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let license_path = dir.join("LICENSE.txt");
    if fs::read(&license_path).as_deref().ok() != Some(LICENSE) {
        let mut license = NamedTempFile::new_in(dir)?;
        license.write_all(LICENSE)?;
        license.persist(license_path)?;
    }
    let path = dir.join(NAME);
    if valid(&path)? {
        return Ok(path);
    }
    let mut archive = zip::ZipArchive::new(Cursor::new(ARCHIVE))?;
    let mut entry = archive.by_name(env!("BUN_ENTRY"))?;
    let mut file = NamedTempFile::new_in(dir)?;
    io::copy(&mut entry, &mut file)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.as_file()
            .set_permissions(fs::Permissions::from_mode(0o700))?;
    }
    let candidate = file.into_temp_path();
    if !valid(&candidate)? {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Bundled Bun failed verification",
        ));
    }
    if let Err(e) = candidate.persist(&path)
        && !valid(&path)?
    {
        return Err(e.error);
    }
    Ok(path)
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
    let dir = dirs::cache_dir()
        .ok_or("Cannot locate the user cache for bundled Bun. Set GEMMA_BUN to an executable.")?
        .join("gemma")
        .join("bun")
        .join(concat!(env!("BUN_VERSION"), "-", env!("BUN_SHA256")));
    let path = install(&dir).map_err(|e| {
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
        let executable = install(dir.path()).unwrap();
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
        assert_eq!(
            install(dir.path())
                .unwrap()
                .metadata()
                .unwrap()
                .modified()
                .unwrap(),
            modified
        );
        assert_eq!(fs::read(dir.path().join("LICENSE.txt")).unwrap(), LICENSE);
        fs::write(&executable, b"incomplete").unwrap();
        install(dir.path()).unwrap();
        version();
    }
}
