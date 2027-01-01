mod pictures;

use super::{
    book::Claim,
    ferry::Ferry,
    pace::{FRAME, Flow, Receipts, SOUND_WINDOW},
    video::Picture,
    wire::{COUNT, GOOD, HEARD, Item, LARGEST, Memories, PICTURES, SOUNDS, VALUES, receive, send},
};
use futures::{AsyncReadExt as _, TryStreamExt as _, stream};
use quinn::{Connection, RecvStream};
use smol::{
    channel::{Receiver, Sender, bounded},
    future,
};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    sync::{
        Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

const HEARD_ACK: u8 = 3;
const PICTURE_ACK: u8 = 5;
pub const LIVE: Duration = Duration::from_millis(400);
const DEADLINE: Duration = Duration::from_millis(150);
const CHOKED: Duration = Duration::from_secs(5);

pub struct Bell(Sender<()>, Receiver<()>);

impl Default for Bell {
    fn default() -> Self {
        let (ring, wait) = bounded(1);
        Self(ring, wait)
    }
}

impl Bell {
    pub fn ring(&self) {
        let _ = self.0.try_send(());
    }

    pub async fn wait(&self) {
        let _ = self.1.recv().await;
    }
}

#[derive(Default)]
struct Out {
    open: bool,
    retry: BTreeSet<String>,
    run: u64,
    values: BTreeMap<String, Item>,
    order: indexmap::IndexSet<String>,
    held: BTreeMap<String, (Instant, Item)>,
    loose: BTreeSet<String>,
    sounds: Audio,
    choked: Option<Instant>,
    pictures: pictures::Pictures,
}

impl Out {
    fn begin(&mut self, run: u64) -> bool {
        if !self.open || run == 0 || run < self.run {
            return false;
        }
        if self.run != run {
            let active = self.pictures.active;
            self.pictures = pictures::Pictures::default();
            self.pictures.active = active;
            self.values.clear();
            self.order.clear();
            self.held.clear();
            self.loose.clear();
            self.sounds = Audio::default();
            self.run = run;
        }
        true
    }
}

#[derive(Default)]
pub struct Audio {
    queue: VecDeque<(Instant, Item)>,
    bytes: usize,
}

impl Audio {
    fn pop(&mut self) -> Option<Item> {
        let (_, item) = self.queue.pop_front()?;
        self.bytes -= item.size();
        Some(item)
    }

    fn trim(&mut self) -> bool {
        let mut dropped = false;
        while self.bytes > HEARD
            || self.queue.len() > COUNT
            || self
                .queue
                .front()
                .is_some_and(|(at, _)| at.elapsed() > LIVE)
        {
            self.pop();
            dropped = true;
        }
        dropped
    }

    pub fn push(&mut self, item: Item) -> bool {
        self.bytes += item.size();
        self.queue.push_back((Instant::now(), item));
        !self.trim()
    }

    pub fn retain(&mut self, mut keep: impl FnMut(&Item) -> bool) {
        self.queue.retain(|(_, item)| keep(item));
        self.bytes = self.queue.iter().map(|(_, item)| item.size()).sum();
    }

    pub fn take(&mut self, limit: usize) -> Vec<Item> {
        self.trim();
        let mut batch = Vec::new();
        let mut left = limit;
        while let Some((_, item)) = self.queue.front() {
            if !batch.is_empty() && item.size() > left {
                break;
            }
            left = left.saturating_sub(item.size());
            batch.push(self.pop().unwrap());
        }
        batch
    }
}

#[derive(Default)]
struct Work {
    ticket: u64,
    wanted: Claim,
    given: Claim,
    reserved: Option<Claim>,
    memories: Memories,
    waiting: bool,
}

pub struct Port {
    browser: Option<std::sync::Weak<super::browser::Room>>,
    pub id: u64,
    pub told: Bell,
    pub release: Bell,
    values: Bell,
    pictures: Bell,
    sounds: Bell,
    out: Mutex<Out>,
    work: Mutex<Work>,
    late: AtomicU64,
}

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Shut<'a>(&'a Port);

impl Drop for Shut<'_> {
    fn drop(&mut self) {
        *lock(&self.0.out) = Out::default();
    }
}

impl Default for Port {
    fn default() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self {
            browser: None,
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            told: Bell::default(),
            release: Bell::default(),
            values: Bell::default(),
            pictures: Bell::default(),
            sounds: Bell::default(),
            out: Mutex::default(),
            work: Mutex::default(),
            late: AtomicU64::default(),
        }
    }
}

impl Port {
    pub fn browser(room: std::sync::Weak<super::browser::Room>) -> Self {
        Self {
            browser: Some(room),
            ..Default::default()
        }
    }

    pub fn run(&self, next: Claim) {
        let mut work = lock(&self.work);
        if work.wanted != next || work.ticket == 0 {
            if next.groups.is_empty() || !next.covers(&work.given) {
                self.release.ring();
            }
            work.wanted = next;
            work.ticket += 1;
            self.told.ring();
        }
    }

    pub fn save(&self, memories: Memories) {
        let mut work = lock(&self.work);
        work.memories.extend(memories);
        if std::mem::take(&mut work.waiting) {
            self.told.ring();
        }
    }

    pub fn waiting(&self) -> bool {
        lock(&self.work).waiting
    }

    pub fn applied(&self, ticket: u64) -> Option<Claim> {
        let mut work = lock(&self.work);
        if work.ticket != ticket {
            return None;
        }
        work.memories.clear();
        if work.given == work.wanted {
            return None;
        }
        work.given = work.wanted.clone();
        Some(work.given.clone())
    }

    pub fn wants(&self) -> Claim {
        lock(&self.work).wanted.clone()
    }

    pub fn groups(&self) -> BTreeSet<String> {
        lock(&self.work).wanted.groups.clone()
    }

    pub fn ticket(&self) -> u64 {
        lock(&self.work).ticket
    }

    pub fn invalidate(&self) {
        lock(&self.work).ticket += 1;
        self.release.ring();
    }

    pub fn claim(&self) -> Claim {
        lock(&self.work).given.clone()
    }

    pub fn remember(&self, claim: Claim) {
        let mut work = lock(&self.work);
        work.given = claim;
        work.reserved = None;
        work.memories.clear();
        work.waiting = false;
    }

    pub fn planned(&self) -> Claim {
        let work = lock(&self.work);
        work.reserved.as_ref().unwrap_or(&work.given).clone()
    }

    pub fn cancel(&self) -> Option<Memories> {
        let mut work = lock(&self.work);
        work.reserved.take()?;
        work.waiting = false;
        Some(std::mem::take(&mut work.memories))
    }

    pub fn commit(
        &self,
        ticket: u64,
        save: impl FnOnce(&Claim, &Memories) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut work = lock(&self.work);
        if work.ticket != ticket || work.waiting || work.reserved.as_ref() != Some(&work.wanted) {
            return Err("The show changed during the move.".into());
        }
        let mut claim = work.wanted.clone();
        claim.groups.extend(work.given.groups.iter().cloned());
        save(&claim, &work.memories)?;
        work.reserved = None;
        work.given = claim;
        Ok(())
    }

    pub fn releasing(&self) -> bool {
        let work = lock(&self.work);
        !work.wanted.covers(&work.given)
    }

    pub fn reserve(&self, ticket: u64, staging: bool) -> bool {
        let mut work = lock(&self.work);
        if work.ticket != ticket || !work.wanted.covers(&work.given) {
            return false;
        }
        if let Some(claim) = &work.reserved {
            return *claim == work.wanted;
        }
        work.waiting =
            work.wanted.groups.contains("") && (staging || !work.given.groups.contains(""));
        work.reserved = Some(work.wanted.clone());
        true
    }

    pub fn late(&self) -> Option<Duration> {
        let late = self.late.load(Ordering::Relaxed);
        (late > 0).then(|| Duration::from_nanos(late))
    }

    pub fn choked(&self) -> bool {
        lock(&self.out)
            .choked
            .is_some_and(|at| at.elapsed() < CHOKED)
    }

    pub fn choke(&self) {
        lock(&self.out).choked = Some(Instant::now());
        self.told.ring();
    }

    pub fn replay(&self, run: u64, batch: impl IntoIterator<Item = Item>) {
        let mut out = lock(&self.out);
        if !out.begin(run) {
            return;
        }
        for item in batch {
            out.sounds.push(item);
        }
        self.sounds.ring();
    }

    pub fn catching_up(&self) -> bool {
        !lock(&self.out).sounds.queue.is_empty()
    }

    pub fn put(&self, run: u64, mut items: Vec<Item>) -> bool {
        if let Some(room) = &self.browser {
            if let Some(room) = room.upgrade() {
                room.put(run, items);
            }
            return true;
        }
        let mut out = lock(&self.out);
        if !out.begin(run) {
            return false;
        }
        let mut room = true;
        let mut groups = BTreeSet::new();
        let mut added = 0;
        items.retain(|item| {
            if item.heard {
                return true;
            }
            if !item.picture && item.size() > LARGEST {
                room = false;
                return false;
            }
            if out
                .values
                .get(&item.id)
                .or_else(|| out.held.get(&item.id).map(|(_, v)| v))
                .is_some_and(|old| old.version() >= item.version())
            {
                return false;
            }
            if !item.picture {
                return true;
            }
            if out.pictures.offer(item.clone()) {
                out.values.remove(&item.id);
                out.held.remove(&item.id);
                added += 1;
                groups.insert(item.origin.owner.clone());
                self.pictures.ring();
            }
            false
        });
        let mut bytes = out
            .values
            .values()
            .chain(out.held.values().map(|(_, item)| item))
            .map(Item::size)
            .sum::<usize>();
        for mut item in items {
            if item.heard {
                if !out.sounds.push(item) {
                    room = false;
                    out.choked = Some(Instant::now());
                    self.told.ring();
                }
                self.sounds.ring();
                continue;
            }
            if !out.pictures.cancel(&mut item) {
                continue;
            }
            let old = out.values.remove(&item.id);
            let held = out.held.remove(&item.id);
            if let Some(last) = old.as_ref().or_else(|| held.as_ref().map(|(_, v)| v)) {
                bytes -= last.size();
            }
            out.order.shift_remove(&item.id);
            while bytes + item.size() > LARGEST || out.values.len() + out.held.len() >= COUNT {
                let Some(id) = out.order.shift_remove_index(0) else {
                    break;
                };
                if let Some(old) = out
                    .values
                    .remove(&id)
                    .or_else(|| out.held.remove(&id).map(|(_, v)| v))
                {
                    bytes -= old.size();
                    out.choked = Some(Instant::now());
                    self.told.ring();
                }
            }
            if out.order.len() == COUNT {
                let Out {
                    order,
                    values,
                    held,
                    ..
                } = &mut *out;
                order.retain(|id| values.contains_key(id) || held.contains_key(id));
            }
            out.order.insert(item.id.clone());
            bytes += item.size();
            if groups.contains(&item.origin.owner)
                && !out.loose.contains(&item.origin.owner)
                && !item.listens()
            {
                let start = Instant::now() - Duration::from_millis(u64::from(item.origin.waited));
                let at = held.map_or(start, |(at, _)| at.min(start));
                out.held.insert(item.id.clone(), (at, item));
            } else {
                out.values.insert(item.id.clone(), item);
            }
            self.values.ring();
        }
        let Out { pictures, held, .. } = &mut *out;
        pictures.pair(held, added);
        room
    }

    pub fn retry(&self, id: String) {
        lock(&self.out).retry.insert(id);
        self.told.ring();
    }

    pub fn retries(&self) -> BTreeSet<String> {
        std::mem::take(&mut lock(&self.out).retry)
    }

    pub fn rates(&self) -> BTreeMap<String, String> {
        lock(&self.out).pictures.rates()
    }

    pub fn thin(&self, ids: &mut BTreeMap<String, BTreeMap<String, u8>>) {
        lock(&self.out).pictures.thin(ids, None);
    }

    pub fn downstream(
        &self,
        ids: &mut BTreeMap<String, BTreeMap<String, u8>>,
        groups: &BTreeSet<String>,
    ) {
        lock(&self.out).pictures.thin(ids, Some(groups));
    }

    pub fn open(&self) {
        lock(&self.out).open = true;
    }

    pub async fn pump<F: Future<Output = Option<()>>>(
        &self,
        ferry: &Ferry,
        line: &Connection,
        goods: impl Fn(RecvStream) -> F,
    ) {
        let _shut = Shut(self);
        self.late.store(0, Ordering::Relaxed);
        self.open();
        ferry.renew();
        let (received, credit) = bounded(256);
        let sends = future::or(
            self.send(ferry, line, None),
            self.send(ferry, line, Some(&credit)),
        );
        let flow = Flow::new(line);
        let sends = future::or(sends, self.pictures(ferry, line, &flow));
        let Ok(mut feedback) = line.open_uni().await else {
            return;
        };
        if feedback.set_priority(2).is_err() || feedback.write_all(&[PICTURE_ACK]).await.is_err() {
            return;
        }
        let receipts = Receipts::new(feedback);
        let readers = super::video::Readers::default();
        let acknowledged = AtomicBool::new(false);
        let (values, sounds) = (AtomicBool::new(false), AtomicBool::new(false));
        let incoming = stream::try_unfold((), |()| async {
            Ok::<_, ()>(Some((line.accept_uni().await.map_err(|_| ())?, ())))
        });
        let reads = incoming.try_for_each_concurrent(24, |mut stream| async {
            let mut kind = [0];
            match stream.read_exact(&mut kind).await {
                Ok(()) => (),
                Err(quinn::ReadExactError::ReadError(quinn::ReadError::Reset(_))) => return Ok(()),
                Err(_) => return Err(()),
            }
            let mut reply = None;
            match kind[0] {
                HEARD_ACK => loop {
                    stream.read_exact(&mut kind).await.map_err(|_| ())?;
                    received.try_send(()).map_err(|_| ())?;
                },
                GOOD => return goods(stream).await.ok_or(()),
                VALUES if !values.swap(true, Ordering::Relaxed) => (),
                SOUNDS if !sounds.swap(true, Ordering::Relaxed) => {
                    let mut ack = line.open_uni().await.map_err(|_| ())?;
                    ack.set_priority(2).map_err(|_| ())?;
                    ack.write_all(&[HEARD_ACK]).await.map_err(|_| ())?;
                    reply = Some(ack);
                }
                PICTURE_ACK if !acknowledged.swap(true, Ordering::Relaxed) => {
                    return flow.receipts(line, stream).await;
                }
                PICTURES => {
                    let index = stream.id().index();
                    let body = receipts.body(stream);
                    futures::pin_mut!(body);
                    let (bill, items, status) =
                        receive(&mut body, PICTURES, &readers).await.ok_or(())?;
                    if !matches!(body.read(&mut kind).await, Ok(0)) {
                        return Err(());
                    }
                    ferry.arrive(self.id, bill.run, &items);
                    return receipts.finish(index, status).await;
                }
                _ => return Err(()),
            };
            while let Some((bill, items, _)) = receive(&mut stream, kind[0], &readers).await {
                if let Some(when) = bill.when {
                    self.came(ferry, when);
                }
                ferry.arrive(self.id, bill.run, &items);
                if let Some(ack) = &mut reply {
                    ack.write_all(&[0]).await.map_err(|_| ())?;
                }
            }
            Err(())
        });
        future::or(sends, async { reads.await.ok() }).await;
    }

    async fn send(
        &self,
        ferry: &Ferry,
        line: &Connection,
        credit: Option<&Receiver<()>>,
    ) -> Option<()> {
        let heard = credit.is_some();
        let mut pending: VecDeque<(Instant, usize)> = VecDeque::new();
        let mut outstanding = 0;
        let mut stream = line.open_uni().await.ok()?;
        let (kind, bell) = if heard {
            (SOUNDS, &self.sounds)
        } else {
            (VALUES, &self.values)
        };
        stream.set_priority(i32::from(heard)).ok()?;
        stream.write_all(&[kind]).await.ok()?;
        loop {
            let until = if heard {
                None
            } else {
                lock(&self.out)
                    .held
                    .values()
                    .map(|(at, _)| *at + DEADLINE)
                    .min()
            };
            if let Some(until) = until {
                future::or(bell.wait(), async {
                    smol::Timer::at(until).await;
                })
                .await;
            } else {
                bell.wait().await;
            }
            if let Some(credit) = credit {
                let window = line.min_rtt() + LIVE;
                while let Some((when, bytes)) = pending.front() {
                    if pending.len() >= 256
                        || outstanding >= SOUND_WINDOW
                        || when.elapsed() >= window
                    {
                        credit.recv().await.ok()?;
                    } else if credit.try_recv().is_err() {
                        break;
                    }
                    outstanding -= bytes;
                    pending.pop_front();
                }
            }
            let (run, items) = {
                let mut out = lock(&self.out);
                let items = if heard {
                    let batch = out.sounds.take(32 << 10);
                    if !out.sounds.queue.is_empty() {
                        self.sounds.ring();
                    }
                    batch
                } else {
                    let expired: Vec<_> = out
                        .held
                        .extract_if(.., |_, (at, _)| at.elapsed() >= DEADLINE)
                        .map(|(_, (_, item))| item)
                        .collect();
                    out.loose
                        .extend(expired.iter().map(|item| item.origin.owner.clone()));
                    if out.held.is_empty() {
                        out.order.clear();
                    }
                    std::mem::take(&mut out.values)
                        .into_values()
                        .chain(expired)
                        .collect()
                };
                (out.run, items)
            };
            if items.is_empty() {
                continue;
            }
            let bytes = send(&mut stream, run, ferry.stamp(), &items, None).await?;
            if heard {
                pending.push_back((Instant::now(), bytes));
                outstanding += bytes;
            }
        }
    }

    fn release_picture(&self, ferry: &Ferry, run: u64, id: &str, size: usize, sent: &Picture) {
        let deferred = {
            let mut out = lock(&self.out);
            out.pictures.active -= size;
            if out.run == run && !matches!(sent, Picture::Video(..)) {
                if matches!(sent, Picture::Skip) {
                    out.pictures.landed(id);
                }
                out.pictures.busy.remove(id);
                self.pictures.ring();
            }
            std::mem::take(&mut out.pictures.deferred)
        };
        if !deferred.is_empty() {
            ferry.retry(deferred.into_keys());
        }
    }

    async fn pictures(&self, ferry: &Ferry, line: &Connection, flow: &Flow) -> Option<()> {
        let next = stream::try_unfold((), |()| async {
            loop {
                self.pictures.wait().await;
                let mut out = lock(&self.out);
                let slots = 2 + (line.rtt().as_nanos() / FRAME.as_nanos()) as usize;
                let Some((items, level)) = out.pictures.take(slots) else {
                    continue;
                };
                self.pictures.ring();
                return Ok::<_, ()>(Some(((out.run, items, level), ())));
            }
        });
        next.try_for_each_concurrent(16, |(run, items, level)| async move {
            let start = Instant::now();
            let item = &items[0];
            let to = lock(&self.out)
                .pictures
                .destination(item, self.id, flow.bits());
            let mut sample = None;
            let movie = if let Some((to, probe)) = to {
                if probe {
                    let packed = super::wire::pack(&item.data, 1).await;
                    let mut out = lock(&self.out);
                    if out.run == run && out.pictures.sample(&item.id, packed.len(), to.bits) {
                        sample = Some(packed);
                    }
                }
                if sample.is_none() {
                    ferry.movies().picture(item, to).await
                } else {
                    Picture::Exact
                }
            } else {
                Picture::Exact
            };
            let level = if sample.is_some() { 1 } else { level };
            let packed = match &movie {
                Picture::Video(data, _) => data.clone(),
                Picture::Exact | Picture::Unavailable => match sample {
                    Some(packed) => packed,
                    None => super::wire::pack(&item.data, level).await,
                },
                Picture::Skip => {
                    self.release_picture(ferry, run, &item.id, item.size(), &movie);
                    return Ok(());
                }
            };
            let mut stream = line.open_uni().await.map_err(|_| ())?;
            stream.set_priority(-1).map_err(|_| ())?;
            let done = flow.track(&stream);
            stream.write_all(&[PICTURES]).await.map_err(|_| ())?;
            let packing = start.elapsed();
            let mut chain = None;
            if let Picture::Video(_, key) = movie {
                let mut out = lock(&self.out);
                if out.run == run {
                    chain = out.pictures.sent(item, key);
                    out.pictures.busy.remove(&item.id);
                    self.pictures.ring();
                }
            }
            let picture = super::wire::Picture {
                flow,
                packed: &packed,
                video: matches!(movie, Picture::Video(..)),
                outdated: &|| {
                    if matches!(movie, Picture::Unavailable) || start.elapsed() <= FRAME * 4 {
                        return false;
                    }
                    let newer = lock(&self.out).pictures.replacements(item);
                    !newer.is_empty() && newer.iter().all(super::video::eligible)
                },
            };
            let bytes = send(&mut stream, run, ferry.stamp(), &items, Some(picture))
                .await
                .ok_or(())?;
            drop(packed);
            let level = if matches!(movie, Picture::Video(..)) || bytes == 0 {
                0
            } else {
                level
            };
            stream.finish().map_err(|_| ())?;
            let sent = start.elapsed();
            let size = items[0].size();
            let mut items = items.into_iter();
            let frame = pictures::Frame::sent(items.next().unwrap(), level, bytes, packing);
            let values: Vec<_> = items
                .filter(|_| bytes != 0)
                .map(|v| (v.version(), v.id))
                .collect();
            self.release_picture(ferry, run, &frame.id, size, &movie);
            drop(movie);
            let status = done.recv().await.map_err(|_| ())?;
            let elapsed = start.elapsed();
            let delay = sent.max(elapsed.saturating_sub(line.rtt()));
            let mut out = lock(&self.out);
            if out.run == run {
                if elapsed < DEADLINE {
                    out.loose.remove(&frame.owner);
                }
                for (version, id) in values {
                    if let Some((at, latest)) = out.held.get_mut(&id) {
                        if latest.version() == version {
                            out.held.remove(&id);
                        } else if elapsed < DEADLINE {
                            *at = (*at).max(
                                start - Duration::from_millis(u64::from(latest.origin.waited)),
                            );
                        }
                    }
                }
                out.pictures.receipt(&frame.id, chain, status);
                out.pictures.finish(delay, frame);
                self.pictures.ring();
            }
            Ok(())
        })
        .await
        .ok()
    }

    fn came(&self, ferry: &Ferry, when: i64) {
        let Some(now) = ferry.stamp() else { return };
        let late = now.saturating_sub(when).max(1) as u64;
        let last = self.late.load(Ordering::Relaxed);
        let next = if last == 0 {
            late
        } else {
            last - last / 16 + late / 16
        };
        self.late.store(next.max(1), Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_keeper_releases_just_the_departing_group_on_acknowledgement() {
        let port = Port::default();
        let before = Claim {
            groups: BTreeSet::from([String::new(), "side".into()]),
            ..Claim::default()
        };
        let after = Claim {
            groups: BTreeSet::from([String::new()]),
            ..Claim::default()
        };
        port.remember(before.clone());
        port.run(after.clone());
        let ticket = port.ticket();
        assert!(!port.releasing());
        assert!(port.reserve(ticket, false));
        port.commit(ticket, |_, _| Ok(())).unwrap();
        assert_eq!(port.claim(), before);
        assert_eq!(port.applied(ticket), Some(after.clone()));
        assert_eq!(port.claim(), after);
    }
}
