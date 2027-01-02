use super::{
    called,
    home::Home,
    needs::told,
    record::{Record, own},
};
use crate::settings::{self, Updates};
use ed25519_dalek::{Signature, VerifyingKey};
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use gemma_shared::system;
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

const SITE: &str = "https://logan.md/gemma";
const KEY: &str = include_str!("key.json");
const TURN: &str = "turn";
const LETTER: u64 = 1 << 16;
const ROOM: u64 = 6;
const SOON: Duration = Duration::from_secs(20);
const OFTEN: Duration = Duration::from_mins(30);
const TICK: Duration = Duration::from_secs(3);
const TRIAL: Duration = Duration::from_mins(2);

pub enum Order {
    Look,
    Again,
    Load,
}

#[derive(Clone, Debug, PartialEq)]
pub enum News {
    Looking,
    Newest,
    There(Version),
    Loading(Version, f32),
    Ready(Version),
    Later(Version),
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

fn kind() -> String {
    format!("{}-{}", env::consts::OS, env::consts::ARCH)
}

fn bytes<const N: usize>(text: &str) -> Option<[u8; N]> {
    let (pairs, []) = text.as_bytes().as_chunks::<2>() else {
        return None;
    };
    let byte = |pair: &[u8; 2]| u8::from_str_radix(str::from_utf8(pair).ok()?, 16).ok();
    let bytes: Option<Vec<_>> = pairs.iter().map(byte).collect();
    bytes?.try_into().ok()
}

fn opened(letter: &[u8], key: &str, known: &Version) -> Result<Option<(Version, Parcel)>, ()> {
    let mut letter: Letter = serde_json::from_slice(letter).map_err(drop)?;
    let version: Version = letter.version.parse().map_err(drop)?;
    let Some(parcel) = letter.files.remove(&kind()) else {
        return Ok(None);
    };
    let Parcel { size, sha256, .. } = &parcel;
    let name = letter.name;
    let said = format!("{version} {name} {} {size} {sha256}", kind());
    let key = bytes(key).and_then(|key| VerifyingKey::from_bytes(&key).ok());
    let signature = bytes(&parcel.signature).map(|bytes| Signature::from_bytes(&bytes));
    let (key, signature) = key.zip(signature).ok_or(())?;
    key.verify_strict(said.as_bytes(), &signature)
        .map_err(drop)?;
    Ok((version > *known).then_some((version, parcel)))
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
    fetch.arg(gemma::script("fetch.js").map_err(io::Error::other)?);
    fetch.arg(url);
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
                "size" | "416" => io::ErrorKind::InvalidData.into(),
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

fn unpack(path: &Path, to: &Path) -> io::Result<()> {
    let file = XzReader::new(BufReader::new(File::open(path)?), true);
    tar::Archive::new(file).unpack(to)?;
    let whole = fs::read_dir(to)?
        .next()
        .ok_or(io::ErrorKind::InvalidData)??;
    for part in fs::read_dir(whole.path().join("program"))? {
        let part = part?;
        fs::rename(part.path(), to.join(part.file_name()))?;
    }
    fs::remove_dir_all(whole.path())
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

struct Trouble(String);

fn silent(_: io::Error) -> Trouble {
    let site = SITE.trim_start_matches("https://");
    Trouble(format!("{site} does not answer."))
}

fn local(error: io::Error) -> Trouble {
    Trouble(match error.kind() {
        io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => {
            "Gemma may not write into its own folder.".into()
        }
        _ => told(error),
    })
}

fn wrong() -> Trouble {
    Trouble("The new version arrived damaged.".into())
}

fn unfit(version: &Version) -> Trouble {
    let name = called(version);
    Trouble(format!("{name} does not run well on this computer."))
}

fn known(home: &Home) -> Result<Version, Trouble> {
    let record = home.record().ok_or(io::ErrorKind::NotFound);
    let record = record.map_err(|kind| local(kind.into()))?;
    Ok(record.opens().version().max(own()))
}

enum Found {
    Nothing,
    There(Version),
    Cut,
}

fn look(home: &Home, loads: bool, tell: &dyn Fn(News)) -> Result<Found, Trouble> {
    tell(News::Looking);
    let site = env::var("GEMMA_SITE").unwrap_or_else(|_| SITE.into());
    let letter = tempfile::NamedTempFile::new().map_err(local)?;
    let url = format!("{site}/latest.json");
    fetch(&url, letter.path(), LETTER, || true).map_err(silent)?;
    let letter = fs::read(letter.path()).map_err(local)?;
    let key = KEY.trim().trim_matches('"');
    let found = opened(&letter, key, &known(home)?).map_err(|()| wrong())?;
    let Some((version, parcel)) = found else {
        return Ok(Found::Nothing);
    };
    let refused = |what: &str| home.record().is_some_and(|record| record.refuses(what));
    if !loads && !refused(&version.to_string()) {
        return Ok(Found::There(version));
    }
    tell(News::There(version.clone()));
    let part = home.loading().join(&parcel.sha256);
    let report = || {
        tell(part.metadata().map_or(News::Looking, |part| {
            News::Loading(version.clone(), part.len() as f32 / parcel.size as f32)
        }));
    };
    let number = version.to_string();
    fs::create_dir_all(home.loading()).map_err(local)?;
    let turn = File::create(home.loading().join(TURN)).map_err(local)?;
    while matches!(turn.try_lock(), Err(TryLockError::WouldBlock)) {
        report();
        thread::sleep(TICK);
    }
    if version <= known(home)? {
        return Ok(Found::Nothing);
    }
    if refused(&number) {
        return Err(unfit(&version));
    }
    if refused(&parcel.sha256) {
        return Err(wrong());
    }
    let full = |error: io::Error| {
        if error.kind() == io::ErrorKind::StorageFull {
            let _ = fs::remove_file(&part);
        }
        local(error)
    };
    for old in fs::read_dir(home.loading()).map_err(local)?.flatten() {
        if old.path() != part && old.file_name() != TURN {
            let _ = fs::remove_file(old.path());
        }
    }
    let have = part.metadata().map_or(0, |part| part.len());
    if system::room(&home.folder).is_some_and(|room| room + have < ROOM * parcel.size) {
        return Err(full(io::ErrorKind::StorageFull.into()));
    }
    if have < parcel.size {
        let url = format!("{site}{}", parcel.file);
        let calm = || {
            report();
            !gemma_shared::performing()
        };
        if let Err(error) = fetch(&url, &part, parcel.size, calm) {
            match error.kind() {
                io::ErrorKind::Interrupted => return Ok(Found::Cut),
                io::ErrorKind::StorageFull => return Err(full(error)),
                io::ErrorKind::InvalidData => {}
                _ => return Err(silent(error)),
            }
        }
    }
    if !is_whole(&part, &parcel) {
        let _ = fs::remove_file(&part);
        if have == 0 {
            home.change(|record| record.refuse(&parcel.sha256))
                .map_err(local)?;
        }
        return Err(wrong());
    }
    let fresh = home.fresh(&version, |to| unpack(&part, to));
    let (folder, _held) = fresh.map_err(full)?;
    let works = works(&home.program(&folder)).unwrap_or(false);
    home.change(|record| {
        if works {
            record.stage(&folder);
        } else {
            record.refuse(&number);
        }
    })
    .map_err(local)?;
    let _ = fs::remove_file(&part);
    if works {
        Ok(Found::Nothing)
    } else {
        Err(unfit(&version))
    }
}

fn watch(home: &Home, orders: &Receiver<Order>, news: &UnboundedSender<News>) {
    system::step_back(10);
    system::spare_disk();
    let tell = |news_: News| drop(news.unbounded_send(news_));
    let (mut found, mut last) = (None, None);
    let mut due = Instant::now() + SOON;
    let (mut asked, mut loads) = (false, false);
    loop {
        match orders.recv_timeout(TICK) {
            Ok(order) => {
                if matches!(order, Order::Again) {
                    let _ = home.change(Record::forgive);
                }
                asked = true;
                loads |= matches!(order, Order::Load);
                last = None;
                due = Instant::now();
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        let calm = !gemma_shared::performing();
        let way = settings::updates();
        let looks = asked || way != Updates::Manual;
        if calm && looks && Instant::now() >= due {
            found = Some(match look(home, loads || way == Updates::Install, &tell) {
                Ok(Found::Cut) => continue,
                Ok(Found::Nothing) => News::Newest,
                Ok(Found::There(version)) => News::There(version),
                Err(Trouble(said)) => News::Trouble(said),
            });
            (asked, loads) = (false, false);
            home.clear();
            last = None;
            due = Instant::now() + OFTEN;
        }
        let newer = home.record().and_then(|record| record.newer());
        let now = match (newer, &found) {
            (Some(next), _) if calm => News::Ready(next),
            (Some(next), _) => News::Later(next),
            (None, Some(news)) => news.clone(),
            (None, None) => continue,
        };
        if last.as_ref() != Some(&now) {
            last = Some(now.clone());
            tell(now);
        }
    }
}

pub fn start() -> Option<(Sender<Order>, UnboundedReceiver<News>)> {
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

    #[test]
    fn only_a_newer_version_signed_for_this_system_is_taken() {
        let hex = |bytes: &[u8]| bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
        let key = SigningKey::from_bytes(&[7; 32]);
        let public = hex(key.verifying_key().as_bytes());
        let print = hex(&Sha256::digest(b"gemma"));
        let letter = |version: &str, said: String| {
            let signature = hex(&key.sign(said.as_bytes()).to_bytes());
            let parcel = json!({"file": "/a", "size": 5, "sha256": print, "signature": signature});
            let files = json!({ kind(): parcel });
            json!({"version": version, "name": "Dacite", "files": files}).to_string()
        };
        let said = |version: &str, system: &str| format!("{version} Dacite {system} 5 {print}");
        let open = |letter: String, own: &str| {
            let found = opened(letter.as_bytes(), &public, &own.parse().unwrap());
            found.map(|found| found.map(|(version, _)| version.to_string()))
        };
        let good = letter("0.0.3", said("0.0.3", &kind()));
        assert_eq!(open(good.clone(), "0.0.2"), Ok(Some("0.0.3".into())));
        assert_eq!(open(good.clone(), "0.0.3"), Ok(None));
        assert_eq!(open(good, "0.0.10"), Ok(None));
        for wrong in [said("0.0.2", &kind()), said("0.0.3", "linux-aarch64")] {
            assert_eq!(open(letter("0.0.3", wrong), "0.0.1"), Err(()));
        }
    }
}
