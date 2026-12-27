use super::{
    full,
    needs::{Note, missing, told},
    record::{Folder, Record, own, version_in},
};
use crate::{editor::unshare, keeping::recordings};
use gemma::SHIPPED;
use gemma_shared::{Real as _, system};
use gemma_start::{PROGRAM, SHOWS, running};
use semver::Version;
use std::{
    env,
    fs::{self, File, TryLockError},
    io::{self, Write as _},
    path::{Path, PathBuf},
    sync::OnceLock,
    thread::sleep,
    time::{Duration, Instant},
};

const CURRENT: &str = "current";
const RECORD: &str = "versions";
const LOCK: &str = ".lock";
const LOADING: &str = ".loading";
const FRESH_LINK: &str = ".current";
const FRESH_RECORD: &str = "versions.fresh";
const PATIENCE: Duration = Duration::from_secs(3);
const INSTALLS: bool = SHIPPED && cfg!(target_os = "linux");

#[derive(Clone)]
pub struct Home {
    pub folder: PathBuf,
    pub me: Option<Folder>,
}

fn beside() -> io::Result<PathBuf> {
    let program = env::current_exe()?;
    Ok(program.parent().unwrap_or(&program).to_owned())
}

impl Home {
    fn usual() -> io::Result<Self> {
        let folder = dirs::data_dir().ok_or(io::ErrorKind::NotFound)?;
        let folder = folder.join("gemma");
        let me = beside().ok().filter(|_| SHIPPED).and_then(|me| {
            let here = folder.real().ok()? == me.parent()?;
            let name = me.file_name()?.to_str().filter(|_| here)?;
            version_in(name).map(|_| Folder(name.to_owned()))
        });
        Ok(Self { folder, me })
    }

    pub fn here() -> Option<Self> {
        Self::usual().ok().filter(|home| home.me.is_some())
    }

    pub fn loading(&self) -> PathBuf {
        self.folder.join(LOADING)
    }

    pub fn program(&self, folder: &Folder) -> PathBuf {
        self.folder.join(&folder.0).join(PROGRAM)
    }

    fn stands(&self, folder: &Folder) -> bool {
        let program = self.program(folder).metadata();
        program.is_ok_and(|program| system::runs(&program))
    }

    fn read(&self) -> Option<Record> {
        let text = fs::read(self.folder.join(RECORD)).ok()?;
        let mut record: Record = serde_json::from_slice(&text).ok()?;
        for named in [&mut record.before, &mut record.next] {
            named.take_if(|folder| !self.stands(folder));
        }
        self.stands(&record.current).then_some(record)
    }

    pub fn record(&self) -> Option<Record> {
        self.read().or_else(|| self.me.clone().map(Record::new))
    }

    pub fn change(&self, change: impl FnOnce(&mut Record)) -> io::Result<()> {
        let _lock = self.lock()?;
        let mut record = self.record().ok_or(io::ErrorKind::NotFound)?;
        change(&mut record);
        write_whole(&self.folder.join(RECORD), &serde_json::to_vec(&record)?)?;
        let (door, fresh) = (self.folder.join(CURRENT), self.folder.join(FRESH_LINK));
        if !self.leads(&record.current) {
            gone(fs::remove_file(&fresh))?;
            system::link(&record.current.0, &fresh)?;
            fs::rename(fresh, door)?;
        }
        File::open(&self.folder)?.sync_all()
    }

    fn leads(&self, to: &Folder) -> bool {
        let door = fs::read_link(self.folder.join(CURRENT));
        door.is_ok_and(|door| door.as_os_str() == &*to.0)
    }

    fn lock(&self) -> io::Result<File> {
        let file = File::create(self.folder.join(LOCK))?;
        let late = Instant::now() + PATIENCE;
        loop {
            match file.try_lock() {
                Ok(()) => return Ok(file),
                Err(TryLockError::WouldBlock) if Instant::now() < late => {
                    sleep(Duration::from_millis(20));
                }
                Err(error) => return Err(error.into()),
            }
        }
    }

    pub fn hold(&self, folder: &Folder) -> Option<File> {
        let held = File::open(self.folder.join(&folder.0)).ok()?;
        held.try_lock_shared().ok()?;
        self.stands(folder).then_some(held)
    }

    pub fn fresh(
        &self,
        version: &Version,
        fill: impl FnOnce(&Path) -> io::Result<()>,
    ) -> io::Result<(Folder, File)> {
        let place = tempfile::Builder::new()
            .prefix(&format!("v{version}-"))
            .tempdir_in(&self.folder)?;
        let held = File::open(&place)?;
        held.try_lock_shared()?;
        fill(place.path())?;
        system::write_down(place.path())?;
        let place = place.keep();
        let name = place.file_name().unwrap().to_string_lossy();
        Ok((Folder(name.into_owned()), held))
    }

    fn folders(&self) -> impl Iterator<Item = (Folder, PathBuf)> {
        let entries = fs::read_dir(&self.folder).into_iter().flatten().flatten();
        entries.filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            version_in(&name).map(|_| (Folder(name), entry.path()))
        })
    }

    pub fn clear(&self) {
        let idle = |folder: &Folder| {
            let record = self.read();
            !self.leads(folder) && record.is_some_and(|record| !record.names(folder))
        };
        for (folder, path) in self.folders() {
            if idle(&folder)
                && let Ok(alone) = File::open(&path)
                && alone.try_lock().is_ok()
                && idle(&folder)
            {
                let _ = fs::remove_dir_all(path);
            }
        }
    }

    fn opens(&self) -> String {
        self.folder
            .join(CURRENT)
            .join(PROGRAM)
            .display()
            .to_string()
    }

    fn is_ours(&self, path: &Path) -> bool {
        match fs::read_link(path) {
            Ok(link) => link == self.folder.join(CURRENT).join(PROGRAM),
            Err(_) => fs::read_to_string(path).is_ok_and(|text| text.contains(&menu_line(self))),
        }
    }

    fn leave(&self) -> io::Result<Removal> {
        let mut alone = vec![];
        for (_, path) in self.folders() {
            let folder = File::open(path)?;
            if folder.try_lock().is_err() {
                return Ok(Removal::Open);
            }
            alone.push(folder);
        }
        let shows = dirs::cache_dir().map(|cache| cache.join("gemma").join(SHOWS));
        if let Some(name) = shows.and_then(|shows| running(&shows)) {
            return Ok(Removal::Shows(name));
        }
        for path in signs().into_iter().flatten() {
            if self.is_ours(&path) || path.extension().is_some_and(|kind| kind == "svg") {
                gone(fs::remove_file(path))?;
            }
        }
        for folder in [dirs::cache_dir(), dirs::state_dir()] {
            let folder = folder.map(|folder| folder.join("gemma"));
            folder.map_or(Ok(()), |folder| gone(fs::remove_dir_all(folder)))?;
        }
        unshare(&self.folder);
        for file in [CURRENT, RECORD, FRESH_LINK, FRESH_RECORD, LOCK] {
            gone(fs::remove_file(self.folder.join(file)))?;
        }
        for (_, path) in self.folders() {
            fs::remove_dir_all(path)?;
        }
        gone(fs::remove_dir_all(self.loading()))?;
        let _ = recordings().and_then(fs::remove_dir);
        let _ = fs::remove_dir(&self.folder);
        Ok(Removal::Done)
    }

    pub fn greet(&self) -> io::Result<()> {
        let _lock = self.lock()?;
        let [entry, icon, link] = signs().ok_or(io::ErrorKind::NotFound)?;
        for path in [&entry, &icon, &link] {
            fs::create_dir_all(path.parent().unwrap())?;
        }
        if self.is_ours(&entry) || !entry.exists() {
            write_whole(&entry, menu(self).as_bytes())?;
        }
        write_whole(&icon, include_bytes!("../../assets/icon.svg"))?;
        if let Err(error) = link.symlink_metadata() {
            if error.kind() != io::ErrorKind::NotFound {
                return Err(error);
            }
            system::link(self.opens(), link)?;
        }
        Ok(())
    }
}

fn signs() -> Option<[PathBuf; 3]> {
    let data = dirs::data_dir()?;
    Some([
        data.join("applications/gemma.desktop"),
        data.join("icons/hicolor/scalable/apps/gemma.svg"),
        dirs::executable_dir()?.join(PROGRAM),
    ])
}

fn menu_line(home: &Home) -> String {
    let mut quoted = String::new();
    for sign in home.opens().chars() {
        match sign {
            '"' | '`' | '$' => quoted.extend(['\\', '\\', sign]),
            '\\' => quoted.push_str(r"\\\\"),
            '%' => quoted.push_str("%%"),
            _ => quoted.push(sign),
        }
    }
    format!("Exec=\"{quoted}\"")
}

fn menu(home: &Home) -> String {
    let opens = menu_line(home);
    format!(
        "[Desktop Entry]\nType=Application\nName=Gemma\n{opens}\nIcon=gemma\nTerminal=false\n\
        Categories=Graphics;AudioVideo;\nStartupWMClass=gemma\nActions=Remove;\n\n\
        [Desktop Action Remove]\nName=Remove Gemma\n{opens} remove\n"
    )
}

fn write_whole(path: &Path, text: &[u8]) -> io::Result<()> {
    if fs::read(path).is_ok_and(|old| old == text) {
        return Ok(());
    }
    let fresh = path.with_extension("fresh");
    let mut file = File::create(&fresh)?;
    file.write_all(text)?;
    file.sync_all()?;
    fs::rename(fresh, path)
}

pub fn hold() {
    static HELD: OnceLock<[Option<File>; 2]> = OnceLock::new();
    if SHIPPED {
        HELD.get_or_init(|| {
            [env::current_exe(), beside()].map(|path| {
                let held = path.and_then(File::open).ok()?;
                held.try_lock_shared().ok().map(|()| held)
            })
        });
    }
}

fn copy(from: &Path, to: &Path) -> io::Result<()> {
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let (kind, from) = (entry.file_type()?, entry.path());
        let to = to.join(entry.file_name());
        if kind.is_dir() {
            fs::create_dir(&to)?;
            copy(&from, &to)?;
        } else if kind.is_symlink() {
            system::link(fs::read_link(&from)?, to)?;
        } else {
            fs::copy(from, to)?;
        }
    }
    Ok(())
}

fn settle() -> io::Result<()> {
    let mut home = Home::usual()?;
    fs::create_dir_all(&home.folder)?;
    let mut _held = None;
    if home.me.is_none() {
        let from = beside()?;
        let (fresh, held) = home.fresh(&own(), |to| copy(&from, to))?;
        (home.me, _held) = (Some(fresh), Some(held));
    }
    home.change(|record| {
        record.forgive(&own().to_string());
        home.me.iter().for_each(|me| record.put(me));
    })?;
    home.clear();
    home.greet()
}

pub fn install() -> (bool, [String; 2]) {
    let failed = |why: String| (false, ["Gemma could not be installed".into(), why]);
    if !INSTALLS {
        return failed("This copy runs where it is.".into());
    }
    if let Err(error) = settle() {
        return failed(told(error));
    }
    let mut notes: Vec<_> = missing().iter().map(Note::to_string).collect();
    let [_, _, link] = signs().unwrap();
    let link = dirs::home_dir()
        .and_then(|own| Some(format!("~/{}", link.strip_prefix(own).ok()?.display())))
        .unwrap_or_else(|| link.display().to_string());
    notes.push(format!(
        "To remove it, right-click it in the menu, or run {link} remove"
    ));
    let done = format!("{} is installed. It is in the menu.", full());
    (true, [done, notes.join("\n\n")])
}

pub fn licenses() -> Option<PathBuf> {
    let folder = beside().ok()?.join("licenses");
    folder.is_dir().then_some(folder)
}

pub enum Removal {
    Done,
    Open,
    Shows(String),
    Failed(String),
}

impl Removal {
    pub fn said(self) -> [String; 2] {
        match self {
            Self::Done => ["Gemma is removed", "Your projects are still there."].map(Into::into),
            Self::Open => ["Gemma is open", "Close it first."].map(Into::into),
            Self::Shows(name) => [
                format!("{name} is open"),
                "It was exported from Gemma and uses its files. Close it first.".into(),
            ],
            Self::Failed(why) => ["Gemma could not be removed".into(), why],
        }
    }
}

pub fn remove() -> Removal {
    let removal = Home::usual().and_then(|home| home.leave());
    removal.unwrap_or_else(|error| Removal::Failed(told(error)))
}

fn gone(done: io::Result<()>) -> io::Result<()> {
    done.or_else(|error| match error.kind() {
        io::ErrorKind::NotFound => Ok(()),
        _ => Err(error),
    })
}

#[test]
fn a_folder_goes_only_when_nothing_names_or_runs_it() {
    let folder = tempfile::tempdir().unwrap();
    let mut home = Home {
        folder: folder.path().to_owned(),
        me: None,
    };
    let make = |patch| {
        let fill = |at: &Path| fs::copy("/bin/true", at.join(PROGRAM)).map(drop);
        home.fresh(&Version::new(0, 0, patch), fill).unwrap()
    };
    let ((a, _), (b, runs), (c, _), (d, _)) = (make(1), make(2), make(3), make(4));
    home.clear();
    let there = |home: &Home| [&a, &b, &c, &d].map(|one| home.program(one).exists());
    assert_eq!(there(&home), [true; 4]);

    home.me = Some(a.clone());
    let works = |folder| {
        home.change(|record| {
            record.stage(folder);
            record.works(folder);
        })
        .unwrap();
        home.clear();
        there(&home)
    };
    home.change(|record| record.stage(&d)).unwrap();
    home.clear();
    assert_eq!(there(&home), [true, true, false, true]);
    assert_eq!(works(&a), [true, true, false, true]);
    assert_eq!(works(&d), [true, true, false, true]);
    drop(runs);
    assert_eq!(works(&d), [true, false, false, true]);
    assert!(home.leads(&d));
}
