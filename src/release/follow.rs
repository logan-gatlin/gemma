use super::{
    called,
    crash::{self, Crash, crashed},
    home::Home,
    name,
    needs::{Note, told},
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
const LEFT: &str = "GEMMA_LEFT";
const RESUMES: &str = "GEMMA_RESUMES";
const PATIENCE: Duration = Duration::from_secs(60);
const PAUSE: Duration = Duration::from_millis(100);
const AGAIN: Duration = Duration::from_mins(1);

static THEN: Mutex<Option<(Command, Option<File>)>> = Mutex::new(None);
static SIGN: OnceLock<OsString> = OnceLock::new();
static SAID: OnceLock<OsString> = OnceLock::new();
static BROKEN: OnceLock<Broken> = OnceLock::new();
static TROUBLE: OnceLock<Option<String>> = OnceLock::new();

enum Broken {
    Failed(Folder),
    Left(Folder),
}

impl Broken {
    fn note(&self) -> io::Result<()> {
        judge(|record, me| match self {
            Self::Failed(next) => record.fails(next),
            Self::Left(from) => record.go_back(from, me),
        })?;
        if let Self::Left(from) = self {
            crash::forget(from);
        }
        Ok(())
    }

    fn trouble(&self) -> Option<&'static str> {
        let trouble = TROUBLE.get_or_init(|| self.note().err().map(told));
        trouble.as_deref()
    }
}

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

pub(super) fn back(program: &Path, broken: &Folder, noted: bool) -> Command {
    let mut program = Command::new(program);
    let broken_name = called(&broken.version());
    if noted {
        program.env(BACK, format!("{broken_name} crashed"));
    } else {
        program.env(BACK, format!("{broken_name} may open again"));
        program.env(LEFT, &broken.0);
    }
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
    if let Ok(left) = env::var(LEFT) {
        let _ = BROKEN.set(Broken::Left(Folder(left)));
        unsafe { env::remove_var(LEFT) };
    }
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
            Ok(false) => _ = BROKEN.set(Broken::Failed(next.clone())),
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
    if let Some(broken) = BROKEN.get() {
        spawn(|| {
            let mut noted = broken.trouble().is_none();
            while !noted {
                sleep(AGAIN);
                noted = broken.note().is_ok();
            }
        });
    }
}

fn judge(change: impl FnOnce(&mut Record, &Folder)) -> io::Result<()> {
    if let Some(home) = Home::here()
        && let Some(me) = &home.me
    {
        home.change(|record| change(record, me))?;
        settle(&home);
    }
    Ok(())
}

fn settle(home: &Home) {
    let _ = home.greet();
    home.clear();
}

#[derive(Default)]
struct Verdict {
    well: bool,
    over: bool,
    written: Option<Record>,
}

impl Verdict {
    fn note(&mut self, record: &mut Record, me: &Folder) {
        if self.written.as_ref() == Some(record) {
            return;
        }
        if self.well {
            record.works(me);
        } else {
            self.over = record.doubts(me);
        }
        self.written = Some(record.clone());
    }

    fn save(&mut self, home: &Home, me: &Folder) -> bool {
        if self.written.is_none()
            && let Some(mut record) = home.record()
        {
            self.over = !self.well && record.doubts(me);
        }
        crash::stay(self.over);
        let saved = home.change(|record| self.note(record, me)).is_ok();
        crash::stay(!saved && self.over);
        saved
    }
}

pub fn judged(well: bool) {
    if let Some(home) = Home::here()
        && let Some(me) = home.me.clone()
    {
        judged_at(home, me, well, settle);
    }
}

fn judged_at(home: Home, me: Folder, well: bool, settle: fn(&Home)) {
    static TURN: Mutex<()> = Mutex::new(());
    if !well {
        crash::stay(true);
    }
    spawn(move || {
        let _turn = TURN.lock().unwrap();
        let mut verdict = Verdict {
            well,
            ..Verdict::default()
        };
        while !verdict.save(&home, &me) {
            sleep(AGAIN);
        }
        settle(&home);
    });
}

pub fn resumes() -> bool {
    env::var_os(RESUMES).is_some()
}

pub fn notes() -> Vec<Note> {
    let broken = BROKEN.get();
    let word = match broken {
        Some(Broken::Failed(next)) => Some(format!("{} did not start", called(&next.version()))),
        Some(Broken::Left(from)) => Some(format!("{} crashed", called(&from.version()))),
        None => SAID.get().map(|said| said.to_string_lossy().into_owned()),
    };
    let said = match broken.and_then(Broken::trouble) {
        Some(trouble) => format!(
            "{} is back, but maybe not at the next start, because Gemma cannot save this yet: {trouble}",
            name()
        ),
        None => format!("{} is back.", name()),
    };
    word.map(|word| Note::new(word, said)).into_iter().collect()
}

#[test]
fn a_verdict_that_could_not_be_saved_counts_once() {
    let [old, new] = [1, 2].map(|patch| Folder(format!("v0.0.{patch}-x")));
    let mut record = Record::new(old);
    record.stage(&new);
    for (over, opens) in [(false, true), (true, false)] {
        let mut verdict = Verdict::default();
        let mut lost = record.clone();
        verdict.note(&mut lost, &new);
        for _ in 0..2 {
            verdict.note(&mut record, &new);
        }
        assert_eq!(record, lost);
        assert_eq!((verdict.over, record.opens() == &new), (over, opens));
    }
}

#[cfg(unix)]
#[test]
fn a_second_bad_verdict_outlives_an_end_while_it_cannot_be_saved() {
    let folder = tempfile::tempdir().unwrap();
    let mut home = Home {
        folder: folder.path().join("gemma"),
        me: None,
    };
    let [old, new] = [1, 2].map(|patch| home.sample(patch));
    home.me = Some(old.clone());
    home.change(|record| {
        record.works(&old);
        record.stage(&new);
        record.doubts(&new);
    })
    .unwrap();
    home.me = Some(new.clone());
    let marks = tempfile::tempdir().unwrap();
    crash::open(marks.path(), &new);
    let lock = home.lock().unwrap();
    judged_at(home.clone(), new.clone(), false, |_| {});
    crash::end();
    assert!(crash::left(marks.path(), &new).len() == 1);
    assert_eq!(home.record().unwrap().way_back(&new), Some(&old));
    drop(lock);
}
