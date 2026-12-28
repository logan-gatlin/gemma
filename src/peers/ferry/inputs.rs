use super::super::wire::{COUNT, HEARD, Item, LARGEST};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

type Version = (u64, u64);

#[derive(Default)]
pub struct Inputs {
    latest: BTreeMap<String, Item>,
    dirty: BTreeSet<String>,
    sounds: Vec<Item>,
    bytes: [usize; 2],
    count: [usize; 2],
    audio: usize,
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

    pub fn accept(&mut self, mut items: Vec<Item>) -> bool {
        let (mut bytes, mut audio, mut count, mut blocks) =
            (self.bytes, self.audio, self.count, self.sounds.len());
        items.retain(|item| {
            let stamp = item.version();
            if self
                .history
                .get(&(item.id.clone(), false))
                .is_some_and(|last| *last >= stamp)
            {
                return false;
            }
            if item.heard {
                if self
                    .history
                    .get(&(item.id.clone(), true))
                    .is_some_and(|last| *last >= stamp)
                {
                    return false;
                }
                audio += item.size();
                blocks += 1;
            } else {
                if let Some(last) = self.latest.get(&item.id) {
                    if last.version() >= stamp {
                        return false;
                    }
                    bytes[usize::from(last.picture)] -= last.size();
                    count[usize::from(last.picture)] -= 1;
                }
                bytes[usize::from(item.picture)] += item.size();
                count[usize::from(item.picture)] += 1;
            }
            true
        });
        if bytes.iter().any(|&n| n > LARGEST)
            || audio > HEARD
            || count.iter().any(|&n| n > COUNT)
            || blocks > COUNT
        {
            return false;
        }
        (self.bytes, self.audio, self.count) = (bytes, audio, count);
        for item in items {
            if item.heard {
                self.remember(&item);
                self.sounds.push(item);
            } else {
                self.dirty.insert(item.id.clone());
                self.latest.insert(item.id.clone(), item);
            }
        }
        true
    }

    pub fn drain(&mut self) -> Vec<Item> {
        self.audio = 0;
        let mut batch = Vec::new();
        for id in std::mem::take(&mut self.dirty) {
            let Some(item) = self.latest.get(&id) else {
                continue;
            };
            if item.origin.clear {
                let item = self.latest.remove(&id).unwrap();
                self.bytes[usize::from(item.picture)] -= item.size();
                self.count[usize::from(item.picture)] -= 1;
                self.remember(&item);
                batch.push(item);
            } else {
                batch.push(item.clone());
            }
        }
        batch.extend(self.sounds.drain(..).filter(|item| {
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
        self.audio = self.sounds.iter().map(Item::size).sum();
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
