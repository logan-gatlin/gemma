use super::{
    key::Key,
    wire::{Memories, Version},
};
use crate::editor::{memory, remembered, revise};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    net::SocketAddr,
    path::PathBuf,
};

pub(super) fn write(path: PathBuf, record: &impl Serialize) -> io::Result<()> {
    let folder = path.parent().unwrap();
    fs::create_dir_all(folder)?;
    let mut draft = tempfile::NamedTempFile::new_in(folder)?;
    serde_json::to_writer(draft.as_file_mut(), record)?;
    draft.as_file().sync_all()?;
    gemma_shared::system::persist(draft, &path)?;
    Ok(())
}

const MACHINES: &str = "machines.json";
const GUESTS: &str = "guests.json";

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Machine {
    pub name: String,
    pub place: SocketAddr,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct Claim {
    pub groups: BTreeSet<String>,
    pub nodes: BTreeSet<String>,
}

impl Claim {
    pub fn covers(&self, other: &Self) -> bool {
        self.groups.contains("") && other.groups.contains("")
            || other.groups.is_subset(&self.groups) && other.nodes.is_subset(&self.nodes)
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct Transfer {
    pub version: Version,
    pub memories: Memories,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct Handoff {
    pub number: u64,
    pub home: Option<Key>,
    pub to: Option<Key>,
    pub invitation: Option<super::watch::Invitation>,
    pub screens: BTreeSet<String>,
}

impl Handoff {
    pub fn select(&mut self, to: Option<Key>) {
        if self.to != to {
            self.number += 1;
            self.to = to;
        }
    }

    pub fn pending(&self) -> bool {
        self.home != self.to
    }

    pub fn staging(&self) -> bool {
        self.pending() && self.to.is_some()
    }

    pub fn confirm(&mut self, number: u64, home: Option<Key>) -> bool {
        if self.number != number || self.to != home {
            return false;
        }
        self.home = home;
        true
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub enum Destination {
    Computer(Key),
    Browser(super::browser::Address),
}

pub type Assignments = BTreeMap<String, BTreeMap<String, Destination>>;

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct Book {
    pub high: u64,
    pub redirect: Option<super::watch::Invitation>,
    pub handoffs: BTreeMap<String, Handoff>,
    pub identities: BTreeMap<String, String>,
    pub machines: BTreeMap<Key, Machine>,
    pub given: BTreeMap<String, Assignments>,
    pub transfers: BTreeMap<Key, BTreeMap<String, Transfer>>,
    pub returned: BTreeMap<String, Transfer>,
    pub owed: BTreeMap<Key, BTreeMap<String, Claim>>,
}

impl Book {
    pub fn identity(&self, file: &str) -> String {
        self.identities
            .get(file)
            .cloned()
            .unwrap_or_else(|| super::wire::hash(file.as_bytes()))
    }

    pub fn read() -> Result<Self, String> {
        let file = memory(MACHINES).ok_or("There is no folder for computer settings.")?;
        gemma_shared::record(&file)
            .map_err(|e| format!("The computer settings could not be read. {e}"))
    }

    pub fn change(change: impl FnOnce(&mut Self)) -> Result<(), String> {
        let file = memory(MACHINES).ok_or("There is no folder for computer settings.")?;
        let failure =
            |error: std::io::Error| format!("The computer settings could not be saved. {error}");
        fs::create_dir_all(file.parent().unwrap()).map_err(failure)?;
        let writing = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(file.with_extension("lock"))
            .map_err(failure)?;
        writing.lock().map_err(failure)?;
        let mut book = Self::read()?;
        let old = book.clone();
        change(&mut book);
        book.given.retain(|_, given| !given.is_empty());
        book.owed.values_mut().for_each(|owed| {
            owed.retain(|_, claim| !claim.groups.is_empty());
        });
        book.owed.retain(|_, owed| !owed.is_empty());
        if old != book {
            write(file, &book).map_err(failure)?;
        }
        Ok(())
    }

    pub fn owes(&self, project: &str) -> impl Iterator<Item = (Key, &Claim)> {
        let owed = self.owed.iter();
        owed.filter_map(move |(key, owed)| Some((*key, owed.get(project)?)))
    }
}

type Guests = BTreeMap<Key, String>;

pub fn guests() -> Guests {
    memory(GUESTS).map_or_else(Guests::default, |file| remembered(&file))
}

pub fn admit(key: Key, name: &str) -> bool {
    let known = memory(GUESTS).map(|file| {
        revise(&file, |guests: &mut Guests| {
            guests.insert(key, name.to_owned());
        })
    });
    matches!(known, Some(Ok(())))
}

pub fn dismiss(key: Key) -> std::io::Result<()> {
    let Some(file) = memory(GUESTS) else {
        return Ok(());
    };
    revise(&file, |guests: &mut Guests| drop(guests.remove(&key)))
}

pub fn forget() -> std::io::Result<Vec<String>> {
    let known = guests();
    if let Some(file) = memory(GUESTS) {
        revise(&file, Guests::clear)?;
    }
    Ok(known.into_values().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_selected_move_can_retire_the_last_confirmed_home() {
        let (b, c) = (Key([1; 32]), Key([2; 32]));
        let mut show = Handoff::default();
        show.select(Some(b));
        let pending = serde_json::to_string(&show).unwrap();
        let mut show: Handoff = serde_json::from_str(&pending).unwrap();
        assert_eq!(show.home, None);
        assert!(show.confirm(1, Some(b)));
        show.select(Some(c));
        assert_eq!(show.home, Some(b));
        assert!(!show.confirm(2, None));
        show.select(None);
        assert!(!show.confirm(2, Some(c)));
        assert_eq!(show.home, Some(b));
        assert!(show.confirm(3, None));
        assert!(!show.pending());
    }
}
