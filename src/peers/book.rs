use super::{
    key::Key,
    wire::{Memories, Version},
};
use crate::editor::{memory, remembered, revise};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    net::SocketAddr,
};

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
        other.groups.is_subset(&self.groups)
            && (self.groups.contains("") && other.groups.contains("")
                || other.nodes.is_subset(&self.nodes))
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct Transfer {
    pub version: Version,
    pub memories: Memories,
}

pub type Assignments = BTreeMap<String, BTreeMap<String, Key>>;

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Book {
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

    pub fn read() -> Self {
        memory(MACHINES).map_or_else(Self::default, |file| remembered(&file))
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
        revise(&file, |book: &mut Self| {
            change(book);
            book.given.retain(|_, given| !given.is_empty());
            book.owed.values_mut().for_each(|owed| {
                owed.retain(|_, claim| !claim.groups.is_empty());
            });
            book.owed.retain(|_, owed| !owed.is_empty());
        })
        .map_err(failure)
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

pub fn forget() -> std::io::Result<Vec<String>> {
    let known = guests();
    if let Some(file) = memory(GUESTS) {
        revise(&file, Guests::clear)?;
    }
    Ok(known.into_values().collect())
}
