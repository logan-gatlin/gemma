use super::super::pump::Audio;
use super::super::wire::{COUNT, HEARD, Item, LARGEST};
use indexmap::IndexMap;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

type Version = (u64, u64);

#[derive(Default)]
pub struct Inputs {
    latest: IndexMap<String, Item>,
    dirty: BTreeSet<String>,
    sounds: Audio,
    bytes: [usize; 2],
    count: [usize; 2],
    history: BTreeMap<(String, bool), Version>,
    recent: VecDeque<((String, bool), Version)>,
}

impl Inputs {
    fn remember(&mut self, item: &Item) {
        let key = (item.id.clone(), item.heard);
        let version = item.version();
        self.history.insert(key.clone(), version);
        self.recent.push_back((key, version));
        if self.recent.len() > COUNT * 2
            && let Some((key, old)) = self.recent.pop_front()
            && self.history.get(&key) == Some(&old)
        {
            self.history.remove(&key);
        }
    }

    fn remove(&mut self, id: &str) -> Option<Item> {
        let item = self.latest.shift_remove(id)?;
        let kind = usize::from(item.picture);
        self.bytes[kind] -= item.size();
        self.count[kind] -= 1;
        self.dirty.remove(id);
        Some(item)
    }

    pub fn accept(&mut self, items: Vec<Item>) -> bool {
        let mut room = true;
        for item in items {
            let newer = |heard| {
                self.history
                    .get(&(item.id.clone(), heard))
                    .is_some_and(|last| *last >= item.version())
            };
            if newer(false) || newer(true) {
                continue;
            }
            if item.heard {
                if self
                    .latest
                    .get(&item.id)
                    .is_some_and(|last| last.version() < item.version())
                {
                    self.remove(&item.id);
                }
                self.remember(&item);
                room &= self.sounds.push(item);
                continue;
            }
            if self
                .latest
                .get(&item.id)
                .is_some_and(|last| last.version() >= item.version())
            {
                continue;
            }
            if item.size() > LARGEST {
                room = false;
                continue;
            }
            self.remove(&item.id);
            let kind = usize::from(item.picture);
            while self.bytes[kind] + item.size() > LARGEST || self.count[kind] >= COUNT {
                room = false;
                let Some(old) = self.latest.values().find(|old| old.picture == item.picture) else {
                    break;
                };
                let id = old.id.clone();
                if let Some(old) = self.remove(&id) {
                    self.remember(&old);
                }
            }
            self.bytes[kind] += item.size();
            self.count[kind] += 1;
            self.dirty.insert(item.id.clone());
            self.latest.insert(item.id.clone(), item);
        }
        room
    }

    pub fn drain(&mut self) -> Vec<Item> {
        let mut batch = Vec::new();
        for id in std::mem::take(&mut self.dirty) {
            let Some(item) = self.latest.get(&id) else {
                continue;
            };
            if item.origin.clear {
                let item = self.remove(&id).unwrap();
                self.remember(&item);
                batch.push(item);
            } else {
                batch.push(item.clone());
            }
        }
        batch.extend(self.sounds.take(HEARD).into_iter().filter(|item| {
            self.history
                .get(&(item.id.clone(), false))
                .is_none_or(|last| *last < item.version())
        }));
        batch
    }

    pub fn refresh(&mut self) {
        self.dirty = self.latest.keys().cloned().collect();
    }

    pub fn retain(&mut self, mut keep: impl FnMut(&Item) -> bool) {
        self.latest.retain(|_, item| keep(item));
        self.dirty.retain(|id| self.latest.contains_key(id));
        self.sounds.retain(|item| keep(item));
        self.bytes = [0; 2];
        self.count = [0; 2];
        for item in self.latest.values() {
            self.bytes[usize::from(item.picture)] += item.size();
            self.count[usize::from(item.picture)] += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::peers::wire::Origin;
    use std::sync::Arc;

    fn item(id: &str, order: u64) -> Item {
        Item {
            id: id.into(),
            origin: Origin {
                owner: "source".into(),
                generation: 1,
                order,
                clear: false,
                waited: 0,
            },
            to: vec!["sink".into()],
            heard: false,
            picture: false,
            data: Arc::new(vec![order as u8]),
        }
    }

    #[test]
    fn congestion_keeps_the_live_end_of_both_queues() {
        let mut queue = Inputs::default();
        for n in 1..=5000 {
            let mut sound = item("sound", n);
            sound.heard = true;
            queue.accept(vec![sound, item(&n.to_string(), n)]);
        }
        let batch = queue.drain();
        for heard in [true, false] {
            let orders = batch
                .iter()
                .filter(|i| i.heard == heard)
                .map(|i| i.origin.order)
                .collect::<BTreeSet<_>>();
            assert!(orders.contains(&5000));
            assert!(!orders.contains(&1));
            assert!(orders.len() <= COUNT);
        }
    }

    #[test]
    fn delayed_updates_cannot_split_a_newer_pair() {
        let mut queue = Inputs::default();
        assert!(queue.accept(vec![item("a", 2), item("b", 2)]));
        assert!(queue.accept(vec![item("a", 1)]));
        let pair: Vec<_> = queue.drain().iter().map(|i| i.data[0]).collect();
        assert_eq!(pair, [2, 2]);
    }

    #[test]
    fn cleared_channels_leave_space_for_live_values() {
        let mut queue = Inputs::default();
        for n in 0..COUNT {
            let key = format!(r#"["channel","source","channel:{n}"]"#);
            assert!(queue.accept(vec![item(&key, 1)]));
            queue.drain();
            let mut clear = item(&key, 2);
            clear.origin.clear = true;
            assert!(queue.accept(vec![clear]));
            assert!(queue.drain()[0].origin.clear);
            assert!(queue.accept(vec![item(&key, 1)]));
            assert!(queue.drain().is_empty());
        }
        assert!(queue.accept(vec![item("ordinary", 3)]));
        assert_eq!(queue.latest.len(), 1);
    }
}
