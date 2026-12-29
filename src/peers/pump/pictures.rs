use super::super::wire::TOGETHER;
use super::{BTreeMap, BTreeSet, Duration, FRAME, Instant, Item, VecDeque};

const WINDOW: Duration = Duration::from_secs(1);

pub(super) struct Frame {
    pub id: String,
    pub owner: String,
    groups: Vec<String>,
    raw: usize,
    bytes: usize,
    level: i32,
    packing: Duration,
}

impl Frame {
    pub fn sent(item: Item, level: i32, bytes: usize, packing: Duration) -> Self {
        Self {
            id: item.id,
            owner: item.origin.owner,
            groups: item.to,
            raw: item.data.len(),
            bytes,
            level,
            packing,
        }
    }
}

#[derive(Default)]
struct Packing {
    fast: Option<(f64, f64)>,
    dense: Option<(f64, f64)>,
    per_byte: f64,
}

impl Packing {
    fn level(&self, length: usize) -> i32 {
        let Some((fast, size)) = self.fast else {
            return 1;
        };
        if let Some((dense, smaller)) = self.dense {
            if smaller < size && dense + smaller * self.per_byte < fast + size * self.per_byte {
                return 7;
            }
        } else if size * self.per_byte * length as f64 > FRAME.as_secs_f64() {
            return 7;
        }
        1
    }

    fn record(&mut self, frame: &Frame, delay: Duration) {
        if frame.raw < TOGETHER {
            return;
        }
        let sample = (
            frame.packing.as_secs_f64() / frame.raw as f64,
            frame.bytes as f64 / frame.raw as f64,
        );
        if frame.level == 1 {
            self.fast = Some(sample);
        } else {
            self.dense = Some(sample);
        }
        let cost = delay.saturating_sub(frame.packing).as_secs_f64() / frame.bytes as f64;
        self.per_byte = if self.per_byte == 0. {
            cost
        } else {
            (self.per_byte + cost) / 2.
        };
    }
}

#[derive(Default)]
struct Feed {
    packing: Packing,
    level: u8,
    free: Option<Instant>,
    changed: Option<Instant>,
    groups: Vec<String>,
    owner: String,
    slow: Option<Instant>,
    reduced: Option<Instant>,
}

#[derive(Default)]
pub(super) struct Pictures {
    waiting: VecDeque<Vec<Item>>,
    pub active: usize,
    pub busy: BTreeSet<String>,
    pub flying: BTreeMap<String, usize>,
    start: Option<Instant>,
    frames: usize,
    bytes: usize,
    missed: BTreeMap<String, (Instant, usize)>,
    rate: String,
    feeds: BTreeMap<String, Feed>,
    large: BTreeMap<String, Vec<String>>,
}

fn groups(item: &Item) -> impl Iterator<Item = String> + '_ {
    std::iter::once(item.origin.owner.clone()).chain(item.to.iter().cloned())
}

impl Pictures {
    pub fn offer(&mut self, item: Item) -> bool {
        let mut missed = false;
        self.waiting.retain_mut(|frame| {
            let old = &mut frame[0];
            if old.id == item.id {
                old.to.retain(|to| !item.to.contains(to));
                missed |= old.to.is_empty();
            }
            !old.to.is_empty()
        });
        if missed {
            self.missed(&item);
        }
        self.large.remove(&item.id);
        let bytes = self
            .waiting
            .iter()
            .map(|frame| frame[0].size())
            .sum::<usize>();
        if self.waiting.len() >= super::COUNT || self.active + item.size() + bytes > super::LARGEST
        {
            self.large.insert(item.id.clone(), groups(&item).collect());
            return false;
        }
        self.waiting.push_back(vec![item]);
        true
    }

    pub fn cancel(&mut self, id: &str) {
        self.waiting.retain(|frame| frame[0].id != id);
        self.large.remove(id);
    }

    pub fn pair(&mut self, held: &BTreeMap<String, (Instant, Item)>, added: usize) {
        for frame in self.waiting.iter_mut().rev().take(added) {
            let owner = frame[0].origin.owner.clone();
            frame.extend(
                held.values()
                    .filter(|(_, v)| v.origin.owner == owner)
                    .take(super::COUNT - 1)
                    .map(|(_, v)| v.clone()),
            );
        }
    }

    pub fn take(&mut self, slots: usize) -> Option<(Vec<Item>, i32)> {
        let at = self.waiting.iter().position(|frame| {
            let id = &frame[0].id;
            !self.busy.contains(id) && self.flying.get(id).copied().unwrap_or(0) < slots
        })?;
        let frame = self.waiting.remove(at)?;
        self.active += frame[0].size();
        self.start(&frame[0].id);
        let level = self
            .feeds
            .get(&frame[0].id)
            .map_or(1, |feed| feed.packing.level(frame[0].data.len()));
        Some((frame, level))
    }

    pub fn missed(&mut self, item: &Item) {
        let now = Instant::now();
        let feed = self.feeds.entry(item.id.clone()).or_default();
        feed.owner.clone_from(&item.origin.owner);
        feed.groups.clone_from(&item.to);
        feed.changed = Some(now);

        feed.free = None;
        if now.duration_since(*feed.slow.get_or_insert(now)) > FRAME * 3 {
            feed.reduced = Some(now);
            feed.level = (feed.level + 1).min(4);
            feed.slow = Some(now);
            feed.free = None;
        }
        self.missed
            .retain(|_, (at, _)| now.duration_since(*at) < WINDOW * 2);
        for group in groups(item) {
            let (at, n) = self.missed.entry(group).or_insert((now, 0));
            *n = if now.duration_since(*at) > WINDOW {
                1
            } else {
                *n + 1
            };
            *at = now;
        }
    }

    pub fn start(&mut self, id: &str) {
        self.busy.insert(id.to_owned());
        *self.flying.entry(id.to_owned()).or_default() += 1;
        self.start.get_or_insert_with(Instant::now);
    }

    pub fn finish(&mut self, delay: Duration, frame: Frame) {
        if let Some(n) = self.flying.get_mut(&frame.id) {
            *n -= 1;
            if *n == 0 {
                self.flying.remove(&frame.id);
            }
        }
        let now = Instant::now();

        self.frames += 1;
        self.bytes += frame.bytes;
        let elapsed = now.duration_since(*self.start.get_or_insert(now));
        if elapsed >= WINDOW {
            let fps = self.frames as f64 / elapsed.as_secs_f64();
            let mbps = self.bytes as f64 * 8e-6 / elapsed.as_secs_f64();
            self.rate = format!("{fps:.0} fps · {mbps:.1} Mbit/s");
            self.start = Some(now);
            (self.frames, self.bytes) = (0, 0);
            self.feeds.retain(|_, feed| {
                feed.changed
                    .is_some_and(|t| now.duration_since(t) < WINDOW * 2)
            });
        }
        let feed = self.feeds.entry(frame.id.clone()).or_default();
        feed.packing.record(&frame, delay);
        feed.owner = frame.owner;
        feed.groups = frame.groups;
        feed.changed = Some(now);
        if delay > FRAME + FRAME / 2
            && feed.slow.take().is_some()
            && feed
                .reduced
                .is_none_or(|t| now.duration_since(t) > FRAME * 4)
        {
            feed.level = (feed.level + 1).min(4);
            feed.reduced = Some(now);
            feed.free = None;
        } else if feed.level > 0 {
            if now.duration_since(*feed.free.get_or_insert(now)) > WINDOW / 3 {
                feed.slow = None;
                feed.level -= 1;
                feed.free = None;
            }
        } else {
            feed.free = None;
        }
    }

    pub fn rates(&self) -> BTreeMap<String, String> {
        let mut rates = BTreeMap::new();
        for (group, (at, n)) in &self.missed {
            if *n >= 2 && at.elapsed() < WINDOW * 2 {
                let label = if self.rate.is_empty()
                    || self.start.is_some_and(|t| t.elapsed() > WINDOW * 2)
                {
                    "Pictures too late".to_string()
                } else {
                    self.rate.clone()
                };
                rates.insert(group.clone(), label);
            }
        }
        for group in self.large.values().flatten() {
            rates.insert(group.clone(), "Picture too large to send".to_owned());
        }
        rates
    }

    pub fn thin(
        &self,
        ids: &mut BTreeMap<String, BTreeMap<String, u8>>,
        owners: Option<&BTreeSet<String>>,
    ) {
        for (id, feed) in &self.feeds {
            if owners.is_some_and(|groups| !groups.contains(&feed.owner)) {
                continue;
            }
            if feed.level > 0 && feed.changed.is_some_and(|t| t.elapsed() < WINDOW * 2) {
                for to in &feed.groups {
                    let level = ids
                        .entry(id.clone())
                        .or_default()
                        .entry(to.clone())
                        .or_default();
                    *level = (*level).max(feed.level);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn a_picture_waiting_for_a_receipt_only_keeps_its_addresses_and_costs() {
        let data = Arc::new(vec![1; TOGETHER]);
        let buffer = Arc::downgrade(&data);
        let item = Item {
            id: "picture".into(),
            origin: Default::default(),
            to: vec!["screen".into()],
            picture: true,
            heard: false,
            data,
        };
        let frame = Frame::sent(item, 1, TOGETHER, FRAME / 4);
        assert!(buffer.upgrade().is_none());
        let mut packing = Packing::default();
        packing.record(&frame, FRAME * 3);
        assert_eq!(packing.level(TOGETHER), 7);
        let dense = Frame {
            level: 7,
            packing: FRAME,
            ..frame
        };
        packing.record(&dense, FRAME * 4);
        assert_eq!(packing.level(TOGETHER), 1);
        packing.record(
            &Frame {
                bytes: TOGETHER / 2,
                ..dense
            },
            FRAME * 2,
        );
        assert_eq!(packing.level(TOGETHER), 7);
    }
}
