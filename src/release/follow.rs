use super::{
    home::{FRESH, Home, own},
    name,
    needs::{Note, because},
    update::Next,
};
use futures::channel::oneshot;
use gemma_shared::system;
use semver::Version;
use std::{
    env,
    fs::File,
    io::{self, Write as _},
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

static THEN: Mutex<Option<Command>> = Mutex::new(None);

pub fn follow(next: Next) {
    let Ok(own) = system::own() else { return };
    let mut own = Command::new(own);
    let version = next.version.to_string();
    own.args(["follow", &version, &next.name]).env_remove(FRESH);
    then(own);
}

pub(super) fn then(program: Command) {
    *THEN.lock().unwrap() = Some(program);
}

pub fn restart() {
    if let Some(mut then) = THEN.lock().unwrap().take() {
        eprintln!(
            "Gemma could not restart: {}",
            system::become_program(&mut then)
        );
    }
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
    let mut old = back(&home, &own(), format!("{name} did not start"));
    eprintln!(
        "Gemma could not restart: {}",
        system::become_program(&mut old)
    );
    1
}

pub(super) fn back(home: &Home, version: &Version, why: String) -> Command {
    let mut program = Command::new(home.program(version));
    program.env(BACK, why).env_remove(FRESH);
    program
}

fn starts(home: &Home, version: &Version) -> io::Result<bool> {
    let signs = tempfile::NamedTempFile::new()?;
    let mut program = Command::new(home.program(version));
    program.env(BEFORE, signs.path()).env_remove(BACK);
    let mut program = program.spawn()?;
    let late = Instant::now() + PATIENCE;
    let mut signed = 0;
    while signed > 0 || Instant::now() < late {
        sleep(PAUSE);
        signed = signs.as_file().metadata()?.len();
        if signed > 1 {
            return Ok(true);
        }
        if let Some(end) = program.try_wait()? {
            if end.success() {
                let _ = turn(home, version);
            }
            return Ok(end.success());
        }
    }
    program.kill()?;
    program.wait()?;
    Ok(false)
}

pub(super) fn turn(home: &Home, version: &Version) -> io::Result<()> {
    let _lock = home.lock()?;
    home.turn_to(version)
}

fn sign() {
    let signs = env::var_os(BEFORE).map(|signs| File::options().append(true).open(signs));
    if let Some(Ok(mut signs)) = signs {
        let _ = signs.write_all(&[1]);
    }
}

pub fn continues() -> bool {
    env::var_os(BEFORE).is_some() || env::var_os(BACK).is_some()
}

pub fn opened() {
    sign();
}

pub fn arrived() -> Option<oneshot::Receiver<Note>> {
    static ARRIVED: Once = Once::new();
    env::var_os(BEFORE)?;
    let mut told = None;
    ARRIVED.call_once(|| {
        let (tell, hear) = oneshot::channel();
        told = Some(hear);
        spawn(move || {
            sleep(SURE);
            sign();
            let home = Home::here()?;
            let turned = turn(&home, &own());
            let _ = home.greet();
            let trouble = format!("{} runs, but the next start opens the old one", name());
            tell.send(Note::new("Old one stays", because(&trouble, turned.err()?)))
                .ok()
        });
    });
    told
}

pub fn brought_back() -> Option<Note> {
    let why = env::var(BACK).ok()?;
    Some(Note::new(why, format!("{} is back.", name())))
}
