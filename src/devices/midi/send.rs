use super::{MidiOutput, OURS, ports_out};
use crate::devices::{Kind, LOOK, Shared, absent, taken};
use gemma_shared::system::{group_apart, unseen};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{File, TryLockError},
    io::{BufRead, Write, stdin},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Weak,
        mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError},
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const RETRY: Duration = Duration::from_millis(120);
const CLOSE: Duration = Duration::from_millis(200);
const MISSED: i32 = 2;
const BUSY: i32 = 3;

fn port(name: &str) -> Option<File> {
    #[cfg(windows)]
    let folder = {
        let folder = std::path::PathBuf::from(std::env::var_os("ProgramData")?)
            .join("Gemma")
            .join("Clocks");
        std::fs::create_dir_all(&folder).ok()?;
        folder
    };
    #[cfg(unix)]
    let folder = std::path::Path::new("/var/tmp");
    let id: String = Sha256::digest(name)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let path = folder.join(format!("gemma-clock-{id}.lock"));
    let mut options = File::options();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let file = options
        .write(true)
        .create_new(true)
        .open(&path)
        .or_else(|_| options.write(false).create_new(false).open(&path))
        .ok()?;
    file.metadata().ok()?.is_file().then_some(file)
}

pub struct Reservation(Option<File>);

impl Reservation {
    pub fn new(name: &str) -> Self {
        Self(port(name))
    }

    pub fn sending(&self) -> bool {
        let Some(file) = &self.0 else { return false };
        match file.try_lock_shared() {
            Ok(()) => {
                let _ = file.unlock();
                false
            }
            Err(TryLockError::WouldBlock) => true,
            Err(_) => false,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Pace {
    pub anchor: Instant,
    pub origin: f64,
    pub rate: f64,
}

impl Pace {
    fn now(self, at: Instant) -> f64 {
        let elapsed = at.duration_since(self.anchor).as_secs_f64()
            - self.anchor.duration_since(at).as_secs_f64();
        self.origin + elapsed * self.rate
    }
}

#[derive(Deserialize, PartialEq)]
pub struct Beats {
    pub zero: f64,
    pub duration: f64,
    pub bar: i64,
    pub phase: String,
}

#[derive(PartialEq)]
pub struct Score {
    pub beats: Beats,
    pub pace: Pace,
}

fn wall() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
}

#[derive(Clone, Copy, Serialize, Deserialize)]
struct Schedule {
    zero: f64,
    tick: f64,
    bar: i64,
    reset: bool,
}

impl Schedule {
    fn valid(&self) -> bool {
        (0.001..=60.).contains(&self.tick)
            && (24..=1536).contains(&self.bar)
            && self.zero.abs() < 1e12
    }
}

impl Score {
    fn schedule(&self, reset: bool) -> Schedule {
        Schedule {
            zero: wall() + (self.beats.zero - self.pace.now(Instant::now())) / self.pace.rate,
            tick: self.beats.duration / (24. * self.pace.rate),
            bar: self.beats.bar * 24,
            reset,
        }
    }
}

pub struct Output {
    score: Score,
    send: Sender<Schedule>,
}

impl Output {
    pub fn start(shared: &Arc<Shared>, name: &str, score: Score) -> Option<Self> {
        let (send, receive) = mpsc::channel();
        let (shared, device) = (Arc::downgrade(shared), name.to_owned());
        let schedule = score.schedule(false);
        thread::Builder::new()
            .name("gemma-clock".into())
            .spawn(move || supervise(shared, &device, receive, schedule))
            .ok()?;
        Some(Self { score, send })
    }

    pub fn update(&mut self, next: Option<Score>, pace: Pace) {
        if pace == self.score.pace && next.as_ref().is_none_or(|score| score == &self.score) {
            return;
        }
        let jumped = (self.score.pace.now(pace.anchor) - pace.origin).abs() > 0.001;
        let reset = jumped
            || next.as_ref().is_some_and(|s| {
                s.beats.phase != self.score.beats.phase || s.beats.bar != self.score.beats.bar
            });
        if let Some(next) = next {
            self.score = next;
        }
        self.score.pace = pace;
        let _ = self.send.send(self.score.schedule(reset));
    }
}

fn open(name: &str) -> Option<Child> {
    let mut command = Command::new(std::env::current_exe().ok()?);
    unseen(group_apart(&mut command))
        .arg("midi-clock")
        .arg(name)
        .stdin(Stdio::piped())
        .spawn()
        .ok()
}

fn close(mut child: Child) -> i32 {
    drop(child.stdin.take());
    let end = Instant::now() + CLOSE;
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            return status.code().unwrap_or(MISSED);
        }
        if Instant::now() >= end {
            eprintln!("Could not confirm MIDI Stop before the helper timed out.");
            let _ = child.kill();
            thread::spawn(move || child.wait());
            return MISSED;
        }
        thread::sleep(Duration::from_millis(2));
    }
}

fn supervise(shared: Weak<Shared>, name: &str, receive: Receiver<Schedule>, mut score: Schedule) {
    let trouble = |error| {
        if let Some(shared) = shared.upgrade() {
            shared.trouble(Kind::ClockOut, name, error);
        }
    };
    let connected = || super::outputs().iter().any(|port| port == name);
    let port = Reservation::new(name);
    let busy = || Some(format!("Another project is sending a clock to {name}."));
    loop {
        if !connected() {
            trouble(absent(name));
        } else if port.sending() {
            trouble(busy());
        } else if let Some(mut child) = open(name) {
            let mut changed = true;
            let mut check = Instant::now() + LOOK;
            let done = 'run: loop {
                if changed {
                    loop {
                        match receive.try_recv() {
                            Ok(next) => {
                                score = Schedule {
                                    reset: score.reset || next.reset,
                                    ..next
                                }
                            }
                            Err(TryRecvError::Empty) => break,
                            Err(TryRecvError::Disconnected) => break 'run true,
                        }
                    }
                    let line = serde_json::to_string(&score).unwrap();
                    if !child
                        .stdin
                        .as_mut()
                        .is_some_and(|input| writeln!(input, "{line}").is_ok())
                    {
                        break false;
                    }
                    score.reset = false;
                }
                match receive.recv_timeout(check.saturating_duration_since(Instant::now())) {
                    Ok(next) => {
                        score = next;
                        changed = true;
                    }
                    Err(RecvTimeoutError::Disconnected) => break true,
                    Err(RecvTimeoutError::Timeout) => changed = false,
                }
                if Instant::now() >= check {
                    if !matches!(child.try_wait(), Ok(None)) || !connected() {
                        break false;
                    }
                    trouble(None);
                    check = Instant::now() + LOOK;
                }
            };
            match close(child) {
                MISSED => {
                    let error = format!("Could not confirm MIDI Stop on {name}.");
                    trouble(Some(error));
                }
                BUSY => trouble(busy()),
                _ if !done => trouble(Some(taken(name))),
                _ => {}
            }
            if done {
                return;
            }
        } else {
            trouble(Some(taken(name)));
        }
        let retry = Instant::now() + LOOK;
        while Instant::now() < retry {
            match receive.recv_timeout(retry.saturating_duration_since(Instant::now())) {
                Ok(next) => score = next,
                Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => break,
            }
        }
    }
}

struct Timer {
    clock: Schedule,
    next: i64,
    bar: Option<i64>,
    last: Option<f64>,
    catch: i64,
}

impl Timer {
    fn new(clock: Schedule, now: f64) -> Self {
        let position = (now - clock.zero) / clock.tick;
        let next = (position / clock.bar as f64).ceil() as i64 * clock.bar;
        Self {
            clock,
            next,
            bar: None,
            last: None,
            catch: next,
        }
    }

    fn change(&mut self, clock: Schedule, now: f64) {
        if clock.reset {
            let mut timer = Self::new(clock, now);
            if self.last.is_some() {
                timer.bar = Some(timer.next);
                timer.next = ((now - clock.zero) / clock.tick).ceil() as i64;
                timer.last = self.last;
                timer.catch = timer.next;
            }
            *self = timer;
        } else {
            self.clock = clock;
        }
    }

    fn due(&mut self, now: f64) -> f64 {
        let tick = self.clock.tick;
        let target = self.clock.zero + self.next as f64 * tick;
        let Some(last) = self.last else { return target };
        let offset = target - (last + tick);
        if self.catch <= self.next && offset.abs() > 0.25 * tick {
            self.catch = self.next + ((now - target) / tick).floor() as i64 + 24;
        }
        let steps = (self.catch - self.next).max(1) as f64;
        last + (tick + offset / steps).max(0.001)
    }
}

fn stop(send: &mut impl FnMut(u8) -> bool) -> bool {
    let end = Instant::now() + RETRY;
    while !send(0xfc) {
        if Instant::now() >= end {
            return false;
        }
        thread::sleep(Duration::from_millis(3));
    }
    true
}

fn play(changes: Receiver<Schedule>, mut send: impl FnMut(u8) -> bool) -> i32 {
    let Ok(first) = changes.recv() else { return 0 };
    if !first.valid() {
        return 1;
    }
    let anchor = Instant::now();
    let zero = wall();
    let now = || zero + anchor.elapsed().as_secs_f64();
    let mut timer = Timer::new(first, now());
    let mut result = 0;
    loop {
        let at = now();
        let wait = Duration::from_secs_f64((timer.due(at) - at).max(0.));
        match changes.recv_timeout(wait) {
            Ok(next) => {
                if !next.valid() {
                    result = 1;
                    break;
                }
                timer.change(next, now());
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
        }
        if timer.bar == Some(timer.next) {
            if !stop(&mut send) {
                return MISSED;
            }
            timer.bar = None;
            timer.last = None;
        }
        if timer.last.is_none() && !send(0xfa) {
            return 1;
        }
        timer.last = Some(now());
        if !send(0xf8) {
            result = 1;
            break;
        }
        timer.next += 1;
    }
    if timer.last.is_some() && !stop(&mut send) {
        MISSED
    } else {
        result
    }
}

pub fn command(name: &str) -> i32 {
    let (sender, changes) = mpsc::channel();
    let device = name.to_owned();
    thread::spawn(move || {
        for text in stdin().lock().lines().map_while(Result::ok) {
            let Ok(schedule) = serde_json::from_str(&text) else {
                break;
            };
            if sender.send(schedule).is_err() {
                break;
            }
        }
        drop(sender);
        thread::sleep(CLOSE);
        eprintln!("Could not confirm MIDI Stop on {device}.");
        std::process::exit(MISSED);
    });
    let Some(owner) = port(name) else { return 1 };
    if owner.try_lock().is_err() {
        return BUSY;
    }
    let Ok(output) = MidiOutput::new(OURS) else {
        return 1;
    };
    let Some(port) = ports_out(&output).remove(name) else {
        return 1;
    };
    let Ok(mut line) = output.connect(&port, "Clock") else {
        return 1;
    };
    let code = play(changes, |byte| line.send(&[byte]).is_ok());
    if code == MISSED {
        eprintln!("Could not confirm MIDI Stop on {name}.");
    }
    code
}

#[test]
fn a_late_tempo_change_recovers_the_count_within_one_beat() {
    let clock = Schedule {
        zero: 0.,
        tick: 0.5 / 24.,
        bar: 96,
        reset: false,
    };
    let mut timer = Timer::new(clock, 0.);
    let mut now = 0.;
    for tick in 0..=96 {
        if tick == 20 {
            now = 0.41;
            timer.change(
                Schedule {
                    zero: 0.125,
                    tick: 0.25 / 24.,
                    ..clock
                },
                now,
            );
        }
        let due = timer.due(now).max(now);
        assert_eq!(timer.next, tick);
        if (21..=50).contains(&tick) {
            let gap = due - timer.last.unwrap();
            assert!((0.007..0.009).contains(&gap));
        }
        if tick >= 51 {
            assert!((due - (0.125 + tick as f64 / 96.)).abs() < 1e-9);
        }
        now = due;
        timer.next += 1;
        timer.last = Some(now);
    }
}
