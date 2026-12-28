use quinn::{
    Connection, SendStream,
    congestion::{BbrConfig, Controller, ControllerFactory},
};
use quinn_proto::RttEstimator;
use std::{
    any::Any,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

const LEAST: u64 = 64 << 10;

pub struct Paces;

#[derive(Default)]
struct Traffic {
    acked: AtomicU64,
    window: AtomicU64,
}

struct Pace(Box<dyn Controller>, Arc<Traffic>);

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
        self.1.acked.fetch_add(bytes, Ordering::Relaxed);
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
            .max(LEAST)
            .max(self.1.window.load(Ordering::Relaxed))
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

pub struct Flow {
    traffic: Arc<Traffic>,
    last: u64,
    flying: usize,
    rate: f64,
    ceiling: f64,
    next: Instant,
    checked: Instant,
    sent: usize,
    received: usize,
}

impl Flow {
    pub fn new(line: &Connection) -> Self {
        let pace = line
            .congestion_state()
            .into_any()
            .downcast::<Pace>()
            .ok()
            .unwrap();
        let now = Instant::now();
        Self {
            traffic: pace.1,
            last: 0,
            flying: 0,
            rate: 420_000.,
            ceiling: 125_000_000.,
            next: now,
            checked: now,
            sent: 0,
            received: 0,
        }
    }

    fn allowance(&mut self, line: &Connection) -> usize {
        let now = Instant::now();
        let acked = self.traffic.acked.load(Ordering::Relaxed);
        self.flying = self
            .flying
            .saturating_sub(acked.saturating_sub(self.last) as usize);
        self.received += acked.saturating_sub(self.last) as usize;
        self.last = acked;
        let base = line.min_rtt();
        let elapsed = now.duration_since(self.checked);
        if elapsed >= base.max(Duration::from_millis(20)) {
            let extra = line.rtt().saturating_sub(base).as_secs_f64();
            let delivered = self.received as f64 / elapsed.as_secs_f64();
            let sent = self.sent as f64 / elapsed.as_secs_f64();
            if extra > 0.006 || extra > 0.004 && self.rate > 500_000. {
                if extra > 0.025 && sent > self.rate * 0.5 {
                    self.ceiling = (self.rate * 0.7).max(128000.);
                }
                self.rate = (self.rate * 0.8).min(0.85 * delivered).max(128000.);
            } else if extra < 0.00055 && sent > self.rate * 0.1 {
                self.rate = (self.rate * 1.18).min(125_000_000.);
            } else if extra < 0.0023 && sent > self.rate * 0.35 {
                let growth = (0.003 / base.as_secs_f64()).clamp(0.04, 0.2);
                self.rate = (self.rate * (1. + growth))
                    .min(delivered * 1.8)
                    .clamp(self.rate, 125_000_000.);
            }
            self.rate = self.rate.min(self.ceiling);
            self.ceiling *= 1. + elapsed.as_secs_f64() / 180.;
            self.received = 0;
            self.sent = 0;
            self.checked = now;
        }
        let window = (self.rate * (base.as_secs_f64() + 0.004)) as usize + 3600;
        self.traffic
            .window
            .store(window as u64 + LEAST, Ordering::Relaxed);
        let chunk = (self.rate * 0.001) as usize;
        chunk
            .clamp(1160, 64 << 10)
            .min(window.saturating_sub(self.flying))
    }

    pub async fn write(
        flow: &smol::lock::Mutex<Self>,
        line: &Connection,
        stream: &mut SendStream,
        mut bytes: &[u8],
    ) -> Option<()> {
        while !bytes.is_empty() {
            let (when, n) = {
                let mut flow = flow.lock().await;
                let n = flow.allowance(line).min(bytes.len());
                let now = Instant::now();
                if n == 0 {
                    (now + Duration::from_micros(400), 0)
                } else {
                    let when = flow.next.max(now - Duration::from_micros(300));
                    flow.next = when + Duration::from_secs_f64(n as f64 / flow.rate);
                    flow.flying += n;
                    flow.sent += n;
                    (when, n)
                }
            };
            if when > Instant::now() {
                smol::Timer::at(when).await;
            }
            if n != 0 {
                stream.write_all(&bytes[..n]).await.ok()?;
                bytes = &bytes[n..];
            }
        }
        Some(())
    }
}

impl Drop for Flow {
    fn drop(&mut self) {
        self.traffic.window.store(0, Ordering::Relaxed);
    }
}
