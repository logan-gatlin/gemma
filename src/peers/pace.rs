use futures::{TryStreamExt as _, stream};
use quinn::{
    Connection, RecvStream, SendStream,
    congestion::{BbrConfig, Controller, ControllerFactory},
};
use quinn_proto::RttEstimator;
use smol::channel::{Receiver, Sender, bounded};
use std::{
    any::Any,
    collections::BTreeMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

pub const FRAME: Duration = Duration::from_nanos(1_000_000_000 / 60);
pub const SOUND_WINDOW: usize = 256 << 10;
const LEAST: u64 = 64 << 10;
const PACKET: usize = 1200;
const CREDIT: usize = 10 * PACKET;
const SLICE: Duration = Duration::from_millis(1);

pub struct Paces;

struct Pace(Box<dyn Controller>, Arc<AtomicU64>);

impl ControllerFactory for Paces {
    fn build(self: Arc<Self>, now: Instant, mtu: u16) -> Box<dyn Controller> {
        Box::new(Pace(
            Arc::new(BbrConfig::default()).build(now, mtu),
            Arc::default(),
        ))
    }
}

impl Controller for Pace {
    fn on_sent(&mut self, now: Instant, bytes: u64, last: u64) {
        self.0.on_sent(now, bytes, last);
    }

    fn on_ack(&mut self, now: Instant, sent: Instant, bytes: u64, idle: bool, rtt: &RttEstimator) {
        self.0.on_ack(now, sent, bytes, idle, rtt);
    }

    fn on_end_acks(&mut self, now: Instant, flying: u64, idle: bool, last: Option<u64>) {
        self.0.on_end_acks(now, flying, idle, last);
    }

    fn on_congestion_event(&mut self, now: Instant, sent: Instant, lasting: bool, lost: u64) {
        self.0.on_congestion_event(now, sent, lasting, lost);
    }

    fn on_mtu_update(&mut self, mtu: u16) {
        self.0.on_mtu_update(mtu);
    }

    fn window(&self) -> u64 {
        self.0
            .window()
            .max(self.1.load(Ordering::Relaxed))
            .max(LEAST)
    }

    fn clone_box(&self) -> Box<dyn Controller> {
        Box::new(Self(self.0.clone_box(), self.1.clone()))
    }

    fn initial_window(&self) -> u64 {
        self.0.initial_window()
    }

    fn into_any(self: Box<Self>) -> Box<dyn Any> {
        self
    }
}

#[derive(Clone, Copy)]
pub enum Receipt {
    Delivered,
    Key,
    Exact,
}

pub struct Receipts {
    stream: smol::lock::Mutex<SendStream>,
    read: AtomicU64,
}

impl Receipts {
    pub fn new(stream: SendStream) -> Self {
        Self {
            stream: smol::lock::Mutex::new(stream),
            read: AtomicU64::default(),
        }
    }

    pub fn body(&self, stream: RecvStream) -> impl futures::AsyncRead + '_ {
        stream::try_unfold(stream, |mut stream| async {
            let Some(chunk) = stream
                .read_chunk(usize::MAX, true)
                .await
                .map_err(std::io::Error::other)?
            else {
                return Ok(None);
            };
            self.report(chunk.bytes.len(), None)
                .await
                .map_err(|_| std::io::ErrorKind::BrokenPipe)?;
            Ok(Some((chunk.bytes, stream)))
        })
        .into_async_read()
    }

    pub async fn finish(&self, index: u64, status: Receipt) -> Result<(), ()> {
        self.report(0, Some(index | ((status as u64) << 62))).await
    }

    async fn report(&self, bytes: usize, done: Option<u64>) -> Result<(), ()> {
        let n = bytes as u64;
        let at = self.read.fetch_add(n, Ordering::Relaxed);
        if done.is_none() && at / CREDIT as u64 == (at + n) / CREDIT as u64 {
            return Ok(());
        }
        let mut stream = self.stream.lock().await;
        let read = self.read.load(Ordering::Relaxed);
        let mut receipt = [0; 16];
        receipt[..8].copy_from_slice(&read.to_le_bytes());
        receipt[8..].copy_from_slice(&done.map_or(0, |id| id + 1).to_le_bytes());
        stream.write_all(&receipt).await.map_err(|_| ())
    }
}

pub struct Flow {
    window: Arc<AtomicU64>,
    budget: Mutex<Budget>,
    ready: super::pump::Bell,
}

struct Budget {
    done: BTreeMap<u64, Sender<Receipt>>,
    sent: u64,
    read: u64,
    sampled: u64,
    rate: f64,
    base: Duration,
    rtt: Duration,
    previous: f64,
    minimum: Duration,
    since: Instant,
    checked: Instant,
    next: Instant,
}

impl Budget {
    fn new(now: Instant, rtt: Duration) -> Self {
        Self {
            done: BTreeMap::new(),
            sent: 0,
            read: 0,
            sampled: 0,
            rate: PACKET as f64 / SLICE.as_secs_f64(),
            base: rtt,
            rtt,
            previous: 0.,
            minimum: rtt,
            since: now,
            checked: now,
            next: now,
        }
    }

    fn update(&mut self, read: u64, now: Instant, rtt: Duration) {
        if self.read == 0 {
            self.checked = now;
            self.sampled = read;
        }
        self.read = read;
        self.minimum = self.minimum.min(rtt);
        self.base = self.base.min(rtt);
        if now.duration_since(self.since) >= Duration::from_secs(1) {
            self.base = self.minimum;
            self.minimum = rtt;
            self.since = now;
        }
        let elapsed = now.duration_since(self.checked);
        if elapsed < rtt.max(FRAME) {
            return;
        }
        let received = self.read - self.sampled;
        let delivered = received as f64 / elapsed.as_secs_f64();
        let headroom = FRAME / 2;
        let queue = rtt.saturating_sub(self.base);
        let peak = self.previous.max(delivered);
        self.previous = delivered;
        self.rtt = rtt;
        if queue > headroom {
            let available = peak * elapsed.as_secs_f64() + CREDIT as f64;
            self.rate = self
                .rate
                .min(available / (elapsed + queue.min(FRAME)).as_secs_f64());
        } else if (received + CREDIT as u64) as f64
            >= self.rate * (elapsed - headroom).as_secs_f64()
        {
            self.rate += self.rate * headroom.as_secs_f64() / (elapsed + headroom).as_secs_f64();
        }
        self.rate = self.rate.max(PACKET as f64 / FRAME.as_secs_f64());
        self.checked = now;
        self.sampled = self.read;
    }

    fn window(&self) -> u64 {
        (self.rate * (self.rtt + FRAME).as_secs_f64()) as u64 + CREDIT as u64
    }
}

impl Flow {
    pub fn new(line: &Connection) -> Self {
        let pace = line
            .congestion_state()
            .into_any()
            .downcast::<Pace>()
            .ok()
            .unwrap();
        pace.1.store(SOUND_WINDOW as u64, Ordering::Relaxed);
        Self {
            window: pace.1,
            budget: Mutex::new(Budget::new(Instant::now(), line.rtt())),
            ready: super::pump::Bell::default(),
        }
    }

    pub fn bits(&self) -> u32 {
        (self.budget.lock().unwrap().rate * 6.4) as u32
    }

    pub fn track(&self, stream: &SendStream) -> Receiver<Receipt> {
        let (tx, rx) = bounded(1);
        self.budget
            .lock()
            .unwrap()
            .done
            .insert(stream.id().index(), tx);
        rx
    }

    pub async fn receipts(&self, line: &Connection, mut stream: RecvStream) -> Result<(), ()> {
        loop {
            let mut receipt = [0; 16];
            stream.read_exact(&mut receipt).await.map_err(|_| ())?;
            let read = u64::from_le_bytes(receipt[..8].try_into().unwrap());
            let index = u64::from_le_bytes(receipt[8..].try_into().unwrap());
            let mut budget = self.budget.lock().unwrap();
            if read < budget.read || read > budget.sent {
                return Err(());
            }
            budget.update(read, Instant::now(), line.rtt());
            self.ready.ring();
            if let Some(id) = index.checked_sub(1) {
                budget
                    .done
                    .remove(&(id & ((1 << 62) - 1)))
                    .ok_or(())?
                    .try_send(match id >> 62 {
                        0 => Receipt::Delivered,
                        1 => Receipt::Key,
                        2 => Receipt::Exact,
                        _ => return Err(()),
                    })
                    .map_err(|_| ())?;
            }
        }
    }

    fn reserve(&self, len: usize) -> Option<(Instant, usize)> {
        let mut budget = self.budget.lock().unwrap();
        let window = budget.window();
        self.window
            .store(window + SOUND_WINDOW as u64, Ordering::Relaxed);
        let available = window.saturating_sub(budget.sent - budget.read) as usize;
        let chunk = ((budget.rate * SLICE.as_secs_f64()) as usize).max(PACKET);
        let n = available.min(chunk).min(len);
        if n == 0 {
            return None;
        }
        let when = budget.next.max(Instant::now());
        budget.next = when + Duration::from_secs_f64(n as f64 / budget.rate);
        budget.sent += n as u64;
        if n < available {
            self.ready.ring();
        }
        Some((when, n))
    }

    pub async fn write(&self, stream: &mut SendStream, mut bytes: &[u8]) -> Option<()> {
        while !bytes.is_empty() {
            let Some((when, n)) = self.reserve(bytes.len()) else {
                self.ready.wait().await;
                continue;
            };
            if when > Instant::now() {
                smol::Timer::at(when).await;
            }
            stream.write_all(&bytes[..n]).await.ok()?;
            bytes = &bytes[n..];
        }
        Some(())
    }
}

impl Drop for Flow {
    fn drop(&mut self) {
        self.window.store(0, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slow_reader_does_not_limit_the_next_second_on_a_fast_line() {
        let mut now = Instant::now();
        let cable = Duration::from_millis(1);
        let mut budget = Budget::new(now, cable);
        let slow = Duration::from_millis(280);
        for _ in 0..40 {
            now += slow;
            budget.sent += CREDIT as u64;
            budget.update(budget.sent, now, slow);
        }
        for _ in 0..60 {
            now += FRAME;
            budget.sent += budget.window().min(160_000);
            budget.update(budget.sent, now, cable);
        }
        assert!(budget.window() >= 160_000);
        assert!(budget.rate * FRAME.as_secs_f64() >= 160_000.);
    }
}
