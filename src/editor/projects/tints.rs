use super::{lasts, memory, remembered, revise};
use crate::editor::view::colors::{ORANGE, RED, SKY, YELLOW};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tint {
    pub face: u32,
    pub rim: u32,
}

const fn tint(face: u32, rim: u32) -> Tint {
    Tint { face, rim }
}

pub const TINTS: [Tint; 6] = [
    tint(YELLOW, 0x8a5200),
    tint(SKY, 0x0e3a62),
    tint(RED, 0x8c1500),
    tint(0x43c08c, 0x0b4a31),
    tint(0xb79cff, 0x40277e),
    tint(ORANGE, 0x8a3a00),
];
const FILE: &str = "colors.json";

type Given = BTreeMap<PathBuf, usize>;

#[derive(Clone, Default)]
struct Colors {
    given: Given,
    free: BTreeSet<PathBuf>,
}

static COLORS: Mutex<Option<Colors>> = Mutex::new(None);

fn colors() -> MutexGuard<'static, Option<Colors>> {
    COLORS.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn recall() {
    if colors().is_some() {
        return;
    }
    let list = memory(FILE).filter(|_| !cfg!(test));
    let given = list.map(|list| remembered(&list)).unwrap_or_default();
    colors().get_or_insert(Colors {
        given,
        free: BTreeSet::new(),
    });
}

pub fn keep() {
    let Some(list) = memory(FILE).filter(|_| !cfg!(test)) else {
        return;
    };
    let Colors { given, free } = colors().clone().unwrap_or_default();
    let _ = revise(&list, |known: &mut Given| {
        known.retain(|path, _| !free.contains(path));
        known.extend(given.into_iter().filter(|(path, _)| lasts(path)));
    });
}

impl Colors {
    fn allot(&mut self, projects: &[[&Path; 2]], beside: &[&Path]) -> bool {
        let known = &mut self.given;
        let before = known.len();
        let beside: Vec<_> = beside
            .iter()
            .filter_map(|path| known.get(*path).copied())
            .collect();
        for names in projects {
            if names.iter().any(|name| known.contains_key(*name)) {
                continue;
            }
            let used = |tint: &usize| {
                let all = known.values().filter(|own| *own == tint);
                (beside.contains(tint), all.count())
            };
            let least = (0..TINTS.len()).min_by_key(used).unwrap_or(0);
            self.free.remove(names[0]);
            known.insert(names[0].to_owned(), least);
        }
        known.len() != before
    }

    fn leave(&mut self, path: &Path) -> Option<usize> {
        let tint = self.given.remove(path)?;
        self.free.insert(path.to_owned());
        Some(tint)
    }

    fn follow(&mut self, former: &Path, path: &Path) {
        if let Some(tint) = self.leave(former) {
            self.free.remove(path);
            self.given.insert(path.to_owned(), tint);
        }
    }
}

pub fn give(projects: &[[&Path; 2]], beside: &[&Path]) -> bool {
    colors()
        .as_mut()
        .is_some_and(|colors| colors.allot(projects, beside))
}

pub fn follow(former: &Path, path: &Path) {
    if let Some(colors) = colors().as_mut() {
        colors.follow(former, path);
    }
}

pub fn free(path: &Path) {
    if let Some(colors) = colors().as_mut() {
        colors.leave(path);
    }
}

pub fn of(names: &[&Path]) -> Tint {
    let colors = colors();
    let known = colors.as_ref().map(|colors| &colors.given);
    let own = names.iter().find_map(|name| known?.get(*name));
    TINTS[own.map_or(0, |own| own % TINTS.len())]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_project_takes_a_color_of_its_own_and_no_other_changes() {
        let names: Vec<_> = (0..13).map(|at| PathBuf::from(format!("/{at}"))).collect();
        let all: Vec<_> = names.iter().map(|name| [&**name; 2]).collect();
        let mut colors = Colors::default();
        assert!(colors.allot(&all[..6], &[]));
        let first = colors.given.clone();
        let mut used: Vec<_> = first.values().collect();
        used.sort();
        assert_eq!(used, [&0, &1, &2, &3, &4, &5]);
        assert!(colors.allot(&all, &[]));
        assert!(first.iter().all(|(name, own)| colors.given[name] == *own));
        let linked = [Path::new("/link"), &*names[3]];
        assert!(!colors.allot(&[linked], &[]));
        let open: Vec<_> = names[..5].iter().map(|name| &**name).collect();
        assert!(colors.allot(&[[Path::new("/new"); 2]], &open));
        assert_eq!(colors.given[Path::new("/new")], first[&names[5]]);
        let named = Path::new("/named");
        colors.follow(Path::new("/new"), named);
        assert!(colors.free.contains(Path::new("/new")));
        assert!(colors.allot(&[[Path::new("/new"); 2]], &[named]));
        assert_ne!(colors.given[Path::new("/new")], colors.given[named]);
    }
}
