#![allow(dead_code)]

use std::{
    fmt::Debug,
    sync::mpsc::{Receiver, RecvTimeoutError},
    thread::sleep,
    time::{Duration, Instant},
};
use tokio::time::timeout;

pub const LONG: Duration = Duration::from_secs(60);
const POLL: Duration = Duration::from_millis(20);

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
    let start = Instant::now();
    loop {
        let waited = start.elapsed();
        match ask().found() {
            Ok(found) => return found,
            Err(missing) => assert!(waited < LONG, "{missing}"),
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
    from.recv_timeout(LONG).expect("Nothing arrives.")
}

pub fn stays_quiet<T>(from: &Receiver<T>, ms: u64) -> bool {
    from.recv_timeout(spend(ms)).err() == Some(RecvTimeoutError::Timeout)
}

pub async fn soon<T>(work: impl Future<Output = T>) -> T {
    timeout(LONG, work).await.expect("This never ends.")
}

pub async fn rests<T>(work: impl Future<Output = T>, ms: u64) -> bool {
    timeout(spend(ms), work).await.is_err()
}

pub async fn poll<T>(work: impl Future<Output = T>) -> Option<T> {
    timeout(POLL, work).await.ok()
}
