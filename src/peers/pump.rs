use super::{
    book::Claim,
    ferry::Ferry,
    wire::{Bill, COUNT, GOOD, HEARD, Item, LARGEST, SOUNDS, VALUES, receive, send},
};
use futures::{TryStreamExt as _, stream};
use quinn::{Connection, RecvStream};
use smol::{
    channel::{Receiver, Sender, bounded},
    future,
};
use std::{
    collections::{BTreeMap, BTreeSet},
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
    sounds: Vec<Item>,
    choked: Option<Instant>,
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

    pub fn put(&self, run: u64, items: Vec<Item>) {
        let mut out = lock(&self.out);
        if !out.open || run == 0 || run < out.run {
            return;
        }
        if out.run != run {
            out.values.clear();
            out.sounds.clear();
            out.run = run;
        }
        let mut sizes = [0usize; 2];
        let mut counts = [0usize; 2];
        for item in out.values.values().chain(&out.sounds) {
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
        if sizes[0] > LARGEST || sizes[1] > HEARD || counts.into_iter().any(|n| n > COUNT) {
            out.choked = Some(Instant::now());
            self.told.ring();
            return;
        }
        for item in items {
            if item.heard {
                out.sounds.push(item);
                self.sounds.ring();
            } else {
                out.values.insert(item.id.clone(), item);
                self.values.ring();
            }
        }
    }

    pub async fn pump<F: Future<Output = Option<()>>>(
        &self,
        ferry: &Ferry,
        line: &Connection,
        goods: impl Fn(RecvStream) -> F,
    ) {
        let _shut = Shut(self);
        self.late.store(0, Ordering::Relaxed);
        lock(&self.out).open = true;
        ferry.renew(self);
        let sends = future::or(self.send(ferry, line, false), self.send(ferry, line, true));
        let (values, sounds) = (AtomicBool::new(false), AtomicBool::new(false));
        let incoming = stream::try_unfold((), |()| async {
            Ok::<_, ()>(Some((line.accept_uni().await.map_err(|_| ())?, ())))
        });
        let reads = incoming.try_for_each_concurrent(4, |mut stream| async {
            let mut kind = [0];
            stream.read_exact(&mut kind).await.map_err(|_| ())?;
            let heard = match kind[0] {
                GOOD => return goods(stream).await.ok_or(()),
                VALUES if !values.swap(true, Ordering::Relaxed) => false,
                SOUNDS if !sounds.swap(true, Ordering::Relaxed) => true,
                _ => return Err(()),
            };
            while let Some((bill, items)) = receive(&mut stream, heard).await {
                if let Some(when) = bill.when {
                    self.came(ferry, when);
                }
                ferry.arrive(self.id, bill.run, items);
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
                    std::mem::take(&mut out.sounds)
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
                    .map(|item| (item.id.clone(), item.to.clone(), item.data.len()))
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
