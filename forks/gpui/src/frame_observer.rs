use crate::PlatformInput;
use std::{
    cell::Cell,
    time::{Duration, Instant},
};

pub enum Phase<'a> {
    Input(&'a PlatformInput, Duration),
    Handled(bool),
    Drawing,
    Built(bool),
    Presenting,
    Presented(u64, bool),
    Shown(u64, Instant),
    Unchanged,
    Failed,
}

thread_local! {
    static OBSERVER: Cell<Option<(u64, fn(Phase))>> = const { Cell::new(None) };
    static TIME: Cell<Option<u32>> = const { Cell::new(None) };
    static OUTCOME: Cell<Option<bool>> = const { Cell::new(None) };
    static FRAME: Cell<u64> = const { Cell::new(0) };
    static ASKS: Cell<bool> = const { Cell::new(false) };
    static WAITS: Cell<bool> = const { Cell::new(false) };
    static CLOCK: Cell<i32> = const { Cell::new(1) };
}

pub fn observe(window: u64, callback: fn(Phase)) {
    OBSERVER.set(Some((window, callback)));
}

pub fn timestamp(ms: u32) {
    TIME.set(Some(ms));
}

pub fn presented(submitted: bool) {
    OUTCOME.set(Some(submitted));
}

pub fn wanted() -> Option<u64> {
    ASKS.take().then(|| {
        WAITS.set(true);
        FRAME.get()
    })
}

pub fn clock(id: u32) {
    CLOCK.set(id as i32);
}

#[cfg(target_os = "linux")]
pub fn shown(frame: u64, seconds: u64, nanos: u32) {
    let Some((_, notify)) = OBSERVER.get() else {
        return;
    };
    let now = Instant::now();
    let passed = time(CLOCK.get()).map(|now| now.saturating_sub(Duration::new(seconds, nanos)));
    let at = passed.filter(|passed| *passed < Duration::from_secs(10));
    if let Some(at) = at.and_then(|passed| now.checked_sub(passed)) {
        notify(Phase::Shown(frame, at));
    }
}

#[cfg(target_os = "linux")]
fn time(clock: i32) -> Option<Duration> {
    let mut time = std::mem::MaybeUninit::uninit();
    if unsafe { libc::clock_gettime(clock, time.as_mut_ptr()) } != 0 {
        return None;
    }
    let time = unsafe { time.assume_init() };
    Some(Duration::new(time.tv_sec as u64, time.tv_nsec as u32))
}

pub(crate) fn input(window: u64, event: &PlatformInput) -> Option<fn(Phase)> {
    let time = TIME.take();
    let observer = observer(window)?;
    let delay = time.and_then(age).unwrap_or_default();
    observer(Phase::Input(event, delay));
    Some(observer)
}

#[cfg(target_os = "linux")]
fn age(ms: u32) -> Option<Duration> {
    let now = time(libc::CLOCK_MONOTONIC)?.as_millis() as u32;
    let age = now.wrapping_sub(ms);
    (age < 60_000).then(|| Duration::from_millis(age.into()))
}

#[cfg(not(target_os = "linux"))]
fn age(_: u32) -> Option<Duration> {
    None
}

pub(crate) fn observer(window: u64) -> Option<fn(Phase)> {
    OBSERVER.get().filter(|(id, _)| *id == window).map(|(_, f)| f)
}

pub(crate) fn presenting() {
    OUTCOME.set(None);
    FRAME.set(FRAME.get() + 1);
    ASKS.set(true);
    WAITS.set(false);
}

pub(crate) fn outcome() -> Phase<'static> {
    ASKS.set(false);
    let presented = Phase::Presented(FRAME.get(), WAITS.get());
    match OUTCOME.take() {
        Some(true) => presented,
        Some(false) => Phase::Unchanged,
        None if cfg!(target_os = "linux") => Phase::Failed,
        None => presented,
    }
}
