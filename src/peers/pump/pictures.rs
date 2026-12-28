use super::{BTreeMap, BTreeSet, Duration, Instant, Item, VecDeque};

const WINDOW: Duration = Duration::from_secs(1);

#[derive(Default)]
struct Feed {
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
        if self.waiting.len() >= super::COUNT || item.size() + bytes > super::LARGEST {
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

    pub fn take(&mut self, slots: usize) -> Option<Vec<Item>> {
        let at = self.waiting.iter().position(|frame| {
            let id = &frame[0].id;
            !self.busy.contains(id) && self.flying.get(id).copied().unwrap_or(0) < slots
        })?;
        let frame = self.waiting.remove(at)?;
        self.start(&frame[0].id);
        Some(frame)
    }

    pub fn missed(&mut self, item: &Item) {
        let now = Instant::now();
        let feed = self.feeds.entry(item.id.clone()).or_default();
        feed.owner.clone_from(&item.origin.owner);
        feed.groups.clone_from(&item.to);
        feed.changed = Some(now);

        feed.free = None;
        if now.duration_since(*feed.slow.get_or_insert(now)) > Duration::from_millis(48) {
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

    pub fn finish(&mut self, delay: Duration, bytes: usize, item: &Item) {
        if let Some(n) = self.flying.get_mut(&item.id) {
            *n -= 1;
            if *n == 0 {
                self.flying.remove(&item.id);
            }
        }
        let now = Instant::now();

        self.frames += 1;
        self.bytes += bytes;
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
        let feed = self.feeds.entry(item.id.clone()).or_default();
        feed.owner.clone_from(&item.origin.owner);
        feed.groups.clone_from(&item.to);
        feed.changed = Some(now);
        if delay > Duration::from_millis(26)
            && feed.slow.take().is_some()
            && feed
                .reduced
                .is_none_or(|t| now.duration_since(t) > Duration::from_millis(65))
        {
            feed.level = (feed.level + 1).min(4);
            feed.reduced = Some(now);
            feed.free = None;
        } else if feed.level > 0 {
            if now.duration_since(*feed.free.get_or_insert(now)) > Duration::from_millis(330) {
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
