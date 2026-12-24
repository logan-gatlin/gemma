use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{self, Read},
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

fn digest(mut reader: impl Read) -> io::Result<String> {
    let mut hash = Sha256::new();
    io::copy(&mut reader, &mut hash)?;
    Ok(format!("{:x}", hash.finalize()))
}

fn fetch(name: &str, expected: &str, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(source) = env::var_os("GEMMA_BUN_ARCHIVE") {
        let source = PathBuf::from(source);
        println!("cargo:rerun-if-changed={}", source.display());
        fs::copy(source, path)?;
    } else {
        if path.is_file() && digest(fs::File::open(path)?)? == expected {
            return Ok(());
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
    if digest(fs::File::open(path)?)? != expected {
        return Err(format!("SHA-256 mismatch for Bun {VERSION} {name}").into());
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=bundle");
    println!("cargo:rerun-if-env-changed=GEMMA_BUN_ARCHIVE");
    let name = asset();
    let sha = CHECKSUMS
        .lines()
        .filter_map(|line| line.split_once("  "))
        .find(|(_, file)| *file == name)
        .ok_or_else(|| format!("No bundled Bun release for {}", env::var("TARGET").unwrap()))?
        .0;
    let path = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("bun.zip");
    fetch(&name, sha, &path).map_err(|e| format!(
        "Could not bundle Bun {VERSION} ({name}): {e}. Set GEMMA_BUN_ARCHIVE to the official release ZIP for an offline build."
    ))?;
    let mut zip = zip::ZipArchive::new(fs::File::open(path)?)?;
    let executable = zip
        .file_names()
        .find(|name| matches!(name.rsplit('/').next(), Some("bun" | "bun.exe")))
        .ok_or("Missing Bun executable in archive")?
        .to_owned();
    let hash = digest(zip.by_name(&executable)?)?;
    println!("cargo:rustc-env=BUN_ENTRY={executable}");
    println!("cargo:rustc-env=BUN_SHA256={hash}");
    println!("cargo:rustc-env=BUN_VERSION={VERSION}");
    Ok(())
}
