use std::{env, fs::File, path::PathBuf};

fn stage() -> Option<File> {
    let folder = env::var_os("XDG_RUNTIME_DIR").map_or_else(env::temp_dir, PathBuf::from);
    let mut options = File::options();
    let options = options.append(true).create(true);
    options.open(folder.join("gemma-performing")).ok()
}

pub fn perform() -> Option<File> {
    let stage = stage()?;
    stage.lock_shared().ok()?;
    Some(stage)
}

pub fn performing() -> bool {
    stage().is_some_and(|stage| stage.try_lock().is_err())
}
