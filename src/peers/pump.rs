use super::{
    book::Claim,
    ferry::Ferry,
    wire::{Bill, COUNT, GOOD, HEARD, Item, LARGEST, SOUNDS, STOP, VALUES, receive, send},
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
    retained: VecDeque<Item>,
    sounds: VecDeque<Item>,
    audio: usize,
    choked: Option<Instant>,
}

impl Out {
    fn begin(&mut self, run: u64) -> bool {
        if !self.open || run == 0 || run < self.run {
            return false;
        }
        if self.run != run {
            self.values.clear();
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
}

pub struct Port {
    pub id: u64,
    pub told: Bell,
    pub release: Bell,
    pub stop: Bell,
    values: Bell,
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
            stop: Bell::default(),
            values: Bell::default(),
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
        lock(&self.work).given = claim;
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
        work.given = work.wanted.clone();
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
        items.retain(|item| {
            item.heard
                || out
                    .values
                    .get(&item.id)
                    .is_none_or(|previous| previous.version() < item.version())
        });
        let mut sizes = [0, out.audio];
        let mut counts = [0, out.sounds.len()];
        for item in out.values.values() {
            sizes[item.heard as usize] += item.size();
            counts[item.heard as usize] += 1;
        }
        for item in &items {
            let kind = item.heard as usize;
            if !item.heard
                && let Some(old) = out.values.get(&item.id)
            {
                sizes[0] -= old.size();
            } else {
                counts[kind] += 1;
            }
            sizes[kind] += item.size();
        }
        if sizes[0] > LARGEST || counts[0] > COUNT || sizes[1] > HEARD || counts[1] > COUNT {
            out.choked = Some(Instant::now());
            self.told.ring();
            return false;
        }
        for item in items {
            if item.heard {
                out.audio += item.size();
                out.sounds.push_back(item);
                self.sounds.ring();
            } else {
                out.values.insert(item.id.clone(), item);
                self.values.ring();
            }
        }
        true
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
        let (values, sounds) = (AtomicBool::new(false), AtomicBool::new(false));
        let incoming = stream::try_unfold((), |()| async {
            Ok::<_, ()>(Some((line.accept_uni().await.map_err(|_| ())?, ())))
        });
        let reads = incoming.try_for_each_concurrent(4, |mut stream| async {
            let mut kind = [0];
            stream.read_exact(&mut kind).await.map_err(|_| ())?;
            let heard = match kind[0] {
                STOP => {
                    self.stop.ring();
                    return future::pending().await;
                }
                GOOD => return goods(stream).await.ok_or(()),
                VALUES if !values.swap(true, Ordering::Relaxed) => false,
                SOUNDS if !sounds.swap(true, Ordering::Relaxed) => true,
                _ => return Err(()),
            };
            while let Some((bill, items)) = receive(&mut stream, heard).await {
                if let Some(when) = bill.when {
                    self.came(ferry, when);
                }
                while !ferry.arrive(self.id, bill.run, &items) {
                    smol::Timer::after(Duration::from_millis(2)).await;
                }
            }
            Err(())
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
            bell.wait().await;
            let (run, items) = {
                let mut out = lock(&self.out);
                let items = if heard {
                    let batch = out.audio_batch();
                    if !out.retained.is_empty() || !out.sounds.is_empty() {
                        self.sounds.ring();
                    }
                    batch
                } else {
                    std::mem::take(&mut out.values).into_values().collect()
                };
                (out.run, items)
            };
            if items.is_empty() {
                continue;
            }
            let bill = Bill {
                run,
                when: ferry.stamp(),
                items: items
                    .iter()
                    .map(|item| {
                        (
                            item.id.clone(),
                            item.to.clone(),
                            item.data.len(),
                            item.origin.clone(),
                        )
                    })
                    .collect(),
            };
            send(&mut stream, &[], &bill, &items).await?;
        }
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
