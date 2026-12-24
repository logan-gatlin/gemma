use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{self, Cursor, Read},
    path::{Path, PathBuf},
    time::Duration,
};

const VERSION: &str = "1.5.0";
const CHECKSUMS: &str = include_str!("bundle/bun-1.5.0.sha256");

fn asset() -> String {
    let os = env::var("CARGO_CFG_TARGET_OS").unwrap();
    let os = if os == "macos" { "darwin" } else { &os };
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    let arch = if arch == "x86_64" { "x64" } else { &arch };
    let libc = if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("musl") {
        "-musl"
    } else {
        ""
    };
    let cpu = if arch == "x64" { "-baseline" } else { "" };
    format!("bun-{os}-{arch}{libc}{cpu}.zip")
}

fn digest(bytes: &[u8]) -> String {
    let hash = Sha256::digest(bytes);
    hash.iter().map(|b| format!("{b:02x}")).collect()
}

fn fetch(name: &str, expected: &str, path: &Path) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    if let Some(source) = env::var_os("GEMMA_BUN_ARCHIVE") {
        let source = PathBuf::from(source);
        println!("cargo:rerun-if-changed={}", source.display());
        fs::copy(source, path)?;
    } else {
        if let Ok(bytes) = fs::read(path)
            && digest(&bytes) == expected
        {
            return Ok(bytes);
        }
        let url = format!("https://github.com/oven-sh/bun/releases/download/bun-v{VERSION}/{name}");
        let mut response = ureq::get(&url)
            .config()
            .timeout_global(Some(Duration::from_secs(300)))
            .build()
            .call()?;
        io::copy(
            &mut response.body_mut().as_reader(),
            &mut fs::File::create(path)?,
        )?;
    }
    let bytes = fs::read(path)?;
    if digest(&bytes) != expected {
        return Err(format!("SHA-256 mismatch for Bun {VERSION} {name}").into());
    }
    Ok(bytes)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=bundle");
    println!("cargo:rerun-if-env-changed=GEMMA_BUN_ARCHIVE");
    if env::var_os("CARGO_CFG_DEBUG_ASSERTIONS").is_none() {
        println!("cargo:rerun-if-changed=ui");
    }
    let name = asset();
    let sha = CHECKSUMS
        .lines()
        .filter_map(|line| line.split_once("  "))
        .find(|(_, file)| *file == name)
        .ok_or_else(|| format!("No bundled Bun release for {}", env::var("TARGET").unwrap()))?
        .0;
    let path = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("bun.zip");
    let archive = fetch(&name, sha, &path).map_err(|e| format!(
        "Could not bundle Bun {VERSION} ({name}): {e}. Set GEMMA_BUN_ARCHIVE to the official release ZIP for an offline build."
    ))?;
    let mut zip = zip::ZipArchive::new(Cursor::new(archive))?;
    let executable = zip
        .file_names()
        .flatten()
        .find(|name| matches!(name.rsplit('/').next(), Some("bun" | "bun.exe")))
        .ok_or("Missing Bun executable in archive")?
        .into_owned();
    let mut bytes = vec![];
    zip.by_name(&executable)?.read_to_end(&mut bytes)?;
    let hash = digest(&bytes);
    println!("cargo:rustc-env=BUN_ENTRY={executable}");
    println!("cargo:rustc-env=BUN_SHA256={hash}");
    println!("cargo:rustc-env=BUN_VERSION={VERSION}");
    Ok(())
}
