use super::home::{Home, own};
use crate::editor::{FULL, stage};
use ed25519_dalek::{Signature, VerifyingKey};
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use lzma_rust2::XzReader;
use semver::Version;
use serde::Deserialize;
use sha2::{Digest as _, Sha256};
use std::{
    collections::BTreeMap,
    env,
    fs::{self, File, TryLockError},
    io::{self, BufRead as _, BufReader},
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    thread,
    time::{Duration, Instant},
};

const SITE: &str = "https://gemma.logan.md";
const SYSTEM: &str = "linux-x86_64";
const KEY: &str = include_str!("key.json");
const TURN: &str = "turn";
const LETTER: u64 = 1 << 16;
const ROOM: u64 = 6;
const SOON: Duration = Duration::from_secs(20);
const OFTEN: Duration = Duration::from_hours(6);
const AGAIN: Duration = Duration::from_mins(30);
const TICK: Duration = Duration::from_secs(3);
const TRIAL: Duration = Duration::from_mins(2);

#[derive(Clone, Debug, PartialEq)]
pub struct Next {
    pub version: Version,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum News {
    Looking,
    Newest,
    Loading(Next, f32),
    Ready(Next),
    Later(Next),
    Trouble(String),
}

#[derive(Deserialize)]
struct Letter {
    version: String,
    name: String,
    files: BTreeMap<String, Parcel>,
}

#[derive(Deserialize)]
struct Parcel {
    file: String,
    size: u64,
    sha256: String,
    signature: String,
}

fn bytes<const N: usize>(text: &str) -> Option<[u8; N]> {
    let (pairs, []) = text.as_bytes().as_chunks::<2>() else {
        return None;
    };
    let byte = |pair: &[u8; 2]| u8::from_str_radix(str::from_utf8(pair).ok()?, 16).ok();
    let bytes: Option<Vec<_>> = pairs.iter().map(byte).collect();
    bytes?.try_into().ok()
}

fn opened(letter: &[u8], key: &str, own: &Version) -> Result<Option<(Next, Parcel)>, ()> {
    let mut letter: Letter = serde_json::from_slice(letter).map_err(drop)?;
    let version: Version = letter.version.parse().map_err(drop)?;
    let Some(parcel) = letter.files.remove(SYSTEM) else {
        return Ok(None);
    };
    let Parcel { size, sha256, .. } = &parcel;
    let name = letter.name;
    let said = format!("{version} {name} {SYSTEM} {size} {sha256}");
    let key = bytes(key).and_then(|key| VerifyingKey::from_bytes(&key).ok());
    let signature = bytes(&parcel.signature).map(|bytes| Signature::from_bytes(&bytes));
    let (key, signature) = key.zip(signature).ok_or(())?;
    key.verify_strict(said.as_bytes(), &signature)
        .map_err(drop)?;
    Ok((version > *own).then_some((Next { version, name }, parcel)))
}

fn begin(mut command: Command) -> io::Result<Child> {
    #[cfg(target_os = "linux")]
    unsafe {
        use std::os::unix::process::CommandExt as _;
        command.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
            Ok(())
        });
    }
    command.stdin(Stdio::null()).stdout(Stdio::null()).spawn()
}

fn fetch(url: &str, path: &Path, most: u64, mut watch: impl FnMut() -> bool) -> io::Result<()> {
    let mut fetch = gemma::bun_command();
    fetch.args(["-e", include_str!("fetch.js"), url]);
    fetch.arg(path).arg(most.to_string()).stderr(Stdio::piped());
    let mut fetch = begin(fetch)?;
    loop {
        if let Some(end) = fetch.try_wait()? {
            if end.success() {
                return Ok(());
            }
            let said = fetch.stderr.take().map(io::read_to_string);
            let said = said.transpose()?.unwrap_or_default();
            return Err(match said.trim() {
                "ENOSPC" | "EDQUOT" => io::ErrorKind::StorageFull.into(),
                said => io::Error::new(io::ErrorKind::NotConnected, said),
            });
        }
        if !watch() {
            fetch.kill()?;
            fetch.wait()?;
            return Err(io::ErrorKind::Interrupted.into());
        }
        thread::sleep(Duration::from_millis(250));
    }
}

fn is_whole(path: &Path, parcel: &Parcel) -> bool {
    let print = || {
        let mut hash = Sha256::new();
        let mut file = BufReader::with_capacity(1 << 20, File::open(path)?);
        loop {
            let read = file.fill_buf()?.len();
            if read == 0 {
                return io::Result::Ok(hash.finalize());
            }
            hash.update(file.buffer());
            file.consume(read);
        }
    };
    let size = path.metadata().map(|file| file.len());
    size.is_ok_and(|size| size == parcel.size)
        && print().is_ok_and(|print| bytes(&parcel.sha256) == Some(print.into()))
}

fn unpack(home: &Home, path: &Path, version: &Version) -> io::Result<()> {
    let work = stage(&home.loading())?;
    let file = XzReader::new(BufReader::new(File::open(path)?), true);
    tar::Archive::new(file).unpack(&work)?;
    let folder = fs::read_dir(&work)?
        .next()
        .ok_or(io::ErrorKind::InvalidData)??;
    let program = folder.path().join("program");
    home.write_down(&program);
    let _lock = home.lock()?;
    home.take(&program, version)
}

fn works(program: &Path) -> io::Result<bool> {
    let mut trial = Command::new(program);
    trial.arg("kinds").stderr(Stdio::null());
    let mut trial = begin(trial)?;
    let late = Instant::now() + TRIAL;
    while Instant::now() < late {
        if let Some(end) = trial.try_wait()? {
            return Ok(end.success());
        }
        thread::sleep(Duration::from_millis(100));
    }
    trial.kill()?;
    trial.wait()?;
    Ok(false)
}

fn room(folder: &Path) -> Option<u64> {
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::ffi::OsStrExt as _;
        let folder = std::ffi::CString::new(folder.as_os_str().as_bytes()).ok()?;
        let mut room = std::mem::MaybeUninit::<libc::statvfs>::uninit();
        let done = unsafe { libc::statvfs(folder.as_ptr(), room.as_mut_ptr()) };
        let room = (done == 0).then(|| unsafe { room.assume_init() })?;
        Some(room.f_bavail * room.f_frsize)
    }
    #[cfg(not(target_os = "linux"))]
    None
}

struct Trouble {
    said: String,
    again: Duration,
}

fn silent(_: io::Error) -> Trouble {
    let site = SITE.trim_start_matches("https://");
    Trouble {
        said: format!("{site} does not answer."),
        again: AGAIN,
    }
}

fn local(error: io::Error) -> Trouble {
    let said = match error.kind() {
        io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => {
            "Gemma may not write into its own folder".into()
        }
        _ => crate::editor::plain(error).to_string(),
    };
    let again = if said == FULL { OFTEN } else { AGAIN };
    Trouble {
        said: format!("{}.", said.trim_end_matches('.')),
        again,
    }
}

fn wrong() -> Trouble {
    Trouble {
        said: "The new version arrived damaged.".into(),
        again: AGAIN,
    }
}

fn wait_for_calm() {
    while gemma_shared::performing() {
        thread::sleep(TICK);
    }
}

fn look(home: &Home, asked: bool, tell: &dyn Fn(News)) -> Result<Option<Next>, Trouble> {
    tell(News::Looking);
    let site = env::var("GEMMA_SITE").unwrap_or_else(|_| SITE.into());
    let letter = tempfile::NamedTempFile::new().map_err(local)?;
    let url = format!("{site}/latest.json");
    fetch(&url, letter.path(), LETTER, || true).map_err(silent)?;
    let letter = fs::read(letter.path()).map_err(local)?;
    let found = opened(&letter, KEY.trim().trim_matches('"'), &own()).map_err(|()| wrong())?;
    let Some((next, parcel)) = found else {
        return Ok(None);
    };
    let part = home.loading().join(&parcel.sha256);
    let report = || {
        tell(part.metadata().map_or(News::Looking, |part| {
            News::Loading(next.clone(), part.len() as f32 / parcel.size as f32)
        }));
    };
    let url = format!("{site}{}", parcel.file);
    prepare(home, &next, asked, &report, || {
        load(home, &url, &next.version, &parcel, &report)
    })?;
    Ok(Some(next))
}

fn prepare(
    home: &Home,
    Next { version, name }: &Next,
    asked: bool,
    report: &dyn Fn(),
    load: impl FnOnce() -> Result<(), Trouble>,
) -> Result<(), Trouble> {
    fs::create_dir_all(home.loading()).map_err(local)?;
    let turn = File::create(home.loading().join(TURN)).map_err(local)?;
    while matches!(turn.try_lock(), Err(TryLockError::WouldBlock)) {
        report();
        thread::sleep(TICK);
    }
    if home.refused().as_ref() == Some(version) {
        if !asked {
            let _lock = home.lock().map_err(local)?;
            home.tidy(None);
            return Err(unfit(name));
        }
        home.forgive().map_err(local)?;
    }
    let program = home.program(version);
    if !program.exists() {
        load()?;
    }
    let held = File::open(&program).map_err(local)?;
    let _ = held.lock_shared();
    let tried = home.tried(version).exists() || {
        wait_for_calm();
        works(&program).unwrap_or(false)
    };
    let _lock = home.lock().map_err(local)?;
    if !tried {
        drop(held);
        home.refuse(version).map_err(local)?;
        home.tidy(None);
        return Err(unfit(name));
    }
    fs::write(home.tried(version), "").map_err(local)?;
    home.tidy(Some(version));
    Ok(())
}

fn load(
    home: &Home,
    url: &str,
    version: &Version,
    parcel: &Parcel,
    report: &dyn Fn(),
) -> Result<(), Trouble> {
    let place = home.loading();
    let part = place.join(&parcel.sha256);
    let have = || part.metadata().map_or(0, |part| part.len());
    for old in fs::read_dir(&place).map_err(local)?.flatten() {
        let path = old.path();
        if path != part && old.file_name() != TURN {
            let _ = fs::remove_dir_all(&path).or_else(|_| fs::remove_file(path));
        }
    }
    let done = loop {
        if room(&place).is_some_and(|room| room + have() < ROOM * parcel.size) {
            break Err(local(io::ErrorKind::StorageFull.into()));
        }
        if have() >= parcel.size {
            break Ok(());
        }
        wait_for_calm();
        let calm = || {
            report();
            !gemma_shared::performing()
        };
        match fetch(url, &part, parcel.size, calm) {
            Ok(()) => break Ok(()),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) if error.kind() == io::ErrorKind::StorageFull => break Err(local(error)),
            Err(error) => return Err(silent(error)),
        }
    };
    let done = done.and_then(|()| {
        if !is_whole(&part, parcel) {
            return Err(wrong());
        }
        wait_for_calm();
        unpack(home, &part, version).map_err(local)
    });
    let _ = fs::remove_file(&part);
    done
}

fn unfit(name: &str) -> Trouble {
    Trouble {
        said: format!("{name} does not run on this computer."),
        again: OFTEN,
    }
}

fn step_back() {
    #[cfg(target_os = "linux")]
    unsafe {
        const PROCESS: i32 = 1;
        const IDLE: i32 = 3 << 13;
        libc::nice(10);
        libc::syscall(libc::SYS_ioprio_set, PROCESS, 0, IDLE);
    }
}

fn watch(home: &Home, orders: &Receiver<()>, news: &UnboundedSender<News>) {
    step_back();
    let tell = |news_: News| drop(news.unbounded_send(news_));
    let (mut ready, mut calm) = (None::<Next>, true);
    let gone = |ready: &mut Option<Next>| {
        let gone = ready.take_if(|next| !home.program(&next.version).exists());
        if gone.is_some() {
            tell(News::Newest);
        }
        gone.is_some()
    };
    let mut due = Instant::now() + SOON;
    loop {
        let wait = due.saturating_duration_since(Instant::now());
        let wait = if ready.is_some() {
            wait.min(TICK)
        } else {
            wait
        };
        let asked = match orders.recv_timeout(wait) {
            Ok(()) => true,
            Err(RecvTimeoutError::Timeout) => false,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        if !asked && Instant::now() < due {
            if gone(&mut ready) {
                due = Instant::now();
            } else if let Some(next) = &ready
                && calm == gemma_shared::performing()
            {
                calm = !calm;
                let next = next.clone();
                tell(if calm {
                    News::Ready(next)
                } else {
                    News::Later(next)
                });
            }
            continue;
        }
        let again = match look(home, asked, &tell) {
            Ok(None) => {
                ready = None;
                tell(News::Newest);
                OFTEN
            }
            Ok(Some(next)) => {
                calm = !gemma_shared::performing();
                ready = Some(next.clone());
                tell(if calm {
                    News::Ready(next)
                } else {
                    News::Later(next)
                });
                OFTEN
            }
            Err(Trouble { said, again }) => {
                gone(&mut ready);
                tell(match (&ready, asked) {
                    (Some(next), false) if calm => News::Ready(next.clone()),
                    (Some(next), false) => News::Later(next.clone()),
                    _ => News::Trouble(said),
                });
                again
            }
        };
        due = Instant::now() + again;
    }
}

pub fn start() -> Option<(Sender<()>, UnboundedReceiver<News>)> {
    let home = Home::here()?;
    let ((order, orders), (tell, news)) = (channel(), unbounded());
    let thread = thread::Builder::new().name("gemma-update".into());
    let work = move || watch(&home, &orders, &tell);
    thread.spawn(work).ok()?;
    Some((order, news))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer as _, SigningKey};
    use serde_json::json;
    use std::os::unix::fs::symlink;

    #[test]
    fn a_refused_version_that_works_when_asked_again_stays() {
        let folder = tempfile::tempdir().unwrap();
        let home = Home(folder.path().to_owned());
        let next = Next {
            version: Version::new(9, 0, 0),
            name: "Dacite".into(),
        };
        let look = |asked, program: &str| {
            let load = || {
                fs::create_dir(home.place(&next.version)).unwrap();
                symlink(program, home.program(&next.version)).unwrap();
                Ok(())
            };
            prepare(&home, &next, asked, &|| (), load).is_ok()
        };
        let looks = [
            (false, "/bin/false"),
            (false, "/bin/true"),
            (true, "/bin/true"),
            (false, "/bin/false"),
        ];
        let offered = looks.map(|(asked, program)| {
            let offered = look(asked, program);
            assert_eq!(home.program(&next.version).exists(), offered);
            offered
        });
        assert_eq!(offered, [false, false, true, true]);
    }

    #[test]
    fn only_a_newer_version_signed_for_this_system_is_taken() {
        let hex = |bytes: &[u8]| bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
        let key = SigningKey::from_bytes(&[7; 32]);
        let public = hex(key.verifying_key().as_bytes());
        let print = hex(&Sha256::digest(b"gemma"));
        let letter = |version: &str, said: String| {
            let signature = hex(&key.sign(said.as_bytes()).to_bytes());
            let parcel = json!({"file": "/a", "size": 5, "sha256": print, "signature": signature});
            let files = json!({ SYSTEM: parcel });
            json!({"version": version, "name": "Dacite", "files": files}).to_string()
        };
        let said = |version: &str, system: &str| format!("{version} Dacite {system} 5 {print}");
        let open = |letter: String, own: &str| {
            let found = opened(letter.as_bytes(), &public, &own.parse().unwrap());
            found.map(|found| found.map(|(next, _)| next.version.to_string()))
        };
        let good = letter("0.0.3", said("0.0.3", SYSTEM));
        assert_eq!(open(good.clone(), "0.0.2"), Ok(Some("0.0.3".into())));
        assert_eq!(open(good.clone(), "0.0.3"), Ok(None));
        assert_eq!(open(good, "0.0.10"), Ok(None));
        for wrong in [said("0.0.2", SYSTEM), said("0.0.3", "linux-aarch64")] {
            assert_eq!(open(letter("0.0.3", wrong), "0.0.1"), Err(()));
        }
    }
}
