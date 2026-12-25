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
    let error = Command::new("/proc/self/exe")
        .args(words)
        .env_remove(FRESH)
        .exec();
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

fn turn(home: &Home, version: &Version) -> io::Result<()> {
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
    let name = env::var(BACK).ok()?;
    let said = format!("{} is back.", super::name());
    Some(Note::new(format!("{name} did not start"), said))
}
