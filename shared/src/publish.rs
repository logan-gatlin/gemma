use crate::{Stamp, Wary, system};
use serde::{Deserialize, Serialize};
use std::{
    ffi::OsString,
    fs::{self, File},
    io::{self, ErrorKind, Write as _},
    path::{Path, PathBuf},
};
use tempfile::{Builder, NamedTempFile, PathPersistError, TempDir, TempPath};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Taken {
    Replace,
    Swap(Stamp),
    Refuse,
    Next,
}

impl Taken {
    pub fn agreed(old: Option<Stamp>) -> Self {
        old.map_or(Self::Refuse, Self::Swap)
    }

    fn place(
        &self,
        made: &Path,
        goal: &Path,
        known: Option<Stamp>,
    ) -> io::Result<(PathBuf, Option<String>)> {
        let approved = match self {
            Self::Next => return Ok((beside(made, goal, 1, known)?, None)),
            Self::Replace => Stamp::entry(goal).ok(),
            Self::Swap(shown) => Some(shown.clone()),
            Self::Refuse => None,
        };
        let open = known.is_some();
        if known.is_some_and(|stamp| !stamp.is_at(made)) {
            return Err(ErrorKind::NotFound.into());
        }
        let said = install(made, goal, approved.as_ref(), open)?;
        Ok((goal.to_owned(), said))
    }

    pub fn publish_open(
        &self,
        file: &File,
        made: &Path,
        goal: &Path,
    ) -> io::Result<(PathBuf, Option<String>)> {
        file.sync_all()?;
        self.place(made, goal, Some(Stamp::opened(file)?))
    }
}

pub fn put(
    made: TempPath,
    goal: &Path,
    taken: &Taken,
) -> Result<(PathBuf, Option<String>), PathPersistError> {
    hand(made, false, |made| taken.place(made, goal, None))
}

pub fn publish(
    made: TempPath,
    goal: &Path,
    approved: Option<&Stamp>,
) -> Result<Option<String>, PathPersistError> {
    hand(made, false, |made| install(made, goal, approved, false))
}

fn install(
    made: &Path,
    goal: &Path,
    approved: Option<&Stamp>,
    open: bool,
) -> io::Result<Option<String>> {
    if let Some(approved) = approved {
        let swap: fn(&Path, &Path) -> io::Result<Option<PathBuf>> = if cfg!(windows) && open {
            |_, _| Ok(None)
        } else {
            system::exchange
        };
        match replace(made, goal, approved, swap) {
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            done => return done,
        }
    }
    system::put(made, goal).map(|()| None)
}

pub fn publish_beside(made: TempPath, goal: &Path) -> Result<PathBuf, PathPersistError> {
    hand(made, false, |made| beside(made, goal, 1, None))
}

pub fn publish_folder(made: TempDir, goal: &Path) -> io::Result<()> {
    system::settle(made.path())?;
    let path = made.keep();
    system::put(&path, goal).inspect_err(|_| _ = fs::remove_dir_all(path))
}

fn hand<T>(
    mut made: TempPath,
    synced: bool,
    place: impl FnOnce(&Path) -> io::Result<T>,
) -> Result<T, PathPersistError> {
    let sync = if synced {
        Ok(())
    } else {
        system::settle(&made)
    };
    let draft = sync.and_then(|()| Stamp::entry(&made));
    let draft = match draft {
        Ok(draft) => draft,
        Err(error) => return Err(PathPersistError { error, path: made }),
    };
    made.disable_cleanup(true);
    place(&made).map_err(|mut error| {
        if Stamp::entry(&made).is_ok_and(|now| now.same_file(&draft)) {
            made.disable_cleanup(false);
        } else {
            error = io::Error::other(format!("{error}. Check {}.", made.display()));
        }
        PathPersistError { error, path: made }
    })
}

#[derive(Default)]
pub struct Sequence {
    files: Vec<(TempPath, PathBuf, Option<Stamp>)>,
    #[cfg(target_os = "linux")]
    volume: Option<File>,
}

impl Sequence {
    pub fn stage(
        &mut self,
        mut file: NamedTempFile,
        bytes: &[u8],
        goal: PathBuf,
        approved: Option<Stamp>,
    ) -> io::Result<()> {
        #[cfg(target_os = "linux")]
        if self.files.is_empty() {
            self.volume = Some(file.as_file().try_clone()?);
        } else if self.files[0].0.parent() != file.path().parent() {
            self.volume = None;
        }
        Wary(&mut file).write_all(bytes)?;
        self.files.push((file.into_temp_path(), goal, approved));
        Ok(())
    }

    pub fn finish(self) -> io::Result<impl Iterator<Item = (PathBuf, io::Result<Option<String>>)>> {
        #[cfg(target_os = "linux")]
        let synced = self
            .volume
            .as_ref()
            .is_some_and(|volume| system::sync_volume(volume).is_ok());
        #[cfg(not(target_os = "linux"))]
        let synced = false;
        Ok(self.files.into_iter().map(move |(file, goal, approved)| {
            let done = hand(file, synced, |made| {
                install(made, &goal, approved.as_ref(), false)
            });
            (goal, done.map_err(io::Error::from))
        }))
    }
}

fn replace(
    made: &Path,
    goal: &Path,
    approved: &Stamp,
    swap: impl Fn(&Path, &Path) -> io::Result<Option<PathBuf>>,
) -> io::Result<Option<String>> {
    if &Stamp::entry(goal)? != approved {
        return Err(ErrorKind::AlreadyExists.into());
    }
    if let Some(old) = swap(made, goal)? {
        let said = retire(&old, goal, approved);
        #[cfg(windows)]
        if let Some(folder) = old.parent() {
            let _ = fs::remove_dir(folder);
        }
        return Ok(said);
    }
    let mut old = twin(goal)?;
    let known = Stamp::entry(&old)?;
    if !Stamp::entry(goal)?.same_version(approved) {
        return Err(ErrorKind::AlreadyExists.into());
    }
    system::rename(made, goal)?;
    old.disable_cleanup(true);
    Ok(retire(&old, goal, &known))
}

fn twin(file: &Path) -> io::Result<TempPath> {
    let (mut name, folder) = (Builder::new(), file.parent().unwrap_or(file));
    name.prefix(".gemma-");
    if let Ok(link) = name.make_in(folder, |at| fs::hard_link(file, at)) {
        return Ok(link.into_temp_path());
    }
    if !fs::symlink_metadata(file)?.is_file() {
        return Err(ErrorKind::Unsupported.into());
    }
    let mut copy = name.tempfile_in(folder)?;
    io::copy(&mut File::open(file)?, &mut copy)?;
    copy.as_file().sync_all()?;
    Ok(copy.into_temp_path())
}

fn retire(old: &Path, goal: &Path, known: &Stamp) -> Option<String> {
    let absolute = std::path::absolute(goal);
    let goal = absolute.as_deref().unwrap_or(goal);
    let name = goal.display();
    if Stamp::entry(old).is_ok_and(|old| old.same_version(known)) {
        let left = system::remove(old).err()?;
        let old = old.display();
        return Some(format!(
            "{name} is saved. The one before it is still in {old}: {left}."
        ));
    }
    Some(match beside(old, goal, 2, None) {
        Ok(place) => format!(
            "Another program had just written {name}. That one is now {}.",
            place.display()
        ),
        Err(e) => format!(
            "{name} is saved. The other file is still in {}: {e}.",
            old.display()
        ),
    })
}

fn beside(made: &Path, goal: &Path, first: usize, known: Option<Stamp>) -> io::Result<PathBuf> {
    for name in numbered(goal, true).skip(first - 1) {
        let place = goal.with_file_name(name);
        if known.as_ref().is_some_and(|stamp| !stamp.is_at(made)) {
            return Err(ErrorKind::NotFound.into());
        }
        match system::put(made, &place) {
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            done => return done.map(|()| place),
        }
    }
    unreachable!()
}

pub fn numbered(path: &Path, has_ending: bool) -> impl Iterator<Item = OsString> {
    let stem = if has_ending {
        path.file_stem()
    } else {
        path.file_name()
    };
    let ending = path.extension().filter(|_| has_ending);
    (1..).map(move |number| {
        let mut name = stem.unwrap_or_default().to_owned();
        if number > 1 {
            name.push(format!(" {number}"));
        }
        if let Some(ending) = ending {
            name.push(".");
            name.push(ending);
        }
        name
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, text: &str) -> TempPath {
        fs::write(path, text).unwrap();
        TempPath::try_from_path(path).unwrap()
    }

    fn read(path: &Path) -> String {
        fs::read_to_string(path).unwrap()
    }

    #[test]
    fn a_file_gives_way_only_to_the_one_who_was_shown_it_and_is_never_lost() {
        let folder = tempfile::tempdir().unwrap();
        let [made, goal, second] =
            ["made", "goal.txt", "goal 2.txt"].map(|n| folder.path().join(n));
        let count = || fs::read_dir(folder.path()).unwrap().count();
        fs::write(&goal, "old").unwrap();
        let shown = Stamp::entry(&goal).unwrap();
        let failure = publish(write(&made, "new"), &goal, None).unwrap_err();
        assert_eq!(failure.error.kind(), ErrorKind::AlreadyExists);
        assert_eq!(publish(failure.path, &goal, Some(&shown)).unwrap(), None);
        assert_eq!((read(&goal), count()), ("new".into(), 1));

        let failure = publish(write(&made, "newer"), &goal, Some(&shown)).unwrap_err();
        assert_eq!(failure.error.kind(), ErrorKind::AlreadyExists);
        assert_eq!(read(&goal), "new");
        assert_eq!(publish_beside(failure.path, &goal).unwrap(), second);
        fs::remove_file(&second).unwrap();

        type Swap = fn(&Path, &Path) -> io::Result<Option<PathBuf>>;
        for swap in [system::exchange as Swap, |_, _| Ok(None)] {
            let shown = Stamp::entry(&goal).unwrap();
            let late = |made: &Path, goal: &Path| {
                fs::write(goal, "theirs")?;
                swap(made, goal)
            };
            let made = write(&made, "ours");
            match replace(&made, &goal, &shown, late) {
                Ok(said) => {
                    assert!(said.unwrap().contains(second.to_str().unwrap()));
                    assert_eq!([&goal, &second].map(|path| read(path)), ["ours", "theirs"]);
                    fs::remove_file(&second).unwrap();
                }
                Err(error) => {
                    assert_eq!(error.kind(), ErrorKind::AlreadyExists);
                    assert_eq!([&*made, &goal].map(read), ["ours", "theirs"]);
                }
            }
            let shown = Stamp::entry(&goal).unwrap();
            let made = write(&made, "again");
            assert_eq!(replace(&made, &goal, &shown, swap).unwrap(), None);
            assert_eq!((read(&goal), count()), ("again".into(), 1));
        }

        fs::remove_file(&goal).unwrap();
        assert_eq!(
            publish(write(&made, "late"), &goal, Some(&shown)).unwrap(),
            None
        );
        assert_eq!((read(&goal), count()), ("late".into(), 1));
    }

    #[cfg(unix)]
    #[test]
    fn what_was_shown_is_the_link_and_not_the_file_that_it_leads_to() {
        let folder = tempfile::tempdir().unwrap();
        let [made, goal, far] = ["made", "goal", "far"].map(|name| folder.path().join(name));
        fs::write(&far, "far").unwrap();
        system::link("far", &goal).unwrap();
        let shown = Stamp::entry(&goal).unwrap();
        fs::remove_file(&goal).unwrap();
        system::link("far", &goal).unwrap();
        let failure = publish(write(&made, "new"), &goal, Some(&shown)).unwrap_err();
        assert_eq!(failure.error.kind(), ErrorKind::AlreadyExists);
        let shown = Stamp::entry(&goal).unwrap();
        publish(failure.path, &goal, Some(&shown)).unwrap();
        assert_eq!([&goal, &far].map(|path| read(path)), ["new", "far"]);
    }

    #[test]
    fn a_sequence_keeps_the_originals_until_it_finishes_and_respects_late_edits() {
        let folder = tempfile::tempdir().unwrap();
        let goals = ["one", "two"].map(|n| folder.path().join(n));
        let mut sequence = Sequence::default();
        for goal in &goals {
            fs::write(goal, "old").unwrap();
            let shown = Stamp::entry(goal).unwrap();
            let draft = NamedTempFile::new_in(folder.path()).unwrap();
            sequence
                .stage(draft, b"new", goal.clone(), Some(shown))
                .unwrap();
            assert_eq!(read(goal), "old");
        }
        fs::write(&goals[1], "late edit").unwrap();
        let mut placed = sequence.finish().unwrap();
        assert!(placed.next().unwrap().1.is_ok());
        assert_eq!(
            placed.next().unwrap().1.unwrap_err().kind(),
            ErrorKind::AlreadyExists
        );
        assert_eq!(
            goals.each_ref().map(|path| read(path)),
            ["new", "late edit"]
        );
    }
}
