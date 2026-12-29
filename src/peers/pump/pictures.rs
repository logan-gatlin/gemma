use super::super::{pace::Receipt, wire::TOGETHER};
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

type Version = (u64, u64);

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
    previous: u64,
    chain: Option<Version>,
    format: [u8; 12],
    failed: Option<Instant>,
    video: bool,
    offered: Option<Instant>,
    interval: Option<Duration>,
    probe: Option<Instant>,
    spare: bool,
}

impl Feed {
    fn unavailable(&self, item: &Item) -> bool {
        self.failed
            .is_some_and(|since| since.elapsed() < WINDOW * 2)
            && self
                .chain
                .is_some_and(|(generation, _)| generation == item.origin.generation)
            && item.data.starts_with(&self.format)
    }

    fn fits(&self, bytes: f64, bits: u32) -> bool {
        bytes * 8. < f64::from(bits) * self.interval.unwrap_or(FRAME).as_secs_f64() * 0.85
    }

    fn sample(&mut self, bytes: usize, bits: u32, now: Instant) -> bool {
        let fits = self.fits(bytes as f64, bits);
        if fits && self.spare {
            self.video = false;
            self.level = 0;
            self.slow = None;
            self.spare = false;
            self.probe = None;
            return true;
        }
        self.spare = fits;
        self.probe = Some(now + if fits { WINDOW / 3 } else { WINDOW * 4 });
        false
    }
}

#[derive(Default)]
pub(super) struct Pictures {
    waiting: VecDeque<Vec<Item>>,
    newest: BTreeMap<String, BTreeMap<String, Version>>,
    pub active: usize,
    pub busy: BTreeSet<String>,
    pub flying: BTreeMap<String, usize>,
    start: Option<Instant>,
    frames: usize,
    bytes: usize,
    missed: BTreeMap<String, (Instant, usize)>,
    rate: String,
    feeds: BTreeMap<String, Feed>,
    pub deferred: BTreeMap<(String, String), BTreeMap<String, Version>>,
    large: BTreeMap<String, Vec<String>>,
}

fn groups(item: &Item) -> impl Iterator<Item = String> + '_ {
    std::iter::once(item.origin.owner.clone()).chain(item.to.iter().cloned())
}

impl Pictures {
    fn fresh(&self, item: &mut Item) -> bool {
        if let Some(destinations) = self.newest.get(&item.id) {
            let version = item.version();
            item.to
                .retain(|to| destinations.get(to).is_none_or(|last| version > *last));
        }
        if !self.deferred.is_empty()
            && let Some(owed) = self
                .deferred
                .get(&(item.origin.owner.clone(), item.id.clone()))
        {
            let version = item.version();
            item.to
                .retain(|to| owed.get(to).is_none_or(|last| version >= *last));
        }
        !item.to.is_empty()
    }

    fn admitted(&mut self, item: &Item) {
        if self.deferred.is_empty() {
            return;
        }
        let key = (item.origin.owner.clone(), item.id.clone());
        if let Some(owed) = self.deferred.get_mut(&key) {
            for to in &item.to {
                owed.remove(to);
            }
            if owed.is_empty() {
                self.deferred.remove(&key);
            }
        }
    }

    pub fn offer(&mut self, mut item: Item) -> bool {
        if !self.fresh(&mut item) {
            return false;
        }
        if item.size() > super::LARGEST {
            self.large.insert(item.id.clone(), groups(&item).collect());
            return false;
        }
        self.large.remove(&item.id);
        let mut bytes = self.active + item.size();
        let mut count = 1;
        for frame in &self.waiting {
            let old = &frame[0];
            if old.id != item.id || !old.to.iter().all(|to| item.to.contains(to)) {
                bytes += old.size();
                count += 1;
            }
        }
        if count > super::COUNT || bytes > super::LARGEST {
            if !item.data.starts_with(b"Gmv") {
                let owed = self
                    .deferred
                    .entry((item.origin.owner.clone(), item.id.clone()))
                    .or_default();
                for to in &item.to {
                    owed.insert(to.clone(), item.version());
                }
            }
            self.missed(&item);
            return false;
        }
        self.admitted(&item);
        let destinations = self.newest.entry(item.id.clone()).or_default();
        for to in &item.to {
            destinations.insert(to.clone(), item.version());
        }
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
        let feed = self.feeds.entry(item.id.clone()).or_default();
        let now = Instant::now();
        if let Some(last) = feed.offered.replace(now) {
            let interval = now.duration_since(last);
            if interval > FRAME * 6 {
                feed.video = false;
                feed.level = 0;
                feed.slow = None;
                feed.interval = None;
                feed.probe = None;
                feed.spare = false;
            } else if interval > FRAME / 8 {
                feed.interval = Some((feed.interval.unwrap_or(interval) * 7 + interval) / 8);
            }
        }
        self.waiting.push_back(vec![item]);
        true
    }

    pub fn replacements(&self, item: &Item) -> Vec<Item> {
        if self
            .feeds
            .get(&item.id)
            .is_some_and(|feed| feed.unavailable(item))
        {
            return Vec::new();
        }
        let newer: Vec<_> = self
            .waiting
            .iter()
            .map(|batch| &batch[0])
            .filter(|next| {
                next.id == item.id
                    && next.version() > item.version()
                    && next.data.starts_with(b"Gmv")
            })
            .cloned()
            .collect();
        if item
            .to
            .iter()
            .all(|to| newer.iter().any(|next| next.to.contains(to)))
        {
            newer
        } else {
            Vec::new()
        }
    }

    pub fn cancel(&mut self, item: &mut Item) -> bool {
        if !self.fresh(item) {
            return false;
        }
        self.admitted(item);
        if let Some(destinations) = self.newest.get_mut(&item.id) {
            for to in &item.to {
                destinations.insert(to.clone(), item.version());
            }
            self.waiting.retain_mut(|frame| {
                let old = &mut frame[0];
                if old.id == item.id {
                    old.to.retain(|to| !item.to.contains(to));
                }
                !old.to.is_empty()
            });
        }
        self.large.remove(&item.id);
        true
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

    pub fn destination(
        &self,
        item: &Item,
        port: u64,
        bits: u32,
    ) -> Option<(super::super::video::Destination, bool)> {
        let feed = self.feeds.get(&item.id)?;
        if !item.data.starts_with(b"Gmv")
            || feed.unavailable(item)
            || feed.level == 0 && !feed.video
        {
            return None;
        }
        let active = self
            .feeds
            .values()
            .filter(|feed| feed.changed.is_some_and(|t| t.elapsed() < WINDOW))
            .count()
            .max(1);
        let bits = bits / active as u32;
        if !feed.video
            && feed
                .packing
                .fast
                .is_some_and(|(_, ratio)| feed.fits(ratio * item.data.len() as f64, bits))
        {
            return None;
        }
        Some((
            super::super::video::Destination {
                port,
                previous: feed.previous,
                bits,
            },
            feed.probe.is_some_and(|t| Instant::now() >= t),
        ))
    }

    pub fn sample(&mut self, id: &str, bytes: usize, bits: u32) -> bool {
        self.feeds
            .get_mut(id)
            .is_some_and(|feed| feed.sample(bytes, bits, Instant::now()))
    }

    pub fn sent(&mut self, item: &Item, key: bool) -> Option<Version> {
        let feed = self.feeds.entry(item.id.clone()).or_default();
        if key {
            feed.chain = Some(item.version());
            feed.format.copy_from_slice(&item.data[..12]);
            feed.failed = None;
        }
        feed.previous = item.origin.order;
        feed.video = true;
        feed.probe
            .get_or_insert_with(|| Instant::now() + WINDOW * 4);
        feed.chain
    }

    pub fn receipt(&mut self, id: &str, chain: Option<Version>, status: Receipt) {
        if let Some(feed) = self.feeds.get_mut(id)
            && chain.is_some()
            && chain == feed.chain
        {
            match status {
                Receipt::Delivered => (),
                Receipt::Key => feed.previous = 0,
                Receipt::Exact => {
                    feed.previous = 0;
                    feed.failed = Some(Instant::now());
                }
            }
        }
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

    pub fn landed(&mut self, id: &str) {
        if let Some(n) = self.flying.get_mut(id) {
            *n -= 1;
            if *n == 0 {
                self.flying.remove(id);
            }
        }
    }

    pub fn finish(&mut self, delay: Duration, frame: Frame) {
        self.landed(&frame.id);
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
        if frame.level != 0 {
            feed.packing.record(&frame, delay);
        }
        feed.owner = frame.owner;
        feed.groups = frame.groups;
        feed.changed = Some(now);
        if feed.video {
            feed.level = 1;
            return;
        }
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

    fn image(order: u64, targets: &[&str]) -> Item {
        Item {
            id: "frame".into(),
            origin: crate::peers::wire::Origin {
                owner: "source".into(),
                generation: 1,
                order,
                ..Default::default()
            },
            to: targets.iter().map(|s| s.to_string()).collect(),
            picture: true,
            heard: false,
            data: Arc::new(vec![1; 64]),
        }
    }

    #[test]
    fn decoder_feedback_belongs_to_one_size_and_key_picture() {
        let mut pictures = Pictures::default();
        let mut item = image(4, &["a"]);
        let retired = pictures.sent(&item, true);
        item.origin.order += 1;
        let current = pictures.sent(&item, true);
        pictures.receipt(&item.id, retired, Receipt::Key);
        assert_eq!(pictures.feeds[&item.id].previous, 5);
        pictures.receipt(&item.id, current, Receipt::Exact);
        let feed = &pictures.feeds[&item.id];
        assert!(feed.unavailable(&item));
        item.origin.generation += 1;
        assert!(!feed.unavailable(&item));
        item.origin.generation -= 1;
        Arc::make_mut(&mut item.data)[4] += 2;
        assert!(!feed.unavailable(&item));
    }

    #[test]
    fn exact_recovery_uses_each_lines_room_and_the_measured_updates_per_second() {
        let mut feed = Feed {
            video: true,
            interval: Some(FRAME * 2),
            ..Feed::default()
        };
        let now = Instant::now();
        assert!(!feed.sample(1_500_000, 12_000_000, now));
        assert!(!feed.sample(1_500_000, 600_000_000, now));
        assert!(feed.video);
        assert!(feed.sample(1_500_000, 600_000_000, now + WINDOW));
        assert!(!feed.video);
    }

    #[test]
    fn a_late_relay_only_keeps_destinations_without_a_newer_picture() {
        let mut pictures = Pictures::default();
        let newest = image(11, &["a"]);
        assert!(pictures.offer(newest.clone()));
        assert!(pictures.offer(image(10, &["a", "b"])));
        assert_eq!(pictures.take(1).unwrap().0[0].version(), newest.version());
        assert!(!pictures.offer(image(9, &["a"])));
        assert!(pictures.replacements(&newest).is_empty());
        assert_eq!(pictures.waiting[0][0].to, ["b"]);
        let mut changed = image(1, &["a"]);
        changed.origin.generation += 1;
        assert!(pictures.offer(changed));
    }

    #[test]
    fn the_last_still_can_retry_when_the_writer_releases_its_input() {
        let mut pictures = Pictures::default();
        let first = image(1, &["a"]);
        let last = image(2, &["a", "b"]);
        pictures.active = super::super::LARGEST - first.size();
        assert!(pictures.offer(first));
        assert!(!pictures.offer(last.clone()));
        assert!(pictures.rates().is_empty());
        assert_eq!(pictures.waiting[0][0].to, ["a"]);
        assert!(
            pictures
                .deferred
                .contains_key(&("source".into(), "frame".into()))
        );
        pictures.active = 0;
        assert!(!pictures.offer(image(1, &["b"])));
        assert!(pictures.offer(last));
        assert!(pictures.deferred.is_empty());
        assert_eq!(pictures.take(1).unwrap().0[0].to, ["a", "b"]);
    }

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
