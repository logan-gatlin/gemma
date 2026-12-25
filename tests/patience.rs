#![allow(dead_code)]

use gemma::Starved;
use std::{
    fmt::Debug,
    pin::pin,
    process,
    sync::mpsc::{Receiver, RecvTimeoutError},
    thread::sleep,
    time::{Duration, Instant},
};
use tokio::time::timeout;

pub const LONG: Duration = Duration::from_secs(60);
const POLL: Duration = Duration::from_millis(20);
const EASY: Duration = Duration::from_secs(10);
const GLANCE: Duration = Duration::from_secs(1);

struct Patience {
    start: Instant,
    looked: Duration,
    spared: Duration,
    starved: Starved,
}

impl Patience {
    fn new() -> Self {
        Self {
            start: Instant::now(),
            looked: EASY,
            spared: Duration::ZERO,
            starved: Starved::default(),
        }
    }

    fn lasts(&mut self) -> bool {
        let waited = self.start.elapsed();
        if waited > self.looked + GLANCE {
            self.looked = waited;
            self.spared += self.starved.family_since(process::id());
        }
        waited < LONG + self.spared
    }
}

pub trait Answer {
    type Found;
    fn found(self) -> Result<Self::Found, String>;
}

impl Answer for bool {
    type Found = ();
    fn found(self) -> Result<(), String> {
        self.then_some(())
            .ok_or_else(|| "This never happens.".into())
    }
}

impl<T, E: Debug> Answer for Result<T, E> {
    type Found = T;
    fn found(self) -> Result<T, String> {
        self.map_err(|missing| format!("This never happens: {missing:?}"))
    }
}

#[track_caller]
pub fn until<A: Answer>(mut ask: impl FnMut() -> A) -> A::Found {
    let mut patience = Patience::new();
    loop {
        let waited = patience.start.elapsed();
        match ask().found() {
            Ok(found) => return found,
            Err(missing) => assert!(patience.lasts(), "{missing}"),
        }
        sleep((waited / 8).clamp(Duration::from_millis(1), POLL));
    }
}

fn spend(ms: u64) -> Duration {
    #[cfg(target_os = "linux")]
    crate::meter::pause(ms);
    Duration::from_millis(ms)
}

pub fn again() {
    sleep(Duration::from_millis(1));
}

pub fn pause(ms: u64) {
    sleep(spend(ms));
}

#[track_caller]
pub fn arrives<T>(from: &Receiver<T>) -> T {
    let mut patience = Patience::new();
    loop {
        match from.recv_timeout(GLANCE) {
            Ok(found) => return found,
            Err(RecvTimeoutError::Timeout) if patience.lasts() => (),
            Err(error) => panic!("Nothing arrives: {error}"),
        }
    }
}

pub fn stays_quiet<T>(from: &Receiver<T>, ms: u64) -> bool {
    from.recv_timeout(spend(ms)).err() == Some(RecvTimeoutError::Timeout)
}

pub async fn soon<T>(work: impl Future<Output = T>) -> T {
    let mut patience = Patience::new();
    let mut work = pin!(work);
    loop {
        match timeout(GLANCE, &mut work).await {
            Ok(done) => return done,
            Err(_) => assert!(patience.lasts(), "This never ends."),
        }
    }
}

pub async fn poll<T>(work: impl Future<Output = T>) -> Option<T> {
    timeout(POLL, work).await.ok()
}
