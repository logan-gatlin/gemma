use super::{
    home::{FRESH, Home, own},
    name,
    needs::{Note, because},
    update::Next,
};
use futures::channel::oneshot;
use semver::Version;
use std::{
    env,
    io::{self, Read as _, Write as _},
    os::{
        fd::{AsFd as _, OwnedFd},
        unix::{net::UnixStream, process::CommandExt as _},
    },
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
    let mut own = Command::new("/proc/self/exe");
    let version = next.version.to_string();
    own.args(["follow", &version, &next.name]).env_remove(FRESH);
    then(own);
}

pub(super) fn then(program: Command) {
    *THEN.lock().unwrap() = Some(program);
}

pub fn restart() {
    if let Some(mut then) = THEN.lock().unwrap().take() {
        eprintln!("Gemma could not restart: {}", then.exec());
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
    let error = back(&home, &own(), format!("{name} did not start")).exec();
    eprintln!("Gemma could not restart: {error}");
    1
}

pub(super) fn back(home: &Home, version: &Version, why: String) -> Command {
    let mut program = Command::new(home.program(version));
    program.env(BACK, why).env_remove(FRESH);
    program
}

fn starts(home: &Home, version: &Version) -> io::Result<bool> {
    let (mut news, sign) = UnixStream::pair()?;
    news.set_read_timeout(Some(PAUSE))?;
    let mut program = Command::new(home.program(version));
    program.env(BEFORE, "").env_remove(BACK);
    let mut program = program.stdin(OwnedFd::from(sign)).spawn()?;
    let late = Instant::now() + PATIENCE;
    let mut opened = false;
    while opened || Instant::now() < late {
        match news.read(&mut [0]) {
            Ok(1) if opened => return Ok(true),
            Ok(1) => opened = true,
            Ok(_) => sleep(PAUSE),
            Err(_) => {}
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
    if let Ok(sign) = io::stdin().as_fd().try_clone_to_owned() {
        let _ = UnixStream::from(sign).write_all(&[1]);
    }
}

pub fn continues() -> bool {
    env::var_os(BEFORE).is_some() || env::var_os(BACK).is_some()
}

pub fn opened() {
    if env::var_os(BEFORE).is_some() {
        sign();
    }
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
