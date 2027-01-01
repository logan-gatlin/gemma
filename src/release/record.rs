use super::VERSION;
use semver::Version;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, mem::replace};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Folder(pub String);

pub fn version_in(name: &str) -> Option<Version> {
    let (version, _) = name.strip_prefix('v')?.split_once('-')?;
    version.parse().ok()
}

pub fn own() -> Version {
    VERSION.parse().unwrap()
}

impl Folder {
    pub fn version(&self) -> Version {
        version_in(&self.0).unwrap_or(Version::new(0, 0, 0))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub current: Folder,
    worked: bool,
    pub before: Option<Folder>,
    pub next: Option<Folder>,
    doubted: bool,
    pub left: Option<Folder>,
    refused: BTreeSet<String>,
}

impl Record {
    pub fn new(current: Folder) -> Self {
        Self {
            current,
            worked: false,
            before: None,
            next: None,
            doubted: false,
            left: None,
            refused: BTreeSet::new(),
        }
    }

    pub fn opens(&self) -> &Folder {
        self.next.as_ref().unwrap_or(&self.current)
    }

    pub fn newer(&self) -> Option<Version> {
        Some(self.opens().version()).filter(|version| *version > own())
    }

    pub fn names(&self, folder: &Folder) -> bool {
        let others = [&self.before, &self.next, &self.left];
        self.current == *folder || others.into_iter().flatten().any(|other| other == folder)
    }

    pub fn refuses(&self, what: &str) -> bool {
        self.refused.contains(what)
    }

    pub fn refuse(&mut self, what: &str) {
        self.refused.insert(what.to_owned());
    }

    pub fn forgive(&mut self) {
        self.refused.clear();
    }

    pub fn stage(&mut self, fresh: &Folder) {
        let version = fresh.version();
        if version > self.opens().version() && !self.refuses(&version.to_string()) {
            self.put(fresh);
        }
    }

    pub fn put(&mut self, fresh: &Folder) {
        if self.current != *fresh {
            self.next = Some(fresh.clone());
            self.doubted = false;
        }
    }

    pub fn works(&mut self, folder: &Folder) {
        if let Some(next) = self.next.take_if(|next| next == folder) {
            let old = replace(&mut self.current, next);
            if self.worked {
                self.before = Some(old);
            }
            self.left = None;
        }
        self.worked |= self.current == *folder;
    }

    pub fn fails(&mut self, folder: &Folder) {
        if self.next.take_if(|next| next == folder).is_some() {
            self.refuse(&folder.version().to_string());
        }
    }

    pub fn doubts(&mut self, folder: &Folder) -> bool {
        let over = self.next.as_ref() == Some(folder) && replace(&mut self.doubted, true);
        if over {
            self.fails(folder);
        }
        over
    }

    pub fn way_back(&self, from: &Folder) -> Option<&Folder> {
        if self.next.as_ref() == Some(from) {
            self.worked.then_some(&self.current)
        } else {
            self.before.as_ref().filter(|_| self.current == *from)
        }
    }

    pub fn go_back(&mut self, from: &Folder, to: &Folder) {
        if self.way_back(from) != Some(to) {
            return;
        }
        if self.current == *from {
            self.current = to.clone();
            self.before = None;
        }
        self.next.take_if(|next| next == from);
        self.refuse(&from.version().to_string());
        self.left = Some(from.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folders<const N: usize>(patches: [u64; N]) -> [Folder; N] {
        patches.map(|patch| Folder(format!("v0.0.{patch}-x")))
    }

    fn runs(record: &mut Record, folder: &Folder) {
        record.stage(folder);
        record.works(folder);
    }

    #[test]
    fn a_way_back_is_no_newer_version() {
        let next = own().patch + 1;
        let [old, new] = [Version::new(0, 0, 0), Version::new(0, 0, next)];
        let [old, mine, new] = [old, own(), new].map(|version| Folder(format!("v{version}-x")));
        let mut record = Record::new(mine.clone());
        assert_eq!(record.newer(), None);
        record.stage(&new);
        assert_eq!(record.newer(), Some(new.version()));
        record.put(&old);
        assert_eq!(record.newer(), None);
    }

    #[test]
    fn a_way_back_leads_only_to_what_has_worked() {
        let [a, b, c, d] = folders([1, 2, 3, 4]);
        let mut record = Record::new(a.clone());
        record.stage(&b);
        assert_eq!(record.way_back(&b), None);
        for good in [&a, &b] {
            record.works(good);
        }
        record.stage(&c);
        record.go_back(&c, &b);
        assert!([&a, &b, &c].map(|kept| record.names(kept)) == [true; 3]);
        record.stage(&c);
        assert_eq!((record.opens(), record.way_back(&b)), (&b, Some(&a)));
        record.forgive();
        assert_eq!(record.way_back(&b), Some(&a));

        record.go_back(&b, &a);
        assert_eq!((record.opens(), record.way_back(&a)), (&a, None));
        runs(&mut record, &d);
        assert_eq!(record.way_back(&d), Some(&a));
        assert!(!record.names(&b));
    }

    #[test]
    fn only_what_waits_moves_up_and_not_after_two_doubts() {
        let [a, b, c, d] = folders([1, 2, 3, 4]);
        let mut record = Record::new(a.clone());
        record.works(&a);
        record.stage(&b);
        runs(&mut record, &c);
        record.go_back(&c, &a);
        record.works(&b);
        record.works(&c);
        assert_eq!(record.opens(), &a);

        record.stage(&d);
        record.doubts(&d);
        assert_eq!(record.opens(), &d);
        record.doubts(&d);
        record.works(&d);
        record.stage(&d);
        assert_eq!(record.opens(), &a);
    }
}
