#![windows_subsystem = "windows"]

use gemma_shared::system;
use gemma_start::{LIBRARY, PROGRAM, PROJECT, SHOWS, Show, fault};
use std::{
    env,
    fs::File,
    io,
    process::{Command, exit},
};

fn run(mut gemma: Command) -> io::Error {
    system::become_program(system::unseen(&mut gemma))
}

fn play(show: &Show, file: &File) -> io::Result<io::Error> {
    #[cfg(unix)]
    if show.watch {
        gemma_start::watch::launch()?;
    }
    let cache = dirs::cache_dir().ok_or_else(|| io::Error::other("There is no home folder."))?;
    let cache = cache.join("gemma");
    let place = show.settle(file, &cache.join(SHOWS))?;
    show.lend(&place, &cache)?;
    let own = env::current_exe()?;
    let mut gemma = Command::new(place.join(PROGRAM));
    gemma.arg("play").arg(place.join(PROJECT).join(&show.name));
    gemma.args(env::args_os().skip(1));
    gemma.env("GEMMA_LIBRARY", place.join(LIBRARY));
    gemma.env("GEMMA_PACKED_TYPES", place.join("types.json"));
    if place.join("reads").is_file() {
        gemma.env("GEMMA_READS", place.join("reads"));
    }
    gemma.env("GEMMA_SAVES", own.parent().unwrap_or(&own));
    gemma.env("BUN_RUNTIME_TRANSPILER_CACHE_PATH", cache.join("bun"));
    if show.watch {
        system::unseen(&mut gemma);
        gemma_start::watch::run(&show.name, gemma)?;
        exit(0);
    }
    Ok(run(gemma))
}

fn start() -> (String, io::Error) {
    let editor = env::current_exe().map(|own| own.with_file_name("program").join(PROGRAM));
    if let Ok(editor) = editor
        && editor.is_file()
    {
        return ("Gemma".into(), run(Command::new(editor)));
    }
    let file = system::own().and_then(File::open);
    match file.and_then(|file| Ok((Show::read(&file)?, file))) {
        Ok((show, file)) => {
            let error = play(&show, &file).unwrap_or_else(|error| error);
            (show.name, error)
        }
        Err(error) => ("Gemma".into(), error),
    }
}

fn main() {
    let (name, error) = start();
    let reason = if error.kind() == io::ErrorKind::StorageFull {
        "The disk is full.".into()
    } else {
        error.to_string()
    };
    fault(&format!("{name} cannot start. {reason}"));
    exit(1);
}
