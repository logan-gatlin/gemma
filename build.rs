use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{self, Cursor},
    path::{Path, PathBuf},
    process::Command,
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
        let file = path
            .to_str()
            .ok_or("The build folder has an unreadable name")?;
        let status = Command::new("curl")
            .args([
                "-fsSL",
                "--retry",
                "3",
                "--max-time",
                "300",
                "-o",
                file,
                &url,
            ])
            .status()?;
        if !status.success() {
            return Err(format!("curl cannot get {url}").into());
        }
    }
    let bytes = fs::read(path)?;
    if digest(&bytes) != expected {
        return Err(format!("SHA-256 mismatch for Bun {VERSION} {name}").into());
    }
    Ok(bytes)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=build.rs");
    let root = env::var("CARGO_MANIFEST_DIR")?.replace('\\', "/");
    println!("cargo:rustc-env=GEMMA_TEST_ROOT={root}");
    decoders()?;
    println!("cargo:rerun-if-changed=bundle");
    println!("cargo:rerun-if-env-changed=GEMMA_BUN_ARCHIVE");
    if let Some(icon) = option_env!("GEMMA_ICON") {
        println!("cargo::rerun-if-changed={icon}");
        println!("cargo::rustc-link-arg-bin=gemma={icon}");
    }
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
    let mut folders = path.ancestors();
    let build = folders.find(|folder| folder.ends_with("build"));
    let engine = build
        .and_then(Path::parent)
        .ok_or("The build folder has an unknown form")?
        .join(if name.contains("windows") {
            "gemma-engine.exe"
        } else {
            "gemma-engine"
        });
    println!("cargo:rerun-if-changed={}", engine.display());
    let mut file = tempfile::NamedTempFile::new_in(engine.parent().unwrap())?;
    io::copy(&mut zip.by_name(&executable)?, &mut file)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let runs = fs::Permissions::from_mode(0o755);
        file.as_file().set_permissions(runs)?;
    }
    let before = fs::metadata("build.rs")?.modified()?;
    file.as_file().set_modified(before)?;
    file.persist(engine)?;
    println!("cargo:rustc-env=BUN_SHA256={sha}");
    Ok(())
}

fn decoders() -> io::Result<()> {
    for source in ["Cargo.lock", "Cargo.toml", "sound", "film/length"] {
        println!("cargo:rerun-if-changed={source}");
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let target = out.ancestors().nth(4).unwrap().join("decoders");
    let wasm = "wasm32-unknown-unknown";
    let mut flags = format!(
        "--remap-path-prefix={}=.",
        env::var("CARGO_MANIFEST_DIR").unwrap()
    );
    if let Ok(home) = env::var("CARGO_HOME") {
        flags.push_str(&format!("\x1f--remap-path-prefix={home}=cargo"));
    }
    let mut modules = String::from("&[");
    for name in ["wav", "mp3", "flac", "mp4", "vorbis", "opus", "all"] {
        let status = Command::new(env::var_os("CARGO").unwrap())
            .args([
                "rustc",
                "--locked",
                "-p",
                "gemma-sound",
                "--lib",
                "--profile",
                "decoder",
                "--target",
                wasm,
                "--crate-type",
                "cdylib",
                "--no-default-features",
                "--features",
                name,
            ])
            .env("CARGO_TARGET_DIR", &target)
            .env("CARGO_ENCODED_RUSTFLAGS", &flags)
            .env_remove("RUSTC_WORKSPACE_WRAPPER")
            .env_remove("RUSTFLAGS")
            .status()?;
        if !status.success() {
            return Err(io::Error::other(format!(
                "Failed to build the {name} decoder"
            )));
        }
        let file = fs::File::open(target.join(wasm).join("decoder/gemma_sound.wasm"))?;
        let mut compressed = flate2::read::GzEncoder::new(file, flate2::Compression::best());
        io::copy(
            &mut compressed,
            &mut fs::File::create(out.join(format!("{name}.bin")))?,
        )?;
        modules.push_str(&format!(
            r#"("{name}", include_bytes!("{name}.bin") as &[u8]),"#
        ));
    }
    modules.push(']');
    fs::write(out.join("decoders.rs"), modules)
}
