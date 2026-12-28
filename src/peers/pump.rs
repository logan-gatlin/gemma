mod pictures;

use super::{
    book::Claim,
    ferry::Ferry,
    pace::Flow,
    wire::{COUNT, GOOD, HEARD, Item, LARGEST, Memories, PICTURES, SOUNDS, VALUES, receive, send},
};
use futures::{TryStreamExt as _, stream};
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
    run: u64,
    values: BTreeMap<String, Item>,
    held: BTreeMap<String, (Instant, Item)>,
    loose: BTreeSet<String>,
    retained: VecDeque<Item>,
    sounds: VecDeque<Item>,
    audio: usize,
    choked: Option<Instant>,
    pictures: pictures::Pictures,
}

impl Out {
    fn begin(&mut self, run: u64) -> bool {
        if !self.open || run == 0 || run < self.run {
            return false;
        }
        if self.run != run {
            self.pictures = pictures::Pictures::default();
            self.values.clear();
            self.held.clear();
            self.loose.clear();
            self.retained.clear();
            self.sounds.clear();
            self.audio = 0;
            self.run = run;
        }
        true
    }

    fn audio_batch(&mut self) -> Vec<Item> {
        if self.retained.is_empty() {
            self.audio = 0;
            return self.sounds.drain(..).collect();
        }
        let mut left = HEARD;
        let mut batch = Vec::new();
        while batch.len() < COUNT
            && let Some(item) = self.retained.front()
        {
            let size = item.size();
            if !batch.is_empty() && size > left {
                break;
            }
            left = left.saturating_sub(size);
            batch.push(self.retained.pop_front().unwrap());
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

    pub fn applied(&self, ticket: u64) {
        let mut work = lock(&self.work);
        if work.ticket == ticket {
            work.memories.clear();
        }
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
        save(&work.wanted, &work.memories)?;
        work.given = work.reserved.take().unwrap();
        Ok(())
    }

    pub fn releasing(&self) -> bool {
        let work = lock(&self.work);
        !work.wanted.covers(&work.given)
    }

    pub fn reserve(&self, ticket: u64) -> bool {
        let mut work = lock(&self.work);
        if work.ticket != ticket || !work.wanted.covers(&work.given) {
            return false;
        }
        if let Some(claim) = &work.reserved {
            return *claim == work.wanted;
        }
        work.waiting = work.wanted.groups.contains("") && !work.given.groups.contains("");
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
        let Out {
            sounds, retained, ..
        } = &mut *out;
        retained.append(sounds);
        retained.extend(batch);
        out.audio = 0;
        self.sounds.ring();
    }

    pub fn catching_up(&self) -> bool {
        !lock(&self.out).retained.is_empty()
    }

    pub fn room(&self, run: u64, sounds: &[Item]) -> bool {
        let out = lock(&self.out);
        !out.open
            || out.run != run
            || out.sounds.is_empty()
            || out.sounds.len() + sounds.len() <= COUNT
                && out.audio + sounds.iter().map(Item::size).sum::<usize>() <= HEARD
    }

    pub fn put(&self, run: u64, mut items: Vec<Item>) -> bool {
        let mut out = lock(&self.out);
        if !out.begin(run) {
            return false;
        }
        let mut bytes = out.audio;
        let mut count = out.sounds.len();
        for item in items.iter().filter(|item| item.heard) {
            bytes += item.size();
            count += 1;
        }
        let room = bytes <= HEARD && count <= COUNT;
        if !room {
            out.choked = Some(Instant::now());
            self.told.ring();
        }
        let mut groups = BTreeSet::new();
        let mut added = 0;
        items.retain(|item| {
            if item.heard {
                return room;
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
            out.values.remove(&item.id);
            out.held.remove(&item.id);
            if out.pictures.offer(item.clone()) {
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
        for item in items {
            if item.heard {
                out.audio += item.size();
                out.sounds.push_back(item);
                self.sounds.ring();
                continue;
            }
            out.pictures.cancel(&item.id);
            let old = out.values.remove(&item.id);
            let held = out.held.remove(&item.id);
            if let Some(last) = old.as_ref().or_else(|| held.as_ref().map(|(_, v)| v)) {
                bytes -= last.size();
            }
            if bytes + item.size() > LARGEST || out.values.len() + out.held.len() >= COUNT {
                out.choked = Some(Instant::now());
                self.told.ring();
                continue;
            }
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
        let sends = future::or(self.send(ferry, line, false), self.send(ferry, line, true));
        let sends = future::or(sends, self.pictures(ferry, line));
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
            match kind[0] {
                GOOD => return goods(stream).await.ok_or(()),
                VALUES if !values.swap(true, Ordering::Relaxed) => (),
                SOUNDS if !sounds.swap(true, Ordering::Relaxed) => (),
                PICTURES => (),
                _ => return Err(()),
            };
            while let Some((bill, items)) = receive(&mut stream, kind[0]).await {
                if kind[0] == PICTURES {
                    if matches!(stream.read(&mut kind).await, Ok(None)) {
                        ferry.arrive(self.id, bill.run, &items);
                    }
                    return Ok(());
                }
                if let Some(when) = bill.when {
                    self.came(ferry, when);
                }
                while !ferry.arrive(self.id, bill.run, &items) {
                    smol::Timer::after(Duration::from_millis(2)).await;
                }
            }
            if kind[0] == PICTURES { Ok(()) } else { Err(()) }
        });
        future::or(sends, async { reads.await.ok() }).await;
    }

    async fn send(&self, ferry: &Ferry, line: &Connection, heard: bool) -> Option<()> {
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
            let (run, items) = {
                let mut out = lock(&self.out);
                let items = if heard {
                    let batch = out.audio_batch();
                    if !out.retained.is_empty() || !out.sounds.is_empty() {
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
            send(&mut stream, run, ferry.stamp(), &items, None).await?;
        }
    }

    async fn pictures(&self, ferry: &Ferry, line: &Connection) -> Option<()> {
        let flow = smol::lock::Mutex::new(Flow::new(line));
        let next = stream::try_unfold((), |()| async {
            loop {
                self.pictures.wait().await;
                let mut out = lock(&self.out);
                let slots = 2 + line.min_rtt().as_millis() as usize / 16;
                let Some(items) = out.pictures.take(slots) else {
                    continue;
                };
                self.pictures.ring();
                return Ok::<_, ()>(Some(((out.run, items), ())));
            }
        });
        let flow = &flow;
        next.try_for_each_concurrent(16, |(run, items)| async move {
            let mut stream = line.open_uni().await.map_err(|_| ())?;
            stream.set_priority(-1).map_err(|_| ())?;
            let start = Instant::now();
            stream.write_all(&[PICTURES]).await.map_err(|_| ())?;
            let bytes = send(&mut stream, run, ferry.stamp(), &items, Some((flow, line)))
                .await
                .ok_or(())?;
            stream.finish().map_err(|_| ())?;
            let sent = start.elapsed();
            {
                let mut out = lock(&self.out);
                if out.run == run {
                    out.pictures.busy.remove(&items[0].id);
                    out.loose.remove(&items[0].origin.owner);
                    for value in &items[1..] {
                        if let Some((at, latest)) = out.held.get_mut(&value.id) {
                            if latest.version() == value.version() {
                                out.held.remove(&value.id);
                            } else {
                                *at = Instant::now()
                                    - Duration::from_millis(u64::from(latest.origin.waited));
                            }
                        }
                    }
                    self.pictures.ring();
                }
            }
            stream.stopped().await.map_err(|_| ())?;
            let delay = sent.max(start.elapsed().saturating_sub(line.min_rtt()));
            let mut out = lock(&self.out);
            if out.run == run {
                out.pictures.finish(delay, bytes, &items[0]);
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
