use super::{
    called,
    crash::{self, Crash, crashed},
    home::Home,
    name,
    needs::Note,
    record::{Folder, Record},
};
use gemma_shared::system;
use std::{
    env,
    ffi::OsString,
    fs::{self, File},
    io::{self, Write as _},
    path::Path,
    process::{self, Command},
    sync::{Mutex, OnceLock},
    thread::{sleep, spawn},
    time::{Duration, Instant},
};

const BEFORE: &str = "GEMMA_BEFORE";
const BACK: &str = "GEMMA_BACK";
const RESUMES: &str = "GEMMA_RESUMES";
const PATIENCE: Duration = Duration::from_secs(60);
const PAUSE: Duration = Duration::from_millis(100);

static THEN: Mutex<Option<(Command, Option<File>)>> = Mutex::new(None);
static SIGN: OnceLock<OsString> = OnceLock::new();
static SAID: OnceLock<OsString> = OnceLock::new();
static FAILED: OnceLock<Folder> = OnceLock::new();

pub enum Way {
    Own,
    Gone,
    Crashed(Crash),
}

pub fn follow() {
    if let Ok(own) = system::own() {
        let mut own = Command::new(own);
        own.env(RESUMES, "");
        then(own, None);
    }
}

pub(super) fn then(program: Command, held: Option<File>) {
    *THEN.lock().unwrap() = Some((program, held));
}

pub(super) fn back(program: &Path, why: &str) -> Command {
    let mut program = Command::new(program);
    program.env(BACK, why);
    program
}

fn turn_into(program: &mut Command) {
    let error = system::become_program(program);
    eprintln!("Gemma could not restart: {error}");
}

pub fn restart() {
    if let Some((mut program, _held)) = THEN.lock().unwrap().take() {
        turn_into(&mut program);
    }
}

fn take(key: &str, into: &OnceLock<OsString>) -> bool {
    let told = env::var_os(key).map(|told| into.set(told));
    unsafe { env::remove_var(key) };
    told.is_some()
}

pub fn way() -> Way {
    let sent = take(BEFORE, &SIGN) | take(BACK, &SAID);
    let Some(home) = Home::here().filter(|_| !sent) else {
        return Way::Own;
    };
    let Some(record) = home.record() else {
        return Way::Own;
    };
    let leads = home.me.as_ref() == Some(&record.current);
    let opens = if leads {
        record.opens()
    } else {
        &record.current
    };
    let Some(_held) = home.hold(opens) else {
        return Way::Own;
    };
    if !leads {
        turn_into(&mut Command::new(home.program(opens)));
        return Way::Own;
    }
    let crashed = crashed(opens);
    if crashed
        && let Some(to) = record.way_back(opens)
        && let Some(held) = home.hold(to)
    {
        let (broken, to) = (opens.clone(), to.clone());
        return Way::Crashed(Crash {
            home,
            broken,
            to,
            held,
        });
    }
    if let Some(next) = &record.next {
        let started = if crashed {
            Ok(false)
        } else {
            starts(&home.program(next))
        };
        match started {
            Ok(true) => return Way::Gone,
            Ok(false) => _ = FAILED.set(next.clone()),
            Err(_) => {}
        }
    }
    Way::Own
}

fn starts(program: &Path) -> io::Result<bool> {
    let sign = tempfile::NamedTempFile::new()?.into_temp_path();
    let child = Command::new(program).env(BEFORE, &sign).spawn();
    let Ok(mut child) = child else {
        return Ok(false);
    };
    let late = Instant::now() + PATIENCE;
    while Instant::now() < late && matches!(child.try_wait(), Ok(None)) && sign.exists() {
        sleep(PAUSE);
    }
    if fs::remove_file(&sign).is_err() {
        return Ok(true);
    }
    let _ = child.kill();
    let _ = child.wait();
    Ok(false)
}

fn sign(at: &Path) -> io::Result<()> {
    File::options().append(true).open(at)?.write_all(&[1, 1])?;
    fs::remove_file(at)
}

pub fn opened() {
    if SIGN.get().is_some_and(|at| sign(at.as_ref()).is_err()) {
        crash::end();
        gemma::left();
        process::exit(1);
    }
    if let Some(failed) = FAILED.get() {
        spawn(|| judge(|record, _| record.fails(failed)));
    }
}

fn judge(change: impl FnOnce(&mut Record, &Folder)) {
    if let Some(home) = Home::here()
        && let Some(me) = &home.me
    {
        let _ = home.change(|record| change(record, me));
        let _ = home.greet();
        home.clear();
    }
}

pub fn judged(well: bool) {
    judge(|record, me| {
        if well {
            record.works(me);
        } else {
            record.doubts(me);
        }
    });
}

pub fn resumes() -> bool {
    env::var_os(RESUMES).is_some()
}

pub fn notes() -> Vec<Note> {
    let failed = FAILED.get().map(Folder::version);
    let failed = failed.map(|failed| format!("{} did not start", called(&failed)));
    let said = || Some(SAID.get()?.to_string_lossy().into_owned());
    let why = failed.or_else(said).into_iter();
    why.map(|why| Note::new(why, format!("{} is back.", name())))
        .collect()
}
