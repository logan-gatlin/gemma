use super::{VERSION, full, needs};
use crate::editor::{plain, stage};
use gemma::SHIPPED;
use semver::Version;
use std::{
    env,
    fs::{self, File, TryLockError},
    io,
    os::unix::{fs::symlink, process::CommandExt as _},
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
};

const PROGRAM: &str = "gemma";
const CURRENT: &str = "current";
const LOCK: &str = ".lock";
const LOADING: &str = ".loading";
const REFUSED: &str = ".refused";
const STAGE: &str = ".gemma-";

#[derive(Clone)]
pub struct Home(PathBuf);

pub fn own() -> Version {
    VERSION.parse().unwrap()
}

fn beside() -> io::Result<PathBuf> {
    let program = env::current_exe()?;
    Ok(program.parent().unwrap_or(&program).to_owned())
}

fn unlocked(program: &Path) -> bool {
    File::open(program).is_ok_and(|file| !matches!(file.try_lock(), Err(TryLockError::WouldBlock)))
}

impl Home {
    pub fn usual() -> io::Result<Self> {
        let folder = dirs::data_dir().ok_or(io::ErrorKind::NotFound)?;
        Ok(Self(folder.join("gemma")))
    }

    pub fn here() -> Option<Self> {
        let home = Self::usual().ok().filter(|_| SHIPPED)?;
        let around = beside().ok()?.parent()?.to_owned();
        (home.0.canonicalize().ok()? == around).then_some(home)
    }

    pub fn folder(&self) -> &Path {
        &self.0
    }

    pub fn loading(&self) -> PathBuf {
        self.0.join(LOADING)
    }

    pub fn place(&self, version: &Version) -> PathBuf {
        self.0.join(version.to_string())
    }

    pub fn program(&self, version: &Version) -> PathBuf {
        self.place(version).join(PROGRAM)
    }

    pub fn current(&self) -> Option<Version> {
        let version = fs::read_link(self.0.join(CURRENT)).ok()?;
        version.to_str()?.parse().ok()
    }

    pub fn tried(&self, version: &Version) -> PathBuf {
        self.place(version).join("tried")
    }

    pub fn refused(&self) -> Option<Version> {
        let version = fs::read_to_string(self.0.join(REFUSED)).ok()?;
        version.parse().ok()
    }

    pub fn refuse(&self, version: &Version) -> io::Result<()> {
        fs::write(self.0.join(REFUSED), version.to_string())
    }

    pub fn turn_to(&self, version: &Version) -> io::Result<()> {
        let fresh = self.0.join(format!("{STAGE}{}", std::process::id()));
        let _ = fs::remove_file(&fresh);
        symlink(version.to_string(), &fresh)?;
        fs::rename(fresh, self.0.join(CURRENT))
    }

    pub fn lock(&self) -> io::Result<File> {
        fs::create_dir_all(&self.0)?;
        let file = File::create(self.0.join(LOCK))?;
        file.lock()?;
        Ok(file)
    }

    fn versions(&self) -> Vec<Version> {
        let names = fs::read_dir(&self.0).into_iter().flatten().flatten();
        let versions = names.filter_map(|entry| entry.file_name().to_str()?.parse().ok());
        versions.collect()
    }

    pub fn tidy(&self, keep: &[&Version]) {
        for version in self.versions() {
            if !keep.contains(&&version) && unlocked(&self.program(&version)) {
                let _ = self.discard(&self.place(&version));
            }
        }
        for entry in fs::read_dir(&self.0).into_iter().flatten().flatten() {
            if entry.file_name().to_string_lossy().starts_with(STAGE) {
                let path = entry.path();
                let _ = fs::remove_dir_all(&path).or_else(|_| fs::remove_file(path));
            }
        }
    }

    fn discard(&self, folder: &Path) -> io::Result<()> {
        let gone = stage(&self.0)?;
        fs::rename(folder, gone.path().join(PROGRAM))
    }

    pub fn take(&self, folder: &Path, version: &Version) -> io::Result<()> {
        #[cfg(target_os = "linux")]
        if let Ok(whole) = File::open(folder) {
            use std::os::fd::AsRawFd as _;
            unsafe { libc::syncfs(whole.as_raw_fd()) };
        }
        let place = self.place(version);
        if place.exists() {
            self.discard(&place)?;
        }
        fs::rename(folder, place)
    }

    fn opens(&self) -> String {
        self.0.join(CURRENT).join(PROGRAM).display().to_string()
    }

    fn is_ours(&self, path: &Path) -> bool {
        match fs::read_link(path) {
            Ok(link) => link.starts_with(&self.0),
            Err(_) => fs::read_to_string(path).is_ok_and(|text| text.contains(&menu_line(self))),
        }
    }

    pub fn greet(&self) -> io::Result<()> {
        let [entry, icon, link] = signs().ok_or(io::ErrorKind::NotFound)?;
        for path in [&entry, &icon, &link] {
            fs::create_dir_all(path.parent().unwrap())?;
        }
        if self.is_ours(&entry) || !entry.exists() {
            fs::write(&entry, menu(self))?;
        }
        fs::write(icon, include_bytes!("../../assets/icon.svg"))?;
        if self.is_ours(&link) || link.symlink_metadata().is_err() {
            let _ = fs::remove_file(&link);
            symlink(self.opens(), link)?;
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

pub fn hold() {
    static HELD: OnceLock<File> = OnceLock::new();
    if SHIPPED
        && let Ok(program) = env::current_exe().and_then(File::open)
        && program.try_lock_shared().is_ok()
    {
        let _ = HELD.set(program);
    }
}

fn copy(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let (kind, from) = (entry.file_type()?, entry.path());
        let to = to.join(entry.file_name());
        if kind.is_dir() {
            copy(&from, &to)?;
        } else if kind.is_symlink() {
            symlink(fs::read_link(&from)?, to)?;
        } else {
            fs::copy(from, to)?;
        }
    }
    Ok(())
}

fn bring(again: bool) -> io::Result<Home> {
    let (home, own) = (Home::usual()?, own());
    let _lock = home.lock()?;
    let known = home.current();
    if known.as_ref().is_none_or(|known| *known <= own) {
        let program = home.program(&own);
        let wanted = !program.exists() || again && unlocked(&program);
        if Home::here().is_none() && wanted {
            let fresh = stage(home.folder())?;
            let fresh = fresh.path().join(PROGRAM);
            copy(&beside()?, &fresh).and_then(|()| home.take(&fresh, &own))?;
        }
        home.turn_to(&own)?;
        home.tidy(&[&own]);
    }
    home.greet()?;
    Ok(home)
}

pub fn settle_in() {
    if !SHIPPED || Home::here().is_some() {
        return;
    }
    match bring(false) {
        Ok(home) => {
            let missing = needs::missing();
            if !missing.is_empty() {
                needs::say(&missing.join("\n\n"));
            }
            let error = Command::new(home.opens()).exec();
            say_trouble(error);
        }
        Err(error) => say_trouble(error),
    }
}

fn say_trouble(error: io::Error) {
    needs::say(&format!(
        "Gemma could not be installed. {}.",
        plain(error).to_string().trim_end_matches('.')
    ));
}

pub fn install() -> i32 {
    if !SHIPPED {
        needs::say("Only a finished Gemma can be installed.");
        return 1;
    }
    let home = match bring(true) {
        Ok(home) => home,
        Err(error) => {
            say_trouble(error);
            return 1;
        }
    };
    let version = home.current().unwrap_or_else(own);
    let mut told = vec![format!("{} is installed. It is in the menu.", full())];
    if version != own() {
        told[0] = format!("Gemma {version} is installed already. It is newer than {VERSION}.");
    }
    told.extend(needs::missing());
    let [_, _, link] = signs().unwrap();
    let link = link.display().to_string();
    let link =
        match dirs::home_dir().and_then(|own| Some(link.strip_prefix(own.to_str()?)?.to_owned())) {
            Some(link) => format!("~{link}"),
            None => link,
        };
    told.push(format!(
        "To remove it, right-click it in the menu, or run {link} remove"
    ));
    needs::say(&told.join("\n\n"));
    0
}

pub fn licenses() -> Option<PathBuf> {
    let folder = beside().ok()?.join("licenses");
    folder.is_dir().then_some(folder)
}

pub fn remove() -> i32 {
    let done = Home::usual().and_then(|home| {
        let versions = home.versions();
        let mut programs = versions.iter().map(|version| home.program(version));
        if programs.any(|program| program.exists() && !unlocked(&program)) {
            needs::say("Gemma is open. Close it first.");
            return Ok(false);
        }
        if !needs::agreed("Remove Gemma? Your projects stay in the Documents folder.") {
            return Ok(false);
        }
        let lock = home.lock()?;
        for path in signs().into_iter().flatten() {
            if home.is_ours(&path) || path.extension().is_some_and(|kind| kind == "svg") {
                fs::remove_file(path)?;
            }
        }
        for folder in [dirs::cache_dir(), dirs::state_dir()] {
            let folder = folder.map(|folder| folder.join("gemma"));
            folder.map_or(Ok(()), |folder| gone(fs::remove_dir_all(folder)))?;
        }
        gone(fs::remove_file(home.folder().join(CURRENT)))?;
        for version in versions {
            fs::remove_dir_all(home.place(&version))?;
        }
        home.tidy(&[]);
        gone(fs::remove_dir_all(home.loading()))?;
        gone(fs::remove_file(home.folder().join(REFUSED)))?;
        fs::remove_file(home.folder().join(LOCK))?;
        drop(lock);
        let _ = fs::remove_dir(home.folder());
        Ok(true)
    });
    match done {
        Ok(true) => needs::say("Gemma is removed. Your projects are still there."),
        Ok(false) => return 1,
        Err(error) => {
            needs::say(&format!("Gemma could not be removed. {}", plain(error)));
            return 1;
        }
    }
    0
}

fn gone(done: io::Result<()>) -> io::Result<()> {
    done.or_else(|error| match error.kind() {
        io::ErrorKind::NotFound => Ok(()),
        _ => Err(error),
    })
}
