use super::{
    home::{Home, own},
    update::Next,
};
use semver::Version;
use std::{
    env, io,
    os::unix::process::CommandExt as _,
    process::Command,
    sync::{Mutex, Once},
    thread::{sleep, spawn},
    time::{Duration, Instant},
};

const BEFORE: &str = "GEMMA_BEFORE";
const BACK: &str = "GEMMA_BACK";
const PATIENCE: Duration = Duration::from_secs(60);
const SURE: Duration = Duration::from_secs(1);
const PAUSE: Duration = Duration::from_millis(100);

static NEXT: Mutex<Option<Next>> = Mutex::new(None);

pub fn follow(next: Next) {
    *NEXT.lock().unwrap() = Some(next);
}

pub fn restart() {
    let Some(next) = NEXT.lock().unwrap().take() else {
        return;
    };
    let version = next.version.to_string();
    let words = ["follow", &version, &next.name];
    let error = Command::new("/proc/self/exe").args(words).exec();
    eprintln!("Gemma could not restart: {error}");
}

pub fn followed(mut words: impl Iterator<Item = String>) -> i32 {
    let version = words.next().and_then(|version| version.parse().ok());
    let (Some(home), Some(version), Some(name)) = (Home::here(), version, words.next()) else {
        return 2;
    };
    if starts(&home, &version).is_ok_and(|starts| starts) {
        return 0;
    }
    let _ = home.refuse(&version);
    let own = home.program(&own());
    let error = Command::new(own).env(BACK, name).exec();
    eprintln!("Gemma could not restart: {error}");
    1
}

fn starts(home: &Home, version: &Version) -> io::Result<bool> {
    let mut program = Command::new(home.program(version));
    let program = program.env(BEFORE, own().to_string()).env_remove(BACK);
    let mut program = program.spawn()?;
    let late = Instant::now() + PATIENCE;
    while Instant::now() < late {
        if home.current().as_ref() == Some(version) {
            return Ok(true);
        }
        if let Some(end) = program.try_wait()? {
            if end.success() {
                home.turn_to(version)?;
            }
            return Ok(end.success());
        }
        sleep(PAUSE);
    }
    program.kill()?;
    program.wait()?;
    Ok(false)
}

pub fn continues() -> bool {
    env::var_os(BEFORE).is_some() || env::var_os(BACK).is_some()
}

pub fn arrived() {
    static ARRIVED: Once = Once::new();
    if env::var_os(BEFORE).is_some() {
        ARRIVED.call_once(|| {
            spawn(|| {
                sleep(SURE);
                let home = Home::here()?;
                home.turn_to(&own()).ok()?;
                home.greet().ok()
            });
        });
    }
}

pub fn brought_back() -> Option<String> {
    env::var(BACK).ok()
}
