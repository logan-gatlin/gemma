use crate::{SHIPPED, bun_command, libraries};
use gemma_shared::{Real as _, Stamp, record, system};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    fs,
    io::{self, Write as _},
    path::{Path, PathBuf},
    process::Command,
    sync::{Mutex, MutexGuard, PoisonError},
    time::SystemTime,
};
use tempfile::NamedTempFile;

pub const LIST: &str = "trusted.json";
pub const ASKS: &str =
    "This project comes from another computer. Open it in Gemma once and press Start there.";

const QUARTER: u64 = 15 * 60;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
struct Place {
    folder: PathBuf,
    id: String,
    files: BTreeSet<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ai: Option<bool>,
}

static HERE: Mutex<Vec<Place>> = Mutex::new(vec![]);

fn here() -> MutexGuard<'static, Vec<Place>> {
    HERE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn real(path: &Path) -> PathBuf {
    let whole = || Some(path.parent()?.real().ok()?.join(path.file_name()?));
    (path.real().ok())
        .or_else(whole)
        .unwrap_or_else(|| path.to_owned())
}

pub fn identity(folder: &Path) -> Option<String> {
    let file = Stamp::of(folder)?.number();
    let born = fs::metadata(folder).ok()?.created().ok();
    let born = born.and_then(|born| born.duration_since(SystemTime::UNIX_EPOCH).ok());
    let born = born.unwrap_or_default();
    let (seconds, rest) = (born.as_secs(), born.subsec_nanos());
    Some(match system::renumbered(folder) {
        Some(place) => format!("{place} {}.{rest:09}", seconds % QUARTER),
        None => format!("{file} {seconds}.{rest:09}"),
    })
}

impl Place {
    fn is(&self, folder: &Path, id: &str) -> bool {
        self.id == id && (!id.ends_with(" 0.000000000") || self.folder == folder)
    }

    fn file(folder: &Path, file: &Path) -> PathBuf {
        file.strip_prefix(folder).unwrap_or(file).to_owned()
    }
}

fn own(path: &Path) -> bool {
    let inside = |folder: PathBuf| path.starts_with(real(&folder));
    let homes = [dirs::cache_dir(), dirs::data_local_dir()];
    let made = homes.into_iter().flatten().map(|dir| dir.join("gemma"));
    let shipped = libraries().map(Path::to_owned);
    made.chain(shipped).any(inside)
        || !SHIPPED && {
            let checkout = Path::new(env!("CARGO_MANIFEST_DIR"));
            let home = dirs::home_dir().filter(|home| home.starts_with(checkout));
            [checkout.to_owned(), checkout.join("target")]
                .into_iter()
                .any(inside)
                && !home.is_some_and(inside)
        }
}

pub fn kept(name: &str) -> Option<PathBuf> {
    if !SHIPPED && std::env::var_os("CARGO_MANIFEST_DIR").is_some() {
        let own = format!("target/{}-{name}", std::process::id());
        return Some(Path::new(env!("CARGO_MANIFEST_DIR")).join(own));
    }
    let folder = dirs::state_dir().or_else(dirs::data_local_dir)?;
    Some(folder.join("gemma").join(name))
}

fn list() -> Option<PathBuf> {
    kept(LIST)
}

fn places() -> Vec<Place> {
    let kept = list().and_then(|list| record::<Vec<Place>>(&list).ok());
    let mut places = kept.unwrap_or_default();
    places.extend(here().iter().cloned());
    places
}

fn holds(folder: &Path, allows: impl Fn(&Place) -> bool) -> bool {
    identity(folder).is_some_and(|id| {
        let mut places = places().into_iter();
        places.any(|place| place.is(folder, &id) && allows(&place))
    })
}

pub fn runs(root: &Path) -> bool {
    let root = real(root);
    own(&root) || holds(&root, |place| !place.files.is_empty())
}

pub fn opens(file: &Path, root: &Path) -> bool {
    let (file, root) = (real(file), real(root));
    let named = Place::file(&root, &file);
    own(&root) && own(&file) || holds(&root, |place| place.files.contains(&named))
}

pub fn bun(root: &Path) -> Result<Command, String> {
    check(root)?;
    let mut command = bun_command();
    command.current_dir(root);
    Ok(command)
}

pub fn check(root: &Path) -> Result<(), String> {
    runs(root).then_some(()).ok_or_else(|| ASKS.into())
}

fn write(change: impl Fn(&mut Vec<Place>)) -> io::Result<()> {
    let list = list().ok_or(io::ErrorKind::NotFound)?;
    let folder = list.parent().unwrap_or(&list);
    fs::create_dir_all(folder)?;
    let lock = fs::File::create(list.with_extension("lock"))?;
    lock.lock()?;
    let (old, mut new) = match record::<Vec<Place>>(&list) {
        Ok(old) => (old.clone(), old),
        Err(error) if fs::read(&list).is_err() => return Err(io::Error::other(error)),
        Err(_) => {
            fs::rename(&list, list.with_extension("damaged.json"))?;
            (vec![], here().clone())
        }
    };
    change(&mut new);
    if new != old {
        let mut file = NamedTempFile::new_in(folder)?;
        file.write_all(&serde_json::to_vec_pretty(&new)?)?;
        system::persist(file, &list)?;
    }
    Ok(())
}

fn revise(change: impl Fn(&mut Vec<Place>)) {
    change(&mut here());
    if let Err(error) = write(change) {
        eprintln!("Gemma could not keep which projects may run: {error}");
    }
}

pub fn allow(file: &Path, root: &Path) {
    let (file, root) = (real(file), real(root));
    let Some(id) = identity(&root).filter(|_| !own(&root) || !own(&file)) else {
        return;
    };
    update(&root, &id, |place| {
        place.files.insert(Place::file(&root, &file));
    });
}

pub fn ai(root: &Path) -> Option<bool> {
    let root = real(root);
    let id = identity(&root)?;
    places().iter().find(|place| place.is(&root, &id))?.ai
}

pub fn answer_ai(root: &Path, answer: Option<bool>) {
    let root = real(root);
    if let Some(id) = identity(&root) {
        update(&root, &id, |place| place.ai = answer);
    }
}

fn update(root: &Path, id: &str, change: impl Fn(&mut Place)) {
    revise(|places| {
        places.retain(|place| place.folder != root || place.is(root, id));
        let at = places.iter().position(|place| place.is(root, id));
        let at = at.unwrap_or_else(|| {
            places.push(Place {
                folder: root.to_owned(),
                id: id.to_owned(),
                files: BTreeSet::new(),
                ai: None,
            });
            places.len() - 1
        });
        root.clone_into(&mut places[at].folder);
        change(&mut places[at]);
    });
}

pub fn follow(from: &Path, to: &Path) {
    revise(|places| {
        for place in places {
            let files = std::mem::take(&mut place.files).into_iter();
            let folder = crate::project::moved(&place.folder, from, to);
            let files = files.map(|file| {
                let file = crate::project::moved(&place.folder.join(file), from, to);
                Place::file(&folder, &file)
            });
            place.files = files.collect();
            if folder != place.folder {
                place.id = identity(&folder).unwrap_or(std::mem::take(&mut place.id));
                place.folder = folder;
            }
        }
    });
}

pub fn forget(folder: &Path) {
    revise(|places| places.retain(|place| place.folder != folder));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_permission_belongs_to_a_place_on_this_computer() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path().join("one");
        let file = root.join("workspace.json");
        let fill = |root: &Path| {
            fs::create_dir_all(root).unwrap();
            fs::write(root.join("workspace.json"), "{}").unwrap();
            fs::write(root.join("other.json"), "{}").unwrap();
        };
        fill(&root);
        assert!(!opens(&file, &root) && !runs(&root) && bun(&root).is_err());
        answer_ai(&root, Some(true));
        assert!(!runs(&root));
        allow(&file, &root);
        assert!(opens(&file, &root) && bun(&root).is_ok());
        assert!(!opens(&root.join("other.json"), &root));

        here().clear();
        assert!(opens(&file, &root));
        let moved = folder.path().join("two");
        fs::rename(&root, &moved).unwrap();
        assert!(opens(&moved.join("workspace.json"), &moved));
        assert_eq!(ai(&moved), Some(true));

        fill(&root);
        for name in [LIST.to_owned(), format!("gemma/{LIST}")] {
            let own = root.join(name);
            fs::create_dir_all(own.parent().unwrap()).unwrap();
            fs::copy(list().unwrap(), own).unwrap();
        }
        assert!(!opens(&file, &root) && !runs(&root));
        assert_eq!(ai(&root), None);
        let named = Path::new("../one/workspace.json");
        assert!(!opens(&moved.join(named), &moved));
    }
}
