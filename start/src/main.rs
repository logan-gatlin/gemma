use gemma_start::{LIBRARY, PROGRAM, PROJECT, SHOWS, Show, say};
use std::{
    env,
    fs::File,
    io,
    os::unix::process::CommandExt as _,
    path::PathBuf,
    process::{Command, exit},
};

fn cache() -> Option<PathBuf> {
    let named = |name| {
        let folder = env::var_os(name).map(PathBuf::from);
        folder.filter(|folder| folder.is_absolute())
    };
    let cache = named("XDG_CACHE_HOME").or_else(|| Some(named("HOME")?.join(".cache")));
    Some(cache?.join("gemma"))
}

fn start(show: &Show, file: &File) -> io::Result<io::Error> {
    let cache = cache().ok_or_else(|| io::Error::other("There is no home folder."))?;
    let place = show.settle(file, &cache.join(SHOWS))?;
    show.lend(&place, &cache)?;
    let own = env::current_exe()?;
    let mut gemma = Command::new(place.join(PROGRAM));
    gemma.arg("play").arg(place.join(PROJECT).join(&show.name));
    gemma.env("GEMMA_LIBRARY", place.join(LIBRARY));
    gemma.env("GEMMA_SAVES", own.parent().unwrap_or(&own));
    gemma.env("BUN_RUNTIME_TRANSPILER_CACHE_PATH", cache.join("bun"));
    Ok(gemma.exec())
}

fn main() {
    let opened = File::open("/proc/self/exe").and_then(|file| Ok((Show::read(&file)?, file)));
    let (name, error) = match &opened {
        Ok((show, file)) => (&*show.name, start(show, file).unwrap_or_else(|error| error)),
        Err(error) => ("Gemma", io::Error::new(error.kind(), error.to_string())),
    };
    let full = error.kind() == io::ErrorKind::StorageFull;
    let reason = if full {
        "The disk is full.".into()
    } else {
        error.to_string()
    };
    say(name, &format!("{name} cannot start. {reason}"));
    exit(1);
}
